//! Who pays for what in each view: every draw call, triangle, pixel, blended layer, light evaluation
//! and shadow triangle charged to the instance that causes it, priced by preset
//! ([`super::prices`]), and rolled up the instance tree (place, folder, model, part) so an agent can
//! go from a whole map down to the part that costs.
//!
//! - Draw calls: a batch's draws shared among the copies it draws (a part drawn alone pays its own).
//! - Triangles: what each copy draws at its level of detail.
//! - Parts: every part in the place costs the render queue and culling each frame, drawn or not.
//! - Pixels: the opaque pixels a part is in front at, by how it shades; blended fragments of see-through
//!   parts, decals and effects each time they shade; light evaluations charged to the light.
//! - Shadows: where the quality draws sun shadows, the triangles each caster within their reach draws
//!   into the shadow maps (cached by Roblox and redrawn as the camera moves: a share is charged).
//! - The sky, clouds, the Atmosphere and post effects: charged to their instances in Lighting.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use rbx_dom_weak::types::Ref;
use serde::Serialize;

use super::ids::InstanceIds;
use super::motion::{Change, Motion};
use super::pixels::ViewPixels;
use super::prices::{self, Preset, Quality};
use super::{Analysis, Kind, Pass, QuadKind, SHADOW, ScreenDraw, ViewCost};
use crate::render::camera::Camera;
use crate::scene::load::Document;
use crate::scene::{Scene, props};

/// The share of the casters' shadow triangles charged each frame: Roblox caches its shadow maps and
/// redraws them as the camera moves (cost-probes sh1: a full redraw of 15 draws after a change, 3 a
/// frame while the camera moves). Estimated.
pub const SHADOW_REDRAW_SHARE: f64 = 0.25;

/// Full-screen features: viewport-units per frame (estimated, [`prices::weight`]'s scale).
pub fn feature_units(class: &str) -> Option<f64> {
	Some(match class {
		"Atmosphere" => 0.15,
		"Clouds" => 0.6,
		"BloomEffect" => 0.5,
		"DepthOfFieldEffect" => 0.8,
		"SunRaysEffect" => 0.4,
		"BlurEffect" => 0.6,
		"ColorCorrectionEffect" => 0.1,
		"ColorGradingEffect" => 0.1,
		_ => return None,
	})
}

/// Work and its price, for one instance in one view or summed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
	pub draws: f64,
	pub triangles: f64,
	/// Opaque pixels in front, at the preset's resolution.
	pub pixels: f64,
	/// Blended fragments (overdraw): see-through parts, decals, particles, beams, trails.
	pub blended: f64,
	/// Local light evaluations a light causes: the opaque pixels in its range (on a light).
	pub light_pixels: f64,
	/// The same evaluations as the surfaces see them: the lights over each of its pixels (on a part;
	/// charged to the lights, so the two never add up to more than one count).
	pub lit_pixels: f64,
	pub shadow_triangles: f64,
	/// Parts in the place.
	pub parts: f64,
	/// 1 for the view itself, on what no instance owns: a frame's cost before anything is drawn (`prices::Profile::frame_ms`).
	pub frames: f64,
	/// Batches of parts in the view, one for each cell of the world they stand in, shared among their parts; what occlusion hides counts too, as in the three below.
	pub groups: f64,
	/// Those of `draws` that draw parts, their Decals or Textures in the world (`prices::Desktop::part_draw_ms`); counted for a desktop alone.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub part_draws: f64,
	/// Emitters in the view.
	pub emitters: f64,
	/// The window's pixels, on the view itself (`prices::Card::screen_ms`).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub screen_pixels: f64,
	/// Particles in the view.
	pub particles: f64,
	/// Beams and trails in the view.
	pub beams: f64,
	/// 1 for the view itself where a ScreenGui draws (`prices::Screens::view_ms`).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub screens: f64,
	/// BillboardGuis and SurfaceGuis in the view.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub guis: f64,
	/// The triangles of the ScreenGuis, BillboardGuis, SurfaceGuis, names and health bars but those that soften the edges of what is turned; `triangles` holds them all.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub gui_triangles: f64,
	/// What the draws of ScreenGuis cost by, apart from their number; counted for a desktop alone.
	#[serde(default, skip_serializing_if = "ScreenWork::is_empty")]
	pub screen_draws: ScreenWork,
	/// ViewportFrames that a ScreenGui draws.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub viewports: f64,
	/// Humanoids whose name draws.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub names: f64,
	/// Parts that changed since the frame before (a timeline priced for a desktop alone, as `shadow_draws`: [`add_motion`]).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub movers: f64,
	/// Draws of the shadow maps drawn again for them ([`add_motion`] prices the sun's by them, the lights' by their maps).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub shadow_draws: f64,
	/// Changes since the frame before that cost more than a part that moves ([`Change`]): emitters, pictures, meshes, faded parts, GUIs.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub changes: f64,
	/// Relative GPU shading/overdraw work in viewport-units (1.0 = one viewport of opaque Plastic).
	pub gpu_units: f64,
	pub cpu_ms: f64,
	/// GPU ms: a phone's, or on the desktop preset one card's ([`prices::DESKTOP_CARD`]); `None` (`null` in JSON) on that preset where no pixels were counted.
	pub gpu_ms: Option<f64>,
	/// Frame ms: CPU plus the GPU's share of the waits on phones, CPU ms alone on the desktop preset.
	pub ms: f64,
}

impl Default for Work {
	fn default() -> Self {
		Self {
			draws: 0.0,
			triangles: 0.0,
			pixels: 0.0,
			blended: 0.0,
			light_pixels: 0.0,
			lit_pixels: 0.0,
			shadow_triangles: 0.0,
			parts: 0.0,
			frames: 0.0,
			groups: 0.0,
			part_draws: 0.0,
			emitters: 0.0,
			screen_pixels: 0.0,
			particles: 0.0,
			beams: 0.0,
			screens: 0.0,
			guis: 0.0,
			gui_triangles: 0.0,
			screen_draws: ScreenWork::default(),
			viewports: 0.0,
			names: 0.0,
			movers: 0.0,
			shadow_draws: 0.0,
			changes: 0.0,
			gpu_units: 0.0,
			cpu_ms: 0.0,
			gpu_ms: Some(0.0),
			ms: 0.0,
		}
	}
}

impl Work {
	pub fn empty_for(profile: &prices::Profile) -> Self {
		Self {
			gpu_ms: (profile.gpu_ms_per_unit.is_some() || profile.card.is_some()).then_some(0.0),
			..Self::default()
		}
	}

	pub fn add(&mut self, other: &Work) {
		self.draws += other.draws;
		self.triangles += other.triangles;
		self.pixels += other.pixels;
		self.blended += other.blended;
		self.light_pixels += other.light_pixels;
		self.lit_pixels += other.lit_pixels;
		self.shadow_triangles += other.shadow_triangles;
		self.parts += other.parts;
		self.frames += other.frames;
		self.groups += other.groups;
		self.part_draws += other.part_draws;
		self.emitters += other.emitters;
		self.screen_pixels += other.screen_pixels;
		self.particles += other.particles;
		self.beams += other.beams;
		self.screens += other.screens;
		self.guis += other.guis;
		self.gui_triangles += other.gui_triangles;
		self.screen_draws = self.screen_draws.with(&other.screen_draws, |a, b| a + b);
		self.viewports += other.viewports;
		self.names += other.names;
		self.movers += other.movers;
		self.shadow_draws += other.shadow_draws;
		self.changes += other.changes;
		self.gpu_units += other.gpu_units;
		self.cpu_ms += other.cpu_ms;
		self.gpu_ms = match (self.gpu_ms, other.gpu_ms) {
			(Some(a), Some(b)) => Some(a + b),
			_ => None,
		};
		self.ms += other.ms;
	}

	pub fn scaled(&self, by: f64) -> Work {
		Work {
			draws: self.draws * by,
			triangles: self.triangles * by,
			pixels: self.pixels * by,
			blended: self.blended * by,
			light_pixels: self.light_pixels * by,
			lit_pixels: self.lit_pixels * by,
			shadow_triangles: self.shadow_triangles * by,
			parts: self.parts * by,
			frames: self.frames * by,
			groups: self.groups * by,
			part_draws: self.part_draws * by,
			emitters: self.emitters * by,
			screen_pixels: self.screen_pixels * by,
			particles: self.particles * by,
			beams: self.beams * by,
			screens: self.screens * by,
			guis: self.guis * by,
			gui_triangles: self.gui_triangles * by,
			screen_draws: self.screen_draws.each(|count| count * by),
			viewports: self.viewports * by,
			names: self.names * by,
			movers: self.movers * by,
			shadow_draws: self.shadow_draws * by,
			changes: self.changes * by,
			gpu_units: self.gpu_units * by,
			cpu_ms: self.cpu_ms * by,
			gpu_ms: self.gpu_ms.map(|v| v * by),
			ms: self.ms * by,
		}
	}

	pub fn minus(&self, other: &Work) -> Work {
		let mut out = *self;
		out.add(&other.scaled(-1.0));
		out
	}

	/// Rounded for output: counts to 0.01, ms and gpuUnits to 1e-4 (the same run gives the same digits).
	pub fn rounded(&self) -> Work {
		let r = |value: f64, step: f64| (value / step).round() * step;
		Work {
			draws: r(self.draws, 0.01),
			triangles: r(self.triangles, 0.01),
			pixels: r(self.pixels, 0.01),
			blended: r(self.blended, 0.01),
			light_pixels: r(self.light_pixels, 0.01),
			lit_pixels: r(self.lit_pixels, 0.01),
			shadow_triangles: r(self.shadow_triangles, 0.01),
			parts: r(self.parts, 0.01),
			frames: r(self.frames, 0.01),
			groups: r(self.groups, 0.01),
			part_draws: r(self.part_draws, 0.01),
			emitters: r(self.emitters, 0.01),
			screen_pixels: r(self.screen_pixels, 0.01),
			particles: r(self.particles, 0.01),
			beams: r(self.beams, 0.01),
			screens: r(self.screens, 0.01),
			guis: r(self.guis, 0.01),
			gui_triangles: r(self.gui_triangles, 0.01),
			screen_draws: self.screen_draws.each(|count| r(count, 0.01)),
			viewports: r(self.viewports, 0.01),
			names: r(self.names, 0.01),
			movers: r(self.movers, 0.01),
			shadow_draws: r(self.shadow_draws, 0.01),
			changes: r(self.changes, 0.01),
			gpu_units: r(self.gpu_units, 1e-4),
			cpu_ms: r(self.cpu_ms, 1e-4),
			gpu_ms: self.gpu_ms.map(|v| r(v, 1e-4)),
			ms: r(self.ms, 1e-4),
		}
	}

