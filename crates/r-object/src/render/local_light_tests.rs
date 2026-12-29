//! Local lights against Studio recordings taken through the public API (studio-harness, Studio 0.751.630) and the scene
//! board (studio-automation, Studio 0.751.0.7511587).

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Color3;

pub(super) struct Views {
	renderer: Renderer,
	state: FixtureState,
}

impl Views {
	pub(super) fn new() -> Self {
		let state = FixtureState::new("local light");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	/// A Sky of one colour of the test's own (no Roblox install needed), no sun or moon drawn
	pub(super) fn sky(&self) -> crate::scene::environment::Sky {
		let path = self.state.path().join("sky.png");
		crate::output::write_png(&path, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
		let uri = file_uri(&path);
		crate::scene::environment::Sky { skybox: std::array::from_fn(|_| uri.clone()), celestial_bodies_shown: false, ..Default::default() }
	}

	/// The mean level (0-255) of the pixels round `point` seen from `eye`, in a view a degree wide
	pub(super) fn level(&self, scene: &Scene, eye: Vec3, point: Vec3) -> f32 {
		let view = ViewRequest { width: 8, height: 8, camera: CameraSpec::LookAt { eye: eye.to_array(), target: point.to_array(), fov: 0.2 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(scene, &[view]).unwrap();
		let image = &images[0];
		image.rgba.chunks(4).map(|pixel| pixel[..3].iter().map(|&channel| channel as f32).sum::<f32>() / 3.0).sum::<f32>() / (image.rgba.len() / 4) as f32
	}

	/// The mean level (0-255) of 3 x 3 pixels round each of `points`, read between pixels (from far off one is a third of a stud, over which a
	/// light's rim falls by 12 levels), in a picture `fov` degrees high looking at `target`: how large a light is on it counts (render::light_shadow_side)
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

/// A shadowed PointLight darkens the floor it grazes (lights.wgsl POINT_SHADOW_WARP, render::light_shadow_side): in the recording, a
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

/// A PointLight's shadow map has more texels in steps by the light's size on the picture, whether its distance, the field of view or its Range
/// makes the size (the recordings 3d-light/lane-lamp-size-*, lane-point-shadow-edges and lane-point-shadow-texels-*: render::light_shadow_side).
#[test]
fn a_point_light_s_shadow_map_grows_in_steps_as_it_is_seen_larger() {
	let side = |size: f32, fov: f32, range: f32| light_shadow_side(false, range, 0.0, range / (size * (fov.to_radians() * 0.5).tan()), fov);
	let steps: [(&[f32], u32); 3] = [(&[0.1, 0.12, 0.15, 0.18, 0.2, 0.22], 128), (&[0.27, 0.3, 0.35, 0.4, 0.45], 256), (&[0.501, 0.6, 0.7, 0.9, 1.1, 2.0, 2.9, 5.5], 384)];
	for (sizes, expected) in steps {
		for &size in sizes {
			for (fov, range) in [(55.0, 10.0), (29.2, 10.0), (55.0, 4.7), (55.0, 15.6)] {
				assert_eq!(side(size, fov, range), expected, "a light of size {size} and Range {range} at a field of view of {fov}");
			}
		}
	}
	assert_eq!(light_shadow_side(false, 16.0, 0.0, 0.0, 55.0), 384, "a light at the camera");
}

/// A SpotLight's shadow map grows in the same steps, by the box round its cone (the recordings 3d-light/lane-spot-size-*, lane-spot-angle-*,
/// lane-spot-large-* and lane-spot-shadow-texels-*; render::light_shadow_side): for each Angle the sizes of its Range measured.
#[test]
fn a_spot_light_s_shadow_map_grows_in_steps_by_the_box_round_its_cone() {
	let measured: [(f32, &[f32], u32); 10] = [
		(90.0, &[0.1, 0.12, 0.15, 0.18, 0.22, 0.3, 0.35], 128),
		(90.0, &[0.4, 0.45, 0.5, 0.6], 256),
		(90.0, &[1.1, 1.9], 384),
		(60.0, &[0.15, 0.18, 0.35], 128),
		(60.0, &[0.51], 256),
		(60.0, &[1.1, 1.9], 384),
		(30.0, &[0.1, 0.12, 0.15, 0.18, 0.35, 0.4, 0.45, 0.5], 128),
		(120.0, &[0.2, 0.22, 0.27, 0.3], 128),
		(120.0, &[0.6], 256),
		(120.0, &[0.7], 384),
	];
	for (angle, sizes, studio) in measured {
		for &size in sizes {
			let side = light_shadow_side(true, 10.0, (angle * 0.5).to_radians().cos(), 10.0 / (size * 27.5f32.to_radians().tan()), 55.0);
			assert_eq!(side, studio, "Angle {angle} at {size}");
		}
	}
}

/// The steps and the reach of the lamps' shadow blurs by their maps, as the shadows of boards 2 studs from a lamp on a wall 10 studs from it
/// show them (studio-automation 3d-light/lane-point-shadow-texels-* and lane-spot-shadow-texels-*, Studio 0.751): each count of steps is the one
/// whose edges come nearest to the recorded ones, 0.3 to 0.6 % of the light off. `tangent`: half the map's width at a distance of 1.
#[test]
fn a_lamps_shadow_blur_has_as_many_steps_as_recorded() {
	let point = 1.053_780_1f32;
	let spot = |angle: f32| (angle * 0.5).to_radians().tan();
	let measured = [
		(0.0f32, point, 128.0f32, 5.0f32, 4u32),
		(0.0, point, 256.0, 10.0, 6),
		(0.0, point, 384.0, 15.0, 7),
		(1.0, spot(30.0), 128.0, 24.0, 8),
		(1.0, spot(30.0), 384.0, 24.0, 8),
		(1.0, spot(60.0), 128.0, 16.0, 7),
		(1.0, spot(120.0), 128.0, 5.0, 4),
		(1.0, spot(120.0), 256.0, 10.0, 6),
	];
	for (kind, tangent, side, steps, reach) in measured {
		let found = blur_steps(shadow_width(kind) / (2.0 * tangent / side));
		assert_eq!((found, blur_reach(found)), (steps, reach), "kind {kind}, tangent {tangent}, {side} texels");
	}
}

/// A SurfaceLight's shadow map grows in the same steps as a SpotLight's of its Angle and Range at its face's place (studio-automation
/// 3d-light/lane-surface-shadow-small and -narrow, a field of view of 20: Angle, Range, distance, the map found from its shadows' edges), and its
/// blur is the hard one of fewer than two steps at each size.
#[test]
fn a_surface_light_s_shadow_map_grows_in_the_spot_light_s_steps() {
	// 0.6 of a texel wide in those recordings
	let [middle, side] = SUN_BLUR_HARD;
	assert!(blur_steps(shadow_width(2.0)) < 2.0 && ((2.0 * side / (middle + 2.0 * side)).sqrt() - 0.6).abs() < 0.03);
	let measured = [
		(90.0f32, 12.06f32, 228.2f32, 128u32),
		(90.0f32, 20.7f32, 218.3f32, 256u32),
		(60.0f32, 15.46f32, 221.0f32, 128u32),
		(60.0f32, 26.37f32, 221.4f32, 256u32),
		(90.0f32, 12.06f32, 228.0f32, 128u32),
		(90.0f32, 20.7f32, 217.9f32, 256u32),
		(110.0f32, 10.72f32, 223.8f32, 128u32),
		(30.0f32, 36.03f32, 217.7f32, 256u32),
		(0.0f32, 15.0f32, 42.4f32, 384u32),
		(20.0f32, 15.0f32, 41.2f32, 384u32),
		(45.0f32, 14.0f32, 41.7f32, 384u32),
		(70.0f32, 14.0f32, 42.1f32, 384u32),
		(0.0f32, 12.0f32, 43.3f32, 256u32),
		(0.0f32, 18.0f32, 41.2f32, 384u32),
		(20.0f32, 12.0f32, 40.9f32, 384u32),
		(45.0f32, 14.0f32, 41.6f32, 384u32),
		(30.0f32, 15.0f32, 41.5f32, 384u32),
		(60.0f32, 14.0f32, 44.4f32, 384u32),
	];
	for (angle, range, distance, expected) in measured {
		let side = light_shadow_side(true, range, (angle * 0.5).to_radians().cos(), distance, 20.0);
		assert_eq!(side, expected, "Angle {angle}, Range {range}, {distance} studs off");
	}
}

/// A lamp facing down over an otherwise dark floor. The cone tests isolate its light in a close view.
fn cone_floor(kind: LightKind, angle: f32, height: f32) -> Scene {
	let floor = PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(24.0, 1.0, 24.0), color: [204; 3], material: 272, ..Default::default() };
	let mut scene = super::docs_light_tests::scene(&[floor], &[], vec![]);
	scene.lights.push(crate::scene::Light {
		path: "Lamp".into(),
		kind,
		cframe: Affine3A::from_translation(Vec3::Y * height),
		part_size: Vec3::new(4.0, 0.4, 4.0),
		color: Vec3::ONE,
		brightness: 3.0,
		range: 12.0,
		angle,
		face: 4,
		shadows: false,
		placed: false,
	});
	scene
}

/// Range is measured from the face. The inset the light shines from would put the point at 0.095 beyond Range 0.1. What lies no farther
/// behind the face than that inset is lit, as the rim round it is (a_surface_light_lights_the_rim_round_its_face_as_recorded).
#[test]
fn a_surface_light_fades_from_its_face_even_at_short_range() {
	let views = Views::new();
	let level = |gap: f32, range: f32| {
		let mut scene = cone_floor(LightKind::Surface, 0.0, 0.2 + gap);
		scene.lights[0].range = range;
		views.level(&scene, Vec3::new(0.0, 0.3, 0.2), Vec3::ZERO)
	};
	let dark = level(0.095, 0.0);
	let [inner, rim, outside, inset, behind] = [0.085, 0.095, 0.105, -0.005, -0.015].map(|gap| level(gap, 0.1));
	assert!(inner > rim && rim > dark, "inner {inner}, rim {rim}, dark {dark}");
	assert!(inset > inner, "inside the inset {inset}, inner {inner}");
	assert_eq!([outside, behind], [dark, dark]);
}

/// lights/surface-angle-90 and surface-face-Bottom: the cone starts 0.01 studs behind the face.
/// Compare equal slopes both at full strength and in the fade. The face is large enough to bring the
/// diffuse cosine to one throughout.
#[test]
fn a_surface_light_opens_just_behind_its_face() {
	let views = Views::new();
	let level = |gap: f32, beyond: f32, range: f32| {
		let mut scene = cone_floor(LightKind::Surface, 90.0, 0.2 + gap);
		scene.lights[0].range = range;
		let at = Vec3::new(2.0 + beyond, 0.0, 0.0);
		views.level(&scene, at + Vec3::new(0.0, 0.3, 0.2), at)
	};
	// Sample 0.85 times the depth from the cone origin past the edge, then outside the cone.
	let near = level(0.49, 0.425, 12.0);
	let far = level(4.99, 4.25, 12.0);
	let outside = level(0.49, 0.55, 12.0);
	assert!(far > outside && (near - far).abs() <= 2.0, "near {near}, far {far}, outside {outside}");

	// Same slope, now 85% of Range from the physical edge. At these distances the extra
	// attenuation beyond the smoothstep differs by less than 0.2%.
	let faded = |gap: f32, beyond: f32| level(gap, beyond, gap.hypot(beyond) / 0.85);
	let near_fade = faded(0.19, 0.17);
	let far_fade = faded(1.99, 1.7);
	assert!(near_fade > outside && near_fade < near && (near_fade - far_fade).abs() <= 2.0, "near fade {near_fade}, far fade {far_fade}, full {near}, outside {outside}");
}

/// lights/spot-angle-0: at 5 studs the six lit floor pixels in both takes include one 0.025 studs from
/// the axis (red 237) and one 0.059 away (104). At 0.073 the floor is as dark as in lights/disabled.
#[test]
fn a_zero_angle_spot_light_still_has_a_narrow_cone() {
	let views = Views::new();
	let scene = cone_floor(LightKind::Spot, 0.0, 5.0);
	let [centre, rim, outside, dark] = [0.025, 0.059, 0.073, 0.15].map(|x| {
		let at = Vec3::X * x;
		views.level(&scene, at + Vec3::new(0.0, 0.3, 0.2), at)
	});
	assert!(centre > rim && rim > outside && outside == dark, "centre {centre}, rim {rim}, outside {outside}, dark {dark}");
}

/// A local light is measured from the part of a pixel the triangle covers (mesh.wgsl `covered_position`), so the edge the two triangles of
/// a lit floor share shows where the light changes fast. The scene board's crowds/lights-64 (studio-automation board/sim-53d9d2c): blue on
/// that edge reads 145 of 255 between 158 above it and 117 below, where a smooth floor would read 139.
#[test]
fn the_edge_a_lit_floor_s_triangles_share_shows() {
	const SIZE: [u32; 2] = [640, 360];
	let views = Views::new();
	let mut model = ModelBuilder::new("Edge");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(40.0, 1.0, 40.0), color: [255; 3], material: 272, ..Default::default() });
	for at in [-9.0f32, -3.0, 3.0, 9.0].into_iter().flat_map(|along| [Vec3::new(along, 1.0, along + 2.0), Vec3::new(along, 1.0, 2.0 - along)]) {
		let holder = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_translation(at), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(holder, InstanceBuilder::new("PointLight").with_property("Brightness", 3.0f32).with_property("Range", 4.0f32));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
	(environment.clock_time, environment.geographic_latitude) = (0.0, 0.0);
	environment.sky = Some(views.sky());
	let eye = Vec3::new(0.0, 30.0, 14.0);
	let camera = CameraSpec::LookAt { eye: eye.to_array(), target: [0.0; 3], fov: 50.0 };
	let view = ViewRequest { width: SIZE[0], height: SIZE[1], camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = views.renderer.render(&scene, &[view]).unwrap();
	let level = |x: usize, y: usize| images[0].rgba[(y * SIZE[0] as usize + x) * 4] as f32;
	let ahead = (-eye).normalize();
	let right = ahead.cross(Vec3::Y).normalize();
	let up = right.cross(ahead);
	let scale = SIZE[1] as f32 / 2.0 / 25.0f32.to_radians().tan();
	// how far a pixel stands out of the ones above and below it, most along the line z = turn x
	let edge = |turn: f32| {
		(-120..=120)
			.map(|step| {
				let along = step as f32 * 0.1;
				let offset = Vec3::new(along, 0.0, turn * along) - eye;
				let depth = offset.dot(ahead);
				let (x, y) = (SIZE[0] as f32 / 2.0 + scale * offset.dot(right) / depth, SIZE[1] as f32 / 2.0 - scale * offset.dot(up) / depth);
				let (x, y) = (x as usize, y as usize);
				(level(x, y) - (level(x, y - 1) + level(x, y + 1)) / 2.0).abs()
			})
			.fold(0.0f32, f32::max)
	};
	let (one, other) = (edge(1.0), edge(-1.0));
	assert!(one.max(other) >= 3.0 + one.min(other), "the two diagonals stand out by {one} and {other} of 255");
}
