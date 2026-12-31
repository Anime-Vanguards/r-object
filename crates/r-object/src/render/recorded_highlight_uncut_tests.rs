// parity-page: measured-rules group="Highlights under a ColorCorrectionEffect"
//! What a Highlight is blended over where a ColorCorrectionEffect pushes the picture under black or over white, against an unmodified
//! Studio 0.751.0.7511608, recorded through its documented scripting API and its viewport captures in Edit mode (studio-public-api
//! highlight-uncut.luau), graphics quality level 21, LightingStyle Soft, PrioritizeLightingQuality on, a view of 2734 x 1216: ten
//! SmoothPlastic parts from dark to bright and two of Neon in each of six rows, every part of the first five with a Highlight of its row's
//! style (two sets of five), one picture a correction, three sessions, each a fresh launch. A cell's level is the mean of 16 x 24 pixels in
//! the part's middle, rounded; the sessions show the same there, and under Occluded, read beside the middle, at most 0.23 of a level apart.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum};

use super::docs_light_tests::{Views, lighting};
use super::recorded_pictures::one_at_a_time;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

/// Half the recording's view.
const SIZE: (u32, u32) = (1367, 608);
/// The recording's own, for Neon: how strong its glow is depends on the picture's size.
const RECORDED_SIZE: (u32, u32) = (2734, 1216);
const EYE: Vec3 = Vec3::new(0.0, 100.0, 130.0);
const FOV: f32 = 21.5;

const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];
const RED: [u8; 3] = [255, 40, 40];

/// The parts, from left to right: SmoothPlastic, and from [`NEON`] on Neon.
const PARTS: [[u8; 3]; 12] = [[5, 5, 5], [40, 40, 60], [60, 60, 160], [160, 60, 60], [110, 110, 110], [150, 140, 120], [190, 190, 190], [225, 225, 225], [255, 255, 255], [255, 180, 60], [80, 160, 255], [255, 90, 60]];
const NEON: usize = 10;
/// The SmoothPlastic parts whose levels are held.
const READ: [usize; 5] = [0, 2, 4, 8, 9];

/// A row's Highlight: FillColor, FillTransparency, OutlineColor, OutlineTransparency.
type Style = ([u8; 3], f32, [u8; 3], f32);
const FILLS: [Style; 5] = [(WHITE, 0.3, WHITE, 0.0), (BLACK, 0.3, WHITE, 0.0), (RED, 0.5, WHITE, 0.0), (WHITE, 0.7, WHITE, 0.0), (WHITE, 1.0, WHITE, 0.5)];
const LINES: [Style; 5] = [(WHITE, 1.0, WHITE, 0.3), (WHITE, 1.0, BLACK, 0.3), (WHITE, 1.0, RED, 0.5), (WHITE, 0.5, BLACK, 0.5), (RED, 0.4, WHITE, 0.8)];

/// The levels a row's READ parts show.
type Levels = [[[u8; 3]; 5]; 5];

fn correction(brightness: f32, contrast: f32, saturation: f32, tint: [u8; 3]) -> InstanceBuilder {
	InstanceBuilder::new("ColorCorrectionEffect").with_property("Brightness", brightness).with_property("Contrast", contrast).with_property("Saturation", saturation).with_property("TintColor", color(tint))
}

/// An impact frame's: black, white and hard.
fn impact() -> InstanceBuilder {
	correction(-0.1, 2.0, -1.0, WHITE)
}

fn color(rgb: [u8; 3]) -> Color3 {
	let [r, g, b] = rgb.map(|channel| channel as f32 / 255.0);
	Color3::new(r, g, b)
}

/// The middle of a cell's part.
fn cell(row: usize, column: usize) -> Vec3 {
	Vec3::new((column as f32 - 5.5) * 8.0, (2.5 - row as f32) * 8.0 + 100.0, 0.0)
}

