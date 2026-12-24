//! Parts and shapes against recordings of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587; its
//! recordings are named automation/...), at graphics quality level 21: one test a recorded case, its levels the recording's
//! own, unrounded (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the recordings:
//! change r-object, not a level.

use super::recorded_scenes::Shot;

static PART_EDGES: Shot = Shot::installed("audit-part-edges", [0.0, 17.755, 21.159], [0.0, 0.0, 0.0], 50.0);

/// Decides "BasePart.Size at its 0.001 minimum". Points: the part; left of it; right of it; over it. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_basepart_size_at_its_0_001_minimum() {
	PART_EDGES.shows(&[
		([746, 617], [115.3125, 133.8125, 160.6875]),
		([717, 617], [116.5, 134.0, 161.0]),
		([775, 617], [115.0, 133.0, 160.0]),
		([739, 593], [115.0, 133.4375, 160.5]),
	]);
}

/// Decides "BasePart.Size 0.05 thin plate". Points: its wide side, back upper; its wide side, upper; its wide side,
/// middle; its wide side, front upper. Recording: automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and
/// 2026-12-24-073848-c09099 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_basepart_size_0_05_thin_plate() {
	PART_EDGES.shows(&[
		([1206, 464], [182.5, 128.0, 60.3125]),
		([1201, 488], [182.5625, 128.0, 60.0]),
		([1208, 506], [182.375, 128.0, 60.3125]),
		([1194, 513], [182.4375, 128.0, 60.0]),
	]);
}

/// Decides "Coplanar plates of two colours". Points: the red plate alone, back; the red plate alone, left; the blue plate
/// alone, right; the blue plate alone, front; where they meet, left; where they meet, right. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_coplanar_plates_of_two_colours() {
	PART_EDGES.shows(&[
		([1664, 605], [232.0, 32.5625, 40.0625]),
		([1578, 668], [236.0, 34.0, 41.0]),
		([1826, 692], [21.0, 30.625, 242.0]),
		([1720, 746], [22.25, 31.3125, 245.0]),
		([1645, 658], [232.0, 32.6875, 40.0]),
		([1758, 703], [235.875, 31.0, 38.25]),
	]);
}

/// Decides "BasePart.CFrame turned 45 degrees on every axis". Points: the stud face, upper; the stud face, lower; the
/// stud face, left; the upper face; its shadow. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_basepart_cframe_turned_45_degrees_on_every_axis() {
	PART_EDGES.shows(&[
		([2111, 506], [125.0, 161.8125, 184.8125]),
		([2170, 618], [117.9375, 154.125, 177.25]),
		([2062, 570], [117.1875, 153.6875, 177.125]),
		([2245, 430], [157.0, 179.0, 196.0]),
		([2282, 733], [46.0, 74.0, 110.0]),
	]);
}

/// Decides "BasePart.CastShadow false". Points: the part's front, upper; the part's front, lower; the floor where its
/// shadow would fall; the floor further out. Recording: automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c
/// and 2026-12-24-073848-c09099 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_basepart_castshadow_false() {
	PART_EDGES.shows(&[
		([393, 758], [117.0, 153.625, 177.0]),
		([537, 940], [117.0, 153.625, 177.0]),
		([749, 1056], [138.0, 151.0, 172.0625]),
		([793, 1056], [135.875, 148.5, 171.0]),
	]);
}

/// Decides "BasePart.CastShadow true". Points: the part's front, upper; the part's front, lower; its shadow; its shadow,
/// further out. Recording: automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_edges_basepart_castshadow_true() {
	PART_EDGES.shows(&[
		([1069, 758], [117.0, 153.125, 177.0]),
		([1154, 940], [117.0, 153.125, 177.0]),
		([1337, 1056], [44.125, 70.375, 106.0]),
		([1381, 1056], [44.1875, 70.375, 106.0]),
	]);
}

/// Decides "BasePart.Transparency 1 casts no shadow". Points: where the part stands, upper; where the part stands, lower;
/// the floor where its shadow would fall; the floor further out. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 4 differ: [1778, 758]: [19.8, 28.9, 241.8], Studio [21.75, 31.0, 241.5]"]
fn part_edges_basepart_transparency_1_casts_no_shadow() {
	PART_EDGES.shows(&[
		([1778, 758], [21.75, 31.0, 241.5]),
		([1749, 940], [101.9375, 120.875, 151.0]),
		([1925, 1056], [101.0, 119.3125, 150.0625]),
		([1969, 1056], [101.0, 119.0, 149.875]),
	]);
}

