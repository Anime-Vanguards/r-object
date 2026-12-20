//! The scenes the recorded_*_tests modules hold r-object to: each is a place file under fixtures/recorded, built by the script
//! Studio was recorded running, drawn once from the recording's camera at the recording's size. A test reads the mean of the 4x4
//! pixels round each of its points, chosen on r-object's own picture before the recording was made.
//!
//! The materials show the maps Roblox's documentation lists, fetched from Roblox as any render fetches them. A test whose maps
//! can't be fetched fails where its result is kept (R_OBJECT_TEST_LOG_DIR, CI's test logs) and is left out elsewhere, so it never
//! counts as a match it did not show.
//!
//! A scene is drawn from the recording's camera (eye, target and field of view), or, where a case is about the camera itself
//! (`Camera.FieldOfView`, `FieldOfViewMode`), through the Camera its script left, which its place file holds: drawn from a camera
//! the test hands over, such a case would pass whatever r-object does with the property.
//!
//! A scene is one of two kinds, said where its [`Shot`] is made:
//! - [`Shot::new`]: lit by a sky of its own, or taking no light from the sky at all. It reads no Roblox install, so every machine
//!   draws it alike, and it is always compared.
//! - [`Shot::installed`]: lit by Roblox's default sky, which r-object reads from the user's own install and holds no copy of. On a
//!   machine without one (public CI) such a scene is drawn, so that a crash still fails, and nothing is compared: its cases are
//!   scored on a machine that has an install, and the parity page counts them from that run's record
//!   (tools/parity-page/check-installed.mjs). `R_OBJECT_REQUIRE_INSTALL=1` makes a missing install a failure, and each comparison
//!   that was made writes a line to the folder `R_OBJECT_INSTALLED_RECORD` names, so a run that compared nothing can't be read as
//!   one that passed. A test of such a scene says so in its comment ("Needs Roblox's default sky from an install."), and the
//!   page's collector refuses a test whose comment and scene disagree.

use std::io::Write;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::*;
use crate::scene::load::read_bytes;

/// What the recordings count as a match: each channel within 2 of 255.
const MATCH: f32 = 2.0;

/// The view Studio drew (a recording's manifest: view).
pub(super) const VIEW: (u32, u32) = (2880, 1620);

/// One side of Roblox's default sky, as an install holds it.
const DEFAULT_SKY: &str = "textures/sky/sky512_up.tex";

/// A recorded scene, its picture kept for all the tests that read it.
pub(super) struct Shot {
	/// fixtures/recorded/<scene>.rbxl
	scene: &'static str,
	camera: View,
	/// Whether Roblox's default sky lights it, which an install alone holds.
	installed: bool,
	/// The view drawn, in pixels: the recording's ([`VIEW`]), or another a recording was taken at ([`Shot::installed_at`]).
	size: (u32, u32),
	/// The graphics quality level it is drawn at: the recordings' 21 where None.
	quality: Option<u32>,
	picture: OnceLock<Picture>,
}

pub(super) struct Picture {
	pub(super) rgba: Vec<u8>,
	pub(super) missing: Vec<String>,
}

/// Where a scene is seen from.
enum View {
	/// The recording's camera: `CFrame.lookAt(eye, target)` and its vertical field of view.
	LookAt { eye: [f32; 3], target: [f32; 3], fov: f32 },
	/// The Workspace's CurrentCamera its place file holds, with every property the script gave it.
	ItsOwn,
}

/// What a comparison found.
pub(super) struct Verdict {
	/// The largest difference from Studio, in levels of 255.
	pub(super) worst: f32,
	/// What differs by more than is allowed, in words.
	pub(super) misses: Vec<String>,
	/// How many things were compared.
	pub(super) of: usize,
}

/// A renderer for the scenes of one kind, which share their maps, and whether it has Roblox's default sky to read.
struct Bench {
	renderer: Mutex<Renderer>,
	sky: bool,
}

fn bench(installed: bool) -> &'static Bench {
	static SHARED: [OnceLock<Bench>; 2] = [OnceLock::new(), OnceLock::new()];
	SHARED[installed as usize].get_or_init(|| {
		// (kept between runs: the maps are downloaded once)
		let state = std::env::temp_dir().join("r-object-recorded-scenes");
		// a scene with a sky of its own reads no install, whatever this machine has
		let studio_content = (!installed).then(|| state.join("no-install"));
		if let Some(content) = &studio_content {
			std::fs::create_dir_all(content).unwrap();
		}
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { studio_content, ..r_object_assets::AssetConfig::new(&state) });
		let sky = assets.studio_file(DEFAULT_SKY).is_some();
		Bench { renderer: Mutex::new(Renderer::new(super::test_gpu(), assets).expect("a renderer")), sky }
	})
}