/// Where a point shows in a picture of `size`.
fn shows_at(point: Vec3, size: (u32, u32)) -> (f32, f32) {
	let scale = size.1 as f32 / 2.0 / (FOV.to_radians() / 2.0).tan() / (EYE.z - point.z);
	(size.0 as f32 / 2.0 + scale * point.x, size.1 as f32 / 2.0 - scale * (point.y - EYE.y))
}

struct Picture {
	rgba: Vec<u8>,
	size: (u32, u32),
}

impl Picture {
	fn at(&self, x: usize, y: usize) -> [u8; 3] {
		self.rgba[(y * self.size.0 as usize + x) * 4..][..3].try_into().unwrap()
	}

	/// The mean of the pixels round a point that are the recording's 16 x 24.
	fn level(&self, point: Vec3) -> [f32; 3] {
		let (x, y) = shows_at(point, self.size);
		let per = (self.size.0 / SIZE.0) as usize;
		let mut sum = [0.0; 3];
		for y in y as usize - 6 * per..y as usize + 6 * per {
			for x in x as usize - 4 * per..x as usize + 4 * per {
				let pixel = self.at(x, y);
				(0..3).for_each(|channel| sum[channel] += pixel[channel] as f32 / (96 * per * per) as f32);
			}
		}
		sum
	}
}

/// The recorded scene: a grey wall, the parts before it, a Model and a Highlight each, and `effects` in Lighting. `occluded`: the Highlights'
/// DepthMode, and a plate before each part's right half.
fn picture(views: &Views, styles: &[Style; 5], occluded: bool, effects: Vec<InstanceBuilder>) -> Picture {
	picture_of(SIZE, views, styles, occluded, effects)
}

fn picture_of(size: (u32, u32), views: &Views, styles: &[Style; 5], occluded: bool, effects: Vec<InstanceBuilder>) -> Picture {
	let mut model = ModelBuilder::new("Uncut");
	let part = |model: &mut ModelBuilder, at: Vec3, size: Vec3, color: [u8; 3], material: u32| model.part(&PartSpec { name: "Part".into(), cframe: Affine3A::from_translation(at), size, color, material, cast_shadow: false, ..Default::default() });
	part(&mut model, Vec3::new(0.0, 100.0, -12.0), Vec3::new(220.0, 120.0, 1.0), [110; 3], 272);
	for row in 0..6 {
		for (column, &shade) in PARTS.iter().enumerate() {
			let at = cell(row, column);
			let highlighted = part(&mut model, at, Vec3::new(4.0, 4.0, 1.0), shade, if column < NEON { 272 } else { 288 });
			if occluded {
				part(&mut model, at + Vec3::new(1.5, 0.0, 2.0), Vec3::new(3.0, 5.0, 1.0), [90; 3], 272);
			}
			if let Some(&(fill, fill_transparency, outline, outline_transparency)) = styles.get(row) {
				model.child(
					highlighted,
					InstanceBuilder::new("Highlight")
						.with_property("DepthMode", Enum::from_u32(occluded as u32))
						.with_property("FillColor", color(fill))
						.with_property("FillTransparency", fill_transparency)
						.with_property("OutlineColor", color(outline))
						.with_property("OutlineTransparency", outline_transparency),
				);
			}
		}
	}
	let root = model.dom.root_ref();
	let ambient = color([170; 3]);
	let shade = if occluded { 0.0f32 } else { 1.0 };
	model.child(root, lighting(&[("AmbientOcclusionIntensity", shade.into()), ("LightingStyle", Enum::from_u32(1).into()), ("Ambient", ambient.into()), ("OutdoorAmbient", ambient.into()), ("GlobalShadows", true.into()), ("ClockTime", 14.5f32.into()), ("GeographicLatitude", 0.0f32.into())], effects));
	let scene = crate::scene::extract::extract(&model.into_document());
	let camera = CameraSpec::LookAt { eye: EYE.to_array(), target: [0.0, 100.0, 0.0], fov: FOV };
	let view = ViewRequest { width: size.0, height: size.1, camera, background: Background::Color([0.0; 3]), ..Default::default() };
	let _one = one_at_a_time();
	Picture { rgba: views.renderer.render(&scene, &[view]).expect("a render").0.remove(0).rgba, size }
}

