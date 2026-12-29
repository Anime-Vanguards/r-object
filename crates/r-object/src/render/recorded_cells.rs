//! The third way a recorded scene (recorded_scenes.rs) decides a case. A particle effect is new in every picture, so no point of it
//! can be compared. What many pictures of it have in common can be: how much of the effect there is, its colour, its place, its
//! height and width, its bands of brightness, its grain, and how far one picture strays from the next. The grain is also that of the
//! surfaces behind it, so r-object's pictures have the client's fixed noise here, which other tests leave out (Shot::with_draw).
//!
//! The rule is the scene board's for its random scenes, over one box of the picture (a cell). Each picture of a cell gives 54 numbers
//! ([`NAMES`]); pixels that never change between Roblox's pictures by more than a level are left out. The average over r-object's
//! [`PICTURES`], each with random draws of its own, may lie as far from the average over Roblox's as another such set of Roblox's
//! own would: z = difference / (Roblox's deviation from picture to picture x sqrt(1/ours + 1/Roblox's + what sessions differ by)),
//! less what half a level on the moving pixels does. Three figures have a limit each: the largest |z|, the root mean square of z, and
//! the same with what the numbers have in common taken out. The limits come from Roblox's own pictures of other effects and were
//! fixed before the first recording judged here. fixtures/recorded/cells.json holds what Roblox's pictures of a cell come to, and
//! fixtures/recorded/cells/ their average picture, opaque where it moves.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use serde::Deserialize;

use super::recorded_scenes::{Picture, Shot, Verdict};

/// How many pictures of its own r-object draws of a scene.
pub(super) const PICTURES: usize = 16;
/// The limits of the three figures.
const LIMITS: [(&str, f64); 3] = [("largest z", 4.35), ("mean z", 1.86), ("mean z of what the numbers don't share", 0.86)];
const NUMBERS: usize = 54;
const ROWS: usize = 9;
const COLUMNS: usize = 16;
const BANDS: usize = 8;
const NAMES: [&str; NUMBERS] = [
	"brightness", "red over green", "blue over green", "row 1", "row 2", "row 3", "row 4", "row 5", "row 6", "row 7", "row 8", "row 9", "column 1", "column 2", "column 3", "column 4", "column 5", "column 6", "column 7", "column 8",
	"column 9", "column 10", "column 11", "column 12", "column 13", "column 14", "column 15", "column 16", "width", "width squared", "height", "height squared", "darkest pixels", "band 2", "band 3", "band 4", "band 5", "band 6", "band 7",
	"brightest pixels", "bluest pixels", "warmth 2", "warmth 3", "warmth 4", "warmth 5", "warmth 6", "warmth 7", "reddest pixels", "grain at 1 pixel", "grain at 2", "grain at 4", "grain at 8", "stray", "stray squared",
];

/// What Roblox's pictures of one cell come to.
#[derive(Deserialize)]
struct Cell {
	/// The box's middle and half its size, in pixels of the picture.
	centre: [usize; 2],
	half: [usize; 2],
	/// Whether it is read at half size, each 2 x 2 pixels one.
	halved: bool,
	/// Its average picture, a file of fixtures/recorded/cells.
	average: String,
	/// The middle of what moves, in the box's own pixels.
	middle: [f64; 2],
	pictures: f64,
	/// 1/ours + 1/Roblox's is what chance alone gives; this much more is what its sessions differ by.
	sessions: f64,
	mean: Vec<f64>,
	deviation: Vec<f64>,
	/// How far half a level on the moving pixels moves each number.
	slack: Vec<f64>,
	/// What the numbers have in common, row by row up to the diagonal.
	shared: Vec<Vec<f64>>,
}

fn folder() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/recorded")
}

fn cells() -> &'static HashMap<String, Cell> {
	static CELLS: OnceLock<HashMap<String, Cell>> = OnceLock::new();
	CELLS.get_or_init(|| serde_json::from_slice(&std::fs::read(folder().join("cells.json")).expect("the recorded cells")).expect("the recorded cells"))
}

