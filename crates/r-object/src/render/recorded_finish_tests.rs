// parity-page: doc-tests area=materials
//! Reflectance and Transparency against recordings of Studio 0.751.0.7511587 at graphics quality level 21, as our own automation tool
//! recorded them (studio-automation): one test a recorded case, its levels the recording's own, unrounded (recorded_scenes.rs draws
//! each scene and says how a point is read). The points were chosen on r-object's own pictures before the recordings. Written by a
//! script from the recordings: change r-object, not a level.

use super::recorded_scenes::Shot;

static REFLECTANCE: Shot = Shot::installed("audit-reflectance", [0.0, 39.948, 47.608], [0.0, 0.0, 0.0], 50.0);

/// Decides "BasePart.Reflectance 0 on Plastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_on_plastic() {
	REFLECTANCE.shows(&[
		([1228, 541], [113.0, 147.8125, 172.5625]),
		([1198, 535], [157.3125, 178.625, 194.9375]),
		([1250, 541], [115.5625, 151.5, 175.4375]),
		([1220, 513], [173.0625, 188.3125, 202.6875]),
		([1222, 552], [113.3125, 148.25, 172.625]),
	]);
}

/// Decides "BasePart.Reflectance 0.25 on Plastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_25_on_plastic() {
	REFLECTANCE.shows(&[
		([1372, 541], [103.375, 150.625, 185.1875]),
		([1338, 541], [144.6875, 182.8125, 203.5]),
		([1398, 533], [104.1875, 156.4375, 189.4375]),
		([1366, 515], [157.375, 181.8125, 205.1875]),
		([1366, 556], [117.0, 162.5625, 187.5625]),
	]);
}

/// Decides "BasePart.Reflectance 0.5 on Plastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_5_on_plastic() {
	REFLECTANCE.shows(&[
		([1512, 537], [102.3125, 152.8125, 195.125]),
		([1490, 539], [128.1875, 182.75, 212.125]),
		([1538, 535], [90.8125, 158.3125, 198.875]),
		([1514, 515], [138.5, 175.4375, 207.5625]),
		([1510, 556], [116.75, 172.625, 199.0625]),
	]);
}

/// Decides "BasePart.Reflectance 1 on Plastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 5 differ: [1632, 539]: [96.6, 196.2, 226.9], Studio [93.9375, 195.0625, 227.0]"]
fn recorded_basepart_reflectance_1_on_plastic() {
	REFLECTANCE.shows(&[
		([1656, 535], [63.5, 145.6875, 206.5]),
		([1632, 539], [93.9375, 195.0625, 227.0]),
		([1680, 535], [55.0625, 158.25, 211.6875]),
		([1660, 513], [92.25, 168.0, 216.5625]),
		([1656, 556], [119.125, 189.125, 214.75]),
	]);
}

/// Decides "BasePart.Reflectance 0 on SmoothPlastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_on_smoothplastic() {
	REFLECTANCE.shows(&[
		([1213, 621], [119.0, 152.4375, 176.4375]),
		([1177, 613], [165.125, 184.5, 199.625]),
		([1241, 619], [115.5625, 151.8125, 175.6875]),
		([1211, 588], [173.0, 188.0, 202.6875]),
		([1205, 640], [114.0625, 149.25, 173.0]),
	]);
}

/// Decides "BasePart.Reflectance 0.25 on SmoothPlastic". About BasePart.Reflectance. One block of a grid, six materials
/// by Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_25_on_smoothplastic() {
	REFLECTANCE.shows(&[
		([1367, 621], [110.1875, 154.625, 188.5625]),
		([1333, 619], [146.6875, 185.0, 207.1875]),
		([1389, 613], [102.0, 152.1875, 187.25]),
		([1365, 592], [156.75, 181.8125, 205.75]),
		([1359, 638], [115.75, 162.0625, 187.375]),
	]);
}

/// Decides "BasePart.Reflectance 0.5 on SmoothPlastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_0_5_on_smoothplastic() {
	REFLECTANCE.shows(&[
		([1517, 619], [104.0, 155.125, 197.5625]),
		([1489, 619], [133.4375, 189.25, 215.75]),
		([1545, 613], [90.875, 156.5625, 198.25]),
		([1521, 596], [135.1875, 172.8125, 205.75]),
		([1515, 638], [116.4375, 171.9375, 198.125]),
	]);
}

/// Decides "BasePart.Reflectance 1 on SmoothPlastic". About BasePart.Reflectance. One block of a grid, six materials by
/// Reflectance 0, 0.25, 0.5 and 1, under Roblox's default sky. Points: middle; left; right; upper; lower. Recording:
/// automation/3d-surface/audit-reflectance/2026-12-24-090959-2eca62 and 2026-12-24-181804-f4c782 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_reflectance_1_on_smoothplastic() {
	REFLECTANCE.shows(&[
		([1671, 615], [64.8125, 145.5, 206.9375]),
		([1645, 619], [93.375, 195.9375, 227.6875]),
		([1699, 613], [60.25, 161.5625, 213.125]),
		([1675, 596], [84.6875, 161.1875, 212.5]),
		([1671, 638], [117.9375, 188.0, 213.75]),
	]);
}