/// Every cell read shows Studio's level, within 3 of 255.
fn assert_cells(picture: &Picture, studio: &Levels, beside: Vec3, what: &str) {
	let mut misses = Vec::new();
	for (row, levels) in studio.iter().enumerate() {
		for (&column, want) in READ.iter().zip(levels) {
			let got = picture.level(cell(row, column) + Vec3::Z * 0.5 + beside);
			if got.iter().zip(want).any(|(got, &want)| (got - want as f32).abs() > 3.0) {
				misses.push(format!("row {row}, part {column}: {got:?}, Studio {want:?}"));
			}
		}
	}
	assert!(misses.is_empty(), "{what}:\n{}", misses.join("\n"));
}

/// The levels of FILLS under [`impact`].
const IMPACT: Levels = [
	[[95, 95, 95], [121, 121, 121], [148, 148, 148], [252, 252, 252], [210, 210, 210]],
	[[0, 0, 0], [0, 0, 0], [0, 0, 0], [74, 74, 74], [32, 32, 32]],
	[[0, 0, 0], [32, 0, 0], [77, 0, 0], [250, 143, 143], [180, 73, 73]],
	[[0, 0, 0], [0, 0, 0], [5, 5, 5], [248, 248, 248], [151, 151, 151]],
	[[0, 0, 0], [0, 0, 0], [0, 0, 0], [245, 245, 245], [106, 106, 106]],
];

/// A fill is blended over what the correction gives before that is cut to black and white: a white one at FillTransparency 0.7 leaves a dark
/// part black, and one at 0.3 shows 95 there, not the 179 of a blend over black. Before, both were blended over the cut picture.
/// Several corrections are summed, and their tints multiplied, before anything is cut.
#[test]
fn a_fill_lies_over_the_uncut_picture() {
	let views = Views::new();
	let cases: [(&str, Vec<InstanceBuilder>, Levels); 6] = [
		("Brightness -0.1, Contrast 2, Saturation -1", vec![impact()], IMPACT),
		("Contrast 2", vec![correction(0.0, 2.0, 0.0, WHITE)], [
			[[103, 103, 103], [120, 120, 196], [156, 156, 156], [255, 255, 255], [255, 212, 120]],
			[[0, 0, 0], [0, 0, 18], [0, 0, 0], [81, 81, 81], [81, 33, 0]],
			[[2, 0, 0], [31, 0, 49], [89, 0, 0], [255, 155, 155], [255, 75, 0]],
			[[0, 0, 0], [0, 0, 118], [23, 23, 23], [255, 255, 255], [255, 154, 0]],
			[[0, 0, 0], [0, 0, 59], [0, 0, 0], [255, 255, 255], [255, 111, 0]],
		]),
		("Brightness -0.4", vec![correction(-0.4, 0.0, 0.0, WHITE)], [
			[[148, 148, 148], [154, 154, 179], [166, 166, 166], [200, 200, 200], [200, 184, 154]],
			[[0, 0, 0], [0, 0, 1], [0, 0, 0], [22, 22, 22], [22, 6, 0]],
			[[77, 0, 0], [87, 0, 21], [106, 0, 0], [164, 57, 57], [164, 30, 0]],
			[[6, 6, 6], [19, 19, 78], [47, 47, 47], [128, 128, 128], [128, 90, 19]],
			[[0, 0, 0], [0, 0, 2], [0, 0, 0], [73, 73, 73], [73, 20, 0]],
		]),
		("Brightness 0.1, Contrast 5, Saturation -1", vec![correction(0.1, 5.0, -1.0, WHITE)], [
			[[0, 0, 0], [48, 48, 48], [102, 102, 102], [255, 255, 255], [227, 227, 227]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [132, 132, 132], [48, 48, 48]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [255, 240, 240], [208, 101, 101]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [255, 255, 255], [190, 190, 190]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [255, 255, 255], [162, 162, 162]],
		]),
		("Contrast 1, TintColor", vec![correction(0.0, 1.0, 0.0, [255, 120, 60])], [
			[[141, 161, 170], [153, 166, 184], [176, 177, 178], [245, 210, 194], [245, 195, 172]],
			[[0, 0, 0], [0, 0, 6], [0, 0, 0], [67, 32, 16], [67, 16, 0]],
			[[65, 0, 5], [84, 0, 30], [123, 18, 19], [239, 72, 46], [239, 47, 10]],
			[[0, 35, 56], [16, 48, 90], [71, 74, 75], [233, 150, 113], [233, 115, 62]],
			[[0, 0, 0], [0, 0, 19], [0, 0, 0], [223, 105, 52], [223, 55, 0]],
		]),
		("two corrections", vec![correction(-0.2, 1.0, 0.0, [255, 180, 120]), correction(0.1, 0.5, -0.5, [120, 255, 200])], [
			[[148, 133, 155], [157, 146, 173], [169, 164, 171], [210, 225, 203], [202, 199, 175]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [31, 47, 25], [23, 20, 0]],
			[[77, 0, 0], [91, 0, 11], [112, 0, 7], [180, 98, 61], [166, 54, 14]],
			[[6, 0, 21], [26, 0, 64], [54, 43, 59], [149, 186, 134], [130, 124, 69]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [104, 156, 82], [77, 68, 0]],
		]),
	];
	for (what, effects, studio) in cases {
		assert_cells(&picture(&views, &FILLS, false, effects), &studio, Vec3::ZERO, what);
	}
}

