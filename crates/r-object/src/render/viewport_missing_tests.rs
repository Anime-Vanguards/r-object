//! What a ViewportFrame's world could not load is reported with the picture's own missing assets.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, UDim, UDim2};

const DECAL: &str = "rbxassetid://1818";

/// A part with a Decal and of CorrodedMetal, whose images are not there offline.
fn part(model: &mut ModelBuilder, name: &str) -> rbx_dom_weak::types::Ref {
	let part = model.part(&PartSpec { name: name.into(), size: Vec3::splat(3.0), material: 1040, ..Default::default() });
	model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(DECAL)));
	part
}

/// A scene with that part in the Workspace ("World") or not, in ViewportFrames on the screen ("Framed 1", "Framed 2") and in one on a
/// board whose camera makes it a window ("Window"); a plain part stands `moved` studs to the side in each of them.
fn scene(world: bool, framed: usize, window: bool, moved: f32) -> crate::scene::Scene {
	let whole = UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0));
	let frame = |camera: Affine3A| InstanceBuilder::new("ViewportFrame").with_property("Size", whole).with_property("CameraCFrame", cframe(camera)).with_property("CameraFieldOfView", 40.0f32);
	let mut model = ModelBuilder::new("Missing");
	let parts = |model: &mut ModelBuilder, name: &str| [part(model, name), model.part(&PartSpec { name: "Mover".into(), cframe: Affine3A::from_translation(Vec3::X * moved), ..Default::default() })];
	if world {
		parts(&mut model, "World");
	}
	let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
	for number in 1..=framed {
		let gui = model.child(player, InstanceBuilder::new("ScreenGui"));
		let frame = model.child(gui, frame(Affine3A::from_translation(Vec3::Z * 12.0)));
		for part in parts(&mut model, &format!("Framed {number}")) {
			model.dom.transfer_within(part, frame);
		}
	}
	if window {
		// (the front of a board: its -Z face, to a camera at -Z)
		let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(6.0, 6.0, 0.5), ..Default::default() });
		let gui = model.child(board, InstanceBuilder::new("SurfaceGui"));
		let skewed = Affine3A::from_scale_rotation_translation(Vec3::new(1.5, 1.0, 1.0), glam::Quat::IDENTITY, Vec3::Z * 12.0);
		let frame = model.child(gui, frame(skewed));
		for part in parts(&mut model, "Window") {
			model.dom.transfer_within(part, frame);
		}
	}
	let scene = crate::scene::extract::extract(&model.into_document());
	let kinds: Vec<bool> = scene.guis.iter().flat_map(|gui| &gui.viewports).map(|viewport| viewport.kind == crate::scene::guis::ViewportKind::Window).collect();
	assert_eq!((kinds.iter().filter(|&&window| !window).count(), kinds.iter().filter(|&&window| window).count()), (framed, usize::from(window)));
	scene
}

/// What the frames of a clip of those scenes miss, the plain parts moving from one to the next, and whether each says it misses anything.
fn clip(world: bool, framed: usize, window: bool, frames: usize) -> Vec<(Vec<String>, bool)> {
	let state = FixtureState::new(&format!("viewport-missing-{world}-{framed}-{window}-{frames}"));
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let view = ViewRequest { width: 128, height: 128, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -12.0], target: [0.0; 3], fov: 40.0 }, ..Default::default() };
	let kept = ClipKept::new();
	let stats = (0..frames).map(|at| renderer.render_kept(&scene(world, framed, window, 3.0 + at as f32), std::slice::from_ref(&view), &kept).unwrap().1);
	stats.map(|stats| (stats.missing, stats.any_missing)).collect()
}

fn missing(world: bool, framed: usize, window: bool) -> Vec<String> {
	clip(world, framed, window, 1).remove(0).0
}

/// The assets the reports name, each as often as it is reported.
fn assets(missing: &[String]) -> Vec<&str> {
	let mut named: Vec<&str> = missing.iter().filter_map(|reason| reason.find("rbxassetid://").map(|at| reason[at..].split(": ").next().unwrap())).collect();
	named.sort_unstable();
	named
}

#[test]
fn what_a_viewport_frames_world_misses_is_reported() {
	let world = missing(true, 0, false);
	assert!(assets(&world).contains(&DECAL) && assets(&world).len() > 1, "{world:?}");
	for (name, framed, window) in [("a framed world", 1, false), ("a window", 0, true)] {
		let shown = missing(false, framed, window);
		assert_eq!(assets(&shown), assets(&world), "{name}: {shown:?}");
	}
}

/// A material the Workspace misses too, or a second frame, is in the list once, and a Decal once for each part it is missing from, as for
/// parts of the Workspace.
#[test]
fn an_asset_missing_in_more_than_one_world_is_reported_once() {
	for (name, all, parts) in [
		("the Workspace and a frame", missing(true, 1, false), vec!["World", "Framed 1"]),
		("two frames", missing(false, 2, false), vec!["Framed 1", "Framed 2"]),
		("all of them", missing(true, 2, true), vec!["World", "Framed 1", "Framed 2", "Window"]),
	] {
		for part in &parts {
			assert_eq!(all.iter().filter(|reason| reason.contains(DECAL) && reason.contains(part)).count(), 1, "{name}, {part}: {all:?}");
		}
		assert_eq!(assets(&all).iter().filter(|&&asset| asset == DECAL).count(), parts.len(), "{name}: {all:?}");
		let materials = assets(&all).into_iter().filter(|&asset| asset != DECAL).collect::<Vec<_>>();
		let mut unique = materials.clone();
		unique.dedup();
		assert!(!unique.is_empty() && unique == materials, "{name}: {all:?}");
	}
}

/// A clip names what a part misses in its first frame only, and says in the later ones that they miss something still: such a frame isn't
/// repeated, for the asset may be there for the next (video.rs).
#[test]
fn a_clips_later_frames_say_that_a_viewport_frames_world_misses_something() {
	let world = clip(true, 0, false, 3);
	assert!(!world[0].0.is_empty() && world[1..].iter().all(|(named, any)| assets(named).is_empty() && *any), "{world:?}");
	for (name, framed, window) in [("a framed world", 1, false), ("a window", 0, true)] {
		let shown = clip(false, framed, window, 3);
		assert!(!shown[0].0.is_empty() && shown[1..].iter().all(|(named, any)| assets(named).is_empty() && *any), "{name}: {shown:?}");
	}
}
