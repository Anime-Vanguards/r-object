//! Packed `(key, id)` target-guided Microsoft-STL-exact sort and AVX2 gather/cell-scan kernels.
//! All `unsafe` in `blend_order` lives in this file, each behind release-mode length assertions,
//! runtime CPU feature detection (`x86_64` only), and a checked scalar fallback.

use std::cmp::Ordering;
use std::ops::Range;

use glam::Vec3;

use super::DRAW_MASK;

/// Up to this many a Roblox client keeps ties in the list's order.
pub(super) const KEPT: usize = 32;

/// Sentinel node indices for the multi-level target-path invariance tree.
pub(super) const TREE_NONE: u16 = u16::MAX;
pub(super) const TREE_LEAF: u16 = u16::MAX - 1;
const TREE_MAX_NODES: usize = 4096;

/// 8-wide AoSoA storage for `Thing::middle`: one cache line per random point update and 32-byte aligned AVX2 gather.
#[repr(C, align(32))]
#[derive(Clone, Copy, Default)]
pub(super) struct MidChunk8 {
	pub(super) x: [f32; 8],
	pub(super) y: [f32; 8],
	pub(super) z: [f32; 8],
}

/// One visited internal partition node from the last [`sort_targeted`] run.
#[derive(Clone, Copy)]
pub(super) struct TreeNode {
	pub(super) pivot: i32,
	pub(super) sample_len: u8,
	pub(super) targets_eq: bool,
	pub(super) left: u16,
	pub(super) right: u16,
	pub(super) samples: [u32; 9],
}

