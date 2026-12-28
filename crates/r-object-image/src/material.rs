//! A material's colour map as a Roblox client keeps it on the card ([`MaterialChain`]), read off a client's
//! pictures (r-object's notes/materials.md, "Smaller levels"):
//!
//! - every level holds the square root of linear light, to 8 bits, which the shader squares after filtering;
//! - each smaller level is the one before under a Mitchell filter (B = C = 1/3) two of its own texels wide each way,
//!   averaged over each texel, in linear light and before that rounding, the map repeating at its edges;
//! - a block's two colours are the least squares ends of the best of all splits of its 16 texels, in their order along the
//!   block's main axis, into the four steps between them (a cluster fit, every channel counting the same), and a texel
//!   takes the step its place in that split says; or the block is one colour, its mean, where that leaves less ([`or_even`]);
//! - a block's alpha takes the eight steps that leave the least ([`least_error_block`]), as a normal map's x does.
//!
//! The levels are made as the first one's rows come: a level's first rows read the last ones of the level above, so each
//! level begins a few rows down and ends with the rows before that.

use std::sync::OnceLock;

use crate::encode::{EncodeLevel, LevelEncoder, encodable, flat_block, pack_colour};
use crate::relief::least_error_block;
use crate::{Image, PixelFormat, layout};

