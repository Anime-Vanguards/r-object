// parity-page: measured-rules group="Bloom in the edit view"
//! The bloom (docs/rendering.md "Post effects and bloom") against an unmodified Studio in Edit mode, recorded through its public API
//! (studio-harness, Studio 0.751.0.7511598), graphics quality level 21, a 1004 x 624 view, two takes in one session. What lies beside
//! a Neon part glowing into it: flat-sun-0 (bd1cdc333a2f46757680f98d), the middle 640 x 360 of the view, a red 4 x 0.2 x 4 Neon plate
//! that casts no shadow on a green SmoothPlastic floor under the sun alone (ClockTime 14.5, Brightness 3, no ambient or environment
//! light), seen from 14 studs up. Faint areas under a BloomEffect of Intensity 1, Size 24 and Threshold 0: faint--2-16, -24, -32, -40,
//! -48, -64 and -96, and faint-0-8, -12, -16, -20, -24, -32 and -48, each one SmoothPlastic wall of that gray filling the view under an
//! Ambient of 1 alone, at ExposureCompensation -2 and 0, saved as JPEG. Both takes agree at every pixel of the plate and of the walls.

use super::*;
use crate::scene::Environment;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::PostEffect;

/// `parts` under `environment` in the recorded view: the green level (0-255) of each pixel, row by row.
fn green(renderer: &Renderer, parts: &[PartSpec], environment: Environment, camera: CameraSpec) -> Vec<u8> {
	let mut model = ModelBuilder::new("Glow");
	for part in parts {
		model.part(part);
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = environment;
	let view = ViewRequest { width: 1004, height: 624, camera, background: Background::Color([0.0; 3]), ..Default::default() };
	let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).expect("a render");
	images[0].rgba.iter().skip(1).step_by(4).copied().collect()
}

/// `test` with a renderer whose state folder is its own.
fn drawn(name: &str, test: impl FnOnce(&Renderer)) {
	let state = std::env::temp_dir().join(format!("r-object-{name}-test-{}", std::process::id()));
	std::fs::create_dir_all(&state).unwrap();
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
	test(&Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"));
	let _ = std::fs::remove_dir_all(&state);
}

/// No light but what a test adds.
fn dark() -> Environment {
	Environment { brightness: 0.0, ambient: Vec3::ZERO, outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Environment::default() }
}

/// The green levels down the middle column of flat-sun-0 (x 320 of the recording, 502 of the view), from the plate's far edge in
/// (rows 98 to 103) and up to its near edge (rows 258 to 263; 132 more in the view). With every channel of a texel weighed by its
/// brightest one (bloom.wgsl `weights`) the floor's green came out 2 to 5 levels too high there.
#[test]
fn a_green_floor_glows_into_a_red_neon_plate_as_in_studio() {
	drawn("neon-edge", |renderer| {
		let floor = PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::Y * -0.5), size: Vec3::new(64.0, 1.0, 64.0), color: [0, 255, 0], material: 272, ..Default::default() };
		let plate = PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(Vec3::Y * 0.1), size: Vec3::new(4.0, 0.2, 4.0), color: [255, 0, 0], material: 288, cast_shadow: false, ..Default::default() };
		let sun = Environment { clock_time: 14.5, geographic_latitude: 38.0, brightness: 3.0, shadow_softness: 0.2, global_shadows: true, ..dark() };
		// (the field of view whose middle 360 of 624 rows show 33.6 degrees)
		let shown = green(renderer, &[floor, plate], sun, CameraSpec::LookAt { eye: [0.0, 14.0, 3.0], target: [0.0; 3], fov: 55.2483 });
		let column = |rows: [usize; 6]| rows.map(|row| shown[(row + 132) * 1004 + 502]);
		let (far, near) = (column([98, 99, 100, 101, 102, 103]), column([258, 259, 260, 261, 262, 263]));
		let off = |shown: [u8; 6], studio: [u8; 6]| shown.iter().zip(studio).map(|(shown, studio)| shown.abs_diff(studio)).max().unwrap();
		assert!(off(far, [63, 64, 36, 19, 18, 17]) <= 2 && off(near, [9, 12, 14, 33, 63, 64]) <= 2, "far edge {far:?}, near edge {near:?}");
	});
}

/// The green level of each wall, the mean of the recording's middle 640 x 360: the same at ExposureCompensation 0 for half the gray,
/// so what is taken off a faint area is taken after the exposure. A threshold 0.001 over 0, as before, left them 0.65 of a level too
/// high on average (render/bloom.rs bloom_parameters).
#[test]
fn a_faint_wall_glows_at_threshold_0_as_in_studio() {
	const STUDIO: [(u8, f32); 7] = [(16, 2.0), (24, 6.0), (32, 11.0), (40, 17.96), (48, 25.94), (64, 44.0), (96, 86.17)];
	drawn("faint-walls", |renderer| {
		let mut walls = Vec::new();
		for (exposure, share) in [(-2.0f32, 1), (0.0, 2)] {
			for (gray, studio) in STUDIO.map(|(gray, studio)| (gray / share, studio)) {
				let wall = PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Z * -20.0), size: Vec3::new(300.0, 300.0, 1.0), color: [gray; 3], material: 272, cast_shadow: false, ..Default::default() };
				let light = Environment { ambient: Vec3::ONE, fog_color: Vec3::ZERO, exposure_compensation: exposure, effects: vec![PostEffect::Bloom { intensity: 1.0, size: 24.0, threshold: 0.0 }], ..dark() };
				let shown = green(renderer, &[wall], light, CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -20.0], fov: 64.4942 });
				let level = shown.iter().map(|&level| level as f32).sum::<f32>() / shown.len() as f32;
				walls.push((exposure, gray, level, studio));
			}
		}
		let off = walls.iter().map(|(_, _, level, studio)| (level - studio).abs()).sum::<f32>() / walls.len() as f32;
		assert!(off <= 0.5 && walls.iter().all(|(_, _, level, studio)| (level - studio).abs() <= 2.0), "{off} off on average (EV, gray, level, Studio's): {walls:?}");
	});
}