#[cfg(test)]
thread_local! {
	static FORCE_SCALAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(super) fn with_force_scalar<R>(force: bool, f: impl FnOnce() -> R) -> R {
	struct Guard(bool);
	impl Drop for Guard {
		fn drop(&mut self) {
			FORCE_SCALAR.with(|cell| cell.set(self.0));
		}
	}
	let prev = FORCE_SCALAR.with(|cell| cell.replace(force));
	let _guard = Guard(prev);
	f()
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn use_simd() -> bool {
	#[cfg(test)]
	{
		!FORCE_SCALAR.with(|f| f.get())
	}
	#[cfg(not(test))]
	{
		true
	}
}

/// Exact descending `f32::total_cmp` bijection into signed `i32` (`a < b` iff `b_f32.total_cmp(&a_f32).is_lt()`).
#[inline(always)]
pub(super) fn f32_desc_key(x: f32) -> i32 {
	let bits = x.to_bits() as i32;
	let asc = bits ^ ((((bits >> 31) as u32) >> 1) as i32);
	!asc
}

/// Monotonic `u32` form of [`f32_desc_key`], for packing into a `(key, pos)` `u64` rank.
#[inline(always)]
pub(super) fn key_to_u32(key: i32) -> u32 {
	(key as u32) ^ 0x8000_0000
}

/// Monotonic descending `f32::total_cmp` key in `u32`: `depth_desc_u32(a) < depth_desc_u32(b)`
/// iff `b.total_cmp(&a).is_lt()` for every pair of the `2^32` IEEE-754 `f32` bit patterns.
#[inline(always)]
pub fn depth_desc_u32(depth: f32) -> u32 {
	key_to_u32(f32_desc_key(depth))
}

/// Exact `a == b` test on adjacent ascending [`depth_desc_u32`] keys (`prev_hi <= cur_hi`),
/// matching IEEE-754 `f32` equality for all `2^32` values (`+0.0 == -0.0`, `NaN != NaN`).
#[inline(always)]
pub fn desc_u32_f32_eq(prev_hi: u32, cur_hi: u32) -> bool {
	// `+inf` maps to `0x007F_FFFF` (`+NaN < 0x007F_FFFF`), `-inf` to `0xFF80_0000` (`-NaN > 0xFF80_0000`),
	// `+0.0` to `0x7FFF_FFFF`, and `-0.0` to `0x8000_0000`.
	if prev_hi == cur_hi {
		(0x007F_FFFF..=0xFF80_0000).contains(&cur_hi)
	} else {
		prev_hi == 0x7FFF_FFFF && cur_hi == 0x8000_0000
	}
}

/// Stably sorts packed `(hi32 << 32) | lo32` keys by their high 32 bits (preserving initial order
/// on equal `hi32` when `lo32` starts ascending) using 8-bit 4-pass LSD radix sort, skipping constant bytes.
pub fn sort_desc_keys_u64(keys: &mut [u64]) {
	let n = keys.len();
	if n <= 64 {
		keys.sort_unstable();
		return;
	}
	let mut counts = [[0u32; 256]; 4];
	for &k in keys.iter() {
		let hi = (k >> 32) as u32;
		counts[0][(hi & 0xFF) as usize] += 1;
		counts[1][((hi >> 8) & 0xFF) as usize] += 1;
		counts[2][((hi >> 16) & 0xFF) as usize] += 1;
		counts[3][(hi >> 24) as usize] += 1;
	}
	let mut tmp = vec![0u64; n];
	let mut in_tmp = false;
	for (pass, c) in counts.iter_mut().enumerate() {
		let mut active = 0usize;
		let mut sum = 0u32;
		for slot in c.iter_mut() {
			let v = *slot;
			if v != 0 {
				active += 1;
			}
			*slot = sum;
			sum += v;
		}
		if active <= 1 {
			continue;
		}
		let shift = 32 + pass * 8;
		let (src, dst): (&[u64], &mut [u64]) = if !in_tmp { (keys, tmp.as_mut_slice()) } else { (tmp.as_slice(), keys) };
		for &k in src {
			let b = ((k >> shift) & 0xFF) as usize;
			let pos = c[b] as usize;
			c[b] = (pos + 1) as u32;
			dst[pos] = k;
		}
		in_tmp = !in_tmp;
	}
	if in_tmp {
		keys.copy_from_slice(&tmp);
	}
}

/// Packs `(key: i32, id: u32)` into one `u64` (low 32 bits = key, high 32 bits = id).
#[inline(always)]
pub(super) fn pack_entry(key: i32, id: u32) -> u64 {
	u64::from(key as u32) | (u64::from(id) << 32)
}

#[inline(always)]
pub(super) fn entry_key(entry: u64) -> i32 {
	entry as u32 as i32
}

#[inline(always)]
pub(super) fn entry_id(entry: u64) -> u32 {
	(entry >> 32) as u32
}

#[cfg(target_arch = "x86_64")]
const BIT_OF_ELEM: [usize; 8] = [0, 1, 4, 5, 2, 3, 6, 7];

#[cfg(target_arch = "x86_64")]
const fn build_lut_fwd_shuf() -> [u64; 256] {
	let mut table = [0u64; 256];
	let mut m = 0usize;
	while m < 256 {
		let mut packed = 0u64;
		let mut slot = 0usize;
		let mut e = 0usize;
		while e < 8 {
			if (m & (1 << BIT_OF_ELEM[e])) != 0 {
				packed |= (e as u64) << (slot * 8);
				slot += 1;
			}
			e += 1;
		}
		table[m] = packed;
		m += 1;
	}
	table
}

#[cfg(target_arch = "x86_64")]
const fn build_lut_rev_shuf() -> [u64; 256] {
	let mut table = [0u64; 256];
	let mut m = 0usize;
	while m < 256 {
		let mut packed = 0u64;
		let mut slot = 0usize;
		let mut e = 7i32;
		while e >= 0 {
			if (m & (1 << BIT_OF_ELEM[e as usize])) != 0 {
				let off = (7 - e) as u64;
				packed |= off << (slot * 8);
				slot += 1;
			}
			e -= 1;
		}
		table[m] = packed;
		m += 1;
	}
	table
}

#[cfg(target_arch = "x86_64")]
static LUT_FWD_SHUF: [u64; 256] = build_lut_fwd_shuf();
#[cfg(target_arch = "x86_64")]
static LUT_REV_SHUF: [u64; 256] = build_lut_rev_shuf();

/// Gathers `n` `(f32_desc_key(depth), draw_id)` pairs into packed `u64`s using AVX2 (without FMA, matching `Vec3::dot`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn gather_chunks_packed_avx2<const MASK_ID: bool>(
	chunks: &[MidChunk8],
	draw_flags: &[u32],
	n: usize,
	eye: Vec3,
	fwd: Vec3,
	out: &mut [u64],
) {
	use std::arch::x86_64::*;
	assert!(out.len() >= n && draw_flags.len() >= n && chunks.len() * 8 >= n);
	let vex = _mm256_set1_ps(eye.x);
	let vey = _mm256_set1_ps(eye.y);
	let vez = _mm256_set1_ps(eye.z);
	let vfx = _mm256_set1_ps(fwd.x);
	let vfy = _mm256_set1_ps(fwd.y);
	let vfz = _mm256_set1_ps(fwd.z);
	let all_ones = _mm256_set1_epi32(-1);
	let id_mask = _mm256_set1_epi32(DRAW_MASK as i32);
	let full = n >> 3;
	let cp = chunks.as_ptr();
	let dp = draw_flags.as_ptr();
	let op = out.as_mut_ptr();
	for c in 0..full {
		// SAFETY: `c < full <= chunks.len()` and `(c << 3) + 8 <= n <= draw_flags.len(), out.len()` (asserted above);
		// `MidChunk8` is 32-byte aligned, so aligned `_mm256_load_ps` is valid; no FMA preserves exact `Vec3::dot` rounding.
		unsafe {
			let ch = &*cp.add(c);
			let dx = _mm256_sub_ps(_mm256_load_ps(ch.x.as_ptr()), vex);
			let dy = _mm256_sub_ps(_mm256_load_ps(ch.y.as_ptr()), vey);
			let dz = _mm256_sub_ps(_mm256_load_ps(ch.z.as_ptr()), vez);
			let sum = _mm256_add_ps(_mm256_add_ps(_mm256_mul_ps(dx, vfx), _mm256_mul_ps(dy, vfy)), _mm256_mul_ps(dz, vfz));
			let bits = _mm256_castps_si256(sum);
			let sign_mask = _mm256_srli_epi32(_mm256_srai_epi32(bits, 31), 1);
			let desc = _mm256_xor_si256(_mm256_xor_si256(bits, sign_mask), all_ones);
			let mut ids = _mm256_loadu_si256(dp.add(c << 3).cast::<__m256i>());
			if MASK_ID {
				ids = _mm256_and_si256(ids, id_mask);
			}
			let lo = _mm256_unpacklo_epi32(desc, ids);
			let hi = _mm256_unpackhi_epi32(desc, ids);
			let p0 = _mm256_permute2x128_si256(lo, hi, 0x20);
			let p1 = _mm256_permute2x128_si256(lo, hi, 0x31);
			_mm256_storeu_si256(op.add(c << 3).cast::<__m256i>(), p0);
			_mm256_storeu_si256(op.add((c << 3) + 4).cast::<__m256i>(), p1);
		}
	}
	let rem = n & 7;
	if rem != 0 {
		let ch = &chunks[full];
		let base = full << 3;
		for lane in 0..rem {
			let depth = ((ch.x[lane] - eye.x) * fwd.x + (ch.y[lane] - eye.y) * fwd.y) + (ch.z[lane] - eye.z) * fwd.z;
			let id = if MASK_ID { draw_flags[base + lane] & DRAW_MASK } else { draw_flags[base + lane] };
			out[base + lane] = pack_entry(f32_desc_key(depth), id);
		}
	}
}

pub(super) fn gather_chunks_packed<const MASK_ID: bool>(
	chunks: &[MidChunk8],
	draw_flags: &[u32],
	n: usize,
	eye: Vec3,
	fwd: Vec3,
	out: &mut [u64],
) {
	assert!(out.len() >= n && draw_flags.len() >= n && chunks.len() * 8 >= n);
	#[cfg(target_arch = "x86_64")]
	if n >= 8 && use_simd() && std::arch::is_x86_feature_detected!("avx2") {
		// SAFETY: AVX2 support verified at runtime above; slice lengths asserted above.
		unsafe {
			gather_chunks_packed_avx2::<MASK_ID>(chunks, draw_flags, n, eye, fwd, out);
		}
		return;
	}
	for (i, dst) in out.iter_mut().take(n).enumerate() {
		let ch = &chunks[i >> 3];
		let l = i & 7;
		let depth = ((ch.x[l] - eye.x) * fwd.x + (ch.y[l] - eye.y) * fwd.y) + (ch.z[l] - eye.z) * fwd.z;
		let id = if MASK_ID { draw_flags[i] & DRAW_MASK } else { draw_flags[i] };
		*dst = pack_entry(f32_desc_key(depth), id);
	}
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn for_each_in_cell_u16_avx2(part_cell: &[u16], target_cid: u16, mut f: impl FnMut(usize)) {
	use std::arch::x86_64::*;
	let n = part_cell.len();
	let v_tgt = _mm256_set1_epi16(target_cid as i16);
	let ptr = part_cell.as_ptr();
	let mut i = 0usize;
	while i + 16 <= n {
		// SAFETY: `i + 16 <= n` guarantees all 16 `u16` elements are within `part_cell`.
		let mut mask = unsafe {
			let v = _mm256_loadu_si256(ptr.add(i).cast::<__m256i>());
			(_mm256_movemask_epi8(_mm256_cmpeq_epi16(v, v_tgt)) as u32) & 0x5555_5555
		};
		while mask != 0 {
			let lane = (mask.trailing_zeros() >> 1) as usize;
			mask &= mask - 1;
			f(i + lane);
		}
		i += 16;
	}
	for (offset, &cid) in part_cell[i..].iter().enumerate() {
		if cid == target_cid {
			f(i + offset);
		}
	}
}

pub(super) fn for_each_in_cell_u16(part_cell: &[u16], target_cid: u16, mut f: impl FnMut(usize)) {
	#[cfg(target_arch = "x86_64")]
	if part_cell.len() >= 16
		&& use_simd()
		&& std::arch::is_x86_feature_detected!("avx2")
		&& std::arch::is_x86_feature_detected!("bmi1")
	{
		// SAFETY: AVX2 and BMI1 support verified at runtime above.
		unsafe {
			for_each_in_cell_u16_avx2(part_cell, target_cid, f);
		}
		return;
	}
	for (i, &cid) in part_cell.iter().enumerate() {
		if cid == target_cid {
			f(i);
		}
	}
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn for_each_in_cell_u32_avx2(part_cell: &[u32], target_cid: u32, mut f: impl FnMut(usize)) {
	use std::arch::x86_64::*;
	let n = part_cell.len();
	let v_tgt = _mm256_set1_epi32(target_cid as i32);
	let ptr = part_cell.as_ptr();
	let mut i = 0usize;
	while i + 8 <= n {
		// SAFETY: `i + 8 <= n` guarantees all 8 `u32` elements are within `part_cell`.
		let mut mask = unsafe {
			let v = _mm256_loadu_si256(ptr.add(i).cast::<__m256i>());
			_mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(v, v_tgt))) as u32
		};
		while mask != 0 {
			let bit = mask.trailing_zeros() as usize;
			mask &= mask - 1;
			f(i + bit);
		}
		i += 8;
	}
	for (offset, &cid) in part_cell[i..].iter().enumerate() {
		if cid == target_cid {
			f(i + offset);
		}
	}
}

pub(super) fn for_each_in_cell_u32(part_cell: &[u32], target_cid: u32, mut f: impl FnMut(usize)) {
	#[cfg(target_arch = "x86_64")]
	if part_cell.len() >= 16
		&& use_simd()
		&& std::arch::is_x86_feature_detected!("avx2")
		&& std::arch::is_x86_feature_detected!("bmi1")
	{
		// SAFETY: AVX2 and BMI1 support verified at runtime above.
		unsafe {
			for_each_in_cell_u32_avx2(part_cell, target_cid, f);
		}
		return;
	}
	for (i, &cid) in part_cell.iter().enumerate() {
		if cid == target_cid {
			f(i);
		}
	}
}

#[inline(always)]
fn sort_three_u64(items: &mut [u64], a: usize, b: usize, c: usize) {
	if entry_key(items[b]) < entry_key(items[a]) {
		items.swap(a, b);
	}
	if entry_key(items[c]) < entry_key(items[b]) {
		items.swap(b, c);
		if entry_key(items[b]) < entry_key(items[a]) {
			items.swap(a, b);
		}
	}
}

#[inline(always)]
pub(super) fn choose_pivot_u64(items: &mut [u64]) -> (usize, usize, i32) {
	let len = items.len();
	assert!(len >= 3);
	let middle = len / 2;
	let last = len - 1;
	if len > 41 {
		let step = len / 8;
		sort_three_u64(items, 0, step, 2 * step);
		sort_three_u64(items, middle - step, middle, middle + step);
		sort_three_u64(items, last - 2 * step, last - step, last);
		sort_three_u64(items, step, middle, last - step);
	} else {
		sort_three_u64(items, 0, middle, last);
	}
	let pivot = entry_key(items[middle]);
	let mut from = middle;
	let mut to = middle + 1;
	while from > 0 && entry_key(items[from - 1]) == pivot {
		from -= 1;
	}
	while to < len && entry_key(items[to]) == pivot {
		to += 1;
	}
	(from, to, pivot)
}

#[inline(always)]
fn part_scalar_tail_u64(
	items: &mut [u64],
	pivot: i32,
	mut from: usize,
	mut to: usize,
	mut low: usize,
	mut high: usize,
) -> Range<usize> {
	let len = items.len();
	loop {
		while high < len {
			let k = entry_key(items[high]);
			if k > pivot {
				high += 1;
				continue;
			}
			if k < pivot {
				break;
			}
			items.swap(to, high);
			to += 1;
			high += 1;
		}
		while low > 0 {
			let k = entry_key(items[low - 1]);
			if k < pivot {
				low -= 1;
				continue;
			}
			if k > pivot {
				break;
			}
			from -= 1;
			items.swap(from, low - 1);
			low -= 1;
		}
		match (low > 0, high < len) {
			(false, false) => return from..to,
			(true, true) => {
				low -= 1;
				items.swap(low, high);
				high += 1;
			}
			// one side is done: what ties moves over by one to make room
			(false, true) => {
				if to != high {
					items.swap(from, to);
				}
				items.swap(from, high);
				from += 1;
				to += 1;
				high += 1;
			}
			(true, false) => {
				low -= 1;
				from -= 1;
				to -= 1;
				items.swap(low, from);
				items.swap(from, to);
			}
		}
	}
}

/// Branchless AVX2+POPCNT 64-element BlockQuicksort partition on packed `(key, id)` `u64`s producing
/// the exact same permutation as Microsoft STL's 3-way partition (`THIRD_PARTY_NOTICES.md`).
/// - `MODE == 0`: full exact permutation of all three regions (`[0..from)`, `[from..to)`, `[to..len)`).
/// - `MODE == 1`: exact `[0..from)` and `from..to` (only writes left side; safe when all targets `< pivot`).
/// - `MODE == 2`: exact `[to..len)` and `from..to` (only writes right side; safe when all targets `> pivot`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,popcnt")]
unsafe fn part_packed_lut64<const MODE: u8>(
	items: &mut [u64],
	mut from: usize,
	mut to: usize,
	pivot: i32,
) -> Range<usize> {
	use std::arch::x86_64::*;
	let len = items.len();
	assert!(len >= 3 && from <= to && to <= len);
	let mut low = from;
	let mut high = to;
	let v_piv = _mm256_set1_epi32(pivot);

	// 72 bytes so unaligned 8-byte writes at `cnt <= 56` stay strictly in bounds.
	let mut off_r = [0u8; 72];
	let mut off_l = [0u8; 72];
	let mut cur_r = 0usize;
	let mut cnt_r = 0usize;
	let mut cur_l = 0usize;
	let mut cnt_l = 0usize;
	let mut base_r = high;
	let mut base_l = low;

	while low >= 64 && len - high >= 64 {
		if cur_r == cnt_r {
			base_r = high;
			cur_r = 0;
			cnt_r = 0;
			let mut eq_acc = _mm256_setzero_si256();
			// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
			// `high + 64 <= len` (loop condition); before iteration `blk`, `cnt_r <= blk * 8 <= 56`,
			// so an unaligned 8-byte write at `op.add(cnt_r)` stays inside the 72-byte `off_r` buffer.
			unsafe {
				let p = items.as_mut_ptr();
				let op = off_r.as_mut_ptr();
				for blk in 0..8usize {
					let a = _mm256_loadu_ps(p.add(high + blk * 8).cast::<f32>());
					let b = _mm256_loadu_ps(p.add(high + blk * 8 + 4).cast::<f32>());
					let vk = _mm256_castps_si256(_mm256_shuffle_ps(a, b, 0x88));
					eq_acc = _mm256_or_si256(eq_acc, _mm256_cmpeq_epi32(vk, v_piv));
					let m = (_mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(v_piv, vk))) as usize) & 0xFF;
					op.add(cnt_r).cast::<u64>().write_unaligned(LUT_FWD_SHUF[m] + (blk as u64 * 0x0808_0808_0808_0808));
					cnt_r += m.count_ones() as usize;
				}
			}
			if _mm256_testz_si256(eq_acc, eq_acc) == 0 {
				cnt_r = 0;
				if cur_l < cnt_l {
					low = base_l - (off_l[cur_l] as usize);
					cur_l = 0;
					cnt_l = 0;
				}
				let stop = high + 64;
				while high < stop && low > 0 {
					while high < stop {
						let k = entry_key(items[high]);
						if k > pivot {
							high += 1;
							continue;
						}
						if k < pivot {
							break;
						}
						items.swap(to, high);
						to += 1;
						high += 1;
					}
					if high == stop {
						break;
					}
					while low > 0 {
						let k = entry_key(items[low - 1]);
						if k < pivot {
							low -= 1;
							continue;
						}
						if k > pivot {
							break;
						}
						from -= 1;
						items.swap(from, low - 1);
						low -= 1;
					}
					if low == 0 {
						break;
					}
					low -= 1;
					if MODE == 1 {
						items[low] = items[high];
					} else if MODE == 2 {
						items[high] = items[low];
					} else {
						items.swap(low, high);
					}
					high += 1;
				}
				continue;
			}
			high += 64;
			if cnt_r == 0 {
				continue;
			}
		}
		if cur_l == cnt_l {
			base_l = low;
			cur_l = 0;
			cnt_l = 0;
			let mut eq_acc = _mm256_setzero_si256();
			// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
			// `low >= 64` (loop condition) so `low - 64..low` is in `0..len`; before iteration `blk`,
			// `cnt_l <= blk * 8 <= 56`, so an unaligned 8-byte write at `op.add(cnt_l)` stays inside `off_l[72]`.
			unsafe {
				let p = items.as_mut_ptr();
				let op = off_l.as_mut_ptr();
				for blk in 0..8usize {
					let a = _mm256_loadu_ps(p.add(low - 8 - blk * 8).cast::<f32>());
					let b = _mm256_loadu_ps(p.add(low - 4 - blk * 8).cast::<f32>());
					let vk = _mm256_castps_si256(_mm256_shuffle_ps(a, b, 0x88));
					eq_acc = _mm256_or_si256(eq_acc, _mm256_cmpeq_epi32(vk, v_piv));
					let m = (_mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(vk, v_piv))) as usize) & 0xFF;
					op.add(cnt_l).cast::<u64>().write_unaligned(LUT_REV_SHUF[m] + (blk as u64 * 0x0808_0808_0808_0808));
					cnt_l += m.count_ones() as usize;
				}
			}
			if _mm256_testz_si256(eq_acc, eq_acc) == 0 {
				cnt_l = 0;
				if cur_r < cnt_r {
					high = base_r + (off_r[cur_r] as usize);
					cur_r = 0;
					cnt_r = 0;
				}
				let start = low - 64;
				while low > start && high < len {
					while high < len {
						let k = entry_key(items[high]);
						if k > pivot {
							high += 1;
							continue;
						}
						if k < pivot {
							break;
						}
						items.swap(to, high);
						to += 1;
						high += 1;
					}
					if high == len {
						break;
					}
					while low > start {
						let k = entry_key(items[low - 1]);
						if k < pivot {
							low -= 1;
							continue;
						}
						if k > pivot {
							break;
						}
						from -= 1;
						items.swap(from, low - 1);
						low -= 1;
					}
					if low == start {
						break;
					}
					low -= 1;
					if MODE == 1 {
						items[low] = items[high];
					} else if MODE == 2 {
						items[high] = items[low];
					} else {
						items.swap(low, high);
					}
					high += 1;
				}
				continue;
			}
			low -= 64;
			if cnt_l == 0 {
				continue;
			}
		}

		let m = (cnt_l - cur_l).min(cnt_r - cur_r);
		let l_top = base_l - 1;
		// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
		// every offset in `off_l[cur_l..cur_l+m]` and `off_r[cur_r..cur_r+m]` is in `0..64`,
		// `base_l >= 64`, `base_r + 64 <= len`, and `l_top - l < from <= to <= base_r + r` (strictly disjoint).
		unsafe {
			let p = items.as_mut_ptr();
			let pl = p.add(l_top);
			let pr = p.add(base_r);
			let ol = off_l.as_ptr().add(cur_l);
			let or = off_r.as_ptr().add(cur_r);
			let mut i = 0usize;
			while i + 4 <= m {
				let l0 = *ol.add(i) as usize;
				let r0 = *or.add(i) as usize;
				let l1 = *ol.add(i + 1) as usize;
				let r1 = *or.add(i + 1) as usize;
				let l2 = *ol.add(i + 2) as usize;
				let r2 = *or.add(i + 2) as usize;
				let l3 = *ol.add(i + 3) as usize;
				let r3 = *or.add(i + 3) as usize;
				if MODE == 1 {
					*pl.sub(l0) = *pr.add(r0);
					*pl.sub(l1) = *pr.add(r1);
					*pl.sub(l2) = *pr.add(r2);
					*pl.sub(l3) = *pr.add(r3);
				} else if MODE == 2 {
					*pr.add(r0) = *pl.sub(l0);
					*pr.add(r1) = *pl.sub(l1);
					*pr.add(r2) = *pl.sub(l2);
					*pr.add(r3) = *pl.sub(l3);
				} else {
					std::ptr::swap(pl.sub(l0), pr.add(r0));
					std::ptr::swap(pl.sub(l1), pr.add(r1));
					std::ptr::swap(pl.sub(l2), pr.add(r2));
					std::ptr::swap(pl.sub(l3), pr.add(r3));
				}
				i += 4;
			}
			while i < m {
				let l0 = *ol.add(i) as usize;
				let r0 = *or.add(i) as usize;
				if MODE == 1 {
					*pl.sub(l0) = *pr.add(r0);
				} else if MODE == 2 {
					*pr.add(r0) = *pl.sub(l0);
				} else {
					std::ptr::swap(pl.sub(l0), pr.add(r0));
				}
				i += 1;
			}
		}
		cur_l += m;
		cur_r += m;
	}

	if cur_l < cnt_l {
		low = base_l - (off_l[cur_l] as usize);
	}
	if cur_r < cnt_r {
		high = base_r + (off_r[cur_r] as usize);
	}

	// Drain the short side (< 64 elems) cleanly so one side reaches 0 or `len`, then vectorize the long side.
	loop {
		while high < len {
			let k = entry_key(items[high]);
			if k > pivot {
				high += 1;
				continue;
			}
			if k < pivot {
				break;
			}
			items.swap(to, high);
			to += 1;
			high += 1;
		}
		while low > 0 {
			let k = entry_key(items[low - 1]);
			if k < pivot {
				low -= 1;
				continue;
			}
			if k > pivot {
				break;
			}
			from -= 1;
			items.swap(from, low - 1);
			low -= 1;
		}
		if low > 0 && high < len {
			low -= 1;
			if MODE == 1 {
				items[low] = items[high];
			} else if MODE == 2 {
				items[high] = items[low];
			} else {
				items.swap(low, high);
			}
			high += 1;
		} else {
			break;
		}
	}

	// Branchless AVX2 one-sided shift matching STL's `(true, false)` step (`high == len`, single pivot `to == from + 1`).
	if high == len && to == from + 1 {
		while low >= 64 && from - low >= 64 {
			let mut cnt = 0usize;
			let mut eq_acc = _mm256_setzero_si256();
			// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
			// `low >= 64` and `from < to <= len`; `cnt <= blk * 8 <= 56` keeps unaligned 8-byte writes inside `off_l[72]`.
			unsafe {
				let p = items.as_mut_ptr();
				let op = off_l.as_mut_ptr();
				for blk in 0..8usize {
					let a = _mm256_loadu_ps(p.add(low - 8 - blk * 8).cast::<f32>());
					let b = _mm256_loadu_ps(p.add(low - 4 - blk * 8).cast::<f32>());
					let vk = _mm256_castps_si256(_mm256_shuffle_ps(a, b, 0x88));
					eq_acc = _mm256_or_si256(eq_acc, _mm256_cmpeq_epi32(vk, v_piv));
					let m = (_mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(vk, v_piv))) as usize) & 0xFF;
					op.add(cnt).cast::<u64>().write_unaligned(LUT_REV_SHUF[m] + (blk as u64 * 0x0808_0808_0808_0808));
					cnt += m.count_ones() as usize;
				}
			}
			if _mm256_testz_si256(eq_acc, eq_acc) == 0 {
				break;
			}
			if cnt > 0 {
				// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
				// `cnt <= 64 <= from - low`, so `low - 64..low` and `from - cnt..=from` are strictly disjoint
				// and both inside `0..len`; iterating `j = 0..cnt` reads `from - 1 - j` before writing `from - j`.
				unsafe {
					let p = items.as_mut_ptr();
					let pl = p.add(low - 1);
					let pf = p.add(from);
					let ol = off_l.as_ptr();
					let piv_val = *pf;
					for j in 0..cnt {
						let dst = pl.sub(*ol.add(j) as usize);
						let a = *dst;
						if MODE != 2 {
							*dst = *pf.sub(1 + j);
						}
						if MODE != 1 {
							*pf.sub(j) = a;
						}
					}
					*pf.sub(cnt) = piv_val;
				}
				from -= cnt;
				to -= cnt;
			}
			low -= 64;
		}
	}

	// Branchless AVX2 one-sided shift matching STL's `(false, true)` step (`low == 0`, single pivot `to == from + 1`).
	if low == 0 && to == from + 1 {
		while len - high >= 64 && high - to >= 64 {
			let mut cnt = 0usize;
			let mut eq_acc = _mm256_setzero_si256();
			// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
			// `high + 64 <= len`; `cnt <= blk * 8 <= 56` keeps unaligned 8-byte writes inside `off_r[72]`.
			unsafe {
				let p = items.as_mut_ptr();
				let op = off_r.as_mut_ptr();
				for blk in 0..8usize {
					let a = _mm256_loadu_ps(p.add(high + blk * 8).cast::<f32>());
					let b = _mm256_loadu_ps(p.add(high + blk * 8 + 4).cast::<f32>());
					let vk = _mm256_castps_si256(_mm256_shuffle_ps(a, b, 0x88));
					eq_acc = _mm256_or_si256(eq_acc, _mm256_cmpeq_epi32(vk, v_piv));
					let m = (_mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(v_piv, vk))) as usize) & 0xFF;
					op.add(cnt).cast::<u64>().write_unaligned(LUT_FWD_SHUF[m] + (blk as u64 * 0x0808_0808_0808_0808));
					cnt += m.count_ones() as usize;
				}
			}
			if _mm256_testz_si256(eq_acc, eq_acc) == 0 {
				break;
			}
			if cnt > 0 {
				// SAFETY: `p` is derived fresh from `items` and `items` is not accessed while `p` is live;
				// `cnt <= 64 <= high - to` (`to == from + 1`), so `from..=from + cnt` and `high..high + 64` are
				// strictly disjoint and both inside `0..len`; iterating `j = 0..cnt` reads `from + 1 + j` before writing `from + j`.
				unsafe {
					let p = items.as_mut_ptr();
					let pr = p.add(high);
					let pf = p.add(from);
					let or = off_r.as_ptr();
					let piv_val = *pf;
					for j in 0..cnt {
						let dst = pr.add(*or.add(j) as usize);
						let a = *dst;
						if MODE != 1 {
							*dst = *pf.add(1 + j);
						}
						if MODE != 2 {
							*pf.add(j) = a;
						}
					}
					*pf.add(cnt) = piv_val;
				}
				from += cnt;
				to += cnt;
			}
			high += 64;
		}
	}

	part_scalar_tail_u64(items, pivot, from, to, low, high)
}