/// Decides "BasePart.Color outside 0-1 (Color3.new(2, 0.5, -1))". Points: top, back left; top, back right; top, front
/// left; top, front right; front, left; front, right. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-24-070749-a7f16c and 2026-12-24-073848-c09099 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 6 differ: [2289, 940]: [231.8, 164.6, 31.7], Studio [231.0625, 164.5, 33.8125]"]
fn part_edges_basepart_color_outside_0_1_color3_new_2_0_5_minus_1() {
	PART_EDGES.shows(&[
		([2235, 839], [231.0, 164.5, 34.25]),
		([2379, 839], [231.0, 164.5625, 34.125]),
		([2289, 940], [231.0625, 164.5, 33.8125]),
		([2443, 940], [231.0625, 164.3125, 33.0625]),
		([2294, 1050], [182.625, 119.625, 28.1875]),
		([2449, 1050], [182.75, 120.125, 28.9375]),
	]);
}

static PART_SHAPES: Shot = Shot::installed("audit-part-shapes", [0.0, 26.632, 31.739], [0.0, 0.0, 0.0], 50.0);

/// Decides "PartType.Block at 4x4x4". About Enum.PartType.Block as Part.Shape. Points: top, left; top, right; front,
/// left; front, right; right side. Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and
/// 2026-12-24-073911-390b2a (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_block_at_4x4x4() {
	PART_SHAPES.shows(&[
		([806, 460], [188.0, 200.0, 211.3125]),
		([850, 463], [188.0, 199.9375, 211.0]),
		([773, 553], [117.0, 153.125, 177.0]),
		([863, 580], [117.0, 153.125, 177.0]),
		([924, 553], [118.875, 156.125, 179.875]),
	]);
}

/// Decides "PartType.Block at 2x6x3". About Enum.PartType.Block as Part.Shape. Points: top; front, upper; front, lower;
/// right side. Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_block_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1117, 427], [185.9375, 198.5625, 210.625]),
		([1107, 487], [117.0, 153.125, 177.0]),
		([1147, 613], [117.0, 153.0625, 177.0]),
		([1178, 536], [119.1875, 157.9375, 181.0]),
	]);
}

/// Decides "PartType.Ball at 4x4x4". About Enum.PartType.Ball as Part.Shape. Points: upper part; left; right; lower part.
/// Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_ball_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1444, 485], [166.125, 183.375, 199.0625]),
		([1400, 511], [164.6875, 184.1875, 199.375]),
		([1480, 540], [117.0, 153.0, 176.3125]),
		([1436, 573], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Ball at 2x6x3". About Enum.PartType.Ball as Part.Shape. Points: upper part; left; right; lower part.
/// Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_ball_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1736, 517], [164.6875, 183.4375, 199.0]),
		([1733, 539], [116.6875, 153.25, 176.875]),
		([1764, 539], [117.625, 153.5, 176.9375]),
		([1744, 553], [116.6875, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Cylinder at 4x4x4". About Enum.PartType.Cylinder as Part.Shape. Points: top of the side; middle of
/// the side; bottom of the side; end. Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and
/// 2026-12-24-073911-390b2a (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cylinder_at_4x4x4() {
	PART_SHAPES.shows(&[
		([2051, 482], [169.0, 185.1875, 200.5625]),
		([2053, 537], [115.8125, 151.5625, 175.125]),
		([2097, 579], [117.0, 153.0, 177.0]),
		([1973, 527], [165.0, 188.0, 202.0]),
	]);
}

/// Decides "PartType.Cylinder at 2x6x3". About Enum.PartType.Cylinder as Part.Shape. Points: middle of the side; bottom
/// of the side; top of the side; end. Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and
/// 2026-12-24-073911-390b2a (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cylinder_at_2x6x3() {
	PART_SHAPES.shows(&[
		([710, 723], [115.0625, 151.125, 175.0625]),
		([727, 747], [117.0, 153.1875, 177.0]),
		([717, 661], [188.5625, 200.0, 211.375]),
		([780, 713], [118.0625, 155.5, 179.0]),
	]);
}

/// Decides "PartType.Wedge at 4x4x4". About Enum.PartType.Wedge as Part.Shape. Points: back, upper left; back, upper
/// right; back, lower left; back, lower right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_wedge_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1040, 727], [117.0, 153.0625, 177.0]),
		([1133, 740], [117.0, 153.0625, 177.0]),
		([1027, 793], [117.0, 153.0625, 177.0]),
		([1133, 800], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "PartType.Wedge at 2x6x3". About Enum.PartType.Wedge as Part.Shape. Points: back, upper left; back, upper
/// right; back, lower left; back, lower right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_wedge_at_2x6x3() {
	PART_SHAPES.shows(&[
		([1420, 673], [117.0, 153.0, 177.0]),
		([1460, 673], [117.0, 153.0, 177.0]),
		([1414, 755], [117.0, 153.0, 177.0]),
		([1456, 773], [115.0, 151.0, 174.375]),
	]);
}

/// Decides "PartType.CornerWedge at 4x4x4". About Enum.PartType.CornerWedge as Part.Shape. Points: left slope, upper;
/// left slope, lower; front slope, middle; front slope, right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cornerwedge_at_4x4x4() {
	PART_SHAPES.shows(&[
		([1787, 667], [192.0, 204.1875, 214.6875]),
		([1713, 767], [192.0, 204.0, 214.0]),
		([1813, 755], [146.875, 170.75, 189.4375]),
		([1853, 693], [146.625, 170.4375, 189.25]),
	]);
}