fn fixtures() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/recorded")
}

/// The scene fixtures/recorded/<name>.rbxl holds, and the view of it `from` at the recordings' size.
fn read(name: &str, from: &View) -> (crate::scene::Scene, ViewRequest) {
	let path = fixtures().join(format!("{name}.rbxl"));
	let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
	let mut document = read_bytes(&bytes).expect("a place");
	document.read_relative_to(&fixtures());
	let scene = crate::scene::extract::extract(&document);
	let camera = match *from {
		View::LookAt { eye, target, fov } => CameraSpec::LookAt { eye, target, fov },
		// (never the default view a scene without a Camera gets: that would compare another picture)
		View::ItsOwn => CameraSpec::Instance(scene.camera.unwrap_or_else(|| panic!("{name} holds no Camera to draw through"))),
	};
	let request = ViewRequest { width: VIEW.0, height: VIEW.1, camera, ..Default::default() };
	(scene, request)
}

/// The name tags ([`guis::name_tags`]) a view of a recorded scene draws. No picture is drawn, so it needs no install.
pub(super) fn name_tags(name: &str, eye: [f32; 3], target: [f32; 3], fov: f32) -> Vec<(String, crate::scene::guis::TagPart, f32)> {
	let (scene, request) = read(name, &View::LookAt { eye, target, fov });
	guis::name_tags(&scene, &request.camera.place(None, request.width, request.height), &request)
}

/// The mean of the 4x4 pixels round a point, per channel.
fn level(rgba: &[u8], [x, y]: [usize; 2]) -> [f32; 3] {
	[0, 1, 2].map(|channel| (0..16).map(|index| rgba[((y - 2 + index / 4) * VIEW.0 as usize + x - 2 + index % 4) * 4 + channel] as f32).sum::<f32>() / 16.0)
}

/// Notes a comparison that was made, for the run's record: where the test asked for it, whether it held and how far off it was.
fn note(at: &Location, verdict: &Verdict) {
	static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
	let Some(folder) = std::env::var_os("R_OBJECT_INSTALLED_RECORD").filter(|folder| !folder.is_empty()) else {
		return;
	};
	let folder = PathBuf::from(folder);
	let _held = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
	std::fs::create_dir_all(&folder).expect("the record's folder");
	let mut file = std::fs::OpenOptions::new().create(true).append(true).open(folder.join(format!("scored-{}.tsv", std::process::id()))).expect("the record");
	let result = if verdict.misses.is_empty() { "pass" } else { "fail" };
	writeln!(file, "{}\t{}\t{result}\t{:.3}", at.file().replace('\\', "/"), at.line(), verdict.worst).expect("the record");
}

impl Shot {
	/// A scene lit by a sky of its own, or none: it reads no install, so every machine draws it alike, and it is always compared.
	pub(super) const fn new(scene: &'static str, eye: [f32; 3], target: [f32; 3], fov: f32) -> Self {
		Self { scene, camera: View::LookAt { eye, target, fov }, installed: false, size: VIEW, quality: None, picture: OnceLock::new() }
	}

	/// A scene lit by Roblox's default sky: compared where an install has it.
	pub(super) const fn installed(scene: &'static str, eye: [f32; 3], target: [f32; 3], fov: f32) -> Self {
		Self { scene, camera: View::LookAt { eye, target, fov }, installed: true, size: VIEW, quality: None, picture: OnceLock::new() }
	}

	/// A scene lit by Roblox's default sky and seen through the Camera its script left.
	pub(super) const fn installed_through_its_camera(scene: &'static str) -> Self {
		Self { scene, camera: View::ItsOwn, installed: true, size: VIEW, quality: None, picture: OnceLock::new() }
	}

