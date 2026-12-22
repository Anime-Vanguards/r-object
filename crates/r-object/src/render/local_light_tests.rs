//! Local lights against Studio recordings taken through the public API (studio-harness, Studio 0.751.630): the scenes
//! are rebuilt here from the recording's own script and read at the recording's camera.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Color3;

struct Views {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Views {
	fn new() -> Self {
		static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
		let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		let state = std::env::temp_dir().join(format!("r-object-local-light-test-{}-{id}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	/// A Sky of one colour of the test's own (no Roblox install needed), no sun or moon drawn
	fn sky(&self) -> crate::scene::environment::Sky {
		let path = self.state.join("sky.png");
		crate::output::write_png(&path, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
		let uri = format!("file:///{}", path.display().to_string().replace('\\', "/"));
		crate::scene::environment::Sky { skybox: std::array::from_fn(|_| uri.clone()), celestial_bodies_shown: false, ..Default::default() }
	}

	/// The mean level (0-255) of the pixels round `point` seen from `eye`, in a view a degree wide
	fn level(&self, scene: &Scene, eye: Vec3, point: Vec3) -> f32 {
		let view = ViewRequest { width: 8, height: 8, camera: CameraSpec::LookAt { eye: eye.to_array(), target: point.to_array(), fov: 0.2 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(scene, &[view]).unwrap();
		let image = &images[0];
		image.rgba.chunks(4).map(|pixel| pixel[..3].iter().map(|&channel| channel as f32).sum::<f32>() / 3.0).sum::<f32>() / (image.rgba.len() / 4) as f32
	}

	/// The mean level (0-255) of 3 x 3 pixels round each of `points`, read between pixels (from far off one is a third of a stud, over which a
	/// light's rim falls by 12 levels), in a picture `fov` degrees high looking at `target`: how large a light is on it counts (render::light_shadow_spread)
	fn levels_in_view(&self, scene: &Scene, eye: Vec3, target: Vec3, fov: f32, points: &[Vec3]) -> Vec<f32> {
		const SIZE: [u32; 2] = [960, 540];
		let camera = CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov };
		let view = ViewRequest { width: SIZE[0], height: SIZE[1], camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(scene, &[view]).unwrap();
		let ahead = (target - eye).normalize();
		let right = ahead.cross(Vec3::Y).normalize();
		let up = right.cross(ahead);
		let (middle, half) = (SIZE[0] as f32 / 2.0, SIZE[1] as f32 / 2.0);
		let read = |point: &Vec3| {
			let offset = *point - eye;
			let scale = half / (fov.to_radians() / 2.0).tan() / offset.dot(ahead);
			// (a pixel's level stands at its centre)
			let (x, y) = (middle + scale * offset.dot(right) - 0.5, half - scale * offset.dot(up) - 0.5);
			let mean = |x: usize, y: usize| (0..9).map(|index| images[0].rgba[((y + index / 3 - 1) * SIZE[0] as usize + x + index % 3 - 1) * 4] as f32).sum::<f32>() / 9.0;
			let (column, row) = (x as usize, y as usize);
			let across = |row: usize| mean(column, row) + (mean(column + 1, row) - mean(column, row)) * x.fract();
			across(row) + (across(row + 1) - across(row)) * y.fract()
		};
		points.iter().map(read).collect()
	}
}

impl Drop for Views {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// point-light-variants (`3d-light/point-light-variants/2026-12-16-175910-be90ef`): a white SmoothPlastic floor at night,
/// a white PointLight of Brightness 2 and Range 16 three studs over it without Shadows at (-36, 3, -18), the same light
/// with Shadows at (0, 3, 18), seen from (0, 160, 40).
fn variants(views: &Views) -> Scene {
	let mut model = ModelBuilder::new("Variants");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(120.0, 1.0, 84.0), color: [255; 3], material: 272, ..Default::default() });
	for (name, at, shadows) in [("White2", Vec3::new(-36.0, 3.0, -18.0), false), ("White2Shadows", Vec3::new(0.0, 3.0, 18.0), true)] {
		let holder = model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(holder, InstanceBuilder::new("PointLight").with_property("Brightness", 2.0f32).with_property("Range", 16.0f32).with_property("Color", Color3::new(1.0, 1.0, 1.0)).with_property("Shadows", shadows));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
	(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (0.0, 0.0, true);
	environment.sky = Some(views.sky());
	scene
}

/// A shadowed PointLight darkens the floor it grazes (lights.wgsl POINT_SHADOW_WARP, render::light_shadow_spread): in the recording, a
/// view 55 degrees high from 160 studs up, the floor 11, 12 and 13 studs from the shadowed light reads 183, 164 and 129 of 255, where the
/// unshadowed light's floor reads 188, 171 and 135 at those distances, 6 of 255 darker on average. Read in that view, as the light's size on the
/// picture sets how soft its shadow is. A known miss: 13 studs out r-object's floor is 9.0 darker, Studio's 6 (11 and 12 studs out within 0.6);
/// why is not known.
#[test]
fn a_shadowed_point_light_darkens_the_floor_it_grazes_as_studio_does() {
	let views = Views::new();
	let scene = variants(&views);
	let eye = Vec3::new(0.0, 160.0, 40.0);
	let points = |x: f32, z: f32| [11.0f32, 12.0, 13.0].map(|distance| Vec3::new(x - distance, 0.0, z));
	let shadowed = views.levels_in_view(&scene, eye, Vec3::ZERO, 55.0, &points(0.0, 18.0));
	let open = views.levels_in_view(&scene, eye, Vec3::ZERO, 55.0, &points(-36.0, -18.0));
	let studio_shadowed = [183.0, 164.0, 129.0];
	for (index, studio) in studio_shadowed.into_iter().enumerate() {
		assert!((shadowed[index] - studio).abs() <= 4.0, "the shadowed light's floor {} studs out: {}, Studio {studio}", 11 + index, shadowed[index]);
	}
	let darker = (0..3).map(|index| open[index] - shadowed[index]).sum::<f32>() / 3.0;
	assert!(darker >= 3.5, "the shadowed light's floor 11-13 studs out is {darker} of 255 darker than the unshadowed light's, Studio's 6 ({shadowed:?}, {open:?})");
}

/// How soft a shadowed PointLight's shadow is goes in steps by the light's size on the picture, whether its distance, the field of view or its
/// Range makes the size (the recordings 3d-light/lane-lamp-size-*: render::light_shadow_spread).
#[test]
fn a_point_light_s_shadow_softens_in_steps_as_it_is_seen_smaller() {
	let spread = |size: f32, fov: f32, range: f32| light_shadow_spread(false, range, 0.0, range / (size * (fov.to_radians() * 0.5).tan()), fov);
	let steps: [(&[f32], f32); 4] = [(&[0.1, 0.12, 0.15, 0.18, 0.2, 0.22], 2.0), (&[0.27, 0.3, 0.35, 0.4, 0.45], 1.4), (&[0.501, 0.6, 0.7, 0.9, 1.1], 1.13), (&[2.0, 2.9, 5.5], 1.0)];
	for (sizes, expected) in steps {
		for &size in sizes {
			for (fov, range) in [(55.0, 10.0), (29.2, 10.0), (55.0, 4.7), (55.0, 15.6)] {
				assert_eq!(spread(size, fov, range), expected, "a light of size {size} and Range {range} at a field of view of {fov}");
			}
		}
	}
	assert_eq!(light_shadow_spread(false, 16.0, 0.0, 0.0, 55.0), 1.0, "a light at the camera");
}

/// A SpotLight's shadow softens in the same steps, by the box round its cone (the recordings 3d-light/lane-spot-size-*, lane-spot-angle-* and
/// lane-spot-large-*; render::light_shadow_spread): for each Angle the sizes of its Range measured, and how wide each asks to be.
#[test]
fn a_spot_light_s_shadow_softens_in_steps_by_the_box_round_its_cone() {
	let measured: [(f32, &[f32], f32); 10] = [
		(90.0, &[0.1, 0.12, 0.15, 0.18, 0.22, 0.3, 0.35], 2.01),
		(90.0, &[0.4, 0.45, 0.5, 0.6], 1.42),
		(90.0, &[1.1, 1.9], 1.18),
		(60.0, &[0.15, 0.18, 0.35], 2.67),
		(60.0, &[0.51], 1.70),
		(60.0, &[1.1, 1.9], 1.26),
		(30.0, &[0.1, 0.12, 0.15, 0.18, 0.35, 0.4, 0.45, 0.5], 3.28),
		(120.0, &[0.2, 0.22, 0.27, 0.3], 1.91),
		(120.0, &[0.6], 1.31),
		(120.0, &[0.7], 1.07),
	];
	for (angle, sizes, studio) in measured {
		for &size in sizes {
			let spread = light_shadow_spread(true, 10.0, (angle * 0.5).to_radians().cos(), 10.0 / (size * 27.5f32.to_radians().tan()), 55.0);
			assert!((spread / studio - 1.0).abs() < 0.08, "Angle {angle} at {size}: {spread} times as wide as up close, Studio {studio}");
		}
	}
}

/// A night with a little ambient light, a floor of 0.8 grey SmoothPlastic with its top at 0, and `add`'s parts
fn on_a_floor(views: &Views, add: impl FnOnce(&mut ModelBuilder)) -> Scene {
	let mut model = ModelBuilder::new("Floor");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(64.0, 1.0, 64.0), color: [204; 3], material: 272, ..Default::default() });
	add(&mut model);
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	// (a little brighter than the recordings' 0.02 and 0.05, for the night sky that lights them and this black one does not)
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::splat(0.086), Vec3::splat(0.086), 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (1.0, 1.0);
	(environment.clock_time, environment.global_shadows) = (0.0, true);
	environment.sky = Some(views.sky());
	scene
}

/// A SurfaceLight of Brightness 1, Range 14 and no Shadows on `face` (NormalId: Back 2, Bottom 4)
fn surface_light(face: u32, angle: f32) -> InstanceBuilder {
	InstanceBuilder::new("SurfaceLight").with_property("Face", rbx_dom_weak::types::Enum::from_u32(face)).with_property("Angle", angle).with_property("Range", 14.0f32).with_property("Brightness", 1.0f32).with_property("Shadows", false)
}

/// A SurfaceLight shines from 0.01 studs behind its face (lights.wgsl SURFACE_LIGHT_BEHIND): a face of 0.3 studs, Angle 90, a quarter of a stud
/// over the floor lights the floor 0.3 and 0.35 studs from under its middle at 146 and 88 of 255 in Studio (0.751, quality 21), where
/// r-object drew 140 and 80 shining from the face itself (this darker night takes up to 4 off each).
#[test]
fn a_surface_light_shines_from_a_little_behind_its_face() {
	let views = Views::new();
	let scene = on_a_floor(&views, |model| {
		let lamp = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.4, 0.0)), size: Vec3::splat(0.3), transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(lamp, surface_light(4, 90.0));
	});
	for (out, studio) in [(0.3f32, 145.6f32), (0.35, 88.4)] {
		// (the pool of a square face is no circle: the mean of sixteen ways round)
		let ring: f32 = (0..16).map(|step| (step as f32 + 0.5) * std::f32::consts::PI / 8.0).map(|turn| views.level(&scene, Vec3::new(0.01, 3.0, 0.0), Vec3::new(out * turn.cos(), 0.0, out * turn.sin()))).sum::<f32>() / 16.0;
		assert!((ring - studio).abs() <= 5.5, "{out} studs out the floor is {ring}, Studio's {studio}");
	}
}

/// A SurfaceLight's own face takes it from behind (lights.wgsl `local_light_share`): no highlight, and the more Fresnel's loss the straighter the
/// face is seen. A plate of 0.8 grey, 4 x 1 x 3 studs, turned 25 degrees, reads 187, 184 and 181 along its lit face in Studio (0.751, quality 21)
/// seen from (7, 6, 9), where r-object drew 203, 204 and 206 with the light before the face; what r-object is still brighter by, up to 4, grows
/// with that loss.
#[test]
fn a_surface_light_lights_its_own_face_from_behind() {
	let views = Views::new();
	let scene = on_a_floor(&views, |model| {
		let place = Affine3A::from_translation(Vec3::new(0.0, 2.0, 0.0)) * Affine3A::from_rotation_y(25f32.to_radians());
		let plate = model.part(&PartSpec { name: "Plate".into(), cframe: place, size: Vec3::new(4.0, 1.0, 3.0), color: [204; 3], material: 272, ..Default::default() });
		model.child(plate, surface_light(2, 90.0).with_property("Range", 8.0f32));
	});
	let eye = Vec3::new(7.0, 6.0, 9.0);
	for (point, studio) in [(Vec3::new(-0.726, 2.0, 1.993), 187.4), (Vec3::new(0.634, 2.0, 1.359), 183.9), (Vec3::new(1.993, 2.0, 0.726), 181.0)] {
		let level = views.level(&scene, eye, point);
		assert!((level - studio).abs() <= 5.0, "the face at {point} is {level}, Studio's {studio}");
	}
	// its sides, behind the face's plane, stay dark
	let side = views.level(&scene, eye, Vec3::new(1.812, 2.0, -0.845) + Vec3::new(0.0, 0.2, 0.0));
	assert!(side < 15.0, "the plate's side is {side}");
}
