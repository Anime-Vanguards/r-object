//! Which of two see-through parts on one centre a Roblox client draws over the other, against recordings of our own automation tool
//! (our own automation tool at identity 2 and graphics quality level 21, recording fleet-1224-worldtext/issue95-1, two sessions: every pair made
//! in both orders, a second after the place was cleared or as the first thing a session makes). The colours are the scenes' own, blue
//! (0.05, 0.1, 1) and red (1, 0.05, 0.05) at Transparency 0.4. The light is not theirs, so the numbers are compared with one another only.

use glam::{Affine3A, Vec3};

use super::docs_parts_tests::{FRONT, shoot, view};
use super::documented_tests::{Studio, daylight, lit};
use super::materials::{NEON, PLASTIC, SMOOTH_PLASTIC};
use crate::scene::build::{ModelBuilder, PartSpec};

/// Enum.Material.Wood
const WOOD: u32 = 512;
/// Enum.PartType.Ball
const BALL: u32 = 0;

/// The blue part and the red one, about the origin and turned about Y as in the recording: the red one stands in the blue one.
fn nested(blue: u32, red: u32) -> [PartSpec; 2] {
	[part([13, 26, 255], blue, Vec3::splat(2.0), 0.0), part([255, 13, 13], red, Vec3::ONE, 20.0)]
}

/// The same as two panes of one size that cross.
fn crossed(material: u32) -> [PartSpec; 2] {
	let pane = Vec3::new(2.0, 2.0, 0.15);
	[part([13, 26, 255], material, pane, 45.0), part([255, 13, 13], material, pane, -45.0)]
}

fn part(color: [u8; 3], material: u32, size: Vec3, turn: f32) -> PartSpec {
	PartSpec { size, color, material, transparency: 0.4, cast_shadow: false, cframe: Affine3A::from_rotation_y(turn.to_radians()), ..Default::default() }
}

/// The colours 0.3 studs to either side of the middle of `parts`, made in this order.
fn sides(studio: &Studio, parts: [&PartSpec; 2]) -> [[i32; 3]; 2] {
	let mut model = ModelBuilder::new("Ties");
	for part in parts {
		model.part(part);
	}
	let shot = shoot(studio, &lit(model, daylight), &view(FRONT, 0.0));
	[shot.at(-0.3, 0.0), shot.at(0.3, 0.0)]
}

/// Whether the first colour holds more blue and less red than the second: blue lies on top in it, and red in the second.
fn bluer(first: [i32; 3], second: [i32; 3]) -> bool {
	first[2] > second[2] + 20 && first[0] + 20 < second[0]
}

/// The part made last lies on top, whatever the two parts' sizes, shapes and materials: 60 of 60 recorded pairs. Beside each pair the
/// recorded colours of its middle, with the blue part made last and with the red.
#[test]
fn the_part_made_last_lies_on_top_whatever_its_size_and_material_as_recorded() {
	let studio = Studio::without_an_install("ties-made-last");
	let [ball, inside] = nested(SMOOTH_PLASTIC, SMOOTH_PLASTIC);
	let pairs = [
		("SmoothPlastic, two sizes", nested(SMOOTH_PLASTIC, SMOOTH_PLASTIC), [47, 16, 102], [90, 12, 52]),
		("SmoothPlastic, crossed panes", crossed(SMOOTH_PLASTIC), [65, 24, 119], [120, 16, 60]),
		("SmoothPlastic, a ball round a block", [PartSpec { shape: Some(BALL), ..ball }, inside], [47, 16, 95], [120, 14, 54]),
		("SmoothPlastic round Plastic", nested(SMOOTH_PLASTIC, PLASTIC), [47, 16, 102], [90, 12, 52]),
		("Plastic, two sizes", nested(PLASTIC, PLASTIC), [47, 16, 102], [90, 12, 52]),
		("Wood round SmoothPlastic", nested(WOOD, SMOOTH_PLASTIC), [46, 15, 91], [90, 12, 47]),
		("Wood round Neon", nested(WOOD, NEON), [135, 14, 90], [255, 10, 45]),
		("Neon round Plastic", nested(NEON, PLASTIC), [44, 12, 255], [89, 11, 135]),
		("Neon round SmoothPlastic", nested(NEON, SMOOTH_PLASTIC), [44, 12, 255], [119, 12, 137]),
		("Neon, two sizes", nested(NEON, NEON), [133, 11, 255], [255, 8, 133]),
	];
	for (pair, [blue, red], blue_last, red_last) in pairs {
		assert!(bluer(blue_last, red_last), "{pair}: the recorded colours");
		let (ours_blue, ours_red) = (sides(&studio, [&red, &blue]), sides(&studio, [&blue, &red]));
		let later = ours_blue.iter().zip(&ours_red).all(|(blue, red)| bluer(*blue, *red));
		assert!(later, "{pair}: {ours_blue:?} left and right with the blue part made last, {ours_red:?} with the red; recorded {blue_last:?} and {red_last:?}");
	}
}
