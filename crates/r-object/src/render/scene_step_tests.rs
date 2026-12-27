//! The fixed noise a Roblox client gives its surfaces ([`SCENE_STEP`], mesh.wgsl `grain`), and the switch that leaves it out.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::Environment;
use crate::scene::build::{ModelBuilder, PartSpec};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const GRAY: u8 = 100;
const PLASTIC: u32 = 272;
const NEON: u32 = 288;
const GLASS: u32 = 1568;

/// Interleaved gradient noise at a pixel's centre, 0 to 1
fn noise(x: u32, y: u32) -> f64 {
	(52.982_918_9 * (0.067_110_56 * (f64::from(x) + 0.5) + 0.005_837_15 * (f64::from(y) + 0.5)).fract()).fract()
}

/// Whether the noise is too near its wrap from 1 to 0 to say which end the shader's 32-bit floats put it at: over the picture they are up
/// to 0.00012 off [`noise`]. An Apple M4 Pro draws pixel (274, 21), 0.00007 here, as 0.99999.
fn at_the_wrap(noise: f64) -> bool {
	noise.min(1.0 - noise) < 0.0002
}

/// The exposure that puts the wall's √light at `steps` of the scene target's
fn exposure(steps: f64) -> f32 {
	(2.0 * (steps * f64::from(SCENE_STEP) / (f64::from(AMBIENT_SCALE).sqrt() * f64::from(GRAY) / 255.0)).log2()) as f32
}

struct Bench {
	plain: Renderer,
	grainy: Renderer,
	_state: FixtureState,
}

/// What stands before the wall: a square of a material, how see-through it is
#[derive(Clone, Copy)]
struct Square(u32, f32);

impl Bench {
	fn new() -> Self {
		let state = FixtureState::new("scene-steps");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let plain = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		Self { grainy: plain.with_scene_steps(true), plain, _state: state }
	}

	/// A SmoothPlastic wall of [`GRAY`] under an Ambient of 1 alone fills the picture up to a square at its middle and the
	/// background at its left: the red channel.
	fn draw(renderer: &Renderer, square: Square, exposure: f32, background: f32) -> Vec<u8> {
		let mut model = ModelBuilder::new("Wall");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(-20.0, 0.0, 0.0)), size: Vec3::new(60.0, 60.0, 1.0), color: [GRAY; 3], material: PLASTIC, cast_shadow: false, ..Default::default() });
		model.part(&PartSpec { name: "Square".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -1.0)), size: Vec3::new(4.0, 4.0, 0.2), color: [90; 3], material: square.0, transparency: square.1, cast_shadow: false, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment = Environment {
			brightness: 0.0,
			ambient: Vec3::ONE,
			outdoor_ambient: Vec3::ZERO,
			environment_diffuse_scale: 0.0,
			environment_specular_scale: 0.0,
			global_shadows: false,
			fog_end: 1e9,
			exposure_compensation: exposure,
			// (contact shade looks 19 pixels far whatever the size, so in so small a picture the square darkens the wall it is read beside)
			ambient_occlusion_intensity: 0.0,
			..Environment::default()
		};
		let view = ViewRequest {
			width: WIDTH,
			height: HEIGHT,
			camera: CameraSpec::LookAt { eye: [0.0, 0.0, -30.0], target: [0.0; 3], fov: 40.0 },
			background: Background::Light([background; 3]),
			bloom: false,
			..Default::default()
		};
		let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).expect("a render");
		images[0].rgba.iter().step_by(4).copied().collect()
	}
}

/// The pixels of the wall alone, clear of the square and the wall's own edge
fn wall_pixels() -> impl Iterator<Item = (u32, u32)> {
	(0..HEIGHT).flat_map(|y| (85..135).chain(185..WIDTH).map(move |x| (x, y)))
}

/// How often the level changes from a pixel to the next along a row, on average over the rows
fn changes(picture: &[u8], columns: std::ops::Range<u32>) -> f64 {
	let rows = HEIGHT / 2 - 10..HEIGHT / 2 + 10;
	let changed = rows.clone().flat_map(|y| columns.clone().skip(1).map(move |x| (y * WIDTH + x) as usize)).filter(|&at| picture[at] != picture[at - 1]).count();
	changed as f64 / rows.len() as f64
}

