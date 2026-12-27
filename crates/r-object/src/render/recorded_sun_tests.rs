//! The sun on faces of materials, against recordings at graphics quality level 21: an unmodified Studio's through its public API
//! (studio-harness, Studio 0.751.0.7511587) and a client's through our own automation tool. recorded_scenes.rs draws the scenes.

use super::recorded_scenes::{Picture, Shot, Verdict};

/// How far a face's mean may be from the recording's, per channel, in levels of 255.
const MATCH: f64 = 2.0;

/// A face as the mean of a rectangle in its middle (x from, y from, x to, y to), beside the recording's.
type Face = ([usize; 4], [f64; 3]);

/// Holds the mean of every face to the recording's.
fn means(picture: &Picture, faces: &[Face]) -> Verdict {
	let mut worst = 0.0f64;
	let mut misses = Vec::new();
	for (face, recorded) in faces {
		let [left, top, right, bottom] = *face;
		let mut sum = [0u64; 3];
		for y in top..bottom {
			for x in left..right {
				for (sum, level) in sum.iter_mut().zip(picture.at(x, y)) {
					*sum += u64::from(level);
				}
			}
		}
		let mean = sum.map(|sum| sum as f64 / ((right - left) * (bottom - top)) as f64);
		let off = mean.iter().zip(recorded).map(|(mean, recorded)| (mean - recorded).abs()).fold(0.0, f64::max);
		worst = worst.max(off);
		if off > MATCH {
			misses.push(format!("{face:?}: {mean:.1?}, recorded {recorded:?}"));
		}
	}
	Verdict { worst: worst as f32, misses, of: faces.len() }
}

static SUN_TURNED_FACES: Shot = Shot::installed("sun-turned-faces", [0.0, 13.0, 60.0], [0.0, 13.0, 0.0], 50.0);

/// A face turned from the sun still takes it where its normal map faces it (shadow.wgsl SUN_TURNED_FALLOFF): the fronts of ClayRoofTiles
/// blocks turned from a sun standing side-on, each the mean of a rectangle in its middle (x from, y from, x to, y to) beside Studio's.
/// Without the sun there a front is up to 8.8 of 255 too dark. The fall-off was fitted on the rows 0.2 and 4 studs thick. Recording:
/// 3d-surface/sun-turned-faces/2026-12-20-050129-b6b54b. Needs Roblox's default sky from an install.
#[test]
fn a_face_turned_from_the_sun_takes_it_where_its_normal_map_faces_it() {
	const FRONTS: [Face; 21] = [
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
	SUN_TURNED_FACES.judged(|picture| means(picture, &FRONTS));
}

static BLACK_BLOCKS: Shot = Shot::new("lane-black-blocks", [0.0, 33.29, 39.673], [0.0, 0.0, 0.0], 50.0);

/// What a black block's top shows in the sun alone (Brightness 10, exposure +1, no sky) is the sun's highlight: Rubber reflects as much of
/// it as any other dielectric. With the four fifths it had, fitted under an older, stronger highlight, its top was 15.3 of 255 too dark.
/// Leather's and Rubber's were 2.2 and 2.1 too bright while byte 127 of their normal maps was read as no slope
/// (materials::normal_flat_between_bytes).
/// Recording: automation/3d-surface/lane-mat-black/2026-12-24-140944-36dc68.
#[test]
fn black_blocks_show_the_suns_highlight_as_recorded() {
	const TOPS: [Face; 5] = [
		// SmoothPlastic, Cardboard, RoofShingles, Leather, Rubber
		([883, 519, 950, 564], [139.48; 3]),
		([2313, 860, 2381, 938], [95.15; 3]),
		([1133, 1023, 1246, 1119], [147.45; 3]),
		([1390, 1023, 1488, 1119], [149.48; 3]),
		([1894, 1023, 1992, 1119], [107.67; 3]),
	];
	BLACK_BLOCKS.judged(|picture| means(picture, &TOPS));
}
