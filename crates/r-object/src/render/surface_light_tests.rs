// parity-page: measured-rules group="Surface lights"
//! A SurfaceLight on a floor near its face and on the face itself, against an unmodified Studio in Edit mode, recorded through its public API
//! (studio-harness, Studio 0.751.0.7511598), graphics quality level 21, 640 x 360 pixels out of the middle of a 1004 x 624 view, two takes in one
//! session, within 1 of 255 at every point read here: behind-0.25 (599906ffbb9cadebc1bdd524), lip-surface (4437ff0c01811aff2d4d1028), own-front
//! (5bfe54f28d316a5338888844), own-front-grey (4e6433974ce51ef8308e62b0) and own-front-plastic (59e591727ac6600a70e6a64c). The scenes are
//! rebuilt here from the recordings' own script and read at the recordings' cameras.

use super::local_light_tests::Views;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;

/// A night over a floor of 0.8 grey SmoothPlastic with its top at 0, and `add`'s parts. `ambient` stands in for the recordings' night sky and
/// their Ambient of 0.02 and OutdoorAmbient of 0.05: what gives an unlit surface the level it has there under this black sky.
fn on_a_floor(views: &Views, ambient: f32, add: impl FnOnce(&mut ModelBuilder)) -> Scene {
	let mut model = ModelBuilder::new("Floor");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(64.0, 1.0, 64.0), color: [204; 3], material: 272, ..Default::default() });
	add(&mut model);
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::splat(ambient), Vec3::splat(ambient), 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (1.0, 1.0);
	(environment.clock_time, environment.global_shadows) = (0.0, true);
	environment.sky = Some(views.sky());
	scene
}

/// A SurfaceLight of Brightness 1, Angle 90 and no Shadows on `face` (NormalId: Back 2, Bottom 4)
fn surface_light(face: u32, range: f32) -> InstanceBuilder {
	InstanceBuilder::new("SurfaceLight").with_property("Face", rbx_dom_weak::types::Enum::from_u32(face)).with_property("Angle", 90.0f32).with_property("Range", range).with_property("Brightness", 1.0f32).with_property("Shadows", false)
}

/// A SurfaceLight shines from 0.01 studs behind its face (lights.wgsl SURFACE_LIGHT_INSET): a face of 0.3 studs a quarter of a stud over the floor
/// lights the floor 0.3 and 0.35 studs from under its middle at 146.0 and 87.8 of 255 in Studio (behind-0.25), where r-object drew 140 and 79
/// shining from the face itself. The unlit floor reads 10.4 there.
#[test]
fn a_surface_light_shines_from_a_little_behind_its_face() {
	let views = Views::new();
	let scene = on_a_floor(&views, 0.137, |model| {
		let lamp = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.4, 0.0)), size: Vec3::splat(0.3), transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(lamp, surface_light(4, 14.0));
	});
	let eye = Vec3::new(0.01, 3.0, 0.0);
	let unlit = views.level(&scene, eye, Vec3::new(1.2, 0.0, 0.0));
	assert!((unlit - 10.4).abs() <= 1.0, "past the light the floor is {unlit}, Studio's 10.4");
	for (out, studio) in [(0.3f32, 146.0f32), (0.35, 87.8)] {
		// (the pool of a square face is no circle: the mean of sixteen ways round)
		let ring: f32 = (0..16).map(|step| (step as f32 + 0.5) * std::f32::consts::PI / 8.0).map(|turn| views.level(&scene, eye, Vec3::new(out * turn.cos(), 0.0, out * turn.sin()))).sum::<f32>() / 16.0;
		assert!((ring - studio).abs() <= 2.0, "{out} studs out the floor is {ring}, Studio's {studio}");
	}
}

/// A SurfaceLight's own face takes it from behind (lights.wgsl `local_light_share`), the more Fresnel's loss the straighter the face is seen. A plate
/// of 0.8 grey SmoothPlastic, 4 x 1 x 3 studs, turned 25 degrees, reads 187.3, 184.0 and 181.1 along its lit face in Studio (lip-surface) seen
/// from (7, 6, 9), 31 to 23 degrees off straight on, where a light before the face
/// gives 203, 204 and 206.
#[test]
fn a_surface_light_lights_its_own_face_from_behind() {
	let views = Views::new();
	let scene = on_a_floor(&views, 0.12, |model| {
		let place = Affine3A::from_translation(Vec3::new(0.0, 2.0, 0.0)) * Affine3A::from_rotation_y(25f32.to_radians());
		let plate = model.part(&PartSpec { name: "Plate".into(), cframe: place, size: Vec3::new(4.0, 1.0, 3.0), color: [204; 3], material: 272, ..Default::default() });
		model.child(plate, surface_light(2, 8.0));
	});
	let eye = Vec3::new(7.0, 6.0, 9.0);
	for (point, studio) in [(Vec3::new(-0.726, 2.0, 1.993), 187.3), (Vec3::new(0.634, 2.0, 1.359), 184.0), (Vec3::new(1.993, 2.0, 0.726), 181.1)] {
		let level = views.level(&scene, eye, point);
		assert!((level - studio).abs() <= 5.0, "the face at {point} is {level}, Studio's {studio}");
	}
	// its side, behind the face's plane, stays dark (Studio's 7)
	let side = views.level(&scene, eye, Vec3::new(1.812, 2.0, -0.845) + Vec3::new(0.0, 0.2, 0.0));
	assert!((side - 7.3).abs() <= 3.0, "the plate's side is {side}, Studio's 7.3");
}

/// Seen straight on, the face has a highlight in its middle, the stronger the rougher the material (mesh.wgsl `behind_lobe`). Three walls of
/// 16 x 10 studs, seen from 5 studs before the middle: Studio at the middle and 30, 60, 90, 150, 210 and 300 pixels beside it, the last 49
/// degrees off straight on. With Plastic's highlight as strong as SmoothPlastic's its middle was 158 where Studio shows 238.
#[test]
fn a_surface_light_s_own_face_has_its_material_s_highlight_seen_straight_on() {
	let views = Views::new();
	for (capture, material, color, studio) in [
		("own-front", 272, 204, [158.4, 160.0, 168.6, 176.7, 187.0, 191.9, 195.0]),
		("own-front-grey", 272, 128, [156.2, 133.6, 124.3, 121.6, 122.8, 124.8, 127.0]),
		("own-front-plastic", 256, 204, [237.9, 224.0, 212.1, 205.1, 199.7, 198.7, 198.9]),
	] {
		let scene = on_a_floor(&views, 0.12, |model| {
			let wall = model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Y * 5.0), size: Vec3::new(16.0, 10.0, 1.0), color: [color; 3], material, ..Default::default() });
			model.child(wall, surface_light(2, 8.0));
		});
		// (a view 70 degrees and 360 pixels high)
		let shown = [0.0f32, 30.0, 60.0, 90.0, 150.0, 210.0, 300.0].map(|beside| views.level(&scene, Vec3::new(0.0, 5.0, 5.5), Vec3::new(beside / 180.0 * 35f32.to_radians().tan() * 5.0, 5.0, 0.5)));
		assert!(shown.iter().zip(studio).all(|(shown, studio)| (shown - studio).abs() <= 2.0), "{capture}: {shown:?}, Studio {studio:?}");
	}
}
