//! Regression checks for textured solid modelling, outside the parity page like recorded_light_tests.
//! The recording helped choose the roughness for a mesh's own texture on SmoothPlastic. Both cases in
//! probes.json need an independent recording. Recorded by studio-automation (Studio 0.751.0.7511587,
//! graphics quality 21), automation/3d-surface/audit-mesh-csg-uvs/2026-12-20-124331-21e256.

use super::recorded_scenes::Shot;

static MESH_CSG_UVS: Shot = Shot::installed("audit-mesh-csg-uvs", [0.0, 12.0, 22.0], [0.0, 2.5, 0.0], 50.0);

/// The cut's lower top, left and right, then the cube's own top and front, blue and yellow on each.
/// Needs Roblox's default sky from an install.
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

/// The block's top and front at UV (0, 0), then the cube's own front, blue and yellow.
/// Needs Roblox's default sky from an install.
#[test]
fn mesh_csg_uvs_a_mesh_cube_joined_with_a_block() {
	MESH_CSG_UVS.shows(&[
		([2130, 578], [196.0, 173.9375, 150.625]),
		([2148, 668], [131.0, 119.6875, 91.0]),
		([2026, 942], [20.0, 58.0625, 211.0]),
		([2242, 942], [167.0, 182.0, 43.75]),
	]);
}
