// parity-page: measured-rules group="The light on particles and beams"
//! How bright a particle's own light is, against a Roblox 0.751 client recorded with our own automation tool (studio-automation
//! particle-light and particle-day, graphics quality level 21, two takes, every square the same in both): opaque gray squares facing the
//! camera, 100 studs off in the default fog, in a channel no light in the place reaches.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, ContentId, NumberSequence, NumberSequenceKeypoint};

use super::documented_tests::{SIDE, Studio, lit};
use crate::scene::build::{ModelBuilder, PartSpec, cframe};

/// The squares' grays, of 255
const GRAYS: [u8; 24] = [90, 97, 104, 112, 119, 126, 133, 140, 147, 155, 162, 169, 176, 183, 190, 198, 205, 212, 219, 226, 233, 241, 248, 255];

/// ExposureCompensation, LightInfluence and each square's level
const ROWS: [(f32, f32, [i32; 24]); 4] = [
	(0.0, 0.5, [29, 32, 37, 42, 47, 52, 56, 62, 66, 72, 78, 82, 88, 93, 98, 104, 108, 114, 118, 123, 128, 133, 137, 141]),
	(0.0, 0.25, [45, 52, 58, 66, 73, 79, 86, 93, 99, 107, 113, 119, 125, 131, 137, 143, 149, 154, 159, 164, 169, 174, 178, 182]),
	(2.0, 0.5, [91, 101, 110, 122, 131, 140, 148, 156, 164, 171, 178, 184, 190, 195, 200, 205, 209, 212, 216, 219, 222, 225, 227, 230]),
	(2.0, 0.25, [129, 141, 152, 163, 172, 180, 188, 195, 201, 207, 212, 217, 221, 224, 227, 231, 233, 236, 238, 239, 241, 243, 244, 246]),
];

/// Studs between two squares, and how many of them stand side by side
const APART: f32 = 0.42;
const ACROSS: usize = 12;

fn place(square: usize) -> Vec3 {
	Vec3::new(((square % ACROSS) as f32 - (ACROSS as f32 - 1.0) * 0.5) * APART, if square < ACROSS { 0.5 } else { -0.5 }, 0.0)
}

fn squares(white: &ContentId, influence: f32) -> ModelBuilder {
	let mut model = ModelBuilder::new("Grays");
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, cast_shadow: false, ..Default::default() });
	for (square, gray) in GRAYS.into_iter().enumerate() {
		let gray = f32::from(gray) / 255.0;
		let color = Color3::new(gray, gray, gray);
		let mouth = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(place(square)))));
		model.child(
			mouth,
			InstanceBuilder::new("ParticleEmitter")
				.with_property("Texture", white.clone())
				.with_property("Color", ColorSequence { keypoints: vec![ColorSequenceKeypoint::new(0.0, color), ColorSequenceKeypoint::new(1.0, color)] })
				.with_property("Transparency", NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, 0.0, 0.0), NumberSequenceKeypoint::new(1.0, 0.0, 0.0)] })
				.with_property("LightEmission", 0.0f32)
				.with_property("LightInfluence", influence),
		);
	}
	model
}

/// A particle's own light ([`PARTICLE_RADIANCE`](super::particles::PARTICLE_RADIANCE)) and the steps it is rounded to (common.wgsl
/// `TARGET_STEP`) give the recorded levels: at least 89 of these 96 exactly and the others next to them, by calculation 93. A white of 1.9375 with
/// steps of 2.7839 / 1023 gives 84.
#[test]
fn gray_particles_show_the_recorded_levels() {
	let studio = Studio::new("particle-grays");
	let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
	// the camera looks along +Z from 10 studs off at 30 degrees: +X is to the left
	let pixels = SIDE as f32 / (2.0 * 10.0 * 15f32.to_radians().tan());
	let (mut exact, mut off, mut far) = (0, Vec::new(), 0);
	for (exposure, influence, recorded) in ROWS {
		let mut scene = lit(squares(&white, influence), |environment| {
			environment.exposure_compensation = exposure;
			// (the same share of the fog as 100 studs off with the default FogEnd)
			environment.fog_end = 10_000.0;
		});
		assert_eq!(scene.particles.len(), GRAYS.len());
		for emitter in &mut scene.particles {
			(emitter.bursts, emitter.rate, emitter.speed, emitter.size_keys) = (vec![(0.5, 1)], 0.0, (0.0, 0.0), vec![(0.0, 0.36, 0.0), (1.0, 0.36, 0.0)]);
		}
		let picture = studio.picture(&scene, 0.0);
		for (square, level) in recorded.into_iter().enumerate() {
			let at = place(square);
			let (x, y) = ((SIDE as f32 * 0.5 - at.x * pixels) as usize, (SIDE as f32 * 0.5 - at.y * pixels) as usize);
			let ours = picture[(y * SIDE + x) * 4 + 1] as i32;
			if ours == level {
				exact += 1;
			} else {
				far += usize::from((ours - level).abs() > 1);
				off.push(format!("EV {exposure}, LightInfluence {influence}, gray {}: {ours}, recorded {level}", GRAYS[square]));
			}
		}
	}
	assert!(exact >= 89 && far == 0, "{exact} of 96 exact, {far} more than a level off:\n{}", off.join("\n"));
}

/// Particles, beams and trails are rounded to the same steps as the surfaces' noise is made for.
#[test]
fn a_particles_step_is_the_surfaces_step() {
	let step = include_str!("../../shaders/common.wgsl").lines().find_map(|line| line.strip_prefix("const TARGET_STEP: f32 = ")).expect("TARGET_STEP");
	let (range, steps) = step.trim_end_matches(';').split_once(" / ").expect("range / steps");
	assert_eq!(range.parse::<f32>().unwrap() / steps.parse::<f32>().unwrap(), super::SCENE_STEP);
}
