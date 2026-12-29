//! World-cell storage, compact per-part indices (`u16` with automatic `u32` widening),
//! seeded open-addressed cell lookup with deletion, unified 6-face extreme tracking, and cell flushing.

use std::hash::BuildHasher;

use foldhash::fast::RandomState;
use glam::{Affine3A, IVec3, Vec3};

use super::sort::{MidChunk8, f32_desc_key, for_each_in_cell_u16, for_each_in_cell_u32, gather_chunks_packed, pack_entry};
use super::{BLENDED_FLAG, DRAW_MASK, MULTI_THING_BIT, NO_CELL, NO_THING, PART_HAS_UNKNOWN, PLAIN_MIDDLE_BIT, REMOVED_DRAW, THING_FLAGS_MASK, THING_IDX_MASK};
use crate::render::DrawItem;
use crate::render::culling::Bounds;
use crate::scene::Scene;

/// Inlined copy of `crate::lod::world_box` avoiding cross-crate calls under `lto = false`.
#[inline(always)]
pub(super) fn world_box_fast(cframe: &Affine3A, size: Vec3) -> (Vec3, Vec3) {
	let extent = Vec3::from(cframe.matrix3.abs() * glam::Vec3A::from(size.abs())) * 0.5;
	let center = Vec3::from(cframe.translation);
	(center - extent, center + extent)
}

/// Inlined copy of `crate::lod::box_distance` avoiding cross-crate calls under `lto = false`.
#[inline(always)]
pub(super) fn box_distance_fast(eye: Vec3, min: Vec3, max: Vec3) -> f32 {
	(min - eye).max(eye - max).max(Vec3::ZERO).length()
}

/// Reusable scratch buffers for zero-allocation [`Cell::sort_things_with`].
#[derive(Default)]
pub(super) struct SortScratch {
	order: Vec<u32>,
	chunks: Vec<MidChunk8>,
	draw_flags: Vec<u32>,
}

const NO_CELL_U16: u16 = u16::MAX;
const NO_THING_U16: u16 = u16::MAX;
const PART_HAS_UNKNOWN_U16: u16 = u16::MAX - 1;
const MULTI_THING_U16: u16 = 0x8000;
const PLAIN_MIDDLE_U16: u16 = 0x4000;
const THING_IDX_MASK_U16: u16 = 0x3FFF;
const MAX_COMPACT_THING_IDX: u32 = 0x3FFD;

/// Per-part cell index stored as `u16` (2 bytes/part) and widened to `u32` only if cells reach `65,535`.
pub(super) enum PartCellIdx {
	Compact(Vec<u16>),
	Wide(Vec<u32>),
}

impl PartCellIdx {
	pub(super) fn new(len: usize) -> Self {
		Self::Compact(vec![NO_CELL_U16; len])
	}

	pub(super) fn empty() -> Self {
		Self::Compact(Vec::new())
	}

	#[inline(always)]
	pub(super) fn len(&self) -> usize {
		match self {
			Self::Compact(v) => v.len(),
			Self::Wide(v) => v.len(),
		}
	}

	#[inline(always)]
	pub(super) fn get(&self, idx: usize) -> u32 {
		match self {
			Self::Compact(v) => {
				let c = v[idx];
				if c == NO_CELL_U16 { NO_CELL } else { u32::from(c) }
			}
			Self::Wide(v) => v[idx],
		}
	}

	#[inline(always)]
	pub(super) fn set(&mut self, idx: usize, cid: u32) {
		match self {
			Self::Compact(v) => {
				if cid == NO_CELL {
					v[idx] = NO_CELL_U16;
				} else if cid < u32::from(NO_CELL_U16) {
					v[idx] = cid as u16;
				} else {
					self.widen();
					if let Self::Wide(w) = self {
						w[idx] = cid;
					}
				}
			}
			Self::Wide(v) => v[idx] = cid,
		}
	}

	#[cold]
	fn widen(&mut self) {
		if let Self::Compact(v) = self {
			let wide = v
				.iter()
				.map(|&c| if c == NO_CELL_U16 { NO_CELL } else { u32::from(c) })
				.collect();
			*self = Self::Wide(wide);
		}
	}

	pub(super) fn for_each_in(&self, target_cid: u32, f: impl FnMut(usize)) {
		match self {
			Self::Compact(v) => {
				if target_cid < u32::from(NO_CELL_U16) {
					for_each_in_cell_u16(v, target_cid as u16, f);
				}
			}
			Self::Wide(v) => for_each_in_cell_u32(v, target_cid, f),
		}
	}

	/// Returns the smallest part index belonging to `target_cid`, stopping at the first hit.
	pub(super) fn find_first_in(&self, target_cid: u32) -> Option<u32> {
		match self {
			Self::Compact(v) => {
				if target_cid >= u32::from(NO_CELL_U16) {
					return None;
				}
				let tgt = target_cid as u16;
				v.iter().position(|&c| c == tgt).map(|i| i as u32)
			}
			Self::Wide(v) => v.iter().position(|&c| c == target_cid).map(|i| i as u32),
		}
	}

	pub(super) fn heap_bytes(&self) -> usize {
		match self {
			Self::Compact(v) => v.capacity() * std::mem::size_of::<u16>(),
			Self::Wide(v) => v.capacity() * std::mem::size_of::<u32>(),
		}
	}
}

/// Per-part first-thing index + flags (`MULTI_THING_BIT` / `PLAIN_MIDDLE_BIT` / `PART_HAS_UNKNOWN` / `NO_THING`),
/// stored as `u16` (2 bytes/part) and widened to `u32` only if a single cell exceeds 16,381 things.
pub(super) enum PartThingIdx {
	Compact(Vec<u16>),
	Wide(Vec<u32>),
}

impl PartThingIdx {
	pub(super) fn new(len: usize) -> Self {
		Self::Compact(vec![NO_THING_U16; len])
	}

	pub(super) fn empty() -> Self {
		Self::Compact(Vec::new())
	}

