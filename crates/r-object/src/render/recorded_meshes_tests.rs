//! Meshes and unions against recordings of an unmodified Studio through its public API (studio-harness, Studio
//! 0.751.0.7511587) and of a client our own automation tool ran (studio-automation, Studio 0.751.0.7511587; its recordings are
//! named automation/...), at graphics quality level 21: one test a recorded case, its levels the recording's own, unrounded
//! (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the recordings: change
//! r-object, not a level.

use super::recorded_scenes::Shot;

static EMPTY_MESHES: Shot = Shot::installed("audit-empty-meshes", [0.0, 12.856, 15.321], [0.0, 0.0, 0.0], 50.0);

/// Decides "FileMesh without a MeshId". About FileMesh.MeshId. Points: top; front, upper; front, lower; right side; its
/// shadow. Recording: automation/3d-surface/audit-empty-meshes/2026-12-19-081701-7bb713. Needs Roblox's default sky from an
/// install.
#[test]
fn empty_meshes_filemesh_without_a_meshid() {
	EMPTY_MESHES.shows(&[
		([699, 510], [114.0, 133.25, 160.9375]),
		([660, 690], [183.0, 17.4375, 25.4375]),
		([690, 840], [127.0, 142.0, 166.0]),
		([908, 660], [112.6875, 130.9375, 158.6875]),
		([1005, 930], [118.1875, 134.0, 160.3125]),
	]);
}

/// Decides "SpecialMesh of MeshType FileMesh without a MeshId". About Enum.MeshType.FileMesh as SpecialMesh.MeshType. Points:
/// top; front, upper; front, lower; its shadow. Recording: automation/3d-surface/audit-empty-meshes/2026-12-19-081701-7bb713.
/// Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 4 points differs, its shadow [1470, 840]: [73.8, 96.8, 130.2], Studio [71.7, 94.8, 128.1], 2.12 off where 2 is allowed. The point lies on the soft edge of the cube's sun shadow, partly sunlit, and was 1.69 lighter than Studio before every light's highlight followed one law (materials::HIGHLIGHT_WIDEN); that law brings this case's open floor to Studio's level (its top 1.00 -> 0.00 off, the floor right 1.50 -> 0.50), and the edge takes 0.6 of it. Nothing fails this mark when the case starts passing, so whoever changes the sun shadow's edge should run it with --include-ignored and take the mark off once it holds"]
fn empty_meshes_specialmesh_of_meshtype_filemesh_without_a_meshid() {
	EMPTY_MESHES.shows(&[
		([1440, 508], [103.0, 124.0, 154.0]),
		([1410, 690], [183.0, 16.0625, 24.0]),
		([1470, 840], [71.6875, 94.8125, 128.0625]),
		([1770, 960], [101.75, 120.5, 151.0]),
	]);
}

/// Decides "PartOperation.RenderFidelity set to Performance". About Enum.RenderFidelity.Performance as
/// PartOperation.RenderFidelity. Points: left side of the block; front of the block; the ball, left; the ball, middle; the
/// ball, lower. Recording: automation/3d-surface/audit-empty-meshes/2026-12-19-081701-7bb713. Needs Roblox's default sky from
/// an install.
#[test]
fn empty_meshes_partoperation_renderfidelity_set_to_performance() {
	EMPTY_MESHES.shows(&[
		([2012, 752], [220.1875, 34.75, 46.375]),
		([2100, 825], [183.0, 18.25, 25.1875]),
		([2370, 786], [8.0, 17.3125, 227.125]),
		([2518, 718], [9.0, 17.0, 228.6875]),
		([2454, 847], [8.0, 17.6875, 226.0]),
	]);
}

static SPECIAL_MESH: Shot = Shot::installed("audit-special-mesh", [0.0, 23.303, 27.771], [0.0, 0.0, 0.0], 50.0);