/// The Mitchell filter (B = C = 1/3) at `x` texels of the smaller level from its middle.
fn mitchell(x: f64) -> f64 {
	let x = x.abs();
	if x < 1.0 {
		(7.0 * x * x * x - 12.0 * x * x + 16.0 / 3.0) / 6.0
	} else if x < 2.0 {
		(-7.0 / 3.0 * x * x * x + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0
	} else {
		0.0
	}
}

/// What each texel of the smaller of two levels takes of the larger along a side of `side` texels: the first one read (before the
/// map's start or past its end where it repeats) and the weights from there on. `None` for a side of one texel, which stays.
type Taps = Vec<(isize, Vec<f32>)>;

fn taps(side: usize) -> Option<Taps> {
	if side == 1 {
		return None;
	}
	let half = side / 2;
	let scale = side as f64 / half as f64;
	Some(
		(0..half)
			.map(|at| {
				let centre = (at as f64 + 0.5) * scale;
				let (first, last) = ((centre - 2.0 * scale).floor() as isize, (centre + 2.0 * scale).ceil() as isize);
				const PARTS: usize = 64;
				let mut weights: Vec<f64> = (first..last)
					.map(|texel| (0..PARTS).map(|part| mitchell((texel as f64 + (part as f64 + 0.5) / PARTS as f64 - centre) / scale)).sum())
					.collect();
				let sum: f64 = weights.iter().sum();
				weights.iter_mut().for_each(|weight| *weight /= sum);
				(first, weights.into_iter().map(|weight| weight as f32).collect())
			})
			.collect(),
	)
}

/// One level made from the rows of the one above it (linear light and alpha, 0 to 1), which come in order from any of them on, past
/// the last to the first.
struct Halving {
	across: Option<Taps>,
	down: Option<Taps>,
	/// Sides of the level above
	width: usize,
	height: usize,
	/// Rows of the level above filtered across, while a row still to come reads them, and how many do
	rows: Vec<(Vec<f32>, usize)>,
	/// This level's rows: how many it has, the first it makes, how many are made
	count: usize,
	first: usize,
	made: usize,
}

impl Halving {
	/// The level under one of `width` x `height` whose rows come from `from` on.
	fn new(width: usize, height: usize, from: usize) -> Halving {
		let (across, down) = (taps(width), taps(height));
		let mut rows = vec![(Vec::new(), 0); height];
		for (start, weights) in down.iter().flatten() {
			for tap in 0..weights.len() {
				rows[wrapped(start + tap as isize, height)].1 += 1;
			}
		}
		let count = (height / 2).max(1);
		// the first row none of whose rows above come before `from`: they come last (a small level waits for all of them)
		let first = down.iter().flatten().position(|(start, weights)| *start >= from as isize && start + weights.len() as isize <= height as isize).unwrap_or(0);
		Halving { across, down, width, height, rows, count, first, made: 0 }
	}

	/// Takes row `at` of the level above; gives `emit` each row it completes, with its place.
	fn push(&mut self, at: usize, row: &[f32], emit: &mut dyn FnMut(usize, Vec<f32>)) {
		let across = match &self.across {
			None => row.to_vec(),
			Some(taps) => {
				let mut out = Vec::with_capacity(taps.len() * 4);
				for (start, weights) in taps {
					let mut sum = [0f32; 4];
					let end = start + weights.len() as isize;
					if *start >= 0 && end <= self.width as isize {
						for (texel, weight) in row[*start as usize * 4..end as usize * 4].chunks_exact(4).zip(weights) {
							for c in 0..4 {
								sum[c] += texel[c] * weight;
							}
						}
					} else {
						for (tap, weight) in weights.iter().enumerate() {
							let texel = wrapped(start + tap as isize, self.width) * 4;
							for c in 0..4 {
								sum[c] += row[texel + c] * weight;
							}
						}
					}
					out.extend_from_slice(&sum);
				}
				out
			}
		};
		let clamped = |mut row: Vec<f32>| {
			row.iter_mut().for_each(|value| *value = value.clamp(0.0, 1.0));
			row
		};
		let Some(down) = &self.down else {
			emit(0, clamped(across));
			return;
		};
		if self.rows[at].1 > 0 {
			self.rows[at].0 = across;
		}
		while self.made < self.count {
			let place = (self.first + self.made) % self.count;
			let (start, weights) = &down[place];
			let above = |tap: usize| wrapped(start + tap as isize, self.height);
			if (0..weights.len()).any(|tap| self.rows[above(tap)].0.is_empty()) {
				break;
			}
			let mut out = vec![0f32; self.rows[above(0)].0.len()];
			for (tap, weight) in weights.iter().enumerate() {
				for (sum, value) in out.iter_mut().zip(&self.rows[above(tap)].0) {
					*sum += value * weight;
				}
			}
			for tap in 0..weights.len() {
				let (row, reads) = &mut self.rows[wrapped(start + tap as isize, self.height)];
				*reads -= 1;
				if *reads == 0 {
					*row = Vec::new();
				}
			}
			self.made += 1;
			emit(place, clamped(out));
		}
	}
}

fn wrapped(at: isize, side: usize) -> usize {
	at.rem_euclid(side as isize) as usize
}

/// One level's bytes as its rows come (RGBA8: the square root of light, and alpha), in order from any of them on, past the last to
/// the first.
struct Level {
	/// The rows of the row of blocks the level begins in, which its last rows complete (none for a level that begins with its first)
	head: Vec<u8>,
	/// The rows after them
	rest: LevelEncoder,
	stride: usize,
	encode: EncodeLevel,
}

impl Level {
	/// A `width` x `height` level whose rows come from `first` on.
	fn new(format: PixelFormat, width: usize, height: usize, first: usize) -> Level {
		let encode: EncodeLevel = if format == PixelFormat::Rgba8 { |rgba, _, _| rgba.to_vec() } else { encode_level };
		let head = first.next_multiple_of(4).min(height);
		let rest = LevelEncoder::with(format, encode, width as u32, (height - head) as u32);
		Level { head: vec![0; head * width * 4], rest, stride: width * 4, encode }
	}

	/// Takes row `at`.
	fn push(&mut self, at: usize, row: &[u8]) {
		match self.head.get_mut(at * self.stride..(at + 1) * self.stride) {
			Some(head) => head.copy_from_slice(row),
			None => self.rest.push(row),
		}
	}

	fn finish(self) -> Vec<u8> {
		let rest = self.rest.finish();
		if self.head.is_empty() {
			return rest;
		}
		let mut out = (self.encode)(&self.head, self.stride as u32 / 4, (self.head.len() / self.stride) as u32);
		out.extend(rest);
		out
	}
}

/// A material's colour map made from its first level's rows as they come (as uploaded: sRGB, RGBA8): BC1, BC3 where it has alpha,
/// RGBA8 where the device doesn't take blocks or its sides aren't whole ones. Its texels are the square root of light.
pub struct MaterialChain {
	halvings: Vec<Halving>,
	levels: Vec<Level>,
	came: usize,
	width: u32,
	height: u32,
	format: PixelFormat,
}

impl MaterialChain {
	pub fn new(width: u32, height: u32, bc: bool) -> MaterialChain {
		let format = if bc && encodable(width, height) { PixelFormat::Bc3 } else { PixelFormat::Rgba8 };
		let count = layout::full_chain_len(width, height, 1) as usize;
		let side = |side: u32, level: usize| (side >> level).max(1) as usize;
		let (mut halvings, mut levels) = (Vec::new(), vec![Level::new(format, width as usize, height as usize, 0)]);
		let mut from = 0;
		for level in 1..count {
			let halving = Halving::new(side(width, level - 1), side(height, level - 1), from);
			from = halving.first;
			halvings.push(halving);
			levels.push(Level::new(format, side(width, level), side(height, level), from));
		}
		MaterialChain { halvings, levels, came: 0, width, height, format }
	}

	/// Takes the first level's next row (`width` RGBA8 texels, sRGB).
	pub fn push(&mut self, row: &[u8]) {
		let light = linear();
		let at = self.came;
		self.came += 1;
		let row: Vec<f32> = row.iter().enumerate().map(|(index, &value)| if index % 4 == 3 { value as f32 / 255.0 } else { light[value as usize] }).collect();
		self.level(0, at, &row);
	}

	/// Takes row `at` of `level`: its own texels, and the levels' below that it completes.
	fn level(&mut self, level: usize, at: usize, row: &[f32]) {
		let stored: Vec<u8> = row.iter().enumerate().map(|(index, &value)| (if index % 4 == 3 { value } else { value.sqrt() } * 255.0 + 0.5) as u8).collect();
		self.levels[level].push(at, &stored);
		let Some(halving) = self.halvings.get_mut(level) else { return };
		let mut made = Vec::new();
		halving.push(at, row, &mut |at, row| made.push((at, row)));
		for (at, row) in made {
			self.level(level + 1, at, &row);
		}
	}

	/// The map, once every row came (`has_alpha`: whether any texel is clear).
	pub fn finish(self, has_alpha: bool) -> Image {
		let (format, levels) = without_alpha(self.format, self.levels.into_iter().map(Level::finish).collect(), has_alpha);
		Image { format, width: self.width, height: self.height, has_alpha, levels, ..Image::from_rgba8(1, 1, vec![0; 4]) }
	}
}

/// A map's levels, and their format: BC3 blocks without their alpha halves (BC1) where no texel is clear.
pub(crate) fn without_alpha(format: PixelFormat, levels: Vec<Vec<u8>>, has_alpha: bool) -> (PixelFormat, Vec<Vec<u8>>) {
	if format != PixelFormat::Bc3 || has_alpha {
		return (format, levels);
	}
	(PixelFormat::Bc1, levels.into_iter().map(|level| level.chunks_exact(16).flat_map(|block| block[8..].iter().copied()).collect()).collect())
}

/// sRGB code -> linear light.
pub fn linear() -> &'static [f32; 256] {
	static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
	TABLE.get_or_init(|| {
		std::array::from_fn(|code| {
			let stored = code as f64 / 255.0;
			(if stored <= 0.04045 { stored / 12.92 } else { ((stored + 0.055) / 1.055).powf(2.4) }) as f32
		})
	})
}

/// Blocks fitted side by side, a lane each.
pub(crate) const LANES: usize = 8;
type Lanes = [f32; LANES];

/// The BC3 blocks of a level of a material's map (RGBA8 texels): blocks past an edge repeat its last texels.
fn encode_level(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
	encode_blocks(rgba, width, height, false)
}

/// [`encode_level`] of an image's: what a client keeps of a downloaded image on a Texture or a mesh (r-object's notes/materials.md, "An image
/// is packed as a material's map"). Each texel counts for its block's colours as much as it is opaque.
pub(crate) fn encode_image_level(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
	encode_blocks(rgba, width, height, true)
}