	#[inline(always)]
	fn decode_u16(raw: u16) -> u32 {
		if raw == NO_THING_U16 {
			NO_THING
		} else if raw == PART_HAS_UNKNOWN_U16 {
			PART_HAS_UNKNOWN
		} else {
			let idx = u32::from(raw & THING_IDX_MASK_U16);
			let multi = if (raw & MULTI_THING_U16) != 0 { MULTI_THING_BIT } else { 0 };
			let plain = if (raw & PLAIN_MIDDLE_U16) != 0 { PLAIN_MIDDLE_BIT } else { 0 };
			idx | multi | plain
		}
	}

	#[inline(always)]
	fn encode_u16(canonical: u32) -> Option<u16> {
		if canonical == NO_THING {
			Some(NO_THING_U16)
		} else if canonical == PART_HAS_UNKNOWN {
			Some(PART_HAS_UNKNOWN_U16)
		} else {
			debug_assert_ne!(canonical & THING_FLAGS_MASK, THING_FLAGS_MASK);
			let idx = canonical & THING_IDX_MASK;
			if idx > MAX_COMPACT_THING_IDX {
				return None;
			}
			let multi = if (canonical & MULTI_THING_BIT) != 0 { MULTI_THING_U16 } else { 0 };
			let plain = if (canonical & PLAIN_MIDDLE_BIT) != 0 { PLAIN_MIDDLE_U16 } else { 0 };
			Some((idx as u16) | multi | plain)
		}
	}

	#[inline(always)]
	pub(super) fn get(&self, idx: usize) -> u32 {
		match self {
			Self::Compact(v) => Self::decode_u16(v[idx]),
			Self::Wide(v) => v[idx],
		}
	}

	#[inline(always)]
	pub(super) fn set(&mut self, idx: usize, canonical: u32) {
		match self {
			Self::Compact(v) => {
				if let Some(encoded) = Self::encode_u16(canonical) {
					v[idx] = encoded;
				} else {
					self.widen();
					if let Self::Wide(w) = self {
						w[idx] = canonical;
					}
				}
			}
			Self::Wide(v) => v[idx] = canonical,
		}
	}

	#[cold]
	fn widen(&mut self) {
		if let Self::Compact(v) = self {
			let wide = v.iter().map(|&raw| Self::decode_u16(raw)).collect();
			*self = Self::Wide(wide);
		}
	}

	pub(super) fn heap_bytes(&self) -> usize {
		match self {
			Self::Compact(v) => v.capacity() * std::mem::size_of::<u16>(),
			Self::Wide(v) => v.capacity() * std::mem::size_of::<u32>(),
		}
	}
}

/// Seeded open-addressed power-of-two map from `IVec3` cell coordinate to cell index (`NO_CELL` = empty),
/// supporting backward-shift deletion so empty cells are freed without tombstones.
pub(super) struct CellMap {
	entries: Vec<(IVec3, u32)>,
	len: usize,
	hasher: RandomState,
}

impl CellMap {
	pub(super) fn with_capacity(min_slots: usize) -> Self {
		let cap = min_slots.max(16).next_power_of_two();
		Self {
			entries: vec![(IVec3::ZERO, NO_CELL); cap],
			len: 0,
			hasher: RandomState::default(),
		}
	}

	pub(super) fn empty() -> Self {
		Self {
			entries: Vec::new(),
			len: 0,
			hasher: RandomState::default(),
		}
	}

	#[inline(always)]
	fn hash(&self, coord: IVec3) -> usize {
		let packed = u128::from(coord.x as u32)
			| (u128::from(coord.y as u32) << 32)
			| (u128::from(coord.z as u32) << 64);
		self.hasher.hash_one(packed) as usize
	}

	fn grow(&mut self) {
		let new_cap = (self.entries.len() * 2).max(16);
		let mask = new_cap - 1;
		let mut next = vec![(IVec3::ZERO, NO_CELL); new_cap];
		for &(coord, id) in &self.entries {
			if id == NO_CELL {
				continue;
			}
			let mut slot = self.hash(coord) & mask;
			while next[slot].1 != NO_CELL {
				slot = (slot + 1) & mask;
			}
			next[slot] = (coord, id);
		}
		self.entries = next;
	}

	#[inline(always)]
	pub(super) fn get(&self, coord: IVec3) -> Option<u32> {
		if self.entries.is_empty() {
			return None;
		}
		let mask = self.entries.len() - 1;
		let mut slot = self.hash(coord) & mask;
		loop {
			let entry = self.entries[slot];
			if entry.1 == NO_CELL {
				return None;
			}
			if entry.0 == coord {
				return Some(entry.1);
			}
			slot = (slot + 1) & mask;
		}
	}

	#[inline]
	pub(super) fn insert(&mut self, coord: IVec3, id: u32) {
		if (self.len + 1) * 2 >= self.entries.len() {
			self.grow();
		}
		let mask = self.entries.len() - 1;
		let mut slot = self.hash(coord) & mask;
		while self.entries[slot].1 != NO_CELL {
			if self.entries[slot].0 == coord {
				self.entries[slot].1 = id;
				return;
			}
			slot = (slot + 1) & mask;
		}
		self.entries[slot] = (coord, id);
		self.len += 1;
	}

	/// Removes `coord` using backward-shift deletion so open-addressed probe chains remain exact with zero tombstones.
	pub(super) fn remove(&mut self, coord: IVec3) -> Option<u32> {
		if self.entries.is_empty() {
			return None;
		}
		let mask = self.entries.len() - 1;
		let mut slot = self.hash(coord) & mask;
		loop {
			let entry = self.entries[slot];
			if entry.1 == NO_CELL {
				return None;
			}
			if entry.0 == coord {
				let removed = entry.1;
				self.len -= 1;
				let mut gap = slot;
				let mut next = (gap + 1) & mask;
				while self.entries[next].1 != NO_CELL {
					let home = self.hash(self.entries[next].0) & mask;
					let dist_next = next.wrapping_sub(home) & mask;
					let dist_gap = gap.wrapping_sub(home) & mask;
					if dist_gap < dist_next {
						self.entries[gap] = self.entries[next];
						gap = next;
					}
					next = (next + 1) & mask;
				}
				self.entries[gap] = (IVec3::ZERO, NO_CELL);
				return Some(removed);
			}
			slot = (slot + 1) & mask;
		}
	}

