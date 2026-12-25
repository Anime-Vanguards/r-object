//! Which of two see-through parts on one centre a Roblox client draws over the other, against recordings of our own automation tool
//! (our own automation tool at identity 2 and graphics quality level 21, recording fleet-1224-worldtext/ties-1: 43 scenes, 232 pairs over two
//! sessions). The colours are the scenes' own, blue (0.05, 0.1, 1) and red (1, 0.05, 0.05) at Transparency 0.4, so the one on top
//! leads: SmoothPlastic with blue on top reads 54 / 32 / 186 there and with red on top 125 / 30 / 104. The light is not theirs.

use glam::{Affine3A, Vec3};

use super::docs_parts_tests::{FRONT, shoot, view};
use super::documented_tests::{Studio, daylight, lit};
use super::materials::{NEON, PLASTIC, SMOOTH_PLASTIC};
use crate::scene::build::{ModelBuilder, PartSpec};

/// Enum.Material.Wood
const WOOD: u32 = 512;
const BLUE: [u8; 3] = [13, 26, 255];
const RED: [u8; 3] = [255, 13, 13];

/// A block about the origin, turned `turn` degrees about Y.
fn block(color: [u8; 3], material: u32, size: Vec3, turn: f32) -> PartSpec {
	PartSpec { size, color, material, transparency: 0.4, cast_shadow: false, cframe: Affine3A::from_rotation_y(turn.to_radians()), ..Default::default() }
}

/// The colours 0.3 studs to either side of the middle of `parts`, made in this order by a script or read from a file.
fn sides(studio: &Studio, scripted: bool, parts: &[PartSpec]) -> [[i32; 3]; 2] {
	let mut model = ModelBuilder::new("Ties");
	for part in parts {
		model.part(part);
	}
	let mut scene = lit(model, daylight);
	scene.scripted = scripted;
	let shot = shoot(studio, &scene, &view(FRONT, 0.0));
	[shot.at(-0.3, 0.0), shot.at(0.3, 0.0)]
}

/// Whether blue lies over red on both sides, or red over blue on both.
fn blue_on_top(sides: [[i32; 3]; 2]) -> bool {
	let [left, right] = sides.map(|[red, _, blue]| blue > red);
	assert_eq!(left, right, "one on top on each side: {sides:?}");
	left
}

/// Of two parts of one material, or of two materials but SmoothPlastic, the one made first lies on top, whichever is the larger:
/// 44 of 44 recorded pairs of one material and 40 of 40 of two of Plastic, Wood and ForceField.
#[test]
fn the_part_made_first_lies_on_top_whatever_its_size_as_recorded() {
	let studio = Studio::without_an_install("ties-made-first");
	for (outer, inner) in [(PLASTIC, PLASTIC), (WOOD, WOOD), (NEON, NEON), (PLASTIC, WOOD), (WOOD, PLASTIC)] {
		let (large, small) = (block(BLUE, outer, Vec3::splat(2.0), 0.0), block(RED, inner, Vec3::ONE, 20.0));
		assert!(blue_on_top(sides(&studio, true, &[large.clone(), small.clone()])), "{outer} round {inner}, the larger made first");
		assert!(!blue_on_top(sides(&studio, true, &[small, large])), "{outer} round {inner}, the smaller made first");
	}
}

/// SmoothPlastic lies over Plastic, Wood and ForceField whichever is made first and whichever is the larger: 40 of 40 recorded pairs.
#[test]
fn smooth_plastic_lies_over_other_materials_as_recorded() {
	let studio = Studio::without_an_install("ties-smooth-plastic");
	for other in [PLASTIC, WOOD] {
		for (large, small, blue) in [(SMOOTH_PLASTIC, other, true), (other, SMOOTH_PLASTIC, false)] {
			let (large, small) = (block(BLUE, large, Vec3::splat(2.0), 0.0), block(RED, small, Vec3::ONE, 20.0));
			assert_eq!(blue_on_top(sides(&studio, true, &[large.clone(), small.clone()])), blue, "{other}, the larger made first");
			assert_eq!(blue_on_top(sides(&studio, true, &[small, large])), blue, "{other}, the smaller made first");
		}
	}
}

/// Two crossed panes of one size: the one a script made first lies on top on both sides of the crossing, and of two read from a file the
/// later one (the scene board's sorting/crossed-SmoothPlastic and sorting/crossed-from-place, Studio 0.751).
#[test]
fn crossed_panes_tie_by_the_order_they_were_made_in_as_recorded() {
	let studio = Studio::without_an_install("ties-crossed");
	let pane = Vec3::new(2.0, 2.0, 0.15);
	for material in [SMOOTH_PLASTIC, PLASTIC] {
		let (blue, red) = (block(BLUE, material, pane, 45.0), block(RED, material, pane, -45.0));
		for scripted in [true, false] {
			assert_eq!(blue_on_top(sides(&studio, scripted, &[blue.clone(), red.clone()])), scripted, "{material}, blue first");
			assert_eq!(blue_on_top(sides(&studio, scripted, &[red.clone(), blue.clone()])), !scripted, "{material}, red first");
		}
	}
}