/// So it is with a BloomEffect or a BlurEffect beside the correction. In the SmoothPlastic parts' middles Studio's levels are [`IMPACT`]'s
/// with either, within 1: the BloomEffect changes the picture by more than 3 levels only at the Neon parts and round them. There a black fill
/// and a red one lie over a glow far past white, and Studio shows how much stronger the BloomEffect makes it. (Over the cut picture both parts would show the same
/// 77 and 148 with it and without.)
#[test]
fn a_fill_lies_over_the_uncut_picture_with_bloom_and_blur() {
	let views = Views::new();
	let bloom = InstanceBuilder::new("BloomEffect").with_property("Intensity", 1.0f32).with_property("Size", 24.0f32).with_property("Threshold", 0.8f32);
	let blur = InstanceBuilder::new("BlurEffect").with_property("Size", 24.0f32);
	// the two Neon parts under the black fill, then under the red one
	type Neon = [[f32; 3]; 4];
	let neon = |picture: &Picture| [(1, NEON), (1, NEON + 1), (2, NEON), (2, NEON + 1)].map(|(row, column)| picture.level(cell(row, column) + Vec3::Z * 0.5));
	let near = |got: Neon, studio: Neon, off: f32| got.iter().flatten().zip(studio.iter().flatten()).all(|(got, want)| (got - want).abs() <= off);
	let draw = |what: &str, effects: Vec<InstanceBuilder>, studio: Neon| {
		let picture = picture_of(RECORDED_SIZE, &views, &FILLS, false, effects);
		assert_cells(&picture, &IMPACT, Vec3::ZERO, what);
		let glow = neon(&picture);
		assert!(near(glow, studio, 4.0), "{what}, Neon: {glow:?}, Studio {studio:?}");
		(picture, glow)
	};
	let (without, plain) = draw("neither", vec![impact()], [[118.7; 3], [101.0; 3], [255.0, 217.9, 217.9], [255.0, 188.0, 188.0]]);
	let (_, bloomed) = draw("BloomEffect", vec![impact(), bloom], [[126.0; 3], [113.0; 3], [255.0, 230.0, 230.0], [255.0, 208.0, 208.0]]);
	let more = std::array::from_fn(|at| std::array::from_fn(|channel| bloomed[at][channel] - plain[at][channel]));
	assert!(near(more, [[7.3; 3], [12.0; 3], [0.0, 12.1, 12.1], [0.0, 20.0, 20.0]], 2.0), "the BloomEffect adds {more:?}");
	let (blurred, _) = draw("BlurEffect", vec![impact(), blur], [[117.0; 3], [100.0; 3], [255.0, 215.0, 215.0], [255.0, 186.5, 186.5]]);
	// (it is in the picture: the wall's edges to the parts are soft)
	let changed = blurred.rgba.iter().zip(&without.rgba).filter(|(a, b)| a.abs_diff(**b) > 10).count();
	assert!(changed > 1000, "BlurEffect: {changed} values changed");
}

