//! TrussPart styles against recordings of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587; its
//! recordings are named automation/...), at graphics quality level 21: one test a recorded case, its levels the recording's
//! own, unrounded (recorded_scenes.rs draws each scene and says how a point is read; recorded_faces.rs how a block is judged
//! whose texture Studio places differently each time). Written by a script from the recordings: change r-object, not a level.

use super::recorded_scenes::Shot;

static PART_SHAPES: Shot = Shot::installed("audit-part-shapes", [0.0, 26.632, 31.739], [0.0, 0.0, 0.0], 50.0);

/// Decides "TrussPart.Style AlternatingSupports". Points: left post; right post; second crossbar; third crossbar; top
/// crossbar. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an
/// install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_shapes_trusspart_style_alternatingsupports() {
	PART_SHAPES.shows(&[
		([1392, 1006], [116.875, 153.0625, 176.8125]),
		([1487, 1006], [117.0, 153.0625, 177.0]),
		([1437, 956], [117.0, 153.0, 177.0]),
		([1439, 1031], [117.0, 153.0625, 177.0]),
		([1439, 882], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "TrussPart.Style BridgeStyleSupports". About Enum.Style.BridgeStyleSupports as TrussPart.Style. Points: top crossbar;
/// second crossbar; third crossbar; front left post. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_shapes_trusspart_style_bridgestylesupports() {
	PART_SHAPES.shows(&[
		([1881, 882], [117.0, 153.1875, 177.0]),
		([1871, 956], [117.0, 153.25, 177.0]),
		([1852, 1031], [117.0, 153.3125, 177.0]),
		([1817, 939], [164.8125, 187.625, 202.0]),
	]);
}

/// Decides "TrussPart.Style NoSupports". Points: top crossbar; second crossbar; third crossbar; front left post. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
#[ignore = "known failing: 1 of its 4 points differ, most front left post: 4.4 too bright"]
fn part_shapes_trusspart_style_nosupports() {
	PART_SHAPES.shows(&[
		([2339, 882], [117.5625, 153.75, 177.0]),
		([2316, 956], [117.5625, 153.875, 177.0]),
		([2290, 1031], [117.5, 153.9375, 177.0]),
		([2248, 956], [160.25, 182.0, 196.625]),
	]);
}