pub(super) fn part_fast_u64<const MODE: u8>(items: &mut [u64], from: usize, to: usize, pivot: i32) -> Range<usize> {
	let len = items.len();
	assert!(len >= 3 && from <= to && to <= len);
	#[cfg(target_arch = "x86_64")]
	if len >= 128
		&& use_simd()
		&& std::arch::is_x86_feature_detected!("avx2")
		&& std::arch::is_x86_feature_detected!("popcnt")
	{
		// SAFETY: AVX2 and POPCNT verified at runtime above; `len >= 128` and `from <= to <= len` asserted above.
		return unsafe { part_packed_lut64::<MODE>(items, from, to, pivot) };
	}
	part_scalar_tail_u64(items, pivot, from, to, from, to)
}

/// Checks whether moving `id` from `old_key` to `new_key` leaves every visited partition and leaf target order identical.
#[inline]
pub(super) fn tree_invariant_for_edit(tree: &[TreeNode], root: u16, targets: &[i32], id: u32, old_key: i32, new_key: i32) -> bool {
	let mut cur = root;
	loop {
		if cur == TREE_NONE {
			return true;
		}
		if cur == TREE_LEAF {
			return targets.binary_search(&old_key).is_err() && targets.binary_search(&new_key).is_err();
		}
		let node = &tree[cur as usize];
		for &sample_id in &node.samples[..node.sample_len as usize] {
			if sample_id == id {
				return false;
			}
		}
		let ord_old = old_key.cmp(&node.pivot);
		if ord_old != new_key.cmp(&node.pivot) {
			return false;
		}
		match ord_old {
			Ordering::Less => cur = node.left,
			Ordering::Equal => return !node.targets_eq,
			Ordering::Greater => cur = node.right,
		}
	}
}