/// Decides "PartType.CornerWedge at 2x6x3". About Enum.PartType.CornerWedge as Part.Shape. Points: left slope, upper;
/// left slope, lower; front slope, lower; front slope, upper. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_parttype_cornerwedge_at_2x6x3() {
	PART_SHAPES.shows(&[
		([2133, 683], [180.0625, 197.0, 209.0]),
		([2085, 785], [179.5, 196.375, 208.4375]),
		([2147, 793], [115.3125, 151.0625, 175.0]),
		([2167, 687], [115.375, 151.0625, 175.0625]),
	]);
}

/// Decides "WedgePart". Points: back, upper left; back, upper right; back, lower left; back, lower right. Recording:
/// automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_wedgepart() {
	PART_SHAPES.shows(&[
		([533, 1033], [117.0, 153.75, 177.0]),
		([691, 1035], [117.4375, 155.0, 179.0]),
		([560, 1100], [117.0, 153.875, 177.0]),
		([693, 1100], [117.0, 153.6875, 177.0]),
	]);
}

/// Decides "CornerWedgePart". Points: left slope, upper; left slope, lower; front slope, lower; front slope, upper; right
/// side. Recording: automation/3d-surface/audit-part-shapes/2026-12-24-070721-e300e0 and 2026-12-24-073911-390b2a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn part_shapes_cornerwedgepart() {
	PART_SHAPES.shows(&[
		([1053, 940], [191.0, 204.0, 214.375]),
		([971, 1049], [191.0, 204.0, 214.125]),
		([1040, 1081], [147.0, 170.9375, 189.9375]),
		([1121, 923], [146.8125, 170.875, 189.5]),
		([1141, 1007], [116.3125, 155.125, 178.6875]),
	]);
}

static SHADOW_RECEIVERS: Shot = Shot::installed("audit-shadow-receivers", [0.0, 12.856, 15.321], [0.0, 0.0, 0.0], 50.0);

/// Decides "A shadow cast upon a part with CastShadow true". About BasePart.CastShadow. Points: the shadow's middle; the
/// shadow's far end; the plate, lit, front; the plate, lit, back. Recording:
/// automation/3d-surface/audit-shadow-receivers/2026-12-24-070810-2f6467 and 2026-12-24-073817-4b783a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn shadow_receivers_a_shadow_cast_upon_a_part_with_castshadow_true() {
	SHADOW_RECEIVERS.shows(&[
		([1085, 847], [171.0, 203.0, 221.0]),
		([1146, 895], [171.0, 203.0, 221.0]),
		([602, 930], [233.125, 238.875, 243.0]),
		([1140, 677], [232.0, 238.0, 242.75]),
	]);
}

/// Decides "A shadow cast upon a part with CastShadow false". About BasePart.CastShadow. Points: the shadow's middle; the
/// shadow's far end; the plate, lit, front; the plate, lit, back. Recording:
/// automation/3d-surface/audit-shadow-receivers/2026-12-24-070810-2f6467 and 2026-12-24-073817-4b783a
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn shadow_receivers_a_shadow_cast_upon_a_part_with_castshadow_false() {
	SHADOW_RECEIVERS.shows(&[
		([2100, 847], [171.0, 203.0, 221.0]),
		([2190, 894], [171.0, 203.0, 221.0]),
		([1866, 922], [231.625, 238.0, 242.1875]),
		([1740, 677], [231.9375, 238.0, 242.0]),
	]);
}