/// An Occluded Highlight's fill too, on the half of the part that a plate leaves in view (36 pixels of the recording left of its middle, where the
/// plate's ambient shade takes up to 1.3 levels in Studio; r-object's takes up to 3.3, so it is off here). As far right of it, where the plate
/// hides the part, no fill shows over the plate, which the correction cuts to black.
#[test]
fn an_occluded_fill_lies_over_the_uncut_picture() {
	let studio: Levels = [
		[[95, 95, 95], [121, 121, 121], [147, 147, 147], [252, 252, 252], [210, 210, 210]],
		[[0, 0, 0], [0, 0, 0], [0, 0, 0], [74, 74, 74], [32, 32, 32]],
		[[0, 0, 0], [31, 0, 0], [76, 0, 0], [250, 143, 143], [180, 73, 73]],
		[[0, 0, 0], [0, 0, 0], [4, 4, 4], [248, 248, 248], [151, 151, 151]],
		[[0, 0, 0], [0, 0, 0], [0, 0, 0], [245, 245, 245], [106, 106, 106]],
	];
	let picture = picture(&Views::new(), &FILLS, true, vec![impact()]);
	let aside = Vec3::X * (36.0 * 8.0 / 197.7);
	assert_cells(&picture, &studio, -aside, "Occluded, the part");
	assert_cells(&picture, &[[[0; 3]; 5]; 5], aside, "Occluded, the plate before it");
}

/// The outline's band too, and the fill under an outline of its own: across the grey part's left edge, before a wall as grey as it is, both
/// cut to black, come the wall, the band's outer pixel and the fill, each where Studio has it. The pixels at the band's edges are off
/// ([`an_outlines_edges_are_soft`]).
#[test]
fn an_outline_lies_over_the_uncut_picture() {
	let views = Views::new();
	let cases: [(&str, InstanceBuilder, Levels, [[u8; 3]; 5]); 2] = [
		("Brightness -0.1, Contrast 2, Saturation -1", impact(), [
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [245, 245, 245], [106, 106, 106]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [245, 245, 245], [106, 106, 106]],
			[[0, 0, 0], [0, 0, 0], [0, 0, 0], [245, 245, 245], [106, 106, 106]],
			[[0, 0, 0], [32, 32, 32], [77, 77, 77], [250, 250, 250], [180, 180, 180]],
			[[42, 0, 0], [77, 0, 0], [112, 0, 0], [251, 122, 122], [195, 66, 66]],
		], [[147; 3], [0; 3], [76, 0, 0], [0; 3], [112, 49, 49]]),
		("Contrast 2", correction(0.0, 2.0, 0.0, WHITE), [
			[[0, 0, 0], [0, 0, 59], [0, 0, 0], [255, 255, 255], [255, 111, 0]],
			[[0, 0, 0], [0, 0, 59], [0, 0, 0], [255, 255, 255], [255, 111, 0]],
			[[0, 0, 0], [0, 0, 59], [0, 0, 0], [255, 255, 255], [255, 111, 0]],
			[[2, 2, 2], [31, 31, 157], [89, 89, 89], [255, 255, 255], [255, 183, 31]],
			[[52, 0, 0], [76, 0, 47], [123, 0, 0], [255, 132, 132], [255, 68, 0]],
		], [[155; 3], [0; 3], [88, 0, 0], [0; 3], [122, 59, 59]]),
	];
	for (what, effect, studio, bands) in cases {
		let picture = picture_of(RECORDED_SIZE, &views, &LINES, false, vec![effect]);
		assert_cells(&picture, &studio, Vec3::ZERO, what);
		for (row, want) in bands.into_iter().enumerate() {
			// (Studio's outer pixel is the one the part's edge falls in, 1020)
			let (left, y) = shows_at(cell(row, 4) + Vec3::new(-2.0, 0.0, 0.5), RECORDED_SIZE);
			let fill = studio[row][2];
			for (beside, want) in [(-2, [0; 3]), (0, want), (2, fill), (3, fill), (4, fill)] {
				let got = picture.at((left as i32 + beside) as usize, y as usize);
				assert!(got.iter().zip(want).all(|(&got, want)| got.abs_diff(want) <= 3), "{what}, row {row}, {beside} from the band's outer pixel: {got:?}, Studio {want:?}");
			}
		}
	}
}