fn encode_blocks(rgba: &[u8], width: u32, height: u32, by_alpha: bool) -> Vec<u8> {
	let (width, height) = (width as usize, height as usize);
	let across = width.div_ceil(4);
	let count = across * height.div_ceil(4);
	let mut out = vec![0; count * 16];
	let mut waiting: Vec<(usize, Colours)> = Vec::with_capacity(LANES);
	// blocks whose texels don't count alike, with what each counts
	let mut uneven: Vec<(usize, Colours, [f32; 16])> = Vec::new();
	for index in 0..count {
		let block: [&[u8]; 16] = std::array::from_fn(|texel| {
			let (x, y) = ((index % across * 4 + texel % 4).min(width - 1), (index / across * 4 + texel / 4).min(height - 1));
			&rgba[(y * width + x) * 4..][..4]
		});
		let at = index * 16;
		let alpha = block.map(|texel| texel[3]);
		out[at..at + 8].copy_from_slice(&least_error_block(&alpha));
		let colours = || block.map(|texel| std::array::from_fn(|c| texel[c] as f32 / 255.0));
		if block.iter().all(|texel| texel[..3] == block[0][..3]) {
			out[at + 8..at + 16].copy_from_slice(&flat_block([block[0][0], block[0][1], block[0][2]]));
		} else if by_alpha && alpha != [alpha[0]; 16] {
			uneven.push((at + 8, colours(), alpha.map(|alpha| (alpha as f32 + 1.0) / 256.0)));
		} else {
			waiting.push((at + 8, colours()));
		}
		if waiting.len() == LANES || index + 1 == count {
			for ((at, colours), fit) in waiting.iter().zip(colour_blocks(&waiting)) {
				let colour = if by_alpha { fit } else { or_even(fit, &colours.map(|colour| colour.map(|value| (value * 255.0 + 0.5) as u8))) };
				out[*at..at + 8].copy_from_slice(&colour);
			}
			waiting.clear();
		}
		if uneven.len() == LANES || index + 1 == count {
			for ((at, ..), colour) in uneven.iter().zip(uneven_blocks(&uneven)) {
				out[*at..at + 8].copy_from_slice(&colour);
			}
			uneven.clear();
		}
	}
	out
}

/// A block's 16 colours (0 to 1).
pub(crate) type Colours = [[f32; 3]; 16];

/// A split of 16 texels in order into the four steps from a block's first colour to its second: how many texels lie before the
/// second, third and fourth step, the sums of the texels' shares of the two colours squared and multiplied, and what turns the
/// texels' sum by the first colour's share, about their mean, into the least squares colours about it.
struct Split {
	ends: [usize; 3],
	aa: f32,
	bb: f32,
	ab: f32,
	first: f32,
	second: f32,
	/// The places the steps change at, a bit each ([`open_places`])
	cuts: u32,
}

impl Split {
	/// The index of the step the texel at this place takes: a BC1 block counts its first colour, its second, then the steps between them.
	fn step(&self, place: usize) -> u8 {
		[0, 2, 3, 1][self.ends.iter().filter(|&&end| place >= end).count()]
	}
}

/// Every split whose two colours the texels settle (965: all but the four that put every texel on one step).
fn splits() -> &'static [Split] {
	static SPLITS: OnceLock<Vec<Split>> = OnceLock::new();
	SPLITS.get_or_init(|| {
		let mut splits = Vec::new();
		for i in 0..=16usize {
			for j in i..=16 {
				for k in j..=16 {
					let steps = [i, j - i, k - j, 16 - k].map(|count| count as f64);
					let aa = steps[0] + (4.0 * steps[1] + steps[2]) / 9.0;
					let bb = steps[3] + (4.0 * steps[2] + steps[1]) / 9.0;
					let ab = (steps[1] + steps[2]) * 2.0 / 9.0;
					let det = aa * bb - ab * ab;
					if det > 1e-6 {
						let (first, second) = (((bb + ab) / det) as f32, (-(aa + ab) / det) as f32);
						splits.push(Split { ends: [i, j, k], aa: aa as f32, bb: bb as f32, ab: ab as f32, first, second, cuts: (1 << i) | (1 << j) | (1 << k) });
					}
				}
			}
		}
		splits
	})
}

/// Where a block's texels, in `order`, can be split into steps, a bit for each place from before the first to after the last: not between two
/// of one colour, which always take the same step, as in squish and the NVIDIA Texture Tools, which merge them before the fit. It matters on
/// maps of few values: pre-2022 Wood's grey one, where 0.2 to 0.4 % of the texels change and the change is in a client's pictures.
fn open_places<Colour: PartialEq>(colours: &[Colour; 16], order: &[usize; 16]) -> u32 {
	(1..16).filter(|&place| colours[order[place]] != colours[order[place - 1]]).fold(1 | (1 << 16), |open, place| open | (1 << place))
}

/// The BC1 block `fit` of 16 texels, or one colour for all of them, their mean, where that leaves no more: a channel has 32 or 64 steps, and a
/// third of the way between two of them often lies nearer a nearly even block than any of the steps does. A client's material maps are packed
/// so: the grain of Metal's colour maps (up to all blocks of their small levels) agrees better with a client's pictures than with the fit
/// alone in every channel, on the lit top and on the shaded front, on four takes of either generation (48 of 48). The NVIDIA Texture Tools
/// 2.1.0 publish the same choice.
/// Source: studio-automation audit-materials-soft-pre-2022 and audit-materials-soft-2022 of 2026-12-17
pub(crate) fn or_even(fit: [u8; 8], texels: &[[u8; 3]; 16]) -> [u8; 8] {
	let mean = |c: usize| ((texels.iter().map(|texel| texel[c] as u32).sum::<u32>() + 8) / 16) as u8;
	let even = flat_block([mean(0), mean(1), mean(2)]);
	if left_of(fit, texels) < left_of(even, texels) { fit } else { even }
}

/// The sum of the squares a BC1 block of four colours leaves of its 16 texels.
fn left_of(block: [u8; 8], texels: &[[u8; 3]; 16]) -> f32 {
	let ends = [0, 2].map(|at| u16::from_le_bytes([block[at], block[at + 1]]));
	let channels: [fn(u16) -> u16; 3] = [|end| ((end >> 11) << 3) | (end >> 13), |end| (((end >> 5) & 63) << 2) | ((end >> 9) & 3), |end| ((end & 31) << 3) | ((end >> 2) & 7)];
	let steps = channels.map(|channel| {
		let [first, second] = ends.map(|end| channel(end) as f32);
		[first, second, (2.0 * first + second) / 3.0, (first + 2.0 * second) / 3.0]
	});
	let indices = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
	let left = |(texel, colour): (usize, &[u8; 3])| {
		let step = ((indices >> (2 * texel)) & 3) as usize;
		(0..3).map(|c| (steps[c][step] - colour[c] as f32).powi(2)).sum::<f32>()
	};
	texels.iter().enumerate().map(left).sum()
}

