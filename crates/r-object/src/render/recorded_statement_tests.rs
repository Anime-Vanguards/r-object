// parity-page: doc-tests area=lighting
//! Sentences and members of Roblox's documentation that one still picture decides, against recordings of Studio 0.751.0.7511587 at graphics quality
//! level 21 that maintainers made with our own automation tool (studio-automation): the levels are the recording's own, unrounded, at points fixed from
//! the scene's geometry before it was recorded (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the
//! recordings: change r-object, not a level. The docs are those of create.roblox.com/docs at 998990ac.

use super::recorded_scenes::Shot;

static LIGHTING_OUTLINES_FALSE: Shot = Shot::installed("doc-lighting-outlines-false", [0.0, 9.0, 18.0], [0.0, 2.5, 0.0], 50.0);

static LIGHTING_OUTLINES_TRUE: Shot = Shot::installed("doc-lighting-outlines-true", [0.0, 9.0, 18.0], [0.0, 2.5, 0.0], 50.0);

/// Lighting.Outlines: The same three blocks with Outlines false and true: the middles of their faces and places 0.06
/// studs inside their edges, where an outline would show. Recording:
/// automation/3d-light/doc-lighting-outlines-false/2026-12-24-064148-c6f44f and 2026-12-24-080906-264c07;
/// automation/3d-light/doc-lighting-outlines-true/2026-12-24-064240-285f0c and 2026-12-24-080850-97dfe9
/// (studio-automation), the first of each read. Needs Roblox's default sky from an install.
#[test]
fn an_outline_is_drawn_at_neither_value() {
	LIGHTING_OUTLINES_FALSE.shows(&[
		([1141, 925], [147.4375, 48.3125, 42.125]),
		([1540, 925], [147.75, 183.0, 195.0]),
		([2059, 1061], [30.1875, 79.625, 201.625]),
		([1533, 678], [209.6875, 220.0, 224.0]),
		([1345, 878], [147.75, 183.0, 195.0]),
		([1544, 740], [148.0, 183.1875, 195.0]),
		([1733, 925], [148.0, 183.0, 195.0]),
		([2071, 973], [30.6875, 79.8125, 201.6875]),
		([1595, 732], [209.3125, 220.0, 224.0]),
	]);
	LIGHTING_OUTLINES_TRUE.shows(&[
		([1141, 925], [147.4375, 48.3125, 42.125]),
		([1540, 925], [147.75, 183.0, 195.0]),
		([2059, 1061], [30.1875, 79.625, 201.625]),
		([1533, 678], [209.6875, 220.0, 224.0]),
		([1345, 878], [147.75, 183.0, 195.0]),
		([1544, 740], [148.0, 183.1875, 195.0]),
		([1733, 925], [148.0, 183.0, 195.0]),
		([2071, 973], [30.6875, 79.8125, 201.6875]),
		([1595, 732], [209.3125, 220.0, 224.0]),
	]);
}

static DECAL_AUTOLOCALIZE: Shot = Shot::installed("doc-decal-autolocalize", [0.0, 5.0, 22.0], [0.0, 3.0, 0.0], 50.0);

/// Decal.AutoLocalize: Two blocks with the same decal, AutoLocalize true on the left one and false on the right one, the
/// same five places on each. Recording: automation/3d-surface/doc-decal-autolocalize/2026-12-24-064405-d05dc1 and
/// 2026-12-24-080814-5ce306 (studio-automation), the first of each read. Needs Roblox's default sky from an install.
#[test]
fn a_decal_looks_the_same_with_and_without_auto_localize() {
	DECAL_AUTOLOCALIZE.shows(&[
		([844, 671], [110.75, 147.1875, 170.25]),
		([1119, 671], [115.8125, 154.125, 177.0]),
		([985, 817], [139.75, 179.9375, 201.0]),
		([1024, 952], [151.25, 191.3125, 211.375]),
		([918, 1032], [176.0625, 209.0, 224.0]),
		([1761, 671], [111.8125, 147.1875, 170.125]),
		([2036, 671], [116.8125, 154.1875, 177.0]),
		([1895, 817], [140.4375, 180.0, 201.0]),
		([1928, 952], [152.0625, 191.4375, 211.4375]),
		([1818, 1032], [177.0, 209.0, 224.0]),
	]);
}

static CASTSHADOW_OFF: Shot = Shot::installed("doc-castshadow-off", [0.0, 16.0, 24.0], [0.0, 1.0, 0.0], 50.0);

/// BasePart.CastShadow: "Disabling this property for a given part can cause visual artifacts on the shadows cast upon
/// that part." Two plates under the same block, the left one with CastShadow off: ten places on each, in the shadow, at
/// its edges and beside it. Recording: automation/3d-light/doc-castshadow-off/2026-12-24-064321-00092a and
/// 2026-12-24-080830-a85844 (studio-automation), the first of each read. Needs Roblox's default sky from an install.
#[test]
fn a_part_that_casts_no_shadow_still_takes_one() {
	CASTSHADOW_OFF.shows(&[
		([640, 781], [221.0, 229.0, 233.0]),
		([768, 781], [220.0, 229.0, 233.0]),
		([896, 781], [210.3125, 221.75, 228.3125]),
		([1024, 781], [148.75, 184.3125, 203.0]),
		([1152, 781], [148.8125, 184.25, 203.0]),
		([565, 881], [221.875, 229.25, 234.0]),
		([705, 881], [221.0, 229.0, 233.875]),
		([845, 881], [220.6875, 229.0, 233.0]),
		([985, 881], [159.625, 190.25, 207.125]),
		([1125, 881], [159.75, 190.375, 207.3125]),
		([1664, 781], [219.0, 227.8125, 232.0]),
		([1792, 781], [219.0, 227.5625, 232.0]),
		([1920, 781], [163.75, 192.625, 208.6875]),
		([2048, 781], [148.75, 184.25, 203.0]),
		([2176, 781], [148.75, 184.3125, 203.0625]),
		([1685, 881], [219.0, 227.6875, 232.0]),
		([1825, 881], [219.0, 227.4375, 232.0]),
		([1965, 881], [219.0, 227.25, 232.0]),
		([2105, 881], [148.625, 184.0, 203.0]),
		([2245, 881], [148.875, 184.1875, 203.1875]),
	]);
}