	/// The prices applied for `profile`: CPU from the counts, GPU units recorded always, GPU ms and
	/// GPU wait share added only when the profile has GPU calibration (otherwise `gpu_ms` is `None`).
	fn priced(mut self, units: f64, profile: &prices::Profile) -> Work {
		self.gpu_units += units;
		self.cpu_ms += (self.draws - self.screen_draws.again) * profile.draw_ms
			+ self.screen_draws.ms(&profile.screens)
			+ self.triangles / 1000.0 * profile.kilo_triangle_ms
			+ self.parts * profile.part_ms
			+ self.frames * profile.frame_ms
			+ self.groups * profile.group_ms
			+ self.part_draws * profile.part_draw_ms
			+ self.emitters * profile.emitter_ms
			+ self.particles * profile.particle_ms
			+ self.beams * profile.beam_ms
			+ self.screens * profile.screens.view_ms
			+ self.guis * profile.gui_ms
			+ (self.gui_triangles - self.screen_draws.triangles) * profile.gui_triangle_ms
			+ self.viewports * profile.viewport_ms
			+ self.names * profile.name_ms
			+ self.movers * profile.mover_ms
			+ self.shadow_triangles * SHADOW_REDRAW_SHARE / 1000.0 * profile.kilo_triangle_ms;
		if let (Some(gpu_ms_per_unit), Some(gpu_to_frame)) = (profile.gpu_ms_per_unit, profile.gpu_to_frame) {
			let gpu_ms = self.gpu_ms.unwrap_or(0.0) + self.gpu_units * gpu_ms_per_unit;
			self.gpu_ms = Some(gpu_ms);
			self.ms = self.cpu_ms + gpu_ms * gpu_to_frame;
		} else {
			self.gpu_ms = profile.card.map(|card| card.ms(&self));
			self.ms = self.cpu_ms;
		}
		self
	}
}

/// What the draws of ScreenGuis cost a desktop's CPU by ([`prices::Screens`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenWork {
	/// Of `gui_triangles`, all of theirs.
	pub triangles: f64,
	/// Of the draws, those that look like one of the two before them.
	#[serde(skip_serializing_if = "is_zero")]
	pub again: f64,
	/// Those with rounded corners.
	#[serde(skip_serializing_if = "is_zero")]
	pub rounded: f64,
	/// The objects with a UIGradient.
	#[serde(skip_serializing_if = "is_zero")]
	pub gradients: f64,
	/// Of the triangles, those of backgrounds, of pictures and scroll bars, of letters, and of what joins no other draw.
	#[serde(skip_serializing_if = "is_zero")]
	pub plain_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub picture_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub letter_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub own_triangles: f64,
	/// Beside them, those that soften the edges of what is turned.
	#[serde(skip_serializing_if = "is_zero")]
	pub soft_triangles: f64,
	/// UIShadows, whose triangles are in none of the kinds above.
	#[serde(skip_serializing_if = "is_zero")]
	pub shadows: f64,
}

impl ScreenWork {
	/// One draw's: `hard` triangles and `soft` ones.
	fn of(draw: ScreenDraw, hard: f64, soft: f64) -> Self {
		let one = |counts: bool| f64::from(u8::from(counts));
		let of = |kind: QuadKind| if draw.kind == kind { hard } else { 0.0 };
		let shadow = draw.kind == QuadKind::Shadow;
		Self {
			triangles: hard,
			again: one(draw.again),
			rounded: one(draw.rounded),
			gradients: f64::from(draw.gradients),
			plain_triangles: of(QuadKind::Plain),
			picture_triangles: of(QuadKind::Picture),
			letter_triangles: of(QuadKind::Letters),
			own_triangles: of(QuadKind::Own),
			soft_triangles: if shadow { 0.0 } else { soft },
			shadows: if shadow { (hard + soft) / f64::from(2 * SHADOW.all) } else { 0.0 },
		}
	}

	/// Each count with the other's.
	fn with(&self, other: &ScreenWork, of: impl Fn(f64, f64) -> f64) -> ScreenWork {
		ScreenWork {
			triangles: of(self.triangles, other.triangles),
			again: of(self.again, other.again),
			rounded: of(self.rounded, other.rounded),
			gradients: of(self.gradients, other.gradients),
			plain_triangles: of(self.plain_triangles, other.plain_triangles),
			picture_triangles: of(self.picture_triangles, other.picture_triangles),
			letter_triangles: of(self.letter_triangles, other.letter_triangles),
			own_triangles: of(self.own_triangles, other.own_triangles),
			soft_triangles: of(self.soft_triangles, other.soft_triangles),
			shadows: of(self.shadows, other.shadows),
		}
	}

	fn each(&self, of: impl Fn(f64) -> f64) -> ScreenWork {
		self.with(self, |count, _| of(count))
	}

	fn is_empty(&self) -> bool {
		*self == ScreenWork::default()
	}

	/// All but the draws that look like none of the two before them and the view's own share.
	fn ms(&self, prices: &prices::Screens) -> f64 {
		self.again * prices.again_ms
			+ self.rounded * prices.rounded_ms
			+ self.gradients * prices.gradient_ms
			+ self.plain_triangles * prices.plain_ms
			+ self.picture_triangles * prices.picture_ms
			+ self.letter_triangles * prices.letters_ms
			+ self.own_triangles * prices.own_ms
			+ self.soft_triangles * prices.soft_ms
			+ self.shadows * prices.shadow_ms
	}
}

fn is_zero(value: &f64) -> bool {
	*value == 0.0
}

/// Adds to a view's work what its frame changed since the one before ([`super::motion`]): each part, emitter, picture, mesh and GUI that changed its own
/// share, the shadow maps drawn again and what any motion costs the view itself.
pub(crate) fn add_motion(view: &mut ViewWork, motion: &Motion, profile: &prices::Profile) {
	let one = Work { movers: 1.0, ..Work::empty_for(profile) }.priced(0.0, profile);
	for &part in &motion.moved {
		view.by_instance.entry(part).or_insert_with(|| Work::empty_for(profile)).add(&one);
	}
	let (shadows, lit) = (motion.shadows.draws as f64, motion.lit);
	let mut shared = Work { shadow_draws: shadows, ..Work::empty_for(profile) }.priced(0.0, profile);
	let mut once = if motion.shadows.draws == 0 { 0.0 } else { profile.shadows_ms };
	once += (shadows - lit.draws) * profile.shadow_draw_ms + lit.maps * profile.lamp_map_ms + lit.parts * profile.lamp_part_ms + lit.waiting * profile.lamp_waiting_ms;
	if motion.changes.iter().any(|&(_, change)| change == Change::Emitter) {
		once += profile.emitters_changed_ms;
	}
	if motion.changes.iter().any(|(gui, change)| *change == Change::Screen && motion.screens.contains_key(gui)) {
		once += profile.remake.frame_ms;
	}
	shared.cpu_ms += once;
	shared.ms += once;
	// (a GUI that draws nothing in this view costs nothing as it changes)
	let shown = |gui: Ref| view.by_instance.get(&gui).is_some_and(|work| work.draws > 0.0);
	let mut changed: Vec<(Ref, f64)> = Vec::with_capacity(motion.changes.len() + motion.viewports.len());
	for &(owner, change) in &motion.changes {
		let ms = match change {
			Change::Emitter => profile.emitter_changed_ms,
			Change::Picture => profile.picture_changed_ms,
			Change::Mesh => profile.mesh_changed_ms,
			Change::Fade => profile.faded_ms,
			// (one with no draw of its own can have joined another's; one that shows nothing is not among them)
			Change::Screen => {
				let Some(content) = motion.screens.get(&owner) else { continue };
				profile.remake.ms(content)
			}
			Change::Gui if !shown(owner) => continue,
			Change::Gui => profile.gui_changed_ms,
		};
		changed.push((owner, ms));
	}
	changed.extend(motion.viewports.iter().filter(|&&(gui, _)| shown(gui)).map(|&(gui, parts)| (gui, profile.viewport_changed_ms + f64::from(parts) * profile.viewport_part_ms)));
	for (owner, ms) in changed {
		let work = Work { changes: 1.0, cpu_ms: ms, ms, ..Work::empty_for(profile) };
		view.by_instance.entry(owner).or_insert_with(|| Work::empty_for(profile)).add(&work);
		view.total.add(&work);
	}
	if let (Some(card), Some(gpu_ms)) = (profile.card, shared.gpu_ms.as_mut()) {
		*gpu_ms += motion.shadows.triangles as f64 / 1e6 * card.shadow_triangle_ms;
	}
	view.by_instance.entry(Ref::none()).or_insert_with(|| Work::empty_for(profile)).add(&shared);
	view.total.add(&one.scaled(motion.moved.len() as f64));
	view.total.add(&shared);
}

/// The document in file order. The first instance at a repeated path owns that path.
fn file_order(document: &Document) -> Vec<Ref> {
	let dom = &document.dom;
	let mut stack = vec![dom.root_ref()];
	let mut order = Vec::new();
	while let Some(referent) = stack.pop() {
		let Some(instance) = dom.get_by_ref(referent) else { continue };
		if referent != dom.root_ref() {
			order.push(referent);
		}
		stack.extend(instance.children().iter().rev().copied());
	}
	order
}

/// Scene paths have no occurrence numbers. Keep all the lights at each path in file order, even those off at this moment.
struct ScenePaths {
	first: Arc<HashMap<String, Ref>>,
	lights: Vec<(Ref, String)>,
}