/// An even wall goes from one level to the next pixel by pixel as the light grows, in the order of the noise, and the light it takes from
/// the first pixel to the last is a step of the scene target.
#[test]
fn a_flat_wall_crosses_a_level_in_the_noises_order() {
	const RANGE: u32 = 120;
	let bench = Bench::new();
	// (by the level crossed from: the wall's steps and the share of its pixels a level up)
	let mut crossed: std::collections::BTreeMap<u8, Vec<(u32, f64, f64)>> = std::collections::BTreeMap::new();
	// (the pixel farthest out of the noise's order, in steps, and where that was)
	let mut farthest = (0f64, String::new());
	for at in 0..RANGE {
		let steps = 178.0 + f64::from(at) * 0.05;
		let picture = Bench::draw(&bench.grainy, Square(NEON, 0.0), exposure(steps), 0.2);
		let levels: Vec<(f64, u8)> = wall_pixels().map(|(x, y)| (noise(x, y), picture[(y * WIDTH + x) as usize])).collect();
		let low = levels.iter().map(|&(_, level)| level).min().unwrap();
		let high = levels.iter().map(|&(_, level)| level).max().unwrap();
		assert!(high - low <= 1, "levels {low} to {high} at {steps:.2} steps");
		let share = levels.iter().filter(|&&(_, level)| level > low).count() as f64 / levels.len() as f64;
		if (0.1..0.9).contains(&share) {
			let turn = 1.0 - share;
			let out = levels.iter().filter(|&&(noise, level)| !at_the_wrap(noise) && (level > low) != (noise > turn)).map(|&(noise, _)| (noise - turn).abs()).fold(0.0, f64::max);
			if out > farthest.0 {
				farthest = (out, format!("{share:.2} of the pixels at {high} at {steps:.2} steps"));
			}
			crossed.entry(low).or_default().push((at, steps, share));
		}
	}
	// (the scene target's 16-bit floats hold the wall's root to a fifth of a step)
	assert!(farthest.0 <= 0.16, "a pixel is {:.3} of a step out of the noise's order with {}", farthest.0, farthest.1);
	// (only crossings the range shows whole: those same floats bend one that is cut off by up to a quarter)
	let widths: Vec<f64> = crossed.values().filter(|shares| shares[0].0 > 0 && shares[shares.len() - 1].0 < RANGE - 1).map(|shares| {
		let count = shares.len() as f64;
		let (x, y) = (shares.iter().map(|s| s.1).sum::<f64>() / count, shares.iter().map(|s| s.2).sum::<f64>() / count);
		shares.iter().map(|s| (s.1 - x).powi(2)).sum::<f64>() / shares.iter().map(|s| (s.1 - x) * (s.2 - y)).sum::<f64>()
	}).collect();
	assert!(widths.len() > 1 && widths.iter().all(|width| (width - 1.0).abs() < 0.2), "from the first pixel to the last {widths:.3?} steps");
}

/// Neon and see-through plastic have the noise as the wall does, Glass and the background don't, and without the switch nothing has.
#[test]
fn only_the_recorded_surfaces_have_the_noise() {
	let bench = Bench::new();
	let middle = WIDTH / 2 - 12..WIDTH / 2 + 12;
	for (name, square, has_noise) in [("Neon", Square(NEON, 0.0), true), ("SmoothPlastic", Square(PLASTIC, 0.0), true), ("see-through SmoothPlastic", Square(PLASTIC, 0.3), true), ("Glass", Square(GLASS, 0.0), false)] {
		let (mut most, mut wall, mut behind, mut plain) = (0f64, 0f64, 0f64, 0f64);
		for step in 0..24 {
			let exposure = exposure(170.3 + f64::from(step) * 1.37);
			let picture = Bench::draw(&bench.grainy, square, exposure, 0.2);
			most = most.max(changes(&picture, middle.clone()));
			wall = wall.max(changes(&picture, 200..224));
			behind = behind.max(changes(&picture, 20..44));
			plain = plain.max(changes(&Bench::draw(&bench.plain, square, exposure, 0.2), 200..224));
		}
		assert!(if has_noise { most > 6.0 } else { most < 2.0 }, "{name}: {most} changes a row");
		assert!(wall > 6.0 && behind == 0.0 && plain == 0.0, "{name}: {wall} changes a row on the wall, {behind} on the background, {plain} on the wall without the noise");
	}
}
