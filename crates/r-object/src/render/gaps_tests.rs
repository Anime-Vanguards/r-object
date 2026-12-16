//! World GUIs and name tags against Roblox's documentation (creator-docs 922ac3d7), one test per sentence.
//! Pages: reference/engine/classes/BillboardGui, reference/engine/classes/Humanoid, characters/name-health-display.

use glam::{Affine3A, Quat, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Ref, UDim, UDim2, Variant, Vector3};

use super::ViewRequest;
use super::camera::CameraSpec;
use super::guis::plan_with_skips;
use crate::scene::Scene;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::extract::extract;
use crate::scene::guis::GuiKind;

fn billboard(size: UDim2) -> InstanceBuilder {
	InstanceBuilder::new("BillboardGui").with_name("Label").with_property("Size", size).with_property("ClipsDescendants", false).with_child(
		InstanceBuilder::new("Frame").with_property("Size", UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0))),
	)
}

/// The world point a billboard follows: its adornee's position plus its world-space offsets.
fn billboard_point(scene: &Scene) -> Vec3 {
	let billboard = scene
		.guis
		.iter()
		.find_map(|gui| match &gui.kind {
			GuiKind::Billboard(billboard) => Some(billboard.clone()),
			_ => None,
		})
		.expect("a billboard is read");
	billboard.anchor + billboard.world_offset
}

fn turned_part(model: &mut ModelBuilder) -> Ref {
	let turn = Affine3A::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), Vec3::ZERO);
	model.part(&PartSpec { name: "Turned".into(), cframe: turn, size: Vec3::new(4.0, 1.0, 2.0), ..Default::default() })
}

/// BillboardGui.StudsOffsetWorldSpace: "offset from its Adornee in studs, relative to the global axes".
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BillboardGui
#[test]
fn a_billboards_studs_offset_world_space_follows_the_global_axes() {
	let mut model = ModelBuilder::new("Docs");
	let part = turned_part(&mut model);
	model.child(part, billboard(UDim2::new(UDim::new(2.0, 0), UDim::new(1.0, 0))).with_property("StudsOffsetWorldSpace", Vector3::new(3.0, 0.0, 0.0)));
	let point = billboard_point(&extract(&model.into_document()));
	assert!(point.distance(Vec3::new(3.0, 0.0, 0.0)) < 1e-4, "three studs along the world's X, whatever the part's turn: {point}");
}

/// BillboardGui.ExtentsOffsetWorldSpace: "relative to the global axes, in units half the dimensions of the model's
/// axis-aligned bounding box". A 4 x 1 x 2 part turned a quarter about Y spans 2 x 1 x 4 studs along the world's axes.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BillboardGui
#[test]
fn a_billboards_extents_offset_world_space_uses_the_axis_aligned_box() {
	let mut model = ModelBuilder::new("Docs");
	let part = turned_part(&mut model);
	model.child(part, billboard(UDim2::new(UDim::new(2.0, 0), UDim::new(1.0, 0))).with_property("ExtentsOffsetWorldSpace", Vector3::new(1.0, 1.0, 0.0)));
	let point = billboard_point(&extract(&model.into_document()));
	assert!(point.distance(Vec3::new(1.0, 0.5, 0.0)) < 1e-4, "half the world box along X and Y: {point}");
}

/// The billboard's width in screen pixels, seen from `distance` studs straight in front of it.
fn billboard_width(lower: Option<f32>, upper: Option<f32>, distance: f32) -> f32 {
	let mut model = ModelBuilder::new("Docs");
	let part = model.part(&PartSpec { name: "Post".into(), size: Vec3::splat(1.0), ..Default::default() });
	let mut gui = billboard(UDim2::new(UDim::new(4.0, 0), UDim::new(2.0, 0)));
	if let Some(lower) = lower {
		gui = gui.with_property("DistanceLowerLimit", lower);
	}
	if let Some(upper) = upper {
		gui = gui.with_property("DistanceUpperLimit", upper);
	}
	model.child(part, gui);
	let scene = extract(&model.into_document());
	let request = ViewRequest { width: 1200, height: 800, camera: CameraSpec::LookAt { eye: [0.0, 0.0, distance], target: [0.0; 3], fov: 70.0 }, ..Default::default() };
	let camera = request.camera.place(None, request.width, request.height);
	let (draws, skipped) = plan_with_skips(&scene, &camera, &request);
	let draw = draws.first().unwrap_or_else(|| panic!("the billboard is drawn: {skipped:?}"));
	draw.key.canvas()[0] * draw.key.scale()
}

/// BillboardGui.DistanceLowerLimit: "If the CurrentDistance of the BillboardGui is below this value, it will not scale any
/// larger than it would at this distance."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BillboardGui
#[test]
fn a_billboard_grows_no_larger_than_at_its_distance_lower_limit() {
	let free = billboard_width(None, None, 10.0);
	let held = billboard_width(Some(20.0), None, 10.0);
	let at_limit = billboard_width(None, None, 20.0);
	assert!((held - at_limit).abs() <= 1.0, "at 10 studs with a lower limit of 20 it is as wide as at 20: {held} against {at_limit}");
	assert!(free > held * 1.8, "without the limit it is twice as wide: {free}");
	assert!((billboard_width(Some(5.0), None, 10.0) - free).abs() <= 1.0, "a limit nearer than the camera changes nothing");
}

/// BillboardGui.DistanceUpperLimit: "it will not scale any smaller than it would at this distance. This property is
/// ignored if the value is less than 0."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BillboardGui
#[test]
fn a_billboard_shrinks_no_smaller_than_at_its_distance_upper_limit() {
	let held = billboard_width(None, Some(20.0), 40.0);
	let at_limit = billboard_width(None, None, 20.0);
	assert!((held - at_limit).abs() <= 1.0, "at 40 studs with an upper limit of 20 it is as wide as at 20: {held} against {at_limit}");
	let free = billboard_width(None, None, 40.0);
	assert!((billboard_width(None, Some(-1.0), 40.0) - free).abs() <= 1.0, "a limit below 0 is ignored");
}

/// A place with two players: `Local` (the first, the one the picture is for) and `Other`.
fn with_players(model: &mut ModelBuilder) -> (Ref, Ref) {
	let root = model.dom.root_ref();
	let players = model.dom.insert(root, InstanceBuilder::new("Players"));
	let local = model.dom.insert(players, InstanceBuilder::new("Player").with_name("Local"));
	let other = model.dom.insert(players, InstanceBuilder::new("Player").with_name("Other"));
	(local, other)
}

/// BillboardGui.PlayerToHideFrom: "Used by scripts to hide the BillboardGui from a specific player."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BillboardGui
#[test]
fn a_billboard_hidden_from_the_local_player_is_not_drawn() {
	for (hide_from_local, drawn) in [(true, false), (false, true)] {
		let mut model = ModelBuilder::new("Docs");
		let (local, other) = with_players(&mut model);
		let part = model.part(&PartSpec { name: "Post".into(), size: Vec3::splat(1.0), ..Default::default() });
		let target = if hide_from_local { local } else { other };
		model.child(part, billboard(UDim2::new(UDim::new(4.0, 0), UDim::new(2.0, 0))).with_property("PlayerToHideFrom", Variant::Ref(target)));
		let scene = extract(&model.into_document());
		let shown = scene.guis.iter().any(|gui| matches!(gui.kind, GuiKind::Billboard(_)));
		assert_eq!(shown, drawn, "hidden from the local player: {hide_from_local}");
	}
}