static TRANSPARENCY: Shot = Shot::installed("audit-transparency", [0.0, 26.632, 31.739], [0.0, 0.0, 0.0], 50.0);

/// Decides "BasePart.Transparency 0 on Plastic". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_on_plastic() {
	TRANSPARENCY.shows(&[
		([993, 554], [42.625, 150.0625, 225.25]),
		([941, 514], [43.6875, 151.6875, 226.0]),
		([1032, 516], [43.625, 151.6875, 226.0]),
		([956, 578], [42.0, 148.0625, 224.0]),
		([1044, 578], [42.0, 148.8125, 224.8125]),
	]);
}

/// Decides "BasePart.Transparency 0.25 on Plastic". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_25_on_plastic() {
	TRANSPARENCY.shows(&[
		([1221, 554], [58.0, 145.0, 215.0]),
		([1172, 508], [58.0, 145.0, 215.0]),
		([1259, 514], [44.5, 134.625, 211.0]),
		([1176, 582], [58.5, 145.5, 215.0]),
		([1264, 582], [58.0, 145.0, 215.0]),
	]);
}

/// Decides "BasePart.Transparency 0.5 on Plastic". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_5_on_plastic() {
	TRANSPARENCY.shows(&[
		([1436, 556], [73.0625, 137.6875, 200.0]),
		([1395, 512], [45.0, 116.0625, 188.0]),
		([1485, 520], [45.0, 115.75, 188.0]),
		([1396, 582], [73.5625, 137.875, 200.0]),
		([1484, 582], [72.6875, 137.5625, 200.0]),
	]);
}

/// Decides "BasePart.Transparency 0.75 on Plastic". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_75_on_plastic() {
	TRANSPARENCY.shows(&[
		([1667, 546], [45.75, 96.75, 155.375]),
		([1621, 514], [46.0, 96.9375, 155.625]),
		([1718, 508], [46.125, 97.0, 155.875]),
		([1618, 578], [87.1875, 130.0, 179.0625]),
		([1704, 582], [86.625, 130.0, 179.0]),
	]);
}

/// Decides "BasePart.Transparency 0.98 on Plastic". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_98_on_plastic() {
	TRANSPARENCY.shows(&[
		([1881, 546], [47.0, 77.5, 115.1875]),
		([1848, 512], [98.5, 121.5625, 154.4375]),
		([1939, 518], [47.0, 78.0, 116.125]),
		([1836, 584], [100.0, 122.0, 155.0]),
		([1924, 582], [99.5625, 122.0, 155.0]),
	]);
}

/// Decides "BasePart.Transparency 0 on Neon". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_on_neon() {
	TRANSPARENCY.shows(&[
		([884, 843], [166.0, 255.0, 255.0]),
		([820, 800], [164.6875, 255.0, 255.0]),
		([928, 804], [165.6875, 255.0, 255.0]),
		([839, 879], [163.8125, 255.0, 255.0]),
		([953, 877], [164.0, 255.0, 255.0]),
	]);
}

/// Decides "BasePart.Transparency 0.25 on Neon". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_25_on_neon() {
	TRANSPARENCY.shows(&[
		([1162, 843], [144.9375, 251.0, 255.0]),
		([1100, 810], [142.625, 251.0, 255.0]),
		([1213, 810], [141.75, 251.0, 255.0]),
		([1112, 875], [142.3125, 251.0, 255.0]),
		([1216, 875], [140.875, 251.0, 255.0]),
	]);
}

/// Decides "BasePart.Transparency 0.5 on Neon". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_5_on_neon() {
	TRANSPARENCY.shows(&[
		([1440, 843], [94.375, 219.0, 241.0]),
		([1385, 808], [94.5625, 219.0, 241.0]),
		([1497, 810], [93.0625, 218.9375, 241.0]),
		([1385, 875], [94.125, 219.0, 241.0]),
		([1495, 875], [93.3125, 218.8125, 241.0]),
	]);
}

/// Decides "BasePart.Transparency 0.75 on Neon". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_75_on_neon() {
	TRANSPARENCY.shows(&[
		([1718, 843], [97.0, 183.0, 216.0]),
		([1667, 804], [97.25, 183.0, 216.0]),
		([1780, 804], [97.0, 183.0, 216.0]),
		([1658, 881], [97.625, 183.0, 216.0]),
		([1768, 881], [97.0, 183.0, 216.0]),
	]);
}

/// Decides "BasePart.Transparency 0.98 on Neon". About BasePart.Transparency. One block of a grid, four materials by five
/// transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn recorded_basepart_transparency_0_98_on_neon() {
	TRANSPARENCY.shows(&[
		([1996, 843], [99.6875, 125.5, 157.75]),
		([1950, 804], [100.0, 125.875, 158.0]),
		([2064, 804], [99.625, 125.625, 158.0]),
		([1931, 881], [100.125, 125.5, 157.6875]),
		([2041, 881], [99.6875, 125.25, 157.5]),
	]);
}