static SURFACE_TYPES: Shot = Shot::installed("audit-surface-types", [0.0, 13.375, 15.94], [0.0, 0.0, 0.0], 50.0);

/// Decides "SurfaceType.Smooth on the top face". About Enum.SurfaceType.Smooth as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_smooth_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([508, 556], [190.0, 201.0, 212.0]),
		([384, 514], [190.0, 201.6875, 212.6875]),
		([367, 578], [190.3125, 202.0, 213.0]),
		([594, 494], [189.125, 201.0, 212.0]),
		([361, 693], [116.125, 152.5, 176.0]),
		([527, 693], [117.0, 153.375, 177.0]),
	]);
}

/// Decides "SurfaceType.Glue on the top face". About Enum.SurfaceType.Glue as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_glue_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([994, 556], [77.375, 101.1875, 119.0]),
		([853, 514], [84.1875, 108.6875, 127.9375]),
		([862, 578], [188.0, 200.0, 211.4375]),
		([1055, 494], [187.0625, 199.0, 211.0]),
		([859, 693], [115.5, 151.5, 175.125]),
		([1025, 693], [115.3125, 151.375, 175.0]),
	]);
}

/// Decides "SurfaceType.Weld on the top face". About Enum.SurfaceType.Weld as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_weld_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1481, 556], [79.9375, 103.25, 121.1875]),
		([1323, 514], [80.375, 103.8125, 122.6875]),
		([1357, 578], [186.0, 198.0625, 210.0625]),
		([1517, 494], [185.0, 197.5, 210.0]),
		([1357, 693], [114.625, 150.75, 174.375]),
		([1523, 693], [116.9375, 152.9375, 176.5625]),
	]);
}

/// Decides "SurfaceType.Studs on the top face". About Enum.SurfaceType.Studs as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_studs_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1967, 556], [192.0, 204.0, 215.125]),
		([1792, 514], [192.1875, 204.0625, 215.625]),
		([1853, 578], [185.0, 197.0, 209.5625]),
		([1978, 494], [184.5625, 197.0, 209.3125]),
		([1855, 693], [116.3125, 152.4375, 175.875]),
		([2021, 693], [115.875, 151.9375, 175.375]),
	]);
}

/// Decides "SurfaceType.Inlet on the top face". About Enum.SurfaceType.Inlet as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_inlet_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2453, 556], [142.25, 158.0, 174.0]),
		([2261, 514], [142.875, 158.5, 174.0]),
		([2348, 578], [184.6875, 197.0, 209.5]),
		([2440, 494], [184.625, 197.0, 209.625]),
		([2353, 693], [117.0625, 152.9375, 176.625]),
		([2519, 693], [116.4375, 152.3125, 175.625]),
	]);
}

/// Decides "SurfaceType.Universal on the top face". About Enum.SurfaceType.Universal as BasePart.TopSurface. Points: top,
/// the middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right;
/// front, left; front, right. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 6 differ: [108, 817]: [158.8, 171.1, 184.1], Studio [156.5, 169.5625, 182.875]"]
fn surface_types_surfacetype_universal_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([254, 884], [198.25, 208.5, 218.5]),
		([108, 817], [156.5, 169.5625, 182.875]),
		([68, 920], [191.6875, 202.6875, 213.1875]),
		([378, 786], [190.875, 202.0, 213.0]),
		([58, 1070], [117.25, 154.0, 177.5]),
		([270, 1070], [117.125, 154.0, 177.1875]),
	]);
}

