// parity-page: measured-rules group="The light on particles and beams"
//! The light a faint beam adds, against a Roblox 0.751 client recorded with our own automation tool (studio-automation beamstep, graphics
//! quality level 21, two takes, the middles of the stacks the same in both): stacks of 50 additive beams facing the camera before a black Neon wall in the dark.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, ContentId, NumberSequence, NumberSequenceKeypoint, Ref};

use super::documented_tests::{SIDE, Studio, lit};
use crate::scene::build::{ModelBuilder, PartSpec, cframe};

/// ExposureCompensation, each beam's opacity (of 255) and Brightness, and the level of each stack, its beams' grey from 12 to 255 of 255;
/// `None` where the client drew none or not all of the beams.
type Row = (f32, f32, f32, [Option<i32>; 24]);

const fn levels(runs: &[(i32, usize)]) -> [Option<i32>; 24] {
	let (mut row, mut run, mut at) = ([None; 24], 0, 0);
	while run < runs.len() {
		let mut left = runs[run].1;
		while left > 0 {
			row[at] = Some(runs[run].0);
			(at, left) = (at + 1, left - 1);
		}
		run += 1;
	}
	row
}

const ROWS: [Row; 7] = [
	(-2.0, 1.01, 4.0, levels(&[(0, 6), (11, 12), (34, 5)])),
	(-2.0, 3.01, 1.0, levels(&[(0, 4), (11, 8), (34, 8), (66, 2)])),
	(0.0, 1.01, 0.25, levels(&[(1, 13), (14, 11)])),
	(0.0, 1.01, 1.0, levels(&[(1, 6), (14, 12), (39, 5)])),
	(0.0, 1.01, 4.0, levels(&[(1, 3), (14, 6), (39, 6), (71, 6), (104, 2)])),
	(2.0, 1.01, 0.25, levels(&[(3, 6), (20, 12), (48, 2), (49, 4)])),
	(2.0, 3.01, 0.25, levels(&[(3, 2), (21, 4), (48, 4), (81, 4), (114, 4), (145, 4), (170, 1)])),
];

/// Studs between two stacks, and how many of them stand side by side.
const APART: f32 = 0.42;
const ACROSS: usize = 12;

fn place(stack: usize) -> Vec3 {
	Vec3::new(((stack % ACROSS) as f32 - (ACROSS as f32 - 1.0) * 0.5) * APART, if stack < ACROSS { 0.5 } else { -0.5 }, 0.0)
}

/// 24 stacks of 50 beams, two rows of twelve, before the wall
fn stacks(white: &ContentId, opacity: f32, brightness: f32) -> ModelBuilder {
	let constant = |value: f32| NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, value, 0.0), NumberSequenceKeypoint::new(1.0, value, 0.0)] };
	let mut model = ModelBuilder::new("Steps");
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Z * 2.5), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, cast_shadow: false, ..Default::default() });
	for stack in 0..24 {
		let end = |side: f32| cframe(Affine3A::from_translation(place(stack) + Vec3::X * side * APART * 0.4));
		let ends: [Ref; 2] = [-1.0, 1.0].map(|side| model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", end(side))));
		let grey = (12.0 + 243.0 * stack as f32 / 23.0).round() / 255.0;
		let color = Color3::new(grey, grey, grey);
		for _ in 0..50 {
			let builder = InstanceBuilder::new("Beam")
				.with_property("Texture", white.clone())
				.with_property("Color", ColorSequence { keypoints: vec![ColorSequenceKeypoint::new(0.0, color), ColorSequenceKeypoint::new(1.0, color)] })
				.with_property("Transparency", constant(1.0 - opacity / 255.0))
				.with_property("Brightness", brightness)
				.with_property("LightEmission", 1.0f32)
				.with_property("LightInfluence", 0.0f32)
				.with_property("Width0", 0.6f32)
				.with_property("Width1", 0.6f32)
				.with_property("Segments", 2i32)
				.with_property("FaceCamera", true);
			let beam = model.child(holder, builder);
			model.set(beam, "Attachment0", ends[0]);
			model.set(beam, "Attachment1", ends[1]);
		}
	}
	model
}

/// Each beam's light is rounded to a whole step of the exposed picture before it is added, as a particle's is (common.wgsl `target_steps`):
/// 50 beams of less than half a step add nothing, and the stack brightens in jumps of 50 steps.
#[test]
#[ignore = "known failing: 22 of 162 differ: Roblox takes a beam's light a step up from 0.56 of one, r-object from half of one, so the stacks between come out a jump of 50 steps too bright: EV 0, opacity 1.01 / 255, Brightness 0.25, stack 11 is 0.508 of a step a beam and shows 13, Studio 1"]
fn a_faint_beam_adds_its_light_in_whole_steps() {
	let studio = Studio::new("beam-steps");
	let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
	// the camera looks along +Z from 10 studs off at 30 degrees: +X is to the left
	let pixels = SIDE as f32 / (2.0 * 10.0 * 15f32.to_radians().tan());
	let mut off = Vec::new();
	for (exposure, opacity, brightness, recorded) in ROWS {
		let scene = lit(stacks(&white, opacity, brightness), |environment| {
			environment.exposure_compensation = exposure;
			// (the fog's share as recorded, the stacks 100 studs off and the wall 120 with the default FogEnd: its light on the black wall is
			// what the levels of 1 and 3 without a beam are, and the beams add to it)
			environment.fog_end = 10_000.0;
		});
		let picture = studio.picture(&scene, 0.0);
		for (stack, level) in recorded.into_iter().enumerate() {
			let Some(level) = level else { continue };
			let at = place(stack);
			let (x, y) = ((SIDE as f32 * 0.5 - at.x * pixels) as usize, (SIDE as f32 * 0.5 - at.y * pixels) as usize);
			let ours = picture[(y * SIDE + x) * 4 + 1] as i32;
			if (ours - level).abs() > 1 {
				off.push(format!("EV {exposure}, opacity {opacity} / 255, Brightness {brightness}, stack {stack}: {ours}, recorded {level}"));
			}
		}
	}
	assert!(off.is_empty(), "{} stacks off:\n{}", off.len(), off.join("\n"));
}
