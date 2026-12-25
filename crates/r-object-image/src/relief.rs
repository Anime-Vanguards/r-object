//! The blocks a Roblox client keeps a material's normal map in, read off a client's pictures (r-object's notes/materials.md, "Sharpness
//! and relief"): x lies in the eight steps of a BC3 block's alpha ([`least_error_block`]), y in the four steps of the green of its colour
//! block, a cluster fit as a colour map's ([`green_blocks`]) with nothing in the other two channels; z is made from them when it is
//! read.

use crate::PixelFormat;
use crate::encode::LevelEncoder;
use crate::material::{LANES, green_blocks};

/// A `width` x `height` level of a normal map (x in red, y in green), as BC3 blocks with x in alpha and y in green.
pub fn normal_level(width: u32, height: u32) -> LevelEncoder {
	let encode = |rgba: &[u8], width, height| {
		let greens = greens(&channel(rgba, width, height, 1), u8::MAX);
		channel(rgba, width, height, 0).iter().zip(greens).flat_map(|(x, y)| [least_error_block(x), y].concat()).collect()
	};
	LevelEncoder::with(PixelFormat::Bc3, encode, width, height)
}

/// One channel of each block of RGBA8 texels: blocks past an edge repeat its last texels.
fn channel(rgba: &[u8], width: u32, height: u32, channel: usize) -> Vec<[u8; 16]> {
	let (width, height) = (width as usize, height as usize);
	let across = width.div_ceil(4);
	let block = |index: usize| {
		std::array::from_fn(|texel| {
			let (x, y) = ((index % across * 4 + texel % 4).min(width - 1), (index / across * 4 + texel / 4).min(height - 1));
			rgba[(y * width + x) * 4 + channel]
		})
	};
	(0..across * height.div_ceil(4)).map(block).collect()
}

/// The colour halves of blocks with these values in green, under an even red.
fn greens(blocks: &[[u8; 16]], red: u8) -> Vec<[u8; 8]> {
	blocks.chunks(LANES).flat_map(|blocks| green_blocks(blocks, red).into_iter().take(blocks.len())).collect()
}

/// The eight steps from a block's first value to its second, in the order its indices name them.
fn steps(ends: [u8; 2]) -> [u8; 8] {
	let [first, second] = ends.map(u32::from);
	std::array::from_fn(|index| match index as u32 {
		0 => first as u8,
		1 => second as u8,
		index => ((first * (8 - index) + second * (index - 1)) / 7) as u8,
	})
}

/// The step nearest each of 16 values, the first of two as near, and the sum of the squares left.
fn nearest(values: &[u8; 16], ends: [u8; 2]) -> ([u8; 16], u32) {
	let steps = steps(ends);
	let mut left = 0;
	let indices = values.map(|value| {
		let off = |index: usize| (steps[index].abs_diff(value) as u32).pow(2);
		let index = (1..8).fold(0, |best, index| if off(index) < off(best) { index } else { best });
		left += off(index);
		index as u8
	});
	(indices, left)
}

/// The two values that draw 16 texels at these steps with the least squares, cut to whole numbers, the larger first; `None` where all
/// lie on one step.
fn least_squares(values: &[u8; 16], indices: &[u8; 16]) -> Option<[u8; 2]> {
	let (mut aa, mut bb, mut ab, mut first, mut second) = (0f32, 0f32, 0f32, 0f32, 0f32);
	for (&value, &index) in values.iter().zip(indices) {
		let a = if index < 2 { 1.0 - index as f32 } else { (8.0 - index as f32) / 7.0 };
		let b = 1.0 - a;
		aa += a * a;
		bb += b * b;
		ab += a * b;
		first += a * value as f32;
		second += b * value as f32;
	}
	let det = aa * bb - ab * ab;
	// (15 / 49 at the least where two steps are taken)
	if det < 0.1 {
		return None;
	}
	let ends = [(first * bb - second * ab) / det, (second * aa - first * ab) / det].map(|end| end as u8);
	Some([ends[0].max(ends[1]), ends[0].min(ends[1])])
}