/// Decides "SurfaceType.Hinge on the top face". About Enum.SurfaceType.Hinge as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right; the axle. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_hinge_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([873, 884], [189.75, 200.8125, 212.0625]),
		([700, 817], [189.9375, 201.125, 212.1875]),
		([701, 920], [190.5625, 201.5, 212.375]),
		([957, 786], [188.75, 200.375, 211.6875]),
		([696, 1070], [117.0, 153.8125, 177.0]),
		([908, 1070], [117.0, 153.375, 177.0]),
		([828, 827], [12.0, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.Motor on the top face". About Enum.SurfaceType.Motor as BasePart.TopSurface. Points: top, the
/// middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front,
/// left; front, right; the axle. Recording: automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and
/// 2026-12-24-073743-62f364 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_motor_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([1492, 884], [186.0, 197.9375, 210.0]),
		([1292, 817], [186.9375, 198.75, 210.5625]),
		([1334, 920], [186.5, 198.5625, 210.25]),
		([1537, 786], [185.8125, 197.8125, 210.0]),
		([1334, 1070], [117.0, 153.125, 177.0]),
		([1546, 1070], [117.0, 153.0625, 177.0]),
		([1440, 827], [12.0, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.SteppingMotor on the top face". About Enum.SurfaceType.SteppingMotor as BasePart.TopSurface.
/// Points: top, the middle of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between
/// studs, right; front, left; front, right; the axle. Recording:
/// automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and 2026-12-24-073743-62f364 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_steppingmotor_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2110, 884], [184.375, 196.4375, 209.0625]),
		([1884, 817], [184.875, 196.9375, 209.375]),
		([1968, 920], [184.5, 196.6875, 209.3125]),
		([2116, 786], [185.0, 197.0625, 209.25]),
		([1972, 1070], [117.0625, 153.5, 177.0]),
		([2184, 1070], [117.375, 153.875, 177.0]),
		([2052, 827], [11.9375, 11.0, 0.0]),
	]);
}

/// Decides "SurfaceType.SmoothNoOutlines on the top face". About Enum.SurfaceType.SmoothNoOutlines as
/// BasePart.TopSurface. Points: top, the middle of a stud, right; top, the middle of a stud, left; top, between studs,
/// left; top, between studs, right; front, left; front, right. Recording:
/// automation/3d-surface/audit-surface-types/2026-12-24-070826-fbda9b and 2026-12-24-073743-62f364 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn surface_types_surfacetype_smoothnooutlines_on_the_top_face() {
	SURFACE_TYPES.shows(&[
		([2729, 884], [183.9375, 196.1875, 209.0]),
		([2476, 817], [183.875, 196.3125, 209.1875]),
		([2601, 920], [184.0, 196.4375, 209.0]),
		([2695, 786], [184.25, 196.625, 209.125]),
		([2610, 1070], [117.875, 154.0, 177.25]),
		([2822, 1070], [118.1875, 154.1875, 177.6875]),
	]);
}

static TRANSPARENT_OVERLAP: Shot = Shot::installed("audit-transparent-overlap", [0.0, 14.0, 26.0], [0.0, 2.0, 0.0], 50.0);

/// Decides "Two crossing slabs at Transparency 0.5". About BasePart.Transparency, whose page says "When transparent parts
/// overlap, render order may act unpredictably, so you should avoid semi-transparent parts from overlapping." Points: red
/// alone, left; blue alone, lower right; both, left of the crossing (red nearer); both, right of the crossing (blue nearer);
/// both, upper left. Recording: automation/3d-surface/audit-transparent-overlap/2026-12-22-180547-b4e86b. Needs Roblox's
/// default sky from an install.
#[test]
fn transparent_overlap_two_crossing_slabs_at_transparency_0_5() {
	TRANSPARENT_OVERLAP.shows(&[
		([784, 860], [138.0625, 82.5625, 105.4375]),
		([1170, 940], [31.3125, 64.0, 174.25]),
		([900, 800], [76.5, 67.875, 172.0]),
		([1120, 830], [75.1875, 65.375, 171.1875]),
		([960, 740], [76.0, 67.125, 172.0]),
	]);
}

/// Decides "A slab through a block at Transparency 0.5". About BasePart.Transparency, whose page says "When transparent parts
/// overlap, render order may act unpredictably, so you should avoid semi-transparent parts from overlapping." Points: the
/// slab alone, left; the slab alone, right; the slab inside the block, left; the slab inside the block, right; the block above
/// the slab; the block below the slab. Recording: automation/3d-surface/audit-transparent-overlap/2026-12-22-180547-b4e86b.
/// Needs Roblox's default sky from an install.
#[test]
fn transparent_overlap_a_slab_through_a_block_at_transparency_0_5() {
	TRANSPARENT_OVERLAP.shows(&[
		([1660, 840], [134.1875, 78.0, 102.0625]),
		([2090, 840], [134.375, 78.4375, 102.875]),
		([1820, 830], [114.0, 98.0, 77.5625]),
		([1960, 830], [114.0, 98.25, 77.625]),
		([1840, 700], [71.9375, 186.0625, 131.6875]),
		([1880, 940], [32.0, 138.0, 88.5625]),
	]);
}