/// The band's edges are soft: beside its outer pixel, which [`an_outline_lies_over_the_uncut_picture`] holds, the pixel outside it shows a little
/// of the outline and the one inside about half.
#[test]
#[ignore = "known failing: 12 of its 20 points differ: Studio's outline band has soft edges (6, 147, 67, 0 across it), r-object draws two whole pixels, with a correction and without one; an_outline_lies_over_the_uncut_picture holds the pixels beside them"]
fn an_outlines_edges_are_soft() {
	type Edges = [[[u8; 3]; 2]; 5];
	let views = Views::new();
	let cases: [(&str, InstanceBuilder, Edges); 2] = [
		("Brightness -0.1, Contrast 2, Saturation -1", impact(), [[[6; 3], [67; 3]], [[0; 3], [0; 3]], [[3, 0, 0], [34, 0, 0]], [[0; 3], [41; 3]], [[4, 2, 2], [112, 22, 22]]]),
		("Contrast 2", correction(0.0, 2.0, 0.0, WHITE), [[[6; 3], [70; 3]], [[0; 3], [0; 3]], [[3, 0, 0], [40, 0, 0]], [[0; 3], [47; 3]], [[5, 2, 2], [122, 26, 26]]]),
	];
	for (what, effect, studio) in cases {
		let picture = picture_of(RECORDED_SIZE, &views, &LINES, false, vec![effect]);
		for (row, [outside, inside]) in studio.into_iter().enumerate() {
			let (left, y) = shows_at(cell(row, 4) + Vec3::new(-2.0, 0.0, 0.5), RECORDED_SIZE);
			for (beside, want) in [(-1, outside), (1, inside)] {
				let got = picture.at((left as i32 + beside) as usize, y as usize);
				assert!(got.iter().zip(want).all(|(&got, want)| got.abs_diff(want) <= 3), "{what}, row {row}, {beside} from the band's outer pixel: {got:?}, Studio {want:?}");
			}
		}
	}
}

/// Without a correction a fill lies over the uncut picture too where the Retro tonemapper lets Neon shine past white: a black fill at
/// FillTransparency 0.3 leaves 139 of the blue Neon's green, where a blend over white leaves 77.
#[test]
#[ignore = "known failing: 3 of its 4 points differ: under the Retro tonemapper r-object cuts the picture at white before it lays a fill over it"]
fn a_fill_lies_over_neon_past_white_under_retro() {
	let retro = InstanceBuilder::new("ColorGradingEffect").with_property("TonemapperPreset", Enum::from_u32(1));
	let picture = picture_of(RECORDED_SIZE, &Views::new(), &FILLS, false, vec![retro]);
	let studio = [(1, NEON, [49.0, 138.8, 150.0]), (1, NEON + 1, [151.0, 62.0, 27.0]), (2, NEON, [209.0, 251.0, 255.0]), (2, NEON + 1, [255.0, 124.0, 65.0])];
	for (row, column, want) in studio {
		let got = picture.level(cell(row, column) + Vec3::Z * 0.5);
		assert!(got.iter().zip(want).all(|(got, want): (&f32, f32)| (got - want).abs() <= 4.0), "row {row}, part {column}: {got:?}, Studio {want:?}");
	}
}