/// Target-guided sort matching Microsoft STL's `std::sort` steps: skips every partition that holds no
/// target key and skips leaf sorts (a stable leaf sort preserves the order of equal keys).
#[allow(clippy::too_many_arguments)]
pub(super) fn sort_targeted(
	items: &mut [u64],
	base_offset: usize,
	targets: &[i32],
	budget: usize,
	out: &mut Vec<(u32, u64)>,
	tree: &mut Vec<TreeNode>,
	tree_ok: &mut bool,
) -> u16 {
	if targets.is_empty() {
		return TREE_NONE;
	}
	if items.len() <= KEPT || budget == 0 {
		if targets.len() == 1 {
			let t = targets[0];
			let key_hi = u64::from(key_to_u32(t)) << 32;
			for (i, &e) in items.iter().enumerate() {
				if entry_key(e) == t {
					out.push((entry_id(e), key_hi | ((base_offset + i) as u64)));
				}
			}
		} else {
			let t_min = targets[0];
			let t_max = targets[targets.len() - 1];
			for (i, &e) in items.iter().enumerate() {
				let k = entry_key(e);
				if k >= t_min && k <= t_max && targets.binary_search(&k).is_ok() {
					out.push((entry_id(e), (u64::from(key_to_u32(k)) << 32) | ((base_offset + i) as u64)));
				}
			}
		}
		return TREE_LEAF;
	}

	let next_budget = budget / 2 + budget / 4;
	let node_idx = if *tree_ok && tree.len() < TREE_MAX_NODES {
		let len = items.len();
		let middle = len / 2;
		let last = len - 1;
		let mut samples = [0u32; 9];
		let sample_len = if len > 41 {
			let step = len / 8;
			samples = [
				entry_id(items[0]),
				entry_id(items[step]),
				entry_id(items[2 * step]),
				entry_id(items[middle - step]),
				entry_id(items[middle]),
				entry_id(items[middle + step]),
				entry_id(items[last - 2 * step]),
				entry_id(items[last - step]),
				entry_id(items[last]),
			];
			9u8
		} else {
			samples[0] = entry_id(items[0]);
			samples[1] = entry_id(items[middle]);
			samples[2] = entry_id(items[last]);
			3u8
		};
		let idx = tree.len() as u16;
		tree.push(TreeNode {
			pivot: 0,
			sample_len,
			targets_eq: false,
			left: TREE_NONE,
			right: TREE_NONE,
			samples,
		});
		idx
	} else {
		*tree_ok = false;
		TREE_NONE
	};

	let (from, to, pivot) = choose_pivot_u64(items);
	let (split_lt, split_le) = if targets.len() == 1 {
		match targets[0].cmp(&pivot) {
			Ordering::Less => (1, 1),
			Ordering::Equal => (0, 1),
			Ordering::Greater => (0, 0),
		}
	} else {
		let lt = targets.partition_point(|&t| t < pivot);
		let le = lt + targets[lt..].partition_point(|&t| t == pivot);
		(lt, le)
	};
	let need_left = split_lt > 0;
	let need_eq = split_lt < split_le;
	let need_right = split_le < targets.len();

	let ties = if need_left && !need_right && !need_eq {
		part_fast_u64::<1>(items, from, to, pivot)
	} else if need_right && !need_left && !need_eq {
		part_fast_u64::<2>(items, from, to, pivot)
	} else {
		part_fast_u64::<0>(items, from, to, pivot)
	};

	if need_eq {
		let key_hi = u64::from(key_to_u32(pivot)) << 32;
		for (off, &e) in items[ties.clone()].iter().enumerate() {
			out.push((entry_id(e), key_hi | ((base_offset + ties.start + off) as u64)));
		}
	}

	let (before, rest) = items.split_at_mut(ties.start);
	let after = &mut rest[ties.len()..];

	let left_idx = if need_left {
		sort_targeted(before, base_offset, &targets[..split_lt], next_budget, out, tree, tree_ok)
	} else {
		TREE_NONE
	};
	let right_idx = if need_right {
		sort_targeted(after, base_offset + ties.end, &targets[split_le..], next_budget, out, tree, tree_ok)
	} else {
		TREE_NONE
	};

	if node_idx != TREE_NONE {
		let node = &mut tree[node_idx as usize];
		node.pivot = pivot;
		node.targets_eq = need_eq;
		node.left = left_idx;
		node.right = right_idx;
	}
	node_idx
}