impl ScenePaths {
	fn new(document: &Document, order: &[Ref]) -> Self {
		let mut first = HashMap::new();
		let mut lights = Vec::new();
		for &referent in order {
			let path = document.path_of(referent);
			if document.dom.get_by_ref(referent).is_some_and(|instance| matches!(instance.class.as_str(), "PointLight" | "SpotLight" | "SurfaceLight")) {
				lights.push((referent, path.clone()));
			}
			first.entry(path).or_insert(referent);
		}
		Self { first: Arc::new(first), lights }
	}
}

/// The last frame's scene paths and numbered instance ids. Check the tree as it stands after playback.
/// Siblings can trade places without changing parents, and a child can change parents without changing walk order.
pub(super) struct FramePaths {
	order: Vec<Ref>,
	paths: ScenePaths,
	ids: InstanceIds,
}

impl FramePaths {
	fn matches(&self, document: &Document, order: &[Ref]) -> bool {
		let dom = &document.dom;
		self.order.as_slice() == order && order.iter().all(|&referent| {
			let Some(node) = dom.get_by_ref(referent) else { return false };
			let Some((parent, class, name)) = self.ids.info(referent) else { return false };
			let holder = if node.parent() == dom.root_ref() { Ref::none() } else { node.parent() };
			*parent == holder
				&& class.as_str() == node.class.as_str()
				&& name == &node.name
				&& self.ids.uid(referent) == dom.get_unique_id(referent).map(|id| id.to_string()).as_deref()
		})
	}
}

/// Which instance each thing that costs belongs to.
pub struct Owners {
	/// Per scene part: its instance.
	parts: Vec<Ref>,
	/// Instances by the path the scene names them by (the first of a repeated path, in file order).
	by_path: Arc<HashMap<String, Ref>>,
	/// Per light in the scene: its instance.
	lights: Vec<Ref>,
	/// Per analysis item of an emitter, beam, trail or GUI: its instance.
	effects: HashMap<usize, Ref>,
	/// The enabled full-screen features in Lighting (and the Terrain's Clouds): instance and class.
	pub features: Vec<(Ref, String)>,
	/// The Lighting's Sky instance, if any.
	pub sky: Option<Ref>,
}

impl Owners {
	/// `lent`: the scene draws another file's Lighting (`--lighting-from`), not the document's.
	pub fn new(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool) -> Self {
		Self::with_paths(document, scene, analysis, lent, &ScenePaths::new(document, &file_order(document)))
	}

