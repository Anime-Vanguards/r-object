//! An independent Studio-only test before a live comparison. The reference is an explicit,
//! reviewed pair. Neither the subject nor r-object's render can set a tolerance.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::compare::{self, CaptureSession};
use super::evidence::{digest, now, read_json};
use super::{CaptureStudio, calibrate};
use crate::lod::Lod;
use crate::output;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Settings {
	pub version: String,
	pub materials: String,
	pub edit_quality: u32,
	pub mesh_detail: String,
	pub dpi: u32,
	pub viewport: (u32, u32),
	graphics_mode: Option<String>,
	technology: Option<u32>,
	mesh_lods: Option<u32>,
	place_technology: Option<u32>,
	place_mesh_lods: Option<u32>,
}

impl Settings {
	fn read(studio: &mut CaptureStudio, lod: Option<Lod>) -> Result<Self> {
		let dpi = studio.window()?.dpi;
		let read = studio.luau(&format!(r#"
local r = settings().Rendering
local function optional(get)
	local ok, value = pcall(get)
	if ok then return value end
end
local v = workspace.CurrentCamera.ViewportSize
return game:GetService("HttpService"):JSONEncode({{
	version = version(),
	materials = workspace:GetAttribute("{materials}"),
	editQuality = tonumber(string.match(r.EditQualityLevel.Name, "^Level(%d+)$")),
	meshDetail = r.MeshPartDetailLevel.Name,
	dpi = {dpi},
	viewport = {{math.round(v.X * {dpi} / 96), math.round(v.Y * {dpi} / 96)}},
	graphicsMode = optional(function() return r.GraphicsMode.Name end),
	technology = optional(function() return game.Lighting.Technology.Value end),
	meshLods = optional(function() return workspace.MeshStreamingAndImprovedLods.Value end),
	placeTechnology = workspace:GetAttribute("RObjectTechnology"),
	placeMeshLods = workspace:GetAttribute("RObjectMeshLods"),
}})"#, materials = super::place::MATERIALS_ATTRIBUTE))?;
		let settings: Self = serde_json::from_str(&read).context("reading the capture Studio's settings")?;
		settings.validate(lod)?;
		Ok(settings)
	}

	pub fn validate(&self, lod: Option<Lod>) -> Result<()> {
		ensure!(version(&self.version), "missing or invalid Studio version");
		ensure!(matches!(self.materials.as_str(), "2022" | "pre2022"), "unknown capture materials");
		ensure!(self.edit_quality == compare::capture_quality(lod).1 && self.mesh_detail == if lod.is_some() { "DistanceBased" } else { compare::FULL_DETAIL }, "capture quality or mesh detail changed");
		ensure!(self.dpi > 0 && self.viewport == super::capture::CAPTURE_VIEWPORT, "unexpected capture viewport or DPI");
		ensure!(self.technology.or(self.place_technology).is_some() && self.mesh_lods.or(self.place_mesh_lods).is_some(), "capture place settings unavailable, reopen the capture place with this build");
		ensure!(self.graphics_mode.as_ref().is_none_or(|name| !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric())), "invalid graphics mode");
		Ok(())
	}

	pub fn identity(&self) -> String {
		format!("{}|{}", self.version, self.materials)
	}

	pub fn gui_scale(&self) -> f32 {
		self.dpi as f32 / 96.0
	}
}

fn version(text: &str) -> bool {
	text.split('.').count() == 4 && text.split('.').all(|n| n.parse::<u32>().is_ok())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Take {
	settings: Settings,
	scene: String,
	captured_unix_ms: u64,
	rgba: String,
	build: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Difference {
	outside2: u64,
	absolute_rgb: u64,
}

impl Difference {
	fn between(a: &[u8], b: &[u8]) -> Self {
		let mut outside2 = 0;
		let mut absolute_rgb = 0;
		for (a, b) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
			let delta = [0, 1, 2].map(|i| a[i].abs_diff(b[i]));
			outside2 += u64::from(delta.iter().any(|d| *d > 2));
			absolute_rgb += delta.into_iter().map(u64::from).sum::<u64>();
		}
		Self { outside2, absolute_rgb }
	}

	fn within(&self, limit: &Self) -> bool {
		self.outside2 <= limit.outside2 && self.absolute_rgb <= limit.absolute_rgb
	}

	// A noisy pair cannot relax the stability check used for consecutive still frames.
	fn settled(&self, (width, height): (u32, u32)) -> bool {
		let pixels = u64::from(width) * u64::from(height);
		pixels.saturating_sub(self.outside2) as f64 * 100.0 / pixels as f64 >= compare::SETTLED_PERCENT
	}
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Check {
	pub settings: Settings,
	pub reference: String,
	reference_version: String,
	pub checked_unix_ms: u64,
	rgba: String,
	repeat: Difference,
	observed: [Difference; 2],
	pub verdict: String,
}

impl Check {
	pub fn verify(&self) -> Result<()> {
		ensure!(self.checked_unix_ms > 0 && version(&self.reference_version) && [&self.reference, &self.rgba].iter().all(|key| key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit())), "invalid control reference");
		ensure!(self.verdict == "stable" && self.observed.iter().all(|d| d.within(&self.repeat)) && self.repeat.settled(self.settings.viewport), "Studio control drift");
		Ok(())
	}
}

struct Reference {
	takes: [Take; 2],
	images: [Vec<u8>; 2],
	repeat: Difference,
}

impl Reference {
	fn load(dir: &Path) -> Result<Self> {
		let takes: [Take; 2] = read_json(&dir.join("control.json")).context("missing or invalid Studio control pair")?;
		let [a, b] = &takes;
		ensure!(version(&a.settings.version) && a.scene == b.scene && a.settings == b.settings && a.captured_unix_ms > 0 && a.captured_unix_ms < b.captured_unix_ms, "expected two distinct takes of the same Studio control");
		let load = |name: &str, take: &Take| -> Result<Vec<u8>> {
			let (w, h, rgba) = output::decode_png(&dir.join(name))?;
			ensure!((w, h) == take.settings.viewport && digest(&rgba) == take.rgba, "Studio control image does not match its record");
			check_tiles(&rgba, w, h)?;
			Ok(rgba)
		};
		let images = [load("a.png", a)?, load("b.png", b)?];
		let repeat = Difference::between(&images[0], &images[1]);
		ensure!(repeat.settled(a.settings.viewport), "Studio control repeats did not settle");
		Ok(Self { takes, images, repeat })
	}

	fn compare(self, take: Take, rgba: &[u8]) -> Result<Check> {
		let first = &self.takes[0];
		ensure!(rgba.len() == self.images[0].len() && take.rgba == digest(rgba), "current control does not match its record");
		let mut expected = first.settings.clone();
		// Check a new Studio build against the old one. Captures themselves never cross versions.
		expected.version.clone_from(&take.settings.version);
		ensure!(first.scene == take.scene && expected == take.settings, "Studio control scene or settings differ from the selected reference");
		let observed = self.images.each_ref().map(|pixels| Difference::between(pixels, rgba));
		let stable = observed.iter().all(|d| d.within(&self.repeat));
		Ok(Check {
			settings: take.settings,
			reference: digest(&serde_json::to_vec(&self.takes)?),
			reference_version: first.settings.version.clone(),
			checked_unix_ms: take.captured_unix_ms,
			rgba: take.rgba,
			repeat: self.repeat,
			observed,
			verdict: if stable { "stable" } else { "drift" }.into(),
		})
	}
}

/// Reject a blank or unrelated viewport even if two such images agree exactly. The largest
/// red, green and blue tiles must have their own primary channel strongest at their centers.
fn check_tiles(rgba: &[u8], width: u32, height: u32) -> Result<()> {
	let fixture = calibrate::neon_rows();
	let camera = fixture.runs[0].camera.place(None, width, height);
	for channel in 0..3 {
		let probe = fixture.probes.iter().find(|p| p.label == format!("neon4_{}", 4 + channel)).context("missing control tile")?;
		let [x, y] = calibrate::project(&camera, width, height, probe.position.into()).context("control tile outside the camera")?;
		let offset = (y as usize * width as usize + x as usize) * 4;
		let rgb = rgba.get(offset..offset + 3).context("control tile outside the image")?;
		ensure!(rgb.iter().enumerate().all(|(i, value)| i == channel || *value < rgb[channel]), "Studio control primary tile missing");
	}
	Ok(())
}

fn take(studio: &mut CaptureStudio, lod: Option<Lod>) -> Result<(Take, Vec<u8>)> {
	// A stopped sweep can leave its marker or a modified clone for the next timeline.
	studio.luau(r#"
local previous = _G.__r_object_timeline
if previous and previous.connection then previous.connection:Disconnect() end
local marker = workspace:FindFirstChild("RObjectTimelineMarker")
if marker then marker:Destroy() end
_G.__r_object_timeline, _G.__r_object_pristine_key = nil, nil
return 0"#)?;
	let fixture = calibrate::neon_rows();
	let model = fixture.model.to_rbxm()?;
	let run = fixture.runs.iter().find(|r| r.label == "dark").context("missing dark control")?;
	let mut session = CaptureSession::start(studio, &model)?;
	session.set_capture_quality(lod)?;
	session.set_materials(None)?;
	session.set_environment(&run.environment)?;
	let camera = run.camera.place(None, session.width, session.height);
	let scene = digest(&serde_json::to_vec(&(digest(&model), compare::lighting_script(&run.environment), compare::camera_script(&camera)))?);
	let settings = Settings::read(session.studio()?, lod)?;
	let (rgba, _) = session.fresh(&camera, true)?;
	ensure!(settings == Settings::read(session.studio()?, lod)?, "Studio settings changed during the control");
	check_tiles(&rgba, session.width, session.height)?;
	Ok((Take { settings, scene, captured_unix_ms: now()?, rgba: digest(&rgba), build: crate::service::build_id() }, rgba))
}

/// Record candidates only. A capture never creates or updates its own reference.
pub fn record(out: &Path, lod: Option<Lod>) -> Result<()> {
	ensure!(compare::offline_studio().is_none() && std::env::var_os("R_OBJECT_RERENDER").is_none(), "the control requires live Studio");
	std::fs::create_dir(out).context("choose a new directory for the Studio control pair")?;
	let mut studio = CaptureStudio::connect()?;
	let (w, h) = super::capture::CAPTURE_VIEWPORT;
	let (a, pixels) = take(&mut studio, lod)?;
	output::write_png(&out.join("a.png"), w, h, &pixels, true)?;
	let (b, pixels) = take(&mut studio, lod)?;
	output::write_png(&out.join("b.png"), w, h, &pixels, true)?;
	output::write_json_atomic(&out.join("control.json"), &[a, b], true)?;
	Reference::load(out)?;
	Ok(())
}

impl CaptureStudio {
	pub(super) fn measured(lod: Option<Lod>) -> Result<Self> {
		let dir = std::env::var_os("R_OBJECT_CAPTURE_CONTROL").filter(|p| !p.is_empty()).context("missing Studio control: select a reviewed pair with R_OBJECT_CAPTURE_CONTROL (studio control --out <new-directory>)")?;
		let reference = Reference::load(Path::new(&dir))?;
		reference.takes[0].settings.validate(lod)?;
		let mut studio = Self::connect()?;
		let (current, pixels) = take(&mut studio, lod)?;
		let check = reference.compare(current, &pixels)?;
		let report = output::state_dir().join("controls").join(format!("{}.json", digest(&serde_json::to_vec(&check)?)));
		output::write_json_atomic(&report, &check, true)?;
		check.verify().with_context(|| format!("Studio control failed, see {}", report.display()))?;
		studio.control = Some(check);
		Ok(studio)
	}

	pub(super) fn checked(&mut self, lod: Option<Lod>) -> Result<&Check> {
		let current = Settings::read(self, lod)?;
		let check = self.control.as_ref().context("missing Studio control")?;
		ensure!(current == check.settings, "capture settings changed since the Studio control");
		Ok(check)
	}
}

#[cfg(test)]
mod tests;
