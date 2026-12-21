//! Parts and shapes against recordings of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587; its
//! recordings are named automation/...), at graphics quality level 21: one test a recorded case, its levels the recording's
//! own, unrounded (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the recordings:
//! change r-object, not a level.

use super::recorded_scenes::Shot;

static PART_EDGES: Shot = Shot::installed("audit-part-edges", [0.0, 17.755, 21.159], [0.0, 0.0, 0.0], 50.0);

/// Decides "BasePart.Size at its 0.001 minimum". Points: the part; left of it; right of it; over it. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_size_at_its_0_001_minimum() {
	PART_EDGES.shows(&[
		([746, 617], [115.3125, 133.75, 160.75]),
		([717, 617], [116.5, 134.0, 161.0]),
		([775, 617], [115.0, 133.0, 160.0]),
		([739, 593], [115.0, 133.4375, 160.5]),
	]);
}

/// Decides "BasePart.Size 0.05 thin plate". Points: its wide side, back upper; its wide side, upper; its wide side, middle;
/// its wide side, front upper. Recording: automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs Roblox's
/// default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_size_0_05_thin_plate() {
	PART_EDGES.shows(&[
		([1206, 464], [182.5, 128.0, 60.25]),
		([1201, 488], [182.4375, 128.0, 60.0]),
		([1208, 506], [182.4375, 128.0, 60.375]),
		([1194, 513], [182.5, 128.0, 60.0]),
	]);
}

/// Decides "Coplanar plates of two colours". Points: the red plate alone, back; the red plate alone, left; the blue plate
/// alone, right; the blue plate alone, front; where they meet, left; where they meet, right. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_coplanar_plates_of_two_colours() {
	PART_EDGES.shows(&[
		([1664, 605], [232.0, 32.5, 40.0625]),
		([1578, 668], [236.0, 33.9375, 41.0625]),
		([1826, 692], [21.0, 30.625, 242.0]),
		([1720, 746], [22.1875, 31.3125, 245.0]),
		([1645, 658], [232.0, 32.625, 39.9375]),
		([1758, 703], [236.0, 30.9375, 38.125]),
	]);
}

/// Decides "BasePart.CFrame turned 45 degrees on every axis". Points: the stud face, upper; the stud face, lower; the stud
/// face, left; the upper face; its shadow. Recording: automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs
/// Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_cframe_turned_45_degrees_on_every_axis() {
	PART_EDGES.shows(&[
		([2111, 506], [124.9375, 161.8125, 184.8125]),
		([2170, 618], [117.1875, 153.6875, 177.25]),
		([2062, 570], [118.25, 154.375, 177.75]),
		([2245, 430], [157.0, 179.0, 196.0]),
		([2282, 733], [46.0, 74.125, 110.0]),
	]);
}

/// Decides "BasePart.CastShadow false". Points: the part's front, upper; the part's front, lower; the floor where its shadow
/// would fall; the floor further out. Recording: automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs
/// Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_castshadow_false() {
	PART_EDGES.shows(&[
		([393, 758], [117.0, 153.625, 177.0]),
		([537, 940], [117.0, 153.75, 177.0]),
		([749, 1056], [138.0, 151.0, 172.0625]),
		([793, 1056], [135.9375, 148.5625, 171.0]),
	]);
}

/// Decides "BasePart.CastShadow true". Points: the part's front, upper; the part's front, lower; its shadow; its shadow,
/// further out. Recording: automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs Roblox's default sky from an
/// install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_castshadow_true() {
	PART_EDGES.shows(&[
		([1069, 758], [117.0, 153.125, 177.0]),
		([1154, 940], [117.0, 153.0625, 177.0]),
		([1337, 1056], [44.1875, 70.4375, 106.0]),
		([1381, 1056], [44.125, 70.375, 106.0]),
	]);
}

/// Decides "BasePart.Transparency 1 casts no shadow". Points: where the part stands, upper; where the part stands, lower; the
/// floor where its shadow would fall; the floor further out. Recording:
/// automation/3d-surface/audit-part-edges/2026-12-19-074904-084807. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_transparency_1_casts_no_shadow() {
	PART_EDGES.shows(&[
		([1778, 758], [21.5625, 30.8125, 241.5]),
		([1749, 940], [101.9375, 120.875, 151.0]),
		([1925, 1056], [101.0, 119.25, 150.0625]),
		([1969, 1056], [101.0, 119.0, 149.9375]),
	]);
}

