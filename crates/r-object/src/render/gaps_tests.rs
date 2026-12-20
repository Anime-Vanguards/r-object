//! World GUIs and name tags against Roblox's documentation (creator-docs 922ac3d7), one test per sentence.
//! Pages: reference/engine/classes/BillboardGui, reference/engine/classes/Humanoid, characters/name-health-display.

use glam::{Affine3A, Quat, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Ref, UDim, UDim2, Variant, Vector3};

use super::ViewRequest;
use super::camera::CameraSpec;
use super::guis::plan_with_skips;
use crate::scene::Scene;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::extract::extract;
use crate::scene::guis::GuiKind;

fn billboard(size: UDim2) -> InstanceBuilder {
	InstanceBuilder::new("BillboardGui").with_name("Label").with_property("Size", size).with_property("ClipsDescendants", false).with_child(
		InstanceBuilder::new("Frame").with_property("Size", UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0))),
	)
}

/// The world point a billboard follows: its adornee's position plus its world-space offsets, turned with the adornee.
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

/// Where a client draws a billboard's 18 px square (its top left pixel) on a 4 x 2 x 1 part at `x` turned by `turn`, with one
/// world-space offset: the recording's camera stands at (0, 0, 30) facing -Z, 70 degrees high, 2880 x 1620 px.
fn square_at(x: f32, turn: Quat, property: &str, offset: Vector3) -> [f32; 2] {
	let mut model = ModelBuilder::new("Recorded");
	let part = model.part(&PartSpec { name: "Probe".into(), cframe: Affine3A::from_rotation_translation(turn, Vec3::new(x, 0.0, 0.0)), size: Vec3::new(4.0, 2.0, 1.0), ..Default::default() });
	model.child(part, billboard(UDim2::new(UDim::new(0.0, 12), UDim::new(0.0, 12))).with_property(property, offset));
	let point = billboard_point(&extract(&model.into_document()));
	let scale = 810.0 / 35f32.to_radians().tan() / (30.0 - point.z);
	[1440.0 + point.x * scale - 9.0, 810.0 - point.y * scale - 9.0]
}

/// The squares of three identical takes, on an unturned part, one turned 90 degrees about Y and one turned 90 degrees about Z.
fn assert_squares(property: &str, offset: Vector3, recorded: [[f32; 2]; 3]) {
	let quarter = std::f32::consts::FRAC_PI_2;
	for ((x, turn), client) in [(-14.0, Quat::IDENTITY), (0.0, Quat::from_rotation_y(quarter)), (14.0, Quat::from_rotation_z(quarter))].into_iter().zip(recorded) {
		let ours = square_at(x, turn, property, offset);
		assert!((ours[0] - client[0]).abs() <= 0.5 && (ours[1] - client[1]).abs() <= 0.5, "{property} on the part at x = {x}: {ours:?} against the client's {client:?}");
	}
}

/// BillboardGui.StudsOffsetWorldSpace: "offset from its Adornee in studs, relative to the global axes". A client differs from
/// the page: the offset turns with the part (recording ui-world/billboard-offset-axes/2026-12-20-105716-91748e). Along the
/// world's axes the squares of the turned parts would be 117 and 318 px off.
/// Source: studio-automation ui-world/billboard-offset-axes/2026-12-20-105716-91748e
#[test]
fn a_billboards_studs_offset_world_space_turns_with_its_part_as_recorded() {
	assert_squares("StudsOffsetWorldSpace", Vector3::new(3.0, 5.0, 0.0), [[1007.0, 608.0], [1431.0, 626.0], [1778.0, 685.0]]);
}