	pub(super) fn heap_bytes(&self) -> usize {
		self.entries.capacity() * std::mem::size_of::<(IVec3, u32)>()
	}
}

/// Primary and runner-up extremes across all six AABB faces (`0..3` low, `3..6` high),
/// keeping an outer box `[low, high] ⊇ true_box` and lazy inner sub-box `[inner_low, inner_high] ⊆ true_box`.
#[derive(Clone, Copy)]
pub(super) struct FaceExtremes {
	pub(super) low: Vec3,
	pub(super) high: Vec3,
	pub(super) inner_low: Vec3,
	pub(super) inner_high: Vec3,
	/// Runner-up low face coordinates (`+inf` for single-member cell, `-inf` when unknown so `new_low < ext2_low` stays branchless).
	pub(super) ext2_low: Vec3,
	/// Runner-up high face coordinates (`-inf` for single-member cell, `+inf` when unknown so `new_high > ext2_high` stays branchless).
	pub(super) ext2_high: Vec3,
	pub(super) extremes: [u32; 6],
	pub(super) ext2: [u32; 6],
	/// Bit `f` set iff `ext2[f]` is guaranteed to be the exact runner-up on face `f`.
	pub(super) ext2_known: u8,
	pub(super) box_dirty: bool,
	pub(super) inner_valid: bool,
}

impl FaceExtremes {
	pub(super) fn single(part: u32, low: Vec3, high: Vec3) -> Self {
		Self {
			low,
			high,
			inner_low: low,
			inner_high: high,
			ext2_low: Vec3::splat(f32::INFINITY),
			ext2_high: Vec3::splat(f32::NEG_INFINITY),
			extremes: [part; 6],
			ext2: [NO_CELL; 6],
			ext2_known: 0b11_1111,
			box_dirty: false,
			inner_valid: true,
		}
	}

	pub(super) fn empty() -> Self {
		Self {
			low: Vec3::ZERO,
			high: Vec3::ZERO,
			inner_low: Vec3::ZERO,
			inner_high: Vec3::ZERO,
			ext2_low: Vec3::splat(f32::INFINITY),
			ext2_high: Vec3::splat(f32::NEG_INFINITY),
			extremes: [NO_CELL; 6],
			ext2: [NO_CELL; 6],
			ext2_known: 0b11_1111,
			box_dirty: false,
			inner_valid: true,
		}
	}

	#[inline(always)]
	pub(super) fn holds_part(&self, part: u32) -> bool {
		self.extremes[0] == part
			|| self.extremes[1] == part
			|| self.extremes[2] == part
			|| self.extremes[3] == part
			|| self.extremes[4] == part
			|| self.extremes[5] == part
			|| self.ext2[0] == part
			|| self.ext2[1] == part
			|| self.ext2[2] == part
			|| self.ext2[3] == part
			|| self.ext2[4] == part
			|| self.ext2[5] == part
	}

	/// Fast initial-build / flush update (`part` is distinct from all prior members).
	/// Returns `true` iff `part` became an extreme or runner-up on at least one face.
	#[inline(always)]
	pub(super) fn expand_build(&mut self, part: u32, low: Vec3, high: Vec3) -> bool {
		// Single SIMD guard skips all 12 face comparisons for ~99% of interior parts.
		if !(low.cmplt(self.ext2_low) | high.cmpgt(self.ext2_high)).any() {
			return false;
		}
		let lo = low.to_array();
		let hi = high.to_array();
		let mut cur_lo = self.low.to_array();
		let mut cur_hi = self.high.to_array();
		let mut e2_lo = self.ext2_low.to_array();
		let mut e2_hi = self.ext2_high.to_array();
		let mut touched = false;
		for a in 0..3 {
			if lo[a] < cur_lo[a] {
				self.ext2[a] = self.extremes[a];
				e2_lo[a] = cur_lo[a];
				cur_lo[a] = lo[a];
				self.extremes[a] = part;
				touched = true;
			} else if lo[a] < e2_lo[a] {
				self.ext2[a] = part;
				e2_lo[a] = lo[a];
				touched = true;
			}
			let f = a + 3;
			if hi[a] > cur_hi[a] {
				self.ext2[f] = self.extremes[f];
				e2_hi[a] = cur_hi[a];
				cur_hi[a] = hi[a];
				self.extremes[f] = part;
				touched = true;
			} else if hi[a] > e2_hi[a] {
				self.ext2[f] = part;
				e2_hi[a] = hi[a];
				touched = true;
			}
		}
		self.low = Vec3::from_array(cur_lo);
		self.high = Vec3::from_array(cur_hi);
		self.ext2_low = Vec3::from_array(e2_lo);
		self.ext2_high = Vec3::from_array(e2_hi);
		touched
	}