/// The alpha half of a BC3 block of 16 values: its ends a 34th of their span within the least and the most, then the least squares ends
/// of the steps taken, again and again while that leaves less. After `QuickCompress::compressDXT5A` of the NVIDIA Texture Tools
/// (castano/nvidia-texture-tools at aeddd65f81d3, MIT: THIRD_PARTY_NOTICES.md).
pub(crate) fn least_error_block(values: &[u8; 16]) -> [u8; 8] {
	let (low, high) = values.iter().fold((u8::MAX, u8::MIN), |(low, high), &value| (low.min(value), high.max(value)));
	let within = (high - low) / 34;
	let mut ends = [high - within, low + within];
	let (mut indices, mut left) = nearest(values, ends);
	for _ in 0..8 {
		let Some(next) = least_squares(values, &indices) else { break };
		let (taken, leaves) = nearest(values, next);
		if leaves >= left {
			break;
		}
		let settled = taken == indices;
		(ends, indices, left) = (next, taken, leaves);
		if settled {
			break;
		}
	}
	let bits = indices.iter().enumerate().fold(0u64, |bits, (texel, &index)| bits | (index as u64) << (3 * texel));
	let mut block = [0; 8];
	block[..2].copy_from_slice(&ends);
	block[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
	block
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::Image;

	/// Slopes that turn within a block and over the map.
	fn relief(side: u32) -> Vec<u8> {
		let wave = |at: u32, by: f32| ((at as f32 * by).sin() * 60.0 + 127.5) as u8;
		(0..side * side).flat_map(|at| [wave(at % side + at / side, 0.7), wave(at / side * 2 + at % side, 0.4), 230, 255]).collect()
	}

	/// The values a block's alpha half draws.
	fn drawn(block: [u8; 8]) -> [u8; 16] {
		let steps = steps([block[0], block[1]]);
		let bits = u64::from_le_bytes(block) >> 16;
		std::array::from_fn(|texel| steps[(bits >> (3 * texel) & 7) as usize])
	}

	/// A block's x never lies further off, all told, than the plain least and most leave it, and its ends follow the rule worked out by hand:
	/// 16 values from 100 to 168, four each at 100, 110, 158 and 168, begin 2 within (68 / 34) at 166 and 102, and end at the least
	/// squares ends of the steps taken.
	/// A client's own normal maps are packed so: sunlit relief is nearer to a client's with these blocks than with none on five of six
	/// materials, and than with the same blocks half a block aside on all six (on Carpet 1.74 % of the light is left, 1.95 without blocks, 2.37
	/// with them aside and 1.86 with the plain least and most).
	/// Source: studio-automation sim-84ee404, mat-sun-s0 and mat-amb-s0 of 2026-12-24
	#[test]
	fn a_blocks_x_takes_the_ends_that_leave_the_least() {
		let values: [u8; 16] = std::array::from_fn(|texel| [100, 110, 158, 168][texel % 4]);
		let (indices, left) = nearest(&values, [166, 102]);
		assert_eq!((indices[0], indices[1], indices[2], indices[3], left), (1, 7, 2, 0, 4 * (4 + 1 + 4 + 4)));
		let block = least_error_block(&values);
		assert!(nearest(&values, [block[0], block[1]]).1 <= left);
		let mut seed = 7u32;
		for round in 0..160 {
			let values: [u8; 16] = std::array::from_fn(|_| {
				seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
				(90 + (seed >> 16) % (1 + round)) as u8
			});
			let block = least_error_block(&values);
			let off = |drawn: [u8; 16]| -> u32 { drawn.iter().zip(&values).map(|(&drawn, &value)| (drawn.abs_diff(value) as u32).pow(2)).sum() };
			let (low, high) = (*values.iter().min().unwrap(), *values.iter().max().unwrap());
			let within = (high - low) / 34;
			assert!(block[0] >= block[1], "round {round}");
			assert!(off(drawn(block)) <= nearest(&values, [high - within, low + within]).1, "round {round}");
		}
		assert_eq!(least_error_block(&[131; 16]), [131, 131, 0, 0, 0, 0, 0, 0]);
	}

	/// The green fitted on its own is the fit of all three channels where the other two are even: block for block the same.
	#[test]
	fn a_green_fitted_alone_is_the_colour_fits() {
		let mut seed = 11u32;
		let blocks: Vec<[u8; 16]> = (0..400)
			.map(|round| {
				std::array::from_fn(|_| {
					seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
					(40 + round / 4 + (seed >> 16) % (2 + round / 4)) as u8
				})
			})
			.collect();
		for (block, green) in blocks.iter().zip(greens(&blocks, 0)).filter(|(block, _)| block.iter().any(|value| *value != block[0])) {
			let colours: crate::material::Colours = block.map(|value| [0.0, value as f32 / 255.0, 0.0]);
			assert_eq!(green, crate::material::colour_blocks(&[(0, colours)])[0], "{block:?}");
		}
	}

	/// A normal map's x comes back from its blocks' alpha and its y from their green, each near what went in.
	#[test]
	fn a_normal_map_comes_back_from_the_channels_a_client_keeps_it_in() {
		let side = 32;
		let rgba = relief(side);
		let mut level = normal_level(side, side);
		rgba.chunks_exact(side as usize * 4).for_each(|row| level.push(row));
		let blocks = Image { format: PixelFormat::Bc3, levels: vec![level.finish()], ..Image::from_rgba8(side, side, vec![0; (side * side * 4) as usize]) };
		let normal = crate::to_rgba8(&blocks);
		for (texel, normal) in rgba.chunks_exact(4).zip(normal.levels[0].chunks_exact(4)) {
			assert!(texel[0].abs_diff(normal[3]) <= 9, "x {} drawn {}", texel[0], normal[3]);
			assert!(texel[1].abs_diff(normal[1]) <= 24, "y {} drawn {}", texel[1], normal[1]);
		}
	}
}
