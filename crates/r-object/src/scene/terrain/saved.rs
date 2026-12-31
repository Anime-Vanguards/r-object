//! Saved Terrain.SmoothGrid, adapted from r-engine's src/world/terrain_saved.rs (04f24636, GPL-2.0-or-later).
//! Its format description credits checkraisefold/rbx-dom@45cc9de5, docs/smooth-grid.md (MIT, rbx-dom PR 444).
//! r-engine checked its own saved places against Studio 0.751 (studio_terrain_saved).

use glam::IVec3;

use super::{AIR_SLOT, CHUNK, Cell, Voxels};

const START: [u8; 2] = [1, 5];
const BLOCK: i32 = 32;
const BLOCK_CELLS: i32 = BLOCK * BLOCK * BLOCK;
const FARTHEST: i32 = 1 << 18;
// r-engine's expansion limit, counting a repeated block each time, even outside the renderer's extents.
const MOST_CHUNKS: usize = 1 << 15;

pub(super) fn decode(bytes: &[u8]) -> Result<Voxels, String> {
	let saved = bytes.strip_prefix(&START).ok_or("unsupported SmoothGrid header")?;
	// Validate the whole stream and bound the expansion before allocating any chunks.
	let count = chunks(saved).ok_or("invalid or truncated SmoothGrid")?;
	if count > MOST_CHUNKS {
		return Err(format!("SmoothGrid exceeds {MOST_CHUNKS} filled chunks"));
	}
	let mut voxels = Voxels::default();
	if count != 0 {
		runs(saved, |_, block, from, to, cell| {
			for index in from..to {
				voxels.set(block * BLOCK + within(index), cell);
			}
		})
		.ok_or("invalid or truncated SmoothGrid")?;
	}
	Ok(voxels)
}

fn chunks(saved: &[u8]) -> Option<usize> {
	let (mut count, mut last, mut filled) = (0, 0, 0_u8);
	runs(saved, |nth, _, from, to, _| {
		if nth != last {
			count += filled.count_ones() as usize;
			(last, filled) = (nth, 0);
		}
		// Each row of 16 belongs to one of the block's eight chunks.
		for row in from / CHUNK..=(to - 1) / CHUNK {
			let half = within(row * CHUNK) / CHUNK;
			filled |= 1 << (half.x * 4 + half.y * 2 + half.z);
		}
	})?;
	Some(count + filled.count_ones() as usize)
}

fn within(index: i32) -> IVec3 {
	IVec3::new(index % BLOCK, index / (BLOCK * BLOCK), index / BLOCK % BLOCK)
}

fn runs(mut rest: &[u8], mut each: impl FnMut(usize, IVec3, i32, i32, Cell)) -> Option<()> {
	let mut block = IVec3::ZERO;
	let mut nth = 0;
	while !rest.is_empty() {
		let (place, after) = rest.split_first_chunk::<12>()?;
		rest = after;
		// Three signed block deltas, big endian with their bytes interleaved.
		let axis = |at: usize| i32::from_be_bytes([place[at], place[at + 3], place[at + 6], place[at + 9]]);
		block = block.wrapping_add(IVec3::new(axis(0), axis(1), axis(2)));
		if block.min_element() < -FARTHEST || block.max_element() > FARTHEST {
			return None;
		}
		let mut next = || {
			let (&byte, after) = rest.split_first()?;
			rest = after;
			Some(byte)
		};
		let mut at = 0;
		while at < BLOCK_CELLS {
			let head = next()?;
			let slot = head & 63;
			let solid = if head & 64 != 0 { next()? } else { 255 };
			let more = if head & 128 != 0 { next()? } else { 0 };
			if head & 128 != 0 && more == 0 {
				// Like r-engine's recording, keep just the ground in a mixed cell.
				next()?;
			}
			let end = at + i32::from(more) + 1;
			if end > BLOCK_CELLS {
				return None;
			}
			if slot != AIR_SLOT {
				// RVoxels carries the saved slot and occupancy byte unchanged, including Water and byte zero.
				each(nth, block, at, end, Cell { slot, solid, liquid: 0 });
			}
			at = end;
		}
		nth += 1;
	}
	Some(())
}

#[cfg(test)]
mod tests {
	use super::*;

	/// An original block in the form used by r-engine's terrain_saved tests, padded with Air.
	fn block(delta: [i32; 3], runs: &[u8], cells: i32) -> Vec<u8> {
		let axes = delta.map(i32::to_be_bytes);
		let mut bytes: Vec<u8> = (0..12).map(|i| axes[i % 3][i / 3]).collect();
		bytes.extend(runs);
		let mut left = BLOCK_CELLS - cells;
		while left > 1 {
			let run = left.min(256);
			bytes.extend([128, (run - 1) as u8]);
			left -= run;
		}
		bytes.extend(std::iter::repeat_n(0, left as usize));
		bytes
	}

	#[test]
	fn smooth_grid_preserves_slots_occupancies_and_signed_deltas() {
		let mut bytes = START.to_vec();
		// Sand with water, a 256th of Grass, then two Water cells.
		bytes.extend(block([3, -1, 0], &[192 | 6, 200, 0, 50, 64 | 2, 0, 192 | 1, 9, 1], 4));
		bytes.extend(block([-4, 3, 300], &(2..=63).collect::<Vec<_>>(), 62));
		let voxels = decode(&bytes).unwrap();
		for (x, slot, solid) in [(0, 6, 200), (1, 2, 0), (2, 1, 9), (3, 1, 9)] {
			assert_eq!(voxels.get(IVec3::new(96 + x, -32, 0)), Cell { slot, solid, liquid: 0 });
		}
		for index in 0..62 {
			let at = IVec3::new(-32 + index % 32, 64, 9600 + index / 32);
			assert_eq!(voxels.get(at), Cell { slot: index as u8 + 2, solid: 255, liquid: 0 });
		}
	}

	#[test]
	fn smooth_grid_rejects_damage_before_drawing_any_cells() {
		let mut bytes = START.to_vec();
		bytes.extend(block([0; 3], &[2], 1));
		let first = bytes.len();
		bytes.extend(block([1; 3], &[192 | 8, 170, 0, 1], 1));
		for end in 0..bytes.len() {
			assert_eq!(decode(&bytes[..end]).is_ok(), end == START.len() || end == first, "{end}");
		}
		*bytes.last_mut().unwrap() = 255;
		assert!(decode(&bytes).is_err());
		for x in [FARTHEST + 1, i32::MAX, i32::MIN] {
			assert!(decode(&[START.to_vec(), block([x, 0, 0], &[2], 1)].concat()).is_err());
		}
		let outside = [START.to_vec(), block([1001, 0, 0], &[2], 1)].concat();
		assert!(decode(&outside).unwrap().chunks.is_empty());
	}

	#[test]
	fn smooth_grid_bounds_expansion_even_for_repeated_blocks() {
		let across = block([0; 3], &[128, 14, 128 | 2, 1], 17);
		assert_eq!(chunks(&across), Some(2));
		let full = block([0; 3], &[128 | 2, 255].repeat(128), BLOCK_CELLS);
		let mut saved = full.repeat(MOST_CHUNKS / 8);
		assert_eq!(chunks(&saved), Some(MOST_CHUNKS));
		saved.extend(across);
		assert!(decode(&[START.to_vec(), saved].concat()).unwrap_err().contains("exceeds"));
	}
}
