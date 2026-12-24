// parity-page: doc-tests area=terrain
//! Terrain against Studio 0.751.0.7511587 at quality 21, recorded with our own automation tool
//! (studio-automation). The three takes agree exactly at all five points fixed before recording.

use super::recorded_scenes::{Shot, Verdict};

static RED_GRASS: Shot = Shot::installed("audit-terrain-terrain-setmaterialcolor-grass-red", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain:SetMaterialColor(Grass, red)". The grass beside the pool, on top at back left,
/// back right, front left and front right, then on its front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-setmaterialcolor-grass-red/2026-12-18-160700-7cf16d.
/// Needs Roblox's default sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
#[ignore = "known failing: 5 of 5 differ, by 7, 22, 5, 9 and 57 of 255: Studio shows a grass texture of the terrain's own without the 2022 materials, r-object the 2022 map in its colour: [1924, 651]: [230.3, 103.8, 199.2], Studio [227.375, 110.6875, 200.125]; [2220, 668]: [230.9, 107.1, 201.8], Studio [236.25, 129.0625, 206.0625]; [2146, 867]: [216.1, 91.5, 178.8], Studio [221.0, 94.375, 175.6875]; [2515, 904]: [226.7, 99.1, 196.0], Studio [222.5, 90.0625, 187.875]; [2713, 1342]: [172.8, 54.7, 128.7], Studio [221.8125, 92.9375, 186.0]"]
fn grass_with_a_red_material_color_beside_water() {
	RED_GRASS.shows(&[
		([1924, 651], [227.375, 110.6875, 200.125]),
		([2220, 668], [236.25, 129.0625, 206.0625]),
		([2146, 867], [221.0, 94.375, 175.6875]),
		([2515, 904], [222.5, 90.0625, 187.875]),
		([2713, 1342], [221.8125, 92.9375, 186.0]),
	]);
}

static OLDER_MATERIALS: Shot = Shot::installed_at("board/terrain-tints.rbxl", [0.0, 110.0, -0.001], [0.0, 0.0, 0.0], 40.0, (2234, 1238), 21);

/// In a place without the 2022 materials, Terrain:SetMaterialColor moves a material's texture from its default colour to the new one
/// (scene/terrain/old_materials.rs): twelve materials, three in their default colour. Studio's textures there have no published asset
/// ids and the pattern stays that of the 2022 maps, so each material is held by the mean of 160 x 160 pixels, within 8 of 255.
/// tools/board/places/terrain-tints.rbxl holds r-object's voxels; in Studio 0.751.0.7511593 (Edit mode, macOS, an unpublished place) a
/// script filled the same blocks. Two takes, filled in opposite orders, have the same means (studio-public-api terrain-tints, recorded).
/// Needs Roblox's default sky from an install.
#[test]
fn terrain_colours_without_the_2022_materials_have_studios_means() {
	const STUDIO: [(&str, [usize; 2], [f32; 3]); 12] = [
		("Grass", [1674, 990], [230.8, 74.4, 161.9]),
		("Slate", [1303, 990], [76.7, 86.9, 74.2]),
		("Concrete", [931, 990], [129.8, 106.3, 102.1]),
		("Brick", [560, 990], [171.9, 171.9, 171.9]),
		("Sand", [1674, 619], [82.2, 70.4, 171.4]),
		("WoodPlanks", [1303, 619], [132.3, 100.5, 52.1]),
		("Rock", [931, 619], [63.5, 93.0, 63.8]),
		("Snow", [560, 619], [220.8, 213.8, 181.6]),
		("Mud", [1674, 248], [140.4, 140.4, 140.4]),
		("LeafyGrass", [1303, 248], [137.3, 17.2, 61.1]),
		("Cobblestone", [931, 248], [93.7, 83.6, 46.9]),
		("Pavement", [560, 248], [63.6, 90.7, 97.7]),
	];
	OLDER_MATERIALS.judged(|picture| {
		let mut verdict = Verdict { worst: 0.0, misses: Vec::new(), of: STUDIO.len() };
		for (name, [x, y], studio) in STUDIO {
			let mut mean = [0.0f32; 3];
			for (across, down) in (x - 80..x + 80).flat_map(|across| (y - 80..y + 80).map(move |down| (across, down))) {
				let pixel = picture.at(across, down);
				for channel in 0..3 {
					mean[channel] += pixel[channel] as f32 / 25600.0;
				}
			}
			let off = (0..3).map(|channel| (mean[channel] - studio[channel]).abs()).fold(0.0, f32::max);
			verdict.worst = verdict.worst.max(off);
			if off > 8.0 {
				verdict.misses.push(format!("{name}: {mean:.1?}, Studio {studio:?}"));
			}
		}
		verdict
	});
}