/// A box of a picture, or of Roblox's average one: red, green and blue of each pixel, row by row.
struct Area {
	width: usize,
	pixels: Vec<[f64; 3]>,
}

impl Area {
	fn height(&self) -> usize {
		self.pixels.len() / self.width
	}

	/// Each 2 x 2 pixels one.
	fn halved(&self) -> Self {
		let (width, height) = (self.width / 2, self.height() / 2);
		let pixel = |x: usize, y: usize| [0, 1, 2].map(|channel| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(right, down)| self.pixels[(2 * y + down) * self.width + 2 * x + right][channel]).sum::<f64>() / 4.0);
		Self { width, pixels: (0..width * height).map(|index| pixel(index % width, index / width)).collect() }
	}
}

/// The average picture of a cell and which of its pixels move.
fn average(cell: &Cell) -> (Area, Vec<bool>) {
	let (width, _, rgba) = crate::output::decode_png(&folder().join("cells").join(&cell.average)).expect("a cell's average picture");
	let pixels = rgba.as_chunks::<4>().0;
	let moving = pixels.iter().map(|pixel| pixel[3] > 0).collect();
	(Area { width: width as usize, pixels: pixels.iter().map(|pixel| [0, 1, 2].map(|channel| pixel[channel] as f64)).collect() }, moving)
}

/// The shares, in hundredths, of `values` in [`BANDS`] soft bands between `low` and `high`, each value split over the two nearest.
fn bands(values: impl Iterator<Item = f64>, low: f64, high: f64) -> [f64; BANDS] {
	let (mut out, mut count) = ([0.0; BANDS], 0.0f64);
	for value in values {
		let at = ((value - low) / (high - low) * (BANDS - 1) as f64).clamp(0.0, (BANDS - 1) as f64);
		let band = (at as usize).min(BANDS - 2);
		out[band] += 1.0 - (at - band as f64);
		out[band + 1] += at - band as f64;
		count += 1.0;
	}
	out.map(|share| share / count.max(1.0) * 100.0)
}

/// The numbers of one picture's box, in the order of [`NAMES`].
fn numbers(area: &Area, cell: &Cell, average: &Area, moving: &[bool]) -> [f64; NUMBERS] {
	let (width, height) = (area.width, area.height());
	assert_eq!((width, height), (average.width, average.height()));
	// (what stands still in Roblox's pictures is the pixel rule's to judge)
	let pixels: Vec<[f64; 3]> = area.pixels.iter().zip(&average.pixels).zip(moving).map(|((&own, &still), &moves)| if moves { own } else { still }).collect();
	let bright: Vec<f64> = pixels.iter().map(|pixel| pixel.iter().sum::<f64>() / 3.0).collect();
	let count = pixels.len() as f64;
	let row = |y: usize| bright[y * width..(y + 1) * width].iter().sum::<f64>() / width as f64;
	let column = |x: usize| (0..height).map(|y| bright[y * width + x]).sum::<f64>() / height as f64;
	let (rows, columns): (Vec<f64>, Vec<f64>) = ((0..height).map(row).collect(), (0..width).map(column).collect());
	let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
	let over_green = |channel: usize| pixels.iter().map(|pixel| pixel[channel] - pixel[1]).sum::<f64>() / count;
	let mut out = vec![mean(&bright), over_green(0), over_green(2)];
	out.extend(rows.chunks(height / ROWS).map(mean));
	out.extend(columns.chunks(width / COLUMNS).map(mean));
	let unit = width as f64 / 6.4;
	let across = |power: i32| columns.iter().enumerate().map(|(x, value)| value * ((x as f64 - cell.middle[0]).abs() / unit).powi(power)).sum::<f64>() / width as f64;
	let up = |power: i32| rows.iter().enumerate().map(|(y, value)| value * ((cell.middle[1] - y as f64) / unit).powi(power)).sum::<f64>() / height as f64;
	out.extend([across(1), across(2), up(1), up(2)]);
	let moved = || moving.iter().enumerate().filter(|&(_, &moves)| moves).map(|(index, _)| index);
	out.extend(bands(moved().map(|index| bright[index]), 0.0, 255.0));
	out.extend(bands(moved().map(|index| pixels[index][0] - pixels[index][2]), -80.0, 200.0));
	for step in [1, 2, 4, 8] {
		let right = (0..bright.len()).filter(|index| index % width + step < width).map(|index| (bright[index + step] - bright[index]).abs()).sum::<f64>() / ((width - step) * height) as f64;
		let down = (step * width..bright.len()).map(|index| (bright[index] - bright[index - step * width]).abs()).sum::<f64>() / (width * (height - step)) as f64;
		out.push(right + down);
	}
	let (own, usual) = (Area { width, pixels }.halved(), average.halved());
	let strays: Vec<f64> = own.pixels.iter().zip(&usual.pixels).map(|(own, usual)| own.iter().zip(usual).map(|(a, b)| (a - b).abs()).sum::<f64>() / 3.0).collect();
	out.extend([mean(&strays), mean(&strays.iter().map(|stray| stray * stray).collect::<Vec<_>>()) / 10.0]);
	out.try_into().expect("a number for each name")
}