/// The steps of a channel of a block's colours: 5 bits, 6 for green.
const STEPS: [f32; 3] = [31.0, 63.0, 31.0];

/// The BC1 colour blocks of up to [`LANES`] blocks' texels.
pub(crate) fn colour_blocks(blocks: &[(usize, Colours)]) -> [[u8; 8]; LANES] {
	// each block's texels in order along its main axis, and the sums of the first of them, about their mean
	let mut orders = [[0usize; 16]; LANES];
	let mut open = [0u32; LANES];
	let mut means = [[0f32; LANES]; 3];
	let mut sums = [[[0f32; LANES]; 3]; 17];
	for (lane, (_, colours)) in blocks.iter().enumerate() {
		let mean: [f32; 3] = std::array::from_fn(|c| colours.iter().map(|colour| colour[c]).sum::<f32>() / 16.0);
		let about: Colours = colours.map(|colour| std::array::from_fn(|c| colour[c] - mean[c]));
		let axis = main_axis(&about);
		let along = about.map(|colour| colour[0] * axis[0] + colour[1] * axis[1] + colour[2] * axis[2]);
		let mut order: [usize; 16] = std::array::from_fn(|texel| texel);
		order.sort_by(|&a, &b| along[b].total_cmp(&along[a]));
		for (place, &texel) in order.iter().enumerate() {
			for c in 0..3 {
				sums[place + 1][c][lane] = sums[place][c][lane] + about[texel][c];
			}
		}
		for c in 0..3 {
			means[c][lane] = mean[c];
		}
		orders[lane] = order;
		open[lane] = open_places(colours, &order);
	}
	let mut least = [f32::MAX; LANES];
	let mut best = [0f32; LANES];
	for (index, split) in splits().iter().enumerate() {
		let mut error = [0f32; LANES];
		for c in 0..3 {
			let ([first, second], x) = colours_of(split, &sums, &means, c);
			for lane in 0..LANES {
				let (a, b) = (first[lane] * (1.0 / STEPS[c]) - means[c][lane], second[lane] * (1.0 / STEPS[c]) - means[c][lane]);
				error[lane] += a * a * split.aa + b * b * split.bb + 2.0 * (a * b * split.ab - x[lane] * (a - b));
			}
		}
		for lane in 0..LANES {
			let better = error[lane] < least[lane] && open[lane] & split.cuts == split.cuts;
			least[lane] = if better { error[lane] } else { least[lane] };
			best[lane] = if better { index as f32 } else { best[lane] };
		}
	}
	std::array::from_fn(|lane| {
		if lane >= blocks.len() {
			return [0; 8];
		}
		let split = &splits()[best[lane] as usize];
		let codes: [[u32; 2]; 3] = std::array::from_fn(|c| colours_of(split, &sums, &means, c).0.map(|code| code[lane] as u32));
		let mut indices = [0u8; 16];
		for (place, &texel) in orders[lane].iter().enumerate() {
			indices[texel] = split.step(place);
		}
		pack_colour(codes.map(|code| code[0]), codes.map(|code| code[1]), &indices)
	})
}

/// [`colour_blocks`] of texels that count by a weight each (above 0): the split and its colours are those with the least weighted squares.
fn uneven_blocks(blocks: &[(usize, Colours, [f32; 16])]) -> [[u8; 8]; LANES] {
	// each block's texels in order along its main axis, and over the first of them the sums of the weights and of the weighted colours, about
	// the weighted mean
	let mut orders = [[0usize; 16]; LANES];
	let mut open = [0u32; LANES];
	let mut means = [[0f32; LANES]; 3];
	let mut weights = [[0f32; LANES]; 17];
	let mut sums = [[[0f32; LANES]; 3]; 17];
	for (lane, (_, colours, weight)) in blocks.iter().enumerate() {
		let whole: f32 = weight.iter().sum();
		let mean: [f32; 3] = std::array::from_fn(|c| colours.iter().zip(weight).map(|(colour, weight)| colour[c] * weight).sum::<f32>() / whole);
		let about: Colours = colours.map(|colour| std::array::from_fn(|c| colour[c] - mean[c]));
		// (the axis squares what it is given)
		let axis = main_axis(&std::array::from_fn(|texel| about[texel].map(|value| value * weight[texel].sqrt())));
		let along = about.map(|colour| colour[0] * axis[0] + colour[1] * axis[1] + colour[2] * axis[2]);
		let mut order: [usize; 16] = std::array::from_fn(|texel| texel);
		order.sort_by(|&a, &b| along[b].total_cmp(&along[a]));
		for (place, &texel) in order.iter().enumerate() {
			weights[place + 1][lane] = weights[place][lane] + weight[texel] / whole;
			for c in 0..3 {
				sums[place + 1][c][lane] = sums[place][c][lane] + about[texel][c] * (weight[texel] / whole);
			}
		}
		for c in 0..3 {
			means[c][lane] = mean[c];
		}
		orders[lane] = order;
		open[lane] = open_places(colours, &order);
	}
	// the codes of a split's two colours in each lane, and what they leave (less what every split leaves)
	let fit = |split: &Split| -> ([[Lanes; 2]; 3], Lanes) {
		let [i, j, k] = split.ends;
		let (mut aa, mut bb, mut ab) = ([0f32; LANES], [0f32; LANES], [0f32; LANES]);
		let (mut first, mut second) = ([0f32; LANES], [0f32; LANES]);
		for lane in 0..LANES {
			let (one, two) = (weights[j][lane] - weights[i][lane], weights[k][lane] - weights[j][lane]);
			aa[lane] = weights[i][lane] + (4.0 * one + two) * (1.0 / 9.0);
			bb[lane] = weights[16][lane] - weights[k][lane] + (4.0 * two + one) * (1.0 / 9.0);
			ab[lane] = (one + two) * (2.0 / 9.0);
			// (no lane's is 0: every texel counts and the split takes two steps. A lane without a block has 0 / 1.)
			let det = (aa[lane] * bb[lane] - ab[lane] * ab[lane]).max(1e-9);
			first[lane] = (bb[lane] + ab[lane]) / det;
			second[lane] = -(aa[lane] + ab[lane]) / det;
		}
		let (mut codes, mut error) = ([[[0f32; LANES]; 2]; 3], [0f32; LANES]);
		for c in 0..3 {
			for lane in 0..LANES {
				let x = (sums[i][c][lane] + sums[j][c][lane] + sums[k][c][lane]) * (1.0 / 3.0);
				let mean = means[c][lane];
				let (a, b) = (nearest_code(x * first[lane] + mean, STEPS[c]), nearest_code(x * second[lane] + mean, STEPS[c]));
				(codes[c][0][lane], codes[c][1][lane]) = (a, b);
				let (a, b) = (a * (1.0 / STEPS[c]) - mean, b * (1.0 / STEPS[c]) - mean);
				error[lane] += a * a * aa[lane] + b * b * bb[lane] + 2.0 * (a * b * ab[lane] - x * (a - b));
			}
		}
		(codes, error)
	};
	let mut least = [f32::MAX; LANES];
	let mut best = [0usize; LANES];
	for (index, split) in splits().iter().enumerate() {
		let error = fit(split).1;
		for lane in 0..LANES {
			if error[lane] < least[lane] && open[lane] & split.cuts == split.cuts {
				(least[lane], best[lane]) = (error[lane], index);
			}
		}
	}
	std::array::from_fn(|lane| {
		if lane >= blocks.len() {
			return [0; 8];
		}
		let split = &splits()[best[lane]];
		let codes = fit(split).0.map(|ends| ends.map(|code| code[lane] as u32));
		let mut indices = [0u8; 16];
		for (place, &texel) in orders[lane].iter().enumerate() {
			indices[texel] = split.step(place);
		}
		pack_colour(codes.map(|code| code[0]), codes.map(|code| code[1]), &indices)
	})
}