/// Full sort of packed `(key, id)` `u64`s matching Microsoft STL's `std::sort` steps (used by [`super::Listed::places`]).
pub(super) fn sort_u64(items: &mut [u64]) {
	sort_u64_within(items, items.len());
}

/// Partition-only form of [`sort_u64`]: runs the exact same Microsoft STL pivots and partitions down to
/// `<= KEPT` (32) leaves (and stable `sort_by_key` if `budget == 0`), skipping leaf insertion sorts so
/// `(key_to_u32(entry_key(e)) << 32) | pos` yields the exact same total order as [`sort_u64`].
pub(super) fn sort_u64_for_ranks(items: &mut [u64]) {
	sort_u64_for_ranks_within(items, items.len());
}

fn sort_u64_for_ranks_within(mut items: &mut [u64], mut budget: usize) {
	while items.len() > KEPT && budget > 0 {
		budget = budget / 2 + budget / 4;
		let (from, to, pivot) = choose_pivot_u64(items);
		let ties = part_fast_u64::<0>(items, from, to, pivot);
		let (before, rest) = items.split_at_mut(ties.start);
		let after = &mut rest[ties.len()..];
		if before.len() < after.len() {
			sort_u64_for_ranks_within(before, budget);
			items = after;
		} else {
			sort_u64_for_ranks_within(after, budget);
			items = before;
		}
	}
	if items.len() > KEPT {
		items.sort_by_key(|&e| entry_key(e));
	}
}

fn sort_u64_within(mut items: &mut [u64], mut budget: usize) {
	while items.len() > KEPT && budget > 0 {
		budget = budget / 2 + budget / 4;
		let (from, to, pivot) = choose_pivot_u64(items);
		let ties = part_fast_u64::<0>(items, from, to, pivot);
		let (before, rest) = items.split_at_mut(ties.start);
		let after = &mut rest[ties.len()..];
		if before.len() < after.len() {
			sort_u64_within(before, budget);
			items = after;
		} else {
			sort_u64_within(after, budget);
			items = before;
		}
	}
	// Stable insertion sort on small leaf (<= 32 items) or stable merge sort when budget hits 0.
	let n = items.len();
	if n <= KEPT {
		for i in 1..n {
			let e = items[i];
			let k = entry_key(e);
			let mut j = i;
			while j > 0 && entry_key(items[j - 1]) > k {
				items[j] = items[j - 1];
				j -= 1;
			}
			items[j] = e;
		}
	} else {
		items.sort_by_key(|&e| entry_key(e));
	}
}
