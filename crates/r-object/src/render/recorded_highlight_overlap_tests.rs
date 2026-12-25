// parity-page: measured-rules group="Highlights over each other"
//! Which of two Highlights has a pixel where they lie over each other, against Roblox's pictures of the scene board's composite/arena-day,
//! -always-on-top, -behind-wall and -behind-wall-on-top (studio-automation, Roblox 0.751, graphics quality level 21, 640 x 360, two takes each, alike here): a figure
//! of six blocks, filled red and outlined white, in a ring of eight cubes with a yellow outline each and no fill, over a floor and before a wall.

use glam::{Affine3A, Vec3};

use super::camera::CameraSpec;
use super::documented_tests::Studio;
use super::{Background, ViewRequest};
use crate::scene::Highlight;
use crate::scene::build::{ModelBuilder, PartSpec};

/// Where a picture is taken from, what it looks at, and its field of view.
type From = ([f32; 3], [f32; 3], f32);

const FRONT: From = ([4.0, 6.0, 16.0], [0.0, 2.0, 0.0], 55.0);
const BEHIND: From = ([0.0, 4.0, -18.0], [0.0, 3.0, 0.0], 45.0);

/// The arena from `eye`, the figure's Highlight AlwaysOnTop or Occluded: `size` pixels of the picture right and down of `at`, w where the figure's
/// outline shows, y where a cube's does.
fn outlines(studio: &Studio, on_top: bool, (eye, target, fov): From, at: [usize; 2], size: [usize; 2]) -> Vec<String> {
	let mut model = ModelBuilder::new("Arena");
	let mut block = |size: [f32; 3], cframe: Affine3A| {
		model.part(&PartSpec { name: "Block".into(), size: size.into(), cframe, ..Default::default() });
	};
	let to = |x: f32, y: f32, z: f32| Affine3A::from_translation(Vec3::new(x, y, z));
	block([40.0, 1.0, 40.0], to(0.0, -0.5, 0.0));
	block([10.0, 6.0, 1.0], to(0.0, 3.0, -4.0));
	block([2.0, 2.0, 1.0], to(0.0, 3.0, 0.0));
	block([1.0; 3], to(0.0, 4.5, 0.0));
	for (x, y) in [(-1.5, 3.0), (1.5, 3.0), (-0.5, 1.0), (0.5, 1.0)] {
		block([1.0, 2.0, 1.0], to(x, y, 0.0));
	}
	for cube in 0..8 {
		let (z, x) = (std::f32::consts::TAU * cube as f32 / 8.0).sin_cos();
		let turned = Affine3A::from_rotation_x(45f32.to_radians()) * Affine3A::from_rotation_y((20.0 * cube as f32).to_radians()) * Affine3A::from_rotation_z(45f32.to_radians());
		block([1.0; 3], to(9.0 * x, 1.2, 9.0 * z) * turned);
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let highlight = |parts: std::ops::Range<usize>, fill_transparency: f32, outline_color: Vec3, depth_mode: u32| Highlight {
		parts: parts.collect(),
		fill_color: Vec3::new(1.0, 0.2, 0.2),
		fill_transparency,
		outline_color,
		outline_transparency: 0.0,
		depth_mode,
	};
	scene.highlights = vec![highlight(2..8, 0.6, Vec3::ONE, u32::from(!on_top)), highlight(8..16, 1.0, Vec3::new(1.0, 1.0, 0.5), 0)];
	let view = ViewRequest { width: 640, height: 360, msaa: 1, bloom: false, background: Background::Color([0.0; 3]), camera: CameraSpec::LookAt { eye, target, fov }, ..Default::default() };
	let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&view)).expect("the arena");
	let shown = |x: usize, y: usize| match images[0].rgba[(y * 640 + x) * 4..][..3] {
		[255, 255, 255] => 'w',
		[255, 255, 127 | 128] => 'y',
		_ => '.',
	};
	(at[1]..at[1] + size[1]).map(|y| (at[0]..at[0] + size[0]).map(|x| shown(x, y)).collect()).collect()
}

/// The nearest surface has the pixel, whatever the Highlights' DepthMode and order; an Occluded one counts only where it is seen. Before, an
/// AlwaysOnTop Highlight took the pixel from every Occluded one and from those before it in the place: the cube behind the figure showed
/// through it.
#[test]
fn the_nearest_of_the_highlights_over_each_other_has_the_pixel() {
	let studio = Studio::without_an_install("highlight-overlap");
	// a cube behind the figure's arm shows nothing, whether the figure's Highlight is Occluded or AlwaysOnTop, and through the wall alike
	for on_top in [false, true] {
		assert_eq!(outlines(&studio, on_top, FRONT, [337, 151], [23, 24]), vec![".".repeat(23); 24], "from the front, AlwaysOnTop {on_top}");
	}
	assert_eq!(outlines(&studio, true, BEHIND, [304, 186], [31, 30]), vec![".".repeat(31); 30], "through the wall");
	// the figure Occluded, so that the wall hides it: the cube farther off shows
	let cube = [
		".......................yyy........",
		".....................yyyyyy.......",
		"...................yyyy..yy.......",
		".................yyyy.....yy......",
		"...............yyyy........yy.....",
		"..............yyy..........yy.....",
		".............yy.............yy....",
		"...........yyy...............yy...",
		"..........yyy................yy...",
		".........yy...................yy..",
		".......yyy.....................yy.",
		"......yyy......................yy.",
	];
	assert_eq!(outlines(&studio, false, BEHIND, [300, 188], [34, 12]), cube, "a cube behind the wall and the hidden figure");
	// a cube before the figure's foot: they lie over each other on one pixel, (300, 254), and the nearer cube has it; where their outlines meet
	// outside of both, the one below shows
	let foot = ["w...........", "w...........", "w...w.......", "wwwwywwwwwww", "wwwyyyyyyyyw", "..yy....yyyy", "..yy.......y"];
	assert_eq!(outlines(&studio, true, BEHIND, [296, 251], [12, 7]), foot, "a cube before the figure's foot");
}