/// Decides "BasePart.Transparency 0 on ForceField". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 5 differ: [751, 1088]: [70.0, 163.2, 221.2], Studio [120.9375, 139.625, 166.4375]; [877, 1088]: [68.3, 162.2, 221.0], Studio [91.25, 114.5625, 146.6875]; matches without the rule that a ForceField's far face wins over a floor in its plane"]
fn recorded_basepart_transparency_0_on_forcefield() {
	TRANSPARENCY.shows(&[
		([806, 1052], [128.1875, 149.875, 177.0625]),
		([727, 1012], [130.125, 151.0, 178.4375]),
		([857, 1012], [124.0, 145.8125, 175.0]),
		([751, 1088], [120.9375, 139.625, 166.4375]),
		([877, 1088], [91.25, 114.5625, 146.6875]),
	]);
}

/// Decides "BasePart.Transparency 0.25 on ForceField". About BasePart.Transparency. One block of a grid, four materials
/// by five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 5 differ: [1074, 1090]: [65.6, 145.9, 206.9], Studio [61.1875, 88.125, 124.625]; [1192, 1090]: [64.8, 145.6, 206.8], Studio [60.0, 87.0, 123.9375]; matches without the rule that a ForceField's far face wins over a floor in its plane"]
fn recorded_basepart_transparency_0_25_on_forcefield() {
	TRANSPARENCY.shows(&[
		([1121, 1054], [114.0, 136.0, 166.0625]),
		([1051, 1012], [115.0, 137.0, 167.125]),
		([1179, 1012], [110.5625, 133.0, 165.0]),
		([1074, 1090], [61.1875, 88.125, 124.625]),
		([1192, 1090], [60.0, 87.0, 123.9375]),
	]);
}

/// Decides "BasePart.Transparency 0.5 on ForceField". About BasePart.Transparency. One block of a grid, four materials by
/// five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 5 differ: [1380, 1090]: [62.5, 126.6, 185.7], Studio [58.6875, 84.8125, 121.25]; [1508, 1090]: [62.8, 126.8, 185.9], Studio [59.4375, 85.4375, 121.9375]; matches without the rule that a ForceField's far face wins over a floor in its plane"]
fn recorded_basepart_transparency_0_5_on_forcefield() {
	TRANSPARENCY.shows(&[
		([1438, 1052], [105.75, 127.0, 158.6875]),
		([1381, 1006], [106.0, 127.375, 159.0]),
		([1511, 1010], [103.8125, 125.0, 157.625]),
		([1380, 1090], [58.6875, 84.8125, 121.25]),
		([1508, 1090], [59.4375, 85.4375, 121.9375]),
	]);
}

/// Decides "BasePart.Transparency 0.75 on ForceField". About BasePart.Transparency. One block of a grid, four materials
/// by five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 5 differ: [1688, 1090]: [94.2, 133.0, 176.8], Studio [102.875, 122.0, 153.0]; [1810, 1090]: [93.2, 132.0, 176.5], Studio [101.0, 121.0, 152.0]; matches without the rule that a ForceField's far face wins over a floor in its plane"]
fn recorded_basepart_transparency_0_75_on_forcefield() {
	TRANSPARENCY.shows(&[
		([1757, 1052], [101.0, 121.8125, 154.0]),
		([1699, 1012], [101.1875, 122.0, 154.0]),
		([1829, 1012], [100.4375, 121.0, 153.8125]),
		([1688, 1090], [102.875, 122.0, 153.0]),
		([1810, 1090], [101.0, 121.0, 152.0]),
	]);
}

/// Decides "BasePart.Transparency 0.98 on ForceField". About BasePart.Transparency. One block of a grid, four materials
/// by five transparencies, under Roblox's default sky. Points: middle; upper left; upper right; lower left; lower right.
/// Recording: automation/3d-surface/audit-transparency/2026-12-24-091011-d76ef4 and 2026-12-24-181742-6b4daf
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 5 differ: [1999, 1090]: [100.0, 120.0, 152.0], Studio [101.0, 119.0, 149.625]; [2123, 1090]: [100.0, 120.0, 152.0], Studio [100.25, 119.0, 149.125]; matches without the rule that a ForceField's far face wins over a floor in its plane"]
fn recorded_basepart_transparency_0_98_on_forcefield() {
	TRANSPARENCY.shows(&[
		([2074, 1052], [100.5, 119.0, 149.3125]),
		([2027, 1012], [100.6875, 119.0, 149.6875]),
		([2153, 1012], [100.0625, 119.0, 149.4375]),
		([1999, 1090], [101.0, 119.0, 149.625]),
		([2123, 1090], [100.25, 119.0, 149.125]),
	]);
}