	/// A scene lit by Roblox's default sky, recorded at another view size (`size`, pixels) and graphics quality level: what a
	/// view draws (the parts' size cull) follows both, so it is drawn at the recording's.
	pub(super) const fn installed_at(scene: &'static str, eye: [f32; 3], target: [f32; 3], fov: f32, size: (u32, u32), quality: u32) -> Self {
		Self { scene, camera: View::LookAt { eye, target, fov }, installed: true, size, quality: Some(quality), picture: OnceLock::new() }
	}

	fn picture(&self) -> &Picture {
		self.picture.get_or_init(|| {
			let (scene, request) = read(self.scene, &self.camera);
			let request = ViewRequest { width: self.size.0, height: self.size.1, quality: self.quality, ..request };
			let renderer = bench(self.installed).renderer.lock().unwrap_or_else(PoisonError::into_inner);
			let (mut images, stats) = renderer.render(&scene, &[request]).expect("a render");
			let missing = stats.missing.into_iter().filter(|what| what.contains("rbxassetid://") || what.contains("rbxasset://")).collect();
			Picture { rgba: images.remove(0).rgba, missing }
		})
	}

	/// Holds the scene's picture to what `judge` finds in it. Nothing is compared, and nothing can pass, where the scene needs an
	/// install this machine lacks or its maps could not be fetched.
	#[track_caller]
	pub(super) fn judged(&self, judge: impl FnOnce(&Picture) -> Verdict) {
		let at = Location::caller();
		if self.installed && !bench(true).sky {
			assert!(std::env::var_os("R_OBJECT_REQUIRE_INSTALL").is_none_or(|value| value != "1"), "{} needs Roblox's default sky, and no install here has it", self.scene);
			// (drawn all the same: a crash fails here too)
			let _ = self.picture();
			eprintln!("not compared: {} needs Roblox's default sky from an install, and this machine has none", self.scene);
			return;
		}
		let picture = self.picture();
		if !picture.missing.is_empty() {
			assert!(std::env::var_os("R_OBJECT_TEST_LOG_DIR").is_none(), "{} maps could not be fetched: {:?}", picture.missing.len(), &picture.missing[..picture.missing.len().min(3)]);
			eprintln!("left out: {} of the maps Roblox's documentation lists could not be fetched", picture.missing.len());
			return;
		}
		let verdict = judge(picture);
		if self.installed {
			note(at, &verdict);
		}
		assert!(verdict.misses.is_empty(), "{} of {} differ: {}", verdict.misses.len(), verdict.of, verdict.misses.join("; "));
	}

	/// Every point shows the level Studio recorded there: the mean of the same 4x4 pixels, unrounded.
	#[track_caller]
	pub(super) fn shows(&self, points: &[([usize; 2], [f32; 3])]) {
		assert_eq!(self.size, VIEW, "{}: a scene drawn at another view is judged by its own test", self.scene);
		assert!(points.len() >= 4);
		// (a mean of 16 pixels is a whole number of sixteenths)
		assert!(points.iter().flat_map(|&(_, studio)| studio).all(|level| (level * 16.0).fract() == 0.0), "rounded off the recording, so it can pass where its own levels would not");
		self.judged(|picture| {
			let mut worst = 0.0f32;
			let misses = points
				.iter()
				.filter_map(|&(at, studio)| {
					let level = level(&picture.rgba, at);
					let off = level.iter().zip(studio).map(|(level, studio)| (level - studio).abs()).fold(0.0, f32::max);
					worst = worst.max(off);
					(off > MATCH).then(|| format!("{at:?}: {level:.1?}, Studio {studio:?}"))
				})
				.collect();
			Verdict { worst, misses, of: points.len() }
		});
	}
}

/// The camera scenes' place files hold the Camera their script left, facing the way it looked: drawn through it, a scene whose
/// Camera keeps the default mode (Vertical) shows what the recording's own eye, target and field of view show, pixel for pixel. A
/// Camera put into a place file the wrong way round once drew such a scene from behind.
#[test]
fn a_scene_drawn_through_its_own_camera_is_seen_as_the_recording_saw_it() {
	static THROUGH: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-20");
	static GIVEN: Shot = Shot::installed("audit-camera-camera-fieldofview-20", [0.0, 5.0, 20.0], [0.0, 5.0, 0.0], 20.0);
	let (through, given) = (&THROUGH.picture().rgba, &GIVEN.picture().rgba);
	let differ = through.iter().zip(given).filter(|(a, b)| a != b).count();
	assert_eq!(differ, 0, "{differ} of {} channels differ", through.len());
}