	/// Updates one face (`is_high = false` for low faces `0..3`, `true` for high faces `3..6`).
	/// Returns `(box_changed, entered_ext)`.
	#[inline(always)]
	#[allow(clippy::too_many_arguments)]
	fn update_face_signed(
		&mut self,
		face: usize,
		part: u32,
		v_raw: f32,
		cur: &mut f32,
		inner: &mut f32,
		opp_inner: f32,
		e2_val: &mut f32,
		is_high: bool,
	) -> (bool, bool) {
		// Compare outward/inward uniformly: `outward(a, b)` is `a < b` on low faces, `a > b` on high faces.
		let outward = |a: f32, b: f32| if is_high { a > b } else { a < b };
		let inward = |a: f32, b: f32| if is_high { a < b } else { a > b };
		let unknown_sentinel = if is_high { f32::INFINITY } else { f32::NEG_INFINITY };
		let bit = 1u8 << face;

		if outward(v_raw, *cur) {
			if !self.box_dirty && self.extremes[face] != part {
				self.ext2[face] = self.extremes[face];
				*e2_val = *cur;
				self.ext2_known |= bit;
			}
			*cur = v_raw;
			self.extremes[face] = part;
			if self.inner_valid && outward(v_raw, *inner) {
				*inner = v_raw;
			}
			return (true, true);
		}
		if self.extremes[face] == part {
			if inward(v_raw, *cur) {
				if !self.box_dirty {
					if (self.ext2_known & bit) != 0 {
						if self.ext2[face] == NO_CELL || !inward(v_raw, *e2_val) {
							*cur = v_raw;
							*inner = v_raw;
						} else {
							*cur = *e2_val;
							*inner = *e2_val;
							self.extremes[face] = self.ext2[face];
							self.ext2[face] = NO_CELL;
							self.ext2_known &= !bit;
							*e2_val = unknown_sentinel;
						}
						return (true, false);
					}
					self.box_dirty = true;
					// Caller initializes inner_low/inner_high from cur_lo/cur_hi on transition into box_dirty.
					*inner = v_raw;
					if if is_high { opp_inner > *inner } else { *inner > opp_inner } {
						self.inner_valid = false;
					}
					return (true, false);
				} else if self.inner_valid && inward(v_raw, *inner) {
					*inner = v_raw;
					if if is_high { opp_inner > *inner } else { *inner > opp_inner } {
						self.inner_valid = false;
					}
					return (true, false);
				}
			}
			return (false, false);
		}
		if !self.box_dirty && (self.ext2_known & bit) != 0 {
			if self.ext2[face] == part {
				if inward(v_raw, *e2_val) {
					self.ext2[face] = NO_CELL;
					self.ext2_known &= !bit;
					*e2_val = unknown_sentinel;
				} else {
					*e2_val = v_raw;
				}
			} else if outward(v_raw, *e2_val) {
				self.ext2[face] = part;
				*e2_val = v_raw;
				return (false, true);
			}
		}
		(false, false)
	}

	/// Updates primary + runner-up extremes when an existing member moves to `(new_low, new_high)`.
	/// Returns `(box_changed, entered_ext)`.
	pub(super) fn update_member_box(&mut self, part: u32, new_low: Vec3, new_high: Vec3) -> (bool, bool) {
		let mut box_changed = false;
		let mut entered_ext = false;
		let lo = new_low.to_array();
		let hi = new_high.to_array();
		let mut cur_lo = self.low.to_array();
		let mut cur_hi = self.high.to_array();
		let mut in_lo = self.inner_low.to_array();
		let mut in_hi = self.inner_high.to_array();
		let mut e2_lo = self.ext2_low.to_array();
		let mut e2_hi = self.ext2_high.to_array();

		for a in 0..3 {
			let was_dirty = self.box_dirty;
			if !was_dirty {
				// Keep inner aligned with cur if we transition to box_dirty inside this face update.
				in_lo = cur_lo;
				in_hi = cur_hi;
				self.inner_valid = true;
			}
			let (bc, ee) = self.update_face_signed(a, part, lo[a], &mut cur_lo[a], &mut in_lo[a], in_hi[a], &mut e2_lo[a], false);
			box_changed |= bc;
			entered_ext |= ee;
		}
		for a in 0..3 {
			let was_dirty = self.box_dirty;
			if !was_dirty {
				in_lo = cur_lo;
				in_hi = cur_hi;
				self.inner_valid = true;
			}
			let (bc, ee) = self.update_face_signed(a + 3, part, hi[a], &mut cur_hi[a], &mut in_hi[a], in_lo[a], &mut e2_hi[a], true);
			box_changed |= bc;
			entered_ext |= ee;
		}

		self.low = Vec3::from_array(cur_lo);
		self.high = Vec3::from_array(cur_hi);
		self.inner_low = Vec3::from_array(in_lo);
		self.inner_high = Vec3::from_array(in_hi);
		self.ext2_low = Vec3::from_array(e2_lo);
		self.ext2_high = Vec3::from_array(e2_hi);
		(box_changed, entered_ext)
	}

	/// Updates primary + runner-up extremes when a newly inserted member joins a non-empty cell.
	/// Returns `(box_changed, entered_ext)`.
	pub(super) fn insert_member_box(&mut self, part: u32, low: Vec3, high: Vec3) -> (bool, bool) {
		let mut changed = false;
		let mut entered_ext = false;
		let lo = low.to_array();
		let hi = high.to_array();
		let mut cur_lo = self.low.to_array();
		let mut cur_hi = self.high.to_array();
		let mut in_lo = self.inner_low.to_array();
		let mut in_hi = self.inner_high.to_array();
		let mut e2_lo = self.ext2_low.to_array();
		let mut e2_hi = self.ext2_high.to_array();

		for a in 0..3 {
			let bit = 1u8 << a;
			if lo[a] < cur_lo[a] {
				if !self.box_dirty {
					self.ext2[a] = self.extremes[a];
					e2_lo[a] = cur_lo[a];
					self.ext2_known |= bit;
				}
				cur_lo[a] = lo[a];
				self.extremes[a] = part;
				if self.inner_valid && lo[a] < in_lo[a] {
					in_lo[a] = lo[a];
				}
				changed = true;
				entered_ext = true;
			} else if !self.box_dirty && (self.ext2_known & bit) != 0 && lo[a] < e2_lo[a] {
				self.ext2[a] = part;
				e2_lo[a] = lo[a];
				entered_ext = true;
			}

			let f = a + 3;
			let fbit = 1u8 << f;
			if hi[a] > cur_hi[a] {
				if !self.box_dirty {
					self.ext2[f] = self.extremes[f];
					e2_hi[a] = cur_hi[a];
					self.ext2_known |= fbit;
				}
				cur_hi[a] = hi[a];
				self.extremes[f] = part;
				if self.inner_valid && hi[a] > in_hi[a] {
					in_hi[a] = hi[a];
				}
				changed = true;
				entered_ext = true;
			} else if !self.box_dirty && (self.ext2_known & fbit) != 0 && hi[a] > e2_hi[a] {
				self.ext2[f] = part;
				e2_hi[a] = hi[a];
				entered_ext = true;
			}
		}

		self.low = Vec3::from_array(cur_lo);
		self.high = Vec3::from_array(cur_hi);
		self.inner_low = Vec3::from_array(in_lo);
		self.inner_high = Vec3::from_array(in_hi);
		self.ext2_low = Vec3::from_array(e2_lo);
		self.ext2_high = Vec3::from_array(e2_hi);
		(changed, entered_ext)
	}