/// The code of a channel of `steps` steps nearest a value (cut to 0 to 1), without the rounding instruction plain x86-64 lacks: a number under
/// 2^22 to the nearest whole one.
#[inline(always)]
fn nearest_code(value: f32, steps: f32) -> f32 {
	const WHOLE: f32 = 8_388_608.0;
	(value.clamp(0.0, 1.0) * steps + WHOLE) - WHOLE
}

/// The BC1 colour blocks of up to [`LANES`] blocks' green values under one even red and no blue: [`colour_blocks`] of one channel in place
/// of three.
pub(crate) fn green_blocks(blocks: &[[u8; 16]], red: u8) -> [[u8; 8]; LANES] {
	let mut orders = [[0usize; 16]; LANES];
	let mut open = [0u32; LANES];
	let mut means = [0f32; LANES];
	let mut sums = [[0f32; LANES]; 17];
	for (lane, block) in blocks.iter().enumerate() {
		let values = block.map(|value| value as f32 / 255.0);
		let mean = values.iter().sum::<f32>() / 16.0;
		let mut order: [usize; 16] = std::array::from_fn(|texel| texel);
		order.sort_by(|&a, &b| block[b].cmp(&block[a]));
		for (place, &texel) in order.iter().enumerate() {
			sums[place + 1][lane] = sums[place][lane] + (values[texel] - mean);
		}
		means[lane] = mean;
		orders[lane] = order;
		open[lane] = open_places(block, &order);
	}
	let steps = STEPS[1];
	let ends = |split: &Split| ends_of(split, split.ends.map(|end| &sums[end]), &means, steps);
	let mut least = [f32::MAX; LANES];
	let mut best = [0f32; LANES];
	for (index, split) in splits().iter().enumerate() {
		let ([first, second], x) = ends(split);
		for lane in 0..LANES {
			let (a, b) = (first[lane] * (1.0 / steps) - means[lane], second[lane] * (1.0 / steps) - means[lane]);
			let error = a * a * split.aa + b * b * split.bb + 2.0 * (a * b * split.ab - x[lane] * (a - b));
			let better = error < least[lane] && open[lane] & split.cuts == split.cuts;
			least[lane] = if better { error } else { least[lane] };
			best[lane] = if better { index as f32 } else { best[lane] };
		}
	}
	std::array::from_fn(|lane| match blocks.get(lane) {
		None => [0; 8],
		Some(block) if block.iter().all(|value| *value == block[0]) => flat_block([red, block[0], 0]),
		Some(_) => {
			let split = &splits()[best[lane] as usize];
			let codes = ends(split).0.map(|code| [(red as u32 * 31 + 127) / 255, code[lane] as u32, 0]);
			let mut indices = [0u8; 16];
			for (place, &texel) in orders[lane].iter().enumerate() {
				indices[texel] = split.step(place);
			}
			pack_colour(codes[0], codes[1], &indices)
		}
	})
}

/// Channel `c` of the two colours that draw the texels of each lane, split as `split`, with the least squares, as the nearest codes
/// ([`STEPS`]), and the texels' sum by the first colour's share, about their mean.
#[inline(always)]
fn colours_of(split: &Split, sums: &[[Lanes; 3]; 17], means: &[Lanes; 3], c: usize) -> ([Lanes; 2], Lanes) {
	ends_of(split, split.ends.map(|end| &sums[end][c]), &means[c], STEPS[c])
}

/// [`colours_of`] a channel of `steps` steps, by the sums of the texels before each of the split's ends.
#[inline(always)]
fn ends_of(split: &Split, [i, j, k]: [&Lanes; 3], mean: &Lanes, steps: f32) -> ([Lanes; 2], Lanes) {
	let (mut first, mut second, mut x) = ([0f32; LANES], [0f32; LANES], [0f32; LANES]);
	for lane in 0..LANES {
		x[lane] = (i[lane] + j[lane] + k[lane]) * (1.0 / 3.0);
		first[lane] = nearest_code(x[lane] * split.first + mean[lane], steps);
		second[lane] = nearest_code(x[lane] * split.second + mean[lane], steps);
	}
	([first, second], x)
}

