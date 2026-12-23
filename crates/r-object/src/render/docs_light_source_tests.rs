//! What Roblox's public documentation (Roblox/creator-docs at 998990ac) says a PointLight, SpotLight and SurfaceLight light,
//! read off pictures of a dark room, one test per documented member or rule. Pages: reference/engine/classes/Light,
//! PointLight, SpotLight and SurfaceLight, reference/engine/enums/NormalId, effects/light-sources.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, Variant};

use super::docs_light_tests::{Views, lighting, view};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, facing};

const CLASSES: [&str; 3] = ["PointLight", "SpotLight", "SurfaceLight"];

/// Which way each face of an unturned part looks, by its `NormalId`: "**-Z** is front, **+X** is right, **+Y** is top" (SpotLight).
const FACES: [(&str, Vec3); 6] = [("Right", Vec3::X), ("Top", Vec3::Y), ("Back", Vec3::Z), ("Left", Vec3::NEG_X), ("Bottom", Vec3::NEG_Y), ("Front", Vec3::NEG_Z)];

/// A 2-stud see-through part at the origin holding `light`, with `parts` around it, in the dark.
fn lit_by(light: InstanceBuilder, size: Vec3, parts: &[PartSpec]) -> Scene {
	let mut model = ModelBuilder::new("Docs");
	let lamp = model.part(&PartSpec { name: "Lamp".into(), size, transparency: 1.0, cast_shadow: false, ..Default::default() });
	model.child(lamp, light);
	for part in parts {
		model.part(part);
	}
	let root = model.dom.root_ref();
	model.child(root, lighting(&[], vec![]));
	crate::scene::extract::extract(&model.into_document())
}

/// A white wall `distance` studs from the origin along `direction`, facing it.
fn wall(direction: Vec3, distance: f32) -> PartSpec {
	let cframe = facing(direction * (distance + 0.5), -direction);
	PartSpec { name: format!("Wall{direction}"), cframe, size: Vec3::new(24.0, 24.0, 1.0), color: [255; 3], cast_shadow: false, ..Default::default() }
}

/// What the wall shows `aside` of its middle, seen from within 3 studs of it.
fn wall_level(views: &Views, scene: &Scene, direction: Vec3, distance: f32, aside: Vec3) -> [f32; 3] {
	// (a little off the axis: a camera looking straight up has no up of its own)
	let eye = direction * (distance - 3.0) + aside;
	// (an odd side: its middle pixel looks along the axis. Of 16 pixels it looks 1.3 degrees off it, which at 3 studs is four
	// times the angle from the light it is at 12)
	let request = ViewRequest { width: 17, height: 17, ..view(eye, direction * distance + aside + Vec3::new(0.01, 0.01, 0.01)) };
	views.middle(scene, &request)
}

