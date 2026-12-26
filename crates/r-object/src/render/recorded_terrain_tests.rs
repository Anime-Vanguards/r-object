// parity-page: doc-tests area=terrain
//! Terrain against recordings of Studio 0.751.0.7511587 at graphics quality level 21, as our own automation tool recorded them
//! (studio-automation): one test a recorded case, its points chosen before the recordings. Water and grass move by themselves, so
//! their cases compare averages over 24 and 144 pictures ([`Shot::shows_on_average`], [`Shot::shows_on_long_average`]).

use super::recorded_scenes::{Shot, Verdict};

static RED_GRASS: Shot = Shot::installed("audit-terrain-terrain-setmaterialcolor-grass-red", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain:SetMaterialColor(Grass, red)". The grass beside the pool, on top at back left, back right, front left
/// and front right, then on its front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-setmaterialcolor-grass-red/2026-12-24-091035-37970e and 2026-12-24-181704-c96563
/// (studio-automation), the first read; the second is the same at all five. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ, by 4, 12, 35, 20 and 38 of 255: the grass has Studio's texture and colour there, but Studio shifts and turns it at each corner of the grid by a draw of its own, so single pixels differ: [1924, 651]: [231.5, 114.4, 201.9], Studio [228.875, 113.25, 197.9375]; [2220, 668]: [232.0, 140.0, 217.6], Studio [236.75, 128.1875, 206.5]; [2146, 867]: [233.1, 114.6, 215.6], Studio [226.125, 80.0625, 185.6875]; [2515, 904]: [231.1, 110.1, 206.5], Studio [222.125, 90.0, 186.9375]; [2713, 1342]: [191.2, 54.4, 151.9], Studio [221.3125, 92.5, 187.1875]"]
fn grass_with_a_red_material_color_beside_water() {
	RED_GRASS.shows(&[
		([1924, 651], [228.875, 113.25, 197.9375]),
		([2220, 668], [236.75, 128.1875, 206.5]),
		([2146, 867], [226.125, 80.0625, 185.6875]),
		([2515, 904], [222.125, 90.0, 186.9375]),
		([2713, 1342], [221.3125, 92.5, 187.1875]),
	]);
}

static TERRAIN_MATERIALS: Shot = Shot::installed("audit-terrain-materials", [0.0, 35.509, 42.318], [0.0, 0.0, 0.0], 50.0);

/// Decides "Terrain material Asphalt". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [922, 552]: [125.5, 146.0, 142.0], Studio [114.75, 135.0, 96.5625]; [896, 528]: [123.9, 144.3, 140.6], Studio [161.75, 183.375, 178.0625]; [955, 534]: [124.2, 144.9, 140.8], Studio [98.5, 123.5625, 84.0625]; and more"]
fn recorded_terrain_material_asphalt() {
	TERRAIN_MATERIALS.shows(&[
		([922, 552], [114.75, 135.0, 96.5625]),
		([896, 528], [161.75, 183.375, 178.0625]),
		([955, 534], [98.5, 123.5625, 84.0625]),
		([880, 569], [185.25, 204.25, 214.4375]),
		([945, 561], [110.25, 132.0, 81.1875]),
	]);
}

/// Decides "Terrain material Basalt". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1098, 556]: [51.8, 61.8, 65.4], Studio [78.875, 95.375, 60.625]; [1053, 528]: [50.1, 60.8, 64.2], Studio [104.625, 129.5, 78.375]; [1161, 540]: [55.2, 66.6, 69.9], Studio [92.75, 118.5625, 77.125]; and more"]
fn recorded_terrain_material_basalt() {
	TERRAIN_MATERIALS.shows(&[
		([1098, 556], [78.875, 95.375, 60.625]),
		([1053, 528], [104.625, 129.5, 78.375]),
		([1161, 540], [92.75, 118.5625, 77.125]),
		([1037, 567], [82.5, 105.9375, 62.25]),
		([1157, 565], [83.1875, 104.25, 67.3125]),
	]);
}

/// Decides "Terrain material Brick". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1332, 554]: [138.8, 113.6, 102.7], Studio [154.375, 127.6875, 109.9375]; [1269, 538]: [143.2, 121.2, 111.4], Studio [141.375, 114.375, 101.4375]; [1380, 538]: [139.6, 109.8, 98.9], Studio [144.625, 121.1875, 108.1875]; and more"]
fn recorded_terrain_material_brick() {
	TERRAIN_MATERIALS.shows(&[
		([1332, 554], [154.375, 127.6875, 109.9375]),
		([1269, 538], [141.375, 114.375, 101.4375]),
		([1380, 538], [144.625, 121.1875, 108.1875]),
		([1265, 567], [111.75, 117.4375, 83.5]),
		([1380, 561], [125.9375, 99.1875, 90.6875]),
	]);
}

/// Decides "Terrain material Cobblestone". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1554, 556]: [116.1, 122.7, 97.7], Studio [115.0625, 142.5625, 142.3125]; [1494, 534]: [109.9, 116.3, 90.1], Studio [138.6875, 112.5, 97.3125]; [1609, 528]: [137.5, 142.4, 109.6], Studio [134.1875, 147.8125, 151.0625]; and more"]
fn recorded_terrain_material_cobblestone() {
	TERRAIN_MATERIALS.shows(&[
		([1554, 556], [115.0625, 142.5625, 142.3125]),
		([1494, 534], [138.6875, 112.5, 97.3125]),
		([1609, 528], [134.1875, 147.8125, 151.0625]),
		([1498, 563], [125.5625, 104.4375, 88.5625]),
		([1607, 567], [81.25, 97.3125, 84.375]),
	]);
}

/// Decides "Terrain material Concrete". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1786, 550]: [136.7, 149.2, 151.9], Studio [120.8125, 137.3125, 128.5]; [1723, 536]: [142.2, 154.9, 158.0], Studio [129.3125, 141.9375, 144.875]; [1835, 530]: [136.9, 149.6, 152.6], Studio [126.0, 141.5625, 144.375]; and more"]
fn recorded_terrain_material_concrete() {
	TERRAIN_MATERIALS.shows(&[
		([1786, 550], [120.8125, 137.3125, 128.5]),
		([1723, 536], [129.3125, 141.9375, 144.875]),
		([1835, 530], [126.0, 141.5625, 144.375]),
		([1729, 565], [134.125, 148.5, 153.625]),
		([1851, 561], [130.75, 146.0625, 149.5]),
	]);
}

/// Decides "Terrain material CrackedLava". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1960, 544]: [67.9, 50.8, 55.4], Studio [124.6875, 142.8125, 144.125]; [1915, 538]: [38.3, 32.6, 40.5], Studio [126.75, 141.75, 145.9375]; [1984, 528]: [81.5, 52.1, 53.9], Studio [37.1875, 41.0625, 47.5625]; and more"]
fn recorded_terrain_material_crackedlava() {
	TERRAIN_MATERIALS.shows(&[
		([1960, 544], [124.6875, 142.8125, 144.125]),
		([1915, 538], [126.75, 141.75, 145.9375]),
		([1984, 528], [37.1875, 41.0625, 47.5625]),
		([1929, 563], [127.4375, 142.0625, 141.0]),
		([2004, 563], [190.875, 190.875, 175.6875]),
	]);
}

/// Decides "Terrain material Glacier". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [872, 658]: [175.4, 206.3, 229.5], Studio [143.3125, 169.875, 150.8125]; [863, 612]: [199.2, 220.2, 237.6], Studio [193.75, 211.1875, 221.125]; [925, 618]: [173.7, 206.9, 230.1], Studio [89.5, 116.3125, 66.3125]; and more"]
fn recorded_terrain_material_glacier() {
	TERRAIN_MATERIALS.shows(&[
		([872, 658], [143.3125, 169.875, 150.8125]),
		([863, 612], [193.75, 211.1875, 221.125]),
		([925, 618], [89.5, 116.3125, 66.3125]),
		([830, 683], [148.25, 169.5625, 173.75]),
		([902, 687], [94.0, 117.75, 68.6875]),
	]);
}

/// Decides "Terrain material Grass". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1063, 658]: [78.8, 97.9, 60.8], Studio [87.375, 101.375, 65.625]; [1015, 624]: [85.4, 105.2, 62.9], Studio [94.875, 113.6875, 71.5]; [1133, 622]: [89.7, 111.9, 66.7], Studio [78.5625, 95.5625, 61.0]; and more"]
fn recorded_terrain_material_grass() {
	TERRAIN_MATERIALS.shows(&[
		([1063, 658], [87.375, 101.375, 65.625]),
		([1015, 624], [94.875, 113.6875, 71.5]),
		([1133, 622], [78.5625, 95.5625, 61.0]),
		([1001, 691], [109.0, 129.6875, 87.75]),
		([1120, 689], [102.5625, 126.5625, 83.8125]),
	]);
}

/// Decides "Terrain material Ground". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1316, 658]: [92.8, 99.0, 72.9], Studio [81.8125, 103.5, 120.0]; [1263, 614]: [82.1, 87.6, 65.7], Studio [84.5625, 93.75, 70.0]; [1386, 612]: [88.4, 96.4, 73.8], Studio [97.8125, 105.875, 81.25]; and more"]
fn recorded_terrain_material_ground() {
	TERRAIN_MATERIALS.shows(&[
		([1316, 658], [81.8125, 103.5, 120.0]),
		([1263, 614], [84.5625, 93.75, 70.0]),
		([1386, 612], [97.8125, 105.875, 81.25]),
		([1253, 687], [79.5625, 103.4375, 121.875]),
		([1380, 685], [61.5625, 87.875, 99.5]),
	]);
}

/// Decides "Terrain material Ice". One slab of terrain of each material, seen from above. Points: middle; back left; back
/// right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and
/// 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1562, 652]: [143.5, 212.5, 232.6], Studio [148.25, 216.5625, 235.5]; [1504, 618]: [148.6, 215.6, 233.8], Studio [91.1875, 106.6875, 95.625]; [1621, 614]: [150.7, 217.1, 234.8], Studio [148.9375, 213.3125, 234.125]; and more"]
fn recorded_terrain_material_ice() {
	TERRAIN_MATERIALS.shows(&[
		([1562, 652], [148.25, 216.5625, 235.5]),
		([1504, 618], [91.1875, 106.6875, 95.625]),
		([1621, 614], [148.9375, 213.3125, 234.125]),
		([1500, 683], [82.6875, 107.75, 126.8125]),
		([1625, 693], [155.5, 178.125, 175.3125]),
	]);
}

/// Decides "Terrain material LeafyGrass". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1809, 654]: [99.9, 114.2, 67.8], Studio [161.625, 160.6875, 132.625]; [1747, 624]: [95.8, 118.3, 69.8], Studio [93.3125, 118.4375, 66.875]; [1865, 614]: [98.4, 122.3, 77.5], Studio [92.3125, 101.375, 62.875]; and more"]
fn recorded_terrain_material_leafygrass() {
	TERRAIN_MATERIALS.shows(&[
		([1809, 654], [161.625, 160.6875, 132.625]),
		([1747, 624], [93.3125, 118.4375, 66.875]),
		([1865, 614], [92.3125, 101.375, 62.875]),
		([1762, 693], [163.1875, 160.8125, 130.875]),
		([1883, 691], [158.5, 155.75, 124.8125]),
	]);
}

/// Decides "Terrain material Limestone". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [2004, 650]: [214.2, 210.2, 189.6], Studio [115.0625, 123.5, 75.25]; [1959, 622]: [214.3, 210.4, 189.2], Studio [120.625, 102.1875, 61.0625]; [2017, 616]: [216.1, 212.2, 192.2], Studio [157.5, 155.4375, 122.375]; and more"]
fn recorded_terrain_material_limestone() {
	TERRAIN_MATERIALS.shows(&[
		([2004, 650], [115.0625, 123.5, 75.25]),
		([1959, 622], [120.625, 102.1875, 61.0625]),
		([2017, 616], [157.5, 155.4375, 122.375]),
		([1978, 687], [159.625, 155.8125, 124.1875]),
		([2058, 695], [132.0, 104.6875, 85.125]),
	]);
}

/// Decides "Terrain material Mud". One slab of terrain of each material, seen from above. Points: middle; back left; back
/// right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and
/// 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [813, 817]: [103.9, 106.6, 100.4], Studio [108.375, 134.9375, 136.875]; [794, 774]: [84.1, 88.1, 81.9], Studio [86.9375, 91.625, 86.125]; [869, 766]: [106.5, 109.5, 103.4], Studio [92.625, 100.3125, 95.8125]; and more"]
fn recorded_terrain_material_mud() {
	TERRAIN_MATERIALS.shows(&[
		([813, 817], [108.375, 134.9375, 136.875]),
		([794, 774], [86.9375, 91.625, 86.125]),
		([869, 766], [92.625, 100.3125, 95.8125]),
		([752, 858], [109.9375, 133.4375, 132.3125]),
		([831, 864], [108.5, 139.0, 144.0]),
	]);
}

/// Decides "Terrain material Pavement". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1030, 817]: [113.4, 134.1, 127.1], Studio [105.8125, 134.3125, 147.5]; [969, 774]: [99.5, 117.8, 113.9], Studio [110.1875, 130.9375, 124.375]; [1109, 774]: [123.0, 142.9, 137.8], Studio [89.6875, 113.9375, 126.375]; and more"]
fn recorded_terrain_material_pavement() {
	TERRAIN_MATERIALS.shows(&[
		([1030, 817], [105.8125, 134.3125, 147.5]),
		([969, 774], [110.1875, 130.9375, 124.375]),
		([1109, 774], [89.6875, 113.9375, 126.375]),
		([945, 862], [193.375, 209.625, 228.875]),
		([1076, 864], [180.625, 195.5625, 212.3125]),
	]);
}

/// Decides "Terrain material Rock". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1307, 817]: [69.2, 91.8, 109.8], Studio [49.375, 73.1875, 98.125]; [1240, 772]: [87.1, 111.2, 129.1], Studio [53.8125, 81.0625, 103.3125]; [1367, 772]: [57.2, 75.4, 89.3], Studio [73.625, 96.75, 113.4375]; and more"]
fn recorded_terrain_material_rock() {
	TERRAIN_MATERIALS.shows(&[
		([1307, 817], [49.375, 73.1875, 98.125]),
		([1240, 772], [53.8125, 81.0625, 103.3125]),
		([1367, 772], [73.625, 96.75, 113.4375]),
		([1221, 860], [154.8125, 145.625, 114.1875]),
		([1368, 852], [38.8125, 61.875, 79.3125]),
	]);
}

/// Decides "Terrain material Salt". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 4 of 5 differ: [1513, 760]: [203.5, 214.3, 221.9], Studio [58.8125, 83.5625, 103.9375]; [1647, 762]: [200.5, 211.9, 220.0], Studio [182.6875, 185.5625, 174.0]; [1504, 827]: [200.1, 212.1, 220.4], Studio [45.4375, 62.9375, 82.1875]; and more"]
fn recorded_terrain_material_salt() {
	TERRAIN_MATERIALS.shows(&[
		([1575, 801], [197.75, 209.9375, 218.6875]),
		([1513, 760], [58.8125, 83.5625, 103.9375]),
		([1647, 762], [182.6875, 185.5625, 174.0]),
		([1504, 827], [45.4375, 62.9375, 82.1875]),
		([1655, 827], [175.875, 192.75, 197.25]),
	]);
}

/// Decides "Terrain material Sand". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1846, 797]: [163.9, 162.3, 133.6], Studio [152.25, 152.9375, 125.1875]; [1769, 754]: [168.9, 167.6, 140.4], Studio [157.1875, 154.3125, 123.0]; [1911, 756]: [166.6, 164.4, 136.3], Studio [166.0625, 165.6875, 139.125]; and more"]
fn recorded_terrain_material_sand() {
	TERRAIN_MATERIALS.shows(&[
		([1846, 797], [152.25, 152.9375, 125.1875]),
		([1769, 754], [157.1875, 154.3125, 123.0]),
		([1911, 756], [166.0625, 165.6875, 139.125]),
		([1794, 833], [133.5625, 135.0625, 105.3125]),
		([1926, 837], [133.1875, 136.5, 108.8125]),
	]);
}

/// Decides "Terrain material Sandstone". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [2064, 799]: [141.6, 108.0, 92.6], Studio [145.125, 143.6875, 113.625]; [2007, 766]: [141.4, 104.9, 90.0], Studio [151.875, 150.0, 119.625]; [2091, 760]: [148.0, 112.5, 96.1], Studio [130.8125, 116.4375, 95.5]; and more"]
fn recorded_terrain_material_sandstone() {
	TERRAIN_MATERIALS.shows(&[
		([2064, 799], [145.125, 143.6875, 113.625]),
		([2007, 766], [151.875, 150.0, 119.625]),
		([2091, 760], [130.8125, 116.4375, 95.5]),
		([2042, 825], [135.1875, 131.8125, 105.25]),
		([2123, 831], [125.125, 118.3125, 99.25]),
	]);
}

/// Decides "Terrain material Slate". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [740, 968]: [113.3, 135.9, 136.1], Studio [109.6875, 132.6875, 132.0625]; [708, 930]: [105.4, 128.1, 129.1], Studio [107.25, 130.25, 128.8125]; [789, 942]: [113.8, 135.8, 136.6], Studio [102.0, 126.9375, 128.125]; and more"]
fn recorded_terrain_material_slate() {
	TERRAIN_MATERIALS.shows(&[
		([740, 968], [109.6875, 132.6875, 132.0625]),
		([708, 930], [107.25, 130.25, 128.8125]),
		([789, 942], [102.0, 126.9375, 128.125]),
		([682, 999], [112.625, 134.3125, 134.25]),
		([772, 997], [98.0625, 118.0625, 122.0]),
	]);
}

/// Decides "Terrain material Snow". One slab of terrain of each material, seen from above. Points: middle; back left;
/// back right; front left; front right. Recording: automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6
/// and 2026-12-24-181727-e7f8b0 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [976, 970]: [198.5, 212.5, 230.2], Studio [195.875, 211.75, 230.375]; [915, 934]: [195.5, 210.6, 229.1], Studio [199.1875, 212.3125, 229.5]; [1059, 930]: [202.0, 214.8, 231.1], Studio [154.125, 160.125, 164.5]; and more"]
fn recorded_terrain_material_snow() {
	TERRAIN_MATERIALS.shows(&[
		([976, 970], [195.875, 211.75, 230.375]),
		([915, 934], [199.1875, 212.3125, 229.5]),
		([1059, 930], [154.125, 160.125, 164.5]),
		([890, 991], [184.125, 200.125, 220.875]),
		([1049, 993], [154.75, 156.0625, 146.25]),
	]);
}

/// Decides "Terrain material WoodPlanks". One slab of terrain of each material, seen from above. Points: middle; back
/// left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-24-091023-4714d6 and 2026-12-24-181727-e7f8b0 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 4 of 5 differ: [1208, 942]: [172.8, 156.8, 114.2], Studio [138.6875, 123.875, 89.125]; [1361, 934]: [139.9, 120.9, 80.4], Studio [146.5, 134.8125, 100.625]; [1201, 995]: [169.3, 157.3, 119.0], Studio [169.625, 152.3125, 117.125]; and more"]
fn recorded_terrain_material_woodplanks() {
	TERRAIN_MATERIALS.shows(&[
		([1285, 972], [151.25, 140.25, 102.875]),
		([1208, 942], [138.6875, 123.875, 89.125]),
		([1361, 934], [146.5, 134.8125, 100.625]),
		([1201, 995], [169.625, 152.3125, 117.125]),
		([1366, 993], [136.3125, 125.875, 90.0]),
	]);
}

/// Decides "Terrain material Water". One slab of terrain of each material, seen from above. The four quarters of the
/// slab's top: back left; back right; front left; front right. Recording:
/// automation/3d-draw/audit-terrain-materials/2026-12-26-062616-bac2fa and 2026-12-26-095416-aafc69
/// (studio-automation), the mean of both, each of 192 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 4 of 4 differ: [[1545, 981], [1595, 1014]]: [45.6, 123.1, 158.9], Studio [47.596, 122.023, 156.771]; [[1595, 981], [1646, 1014]]: [50.0, 125.3, 160.9], Studio [45.096, 120.183, 156.144]; [[1545, 1014], [1595, 1048]]: [57.6, 129.3, 163.8], Studio [54.096, 122.957, 157.656]; and more"]
fn recorded_terrain_material_water() {
	TERRAIN_MATERIALS.shows_areas_on_average(192, &[
		([[1545, 981], [1595, 1014]], [47.596, 122.023, 156.771]),
		([[1595, 981], [1646, 1014]], [45.096, 120.183, 156.144]),
		([[1545, 1014], [1595, 1048]], [54.096, 122.957, 157.656]),
		([[1595, 1014], [1646, 1048]], [53.811, 124.947, 160.203]),
	]);
}

static TERRAIN_TERRAIN_WATERCOLOR_RED: Shot = Shot::installed("audit-terrain-terrain-watercolor-red", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterColor red". The pool of water on grass, a pillar standing in it. Areas of 100 x 100 pixels,
/// the pillar's of 200 x 160: the water, back left; the water, back right; the water, front left; the water, front
/// right; the pillar under the water; the pool's front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-watercolor-red/2026-12-26-061549-3b9f89 and 2026-12-26-101127-ecb83c
/// (studio-automation), the mean of both, each of 192 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [[802, 605], [902, 705]]: [210.0, 139.7, 156.0], Studio [206.784, 145.12, 158.446]; [[1434, 597], [1534, 697]]: [211.0, 130.7, 150.0], Studio [205.072, 140.862, 152.47]; [[652, 854], [752, 954]]: [213.5, 121.4, 140.7], Studio [215.242, 125.753, 142.007]; and more"]
fn recorded_terrain_watercolor_red() {
	TERRAIN_TERRAIN_WATERCOLOR_RED.shows_areas_on_average(192, &[
		([[802, 605], [902, 705]], [206.784, 145.120, 158.446]),
		([[1434, 597], [1534, 697]], [205.072, 140.862, 152.470]),
		([[652, 854], [752, 954]], [215.242, 125.753, 142.007]),
		([[1384, 858], [1484, 958]], [214.653, 120.594, 139.040]),
		([[1015, 779], [1215, 939]], [215.251, 129.721, 114.519]),
		([[902, 1219], [1002, 1319]], [214.952, 110.637, 131.056]),
	]);
}

static TERRAIN_TERRAIN_WATERREFLECTANCE_0: Shot = Shot::installed("audit-terrain-terrain-waterreflectance-0", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterReflectance 0". The pool of water on grass, a pillar standing in it. Areas of 100 x 100
/// pixels, the pillar's of 200 x 160: the water, back left; the water, back right; the water, front left; the water,
/// front right; the pillar under the water; the pool's front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-waterreflectance-0/2026-12-26-062141-5d80ff and 2026-12-26-100522-d819ed
/// (studio-automation), the mean of both, each of 192 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [[804, 607], [904, 707]]: [78.5, 128.1, 133.7], Studio [81.979, 130.114, 134.43]; [[1436, 597], [1536, 697]]: [76.3, 126.6, 132.2], Studio [87.567, 131.886, 133.387]; [[654, 850], [754, 950]]: [79.4, 128.2, 133.4], Studio [85.815, 132.325, 136.222]; and more"]
fn recorded_terrain_waterreflectance_0() {
	TERRAIN_TERRAIN_WATERREFLECTANCE_0.shows_areas_on_average(192, &[
		([[804, 607], [904, 707]], [81.979, 130.114, 134.430]),
		([[1436, 597], [1536, 697]], [87.567, 131.886, 133.387]),
		([[654, 850], [754, 950]], [85.815, 132.325, 136.222]),
		([[1380, 852], [1480, 952]], [81.335, 129.367, 133.332]),
		([[1017, 779], [1217, 939]], [75.964, 132.531, 125.394]),
		([[904, 1207], [1004, 1307]], [78.715, 128.788, 132.709]),
	]);
}

static TERRAIN_TERRAIN_WATERREFLECTANCE_1: Shot = Shot::installed("audit-terrain-terrain-waterreflectance-1", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterReflectance 1". The pool of water on grass, a pillar standing in it. Areas of 100 x 100
/// pixels, the pillar's of 200 x 160: the water, back left; the water, back right; the water, front left; the water,
/// front right; the pillar under the water; the pool's front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-waterreflectance-1/2026-12-26-114922-0f97f2 and 2026-12-26-162138-2b0d48
/// (studio-automation), the mean of both, each of 192 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [[802, 605], [902, 705]]: [94.2, 158.7, 176.6], Studio [101.486, 162.369, 177.34]; [[1434, 597], [1534, 697]]: [83.7, 152.8, 173.3], Studio [103.009, 158.663, 171.71]; [[652, 854], [752, 954]]: [83.4, 146.9, 167.9], Studio [90.23, 150.581, 169.121]; and more"]
fn recorded_terrain_waterreflectance_1() {
	TERRAIN_TERRAIN_WATERREFLECTANCE_1.shows_areas_on_average(192, &[
		([[802, 605], [902, 705]], [101.486, 162.369, 177.340]),
		([[1434, 597], [1534, 697]], [103.009, 158.663, 171.710]),
		([[652, 854], [752, 954]], [90.230, 150.581, 169.121]),
		([[1384, 858], [1484, 958]], [85.572, 146.883, 167.158]),
		([[1015, 779], [1215, 939]], [90.932, 153.674, 151.524]),
		([[902, 1219], [1002, 1319]], [80.690, 140.403, 162.476]),
	]);
}

static TERRAIN_TERRAIN_WATERTRANSPARENCY_0: Shot = Shot::installed("audit-terrain-terrain-watertransparency-0", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterTransparency 0". The pool of water on grass, a pillar standing in it. Points: the water, back
/// left; the water, back right; the water, front left; the water, front right; the pillar under the water; the pool's
/// front side. Recording: automation/3d-draw/audit-terrain-terrain-watertransparency-0/2026-12-24-091310-b1b979 and
/// 2026-12-24-181243-e489d0 (studio-automation), the mean of both, each of 24 pictures 0.75 seconds apart. Needs Roblox's
/// default sky from an install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [838, 653]: [143.3, 216.7, 236.4], Studio [58.371, 153.333, 178.605]; [1490, 661]: [117.7, 211.8, 236.0], Studio [45.836, 142.371, 170.895]; [694, 914]: [123.0, 207.2, 235.0], Studio [39.197, 136.65, 166.546]; and more"]
fn recorded_terrain_watertransparency_0() {
	TERRAIN_TERRAIN_WATERTRANSPARENCY_0.shows_on_average(&[
		([838, 653], [58.371, 153.333, 178.605]),
		([1490, 661], [45.836, 142.371, 170.895]),
		([694, 914], [39.197, 136.65, 166.546]),
		([1440, 906], [39.617, 136.201, 166.484]),
		([1117, 859], [59.051, 144.967, 145.875]),
		([944, 1277], [31.896, 129.388, 163.268]),
	]);
}

static TERRAIN_TERRAIN_WATERTRANSPARENCY_1: Shot = Shot::installed("audit-terrain-terrain-watertransparency-1", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterTransparency 1". The pool of water on grass, a pillar standing in it. Areas of 100 x 100
/// pixels, the pillar's of 200 x 160: the water, back left; the water, back right; the water, front left; the water,
/// front right; the pillar under the water; the pool's front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-watertransparency-1/2026-12-26-115656-471dc8 and 2026-12-26-161742-d2c0c2
/// (studio-automation), the mean of both, each of 192 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [[808, 603], [908, 703]]: [150.0, 176.1, 179.3], Studio [152.816, 177.892, 178.707]; [[1452, 611], [1552, 711]]: [145.7, 170.6, 173.6], Studio [150.708, 174.041, 175.682]; [[650, 850], [750, 950]]: [149.5, 169.2, 171.0], Studio [154.537, 172.219, 171.741]; and more"]
fn recorded_terrain_watertransparency_1() {
	TERRAIN_TERRAIN_WATERTRANSPARENCY_1.shows_areas_on_average(192, &[
		([[808, 603], [908, 703]], [152.816, 177.892, 178.707]),
		([[1452, 611], [1552, 711]], [150.708, 174.041, 175.682]),
		([[650, 850], [750, 950]], [154.537, 172.219, 171.741]),
		([[1380, 852], [1480, 952]], [150.506, 167.995, 168.279]),
		([[1017, 779], [1217, 939]], [146.569, 172.906, 138.312]),
		([[898, 1213], [998, 1313]], [147.289, 161.474, 161.810]),
	]);
}

static TERRAIN_TERRAIN_WATERWAVESIZE_0: Shot = Shot::installed("audit-terrain-terrain-waterwavesize-0", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterWaveSize 0". The pool of water on grass, a pillar standing in it. Points: the water, back left;
/// the water, back right; the water, front left; the water, front right; the pillar under the water; the pool's front
/// side. Recording: automation/3d-draw/audit-terrain-terrain-waterwavesize-0/2026-12-24-091446-fb2a08 and
/// 2026-12-24-181034-133230 (studio-automation), the mean of both, each of 24 pictures 0.75 seconds apart. Needs Roblox's
/// default sky from an install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [856, 653]: [153.8, 206.3, 222.2], Studio [95.59, 160.962, 178.54]; [1486, 647]: [130.4, 200.5, 221.4], Studio [89.74, 153.634, 172.956]; [700, 904]: [138.3, 197.8, 220.8], Studio [89.447, 150.895, 169.056]; and more"]
fn recorded_terrain_waterwavesize_0() {
	TERRAIN_TERRAIN_WATERWAVESIZE_0.shows_on_average(&[
		([856, 653], [95.59, 160.962, 178.54]),
		([1486, 647], [89.74, 153.634, 172.956]),
		([700, 904], [89.447, 150.895, 169.056]),
		([1440, 912], [84.401, 147.203, 166.978]),
		([1119, 861], [90.167, 157.419, 153.108]),
		([952, 1269], [79.469, 139.418, 161.868]),
	]);
}

static TERRAIN_TERRAIN_WATERWAVESIZE_1: Shot = Shot::installed("audit-terrain-terrain-waterwavesize-1", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.WaterWaveSize 1". The pool of water on grass, a pillar standing in it. Areas of 100 x 100 pixels,
/// the pillar's of 200 x 160: the water, back left; the water, back right; the water, front left; the water, front
/// right; the pillar under the water; the pool's front side. Recording:
/// automation/3d-draw/audit-terrain-terrain-waterwavesize-1/2026-12-26-120925-7c03c1 and 2026-12-26-154803-c2a7c8
/// (studio-automation), the mean of both, each of 384 pictures 37 frames apart. Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 6 of 6 differ: [[800, 603], [900, 703]]: [94.0, 159.0, 177.0], Studio [108.683, 161.912, 171.779]; [[1452, 611], [1552, 711]]: [87.5, 153.1, 172.9], Studio [99.96, 156.174, 169.527]; [[650, 848], [750, 948]]: [84.7, 147.8, 168.0], Studio [90.817, 150.783, 169.161]; and more"]
fn recorded_terrain_waterwavesize_1() {
	TERRAIN_TERRAIN_WATERWAVESIZE_1.shows_areas_on_average(384, &[
		([[800, 603], [900, 703]], [108.683, 161.912, 171.779]),
		([[1452, 611], [1552, 711]], [99.960, 156.174, 169.527]),
		([[650, 848], [750, 948]], [90.817, 150.783, 169.161]),
		([[1390, 862], [1490, 962]], [85.360, 146.168, 166.696]),
		([[1013, 769], [1213, 929]], [93.567, 155.081, 149.117]),
		([[902, 1219], [1002, 1319]], [84.545, 142.340, 162.776]),
	]);
}

static OLDER_MATERIALS: Shot = Shot::installed_at("board/terrain-tints.rbxl", [0.0, 110.0, -0.001], [0.0, 0.0, 0.0], 40.0, (2234, 1238), 21);

/// In a place without the 2022 materials, Terrain:SetMaterialColor moves a material's texture from its default colour to the new one
/// (scene/terrain/old_materials.rs): twelve materials, three in their default colour. Studio shifts the textures at each corner of
/// the grid by a draw of its own, so each material is held by the mean of 160 x 160 pixels, within 8 of 255.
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

static TERRAIN_TERRAIN_DECORATION_TRUE_GRASSLENGTH_0_1: Shot = Shot::installed("audit-terrain-terrain-decoration-true-grasslength-0-1", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.Decoration true, GrassLength 0.1". Grass beside the pool of water, with Terrain.Decoration on.
/// Points: the grass, back left; the grass, back right; the grass, front left; the grass, front right; the grass's front
/// side. Recording: automation/3d-draw/audit-terrain-terrain-decoration-true-grasslength-0-1/2026-12-24-204926-d0eb0d and
/// 2026-12-25-023217-aa8ddf (studio-automation), the mean of both, each of 144 pictures 0.75 seconds apart. Needs
/// Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 4 of 5 differ: [1934, 653]: [95.8, 116.4, 76.0], Studio [75.902, 95.276, 55.395]; [2243, 647]: [81.6, 106.8, 67.2], Studio [75.53, 97.818, 42.951]; [2215, 857]: [86.6, 107.8, 67.2], Studio [63.382, 82.206, 34.603]; and more"]
fn recorded_terrain_decoration_true_grasslength_0_1() {
	TERRAIN_TERRAIN_DECORATION_TRUE_GRASSLENGTH_0_1.shows_on_long_average(&[
		([1934, 653], [75.902, 95.276, 55.395]),
		([2243, 647], [75.53, 97.818, 42.951]),
		([2215, 857], [63.382, 82.206, 34.603]),
		([2541, 867], [76.672, 98.442, 56.626]),
		([2726, 1267], [47.0, 74.562, 44.812]),
	]);
}

static TERRAIN_TERRAIN_DECORATION_TRUE_GRASSLENGTH_1: Shot = Shot::installed("audit-terrain-terrain-decoration-true-grasslength-1", [0.0, 18.0, 40.0], [0.0, 0.0, 0.0], 60.0);

/// Decides "Terrain.Decoration true, GrassLength 1". Grass beside the pool of water, with Terrain.Decoration on. Points:
/// the grass, back left; the grass, back right; the grass, front left; the grass, front right; the grass's front side.
/// Recording: automation/3d-draw/audit-terrain-terrain-decoration-true-grasslength-1/2026-12-24-230451-18ef25 and
/// 2026-12-25-010832-ee26e9 (studio-automation), the mean of both, each of 144 pictures 0.75 seconds apart. Needs
/// Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 5 of 5 differ: [1914, 645]: [86.2, 109.5, 67.7], Studio [55.469, 79.665, 37.085]; [2239, 649]: [93.3, 118.1, 72.1], Studio [65.897, 87.406, 28.109]; [2225, 865]: [76.7, 102.6, 60.8], Studio [59.158, 78.127, 24.952]; and more"]
fn recorded_terrain_decoration_true_grasslength_1() {
	TERRAIN_TERRAIN_DECORATION_TRUE_GRASSLENGTH_1.shows_on_long_average(&[
		([1914, 645], [55.469, 79.665, 37.085]),
		([2239, 649], [65.897, 87.406, 28.109]),
		([2225, 865], [59.158, 78.127, 24.952]),
		([2541, 867], [56.066, 74.97, 25.243]),
		([2726, 1267], [45.423, 73.087, 44.137]),
	]);
}
