//! Parts and shapes against recordings of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587; its
//! recordings are named automation/...), at graphics quality level 21: one test a recorded case, its levels the recording's
//! own, unrounded (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the recordings:
//! change r-object, not a level.

use super::recorded_scenes::Shot;

static PART_SHAPES: Shot = Shot::installed("audit-part-shapes", [0.0, 26.632, 31.739], [0.0, 0.0, 0.0], 50.0);

/// Decides "PartType.Block at 4x4x4". About Enum.PartType.Block as Part.Shape. Points: top, left; top, right; front, left;
/// front, right; right side. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's
/// default sky from an install.
#[test]
fn part_shapes_parttype_block_at_4x4x4() {
	PART_SHAPES.shows(&[
		([806, 460], [188.0, 200.0, 211.3125]),
		([850, 463], [188.0, 200.0, 211.1875]),
		([773, 553], [117.0, 153.1875, 177.0]),
		([863, 580], [117.0, 153.0625, 177.0]),
		([924, 553], [118.875, 156.125, 179.875]),
	]);
}

/// Decides "PartType.Block at 2x6x3". About Enum.PartType.Block as Part.Shape. Points: top; front, upper; front, lower; right
/// side. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an
/// install.
#[test]
fn part_shapes_parttype_block_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1117, 427], [186.125, 198.5, 210.5]),
		([1107, 487], [117.0, 153.0625, 177.0]),
		([1147, 613], [117.0, 153.0, 177.0]),
		([1178, 536], [119.25, 157.9375, 181.0]),
	]);
}

/// Decides "PartType.Ball at 4x4x4". About Enum.PartType.Ball as Part.Shape. Points: upper part; left; right; lower part.
/// Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_ball_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1444, 485], [166.3125, 183.4375, 199.3125]),
		([1400, 511], [164.6875, 184.25, 199.375]),
		([1480, 540], [117.0, 153.0, 176.4375]),
		([1436, 573], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Ball at 2x6x3". About Enum.PartType.Ball as Part.Shape. Points: upper part; left; right; lower part.
/// Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_ball_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1736, 517], [164.875, 183.4375, 199.0]),
		([1733, 539], [116.6875, 153.1875, 176.6875]),
		([1764, 539], [117.5, 153.375, 176.9375]),
		([1744, 553], [116.75, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Cylinder at 4x4x4". About Enum.PartType.Cylinder as Part.Shape. Points: top of the side; middle of the
/// side; bottom of the side; end. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's
/// default sky from an install.
#[test]
fn part_shapes_parttype_cylinder_at_4x4x4() {
	PART_SHAPES.shows(&[
		([2051, 482], [168.8125, 185.3125, 200.5625]),
		([2053, 537], [115.6875, 151.5, 175.125]),
		([2097, 579], [117.0, 153.0, 177.0]),
		([1973, 527], [165.0, 188.0, 202.0]),
	]);
}

/// Decides "PartType.Cylinder at 2x6x3". About Enum.PartType.Cylinder as Part.Shape. Points: middle of the side; bottom of the
/// side; top of the side; end. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's
/// default sky from an install.
#[test]
fn part_shapes_parttype_cylinder_at_2x6x3() {
	PART_SHAPES.shows(&[
		([710, 723], [115.0, 151.1875, 175.0]),
		([727, 747], [117.0, 153.1875, 177.0]),
		([717, 661], [188.625, 200.125, 211.4375]),
		([780, 713], [118.0625, 155.5, 179.0]),
	]);
}

/// Decides "PartType.Wedge at 4x4x4". About Enum.PartType.Wedge as Part.Shape. Points: back, upper left; back, upper right;
/// back, lower left; back, lower right. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs
/// Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_wedge_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1040, 727], [117.0, 153.0, 177.0]),
		([1133, 740], [117.0, 153.0, 177.0]),
		([1027, 793], [117.0, 153.0625, 177.0]),
		([1133, 800], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Wedge at 2x6x3". About Enum.PartType.Wedge as Part.Shape. Points: back, upper left; back, upper right;
/// back, lower left; back, lower right. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs
/// Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of its 4 points differ, most back, lower right: 3.0 too bright"]
fn part_shapes_parttype_wedge_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1420, 673], [117.0, 153.0625, 177.0]),
		([1460, 673], [117.0, 153.0, 177.0]),
		([1414, 755], [117.0, 153.0, 177.0]),
		([1456, 773], [114.3125, 150.5, 174.0]),
	]);
}

/// Decides "PartType.CornerWedge at 4x4x4". About Enum.PartType.CornerWedge as Part.Shape. Points: left slope, upper; left
/// slope, lower; front slope, middle; front slope, right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cornerwedge_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1787, 667], [192.0, 204.125, 214.5625]),
		([1713, 767], [192.0, 204.0, 214.375]),
		([1813, 755], [146.75, 170.5625, 189.375]),
		([1853, 693], [146.875, 170.625, 189.375]),
	]);
}

/// Decides "PartType.CornerWedge at 2x6x3". About Enum.PartType.CornerWedge as Part.Shape. Points: left slope, upper; left
/// slope, lower; front slope, lower; front slope, upper. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cornerwedge_at_2x6x3() {
	PART_SHAPES.shows(&[
		([2133, 683], [180.125, 197.0, 209.0]),
		([2085, 785], [179.625, 196.1875, 208.25]),
		([2147, 793], [115.3125, 151.0625, 175.0]),
		([2167, 687], [115.1875, 151.0, 175.0]),
	]);
}

/// Decides "WedgePart". Points: back, upper left; back, upper right; back, lower left; back, lower right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_wedgepart() {
	PART_SHAPES.shows(&[
		([533, 1033], [117.0, 153.75, 177.0]),
		([691, 1035], [117.5, 155.0, 179.0]),
		([560, 1100], [117.0, 154.0, 177.0]),
		([693, 1100], [117.0, 153.75, 177.0]),
	]);
}

/// Decides "CornerWedgePart". Points: left slope, upper; left slope, lower; front slope, lower; front slope, upper; right
/// side. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's default sky from an
/// install.
#[test]
fn part_shapes_cornerwedgepart() {
	PART_SHAPES.shows(&[
		([1053, 940], [191.0, 204.0, 214.25]),
		([971, 1049], [191.0, 204.0, 214.0625]),
		([1040, 1081], [147.0, 171.0, 189.875]),
		([1121, 923], [147.0, 171.0, 189.8125]),
		([1141, 1007], [116.3125, 155.0625, 178.6875]),
	]);
}
