//! The sun on faces turned from it, against a recording of an unmodified Studio through its public API (studio-harness, Studio
//! 0.751.0.7511587) at graphics quality level 21. recorded_scenes.rs draws the scene.

use super::recorded_scenes::{Shot, VIEW, Verdict};

/// How far a front's mean may be from Studio's, per channel, in levels of 255.
const MATCH: f64 = 2.0;

static SUN_TURNED_FACES: Shot = Shot::installed("sun-turned-faces", [0.0, 13.0, 60.0], [0.0, 13.0, 0.0], 50.0);

/// A face turned from the sun still takes it where its normal map faces it (shadow.wgsl SUN_TURNED_FALLOFF): the fronts of ClayRoofTiles
/// blocks turned from a sun standing side-on, each the mean of a rectangle in its middle (x from, y from, x to, y to) beside Studio's.
/// Without the sun there a front is up to 8.8 of 255 too dark. The fall-off was fitted on the rows 0.2 and 4 studs thick. Recording:
/// 3d-surface/sun-turned-faces/2026-12-20-050129-b6b54b. Needs Roblox's default sky from an install.
#[test]
fn a_face_turned_from_the_sun_takes_it_where_its_normal_map_faces_it() {
	const FRONTS: [([usize; 4], [f64; 3]); 21] = [
		// 0.2 studs thick: -10 (still facing the sun), 2, 4, 8, 12, 18 and 25 degrees
		([617, 1068, 700, 1159], [81.52, 106.79, 126.32]),
		([873, 1067, 965, 1160], [72.49, 99.22, 119.88]),
		([1133, 1068, 1226, 1160], [71.46, 98.41, 119.21]),
		([1394, 1068, 1485, 1160], [69.55, 96.84, 117.81]),
		([1657, 1069, 1744, 1159], [67.91, 95.59, 116.74]),
		([1922, 1069, 2000, 1158], [66.52, 94.74, 116.08]),
		([2189, 1070, 2254, 1157], [66.17, 95.34, 116.98]),
		// 4 studs thick: -10 (still facing the sun), 2, 4, 8, 12, 18 and 25 degrees
		([734, 857, 806, 937], [81.83, 106.84, 126.36]),
		([954, 857, 1033, 937], [72.46, 99.13, 119.82]),
		([1177, 857, 1256, 937], [71.18, 98.07, 118.9]),
		([1401, 857, 1479, 937], [68.44, 95.9, 117.06]),
		([1626, 857, 1700, 936], [66.58, 94.42, 115.7]),
		([1852, 857, 1921, 936], [65.63, 93.92, 115.43]),
		([2081, 857, 2139, 936], [65.55, 94.51, 116.23]),
		// 1 stud thick: -10 (still facing the sun), 2, 4, 8, 12, 18 and 25 degrees
		([822, 699, 886, 769], [82.04, 106.93, 126.4]),
		([1015, 699, 1084, 769], [72.34, 98.98, 119.69]),
		([1210, 699, 1279, 769], [71.04, 97.91, 118.74]),
		([1406, 699, 1474, 769], [68.28, 95.71, 116.85]),
		([1603, 699, 1668, 769], [66.41, 94.25, 115.57]),
		([1801, 699, 1861, 769], [65.35, 93.58, 115.06]),
		([2000, 700, 2052, 769], [65.17, 94.03, 115.75]),
	];
	SUN_TURNED_FACES.judged(|picture| {
		let mut worst = 0.0f64;
		let mut misses = Vec::new();
		for (front, studio) in FRONTS {
			let [left, top, right, bottom] = front;
			let mut sum = [0u64; 3];
			for y in top..bottom {
				for x in left..right {
					let at = (y * VIEW.0 as usize + x) * 4;
					for (sum, &level) in sum.iter_mut().zip(&picture.rgba[at..at + 3]) {
						*sum += u64::from(level);
					}
				}
			}
			let mean = sum.map(|sum| sum as f64 / ((right - left) * (bottom - top)) as f64);
			let off = mean.iter().zip(studio).map(|(mean, studio)| (mean - studio).abs()).fold(0.0, f64::max);
			worst = worst.max(off);
			if off > MATCH {
				misses.push(format!("{front:?}: {mean:.1?}, Studio {studio:?}"));
			}
		}
		Verdict { worst: worst as f32, misses, of: FRONTS.len() }
	});
}