	/// Updates primary + runner-up extremes when a member leaves a non-empty cell.
	/// Returns `true` iff `[low, high]` changed cleanly without marking `box_dirty`.
	pub(super) fn remove_member_extremes(&mut self, part: u32) -> bool {
		let mut cur_lo = self.low.to_array();
		let mut cur_hi = self.high.to_array();
		let mut in_lo = self.inner_low.to_array();
		let mut in_hi = self.inner_high.to_array();
		let mut e2_lo = self.ext2_low.to_array();
		let mut e2_hi = self.ext2_high.to_array();
		let mut bounds_changed = false;

		for a in 0..3 {
			let bit = 1u8 << a;
			if self.extremes[a] == part {
				if !self.box_dirty && (self.ext2_known & bit) != 0 && self.ext2[a] != NO_CELL {
					cur_lo[a] = e2_lo[a];
					in_lo[a] = e2_lo[a];
					self.extremes[a] = self.ext2[a];
					bounds_changed = true;
				} else {
					self.box_dirty = true;
					self.inner_valid = false;
				}
				self.ext2[a] = NO_CELL;
				self.ext2_known &= !bit;
				e2_lo[a] = f32::NEG_INFINITY;
			} else if self.ext2[a] == part {
				self.ext2[a] = NO_CELL;
				self.ext2_known &= !bit;
				e2_lo[a] = f32::NEG_INFINITY;
			}

			let f = a + 3;
			let fbit = 1u8 << f;
			if self.extremes[f] == part {
				if !self.box_dirty && (self.ext2_known & fbit) != 0 && self.ext2[f] != NO_CELL {
					cur_hi[a] = e2_hi[a];
					in_hi[a] = e2_hi[a];
					self.extremes[f] = self.ext2[f];
					bounds_changed = true;
				} else {
					self.box_dirty = true;
					self.inner_valid = false;
				}
				self.ext2[f] = NO_CELL;
				self.ext2_known &= !fbit;
				e2_hi[a] = f32::INFINITY;
			} else if self.ext2[f] == part {
				self.ext2[f] = NO_CELL;
				self.ext2_known &= !fbit;
				e2_hi[a] = f32::INFINITY;
			}
		}

		self.low = Vec3::from_array(cur_lo);
		self.high = Vec3::from_array(cur_hi);
		self.inner_low = Vec3::from_array(in_lo);
		self.inner_high = Vec3::from_array(in_hi);
		self.ext2_low = Vec3::from_array(e2_lo);
		self.ext2_high = Vec3::from_array(e2_hi);
		bounds_changed && !self.box_dirty
	}
}

/// The parts of one world cell (`CLUSTER_CELL`).
/// Hot interior-move fields (`coord`, `guard_low`, `guard_high`, `chunks` = 60 bytes) sit on cache line 0.
pub(super) struct Cell {
	pub(super) coord: IVec3,
	/// `faces.low.max(faces.ext2_low)`: single SIMD guard for interior moves.
	pub(super) guard_low: Vec3,
	/// `faces.high.min(faces.ext2_high)`: single SIMD guard for interior moves.
	pub(super) guard_high: Vec3,
	pub(super) chunks: Vec<MidChunk8>,
	/// `draw_index | (BLENDED_FLAG if Listing::Blended)`, or `REMOVED_DRAW` while pending compaction.
	pub(super) draw_flags: Vec<u32>,
	pub(super) faces: FaceExtremes,
	/// Cached `Bounds::new((low, high), Affine3A::IDENTITY)` for frustum culling (rebuilt lazily when `bounds_dirty`).
	pub(super) bounds: Bounds,
	pub(super) bounds_dirty: bool,
	/// Smallest contributing part index in this cell.
	pub(super) first: u32,
	pub(super) member_count: u32,
	pub(super) first_dirty: bool,
	pub(super) things_dirty: bool,
	pub(super) needs_compact: bool,
	/// Number of out-of-order appended things at the tail of an otherwise sorted cell (`u16::MAX` = full sort needed).
	pub(super) unsorted_tail: u16,
	/// Earliest removed slot index awaiting [`Cell::compact`] (`u32::MAX` when clean).
	pub(super) first_removed: u32,
	/// Number of PARTS with at least one `Listing::Unknown` draw currently in this cell.
	pub(super) unknown_count: u32,
	/// Number of `Listing::Blended` draws currently in this cell.
	pub(super) blended_count: u32,
	/// Number of live (non-removed) listed things (`Listing::In | Listing::Blended`).
	pub(super) live_things: u32,
	/// Index inside `Listed::active_cells`, or `u32::MAX` if inactive (purely `Beside` or empty).
	pub(super) active_pos: u32,
	/// Starting index of this cell's things inside `Scratch::base_keys`, or `u32::MAX` if not visible.
	pub(super) base_offset: u32,
	/// Scratch slot index during multi-cell flush (`u32::MAX` when not being flushed).
	pub(super) flush_slot: u32,
	/// Raw length of `draw_flags` / `chunks` (equals `live_things` when `!needs_compact`).
	pub(super) len: usize,
}

impl Cell {
	pub(super) fn new(coord: IVec3, low: Vec3, high: Vec3, first: u32) -> Self {
		let faces = FaceExtremes::single(first, low, high);
		Self {
			coord,
			guard_low: faces.low.max(faces.ext2_low),
			guard_high: faces.high.min(faces.ext2_high),
			chunks: Vec::new(),
			draw_flags: Vec::new(),
			faces,
			bounds: Bounds::new((Vec3::ZERO, Vec3::ZERO), Affine3A::IDENTITY),
			bounds_dirty: true,
			first,
			member_count: 0,
			first_dirty: false,
			things_dirty: false,
			needs_compact: false,
			unsorted_tail: 0,
			first_removed: u32::MAX,
			unknown_count: 0,
			blended_count: 0,
			live_things: 0,
			active_pos: u32::MAX,
			base_offset: u32::MAX,
			flush_slot: u32::MAX,
			len: 0,
		}
	}