/// BillboardGui.ExtentsOffsetWorldSpace: "relative to the global axes, in units half the dimensions of the model's
/// axis-aligned bounding box". A client differs from the page: the offset is in the part's own axes, in halves of its Size
/// (recording ui-world/billboard-offset-axes/2026-12-20-105716-91748e). Along the world's axes and in halves of the world
/// box the squares of the turned parts would be 20 and 234 px off.
/// Source: studio-automation ui-world/billboard-offset-axes/2026-12-20-105716-91748e
#[test]
fn a_billboards_extents_offset_world_space_is_in_halves_of_its_parts_own_size_as_recorded() {
	assert_squares("ExtentsOffsetWorldSpace", Vector3::new(1.0, -2.0, 0.0), [[968.0, 878.0], [1431.0, 873.0], [2048.0, 724.0]]);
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

/// BillboardGui.DistanceLowerLimit: "Determines the distance in studs at which the BillboardGui will stop scaling larger in size.", "If the
/// CurrentDistance of the BillboardGui is below this value, it will not scale any larger than it would at this distance." Studio differs
/// from the page (the property is deprecated): 2-stud billboards at one depth, one with a DistanceLowerLimit of 40 nearer than that,
/// draw alike in an unmodified Studio's Edit view (studio-public-api, 3d-draw/world-billboard-distance/2026-12-19-043908-dd1409) and in
/// its play test's client (3d-draw-play/world-billboard-distance/2026-12-19-050016-e932e9). So the limit changes nothing drawn.
/// Source: studio-public-api 3d-draw/world-billboard-distance/2026-12-19-043908-dd1409
#[test]
fn a_billboards_distance_lower_limit_changes_nothing_drawn() {
	let free = billboard_width(None, None, 10.0);
	for limit in [20.0, 5.0, 0.0] {
		let held = billboard_width(Some(limit), None, 10.0);
		assert!((held - free).abs() <= 1.0, "at 10 studs with a lower limit of {limit} it is as wide as without: {held} against {free}");
	}
	assert!(free > billboard_width(None, None, 20.0) * 1.8, "and it still shrinks with distance");
}

/// BillboardGui.DistanceUpperLimit: "Determines the distance in studs at which the BillboardGui will stop scaling smaller in size.", "The
/// default value is -1, meaning the property is ignored by default.", "it will not scale any smaller than it would at this distance. This
/// property is ignored if the value is less than 0." Studio differs from the page (the property is deprecated): 2-stud billboards at one
/// depth, one with a DistanceUpperLimit of 20 nearer than it, draw alike in an unmodified Studio's Edit view (studio-public-api,
/// 3d-draw/world-billboard-distance/2026-12-19-043908-dd1409) and in its play test's client
/// (3d-draw-play/world-billboard-distance/2026-12-19-050016-e932e9). So the limit changes nothing drawn, whatever its value.
/// Source: studio-public-api 3d-draw/world-billboard-distance/2026-12-19-043908-dd1409
#[test]
fn a_billboards_distance_upper_limit_changes_nothing_drawn() {
	let free = billboard_width(None, None, 40.0);
	for limit in [20.0, -1.0] {
		let held = billboard_width(None, Some(limit), 40.0);
		assert!((held - free).abs() <= 1.0, "at 40 studs with an upper limit of {limit} it is as wide as without: {held} against {free}");
	}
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

/// An NPC 20 studs in front of the camera with a 6 x 6 x 1 wall halfway, made by `wall`; whether its name is drawn.
fn npc_name_shown(name_occlusion: Option<u32>, viewer: bool, wall: impl FnOnce(&mut ModelBuilder) -> Ref) -> bool {
	let mut model = ModelBuilder::new("Docs");
	if viewer {
		with_players(&mut model);
	}
	let root = model.model;
	let npc = model.child(root, InstanceBuilder::new("Model").with_name("Npc"));
	model.child(npc, InstanceBuilder::new("Part").with_name("Head").with_property("CFrame", cframe(Affine3A::IDENTITY)).with_property("Size", Vector3::new(2.0, 1.0, 1.0)));
	let mut humanoid = InstanceBuilder::new("Humanoid");
	if let Some(occlusion) = name_occlusion {
		humanoid = humanoid.with_property("NameOcclusion", rbx_dom_weak::types::Enum::from_u32(occlusion));
	}
	model.child(npc, humanoid);
	let wall = wall(&mut model);
	model.set(wall, "CFrame", cframe(Affine3A::from_translation(Vec3::new(0.0, 1.0, 10.0))));
	model.set(wall, "Size", Vector3::new(6.0, 6.0, 1.0));
	let scene = extract(&model.into_document());
	let request = ViewRequest { width: 1200, height: 800, camera: CameraSpec::LookAt { eye: [0.0, 1.5, 20.0], target: [0.0, 1.5, 0.0], fov: 70.0 }, ..Default::default() };
	let camera = request.camera.place(None, request.width, request.height);
	let (draws, _) = plan_with_skips(&scene, &camera, &request);
	draws.iter().any(|draw| matches!(scene.guis[draw.gui].kind, GuiKind::NameTag(_)))
}

fn plain_wall(model: &mut ModelBuilder) -> Ref {
	model.part(&PartSpec { name: "Wall".into(), ..Default::default() })
}

/// characters/name-health-display: "Occlusion does not occur if the occluding object's Transparency is higher than 0.99."
/// Source: docs https://create.roblox.com/docs/characters/name-health-display
#[test]
fn a_part_more_than_99_percent_transparent_hides_no_name() {
	assert!(!npc_name_shown(None, false, plain_wall), "an opaque wall hides the name (OccludeAll by default)");
	assert!(!npc_name_shown(None, false, |model| model.part(&PartSpec { name: "Wall".into(), transparency: 0.99, ..Default::default() })), "0.99 is not higher than 0.99");
	assert!(npc_name_shown(None, false, |model| model.part(&PartSpec { name: "Wall".into(), transparency: 0.995, ..Default::default() })), "0.995 hides nothing");
}

/// characters/name-health-display: "Occlusion also does not occur when a humanoid is hidden behind a Model containing a
/// Humanoid, such as another user's avatar character."
/// Source: docs https://create.roblox.com/docs/characters/name-health-display
#[test]
fn another_character_hides_no_name() {
	let shown = npc_name_shown(None, false, |model| {
		let root = model.model;
		let other = model.child(root, InstanceBuilder::new("Model").with_name("Other"));
		model.child(other, InstanceBuilder::new("Humanoid").with_property("DisplayDistanceType", rbx_dom_weak::types::Enum::from_u32(2)));
		model.child(other, InstanceBuilder::new("Part").with_name("Torso"))
	});
	assert!(shown, "a part of a model holding a Humanoid hides no name");
}

/// Humanoid.NameOcclusion: "In cases where the LocalPlayer has no Humanoid associated with it, this property instead
/// applies to the subject Humanoid."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/Humanoid
#[test]
fn without_a_local_humanoid_the_subjects_name_occlusion_counts() {
	for viewer in [true, false] {
		assert!(npc_name_shown(Some(0), viewer, plain_wall), "NoOcclusion on the NPC shows its name behind a wall (a local player: {viewer})");
		assert!(!npc_name_shown(Some(2), viewer, plain_wall), "OccludeAll on the NPC hides it (a local player: {viewer})");
	}
}

/// An R6 rig with a Torso, a CharacterMesh for it built by `mesh`, and a Shirt when `shirt`.
fn r6_torso(mesh: InstanceBuilder, shirt: bool) -> std::sync::Arc<crate::scene::Part> {
	let mut model = ModelBuilder::new("Rig");
	let root = model.model;
	model.child(root, InstanceBuilder::new("Humanoid"));
	model.child(root, mesh.with_property("BodyPart", rbx_dom_weak::types::Enum::from_u32(1)));
	if shirt {
		model.child(root, InstanceBuilder::new("Shirt").with_property("ShirtTemplate", "rbxassetid://5"));
	}
	model.part(&PartSpec { name: "Torso".into(), size: Vec3::new(2.0, 2.0, 1.0), ..Default::default() });
	let scene = extract(&model.into_document());
	scene.parts.into_iter().find(|part| part.path.ends_with("Torso")).expect("the torso is drawn")
}

/// CharacterMesh.MeshId, an int64 on the class page: "Used to load a mesh file, and apply it to the given BodyPart."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/CharacterMesh
#[test]
fn a_character_meshs_int64_mesh_id_shapes_its_body_part() {
	let torso = r6_torso(InstanceBuilder::new("CharacterMesh").with_property("MeshId", 48112070i64), false);
	assert!(matches!(&torso.geometry, crate::scene::Geometry::MeshPart { mesh, .. } if mesh == "rbxassetid://48112070"), "the int64 MeshId is the mesh");
}

/// CharacterMesh.BaseTextureId: "The texture of a CharacterMesh. It can be overridden by Shirts, Pants, T-Shirts, and the
/// OverlayTextureId property."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/CharacterMesh
#[test]
fn a_character_meshs_base_texture_shows_unless_clothing_covers_it() {
	let mesh = || InstanceBuilder::new("CharacterMesh").with_property("MeshId", 48112070i64).with_property("BaseTextureId", 11i64);
	let bare = r6_torso(mesh(), false);
	assert_eq!(bare.texture.as_deref(), Some("rbxassetid://11"), "the base texture without clothing");
	let dressed = r6_torso(mesh(), true);
	assert!(dressed.composite.as_ref().is_some_and(|composite| composite.shirt.is_some()), "the shirt covers the base texture");
}

/// CharacterMesh.OverlayTextureId: "The overlay covers Shirts, Pants, T-Shirts, and the BaseTextureId."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/CharacterMesh
#[test]
fn a_character_meshs_overlay_covers_clothing_and_its_base_texture() {
	let mesh = || InstanceBuilder::new("CharacterMesh").with_property("MeshId", 48112070i64).with_property("BaseTextureId", 11i64).with_property("OverlayTextureId", 12i64);
	for shirt in [false, true] {
		let torso = r6_torso(mesh(), shirt);
		assert_eq!(torso.texture.as_deref(), Some("rbxassetid://12"), "the overlay shows (a shirt: {shirt})");
		assert!(torso.composite.is_none(), "nothing is drawn over the overlay (a shirt: {shirt})");
	}
}

/// CharacterMesh.OverlayTextureContent: "Setting either OverlayTextureContent or CharacterMesh.OverlayTextureId updates the other;
/// both reflect the same texture." A file that holds only one of the two shows the same overlay either way, over a base texture
/// and a Shirt alike.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/CharacterMesh#OverlayTextureContent
#[test]
fn a_character_meshs_overlay_is_the_same_texture_by_content_or_id() {
	let base = || InstanceBuilder::new("CharacterMesh").with_property("MeshId", 48112070i64).with_property("BaseTextureId", 11i64);
	for shirt in [false, true] {
		let by_id = r6_torso(base().with_property("OverlayTextureId", 12i64), shirt);
		let by_content = r6_torso(base().with_property("OverlayTextureContent", rbx_dom_weak::types::Content::from_uri("rbxassetid://12")), shirt);
		assert_eq!(by_id.texture.as_deref(), Some("rbxassetid://12"), "by OverlayTextureId (a shirt: {shirt})");
		assert_eq!(by_content.texture, by_id.texture, "by OverlayTextureContent (a shirt: {shirt})");
		assert_eq!(by_content.composite.is_none(), by_id.composite.is_none(), "what is drawn over it (a shirt: {shirt})");
	}
}
