//! The second way a recorded scene (recorded_scenes.rs) decides a case. Studio places many textures differently each time a part
//! is built, so two recordings of one block differ pixel by pixel. Where Studio's own takes disagree at a case's points, the
//! block's faces are compared instead: their average colour, their contrast and how coarse their texture is.
//!
//! The measures of a face, read at a fixed grid of points on it, each for red, green and blue from 0 to 255:
//! - its mean;
//! - its contrast (the standard deviation), light and texture together;
//! - without the smooth light on it (the quadratic that fits it best): its contrast, that of the steps between neighbouring
//!   points along and across, and what is left after averaging runs of 2, 4, 8 and 16 points along and across. Large features
//!   survive averaging, fine grain does not, and a pattern with a direction differs between the two.
//!
//! A case matches when every measure of every face, the average over five starts of the texture (Shot::judged_over_starts), is
//! within 2 of the average of Studio's five takes, and the texture's also within 35 % of it. One start alone is no match for that
//! average: over 16 starts of the 16 stud Granite and Wood blocks r-object's own average is Studio's within 1 level, averages of
//! five pass in 97 and 92 % of 2,000 draws, and single starts in 50 and 31 %. Where the recorded takes' own starts are known, the
//! five are those (Shot::starting_as_recorded). It counts only where each of Studio's takes passes too and where the rule refuses,
//! for that very block, every other material of its scene, a flat face, noise, the lit face without a texture and the texture at 1.5 and 2 times
//! its size. The rule and its points were fixed before the first recording it judges (fixtures/recorded/faces.json holds the
//! averages, as the program that judged the recordings wrote them).

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use glam::{DVec3, dvec3};
use serde::Deserialize;

use super::recorded_scenes::{Picture, Shot, VIEW, Verdict};

const TOLERANCE: f64 = 2.0;
/// The texture's measures: how far from Studio's they may be besides, as a share of them.
const RELATIVE: f64 = 0.35;
/// What rounding to whole levels moves a faint texture's measures by.
const FAINT: f64 = 0.25;
const RUNS: [usize; 4] = [2, 4, 8, 16];
/// Studs left out along a face's edges, where its neighbours blend in.
const INSET: f64 = 0.2;
/// Points along a face.
const ALONG: usize = 64;
const MEASURES: usize = 5 + 2 * RUNS.len();

type Color = [f64; 3];

#[derive(Deserialize)]
struct Camera {
	eye: [f64; 3],
	target: [f64; 3],
	fov: f64,
}

#[derive(Deserialize)]
struct Block {
	camera: Camera,
	centre: [f64; 3],
	size: [f64; 3],
	faces: Vec<String>,
	/// Of each face, the average of Studio's takes.
	measures: Vec<Vec<Color>>,
}

fn blocks() -> &'static HashMap<String, Block> {
	static BLOCKS: OnceLock<HashMap<String, Block>> = OnceLock::new();
	BLOCKS.get_or_init(|| {
		let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/recorded/faces.json");
		serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))).expect("the recorded faces")
	})
}

fn spread(from: f64, to: f64, count: usize, index: usize) -> f64 {
	from + (to - from) * index as f64 / (count - 1) as f64
}

/// The points of a face, row by row: from the far edge on the top, downwards on the front (its upper half, the rest of which the
/// block before it can hide), and the middle of a ball as the camera sees it.
fn points(face: &str, centre: DVec3, size: DVec3, eye: DVec3) -> Vec<DVec3> {
	let half = size / 2.0;
	let rows = if face == "front" { 16 } else { ALONG };
	let to = (eye - centre).normalize();
	let side = DVec3::Y.cross(to).normalize();
	let up = to.cross(side);
	(0..rows * ALONG)
		.map(|index| {
			let (row, column) = (index / ALONG, index % ALONG);
			let x = spread(INSET - half.x, half.x - INSET, ALONG, column);
			match face {
				"top" => centre + dvec3(x, half.y, spread(INSET - half.z, half.z - INSET, rows, row)),
				"front" => centre + dvec3(x, spread(half.y - INSET, 0.0, rows, row), half.z),
				"ball" => centre + (to + side * spread(-0.6, 0.6, ALONG, column) + up * spread(0.6, -0.6, rows, row)).normalize() * half.min_element(),
				_ => panic!("no such face: {face}"),
			}
		})
		.collect()
}