/// The direction the colours, about their mean, spread the most (not of length 1).
fn main_axis(about: &Colours) -> [f32; 3] {
	let mut spread = [[0f32; 3]; 3];
	for colour in about {
		for (row, value) in spread.iter_mut().zip(colour) {
			for (sum, other) in row.iter_mut().zip(colour) {
				*sum += value * other;
			}
		}
	}
	let mut axis = [1f32; 3];
	for _ in 0..12 {
		let next = spread.map(|row| row[0] * axis[0] + row[1] * axis[1] + row[2] * axis[2]);
		let largest = next.iter().fold(0f32, |largest, value| largest.max(value.abs()));
		if largest <= f32::MIN_POSITIVE {
			break;
		}
		axis = next.map(|value| value / largest);
	}
	axis
}

#[cfg(test)]
mod tests {
	use super::*;

	fn chain(rgba: &[u8], width: u32, bc: bool, has_alpha: bool) -> Image {
		let mut chain = MaterialChain::new(width, rgba.len() as u32 / 4 / width, bc);
		rgba.chunks_exact(width as usize * 4).for_each(|row| chain.push(row));
		chain.finish(has_alpha)
	}

	/// Texels that differ between neighbours and drift over the map, some of them clear.
	fn pattern(width: usize, height: usize) -> Vec<u8> {
		let wave = |x: usize, y: usize, by: usize| ((x * 7 + y * 5 + x * y % 11 * by) % 256) as u8;
		(0..width * height).flat_map(|at| [wave(at % width, at / width, 9), wave(at % width, at / width, 4), wave(at / width, at % width, 13), wave(at % width, at / width, 17)]).collect()
	}

	/// One white texel on black: a halving gives the four texels outward from it 0.3793, 0.1345, -0.0061 and -0.0078 of its light each
	/// way (light below none is none), past the map's edge on its other side. A client's levels of a published map (2022 Brick's alpha
	/// variant on a slab) come out of the map with these.
	/// Source: studio-automation sim-84ee404, maps2 of 2026-12-24 18:46 UTC (alp4w)
	#[test]
	fn a_smaller_level_is_the_one_before_under_a_mitchell_filter_that_wraps() {
		let taps = taps(16).unwrap();
		assert_eq!((taps[0].0, taps[0].1.len()), (-3, 8));
		for (tap, want) in [-0.0078, -0.0061, 0.1345, 0.3793, 0.3793, 0.1345, -0.0061, -0.0078].into_iter().enumerate() {
			assert!((taps[3].1[tap] - want).abs() < 5e-5, "tap {tap}: {} not {want}", taps[3].1[tap]);
		}
		for (at, near) in [((6, 6), [(3, 0.3793), (2, 0.1345), (4, -0.0061)]), ((0, 0), [(0, 0.3793), (7, 0.1345), (1, -0.0061)])] {
			let rgba: Vec<u8> = (0..16 * 16).flat_map(|index| if (index % 16, index / 16) == at { [255; 4] } else { [0, 0, 0, 255] }).collect();
			let image = chain(&rgba, 16, false, false);
			for (x, across) in near {
				for (y, down) in near {
					let want = if across < 0.0 || down < 0.0 { 0.0 } else { f32::sqrt(across * down) * 255.0 };
					// (two shares below none make one above it)
					let want = if across < 0.0 && down < 0.0 { f32::sqrt(across * down) * 255.0 } else { want };
					let texel = image.levels[1][(y * 8 + x) * 4] as f32;
					assert!((texel - want).abs() < 0.6, "{at:?}: {texel} at {x}, {y}, not {want}");
				}
			}
		}
	}

	/// Made as its rows come, a chain is the one made from whole levels: sides that halve evenly, odd ones, long ones and tiny ones.
	#[test]
	fn a_chain_made_by_rows_is_the_one_made_whole() {
		for (width, height) in [(64, 64), (16, 128), (40, 24), (12, 20), (21, 35), (4, 4), (2, 9), (1, 6), (7, 1), (1, 1)] {
			let rgba = pattern(width, height);
			let image = chain(&rgba, width as u32, false, true);
			let (mut w, mut h) = (width, height);
			let mut light: Vec<f32> = rgba.iter().enumerate().map(|(index, &value)| if index % 4 == 3 { value as f32 / 255.0 } else { linear()[value as usize] }).collect();
			assert_eq!(image.levels.len(), layout::full_chain_len(width as u32, height as u32, 1) as usize);
			for (level, made) in image.levels.iter().enumerate() {
				assert_eq!(made.len(), w * h * 4);
				for (index, (&byte, &value)) in made.iter().zip(&light).enumerate() {
					let want = if index % 4 == 3 { value } else { value.sqrt() } * 255.0;
					assert!((byte as f32 - want).abs() < 0.51, "{width} x {height}, level {level}, {index}: {byte} not {want}");
				}
				let halve = |light: &[f32], w: usize, h: usize, down: bool| -> Vec<f32> {
					let side = if down { h } else { w };
					let Some(taps) = taps(side) else { return light.to_vec() };
					let (w2, h2) = if down { (w, h / 2) } else { (w / 2, h) };
					(0..w2 * h2 * 4)
						.map(|index| {
							let (x, y, c) = (index / 4 % w2, index / 4 / w2, index % 4);
							let (start, weights) = &taps[if down { y } else { x }];
							weights.iter().enumerate().map(|(tap, weight)| {
								let from = (start + tap as isize).rem_euclid(side as isize) as usize;
								light[if down { (from * w + x) * 4 + c } else { (y * w + from) * 4 + c }] * weight
							}).sum()
						})
						.collect()
				};
				light = halve(&light, w, h, false);
				w = (w / 2).max(1);
				light = halve(&light, w, h, true);
				h = (h / 2).max(1);
				light.iter_mut().for_each(|value| *value = value.clamp(0.0, 1.0));
			}
		}
	}

