// parity-page: doc-tests area=surfaces
//! Clothing images on R6 characters against an unmodified Studio in Edit mode (studio-public-api r6-clothing, Studio 0.751.0.7511593
//! on macOS, graphics quality level 21, a view of 804 x 619 points at two pixels a point, two takes in opposite orders, alike to
//! the pixel at every point here). tools/board/places/r6-clothing.rbxlx, four rigs of our own with no scripts, was opened as it is.
//! Its images are the grids rbxasset://textures/grid4.png (256 pixels wide, two-pixel lines) and grid16.png (512), which only an
//! install holds. The points were chosen on the recordings: on lines, where a line is left out, and between them.

use super::recorded_scenes::Shot;

const SIZE: (u32, u32) = (1608, 1238);

// the front of the torso of three rigs, and of the legs of the fourth
static GRAPHIC_256: Shot = Shot::installed_at("board/r6-clothing.rbxlx", [0.0, 3.2, -4.2], [0.0, 3.0, 0.0], 40.0, SIZE, 21);
static GRAPHIC_512: Shot = Shot::installed_at("board/r6-clothing.rbxlx", [-20.0, 3.2, -4.2], [-20.0, 3.0, 0.0], 40.0, SIZE, 21);
static SHIRT_512: Shot = Shot::installed_at("board/r6-clothing.rbxlx", [20.0, 3.2, -4.2], [20.0, 3.0, 0.0], 40.0, SIZE, 21);
static PANTS_256: Shot = Shot::installed_at("board/r6-clothing.rbxlx", [40.0, 1.2, -4.5], [40.0, 1.1, 0.0], 40.0, SIZE, 21);

/// A ShirtGraphic of twice the pixels it lands on: its lines across the torso show faint, as the texture's pixels fall beside them
/// (composite `R6_WIDE`). With a texture 1024 pixels wide they were up to 18 of 255 too dark.
/// Needs Roblox's default sky from an install.
#[test]
fn a_256_pixel_shirt_graphic_shows_its_lines_as_faint_as_in_studio() {
	GRAPHIC_256.shows(&[
		([700, 408], [103.875, 144.1875, 165.625]),
		([700, 520], [102.5, 142.75, 164.1875]),
		([700, 632], [113.75, 154.8125, 175.5625]),
		([700, 740], [118.0, 159.125, 179.5625]),
		([700, 852], [115.0625, 155.875, 176.75]),
		([700, 960], [113.1875, 154.0625, 175.125]),
		([700, 690], [127.1875, 168.3125, 188.1875]),
		([1000, 690], [124.0, 165.0, 185.0]),
	]);
}

/// A ShirtGraphic of four times the pixels it lands on is not averaged down: every line of the grid falls between two of the
/// texture's pixels and is gone (the first five points; an average of the image darkens them).
/// Needs Roblox's default sky from an install.
#[test]
fn a_512_pixel_shirt_graphic_loses_the_lines_between_its_pixels() {
	GRAPHIC_512.shows(&[
		([700, 436], [124.0, 165.0, 185.0]),
		([700, 464], [124.0, 165.0, 185.0]),
		([700, 492], [124.0, 165.0, 185.0]),
		([1000, 436], [154.0, 192.6875, 209.375]),
		([1000, 740], [124.0, 165.0, 185.0]),
		([700, 690], [154.0, 193.0, 209.5625]),
	]);
}

/// A Shirt's image at about its own size: its lines across the torso (the first six points) and across each arm, which has its own
/// place in the texture (the last four: on a line and between two, for the right arm and for the left).
/// Needs Roblox's default sky from an install.
#[test]
fn a_shirts_lines_across_the_torso_and_arms_lie_as_in_studio() {
	SHIRT_512.shows(&[
		([700, 640], [84.0, 122.25, 143.5]),
		([700, 648], [95.625, 135.5625, 156.75]),
		([1000, 644], [81.1875, 118.5625, 139.75]),
		([400, 644], [76.8125, 113.5, 134.625]),
		([700, 560], [124.0, 165.0, 185.0]),
		([700, 900], [123.5, 164.6875, 184.75]),
		([200, 632], [82.1875, 120.0, 141.0625]),
		([200, 680], [154.0, 192.75, 209.5625]),
		([1400, 632], [78.4375, 115.6875, 136.625]),
		([1400, 680], [124.0, 165.0, 185.0]),
	]);
}

/// Pants' image at about twice its own size: its line across both legs.
/// Needs Roblox's default sky from an install.
#[test]
fn pants_lines_across_the_legs_lie_as_in_studio() {
	PANTS_256.shows(&[
		([700, 676], [89.25, 128.125, 149.375]),
		([1000, 676], [82.6875, 121.0, 142.0]),
		([700, 600], [154.0, 192.75, 209.25]),
		([700, 900], [154.0, 192.875, 209.6875]),
	]);
}
