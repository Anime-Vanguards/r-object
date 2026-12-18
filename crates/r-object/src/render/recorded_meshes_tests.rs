//! Meshes and unions against recordings of an unmodified Studio through its public API (studio-harness, Studio
//! 0.751.0.7511587), at graphics quality level 21: one test a recorded case, its levels the recording's own, unrounded
//! (recorded_scenes.rs draws each scene and says how a point is read). Written by a script from the recordings: change
//! r-object, not a level.

use super::recorded_scenes::Shot;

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
#[ignore = "known failing: 1 of its 4 points differ, most right: 2.8 too dark"]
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