	/// A block's two colours are those of the split, of all 969 there are, that leaves the least squares: worked out here the long way,
	/// with the weights of 0, a third, two thirds and one summed texel by texel.
	/// Of a client's own blocks with some contrast, read off a slab at a quarter of the map's size, 96 to 100 % have this fit's two colours
	/// to the code. Every other round's texels count unevenly, as an image's do by their alpha: a client's texels of a published image are 1.0
	/// and 1.3 levels of 255 (64 x 64 and 256 x 256 level) from this fit's by alpha, 2.0 from its even one's and 4.8 and 4.6 from the image's.
	/// Source: studio-automation sim-84ee404, maps2 of 2026-12-24 18:46 UTC (alp4w, tex4)
	#[test]
	fn a_blocks_colours_are_the_best_splits_least_squares() {
		let mut seed = 1u32;
		let mut next = || {
			seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
			(seed >> 8) as f32 / 16777216.0
		};
		for round in 0..120 {
			let (base, spread): ([f32; 3], [f32; 3]) = (std::array::from_fn(|_| next()), std::array::from_fn(|_| next() * 0.4));
			let colours: Colours = std::array::from_fn(|_| {
				let along = next();
				std::array::from_fn(|c| ((base[c] + spread[c] * along + 0.05 * next()).clamp(0.0, 1.0) * 255.0).round() / 255.0)
			});
			let by_alpha = round % 2 == 1;
			let counts: [f32; 16] = std::array::from_fn(|_| if by_alpha { ((next() * 255.0).round() + 1.0) / 256.0 } else { 1.0 });
			let whole = counts.iter().sum::<f32>();
			let block = if by_alpha { uneven_blocks(&[(0, colours, counts)])[0] } else { colour_blocks(&[(0, colours)])[0] };
			// what the block draws, and its squares
			let decoded = |block: [u8; 8]| -> [[f64; 3]; 16] {
				let ends = [[block[0], block[1]], [block[2], block[3]]].map(|end| u16::from_le_bytes(end) as u32).map(|code| [(code >> 11) as f64 / 31.0, (code >> 5 & 63) as f64 / 63.0, (code & 31) as f64 / 31.0]);
				let steps = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
				std::array::from_fn(|texel| {
					let second = [0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0][(steps >> (2 * texel) & 3) as usize];
					std::array::from_fn(|c| ends[0][c] * (1.0 - second) + ends[1][c] * second)
				})
			};
			let squares = |drawn: &[[f64; 3]; 16]| -> f64 { (0..16).map(|t| (counts[t] / whole * 16.0) as f64 * (0..3).map(|c| (drawn[t][c] - colours[t][c] as f64).powi(2)).sum::<f64>()).sum() };
			let mean: [f32; 3] = std::array::from_fn(|c| (0..16).map(|t| counts[t] * colours[t][c]).sum::<f32>() / whole);
			let axis = main_axis(&std::array::from_fn(|t| std::array::from_fn(|c| (colours[t][c] - mean[c]) * counts[t].sqrt())));
			let along = |texel: usize| (0..3).map(|c| (colours[texel][c] - mean[c]) * axis[c]).sum::<f32>();
			let mut order: Vec<usize> = (0..16).collect();
			order.sort_by(|&a, &b| along(b).total_cmp(&along(a)));
			let mut least = f64::MAX;
			for i in 0..=16 {
				for j in i..=16 {
					for k in j..=16 {
						let mut share = [0f64; 16];
						for (place, &texel) in order.iter().enumerate() {
							share[texel] = [1.0, 2.0 / 3.0, 1.0 / 3.0, 0.0][[i, j, k].iter().filter(|&&end| place >= end).count()];
						}
						let sum = |of: &dyn Fn(usize) -> f64| (0..16).map(|t| of(t) * counts[t] as f64).sum::<f64>();
						let (aa, bb, ab) = (sum(&|t| share[t] * share[t]), sum(&|t| (1.0 - share[t]).powi(2)), sum(&|t| share[t] * (1.0 - share[t])));
						let det = aa * bb - ab * ab;
						if det < 1e-6 {
							continue;
						}
						let ends: [[f64; 2]; 3] = std::array::from_fn(|c| {
							let (ax, bx) = (sum(&|t| share[t] * colours[t][c] as f64), sum(&|t| (1.0 - share[t]) * colours[t][c] as f64));
							[(ax * bb - bx * ab) / det, (bx * aa - ax * ab) / det].map(|value| (value.clamp(0.0, 1.0) * STEPS[c] as f64).round() / STEPS[c] as f64)
						});
						least = least.min(squares(&std::array::from_fn(|t| std::array::from_fn(|c| ends[c][0] * share[t] + ends[c][1] * (1.0 - share[t])))));
					}
				}
			}
			let made = squares(&decoded(block));
			assert!((made - least).abs() < 1e-5, "round {round}: {made} for {least}");
		}
	}

	/// Texels of one colour take one step, in every fit: greys of few values, as a grey map's blocks have them, by one channel, by three and by
	/// an uneven count.
	/// Source: studio-automation audit-materials-soft-pre-2022 of 2026-12-17 ([`open_places`])
	#[test]
	fn equal_texels_take_the_same_step() {
		let mut seed = 5u32;
		for round in 0..600 {
			let greys: [u8; 16] = std::array::from_fn(|_| {
				seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
				60 + (round / 4) as u8 + ((seed >> 16) % (2 + round % 7)) as u8 * 3
			});
			if greys.iter().all(|&grey| grey == greys[0]) {
				continue;
			}
			let colours: Colours = greys.map(|grey| [grey as f32 / 255.0; 3]);
			let counts: [f32; 16] = std::array::from_fn(|texel| (texel as f32 + 1.0) / 16.0);
			for block in [colour_blocks(&[(0, colours)])[0], green_blocks(&[greys], 0)[0], uneven_blocks(&[(0, colours, counts)])[0]] {
				let steps = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
				let step = |texel: usize| (steps >> (2 * texel)) & 3;
				assert!((0..16).all(|a| (0..a).all(|b| greys[a] != greys[b] || step(a) == step(b))), "{greys:?}: {block:?}");
			}
		}
	}