/// Decides "BasePart.Color outside 0-1 (Color3.new(2, 0.5, -1))". Points: top, back left; top, back right; top, front left;
/// top, front right; front, left; front, right. Recording: automation/3d-surface/audit-part-edges/2026-12-19-074904-084807.
/// Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn part_edges_basepart_color_outside_0_1_color3_new_2_0_5_minus_1() {
	PART_EDGES.shows(&[
		([2235, 839], [231.0, 164.625, 34.4375]),
		([2379, 839], [231.0, 164.1875, 34.125]),
		([2289, 940], [231.1875, 164.5, 33.6875]),
		([2443, 940], [231.0625, 164.25, 33.4375]),
		([2294, 1050], [182.75, 119.75, 28.0625]),
		([2449, 1050], [182.8125, 120.125, 28.9375]),
	]);
}

static PART_SHAPES: Shot = Shot::installed("audit-part-shapes", [0.0, 26.632, 31.739], [0.0, 0.0, 0.0], 50.0);

/// Decides "PartType.Block at 4x4x4". About Enum.PartType.Block as Part.Shape. Points: top, left; top, right; front, left;
/// front, right; right side. Recording: automation/3d-surface/audit-part-shapes/2026-12-18-182439-d35bd4. Needs Roblox's
/// default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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

static SHADOW_RECEIVERS: Shot = Shot::installed("audit-shadow-receivers", [0.0, 12.856, 15.321], [0.0, 0.0, 0.0], 50.0);

/// Decides "A shadow cast upon a part with CastShadow true". About BasePart.CastShadow. Points: the shadow's middle; the
/// shadow's far end; the plate, lit, front; the plate, lit, back. Recording:
/// automation/3d-surface/audit-shadow-receivers/2026-12-19-082351-48ac98. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn shadow_receivers_a_shadow_cast_upon_a_part_with_castshadow_true() {
	SHADOW_RECEIVERS.shows(&[
		([1085, 847], [171.0, 203.0, 221.0]),
		([1146, 895], [171.0, 203.0, 221.0]),
		([602, 930], [233.125, 238.875, 243.0]),
		([1140, 677], [232.0, 238.0625, 242.75]),
	]);
}

/// Decides "A shadow cast upon a part with CastShadow false". About BasePart.CastShadow. Points: the shadow's middle; the
/// shadow's far end; the plate, lit, front; the plate, lit, back. Recording:
/// automation/3d-surface/audit-shadow-receivers/2026-12-19-082351-48ac98. Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
fn shadow_receivers_a_shadow_cast_upon_a_part_with_castshadow_false() {
	SHADOW_RECEIVERS.shows(&[
		([2100, 847], [171.0, 203.0, 221.0]),
		([2190, 894], [171.0, 203.0, 221.0]),
		([1866, 922], [231.75, 238.0625, 242.1875]),
		([1740, 677], [231.9375, 238.0, 242.0]),
	]);
}

static SURFACE_TYPES: Shot = Shot::installed("audit-surface-types", [0.0, 13.375, 15.94], [0.0, 0.0, 0.0], 50.0);

/// Decides "SurfaceType.Smooth on the top face". About Enum.SurfaceType.Smooth as BasePart.TopSurface. Points: top, the middle
/// of a stud, right; top, the middle of a stud, left; top, between studs, left; top, between studs, right; front, left; front,
/// right. Recording: automation/3d-surface/audit-surface-types/2026-12-19-074522-bc5b32. Needs Roblox's default sky from an
/// install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
#[test]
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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

static TRANSPARENT_OVERLAP: Shot = Shot::installed("audit-transparent-overlap", [0.0, 14.0, 26.0], [0.0, 2.0, 0.0], 50.0);

/// Decides "Two crossing slabs at Transparency 0.5". About BasePart.Transparency, whose page says "When transparent parts
/// overlap, render order may act unpredictably, so you should avoid semi-transparent parts from overlapping." Points: red
/// alone, left; blue alone, lower right; both, left of the crossing (red nearer); both, right of the crossing (blue nearer);
/// both, upper left. Recording: automation/3d-surface/audit-transparent-overlap/2026-12-20-123728-376df6. Needs Roblox's
/// default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
/// the slab; the block below the slab. Recording: automation/3d-surface/audit-transparent-overlap/2026-12-20-123728-376df6.
/// Needs Roblox's default sky from an install.
/// Not measured: the recording lacks measured client frame times and needs an independent replacement.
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