/// The numbers of the cell `name` in one picture.
fn read(picture: &Picture, name: &str) -> [f64; NUMBERS] {
	let cell = &cells()[name];
	let ([x, y], [across, down]) = (cell.centre, cell.half);
	let pixels = (y - down..y + down).flat_map(|row| (x - across..x + across).map(move |column| (column, row))).map(|(column, row)| [0, 1, 2].map(|channel| picture.at(column, row)[channel] as f64)).collect();
	let area = Area { width: 2 * across, pixels };
	let (average, moving) = average(cell);
	numbers(&if cell.halved { area.halved() } else { area }, cell, &average, &moving)
}

/// `system` x = `right`, solved by elimination; `system` is symmetric and positive definite.
fn solved(mut system: Vec<Vec<f64>>, mut right: Vec<f64>) -> Vec<f64> {
	let count = right.len();
	for pivot in 0..count {
		let line = system[pivot].clone();
		for row in pivot + 1..count {
			let by = system[row][pivot] / line[pivot];
			system[row].iter_mut().zip(&line).skip(pivot).for_each(|(value, above)| *value -= by * above);
			right[row] -= by * right[pivot];
		}
	}
	for row in (0..count).rev() {
		let known: f64 = (row + 1..count).map(|column| system[row][column] * right[column]).sum();
		right[row] = (right[row] - known) / system[row][row];
	}
	right
}

/// The three figures of r-object's pictures of a cell, each as a share of its limit, and the z of every number.
fn figures(cell: &Cell, ours: &[[f64; NUMBERS]]) -> ([f64; 3], Vec<f64>) {
	let error = (1.0 / ours.len() as f64 + 1.0 / cell.pictures + cell.sessions).sqrt();
	let mean = |index: usize| ours.iter().map(|numbers| numbers[index]).sum::<f64>() / ours.len() as f64;
	let z = |index: usize| {
		let off = mean(index) - cell.mean[index];
		// (a number that never changes in Roblox's pictures has nothing to be measured by)
		if cell.deviation[index] > 1e-3 { off.signum() * (off.abs() - cell.slack[index]).max(0.0) / cell.deviation[index] / error } else { 0.0 }
	};
	let z: Vec<f64> = (0..NUMBERS).map(z).collect();
	let used: Vec<usize> = (0..NUMBERS).filter(|&index| cell.deviation[index] > 1e-3).collect();
	let own: Vec<f64> = used.iter().map(|&index| z[index]).collect();
	let shared = |a: usize, b: usize| cell.shared[a.max(b)][a.min(b)] + if a == b { 1.0 } else { 0.0 };
	let system = used.iter().map(|&a| used.iter().map(|&b| shared(a, b)).collect()).collect();
	let apart = solved(system, own.clone());
	let count = own.len() as f64;
	let found = [own.iter().map(|z| z.abs()).fold(0.0, f64::max), (own.iter().map(|z| z * z).sum::<f64>() / count).sqrt(), (own.iter().zip(&apart).map(|(a, b)| a * b).sum::<f64>() / count).max(0.0).sqrt()];
	([0, 1, 2].map(|index| found[index] / LIMITS[index].1), z)
}