	/// Keeps cache-line-0 fast-move guards synced with `self.faces`.
	#[inline(always)]
	pub(super) fn sync_guard(&mut self) {
		self.guard_low = self.faces.low.max(self.faces.ext2_low);
		self.guard_high = self.faces.high.min(self.faces.ext2_high);
	}

	/// Resets a recycled empty cell slot for a new coordinate and first member.
	pub(super) fn reset_for(&mut self, coord: IVec3, low: Vec3, high: Vec3, first: u32) {
		self.coord = coord;
		self.faces = FaceExtremes::single(first, low, high);
		self.sync_guard();
		self.bounds_dirty = true;
		self.first = first;
		self.member_count = 0;
		self.first_dirty = false;
		self.things_dirty = false;
		self.needs_compact = false;
		self.unsorted_tail = 0;
		self.first_removed = u32::MAX;
		self.unknown_count = 0;
		self.blended_count = 0;
		self.live_things = 0;
		self.active_pos = u32::MAX;
		self.base_offset = u32::MAX;
		self.flush_slot = u32::MAX;
		self.len = 0;
		self.chunks.clear();
		self.draw_flags.clear();
	}

	/// Releases backing storage of an emptied cell before returning its slot to `free_cells`.
	pub(super) fn clear_dead(&mut self) {
		self.faces = FaceExtremes::empty();
		self.sync_guard();
		self.first = u32::MAX;
		self.first_dirty = false;
		self.things_dirty = false;
		self.needs_compact = false;
		self.unsorted_tail = 0;
		self.first_removed = u32::MAX;
		self.unknown_count = 0;
		self.blended_count = 0;
		self.live_things = 0;
		self.base_offset = u32::MAX;
		self.len = 0;
		self.chunks = Vec::new();
		self.draw_flags = Vec::new();
	}

	/// Pre-allocates exact capacity for `count` things (zero reallocations and zero doubling slack during builds).
	pub(super) fn reserve_exact_things(&mut self, count: usize) {
		let need_chunks = (count + 7) >> 3;
		if self.chunks.capacity() < need_chunks {
			self.chunks.reserve_exact(need_chunks - self.chunks.len());
		}
		if self.draw_flags.capacity() < count {
			self.draw_flags.reserve_exact(count - self.draw_flags.len());
		}
	}

	#[inline(always)]
	pub(super) fn push_thing(&mut self, middle: Vec3, draw_flag: u32) {
		let idx = self.len;
		let c = idx >> 3;
		let l = idx & 7;
		if c >= self.chunks.len() {
			self.chunks.push(MidChunk8::default());
		}
		let ch = &mut self.chunks[c];
		ch.x[l] = middle.x;
		ch.y[l] = middle.y;
		ch.z[l] = middle.z;
		self.draw_flags.push(draw_flag);
		self.len = idx + 1;
		self.live_things += 1;
	}

	#[inline(always)]
	pub(super) fn get_middle(&self, idx: usize) -> Vec3 {
		let ch = &self.chunks[idx >> 3];
		let l = idx & 7;
		Vec3::new(ch.x[l], ch.y[l], ch.z[l])
	}

	#[inline(always)]
	pub(super) fn set_middle(&mut self, idx: usize, middle: Vec3) {
		let ch = &mut self.chunks[idx >> 3];
		let l = idx & 7;
		ch.x[l] = middle.x;
		ch.y[l] = middle.y;
		ch.z[l] = middle.z;
	}

	/// Single-pass compaction of lazily removed entries (`REMOVED_DRAW`) starting from `first_removed`,
	/// updating `part_thing` for shifted live parts and preserving `unsorted_tail` for fast crossing fixups.
	pub(super) fn compact(&mut self, part_thing: &mut PartThingIdx, draw_parts: &[u32]) {
		if !self.needs_compact {
			return;
		}
		self.needs_compact = false;
		let start = (self.first_removed as usize).min(self.len);
		self.first_removed = u32::MAX;
		let track_tail = self.things_dirty && self.unsorted_tail <= 8;
		let tail_start = if track_tail { self.len.saturating_sub(self.unsorted_tail as usize) } else { self.len };
		let mut live_in_tail = start.saturating_sub(tail_start);
		let mut w = start;
		let mut prev_part = if start > 0 { draw_parts[(self.draw_flags[start - 1] & DRAW_MASK) as usize] } else { u32::MAX };
		for r in start..self.len {
			let df = self.draw_flags[r];
			if df == REMOVED_DRAW {
				continue;
			}
			if track_tail && r >= tail_start {
				live_in_tail += 1;
			}
			let rp = draw_parts[(df & DRAW_MASK) as usize];
			if w != r {
				let m = self.get_middle(r);
				self.set_middle(w, m);
				self.draw_flags[w] = df;
			}
			if rp != prev_part {
				let slot = part_thing.get(rp as usize);
				part_thing.set(rp as usize, (w as u32) | (slot & THING_FLAGS_MASK));
				prev_part = rp;
			}
			w += 1;
		}
		if track_tail {
			self.unsorted_tail = live_in_tail as u16;
			if live_in_tail == 0 {
				self.things_dirty = false;
			}
		}
		self.len = w;
		self.chunks.truncate((w + 7) >> 3);
		self.draw_flags.truncate(w);
		self.maybe_shrink();
		debug_assert_eq!(self.live_things as usize, w);
	}

	/// Releases excess cell capacity when live count drops below one quarter of allocated capacity.
	fn maybe_shrink(&mut self) {
		let need_chunks = (self.len + 7) >> 3;
		if self.chunks.capacity() > 16 && need_chunks * 4 < self.chunks.capacity() {
			self.chunks.shrink_to(need_chunks.max(8));
		}
		if self.draw_flags.capacity() > 128 && self.len * 4 < self.draw_flags.capacity() {
			self.draw_flags.shrink_to(self.len.max(64));
		}
	}