fn light(class: &str, properties: &[(&'static str, Variant)]) -> InstanceBuilder {
	InstanceBuilder::new(class).with_properties([("Range", Variant::from(30.0f32)), ("Brightness", 2.0f32.into())]).with_properties(properties.iter().cloned())
}

/// Each of a room's six walls, 12 studs from a 2-stud lamp, in [`FACES`]' order: its level under `light`.
fn room(views: &Views, light: InstanceBuilder) -> [[f32; 3]; 6] {
	let walls = FACES.map(|(_, direction)| wall(direction, 12.0));
	let scene = lit_by(light, Vec3::splat(2.0), &walls);
	FACES.map(|(_, direction)| wall_level(views, &scene, direction, 12.0, Vec3::ZERO))
}

/// The one wall of the [`room`] that a `class` on the face named `name` lights is the one that face looks at.
fn lights_only(class: &str, name: &str) {
	let views = Views::new();
	let face = FACES.iter().position(|(face, _)| *face == name).unwrap();
	let levels = room(&views, light(class, &[("Face", Enum::from_u32(face as u32).into()), ("Angle", 60.0f32.into())])).map(|level| level[0]);
	for (index, level) in levels.iter().enumerate() {
		assert!(if index == face { *level > 40.0 } else { *level == 0.0 }, "{class} on {name}: the wall at {} reads {level}", FACES[index].0);
	}
}

/// classes/SpotLight, Face, Enum.NormalId.Right: "Sets the side of the parent that the SpotLight comes from."; "**+X** is right".
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
#[test]
fn a_spot_light_on_the_right_face_lights_what_is_right_of_it() {
	lights_only("SpotLight", "Right");
}

/// classes/SpotLight, Face, Enum.NormalId.Top: "**+Y** is top".
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
#[test]
fn a_spot_light_on_the_top_face_lights_what_is_above_it() {
	lights_only("SpotLight", "Top");
}

/// classes/SpotLight, Face, Enum.NormalId.Back: "The back face of a Part", opposite the front, -Z.
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_spot_light_on_the_back_face_lights_what_is_behind_it() {
	lights_only("SpotLight", "Back");
}

/// classes/SpotLight, Face, Enum.NormalId.Left: "The left face of a Part", opposite the right, +X.
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_spot_light_on_the_left_face_lights_what_is_left_of_it() {
	lights_only("SpotLight", "Left");
}

/// classes/SpotLight, Face, Enum.NormalId.Bottom: "The bottom face of a Part", opposite the top, +Y.
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_spot_light_on_the_bottom_face_lights_what_is_below_it() {
	lights_only("SpotLight", "Bottom");
}

/// classes/SpotLight, Face, Enum.NormalId.Front: "**-Z** is front".
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
#[test]
fn a_spot_light_on_the_front_face_lights_what_is_before_it() {
	lights_only("SpotLight", "Front");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Right: "Sets the side of the parent that the SurfaceLight comes from."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SurfaceLight
#[test]
fn a_surface_light_on_the_right_face_lights_what_is_right_of_it() {
	lights_only("SurfaceLight", "Right");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Top: "The top face of a Part."
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_surface_light_on_the_top_face_lights_what_is_above_it() {
	lights_only("SurfaceLight", "Top");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Back: "The back face of a Part."
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_surface_light_on_the_back_face_lights_what_is_behind_it() {
	lights_only("SurfaceLight", "Back");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Left: "The left face of a Part."
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_surface_light_on_the_left_face_lights_what_is_left_of_it() {
	lights_only("SurfaceLight", "Left");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Bottom: "The bottom face of a Part."
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_surface_light_on_the_bottom_face_lights_what_is_below_it() {
	lights_only("SurfaceLight", "Bottom");
}

/// classes/SurfaceLight, Face, Enum.NormalId.Front: "The front face of a Part."
/// Source: docs https://create.roblox.com/docs/reference/engine/enums/NormalId
#[test]
fn a_surface_light_on_the_front_face_lights_what_is_before_it() {
	lights_only("SurfaceLight", "Front");
}

/// The outer attachment turns a quarter turn about Y, the inner a quarter turn about local Z.
/// The inner origin is four studs along the outer attachment's -X, hence four along world +Z.
fn attached_light(class: &str, face: u32, angle: f32, range: f32, walls: &[PartSpec]) -> Scene {
	use std::f32::consts::FRAC_PI_2;

	use crate::scene::build::cframe;

	let lamp = light(class, &[("Face", Enum::from_u32(face).into()), ("Angle", angle.into()), ("Range", range.into()), ("Brightness", 10.0f32.into())]);
	let mount = |frame| InstanceBuilder::new("Attachment").with_property("CFrame", cframe(frame));
	let outer = mount(Affine3A::from_rotation_y(FRAC_PI_2));
	let inner = mount(Affine3A::from_translation(Vec3::NEG_X * 4.0) * Affine3A::from_rotation_z(FRAC_PI_2));
	lit_by(outer.with_child(inner.with_child(lamp)), Vec3::splat(2.0), walls)
}

/// Attachment.WorldCFrame multiplies the parent's frame by Attachment.CFrame. SpotLight.Face "determines the axis of the
/// attachment from which light emanates". SurfaceLight.Face follows the same rule on an attachment.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/Attachment#WorldCFrame
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SurfaceLight
#[test]
fn attached_lights_follow_the_inner_attachments_axes() {
	// Right, Top, Back, Left, Bottom, Front after both turns.
	let axes = [Vec3::Y, Vec3::Z, Vec3::X, Vec3::NEG_Y, Vec3::NEG_Z, Vec3::NEG_X];
	for class in ["SpotLight", "SurfaceLight"] {
		for (face, axis) in axes.into_iter().enumerate() {
			let scene = attached_light(class, face as u32, 30.0, 12.0, &[]);
			let [lamp] = scene.lights.as_slice() else {
				panic!("expected one {class}");
			};
			let data = light_data(lamp);
			let xyz = |[x, y, z, _]: [f32; 4]| Vec3::new(x, y, z);
			assert!(xyz(data.position).distance(Vec3::Z * 4.0) < 1e-5, "{class} at {:?}", data.position);
			assert!(xyz(data.direction).distance(axis) < 1e-5, "{class} on {} points along {:?}", FACES[face].0, data.direction);
		}
	}
}

/// SpotLight.Angle and SpotLight.Range define a "cone with a spherical base". For SurfaceLight.Angle and
/// SurfaceLight.Range, "If parented to an attachment SurfaceLight is equivalent to a `Class.SpotLight`."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SurfaceLight
#[test]
fn attached_lights_open_and_reach_from_the_inner_attachment() {
	let views = Views::new();
	let walls = [wall(Vec3::Z, 12.0)];
	for class in ["SpotLight", "SurfaceLight"] {
		let level = |face, angle, range, aside: f32| {
			let scene = attached_light(class, face, angle, range, &walls);
			wall_level(&views, &scene, Vec3::Z, 12.0, Vec3::X * aside)[0]
		};
		// Top points at the wall eight studs away. Bottom shines away from it.
		assert!(level(1, 30.0, 12.0, 0.0) > 40.0, "{class} on axis");
		assert_eq!(level(4, 30.0, 12.0, 0.0), 0.0, "{class} reversed");
		// Four studs aside is 26.6 degrees off axis, between the two half angles.
		assert_eq!(level(1, 30.0, 12.0, 4.0), 0.0, "{class} outside the narrow cone");
		assert!(level(1, 90.0, 12.0, 4.0) > 0.0, "{class} inside the wider cone");
		// Six studs aside is still in the wide cone, ten studs from the light at the same axial depth.
		assert!(level(1, 90.0, 9.0, 0.0) > 0.0, "{class} eight studs away");
		assert_eq!(level(1, 90.0, 9.0, 6.0), 0.0, "{class} ten studs away");
		assert!(level(1, 90.0, 12.0, 6.0) > 0.0, "{class} with a longer range");
	}
}

/// Light.Enabled: "If set to true, light will be emitted from the source object."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/Light
#[test]
fn a_light_shines_only_while_enabled() {
	let views = Views::new();
	for class in CLASSES {
		let front = |enabled: bool| room(&views, light(class, &[("Enabled", enabled.into())]))[5][0];
		assert!(front(true) > 40.0, "{class} on: {}", front(true));
		assert_eq!(front(false), 0.0, "{class} off");
	}
}

/// Light.Color: "The color of the emitted light."; the guide's torch of [255, 100, 50] "emits red light", of [0, 255, 125]
/// green, of [75, 150, 255] blue.
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn a_white_wall_takes_the_lights_color() {
	let views = Views::new();
	for class in CLASSES {
		let shown = |r: u8, g: u8, b: u8| room(&views, light(class, &[("Brightness", 1.0f32.into()), ("Color", Color3::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0).into())]))[5];
		let [r, g, b] = shown(255, 100, 50);
		assert!(r > g + 10.0 && g > b && b > 0.0, "{class}, red: {r} {g} {b}");
		let [r, g, b] = shown(0, 255, 125);
		assert!(g > b + 10.0 && b > 10.0 && r < b * 0.5, "{class}, green: {r} {g} {b}");
		let [r, g, b] = shown(75, 150, 255);
		assert!(b > g + 10.0 && g > r + 5.0 && r > 0.0, "{class}, blue: {r} {g} {b}");
		// and a light without a channel gives none of it
		let [r, g, b] = shown(255, 0, 0);
		assert!(r > 40.0 && g < r * 0.2 && b < r * 0.2, "{class}, red alone: {r} {g} {b}");
	}
}

/// Light.Shadows: "If set to true, will project shadows if light is blocked by an obstacle."; effects/light-sources: "The Shadows
/// property projects shadows where light is blocked by an obstacle."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/Light
#[test]
fn a_lights_shadows_fall_behind_an_obstacle() {
	let views = Views::new();
	let obstacle = PartSpec { name: "Obstacle".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -6.0)), size: Vec3::new(4.0, 4.0, 1.0), ..Default::default() };
	for class in CLASSES {
		let shown = |shadows: bool, blocked: bool, aside: f32| {
			let mut parts = vec![wall(Vec3::NEG_Z, 12.0)];
			parts.extend(blocked.then(|| obstacle.clone()));
			wall_level(&views, &lit_by(light(class, &[("Shadows", shadows.into())]), Vec3::ONE, &parts), Vec3::NEG_Z, 12.0, Vec3::X * aside)[0]
		};
		let open = shown(true, false, 0.0);
		assert!(open > 40.0, "{class}: {open}");
		assert!(shown(true, true, 0.0) < open * 0.2, "{class} with Shadows, behind the obstacle: {} against {open}", shown(true, true, 0.0));
		assert!((shown(true, true, 8.0) - shown(true, false, 8.0)).abs() <= 2.0, "{class} with Shadows, past the obstacle's side");
		assert_eq!(shown(false, true, 0.0), shown(false, false, 0.0), "{class} without Shadows");
	}
}

/// PointLight.Range: "The size of the area that the PointLight will illuminate."; effects/light-sources: "A point light's Range
/// property defines the radial distance of illumination from the light's position, measured in studs."
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn a_point_light_lights_as_far_as_its_range() {
	let views = Views::new();
	for direction in [Vec3::X, Vec3::Y, Vec3::NEG_Z, Vec3::new(1.0, 1.0, 1.0).normalize()] {
		let level = |distance: f32| wall_level(&views, &lit_by(light("PointLight", &[("Range", 12.0f32.into()), ("Brightness", 10.0f32.into())]), Vec3::ONE, &[wall(direction, distance)]), direction, distance, Vec3::ZERO)[0];
		let levels = [4.0, 8.0, 11.0, 12.5, 16.0].map(level);
		assert!(levels[0] >= levels[1] && levels[1] > levels[2] && levels[2] > 0.0, "{direction}: {levels:?}");
		assert_eq!(levels[3..], [0.0; 2], "past the 12 studs, along {direction}");
	}
}

/// classes/PointLight: "Light is emitted spherically based on the PointLight.Range of the PointLight."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/PointLight
#[test]
fn a_point_light_lights_every_way_alike() {
	let views = Views::new();
	let ways = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z, Vec3::new(1.0, 1.0, 1.0).normalize(), Vec3::new(-1.0, 2.0, 0.5).normalize(), Vec3::new(0.3, -1.0, -1.0).normalize()];
	let levels = ways.map(|way| wall_level(&views, &lit_by(light("PointLight", &[]), Vec3::ONE, &[wall(way, 10.0)]), way, 10.0, Vec3::ZERO)[0]);
	assert!(levels[0] > 40.0 && levels.iter().all(|level| (level - levels[0]).abs() <= 1.0), "{levels:?}");
}

/// Lighting.ExtendLightRangeTo120: "Light Range is always clamped to 120 studs."
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/Lighting
#[test]
fn no_light_reaches_past_120_studs() {
	let views = Views::new();
	for class in CLASSES {
		let level = |range: f32, distance: f32| wall_level(&views, &lit_by(light(class, &[("Range", range.into()), ("Brightness", 200.0f32.into())]), Vec3::splat(0.2), &[wall(Vec3::NEG_Z, distance)]), Vec3::NEG_Z, distance, Vec3::ZERO)[0];
		for distance in [60.0, 100.0, 115.0] {
			assert!(level(500.0, distance) > 0.0, "{class} of Range 500, {distance} studs off");
			assert_eq!(level(500.0, distance), level(120.0, distance), "{class} of Range 500 and of 120, {distance} studs off");
		}
		assert_eq!([121.0, 150.0, 300.0].map(|distance| level(500.0, distance)), [0.0; 3], "{class} of Range 500");
	}
}

/// SpotLight.Range: "The size of the area that the SpotLight will illuminate."; the class page: it "controls the distance of
/// illumination".
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SpotLight
#[test]
fn a_spot_light_lights_as_far_as_its_range() {
	let views = Views::new();
	let level = |distance: f32, range: f32| wall_level(&views, &lit_by(light("SpotLight", &[("Range", range.into()), ("Brightness", 10.0f32.into())]), Vec3::splat(0.2), &[wall(Vec3::NEG_Z, distance)]), Vec3::NEG_Z, distance, Vec3::ZERO)[0];
	let levels = [5.0, 8.0, 11.0, 12.5, 16.0].map(|distance| level(distance, 12.0));
	assert!(levels[0] >= levels[1] && levels[1] > levels[2] && levels[2] > 0.0, "{levels:?}");
	assert_eq!(levels[3..], [0.0; 2], "past the 12 studs");
	assert!(level(16.0, 24.0) > 20.0, "a longer Range reaches there");
}

/// SurfaceLight.Range: "The distance from the SurfaceLight's face that will illuminate." The part is 10 studs thick: its face
/// is 5 studs nearer than its middle.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SurfaceLight
#[test]
fn a_surface_lights_range_is_from_its_face() {
	let views = Views::new();
	let level = |from_face: f32| {
		let distance = 5.0 + from_face;
		wall_level(&views, &lit_by(light("SurfaceLight", &[("Range", 8.0f32.into()), ("Brightness", 10.0f32.into())]), Vec3::new(4.0, 4.0, 10.0), &[wall(Vec3::NEG_Z, distance)]), Vec3::NEG_Z, distance, Vec3::ZERO)[0]
	};
	let levels = [4.0, 6.0, 7.5].map(level);
	assert!(levels[0] >= levels[1] && levels[1] > levels[2] && levels[2] > 0.0, "{levels:?}: 12.5 studs from the middle, 7.5 from the face");
	assert_eq!([8.5, 12.0].map(level), [0.0; 2], "past 8 studs from the face");
}

/// SurfaceLight.Angle: "The angle of which the light is shone from the SurfaceLight." The guide: "An angle of `0` means that light
/// travels directly outward from the surface"; a wider one reaches what is beside it.
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn a_surface_lights_angle_opens_it_past_its_face() {
	let views = Views::new();
	let level = |angle: f32, aside: f32| wall_level(&views, &lit_by(light("SurfaceLight", &[("Angle", angle.into())]), Vec3::new(4.0, 4.0, 1.0), &[wall(Vec3::NEG_Z, 8.0)]), Vec3::NEG_Z, 8.0, Vec3::X * aside)[0];
	// the face reaches 2 studs to each side of its middle
	assert!(level(0.0, 0.0) > 40.0 && level(0.0, 1.0) > 40.0, "straight out of the face: {} {}", level(0.0, 0.0), level(0.0, 1.0));
	assert_eq!(level(0.0, 4.0), 0.0, "beside it, with an angle of 0");
	// 7.5 studs from the face a ray 45 degrees off it is 7.5 studs aside of where it left
	assert!(level(90.0, 4.0) > 20.0, "beside it, with 90: {}", level(90.0, 4.0));
	assert!(level(180.0, 9.0) > level(60.0, 9.0), "farther aside, with 180: {} against {}", level(180.0, 9.0), level(60.0, 9.0));
}

/// Light.Brightness, Light.Color and Light.Shadows on all three classes: effects/light-sources: "Each shares various properties
/// from the Light class, including Color, Brightness, and Shadows."; "All light sources share various properties from the Light
/// class, including color, brightness, and shadows."
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn every_light_source_has_the_shared_properties() {
	let views = Views::new();
	let obstacle = PartSpec { name: "Obstacle".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -6.0)), size: Vec3::new(4.0, 4.0, 1.0), ..Default::default() };
	for class in CLASSES {
		let shown = |properties: &[(&'static str, Variant)]| wall_level(&views, &lit_by(light(class, properties), Vec3::ONE, &[wall(Vec3::NEG_Z, 12.0), obstacle.clone()]), Vec3::NEG_Z, 12.0, Vec3::ZERO);
		let plain = shown(&[("Brightness", 0.5f32.into())]);
		assert!(shown(&[("Brightness", 2.0f32.into())])[0] > plain[0] + 20.0, "{class}.Brightness: {plain:?}");
		let blue = shown(&[("Brightness", 0.5f32.into()), ("Color", Color3::new(0.0, 0.0, 1.0).into())]);
		assert!(blue[2] > blue[0] + 10.0 && (plain[2] - plain[0]).abs() <= 1.0, "{class}.Color: {blue:?}");
		assert!(shown(&[("Brightness", 0.5f32.into()), ("Shadows", true.into())])[0] < plain[0] * 0.2, "{class}.Shadows");
	}
}

/// effects/light-sources: "The Brightness property sets the light's brightness with maximum effect at the center of the light."
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn a_light_is_brightest_at_its_centre() {
	let views = Views::new();
	for class in CLASSES {
		// a wall ever farther from the light, then the side of one wall ever farther from its middle
		let far = [3.0, 12.0, 24.0, 29.0].map(|distance| wall_level(&views, &lit_by(light(class, &[("Brightness", 0.5f32.into())]), Vec3::splat(0.2), &[wall(Vec3::NEG_Z, distance)]), Vec3::NEG_Z, distance, Vec3::ZERO)[0]);
		assert!(far.windows(2).all(|pair| pair[0] >= pair[1]) && far[3] < far[0] * 0.8, "{class}: {far:?}");
		let scene = lit_by(light(class, &[("Brightness", 0.5f32.into()), ("Angle", 120.0f32.into())]), Vec3::splat(0.2), &[wall(Vec3::NEG_Z, 8.0)]);
		let aside = [0.0, 3.0, 6.0, 9.0].map(|aside| wall_level(&views, &scene, Vec3::NEG_Z, 8.0, Vec3::X * aside)[0]);
		assert!(aside.windows(2).all(|pair| pair[0] >= pair[1]) && aside[3] < aside[0] * 0.8, "{class}: {aside:?}");
	}
}

/// effects/light-sources: "Note that Brightness is still limited to the light's defined range, so a higher Brightness value doesn't
/// light up a larger region around the light."
/// Source: docs https://create.roblox.com/docs/effects/light-sources
#[test]
fn a_brighter_light_reaches_no_farther() {
	let views = Views::new();
	for class in CLASSES {
		let level = |brightness: f32, distance: f32| wall_level(&views, &lit_by(light(class, &[("Range", 12.0f32.into()), ("Brightness", brightness.into())]), Vec3::splat(0.2), &[wall(Vec3::NEG_Z, distance)]), Vec3::NEG_Z, distance, Vec3::ZERO)[0];
		assert!(level(40.0, 10.0) > level(1.0, 10.0) + 20.0, "{class} within its range: {} against {}", level(40.0, 10.0), level(1.0, 10.0));
		assert_eq!([1.0, 10.0, 40.0, 1000.0].map(|brightness| level(brightness, 12.6)), [0.0; 4], "{class} past its range");
	}
}
