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

static SURFACE_TYPES: Shot = Shot::installed("audit-surface-types", [0.0, 13.375, 15.94], [0.0, 0.0, 0.0], 50.0);

/// Decides "SurfaceType.Smooth on the top face". About Enum.SurfaceType.Smooth as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
#[test]
fn surface_types_surfacetype_smooth_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([508, 556], [190.0, 201.0, 212.0]),
		([384, 514], [190.0, 201.5625, 212.875]),
		([367, 578], [190.0625, 201.75, 212.75]),
		([594, 494], [189.0625, 201.0, 212.0]),
		([361, 693], [115.6875, 151.9375, 175.4375]),
		([527, 693], [117.0, 153.3125, 177.0]),
	]);
}

/// Decides "SurfaceType.Glue on the top face". About Enum.SurfaceType.Glue as BasePart.TopSurface. Points: top, the middle of
/// a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
#[test]
fn surface_types_surfacetype_glue_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([994, 556], [77.1875, 101.375, 119.0625]),
		([853, 514], [84.3125, 108.75, 128.0625]),
		([862, 578], [188.0625, 200.0, 211.1875]),
		([1055, 494], [187.0625, 199.0, 211.0]),
		([859, 693], [115.5, 151.5, 175.125]),
		([1025, 693], [115.3125, 151.375, 175.0625]),
	]);
}

/// Decides "SurfaceType.Weld on the top face". About Enum.SurfaceType.Weld as BasePart.TopSurface. Points: top, the middle of
/// a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 1 of its 6 points differ, most front, left: 2.6 too bright"]
fn surface_types_surfacetype_weld_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1481, 556], [80.125, 103.3125, 121.375]),
		([1323, 514], [80.25, 103.875, 122.6875]),
		([1357, 578], [185.9375, 198.0, 210.0]),
		([1517, 494], [185.0625, 197.5, 210.0]),
		([1357, 693], [114.5625, 150.6875, 174.375]),
		([1523, 693], [116.875, 152.8125, 176.5]),
	]);
}

/// Decides "SurfaceType.Studs on the top face". About Enum.SurfaceType.Studs as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
#[test]
fn surface_types_surfacetype_studs_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1967, 556], [192.0, 204.0, 215.0625]),
		([1792, 514], [192.25, 204.0625, 215.75]),
		([1853, 578], [184.8125, 197.0, 209.3125]),
		([1978, 494], [184.25, 197.0, 209.0625]),
		([1855, 693], [116.375, 152.5, 175.875]),
		([2021, 693], [115.8125, 151.8125, 175.4375]),
	]);
}

/// Decides "SurfaceType.Inlet on the top face". About Enum.SurfaceType.Inlet as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
#[test]
fn surface_types_surfacetype_inlet_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2453, 556], [142.25, 158.125, 174.0]),
		([2261, 514], [142.625, 158.375, 174.0]),
		([2348, 578], [184.5, 197.0, 209.4375]),
		([2440, 494], [184.6875, 197.0, 209.875]),
		([2353, 693], [116.9375, 152.875, 176.4375]),
		([2519, 693], [116.375, 152.1875, 175.5625]),
	]);
}

/// Decides "SurfaceType.Universal on the top face". About Enum.SurfaceType.Universal as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left;
/// front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky
/// from an install.
#[test]
fn surface_types_surfacetype_universal_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([254, 884], [198.3125, 208.75, 218.75]),
		([108, 817], [156.625, 169.5625, 182.8125]),
		([68, 920], [191.6875, 202.75, 213.25]),
		([378, 786], [191.0, 202.0625, 212.875]),
		([58, 1070], [117.3125, 154.0625, 177.5]),
		([270, 1070], [117.125, 154.0, 177.3125]),
	]);
}

/// Decides "SurfaceType.Hinge on the top face". About Enum.SurfaceType.Hinge as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right; the axle. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky
/// from an install.
#[test]
fn surface_types_surfacetype_hinge_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([873, 884], [189.6875, 200.8125, 212.0]),
		([700, 817], [189.9375, 201.1875, 212.1875]),
		([701, 920], [190.5, 201.5625, 212.375]),
		([957, 786], [188.75, 200.1875, 211.6875]),
		([696, 1070], [117.0, 153.625, 177.0]),
		([908, 1070], [117.0, 153.4375, 177.0]),
		([828, 827], [12.0, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.Motor on the top face". About Enum.SurfaceType.Motor as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right; the axle. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky
/// from an install.
#[test]
fn surface_types_surfacetype_motor_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1492, 884], [186.125, 198.0625, 210.0625]),
		([1292, 817], [187.5, 199.0, 210.8125]),
		([1334, 920], [187.0, 198.5625, 210.5]),
		([1537, 786], [186.0625, 197.875, 210.0625]),
		([1334, 1070], [117.0, 153.1875, 177.0]),
		([1546, 1070], [117.0, 153.125, 177.0]),
		([1440, 827], [12.0, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.SteppingMotor on the top face". About Enum.SurfaceType.SteppingMotor as BasePart.TopSurface. Points:
/// top, the middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right;
/// front, left; front, right; the axle. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs
/// Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_steppingmotor_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2110, 884], [183.6875, 196.0, 208.875]),
		([1884, 817], [184.9375, 197.0, 209.375]),
		([1968, 920], [184.375, 196.4375, 209.125]),
		([2116, 786], [184.3125, 196.6875, 209.3125]),
		([1972, 1070], [117.0625, 153.5625, 177.0]),
		([2184, 1070], [117.25, 153.8125, 177.0]),
		([2052, 827], [11.9375, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.SmoothNoOutlines on the top face". About Enum.SurfaceType.SmoothNoOutlines as BasePart.TopSurface.
/// Points: top, the middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs,
/// right; front, left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs
/// Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_smoothnooutlines_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2729, 884], [183.4375, 196.0, 208.6875]),
		([2476, 817], [184.125, 196.375, 209.125]),
		([2601, 920], [183.625, 196.0, 208.9375]),
		([2695, 786], [183.75, 196.375, 209.0625]),
		([2610, 1070], [117.875, 154.0, 177.125]),
		([2822, 1070], [118.0625, 154.125, 177.5625]),
	]);
}