	#[inline(always)]
	pub(super) fn ensure_bounds(&mut self) -> Bounds {
		if self.bounds_dirty {
			self.bounds = Bounds::new((self.faces.low, self.faces.high), Affine3A::IDENTITY);
			self.bounds_dirty = false;
		}
		self.bounds
	}

	/// Restores `(part, decal, draw_id)` ordering of this cell: O(len) in-place binary-search insertion when
	/// only 1–4 items were appended out of order (common single-part cell crossing), falling back to a single
	/// O(len log len) full sort for bulk crossings.
	pub(super) fn fixup_dirty_things(
		&mut self,
		draws: &[DrawItem],
		draw_parts: &[u32],
		mut part_thing: Option<&mut PartThingIdx>,
		scratch: &mut SortScratch,
	) {
		debug_assert!(!self.needs_compact);
		if !self.things_dirty {
			return;
		}
		if self.unsorted_tail <= 4 {
			let tail = (self.unsorted_tail as usize).min(self.len);
			let start = self.len - tail;
			for i in start..self.len {
				let df = self.draw_flags[i];
				let did = df & DRAW_MASK;
				let key = ((draw_parts[did as usize] << 1) | u32::from(draws[did as usize].decal), did);
				let pos = self.draw_flags[..i].partition_point(|&f| {
					let d = f & DRAW_MASK;
					((draw_parts[d as usize] << 1) | u32::from(draws[d as usize].decal), d) < key
				});
				if pos < i {
					let mid = self.get_middle(i);
					self.draw_flags.copy_within(pos..i, pos + 1);
					self.draw_flags[pos] = df;
					for k in (pos..i).rev() {
						let m = self.get_middle(k);
						self.set_middle(k + 1, m);
					}
					self.set_middle(pos, mid);
					if let Some(pt) = part_thing.as_deref_mut() {
						let mut prev_part = if pos > 0 { draw_parts[(self.draw_flags[pos - 1] & DRAW_MASK) as usize] } else { u32::MAX };
						for k in pos..=i {
							let p = draw_parts[(self.draw_flags[k] & DRAW_MASK) as usize];
							if p != prev_part {
								let flags = pt.get(p as usize) & THING_FLAGS_MASK;
								pt.set(p as usize, (k as u32) | flags);
								prev_part = p;
							}
						}
					}
				}
			}
			self.things_dirty = false;
			self.unsorted_tail = 0;
			return;
		}
		self.sort_things_with(draws, draw_parts, part_thing, scratch);
	}

	pub(super) fn sort_things_with(
		&mut self,
		draws: &[DrawItem],
		draw_parts: &[u32],
		mut part_thing: Option<&mut PartThingIdx>,
		scratch: &mut SortScratch,
	) {
		debug_assert!(!self.needs_compact);
		let n = self.len;
		scratch.order.clear();
		scratch.order.extend(0..n as u32);
		scratch.order.sort_unstable_by_key(|&i| {
			let d = self.draw_flags[i as usize] & DRAW_MASK;
			((draw_parts[d as usize] << 1) | u32::from(draws[d as usize].decal), d)
		});
		let need_chunks = (n + 7) >> 3;
		scratch.chunks.clear();
		scratch.chunks.resize(need_chunks, MidChunk8::default());
		scratch.draw_flags.clear();
		scratch.draw_flags.reserve(n.saturating_sub(scratch.draw_flags.capacity()));
		let mut prev_part = u32::MAX;
		for (new_idx, &i) in scratch.order.iter().enumerate() {
			let idx = i as usize;
			let df = self.draw_flags[idx];
			let p = draw_parts[(df & DRAW_MASK) as usize];
			if let Some(pt) = part_thing.as_deref_mut() {
				if p != prev_part {
					let plain = pt.get(p as usize) & PLAIN_MIDDLE_BIT;
					pt.set(p as usize, (new_idx as u32) | plain);
					prev_part = p;
				} else {
					let cur = pt.get(p as usize);
					pt.set(p as usize, (cur & !PLAIN_MIDDLE_BIT) | MULTI_THING_BIT);
				}
			}
			let m = self.get_middle(idx);
			let ch = &mut scratch.chunks[new_idx >> 3];
			let l = new_idx & 7;
			ch.x[l] = m.x;
			ch.y[l] = m.y;
			ch.z[l] = m.z;
			scratch.draw_flags.push(df);
		}
		if (scratch.chunks.capacity() > 16 && need_chunks * 4 < scratch.chunks.capacity())
			|| (scratch.draw_flags.capacity() > 128 && n * 4 < scratch.draw_flags.capacity())
		{
			self.chunks.clear();
			self.chunks.extend_from_slice(&scratch.chunks[..need_chunks]);
			self.draw_flags.clear();
			self.draw_flags.extend_from_slice(&scratch.draw_flags[..n]);
			self.maybe_shrink();
		} else {
			std::mem::swap(&mut self.chunks, &mut scratch.chunks);
			std::mem::swap(&mut self.draw_flags, &mut scratch.draw_flags);
		}
		self.things_dirty = false;
		self.unsorted_tail = 0;
	}

	#[inline]
	pub(super) fn gather_packed(&self, coverage: bool, eye: Vec3, fwd: Vec3, out: &mut [u64]) -> usize {
		let n = self.len;
		if n == 0 {
			return 0;
		}
		if self.blended_count == 0 {
			gather_chunks_packed::<false>(&self.chunks, &self.draw_flags, n, eye, fwd, &mut out[..n]);
			n
		} else if !coverage {
			gather_chunks_packed::<true>(&self.chunks, &self.draw_flags, n, eye, fwd, &mut out[..n]);
			n
		} else {
			let mut count = 0usize;
			for (i, &flag) in self.draw_flags.iter().enumerate() {
				if (flag & BLENDED_FLAG) == 0 {
					let m = self.get_middle(i);
					let depth = ((m.x - eye.x) * fwd.x + (m.y - eye.y) * fwd.y) + (m.z - eye.z) * fwd.z;
					out[count] = pack_entry(f32_desc_key(depth), flag);
					count += 1;
				}
			}
			count
		}
	}