/// Decides "MeshType.Head". About Enum.MeshType.Head as SpecialMesh.MeshType. Points: top; upper side; right of the side; left
/// of the side. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_head() {
	SPECIAL_MESH.shows(&[
		([667, 473], [188.0, 200.0, 212.0]),
		([655, 549], [117.4375, 153.25, 176.875]),
		([727, 593], [117.5, 154.0, 177.0]),
		([618, 571], [117.1875, 155.0625, 178.25]),
	]);
}

/// Decides "MeshType.Torso". About Enum.MeshType.Torso as SpecialMesh.MeshType. Points: top; front, upper; front, lower; right
/// side. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_torso() {
	SPECIAL_MESH.shows(&[
		([987, 473], [187.5625, 199.125, 211.0]),
		([960, 567], [117.0, 153.0625, 177.0]),
		([1040, 633], [117.0, 153.0, 177.0]),
		([1069, 567], [119.0, 157.0, 181.0]),
	]);
}

/// Decides "MeshType.Wedge". About Enum.MeshType.Wedge as SpecialMesh.MeshType. Points: back, upper left; back, upper right;
/// back, lower left; back, lower right. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's
/// default sky from an install.
#[test]
fn special_mesh_meshtype_wedge() {
	SPECIAL_MESH.shows(&[
		([1240, 553], [117.0, 153.0625, 177.0]),
		([1333, 553], [117.0, 153.0625, 177.0]),
		([1240, 620], [117.0, 153.0625, 177.0]),
		([1333, 627], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "MeshType.Sphere". About Enum.MeshType.Sphere as SpecialMesh.MeshType. Points: upper part; left; right; lower part.
/// Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_sphere() {
	SPECIAL_MESH.shows(&[
		([1579, 481], [188.5625, 200.625, 211.875]),
		([1543, 532], [169.6875, 188.0, 202.125]),
		([1631, 551], [115.0, 150.9375, 174.9375]),
		([1587, 605], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "MeshType.Cylinder". About Enum.MeshType.Cylinder as SpecialMesh.MeshType. Points: top of the side; middle of the
/// side; bottom of the side; end. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default
/// sky from an install.
#[test]
fn special_mesh_meshtype_cylinder() {
	SPECIAL_MESH.shows(&[
		([1907, 485], [178.75, 192.25, 205.8125]),
		([1907, 561], [115.3125, 151.3125, 175.0]),
		([1907, 607], [117.0, 153.0, 177.0]),
		([1808, 547], [165.0, 188.0, 203.0]),
	]);
}

/// Decides "MeshType.Brick". About Enum.MeshType.Brick as SpecialMesh.MeshType. Points: top; left side; front, upper; front,
/// lower. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_brick() {
	SPECIAL_MESH.shows(&[
		([2227, 473], [184.125, 197.0, 209.0]),
		([2107, 553], [164.875, 187.0, 201.4375]),
		([2227, 553], [117.5, 153.5625, 177.0]),
		([2187, 634], [117.4375, 153.4375, 177.0]),
	]);
}

/// Decides "MeshType.Prism". About Enum.MeshType.Prism as SpecialMesh.MeshType. Points: upper middle; left; right; lower
/// middle. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_prism() {
	SPECIAL_MESH.shows(&[
		([573, 673], [122.0, 138.9375, 164.3125]),
		([533, 780], [128.1875, 143.5625, 167.25]),
		([640, 767], [124.75, 140.625, 165.0]),
		([587, 845], [130.8125, 145.4375, 168.4375]),
	]);
}

/// Decides "MeshType.Pyramid". About Enum.MeshType.Pyramid as SpecialMesh.MeshType. Points: upper middle; left; right; lower
/// middle. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_pyramid() {
	SPECIAL_MESH.shows(&[
		([920, 720], [114.0, 131.125, 159.0]),
		([880, 820], [119.0, 135.1875, 161.0]),
		([1000, 780], [113.75, 130.75, 158.0]),
		([947, 843], [117.0, 133.75, 160.0]),
	]);
}

/// Decides "MeshType.ParallelRamp". About Enum.MeshType.ParallelRamp as SpecialMesh.MeshType. Points: top, left; top, right;
/// front, left; front, right. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky
/// from an install.
#[test]
fn special_mesh_meshtype_parallelramp() {
	SPECIAL_MESH.shows(&[
		([1198, 684], [105.375, 123.9375, 152.5625]),
		([1320, 680], [38.6875, 64.5625, 96.8125]),
		([1207, 767], [108.0, 126.0, 155.0]),
		([1333, 767], [105.6875, 124.0, 153.8125]),
	]);
}

/// Decides "MeshType.RightAngleRamp". About Enum.MeshType.RightAngleRamp as SpecialMesh.MeshType. Points: upper left; upper
/// right; middle; lower left. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky
/// from an install.
#[test]
fn special_mesh_meshtype_rightangleramp() {
	SPECIAL_MESH.shows(&[
		([1573, 747], [103.0, 121.9375, 152.0]),
		([1693, 740], [101.75, 121.0, 151.9375]),
		([1627, 767], [102.4375, 121.1875, 152.0]),
		([1547, 807], [103.0, 121.8125, 151.9375]),
	]);
}

/// Decides "MeshType.CornerWedge". About Enum.MeshType.CornerWedge as SpecialMesh.MeshType. Points: left slope, lower; left
/// slope, upper; front slope, middle; front slope, right. Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836.
/// Needs Roblox's default sky from an install.
#[test]
fn special_mesh_meshtype_cornerwedge() {
	SPECIAL_MESH.shows(&[
		([1873, 793], [192.1875, 204.5, 214.8125]),
		([1967, 693], [193.0, 205.0, 215.0]),
		([2000, 807], [146.6875, 170.6875, 189.5]),
		([2040, 727], [146.5625, 170.5, 189.375]),
	]);
}

/// Decides "DataModelMesh.Scale (0.5, 2, 1)". Points: upper part; left; right; lower part. Recording:
/// 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_datamodelmesh_scale_0_5_2_1() {
	SPECIAL_MESH.shows(&[
		([2347, 601], [188.5, 203.5, 214.375]),
		([2291, 696], [165.3125, 187.25, 201.25]),
		([2383, 683], [116.625, 152.0, 176.0]),
		([2285, 803], [140.9375, 170.75, 189.25]),
	]);
}

/// Decides "DataModelMesh.Offset (0, 1, 0)". Points: upper part; left; right; lower part; its shadow. Recording:
/// 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_datamodelmesh_offset_0_1_0() {
	SPECIAL_MESH.shows(&[
		([365, 854], [184.875, 197.125, 209.3125]),
		([296, 947], [149.4375, 173.125, 191.0]),
		([477, 937], [116.8125, 153.0, 177.0]),
		([373, 1020], [117.0, 153.25, 177.0]),
		([511, 1144], [44.875, 71.75, 106.5625]),
	]);
}

/// Decides "DataModelMesh.VertexColor (1, 0, 0)". Points: upper part; left; right; lower part. Recording:
/// 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of its 4 points differ, most left: 2.6 too bright"]
fn special_mesh_datamodelmesh_vertexcolor_1_0_0() {
	SPECIAL_MESH.shows(&[
		([807, 890], [188.375, 200.0, 211.5]),
		([747, 976], [154.5, 177.375, 193.875]),
		([893, 980], [115.0, 151.125, 175.3125]),
		([813, 1067], [117.0, 153.1875, 177.0]),
	]);
}

/// Decides "BlockMesh Scale (1, 0.5, 1)". About DataModelMesh.Scale. Points: top, back; top, front; front, left; front, right.
/// Recording: 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_blockmesh_scale_1_0_5_1() {
	SPECIAL_MESH.shows(&[
		([1240, 913], [187.875, 199.0, 211.0]),
		([1189, 993], [188.0, 199.4375, 211.0]),
		([1173, 1073], [117.0, 153.1875, 177.0]),
		([1293, 1073], [117.0, 153.0, 177.0]),
	]);
}

/// Decides "CylinderMesh". Points: top, right; top, left; side, left; side, right. Recording:
/// 3d-surface/audit-special-mesh/2026-12-18-203639-ed8836. Needs Roblox's default sky from an install.
#[test]
fn special_mesh_cylindermesh() {
	SPECIAL_MESH.shows(&[
		([1680, 887], [185.875, 197.375, 210.0]),
		([1600, 927], [186.125, 198.0, 210.0625]),
		([1577, 1047], [115.0625, 153.6875, 177.0]),
		([1693, 1073], [117.1875, 153.875, 177.0]),
	]);
}

static UNIONS: Shot = Shot::installed("audit-unions", [0.0, 17.755, 21.159], [0.0, 0.0, 0.0], 50.0);

/// Decides "UnionOperation, UsePartColor false". About PartOperation.UsePartColor. Points: the cube's top, back left; the
/// cube's front, upper left; the cube's front, lower left; the ball, towards the camera; the ball, left of that; the ball,
/// right of that. Recording: 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's default sky from an install.
#[test]
fn unions_unionoperation_usepartcolor_false() {
	UNIONS.shows(&[
		([639, 418], [232.0, 56.0, 63.4375]),
		([579, 581], [180.0, 18.0, 24.75]),
		([617, 685], [182.9375, 18.0, 25.0]),
		([714, 538], [10.625, 17.75, 231.875]),
		([637, 531], [15.375, 27.1875, 238.0]),
		([809, 555], [7.75, 15.6875, 224.9375]),
	]);
}

/// Decides "UnionOperation, UsePartColor true". About PartOperation.UsePartColor. Points: the cube's top, back left; the
/// cube's front, upper left; the cube's front, lower left; the ball, towards the camera; the ball, left of that; the ball,
/// right of that. Recording: 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's default sky from an install.
#[test]
fn unions_unionoperation_usepartcolor_true() {
	UNIONS.shows(&[
		([1114, 418], [232.0, 44.0, 51.1875]),
		([1089, 581], [182.375, 17.0, 23.9375]),
		([1105, 685], [183.0, 17.0, 23.9375]),
		([1267, 538], [204.4375, 16.6875, 23.125]),
		([1183, 531], [220.875, 25.3125, 31.3125]),
		([1355, 555], [180.25, 16.3125, 22.1875]),
	]);
}

/// Decides "Subtract, SmoothingAngle 0". About PartOperation.SmoothingAngle. Points: the cube's top, back left; the cube's
/// front, upper left; the cube's front, lower left; the hollow, deepest; the hollow, left; the hollow, lower. Recording:
/// 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's default sky from an install.
#[test]
fn unions_subtract_smoothingangle_0() {
	UNIONS.shows(&[
		([1588, 418], [231.5, 35.0, 43.5625]),
		([1600, 581], [183.0, 17.0, 23.875]),
		([1592, 685], [183.0, 17.0, 23.9375]),
		([1715, 582], [7.4375, 15.375, 224.0]),
		([1662, 568], [10.0, 20.625, 222.4375]),
		([1744, 632], [5.125, 12.0, 222.0]),
	]);
}

/// Decides "Subtract, SmoothingAngle 45". About PartOperation.SmoothingAngle. Points: the cube's top, back left; the cube's
/// front, upper left; the cube's front, lower left; the hollow, deepest; the hollow, left; the hollow, lower. Recording:
/// 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's default sky from an install.
#[test]
fn unions_subtract_smoothingangle_45() {
	UNIONS.shows(&[
		([2063, 418], [231.0, 32.0, 41.0]),
		([2110, 581], [183.0, 18.0, 24.0]),
		([2080, 685], [183.0, 18.0, 24.5]),
		([2178, 582], [8.5, 17.0, 222.375]),
		([2135, 568], [183.0, 18.0, 24.0625]),
		([2208, 632], [6.0, 14.0, 222.0]),
	]);
}

/// Decides "IntersectOperation, RenderFidelity Precise". About Enum.RenderFidelity.Precise as PartOperation.RenderFidelity.
/// Points: the cube's top, middle; the cube's top, right; the cube's front, upper; the cube's front, left; the cube's front,
/// lower. Recording: 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's default sky from an install.
#[test]
fn unions_intersectoperation_renderfidelity_precise() {
	UNIONS.shows(&[
		([530, 812], [233.0, 62.6875, 68.0625]),
		([580, 822], [232.9375, 61.0, 66.5]),
		([529, 926], [183.0, 19.3125, 27.0625]),
		([467, 967], [183.0, 19.8125, 27.75]),
		([590, 1023], [183.0, 19.5, 27.875]),
	]);
}

/// Decides "NegateOperation in edit mode". Points: the origin, back left; the origin, back right; the origin, front left; the
/// origin, front right; the floor of its cell. Recording: 3d-surface/audit-unions/2026-12-18-180603-99eb75. Needs Roblox's
/// default sky from an install.
#[test]
fn unions_negateoperation_in_edit_mode() {
	UNIONS.shows(&[
		([1377, 770], [45.0, 72.3125, 108.0]),
		([1503, 770], [45.0, 72.3125, 108.0]),
		([1376, 802], [45.0, 72.0, 108.0]),
		([1504, 802], [45.0, 72.0, 108.0]),
		([1157, 992], [114.0, 130.5, 158.0]),
	]);
}

static MESH_CSG_UVS: Shot = Shot::installed("audit-mesh-csg-uvs", [0.0, 12.0, 22.0], [0.0, 2.5, 0.0], 50.0);

/// Decides "A mesh cube minus a block". About a MeshPart that GeometryService made from a textured mesh and a part, whose page
/// (parts/solid-modeling) says "The UVs of the main part's mesh are used. Since Roblox does not currently have multi-material
/// support, the UVs of faces originating from the other parts are given UVs of (0, 0). For best results, ensure pixel (0, 0)
/// of your texture has a reasonable color." Points: the step's lower top (the block's face), left; the step's lower top (the
/// block's face), right; the cube's own top, blue; the cube's own top, yellow; the cube's own front, blue; the cube's own
/// front, yellow. Recording: automation/3d-surface/audit-mesh-csg-uvs/2026-12-20-124331-21e256. Needs Roblox's default sky
/// from an install.
#[test]
fn mesh_csg_uvs_a_mesh_cube_minus_a_block() {
	MESH_CSG_UVS.shows(&[
		([1378, 814], [195.0, 166.0, 133.0]),
		([1502, 814], [195.0, 165.75, 133.0]),
		([1340, 683], [43.1875, 105.3125, 234.0]),
		([1540, 683], [222.0, 219.0, 93.0625]),
		([1332, 942], [17.0, 56.5625, 211.0]),
		([1548, 942], [166.5625, 181.5625, 42.1875]),
	]);
}

/// Decides "A mesh cube joined with a block". About a MeshPart that GeometryService made from a textured mesh and a part,
/// whose page (parts/solid-modeling) says "The UVs of the main part's mesh are used. Since Roblox does not currently have
/// multi-material support, the UVs of faces originating from the other parts are given UVs of (0, 0). For best results, ensure
/// pixel (0, 0) of your texture has a reasonable color." Points: the block's top, at (0, 0); the block's front, at (0, 0); the
/// cube's own front, blue; the cube's own front, yellow. Recording:
/// automation/3d-surface/audit-mesh-csg-uvs/2026-12-20-124331-21e256. Needs Roblox's default sky from an install.
#[test]
fn mesh_csg_uvs_a_mesh_cube_joined_with_a_block() {
	MESH_CSG_UVS.shows(&[
		([2130, 578], [196.0, 173.9375, 150.625]),
		([2148, 668], [131.0, 119.6875, 91.0]),
		([2026, 942], [20.0, 58.0625, 211.0]),
		([2242, 942], [167.0, 182.0, 43.75]),
	]);
}