/// The picture at each point, between the four pixels round it.
fn read(picture: &Picture, camera: &Camera, points: &[DVec3]) -> Vec<Color> {
	let (width, height) = (VIEW.0 as f64, VIEW.1 as f64);
	let eye = DVec3::from(camera.eye);
	let ahead = (DVec3::from(camera.target) - eye).normalize();
	let right = ahead.cross(DVec3::Y).normalize();
	let up = right.cross(ahead);
	let pixel = |x: usize, y: usize, channel: usize| picture.at(x, y)[channel] as f64;
	points
		.iter()
		.map(|&point| {
			let offset = point - eye;
			let scale = height / 2.0 / (camera.fov.to_radians() / 2.0).tan() / offset.dot(ahead);
			let (x, y) = (width / 2.0 + scale * offset.dot(right) - 0.5, height / 2.0 - scale * offset.dot(up) - 0.5);
			let (column, row) = (x.floor() as usize, y.floor() as usize);
			let (fx, fy) = (x.fract(), y.fract());
			[0, 1, 2].map(|channel| {
				let line = |row| pixel(column, row, channel) * (1.0 - fx) + pixel(column + 1, row, channel) * fx;
				line(row) * (1.0 - fy) + line(row + 1) * fy
			})
		})
		.collect()
}