	/// Only paths carry over. The scene, its effects, enabled lights and their settings all belong to this frame.
	pub(super) fn for_frame<'a>(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool, last: &'a mut Option<FramePaths>) -> (Self, &'a InstanceIds) {
		let order = file_order(document);
		if last.as_ref().is_some_and(|frame| !frame.matches(document, &order)) {
			*last = None;
		}
		let frame = last.get_or_insert_with(|| FramePaths { paths: ScenePaths::new(document, &order), order, ids: InstanceIds::new(document) });
		(Self::with_paths(document, scene, analysis, lent, &frame.paths), &frame.ids)
	}

	fn with_paths(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool, paths: &ScenePaths) -> Self {
		let dom = &document.dom;
		let by_path = Arc::clone(&paths.first);
		// the enabled lights at each path (the scene reads enabled lights only: scene::extract::read_light)
		let mut lights_by_path: HashMap<&str, Vec<Ref>> = HashMap::new();
		for (referent, path) in &paths.lights {
			if dom.get_by_ref(*referent).is_some_and(|instance| props::bool(instance, "Enabled", true)) {
				lights_by_path.entry(path.as_str()).or_default().push(*referent);
			}
		}
		// an instance by a scene path: a legacy effect's (`Torch.Fire#flame`) is its instance's
		let by_scene_path = |path: &str| by_path.get(path.split('#').next().unwrap_or(path)).copied();
		let live = |referent: Ref| (!referent.is_none() && dom.get_by_ref(referent).is_some()).then_some(referent);
		// effects: the scene keeps each one's instance (a legacy effect's by its path)
		let mut effects = HashMap::new();
		for (&index, emitter) in &analysis.emitters {
			if let Some(referent) = emitter.emitter.referent.and_then(live).or_else(|| by_scene_path(&emitter.emitter.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, beam) in &analysis.beams {
			if let Some(referent) = live(beam.referent).or_else(|| by_scene_path(&beam.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, trail) in &analysis.trails {
			if let Some(referent) = live(trail.referent).or_else(|| by_scene_path(&trail.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, item) in &analysis.gui_items {
			if let Some(referent) = live(item.gui) {
				effects.insert(index, referent);
			}
		}
		// lights keep no instance: among the enabled ones at the light's path, the one with its
		// Brightness, Range and Shadows, else the next not yet taken
		let mut lights = vec![Ref::none(); scene.lights.len()];
		let mut taken: std::collections::HashSet<Ref> = std::collections::HashSet::new();
		for (index, light) in scene.lights.iter().enumerate() {
			let Some(candidates) = lights_by_path.get(light.path.as_str()) else { continue };
			let same = |referent: &&Ref| {
				dom.get_by_ref(**referent).is_some_and(|instance| {
					(props::f32(instance, "Brightness", 1.0) - light.brightness).abs() < 1e-4 && (props::f32(instance, "Range", 8.0) - light.range).abs() < 1e-4 && props::bool(instance, "Shadows", false) == light.shadows
				})
			};
			let pick = candidates.iter().filter(|referent| !taken.contains(*referent)).find(same).or_else(|| candidates.iter().find(|referent| !taken.contains(*referent))).or(candidates.first());
			if let Some(&referent) = pick {
				taken.insert(referent);
				lights[index] = referent;
			}
		}
		let parts = scene.parts.iter().map(|part| part.referent.or_else(|| by_path.get(&part.path).copied()).unwrap_or_else(Ref::none)).collect();
		let mut features = Vec::new();
		let mut sky = None;
		let enabled = |instance: &rbx_dom_weak::Instance| props::bool(instance, "Enabled", true);
		if lent {
			// another file's Lighting draws: its effects as the scene holds them, owned by no instance here
			use crate::scene::environment::PostEffect;
			for effect in &scene.environment.effects {
				let class = match effect {
					PostEffect::Bloom { .. } => "BloomEffect",
					PostEffect::ColorCorrection { .. } => "ColorCorrectionEffect",
					PostEffect::ColorGrading { .. } => "ColorGradingEffect",
					PostEffect::SunRays { .. } => "SunRaysEffect",
					PostEffect::DepthOfField { .. } => "DepthOfFieldEffect",
					PostEffect::Blur { .. } => "BlurEffect",
				};
				features.push((Ref::none(), class.to_string()));
			}
			if scene.environment.atmosphere.is_some() {
				features.push((Ref::none(), "Atmosphere".to_string()));
			}
			if scene.environment.clouds.is_some() {
				features.push((Ref::none(), "Clouds".to_string()));
			}
			return Self { parts, by_path, lights, effects, features, sky };
		}
		if let Some(lighting) = document.lighting.and_then(|referent| dom.get_by_ref(referent)) {
			for &child in lighting.children() {
				let Some(instance) = dom.get_by_ref(child) else { continue };
				if instance.class == "Sky" && sky.is_none() {
					sky = Some(child);
				}
				if feature_units(&instance.class).is_some() && enabled(instance) {
					features.push((child, instance.class.to_string()));
				}
			}
		}
		if scene.environment.clouds.is_some()
			&& let Some(clouds) = document.clouds()
		{
			features.push((clouds, "Clouds".into()));
		}
		features.sort_by_key(|(referent, _)| document.path_of(*referent));
		Self { parts, by_path, lights, effects, features, sky }
	}

	/// The instance of an analysis item (a part's, or an effect's by its place among same-named ones).
	pub fn item(&self, analysis: &Analysis, index: usize) -> Ref {
		let item = &analysis.items[index];
		if let Some(part) = item.part
			&& matches!(item.kind, Kind::Part | Kind::Decal | Kind::Texture)
		{
			return self.parts.get(part).copied().unwrap_or_else(Ref::none);
		}
		if let Some(referent) = self.effects.get(&index) {
			return *referent;
		}
		// a legacy effect's path names its instance before the `#`
		self.by_path.get(item.path.split('#').next().unwrap_or(&item.path)).copied().unwrap_or_else(Ref::none)
	}

	pub fn part(&self, index: usize) -> Ref {
		self.parts.get(index).copied().unwrap_or_else(Ref::none)
	}

	pub fn light(&self, index: usize) -> Ref {
		self.lights.get(index).copied().unwrap_or_else(Ref::none)
	}
}

/// One view's work by instance (Ref::none(): what no instance owns, the shared passes).
#[derive(Clone, Debug, Default)]
pub struct ViewWork {
	pub name: String,
	pub by_instance: HashMap<Ref, Work>,
	pub total: Work,
}

/// What a quality draws of the sun's shadows, given the place's Lighting.
pub fn sun_shadows(scene: &Scene, quality: &Quality) -> bool {
	quality.sun_shadows && scene.environment.global_shadows
}

/// A view's work by instance.
#[allow(clippy::too_many_arguments)]
pub fn view(scene: &Scene, analysis: &Analysis, owners: &Owners, ids: &InstanceIds, view: &ViewCost, camera: &Camera, pixels: Option<&ViewPixels>, preset: &Preset, quality: &Quality) -> ViewWork {
	let mut work: HashMap<Ref, Work> = HashMap::new();
	let mut units: HashMap<Ref, f64> = HashMap::new();
	// draw calls: each batch's shared among the copies it lists (a queued item lists once per pass)
	for batch in &view.batches {
		if batch.items.is_empty() {
			continue;
		}
		let share = batch.draws as f64 / batch.items.len() as f64;
		let of_parts = preset.uses_desktop_pricing() && matches!(batch.kind, Kind::Part | Kind::Decal | Kind::Texture);
		for &index in &batch.items {
			let entry = work.entry(owners.item(analysis, index)).or_default();
			entry.draws += share;
			if of_parts {
				entry.part_draws += share;
			}
		}
	}
	for &(index, _, triangles) in &view.drawn {
		let entry = work.entry(owners.item(analysis, index as usize)).or_default();
		entry.triangles += triangles as f64;
		// (two triangles a particle)
		if analysis.items[index as usize].kind == Kind::Emitter {
			entry.particles += triangles as f64 / 2.0;
		}
		if let Some(gui) = analysis.gui_items.get(&(index as usize)) {
			let hard = triangles.saturating_sub(gui.soft.into()) as f64;
			entry.gui_triangles += hard;
			entry.viewports += f64::from(gui.viewports);
			if preset.uses_desktop_pricing() && let Some(draw) = gui.screen {
				entry.screen_draws = entry.screen_draws.with(&ScreenWork::of(draw, hard, gui.soft.into()), |a, b| a + b);
			}
		}
		if let Some(&(_, bar)) = analysis.name_tags.get(&(index as usize)) {
			entry.gui_triangles += triangles as f64;
			entry.names += f64::from(u8::from(!bar));
		}
	}
	// a wall takes an emitter's or a beam's draw away, not what making it costs
	for &index in &view.hidden {
		let item = &analysis.items[index as usize];
		if item.kind == Kind::Emitter {
			work.entry(owners.item(analysis, index as usize)).or_default().particles += item.triangles.first().copied().unwrap_or(0) as f64 / 2.0;
		}
	}
	let in_view = || view.drawn.iter().map(|&(index, _, _)| index as usize).chain(view.hidden.iter().map(|&index| index as usize));
	// the copies of a batch in one cell are one group, whose cost they share; what draws alone is one by itself
	let group_of = |index: usize| {
		let item = &analysis.items[index];
		matches!(item.kind, Kind::Part | Kind::Decal | Kind::Texture).then(|| (item.label.ok_or(index), crate::lod::group_cell(item.center)))
	};
	let mut groups: HashMap<_, usize> = HashMap::new();
	for group in in_view().filter_map(group_of) {
		*groups.entry(group).or_default() += 1;
	}
	// (a GUI once, however many draws it takes)
	let mut guis = std::collections::HashSet::new();
	for index in in_view() {
		let entry = work.entry(owners.item(analysis, index)).or_default();
		match analysis.items[index].kind {
			Kind::Billboard | Kind::Surface => entry.guis += f64::from(u8::from(analysis.gui_items.get(&index).is_some_and(|item| guis.insert(item.gui)))),
			Kind::Emitter => entry.emitters += 1.0,
			Kind::Beam | Kind::Trail => entry.beams += 1.0,
			_ => entry.groups += group_of(index).map_or(0.0, |group| 1.0 / groups[&group] as f64),
		}
	}
	let whole = work.entry(Ref::none()).or_default();
	whole.frames = 1.0;
	whole.screens = f64::from(u8::from(view.drawn.iter().any(|&(index, _, _)| analysis.items[index as usize].kind == Kind::ScreenGui)));
	if preset.uses_desktop_pricing() {
		whole.screen_pixels = preset.width as f64 * preset.height as f64;
	}
	// the shared passes: the particle pass, the sky's faces and the clouds' draws
	for (pass, count) in &view.passes {
		let owner = match pass {
			Pass::Sky => owners.sky.unwrap_or_else(Ref::none),
			Pass::Particles | Pass::Cloud | Pass::GenericPostProcess => Ref::none(),
			_ => continue,
		};
		let entry = work.entry(owner).or_default();
		entry.draws += count.draws as f64;
		entry.triangles += count.triangles as f64;
	}
	// every part in the place, each frame
	for index in 0..scene.parts.len() {
		work.entry(owners.part(index)).or_default().parts += 1.0;
	}
	// sun shadows: casters within the reach the renderer gives the level (render::sun_reach), at full detail (Studio draws a mesh's
	// shadow at full detail)
	let reach = crate::quality::Quality::for_environment(quality.level, &scene.environment).sun_shadows.filter(|_| scene.environment.sun_shadow_maps);
	if let Some(reach) = reach.filter(|_| sun_shadows(scene, quality)) {
		for item in analysis.items.iter().filter(|item| item.kind == Kind::Part && !item.transparent) {
			let Some(part) = item.part.and_then(|index| scene.parts.get(index).map(|part| (index, part))) else { continue };
			if !part.1.cast_shadow || crate::lod::box_distance(camera.stand(), item.bounds.0, item.bounds.1) > reach.gone {
				continue;
			}
			work.entry(owners.part(part.0)).or_default().shadow_triangles += item.triangles[0] as f64;
		}
	}
	if let Some(pixels) = pixels {
		let scale = (preset.width as f64 * preset.height as f64) / (pixels.width as f64 * pixels.height as f64).max(1.0);
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_pixels.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			let owner = owners.part(part);
			work.entry(owner).or_default().pixels += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.part_units.get(&part).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_blended.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			let owner = owners.part(part);
			work.entry(owner).or_default().blended += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.part_blended_units.get(&part).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_light_pixels.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			work.entry(owners.part(part)).or_default().lit_pixels += count as f64 * scale;
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.effect_blended.iter().collect();
		sorted.sort();
		for (&item, &count) in sorted {
			let owner = owners.item(analysis, item);
			work.entry(owner).or_default().blended += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.effect_units.get(&item).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.light_pixels.iter().collect();
		sorted.sort();
		for (&light, &count) in sorted {
			let owner = owners.light(light);
			work.entry(owner).or_default().light_pixels += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.light_units.get(&light).copied().unwrap_or(0.0);
		}
		*units.entry(owners.sky.unwrap_or_else(Ref::none)).or_default() += pixels.sky_units;
	}
	for (owner, class) in &owners.features {
		// Roblox draws no bloom below quality 6 (measured, prices::Quality)
		if class == "BloomEffect" && !quality.bloom {
			continue;
		}
		*units.entry(*owner).or_default() += feature_units(class).unwrap_or(0.0);
	}
	let profile = prices::Profile::for_preset(preset).counted(pixels.is_some());
	let mut by_instance = HashMap::new();
	let mut total = Work::empty_for(&profile);
	let key_of = |referent: &Ref| ids.id(*referent).unwrap_or(SHARED);
	let mut keys: Vec<Ref> = work.keys().chain(units.keys()).copied().collect();
	keys.sort_by_key(key_of);
	keys.dedup();
	// summed in a fixed order (by id), so the same run gives the same digits
	for key in keys {
		let priced = work.get(&key).copied().unwrap_or_default().priced(units.get(&key).copied().unwrap_or(0.0), &profile);
		if by_instance.insert(key, priced).is_none() {
			total.add(&priced);
		}
	}
	ViewWork { name: view.name.clone(), by_instance, total }
}

/// One instance's line in the tree.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
	pub id: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub uid: Option<String>,
	pub class: String,
	pub name: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub parent: Option<String>,
	/// Its own work and all of its descendants', averaged over the views.
	pub mean: Work,
	/// The view where it costs most, and its work there.
	pub worst_view: String,
	pub worst: Work,
	/// Views in which it draws or shades anything.
	pub views: u32,
	/// Instances under it (itself included) that cost anything.
	pub leaves: u32,
}

/// The tree's id for what no instance owns.
pub const SHARED: &str = "(shared passes)";

/// Every instance that costs anything in some view, and each of its ancestors, with its subtree's work
/// averaged over the views and at its worst view; sorted by mean ms, ties by id.
pub fn tree(ids: &InstanceIds, views: &[ViewWork]) -> Vec<Node> {
	// per id: work per view (the subtree's), leaves
	let mut sums: BTreeMap<String, (Vec<Work>, Ref, u32)> = BTreeMap::new();
	let count = views.len();
	for (view_index, view) in views.iter().enumerate() {
		let mut leaves: Vec<(&Ref, &Work)> = view.by_instance.iter().collect();
		leaves.sort_by_key(|(referent, _)| ids.id(**referent).unwrap_or(SHARED).to_string());
		for (&referent, work) in leaves {
			// the instance and every ancestor
			let mut current = referent;
			loop {
				let id = if current.is_none() { SHARED.to_string() } else { ids.id(current).map(str::to_string).unwrap_or_else(|| SHARED.to_string()) };
				let entry = sums.entry(id).or_insert_with(|| (vec![Work::default(); count], current, 0));
				entry.0[view_index].add(work);
				let parent = ids.info(current).map(|info| info.0).unwrap_or_else(Ref::none);
				if current.is_none() || parent.is_none() {
					break;
				}
				current = parent;
			}
		}
	}
	// leaves: instances that cost anything themselves, counted up their ancestors
	let mut own: BTreeMap<String, Ref> = BTreeMap::new();
	for view in views {
		for (&referent, work) in &view.by_instance {
			if work.ms > 0.0 || work.gpu_units > 0.0 || work.draws > 0.0 || work.pixels > 0.0 {
				own.insert(if referent.is_none() { SHARED.to_string() } else { ids.id(referent).unwrap_or(SHARED).to_string() }, referent);
			}
		}
	}
	for &referent in own.values() {
		let mut current = referent;
		loop {
			let id = if current.is_none() { SHARED.to_string() } else { ids.id(current).unwrap_or(SHARED).to_string() };
			if let Some(entry) = sums.get_mut(&id) {
				entry.2 += 1;
			}
			let parent = ids.info(current).map(|info| info.0).unwrap_or_else(Ref::none);
			if current.is_none() || parent.is_none() {
				break;
			}
			current = parent;
		}
	}
	let uncalibrated_gpu = views.iter().any(|view| view.total.gpu_ms.is_none());
	// (a desktop's ms holds no GPU work: what ties on it goes by gpuUnits)
	let by_units = uncalibrated_gpu || views.iter().any(|view| view.total.screen_pixels > 0.0);
	let mut nodes: Vec<Node> = sums
		.into_iter()
		.map(|(id, (per_view, referent, leaves))| {
			let mut mean = Work::default();
			for work in &per_view {
				mean.add(work);
			}
			let mut mean = mean.scaled(1.0 / count.max(1) as f64);
			let (worst_index, mut worst) = per_view.iter().enumerate().fold((0, Work::default()), |best, (index, work)| {
				if work.ms > best.1.ms || (by_units && work.ms == best.1.ms && work.gpu_units > best.1.gpu_units) {
					(index, *work)
				} else {
					best
				}
			});
			if uncalibrated_gpu {
				mean.gpu_ms = None;
				worst.gpu_ms = None;
			}
			let in_view = per_view.iter().filter(|work| work.draws > 0.0 || work.pixels > 0.0 || work.blended > 0.0).count() as u32;
			let info = ids.info(referent);
			Node {
				uid: ids.uid(referent).map(str::to_string),
				class: info.map(|info| info.1.clone()).unwrap_or_default(),
				name: info.map(|info| info.2.clone()).unwrap_or_else(|| id.clone()),
				parent: info.and_then(|info| (!info.0.is_none()).then(|| ids.id(info.0).map(str::to_string)).flatten()),
				id,
				mean: mean.rounded(),
				worst_view: views.get(worst_index).map(|view| view.name.clone()).unwrap_or_default(),
				worst: worst.rounded(),
				views: in_view,
				leaves,
			}
		})
		.collect();
	nodes.sort_by(|a, b| {
		let ord = b.mean.ms.total_cmp(&a.mean.ms);
		if by_units {
			ord.then_with(|| b.mean.gpu_units.total_cmp(&a.mean.gpu_units)).then_with(|| a.id.cmp(&b.id))
		} else {
			ord.then_with(|| a.id.cmp(&b.id))
		}
	});
	nodes
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;

	#[test]
	fn frame_paths_follow_parents_sibling_order_and_live_lights() {
		let mut model = ModelBuilder::new("Map");
		let holder = model.part(&PartSpec { name: "A.B".into(), ..Default::default() });
		let light = |class, on: bool| InstanceBuilder::new(class).with_name("Lamp").with_property("Enabled", on);
		let a = model.child(holder, light("PointLight", true));
		let b = model.child(holder, light("SpotLight", false));
		let root = model.model;
		let mut document = model.into_document();
		let playback: crate::scene::Playback = serde_json::from_value(serde_json::json!({
			"actions": [
				{"at": 1, "target": "Map", "class": "PointLight", "set": {"Enabled": false}},
				{"at": 1, "target": "Map", "class": "SpotLight", "set": {"Enabled": true}},
				{"at": 2, "target": "Map", "class": "SpotLight", "parent": "Map"},
				{"at": 3, "target": "Map", "class": "SpotLight", "parent": ""}
			]
		})).unwrap();
		let mut last = None;
		let mut frame = |document: &mut Document, time| {
			let undo = playback.resolve_at(document, time).unwrap().apply_state(document).unwrap();
			let scene = crate::scene::extract::extract(document);
			let meshes = crate::cost::meshes::Meshes { stats: HashMap::new(), missing: Vec::new(), absent: Default::default() };
			let analysis = Analysis::new_with_meshes(&scene, document, crate::cost::undrawn(&scene, document), meshes, &Default::default(), &Default::default(), &HashMap::new(), None, &mut Default::default());
			let (owners, ids) = Owners::for_frame(document, &scene, &analysis, true, &mut last);
			let cold = Owners::new(document, &scene, &analysis, true);
			let fresh = InstanceIds::new(document);
			assert_eq!(owners.by_path, cold.by_path);
			assert_eq!(owners.lights, cold.lights);
			assert_eq!(ids.all().count(), fresh.all().count());
			for (referent, id) in fresh.all() {
				assert_eq!(ids.id(referent), Some(id));
				assert_eq!(ids.info(referent), fresh.info(referent));
				assert_eq!(ids.uid(referent), fresh.uid(referent));
			}
			let id = ids.id(b).map(str::to_string);
			undo.restore(document);
			(owners, id)
		};
		let path = r#"Map["A.B"].Lamp"#;
		let (first, id) = frame(&mut document, 0.0);
		assert_eq!(first.by_path[path], a);
		assert_eq!(id.as_deref(), Some(r#"Map["A.B"].Lamp[2]"#));
		let (switched, _) = frame(&mut document, 1.0);
		assert!(Arc::ptr_eq(&first.by_path, &switched.by_path));
		assert_eq!((first.light(0), switched.light(0)), (a, b));
		// Moving the last child up one level leaves the same walk order.
		assert_eq!(frame(&mut document, 2.0).1.as_deref(), Some("Map.Lamp"));
		assert_eq!(frame(&mut document, 3.0).1, None);
		let (again, _) = frame(&mut document, 0.0);
		assert_eq!(again.light(0), a);
		// Same parents, opposite occurrence numbers and first owner.
		document.dom.transfer_within(a, root);
		document.dom.transfer_within(a, holder);
		let (reversed, id) = frame(&mut document, 0.0);
		assert_eq!(reversed.by_path[path], b);
		assert_eq!(id.as_deref(), Some(r#"Map["A.B"].Lamp[1]"#));
		document.dom.get_by_ref_mut(holder).unwrap().name = "Renamed".into();
		assert_eq!(frame(&mut document, 0.0).1.as_deref(), Some("Map.Renamed.Lamp[1]"));
	}

	#[test]
	fn tree_order_uses_id_tiebreak_when_calibrated_and_gpu_units_when_uncalibrated() {
		let mut model = ModelBuilder::new("Map");
		let alpha = model.part(&PartSpec { name: "Alpha".into(), ..Default::default() });
		let beta = model.part(&PartSpec { name: "Beta".into(), ..Default::default() });
		let gamma = model.part(&PartSpec { name: "Gamma".into(), ..Default::default() });
		let document = model.into_document();
		let ids = InstanceIds::new(&document);

		let make_work = |ms: f64, gpu_units: f64, gpu_ms: Option<f64>| Work {
			draws: 1.0,
			gpu_units,
			cpu_ms: ms,
			gpu_ms,
			ms,
			..Default::default()
		};

		// Calibrated run (phone / default): Alpha and Beta tie on rounded ms (0.0302) while Beta
		// has higher gpu_units; calibrated tree preserves id order (Alpha before Beta).
		let mut cal_by = HashMap::new();
		cal_by.insert(alpha, make_work(0.03021, 0.10, Some(0.01)));
		cal_by.insert(beta, make_work(0.03024, 0.80, Some(0.01)));
		cal_by.insert(gamma, make_work(0.03022, 0.80, Some(0.01)));
		let cal_view = ViewWork { name: "v1".into(), total: make_work(0.0907, 1.70, Some(0.03)), by_instance: cal_by };
		let cal_tree = tree(&ids, &[cal_view]);
		let cal_ids: Vec<&str> = cal_tree.iter().map(|n| n.id.as_str()).collect();
		assert_eq!(cal_ids, vec!["Map", "Map.Alpha", "Map.Beta", "Map.Gamma"]);

		// Uncalibrated GPU run (--preset desktop, gpu_ms = None): ties on ms break by gpu_units
		// descending so pure GPU work rises above lower-GPU items, then id ascending.
		let mut desk_by = HashMap::new();
		desk_by.insert(alpha, make_work(0.03021, 0.10, None));
		desk_by.insert(beta, make_work(0.03024, 0.80, None));
		desk_by.insert(gamma, make_work(0.03022, 0.80, None));
		let desk_view = ViewWork { name: "v1".into(), total: make_work(0.0907, 1.70, None), by_instance: desk_by };
		let desk_tree = tree(&ids, &[desk_view]);
		let desk_ids: Vec<&str> = desk_tree.iter().map(|n| n.id.as_str()).collect();
		assert_eq!(desk_ids, vec!["Map", "Map.Beta", "Map.Gamma", "Map.Alpha"]);
	}

	/// Of a Terrain's Clouds the enabled ones are charged, whichever comes first and whatever they are named: those the scene draws.
	#[test]
	fn the_clouds_that_draw_are_charged() {
		for (first, second) in [("Clouds", "Clouds"), ("A", "B"), ("B", "A")] {
			for drawn in [0, 1] {
				let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
				let root = dom.root_ref();
				dom.insert(root, InstanceBuilder::new("Lighting"));
				let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
				let terrain = dom.insert(workspace, InstanceBuilder::new("Terrain"));
				let clouds = [first, second].map(|name| dom.insert(terrain, InstanceBuilder::new("Clouds").with_name(name)));
				dom.get_by_ref_mut(clouds[1 - drawn]).unwrap().properties.insert("Enabled".into(), false.into());
				let document = Document::new(dom);
				let scene = crate::scene::extract::extract(&document);
				let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
				let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
				let owners = Owners::new(&document, &scene, &analysis, false);
				assert_eq!(owners.features, [(clouds[drawn], "Clouds".to_string())], "{first}, {second}: {drawn}");
			}
		}
	}

	/// A caster is charged as far off as the level's shadow maps reach and no further: 587.5 studs at 21, 84 at 14.
	#[test]
	fn casters_are_charged_as_far_as_the_levels_shadows_reach() {
		let mut model = ModelBuilder::new("Map");
		for z in [50.0, 450.0, 620.0] {
			model.part(&PartSpec { name: format!("At{z}"), cframe: glam::Affine3A::from_translation(glam::Vec3::new(0.0, 0.0, -z)), size: glam::Vec3::splat(4.0), ..Default::default() });
		}
		let document = model.into_document();
		let mut scene = crate::scene::extract::extract(&document);
		let ids = InstanceIds::new(&document);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
		let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
		let owners = Owners::new(&document, &scene, &analysis, false);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 60.0 }.place(None, 320, 180);
		let options = crate::cost::CostOptions::default();
		let cost = analysis.view("front", &camera, 320.0 / 180.0, &options);
		let mut charged = |level: u32, maps: bool| -> Vec<bool> {
			scene.environment.sun_shadow_maps = maps;
			let work = view(&scene, &analysis, &owners, &ids, &cost, &camera, None, &Preset::custom(320, 180, level), &Quality::of_scale(level, None, false));
			["At50", "At450", "At620"].map(|name| work.by_instance.get(&ids.resolve(&format!("Map.{name}")).unwrap()).is_some_and(|work| work.shadow_triangles > 0.0)).to_vec()
		};
		assert_eq!(charged(21, true), [true, true, false]);
		assert_eq!(charged(14, true), [true, false, false]);
		assert_eq!(charged(21, false), [false; 3]);
	}

	/// Views of five maps, 26 to 5,268 parts: their counts here and the render CPU ms measured in client 0.751, what a view adds to nothing as read
	/// (notes/cost.md "Desktop prices"); among them those the prices miss by the most of their maps (map A's south by 12 %, map E's west by 11 %).
	#[test]
	fn desktop_prices_land_on_the_measured_views() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (name, draws, part_draws, parts, groups, emitters, particles, beams, measured) in [
			("map A, south", 29.0, 8.0, 745.0, 10.0, 9.0, 407.0, 12.0, 1.84),
			("map A, north", 57.0, 22.0, 745.0, 91.0, 72.0, 3230.0, 87.0, 2.86),
			("map B, west", 33.0, 6.0, 26.0, 10.0, 14.0, 2188.0, 13.0, 2.07),
			("map B, east", 9.0, 3.0, 26.0, 4.0, 4.0, 12.0, 2.0, 1.30),
			("map C, second west", 21.0, 8.0, 488.0, 14.0, 8.0, 819.0, 7.0, 1.56),
			("map C, west", 126.0, 25.0, 488.0, 78.0, 61.0, 3390.0, 43.0, 2.60),
			("map D, south", 69.0, 45.0, 1943.0, 35.0, 8.0, 1348.0, 16.0, 1.99),
			("map D, second south", 15.0, 11.0, 1943.0, 13.0, 2.0, 5.0, 2.0, 1.51),
			("map E, east", 153.0, 103.0, 5268.0, 306.0, 38.0, 858.0, 17.0, 2.54),
			("map E, west", 204.0, 130.0, 5268.0, 1151.0, 194.0, 6415.0, 109.0, 4.76),
		] {
			let ms = Work { frames: 1.0, draws, part_draws, parts, groups, emitters, particles, beams, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.13, "{name}: {ms:.2} ms, measured {measured}");
		}
	}

	/// What ScreenGuis add to a view at rest: by their draws, those of them that look like one of the two before them, the triangles of their backgrounds,
	/// pictures and letters and of what draws alone, those that soften edges, the objects with a UIGradient and the draws with rounded corners.
	fn screens_ms([draws, again, plain, picture, letter, own, soft, gradients, rounded]: [f64; 9]) -> f64 {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let triangles = plain + picture + letter + own;
		let screen_draws = ScreenWork { triangles, again, rounded, gradients, plain_triangles: plain, picture_triangles: picture, letter_triangles: letter, own_triangles: own, soft_triangles: soft, shadows: 0.0 };
		Work { screens: 1.0, draws, triangles: triangles + soft, gui_triangles: triangles, screen_draws, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms
	}

	/// Grids of one kind against a view of nothing in client 0.751, each the mean of up to nine readings (notes/cost.md "What interface costs"): a thousand
	/// draws cost little where each looks like the last or the one before it.
	#[test]
	fn grids_at_rest_cost_by_the_looks_of_their_draws() {
		for (name, counts, measured) in [
			("2,000 frames", [1.0, 0.0, 4000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.285f64),
			("500 frames", [1.0, 0.0, 1000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.1),
			("1,000 of one picture", [1.0, 0.0, 0.0, 2000.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.28),
			("1,000 of two pictures in turn", [1000.0, 998.0, 0.0, 2000.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.38),
			("300 of one picture", [1.0, 0.0, 0.0, 600.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.114),
			("300 of two pictures in turn", [300.0, 298.0, 0.0, 600.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.136),
			("400 texts of 26 letters", [5.0, 4.0, 0.0, 0.0, 20800.0, 0.0, 0.0, 0.0, 0.0], 1.997),
			("400 texts of 5 letters", [1.0, 0.0, 0.0, 0.0, 4000.0, 0.0, 0.0, 0.0, 0.0], 0.375),
			("77 texts of 26 letters", [1.0, 0.0, 0.0, 0.0, 4004.0, 0.0, 0.0, 0.0, 0.0], 0.407),
			("800 texts of a letter", [1.0, 0.0, 0.0, 0.0, 1600.0, 0.0, 0.0, 0.0, 0.0], 0.172),
			("a text of 2,000 letters", [1.0, 0.0, 0.0, 0.0, 3932.0, 0.0, 0.0, 0.0, 0.0], 0.428),
			("200 texts of 26 letters, outlined", [11.0, 10.0, 0.0, 0.0, 52000.0, 0.0, 0.0, 0.0, 0.0], 4.94),
			("200 texts of 26 letters with a UIStroke", [5.0, 4.0, 0.0, 0.0, 20800.0, 0.0, 0.0, 0.0, 0.0], 2.141),
			("500 frames, 400 with corners", [400.0, 399.0, 1000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 400.0], 0.214),
			("500 frames with a UIStroke", [1000.0, 998.0, 1000.0, 0.0, 0.0, 4000.0, 0.0, 0.0, 0.0], 0.376),
			("500 frames with a UIGradient", [500.0, 499.0, 1000.0, 0.0, 0.0, 0.0, 0.0, 500.0, 0.0], 0.296),
			("500 frames that clip one each", [1000.0, 999.0, 2000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.229),
		] {
			let ms = screens_ms(counts);
			assert!((ms / measured - 1.0).abs() < 0.1, "{name}: {ms:.3} ms, measured {measured}");
		}
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (shadows, draws, measured) in [(50.0, 1.0, 0.1f64), (200.0, 2.0, 0.33)] {
			let screen_draws = ScreenWork { triangles: 16.0 * shadows, shadows, ..Default::default() };
			let ms = Work { screens: 1.0, draws, triangles: 108.0 * shadows, gui_triangles: 16.0 * shadows, screen_draws, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.05, "{shadows} UIShadows: {ms:.3} ms, measured {measured}");
		}
	}

	/// The screens of seven moments of a game, rebuilt and put in and out of a view of nothing in client 0.751, at 1920 x 1080 and six of them at 1280 x 720:
	/// the mean of two to seven readings each, of which two lie 12 to 24 us apart.
	#[test]
	fn a_games_screens_at_rest_land_on_what_they_add() {
		let large = [
			("ultimate 1", [133.0, 58.0, 72.0, 150.0, 530.0, 288.0, 24.0, 52.0, 22.0], 0.203f64),
			("fight 2", [198.0, 42.0, 68.0, 280.0, 654.0, 512.0, 192.0, 53.0, 27.0], 0.249),
			("fight 3", [159.0, 39.0, 54.0, 232.0, 188.0, 416.0, 0.0, 48.0, 23.0], 0.199),
			("ultimate 2", [175.0, 39.0, 62.0, 240.0, 506.0, 496.0, 112.0, 45.0, 24.0], 0.237),
			("ultimate 3", [249.0, 72.0, 68.0, 1168.0, 506.0, 880.0, 3808.0, 48.0, 27.0], 0.431),
			("ultimate 4", [208.0, 60.0, 64.0, 598.0, 510.0, 784.0, 1560.0, 46.0, 25.0], 0.305),
			("ultimate 5", [208.0, 60.0, 64.0, 846.0, 510.0, 784.0, 2448.0, 46.0, 25.0], 0.355),
		];
		let small = [
			("ultimate 1", [17.0, 6.0, 10.0, 26.0, 242.0, 32.0, 0.0, 3.0, 2.0], 0.086f64),
			("fight 2", [63.0, 7.0, 24.0, 88.0, 456.0, 176.0, 192.0, 11.0, 7.0], 0.116),
			("fight 3", [27.0, 3.0, 20.0, 24.0, 0.0, 144.0, 0.0, 8.0, 6.0], 0.06),
			("ultimate 3", [96.0, 17.0, 26.0, 240.0, 328.0, 208.0, 792.0, 13.0, 8.0], 0.186),
			("ultimate 4", [67.0, 9.0, 26.0, 90.0, 328.0, 208.0, 192.0, 13.0, 8.0], 0.159),
			("ultimate 5", [67.0, 9.0, 26.0, 90.0, 328.0, 208.0, 112.0, 13.0, 8.0], 0.124),
		];
		let (mut priced, mut read) = (0.0, 0.0);
		for (name, counts, measured) in large {
			let ms = screens_ms(counts);
			assert!((ms / measured - 1.0).abs() < 0.1, "{name}: {ms:.3} ms, measured {measured}");
			(priced, read) = (priced + ms, read + measured);
		}
		assert!((priced / read - 1.0).abs() < 0.01, "{priced:.3} ms in all, measured {read:.3}");
		for (name, counts, measured) in small {
			let ms = screens_ms(counts);
			assert!((ms - measured).abs() < 0.037, "{name} at 1280 x 720: {ms:.3} ms, measured {measured}");
		}
	}

	/// What a frame costs more in which one ScreenGui with that content is made again.
	fn again_ms(content: prices::GuiContent) -> f64 {
		let remake = prices::DESKTOP.remake;
		remake.frame_ms + remake.ms(&content)
	}

	/// Grids of one kind, in client 0.751 (the mean of the sessions that had each). Count the clear holder and the frame moving beside it too.
	#[test]
	fn grids_of_one_kind_cost_their_own_price() {
		for (name, objects, pictures, texts, glyphs, strokes, gradients, measured) in [
			("two pictures in turn", 400, 400, 0, 0, 0, 0, 0.485f64),
			("labels of 1", 400, 0, 400, 400, 0, 0, 0.814),
			("labels of 10", 400, 0, 400, 4000, 0, 0, 1.236),
			("strokes", 400, 0, 0, 0, 400, 0, 0.529),
			("gradients", 400, 0, 0, 0, 0, 400, 0.814),
		] {
			let looks = 1 + pictures.min(2) + (texts + strokes).min(1);
			let ms = again_ms(prices::GuiContent { objects: objects + 2, holders: 1, pictures, texts, glyphs, strokes, gradients, backgrounds: 1 + objects - pictures - texts, looks, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < 0.05, "{name}: {ms:.3} ms, measured {measured}");
		}
		// a screen of one frame, and 2,000 frames out of the view beside it, each by itself or under one parent
		for (outside, measured) in [(0, 0.023f64), (2000, 0.035), (2000, 0.044)] {
			let ms = again_ms(prices::GuiContent { objects: 1, backgrounds: 1, outside, looks: 1, ..Default::default() });
			assert!((ms - measured).abs() < 0.01, "{outside} outside: {ms:.3} ms, measured {measured}");
		}
	}

	/// A list of 500 frames with one more moving beside it and the same list with its first frame sized. Then a larger
	/// group of frames left at rest and one moving beside them (client 0.751).
	#[test]
	fn plain_frames_held_together_keep_their_price() {
		for (objects, steady_frames, measured, limit) in [(502, 500, 0.352f64, 0.05), (501, 0, 0.253, 0.15), (1002, 1000, 0.609, 0.15), (2002, 2000, 1.404, 0.05)] {
			let ms = again_ms(prices::GuiContent { objects, steady_frames, holders: 1, backgrounds: objects - 1, looks: 1, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < limit, "{objects}: {ms:.3} ms, measured {measured}");
		}
	}

	/// 600 objects of six kinds in turn, in blocks and in turn five holders deep (client 0.751, four sessions for each
	/// in turn, one for the blocks). And 400 sliced pictures with six pieces each, five sessions.
	#[test]
	fn the_mix_costs_more_even_in_blocks_but_little_more_for_its_holders() {
		for (depth, measured, limit) in [(0, 1.224f64, 0.05), (0, 1.258, 0.05), (5, 3.740, 0.1)] {
			let ms = again_ms(prices::GuiContent { objects: 602 + 600 * depth, holders: 1 + 600 * depth, backgrounds: 301, gradients: 100, strokes: 100, pictures: 100, texts: 100, glyphs: 1000, text_strokes: 100, stroke_glyphs: 1000, looks: 4, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < limit, "{depth} deep: {ms:.3} ms, measured {measured}");
		}
		let slices = again_ms(prices::GuiContent { objects: 402, holders: 1, backgrounds: 1, pictures: 400, slices: 2000, looks: 2, ..Default::default() });
		assert!((slices / 0.743 - 1.0).abs() < 0.04, "{slices:.3} ms");
	}

	/// 100 ScreenGuis of eleven frames, all one draw, one frame moving in each (client 0.751).
	#[test]
	fn sharing_the_draw_still_costs_each_screen_its_contents() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let guis = [(); 100].map(|()| Ref::new());
		let work = Work { draws: 1.0, ..Work::empty_for(&profile) };
		let mut view = ViewWork { name: "shared".into(), by_instance: HashMap::from([(guis[0], work)]), total: work };
		let content = prices::GuiContent { objects: 11, backgrounds: 11, looks: 1, ..Default::default() };
		// (and one that shows nothing)
		let nothing = Ref::new();
		let changes = guis.iter().chain([&nothing]).map(|&gui| (gui, Change::Screen)).collect();
		let screens = guis.iter().map(|&gui| (gui, content)).collect();
		add_motion(&mut view, &Motion { changes, screens, ..Default::default() }, &profile);
		assert!(!view.by_instance.contains_key(&nothing));
		assert!((view.total.ms / 0.824 - 1.0).abs() < 0.03, "{:.3} ms", view.total.ms);
		assert_eq!(view.total.changes, 100.0);
		assert_eq!(view.total.draws, 1.0);
	}

	/// The screens of seven moments of a game with one small frame moved in each of their ScreenGuis every frame, in client 0.751 at 1920 x 1080 and six of them
	/// at 1280 x 720: what that adds to the same at rest, the mean of two to seven readings. Of each ScreenGui, what it holds in the order of
	/// [`prices::GuiContent`] from objects to corners, then what lies outside the view and the looks of its draws.
	#[test]
	fn a_games_screens_cost_what_they_hold_as_they_change() {
		type Held = [u32; 13];
		let pictures = |count: u32| -> Held { [count + 1, 0, 1, count, 0, 0, 0, 0, 0, 0, 0, 0, 1] };
		let one: Held = [2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
		let two: Held = [4, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
		let labels: Held = [62, 14, 1, 24, 18, 82, 18, 82, 0, 0, 0, 0, 23];
		let more: Held = [222, 85, 1, 104, 18, 82, 18, 82, 0, 0, 0, 0, 29];
		let longer: Held = [62, 14, 1, 24, 18, 114, 18, 114, 0, 0, 0, 0, 23];
		let huds: [(&str, f64, f64, Vec<Held>); 13] = [
			("ultimate 1", 0.617, 0.05, vec![pictures(6), [197, 83, 32, 48, 16, 121, 17, 122, 22, 52, 34, 3, 16], [59, 19, 2, 27, 9, 11, 9, 11, 2, 3, 4, 0, 9], [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]]),
			("fight 2", 0.8, 0.1, vec![pictures(9), longer, [374, 158, 37, 104, 16, 51, 15, 48, 40, 62, 64, 0, 37], two, one]),
			("fight 3", 0.682, 0.05, vec![pictures(9), [345, 145, 30, 102, 15, 36, 13, 30, 37, 56, 58, 0, 29], [13, 7, 1, 2, 2, 14, 2, 14, 0, 1, 0, 0, 4], one]),
			("ultimate 2", 0.714, 0.12, vec![pictures(7), labels, [346, 155, 35, 87, 13, 46, 12, 43, 39, 53, 62, 0, 36], two, one]),
			("ultimate 3", 1.758, 0.05, vec![pictures(7), more, [841, 206, 38, 528, 13, 46, 12, 43, 66, 56, 71, 0, 52], two, one]),
			("ultimate 4", 1.118, 0.05, vec![pictures(7), labels, [568, 196, 36, 266, 14, 47, 13, 44, 57, 54, 67, 0, 47], two, one]),
			("ultimate 5", 1.299, 0.05, vec![pictures(7), labels, [692, 196, 36, 390, 14, 47, 13, 44, 57, 54, 67, 0, 47], two, one]),
			("ultimate 1, small", 0.168, 0.12, vec![pictures(6), [22, 16, 1, 0, 1, 58, 2, 59, 1, 0, 1, 178, 2], [31, 12, 2, 13, 2, 2, 2, 2, 2, 3, 4, 28, 9], [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]]),
			("fight 2, small", 0.379, 0.1, vec![pictures(9), longer, [126, 79, 15, 20, 0, 0, 0, 0, 12, 14, 19, 248, 12], two, one]),
			("fight 3, small", 0.206, 0.05, vec![pictures(9), [104, 68, 13, 12, 0, 0, 0, 0, 10, 12, 17, 241, 11], [4, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 9, 1], one]),
			("ultimate 3, small", 0.672, 0.1, vec![pictures(7), more, [141, 88, 17, 22, 0, 0, 0, 0, 14, 16, 22, 700, 14], two, one]),
			("ultimate 4, small", 0.46, 0.1, vec![pictures(7), labels, [140, 88, 17, 21, 0, 0, 0, 0, 14, 16, 22, 428, 13], two, one]),
			("ultimate 5, small", 0.432, 0.05, vec![pictures(7), labels, [140, 88, 17, 21, 0, 0, 0, 0, 14, 16, 22, 552, 13], two, one]),
		];
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (name, measured, limit, screens) in huds {
			let screens: HashMap<Ref, prices::GuiContent> = screens
				.into_iter()
				.map(|[objects, holders, backgrounds, pictures, texts, glyphs, text_strokes, stroke_glyphs, strokes, gradients, corners, outside, looks]| {
					(Ref::new(), prices::GuiContent { objects, holders, backgrounds, pictures, texts, glyphs, text_strokes, stroke_glyphs, strokes, gradients, corners, outside, looks, ..Default::default() })
				})
				.collect();
			let mut view = ViewWork { name: name.into(), by_instance: HashMap::new(), total: Work::empty_for(&profile) };
			add_motion(&mut view, &Motion { changes: screens.keys().map(|&gui| (gui, Change::Screen)).collect(), screens, ..Default::default() }, &profile);
			assert!((view.total.ms / measured - 1.0).abs() < limit, "{name}: {:.3} ms, measured {measured}", view.total.ms);
		}
	}

	/// Twenty ViewportFrames at rest, of a block or of fifty each, add .23 to .28 ms in client 0.751 (four readings, two sessions).
	#[test]
	fn viewport_frames_at_rest_cost_more_than_their_quad() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let ms = screens_ms([20.0, 19.0, 0.0, 0.0, 0.0, 40.0, 0.0, 0.0, 0.0]) + 20.0 * profile.viewport_ms;
		assert!((ms / 0.247 - 1.0).abs() < 0.05, "{ms:.3} ms");
	}

	/// Rigs with a name of eleven glyphs, in client 0.751 (the mean of three sessions, those of 10 and 80 from the third): what the names add to the
	/// same rigs without, and with a health bar each. From 1 to 80 they cost by their number alone.
	#[test]
	fn names_cost_their_glyphs_and_a_little_more() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (rigs, bars, measured) in [(10.0, 0.0, 0.137), (20.0, 0.0, 0.3), (40.0, 0.0, 0.526), (40.0, 40.0, 0.618), (80.0, 0.0, 1.044)] {
			let triangles = rigs * 110.0 + bars * 16.0;
			let ms = Work { draws: rigs + bars, triangles, gui_triangles: triangles, names: rigs, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.12, "{rigs} names, {bars} bars: {ms:.3} ms, measured {measured}");
		}
	}

	/// ViewportFrames with a block of each moved, in client 0.751 (five sessions' mean, the first arm's four): what each adds, by how many and their blocks.
	#[test]
	fn a_viewport_frames_world_costs_by_its_parts() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (frames, parts, measured) in [(20, 1, 0.514), (20, 50, 3.41), (1, 1000, 3.42)] {
			let gui = Ref::new();
			let work = Work { draws: frames as f64, ..Work::empty_for(&profile) };
			let mut view = ViewWork { name: "viewports".into(), by_instance: HashMap::from([(gui, work)]), total: work };
			add_motion(&mut view, &Motion { viewports: vec![(gui, parts); frames], ..Default::default() }, &profile);
			let ms = view.total.ms - work.ms;
			assert!((ms / measured - 1.0).abs() < 0.08, "{frames} of {parts} blocks: {ms:.3} ms, measured {measured}");
		}
	}

	/// The lights' shadow maps drawn again, in client 0.751 (moments of three recordings held, one part moving over a floor, or by cells with few
	/// parts and with many; each with the lights' shadows less without): by the maps drawn, the parts of the groups these meet and the lights that are due and
	/// wait, as they are counted here; the draws are the client's. A handful of maps reads up to .16 ms more than it is priced.
	#[test]
	fn a_lights_maps_cost_by_the_parts_they_meet_and_the_lights_that_wait() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (name, draws, maps, parts, waiting, measured) in [
			("53 lamps, eight a frame", 304, 46.8, 32_996.0, 14.0, 1.39f64),
			("the same, only what moves casts", 96, 46.8, 33_746.0, 14.0, 1.30),
			("the same, one part moves", 301, 46.1, 33_787.0, 13.0, 1.37),
			("three lamps, by two readings", 214, 18.0, 15_035.0, 0.0, 0.56),
			("the same place, 66 lights due", 571, 48.0, 27_187.0, 58.0, 1.44),
			("fifteen lamps, by two readings", 583, 33.0, 65_380.0, 5.0, 1.60),
			("twelve lamps over a floor", 565, 21.3, 3_120.0, 4.0, 0.32),
			("three lamps over a floor", 250, 12.0, 1_620.0, 0.0, 0.15),
			("eight lamps, four parts to a map", 104, 48.0, 192.0, 0.0, 0.185),
			("the same, 254 parts to a map", 104, 48.0, 12_192.0, 0.0, 0.362),
			("the same, all of them casting", 144, 48.0, 12_192.0, 0.0, 0.44),
			("forty lamps, eight a frame", 104, 48.0, 384.0, 32.0, 0.345),
		] {
			let mut view = ViewWork { name: "lamps".into(), by_instance: HashMap::new(), total: Work::empty_for(&profile) };
			let lit = crate::cost::motion::Lit { draws: draws as f64, maps, parts, waiting };
			add_motion(&mut view, &Motion { shadows: crate::cost::Count { draws, triangles: 0 }, lit, ..Default::default() }, &profile);
			let ms = view.total.ms - profile.shadows_ms;
			assert!((ms - measured).abs() < (0.3 * measured).max(0.17), "{name}: {ms:.3} ms, measured {measured}");
		}
	}

	/// What a view charges its interface: each GUI its own triangles, two of one name too, a turned image's soft edges left out, a BillboardGui once.
	#[test]
	fn guis_are_charged_their_own_triangles() {
		use rbx_dom_weak::types::{ContentId, UDim, UDim2};

		let size = |scale: f32, offset: i32| UDim2::new(UDim::new(scale, offset), UDim::new(scale, offset));
		let frame = |size: UDim2| InstanceBuilder::new("Frame").with_property("BorderSizePixel", 0i32).with_property("Size", size);
		let image = |size: UDim2| InstanceBuilder::new("ImageLabel").with_property("BackgroundTransparency", 1.0f32).with_property("Image", ContentId::from("rbxasset://textures/a.png")).with_property("Size", size);
		let mut model = ModelBuilder::new("World");
		let player_gui = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		let turned = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_child(image(size(0.0, 60)).with_property("Rotation", 30.0f32)));
		let plain = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_property("DisplayOrder", 2i32).with_child(frame(size(0.0, 60))));
		let repeated = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_property("DisplayOrder", 5i32).with_children([
			image(size(0.0, 60)), frame(size(0.0, 60)), image(size(0.0, 60)),
		]));
		let part = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
		let billboard = model.child(part, InstanceBuilder::new("BillboardGui").with_property("Size", size(4.0, 0)));
		model.child(billboard, frame(size(1.0, 0)));
		model.child(billboard, image(size(1.0, 0)));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-gui-work-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let options = super::super::CostOptions { attribute: true, ..Default::default() };
		let analysis = Analysis::new(&scene, &document, &assets, &options);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 5.0, 30.0], target: [0.0, 0.0, 0.0], fov: 70.0 }.place(None, 1920, 1080);
		let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
		let owners = Owners::new(&document, &scene, &analysis, false);
		let work = view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, None, &Preset::named("desktop").unwrap(), &Quality::of_scale(21, None, false));
		let _ = std::fs::remove_dir_all(&state);
		let of = |gui: Ref| (work.by_instance[&gui].triangles, work.by_instance[&gui].gui_triangles, work.by_instance[&gui].guis);
		assert_eq!((of(turned), of(plain), of(billboard)), ((10.0, 2.0, 0.0), (2.0, 2.0, 0.0), (4.0, 4.0, 1.0)));
		assert_eq!((work.total.screens, work.total.guis, work.total.gui_triangles), (1.0, 1.0, 14.0));
		// (five draws: the picture, a frame, the picture, a frame, the picture)
		assert_eq!(work.total.screen_draws, ScreenWork { triangles: 10.0, again: 3.0, plain_triangles: 4.0, picture_triangles: 6.0, soft_triangles: 8.0, ..Default::default() });
		assert_eq!(work.by_instance[&turned].screen_draws, ScreenWork { triangles: 2.0, picture_triangles: 2.0, soft_triangles: 8.0, ..Default::default() });
		assert_eq!(work.by_instance[&repeated].screen_draws, ScreenWork { triangles: 6.0, again: 3.0, plain_triangles: 2.0, picture_triangles: 4.0, ..Default::default() });
		assert!(work.by_instance[&billboard].screen_draws.is_empty());
	}

	/// A wall takes the draws of what stands behind it, not the CPU time of its emitters, beams and groups of parts; and the copies of one batch are a
	/// group in each cell of the world they stand in.
	#[test]
	fn a_wall_leaves_emitters_beams_and_groups_their_cost() {
		let total = |wall: bool| {
			let mut model = ModelBuilder::new("Map");
			let holder = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
			let emitter = InstanceBuilder::new("ParticleEmitter")
				.with_property("Rate", 100.0f32)
				.with_property("Lifetime", rbx_dom_weak::types::NumberRange::new(2.0, 2.0))
				.with_property("Speed", rbx_dom_weak::types::NumberRange::new(0.0, 0.0));
			model.child(holder, emitter);
			let end = |x: f32| InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::new(x, 0.0, 0.0))));
			let a = model.child(holder, end(-3.0));
			let b = model.child(holder, end(3.0));
			model.child(holder, InstanceBuilder::new("Beam").with_property("Attachment0", a).with_property("Attachment1", b).with_property("Segments", 10i32));
			// ten blocks alike on either side of the border between two cells, at x 0
			let mut blocks = Vec::new();
			for step in 0..10 {
				for side in [-1.0, 1.0] {
					let at = Vec3::new(side * (3.0 * step as f32 + 2.0), 5.0, -10.0);
					blocks.push(model.part(&PartSpec { cframe: Affine3A::from_translation(at), size: Vec3::splat(2.0), ..Default::default() }));
				}
			}
			if wall {
				model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 30.0, 45.0)), size: Vec3::new(400.0, 200.0, 4.0), ..Default::default() });
			}
			let document = model.into_document();
			let scene = crate::scene::extract::extract(&document);
			let state = std::env::temp_dir().join(format!("r-object-wall-test-{}-{wall}", std::process::id()));
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
			let options = super::super::CostOptions { attribute: true, ..Default::default() };
			let analysis = Analysis::new(&scene, &document, &assets, &options);
			let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 60.0, 80.0], target: [0.0, 0.0, 0.0], fov: 70.0 }.place(None, 1920, 1080);
			let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
			let owners = Owners::new(&document, &scene, &analysis, false);
			let work = view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, None, &Preset::named("desktop").unwrap(), &Quality::of_scale(21, None, false));
			let _ = std::fs::remove_dir_all(&state);
			assert!(blocks.iter().all(|block| (work.by_instance[block].groups - 0.1).abs() < 1e-9), "each block a tenth of its group");
			work.total
		};
		let (open, walled) = (total(false), total(true));
		assert_eq!((open.emitters, open.particles, open.beams, open.groups.round()), (1.0, 200.0, 1.0, 2.0));
		// (and the wall's own group)
		assert_eq!((walled.emitters, walled.particles, walled.beams, walled.groups.round()), (1.0, 200.0, 1.0, 3.0));
		assert!(walled.draws < open.draws, "{} {}", walled.draws, open.draws);
		// (an emitter's draw and a beam's aren't parts')
		assert!(open.part_draws >= 1.0 && open.part_draws <= open.draws - 2.0, "{} of {}", open.part_draws, open.draws);
	}

	/// Two emitters named Dust on one part, the first at Rate 0 (fired by script, no item), and two
	/// lights named Lamp, the first disabled (no scene light): what draws is charged to the second of
	/// each, not to the first of the name.
	#[test]
	fn same_named_effects_and_lights_are_charged_to_the_ones_that_draw() {
		let mut model = ModelBuilder::new("Map");
		let torch = model.part(&PartSpec { name: "Torch".into(), ..Default::default() });
		let silent = model.child(torch, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("Rate", 0.0f32));
		let dust = model.child(torch, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("Rate", 50.0f32));
		let off = model.child(torch, InstanceBuilder::new("PointLight").with_name("Lamp").with_property("Enabled", false).with_property("Brightness", 3.0f32));
		let lamp = model.child(torch, InstanceBuilder::new("PointLight").with_name("Lamp").with_property("Brightness", 5.0f32));
		// a legacy Fire: its emitters' scene paths are `Map.Torch.Fire#...`
		let brazier = model.part(&PartSpec { name: "Brazier".into(), ..Default::default() });
		let fire = model.child(brazier, InstanceBuilder::new("Fire"));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-owners-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let analysis = Analysis::new(&scene, &document, &assets, &super::super::CostOptions::default());
		let owners = Owners::new(&document, &scene, &analysis, false);
		let emitters: Vec<(String, Ref)> = analysis.items.iter().enumerate().filter(|(_, item)| item.kind == Kind::Emitter).map(|(index, item)| (item.path.clone(), owners.item(&analysis, index))).collect();
		let torch_emitters: Vec<Ref> = emitters.iter().filter(|(path, _)| path.contains("Torch")).map(|(_, referent)| *referent).collect();
		assert!(!torch_emitters.is_empty(), "the Rate 50 emitter draws");
		assert!(torch_emitters.iter().all(|referent| *referent == dust && *referent != silent));
		let fire_emitters: Vec<&(String, Ref)> = emitters.iter().filter(|(path, _)| path.contains("Brazier")).collect();
		assert!(!fire_emitters.is_empty() && fire_emitters.iter().all(|(_, referent)| *referent == fire), "the Fire's emitters are the Fire's: {fire_emitters:?}");
		assert_eq!(scene.lights.len(), 1, "the disabled light is not read");
		assert!(owners.light(0) == lamp && owners.light(0) != off);
		let _ = std::fs::remove_dir_all(&state);
	}
}