	/// A material's block that varies by one level is one colour more often than not, always one within 2 of its texels, and one that varies by
	/// 40 keeps its detail.
	/// Source: studio-automation audit-materials-soft-pre-2022 of 2026-12-17 ([`or_even`])
	#[test]
	fn a_nearly_even_block_is_one_colour() {
		let drawn = |grey: u8, span: usize| -> (u8, bool) {
			let texels: [u8; 16] = std::array::from_fn(|texel| grey + (texel * 7 % 16 * span / 16) as u8);
			let block = encode_level(&texels.map(|value| [value, value, value, 255]).concat(), 4, 4)[8..].to_vec();
			let image = crate::to_rgba8(&Image { format: PixelFormat::Bc1, levels: vec![block], ..Image::from_rgba8(4, 4, vec![0; 64]) });
			let greens: Vec<u8> = image.levels[0].chunks_exact(4).map(|texel| texel[1]).collect();
			let furthest = greens.iter().zip(texels).map(|(&green, texel)| green.abs_diff(texel)).max().unwrap();
			(furthest, greens.iter().all(|&green| green == greens[0]))
		};
		let faint: Vec<_> = (60..200).map(|grey| drawn(grey, 2)).collect();
		assert!(faint.iter().all(|&(furthest, _)| furthest <= 2), "{faint:?}");
		assert!(faint.iter().filter(|(_, even)| *even).count() > 70, "{faint:?}");
		assert!((60..200).all(|grey| matches!(drawn(grey, 40), (0..=8, false))));
	}

	/// The blocks, a batch at a time or a level's first rows last, are each made of their own texels; an opaque map keeps the colour
	/// blocks alone, and one whose sides aren't whole blocks none.
	#[test]
	fn blocks_draw_their_level() {
		for (width, height) in [(64, 64), (32, 512), (512, 32)] {
			let mut rgba = pattern(width, height);
			// (smooth enough for blocks to follow)
			for (index, value) in rgba.iter_mut().enumerate() {
				let (x, y) = (index / 4 % width, index / 4 / width);
				*value = (120.0 + 20.0 * (index % 4) as f32 + 60.0 * (x as f32 / width as f32 * std::f32::consts::TAU).sin() * (y as f32 / height as f32 * std::f32::consts::TAU).cos()) as u8;
			}
			let [clear, opaque, plain] = [(true, true), (true, false), (false, true)].map(|(bc, alpha)| chain(&rgba, width as u32, bc, alpha));
			assert_eq!((clear.format, opaque.format, plain.format), (PixelFormat::Bc3, PixelFormat::Bc1, PixelFormat::Rgba8));
			assert!(clear.has_alpha && !opaque.has_alpha);
			for (bc3, bc1) in clear.levels.iter().zip(&opaque.levels) {
				assert_eq!(bc3.len(), 2 * bc1.len());
				assert!(bc3.chunks_exact(16).zip(bc1.chunks_exact(8)).all(|(bc3, bc1)| bc3[8..] == *bc1));
			}
			for (level, (drawn, texels)) in crate::to_rgba8(&clear).levels.iter().zip(&plain.levels).enumerate().take(3) {
				let furthest = drawn.iter().zip(texels).map(|(&a, &b)| a.abs_diff(b)).max().unwrap();
				assert!(furthest <= 24 + 14 * level as u8, "{width} x {height}, level {level}: {furthest}");
			}
		}
		assert_eq!(chain(&pattern(12, 6), 12, true, true).format, PixelFormat::Rgba8);
	}

	/// A map's alpha takes the steps that leave the least. Before, eight steps between a block's least and most.
	#[test]
	fn a_maps_alpha_takes_the_steps_that_leave_the_least() {
		// fifteen texels in a narrow band and one far off
		let alpha: [u8; 16] = std::array::from_fn(|at| if at == 9 { 250 } else { 100 + 3 * at as u8 });
		let rgba: Vec<u8> = alpha.iter().flat_map(|&alpha| [90, 120, 60, alpha]).collect();
		let block = encode_level(&rgba, 4, 4);
		assert_eq!(block[..8], least_error_block(&alpha));
		assert_ne!(block[..8], crate::encode::bc4_block(&alpha));
	}

	/// A block of one alpha has a material map's colours, whatever that alpha is, and a clear texel's own colour (red among a ramp of greys)
	/// doesn't move its block's two.
	#[test]
	fn an_images_blocks_count_a_texel_by_its_alpha() {
		let mut rgba = pattern(64, 64);
		rgba.chunks_exact_mut(4).enumerate().for_each(|(at, texel)| texel[3] = (at % 64 / 4 * 17) as u8);
		assert_eq!(encode_image_level(&rgba, 64, 64), encode_level(&rgba, 64, 64));
		let ramp = |clear: [u8; 3]| -> Vec<u8> { (0..16u8).flat_map(|at| if at == 5 { [clear[0], clear[1], clear[2], 0] } else { [at * 17, at * 17, at * 17, 255] }).collect() };
		let [red, grey] = [[255, 0, 0], [85, 85, 85]].map(|clear| encode_image_level(&ramp(clear), 4, 4));
		assert_eq!(red[8..12], grey[8..12]);
		assert_ne!(encode_level(&ramp([255, 0, 0]), 4, 4)[8..12], grey[8..12]);
	}

	/// How long a 1024 x 1024 map takes, and the same one as an image, whose texels count by their alpha, beside the 1-3-3-1 levels in BC7 that
	/// materials had before (for a person: `--ignored --nocapture`).
	#[test]
	#[ignore = "a timing"]
	fn a_maps_time() {
		let rgba = pattern(1024, 1024);
		for _ in 0..5 {
			let start = std::time::Instant::now();
			let image = chain(&rgba, 1024, true, true);
			let packed = start.elapsed();
			let streamed = |filter, space, format| {
				let start = std::time::Instant::now();
				let mut chain = crate::ChainEncoder::new(1024, 1024, filter, space, format, true).unwrap();
				rgba.chunks_exact(1024 * 4).for_each(|row| chain.push(row));
				assert_eq!(chain.finish(true).levels.len(), image.levels.len());
				start.elapsed()
			};
			let as_image = streamed(crate::MipFilter::Box, crate::MipSpace::Stored, PixelFormat::Bc3);
			let before = streamed(crate::MipFilter::Triangle, crate::MipSpace::Linear, PixelFormat::Bc7);
			println!("{packed:?} for {} levels, {as_image:?} as an image, {before:?} in BC7", image.levels.len());
		}
	}
}