fn deviation(values: &[f64]) -> f64 {
	let mean = values.iter().sum::<f64>() / values.len() as f64;
	(values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

/// What is left of a face's rows without the smooth light on it: the quadratic that fits it best (least squares, its normal
/// equations solved by elimination).
fn texture(values: &[f64]) -> Vec<f64> {
	let rows = values.len() / ALONG;
	let terms = |index: usize| {
		let (u, v) = (spread(-1.0, 1.0, ALONG, index % ALONG), spread(-1.0, 1.0, rows, index / ALONG));
		[1.0, u, v, u * v, u * u, v * v]
	};
	let mut system = [[0.0f64; 7]; 6];
	for (index, value) in values.iter().enumerate() {
		let term = terms(index);
		for row in 0..6 {
			for column in 0..6 {
				system[row][column] += term[row] * term[column];
			}
			system[row][6] += term[row] * value;
		}
	}
	for pivot in 0..6 {
		let best = (pivot..6).max_by(|&a, &b| system[a][pivot].abs().total_cmp(&system[b][pivot].abs())).unwrap();
		system.swap(pivot, best);
		let line = system[pivot].map(|value| value / system[pivot][pivot]);
		for (row, equation) in system.iter_mut().enumerate() {
			if row != pivot {
				let by = equation[pivot];
				equation.iter_mut().zip(line).for_each(|(value, pivot)| *value -= by * pivot);
			}
		}
		system[pivot] = line;
	}
	values.iter().enumerate().map(|(index, value)| value - terms(index).iter().zip(&system).map(|(term, row)| term * row[6]).sum::<f64>()).collect()
}

/// A channel of a face's measures, in the order the module lists them.
fn measure(values: &[f64]) -> [f64; MEASURES] {
	let rows = values.len() / ALONG;
	let texture = texture(values);
	let at = |row: usize, column: usize| texture[row * ALONG + column];
	let along: Vec<f64> = (0..values.len()).filter(|index| index % ALONG > 0).map(|index| texture[index] - texture[index - 1]).collect();
	let across: Vec<f64> = (ALONG..values.len()).map(|index| texture[index] - texture[index - ALONG]).collect();
	let mut out = vec![values.iter().sum::<f64>() / values.len() as f64, deviation(values), deviation(&texture), deviation(&along), deviation(&across)];
	for run in RUNS {
		let rest: Vec<f64> = (0..rows).flat_map(|row| (0..ALONG / run).map(move |block| (row, block))).map(|(row, block)| (0..run).map(|step| at(row, block * run + step)).sum::<f64>() / run as f64).collect();
		out.push(deviation(&rest));
		let rest: Vec<f64> = (0..rows / run).flat_map(|block| (0..ALONG).map(move |column| (block, column))).map(|(block, column)| (0..run).map(|step| at(block * run + step, column)).sum::<f64>() / run as f64).collect();
		out.push(deviation(&rest));
	}
	out.try_into().unwrap()
}

/// A face's measures: of each, its three channels.
fn measures(face: &[Color]) -> Vec<Color> {
	let channels = [0, 1, 2].map(|channel| measure(&face.iter().map(|color| color[channel]).collect::<Vec<_>>()));
	(0..MEASURES).map(|index| channels.map(|channel| channel[index])).collect()
}

/// How far a measure may be from Studio's average of it.
fn limit(index: usize, average: f64) -> f64 {
	if index < 2 { TOLERANCE } else { (RELATIVE * average).clamp(FAINT, TOLERANCE) }
}

const NAMES: [&str; MEASURES] = ["mean", "contrast", "texture", "steps along", "steps across", "runs of 2 along", "runs of 2 across", "runs of 4 along", "runs of 4 across", "runs of 8 along", "runs of 8 across", "runs of 16 along", "runs of 16 across"];

/// The measures of `ours` that are too far from Studio's, in words, and the largest difference of any in levels.
fn misses(ours: &[Color], studio: &[Color]) -> (Vec<String>, f64) {
	let off = |index: usize| (0..3).map(|channel| (ours[index][channel] - studio[index][channel]).abs()).fold(0.0, f64::max);
	let far = |index: usize| (0..3).any(|channel| (ours[index][channel] - studio[index][channel]).abs() > limit(index, studio[index][channel]));
	let words = (0..ours.len()).filter(|&index| far(index)).map(|index| format!("{} {:.2?}, Studio {:.2?}", NAMES[index], ours[index], studio[index])).collect();
	(words, (0..ours.len()).map(off).fold(0.0, f64::max))
}

/// The block of `case` ("<scene> | <case>", a key of fixtures/recorded/faces.json) looks as Studio draws it, by its faces.
#[track_caller]
pub(super) fn shows_faces(shot: &'static Shot, case: &str) {
	shows_faces_of(shot, &[case], &["top", "front", "ball"], MEASURES);
}

/// The blocks of several cases of one scene look as Studio draws them, by those of their faces that `faces` names and the first
/// `count` of [`NAMES`] (all of them past their number): 2 are the mean and the contrast, how much light a face sends back and how much
/// of it its texture moves.
#[track_caller]
pub(super) fn shows_faces_of(shot: &'static Shot, cases: &[&str], faces: &[&str], count: usize) {
	let count = count.min(MEASURES);
	shot.judged_over_starts(|pictures| {
		let mut verdict = Verdict { worst: 0.0, misses: Vec::new(), of: 0 };
		for &case in cases {
			let block = blocks().get(case).unwrap_or_else(|| panic!("fixtures/recorded/faces.json has no faces of {case}: nothing r-object draws can pass before they are added"));
			assert_eq!(block.faces.len(), block.measures.len());
			let eye = DVec3::from(block.camera.eye);
			for (face, studio) in block.faces.iter().zip(&block.measures).filter(|(face, _)| faces.contains(&face.as_str())) {
				let points = points(face, block.centre.into(), block.size.into(), eye);
				let takes: Vec<Vec<Color>> = pictures.iter().map(|picture| measures(&read(picture, &block.camera, &points))).collect();
				let ours: Vec<Color> = (0..count).map(|index| [0, 1, 2].map(|channel| takes.iter().map(|take| take[index][channel]).sum::<f64>() / takes.len() as f64)).collect();
				let (far, worst) = misses(&ours, &studio[..count]);
				verdict.of += count;
				verdict.worst = verdict.worst.max(worst as f32);
				let block = if cases.len() > 1 { format!("{case}, ") } else { String::new() };
				verdict.misses.extend(far.into_iter().map(|miss| format!("{block}{face}: {miss}")));
			}
		}
		assert!(verdict.of > 0, "no recorded face of {cases:?} among {faces:?}");
		verdict
	});
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A test that names faces nobody recorded says so where it is ignored: run, it fails whatever r-object draws.
	#[test]
	fn every_case_has_its_recorded_faces_or_says_that_it_has_none() {
		let source = include_str!("recorded_materials_tests.rs").replace("\r\n", "\n");
		let mut named = 0;
		for test in source.split("#[test]\n").skip(1) {
			let Some((_, rest)) = test.split_once("\tshows_faces(") else { continue };
			let case = rest.split('"').nth(1).expect("a case");
			let says = test.lines().any(|line| line.starts_with("#[ignore") && line.contains("are not in fixtures/recorded/faces.json"));
			assert_eq!(blocks().contains_key(case), !says, "{case}");
			named += 1;
		}
		assert!(named > 30, "{named} cases found");
	}

	/// A lit face 64 x 64 whose texture is stripes `wide` points wide, `strong` levels to either side.
	fn striped(wide: usize, strong: f64) -> Vec<Color> {
		(0..ALONG * ALONG).map(|index| [150.0 + (index / ALONG) as f64 * 0.2 + if (index % ALONG / wide).is_multiple_of(2) { strong } else { -strong }; 3]).collect()
	}

	#[test]
	fn a_face_passes_for_itself_alone() {
		let studio = measures(&striped(4, 8.0));
		assert_eq!(misses(&measures(&striped(4, 8.0)), &studio), (Vec::new(), 0.0));
		for (what, face) in [("no texture", striped(4, 0.0)), ("a texture twice as large", striped(8, 8.0)), ("a fainter one", striped(4, 5.0)), ("one across", (0..ALONG * ALONG).map(|index| striped(4, 8.0)[index % ALONG * ALONG + index / ALONG]).collect())] {
			let (far, worst) = misses(&measures(&face), &studio);
			assert!(!far.is_empty() && worst > 0.0, "{what} passes");
		}
	}

	#[test]
	fn the_light_on_a_face_is_not_its_texture() {
		let [_, contrast, texture, ..] = measure(&striped(4, 0.0).iter().map(|color| color[0]).collect::<Vec<_>>());
		assert!(contrast > 3.0 && texture < 1e-6, "{contrast} {texture}");
	}
}
