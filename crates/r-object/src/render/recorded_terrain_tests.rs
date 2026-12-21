// parity-page: doc-tests area=terrain
//! Terrain against Studio 0.751.0.7511587 at quality 21, recorded with our own automation tool
//! (studio-automation). The three takes agree exactly at all five points fixed before recording.

use super::recorded_scenes::Shot;

static RED_GRASS: Shot = Shot::installed("audit-terrain-terrain-setmaterialcolor-grass-red", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain:SetMaterialColor(Grass, red)". The grass beside the pool, on top at back left,
/// back right, front left and front right, then on its front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-setmaterialcolor-grass-red/2026-12-18-160700-7cf16d.
/// Needs Roblox's default sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
#[ignore = "known failing: grass tinted red beside the pool looks pink in Studio. At all five points r-object draws too little blue. Studio measures 176 to 206 of 255."]
fn grass_with_a_red_material_color_beside_water() {
	RED_GRASS.shows(&[
		([1924, 651], [227.375, 110.6875, 200.125]),
		([2220, 668], [236.25, 129.0625, 206.0625]),
		([2146, 867], [221.0, 94.375, 175.6875]),
		([2515, 904], [222.5, 90.0625, 187.875]),
		([2713, 1342], [221.8125, 92.9375, 186.0]),
	]);
}