	pub(super) fn heap_bytes(&self) -> usize {
		self.chunks.capacity() * std::mem::size_of::<MidChunk8>()
			+ self.draw_flags.capacity() * std::mem::size_of::<u32>()
	}
}

/// Shared exact-recompute accumulator used by both single-cell and multi-cell [`flush_cells`].
struct FlushAcc {
	cid: u32,
	need_box: bool,
	need_first: bool,
	any: bool,
	faces: FaceExtremes,
	first: u32,
}

impl FlushAcc {
	fn new(cid: u32, need_box: bool, need_first: bool) -> Self {
		Self {
			cid,
			need_box,
			need_first,
			any: false,
			faces: FaceExtremes::empty(),
			first: u32::MAX,
		}
	}

	#[inline(always)]
	fn push(&mut self, part_idx: usize, scene: &Scene) {
		let p_u32 = part_idx as u32;
		if self.need_first && p_u32 < self.first {
			self.first = p_u32;
		}
		if self.need_box {
			let part = &scene.parts[part_idx];
			let (pl, ph) = world_box_fast(&part.cframe, part.size);
			if !self.any {
				self.faces = FaceExtremes::single(p_u32, pl, ph);
				self.any = true;
			} else {
				self.faces.expand_build(p_u32, pl, ph);
			}
		}
	}

	fn apply_to(self, cell: &mut Cell, mark_ext: &mut impl FnMut(u32)) {
		cell.flush_slot = u32::MAX;
		if self.need_box && self.any {
			let mut faces = self.faces;
			faces.inner_low = faces.low;
			faces.inner_high = faces.high;
			faces.inner_valid = true;
			faces.box_dirty = false;
			for &p in &faces.extremes {
				if p != NO_CELL {
					mark_ext(p);
				}
			}
			for &p in &faces.ext2 {
				if p != NO_CELL {
					mark_ext(p);
				}
			}
			cell.bounds = Bounds::new((faces.low, faces.high), Affine3A::IDENTITY);
			cell.bounds_dirty = false;
			cell.faces = faces;
			cell.sync_guard();
		}
		if self.need_first {
			cell.first = self.first;
		}
		cell.faces.box_dirty = false;
		cell.first_dirty = false;
	}
}

/// Recomputes exact box, extremes, and `first` ONLY for the listed ambiguous cells (early-exit scan when only
/// `first` is dirty, AVX2 scan for 1–2 cells, single bitset-filtered scan for >2 cells).
pub(super) fn flush_cells(
	cells: &mut [Cell],
	part_cell: &PartCellIdx,
	scene: &Scene,
	cids: &[u32],
	mut mark_ext: impl FnMut(u32),
) {
	if cids.is_empty() {
		return;
	}
	if cids.len() <= 2 {
		for &cid in cids {
			let cell = &mut cells[cid as usize];
			if !cell.faces.box_dirty && !cell.first_dirty {
				continue;
			}
			if !cell.faces.box_dirty && cell.first_dirty {
				if let Some(first) = part_cell.find_first_in(cid) {
					cell.first = first;
				}
				cell.first_dirty = false;
				continue;
			}
			let mut acc = FlushAcc::new(cid, cell.faces.box_dirty, cell.first_dirty);
			part_cell.for_each_in(cid, |p| acc.push(p, scene));
			acc.apply_to(cell, &mut mark_ext);
		}
		return;
	}

	let mut accs: Vec<FlushAcc> = Vec::with_capacity(cids.len());
	let need_words = (cells.len() + 63) >> 6;
	let mut stack_bits = [0u64; 16];
	let mut heap_bits: Vec<u64> = if need_words > stack_bits.len() { vec![0u64; need_words] } else { Vec::new() };
	let cell_bits: &mut [u64] = if need_words > stack_bits.len() { &mut heap_bits } else { &mut stack_bits };
	let mut any_box_dirty = false;
	let mut remaining_first_only = 0usize;
	for &cid in cids {
		let cell = &mut cells[cid as usize];
		if cell.flush_slot != u32::MAX || (!cell.faces.box_dirty && !cell.first_dirty) {
			continue;
		}
		let slot = accs.len() as u32;
		cell.flush_slot = slot;
		cell_bits[(cid as usize) >> 6] |= 1u64 << ((cid as usize) & 63);
		if cell.faces.box_dirty {
			any_box_dirty = true;
		} else {
			remaining_first_only += 1;
		}
		accs.push(FlushAcc::new(cid, cell.faces.box_dirty, cell.first_dirty));
	}
	if accs.is_empty() {
		return;
	}
	match part_cell {
		PartCellIdx::Compact(pc) => {
			for (p, &cid_u16) in pc.iter().enumerate() {
				if cid_u16 == NO_CELL_U16 {
					continue;
				}
				let cid = usize::from(cid_u16);
				let mask = 1u64 << (cid & 63);
				if (cell_bits[cid >> 6] & mask) == 0 {
					continue;
				}
				let slot = cells[cid].flush_slot as usize;
				let acc = &mut accs[slot];
				acc.push(p, scene);
				if !acc.need_box {
					// Parts are visited in ascending index order, so the first hit is this cell's exact `first`.
					cell_bits[cid >> 6] &= !mask;
					remaining_first_only -= 1;
					if !any_box_dirty && remaining_first_only == 0 {
						break;
					}
				}
			}
		}
		PartCellIdx::Wide(pc) => {
			for (p, &cid) in pc.iter().enumerate() {
				if cid == NO_CELL {
					continue;
				}
				let cid = cid as usize;
				let mask = 1u64 << (cid & 63);
				if (cell_bits[cid >> 6] & mask) == 0 {
					continue;
				}
				let slot = cells[cid].flush_slot as usize;
				let acc = &mut accs[slot];
				acc.push(p, scene);
				if !acc.need_box {
					cell_bits[cid >> 6] &= !mask;
					remaining_first_only -= 1;
					if !any_box_dirty && remaining_first_only == 0 {
						break;
					}
				}
			}
		}
	}
	for acc in accs {
		let cid = acc.cid as usize;
		acc.apply_to(&mut cells[cid], &mut mark_ext);
	}
}
