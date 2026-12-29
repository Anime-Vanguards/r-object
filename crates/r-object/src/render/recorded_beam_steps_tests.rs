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

/// Windows' software renderer (WARP) cuts each of a stack's fifty sums down to a number that the target's half floats hold, where a graphics
/// card takes the nearest one. By calculation a stack of three steps a beam or more ends up to 3 levels of 255 lower for it, 64.1, 141.5 and
/// 167.6 for 64.7, 144.5 and 168.4, and one of two steps 47.0 for 47.6: it shows 64, 142, 168 and 47. That is two levels or more under the
/// recorded ones on these stacks alone, by row and stack, and only there they aren't compared.
const CUT_ON_WARP: [(usize, usize); 8] = [(1, 20), (1, 21), (5, 20), (6, 18), (6, 19), (6, 20), (6, 21), (6, 22)];

/// Studs between two stacks, and how many of them stand side by side.
const APART: f32 = 0.42;
const ACROSS: usize = 12;

fn place(stack: usize) -> Vec3 {
	Vec3::new(((stack % ACROSS) as f32 - (ACROSS as f32 - 1.0) * 0.5) * APART, if stack < ACROSS { 0.5 } else { -0.5 }, 0.0)
}

/// 24 stacks of so many beams, two rows of twelve, before the wall; `look`: a stack's grey and opacity (of 1) and its Brightness
fn stacks(white: &ContentId, beams: usize, look: impl Fn(usize) -> (f32, f32, f32)) -> ModelBuilder {
	let constant = |value: f32| NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, value, 0.0), NumberSequenceKeypoint::new(1.0, value, 0.0)] };
	let mut model = ModelBuilder::new("Steps");
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Z * 2.5), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, cast_shadow: false, ..Default::default() });
	for stack in 0..24 {
		let end = |side: f32| cframe(Affine3A::from_translation(place(stack) + Vec3::X * side * APART * 0.4));
		let ends: [Ref; 2] = [-1.0, 1.0].map(|side| model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", end(side))));
		let (grey, opacity, brightness) = look(stack);
		let color = Color3::new(grey, grey, grey);
		for _ in 0..beams {
			let builder = InstanceBuilder::new("Beam")
				.with_property("Texture", white.clone())
				.with_property("Color", ColorSequence { keypoints: vec![ColorSequenceKeypoint::new(0.0, color), ColorSequenceKeypoint::new(1.0, color)] })
				.with_property("Transparency", constant(1.0 - opacity))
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

/// Each beam's light is brought to a whole step of the exposed picture before it is added, as a particle's is (common.wgsl `layer_steps`):
/// 50 beams of less than 0.562 of a step add nothing, and the stack brightens in jumps of 50 steps. Grey 128 and 139 at EV 0, opacity
/// 1.01 / 255 (held as 1 / 255) and Brightness 0.25 are 0.503 and 0.546 of a step and add none.
#[test]
fn a_faint_beam_adds_its_light_in_whole_steps() {
	let studio = Studio::new("beam-steps");
	let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
	// the camera looks along +Z from 10 studs off at 30 degrees: +X is to the left
	let pixels = SIDE as f32 / (2.0 * 10.0 * 15f32.to_radians().tan());
	let software = crate::render::test_gpu().adapter_info.device_type == wgpu::DeviceType::Cpu;
	let mut off = Vec::new();
	for (row, (exposure, opacity, brightness, recorded)) in ROWS.into_iter().enumerate() {
		let scene = lit(stacks(&white, 50, |stack| ((12.0 + 243.0 * stack as f32 / 23.0).round() / 255.0, opacity / 255.0, brightness)), |environment| {
			environment.exposure_compensation = exposure;
			// (the fog's share as recorded, the stacks 100 studs off and the wall 120 with the default FogEnd: its light on the black wall is
			// what the levels of 1 and 3 without a beam are, and the beams add to it)
			environment.fog_end = 10_000.0;
		});
		let picture = studio.picture(&scene, 0.0);
		for (stack, level) in recorded.into_iter().enumerate() {
			let Some(level) = level else { continue };
			if software && CUT_ON_WARP.contains(&(row, stack)) {
				continue;
			}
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

/// ExposureCompensation, then what the first and the last of 24 stacks have, the others evenly between them: opacity and grey (of 255)
/// and the root of Brightness; and the last stack (from 0) that hasn't gone up a step. From 0, 1, 2, 4 and 7 steps in turn.
type Edge = (f32, [f32; 2], [f32; 2], [f32; 2], usize);

const FAINT: [f32; 2] = [4.001; 2];
const FAINTEST: [f32; 2] = [1.001; 2];
const WHITE: [f32; 2] = [255.0; 2];
const EDGES: [Edge; 23] = [
	(0.0, FAINT, WHITE, [0.065475, 0.074205], 12),
	(0.0, FAINT, WHITE, [0.18944, 0.199667], 12),
	(0.0, FAINT, WHITE, [0.313406, 0.325129], 11),
	(0.0, FAINT, WHITE, [0.561213, 0.576178], 11),
	(0.0, FAINT, WHITE, [0.933109, 0.952565], 11),
	(0.0, FAINTEST, WHITE, [0.261899, 0.296819], 12),
	(0.0, FAINTEST, WHITE, [0.757762, 0.798668], 12),
	(0.0, FAINTEST, WHITE, [1.253624, 1.300517], 11),
	(-2.0, FAINT, WHITE, [0.13095, 0.14841], 12),
	(-2.0, FAINT, WHITE, [0.378881, 0.399334], 12),
	(-2.0, FAINT, WHITE, [0.626812, 0.650258], 11),
	(-2.0, FAINT, WHITE, [1.122425, 1.152357], 11),
	(-2.0, FAINT, WHITE, [1.866219, 1.90513], 11),
	(2.0, FAINT, WHITE, [0.032737, 0.037102], 12),
	(2.0, FAINT, WHITE, [0.09472, 0.099833], 12),
	(2.0, FAINT, WHITE, [0.156703, 0.162565], 11),
	(2.0, FAINT, WHITE, [0.280606, 0.288089], 11),
	(2.0, FAINT, WHITE, [0.466555, 0.476282], 11),
	// opacity in whole 255ths, cut down: up at 5, 2 and 10; and so the colour: up at 129 and 61
	(0.0, [3.9, 5.2], WHITE, [0.162128; 2], 19),
	(0.0, [0.9, 2.2], WHITE, [0.214892; 2], 19),
	(0.0, [8.9, 10.2], WHITE, [0.130313; 2], 19),
	(0.0, FAINT, [126.9, 129.2], [0.139352; 2], 20),
	(0.0, FAINT, [59.9, 62.2], [0.815974; 2], 10),
];

/// Where the light goes up a step: 24 stacks from just under the border to just over it, recorded as stacks of 30 particles and of 30
/// beams, 100 studs off in a default place (studio-automation beamedge, two takes, all with the same border). The fog here takes from a
/// layer's light what it takes there, 0.14 %.
#[test]
fn a_faint_beams_light_goes_up_a_step_where_robloxs_does() {
	let studio = Studio::new("beam-edges");
	let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
	let pixels = SIDE as f32 / (2.0 * 10.0 * 15f32.to_radians().tan());
	let mut off = Vec::new();
	for (row, (exposure, opacity, grey, root, last)) in EDGES.into_iter().enumerate() {
		let between = |ends: [f32; 2], stack: usize| ends[0] + (ends[1] - ends[0]) * stack as f32 / 23.0;
		let look = |stack| (between(grey, stack) / 255.0, between(opacity, stack) / 255.0, between(root, stack).powi(2));
		let scene = lit(stacks(&white, 30, look), |environment| {
			environment.exposure_compensation = exposure;
			environment.fog_end = 10_000.0;
		});
		let picture = studio.picture(&scene, 0.0);
		let shown: Vec<i32> = (0..24)
			.map(|stack| {
				let at = place(stack);
				let (x, y) = ((SIDE as f32 * 0.5 - at.x * pixels) as usize, (SIDE as f32 * 0.5 - at.y * pixels) as usize);
				picture[(y * SIDE + x) * 4 + 1] as i32
			})
			.collect();
		// 30 beams go up 30 steps at once, by several levels, and nothing changes beside that
		let up: Vec<usize> = (0..23).filter(|&stack| shown[stack + 1] - shown[stack] > 2).collect();
		if up != [last] {
			off.push(format!("row {row}: up after {up:?}, recorded after {last}: {shown:?}"));
		}
	}
	assert!(off.is_empty(), "{} of {} rows off:\n{}", off.len(), EDGES.len(), off.join("\n"));
}