/// The [`PICTURES`] of a random scene: `$shot` with each of as many draws.
macro_rules! draws {
	($shot:ident) => {
		[$shot(1), $shot(2), $shot(3), $shot(4), $shot(5), $shot(6), $shot(7), $shot(8), $shot(9), $shot(10), $shot(11), $shot(12), $shot(13), $shot(14), $shot(15), $shot(16)]
	};
}
pub(super) use draws;

/// A cell's numbers in each picture, by its name.
type Numbers = HashMap<&'static str, Vec<[f64; NUMBERS]>>;

/// A random scene as [`PICTURES`] of it, and the numbers of its cells in each once they are drawn.
pub(super) struct Drawn {
	shots: [Shot; PICTURES],
	cells: &'static [&'static str],
	numbers: Mutex<Option<Numbers>>,
}

impl Drawn {
	pub(super) const fn new(shots: [Shot; PICTURES], cells: &'static [&'static str]) -> Self {
		Self { shots, cells, numbers: Mutex::new(None) }
	}

	/// Holds all the scene's pictures at once to what `judge` finds in them: for a figure that is none of [`NAMES`].
	#[track_caller]
	#[doc(hidden)]
	pub fn judged(&'static self, judge: impl FnOnce(&[Picture]) -> Verdict) {
		self.shots[0].judged(|_| judge(&self.shots[0].row(PICTURES).map(|index| self.shots[index].picture()).collect::<Vec<_>>()));
	}

	/// The cell `name` looks as Roblox draws it, by the averages of many pictures.
	#[track_caller]
	pub(super) fn shows_cell(&'static self, name: &str) {
		assert!(self.cells.contains(&name), "{name} is no cell of this scene");
		let cell = cells().get(name).unwrap_or_else(|| panic!("no recorded cell {name}"));
		self.shots[0].judged(|_| {
			let mut kept = self.numbers.lock().unwrap_or_else(PoisonError::into_inner);
			let all = kept.get_or_insert_with(|| {
				let mut all = Numbers::new();
				for index in self.shots[0].row(PICTURES) {
					let picture = self.shots[index].picture();
					self.cells.iter().for_each(|&cell| all.entry(cell).or_default().push(read(&picture, cell)));
				}
				all
			});
			let (found, z) = figures(cell, &all[name]);
			let mut order: Vec<usize> = (0..NUMBERS).collect();
			order.sort_by(|&a, &b| z[b].abs().total_cmp(&z[a].abs()));
			let ours = |index: usize| all[name].iter().map(|numbers| numbers[index]).sum::<f64>() / PICTURES as f64;
			let furthest: Vec<String> = order[..3].iter().map(|&index| format!("{} {:.2}, Roblox {:.2}", NAMES[index], ours(index), cell.mean[index])).collect();
			let misses = found.iter().zip(LIMITS).filter(|&(&share, _)| share > 1.0).map(|(share, (figure, _))| format!("its {figure} is {share:.1} times what chance allows ({})", furthest.join(", "))).collect();
			let worst = order.iter().map(|&index| (ours(index) - cell.mean[index]).abs()).fold(0.0, f64::max);
			Verdict { worst: worst as f32, misses, of: LIMITS.len() }
		});
	}
}
