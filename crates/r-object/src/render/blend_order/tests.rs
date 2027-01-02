//! Differential, regression, stress, and scaling tests holding `blend_order`'s incremental AVX2 and
//! forced-scalar paths to `c682d2665`'s exact reference implementation.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use foldhash::fast::RandomState;
use glam::{Affine3A, IVec3, Vec3};

use super::cells::{CellMap, PartCellIdx, PartThingIdx, SortScratch, box_distance_fast, flush_cells, world_box_fast};
use super::sort::{
	KEPT, MidChunk8, choose_pivot_u64, depth_desc_u32, desc_u32_f32_eq, entry_id, entry_key, f32_desc_key, for_each_in_cell_u16,
	for_each_in_cell_u32, gather_chunks_packed, key_to_u32, pack_entry, part_fast_u64, sort_desc_keys_u64, sort_u64, sort_u64_for_ranks,
	with_force_scalar,
};
use super::{
	ClipListed, DRAW_MASK, FACES, Listed, Listing, MULTI_THING_BIT, NO_CELL, NO_THING, PART_HAS_UNKNOWN, PLAIN_MIDDLE_BIT, PendingEdit, Thing,
	cell_coord, next_clip_geom_id, set_ext_bit,
};
use crate::lod::{box_distance, world_box};
use crate::render::camera::{Camera, CameraSpec};
use crate::render::culling::{Bounds, CLUSTER_CELL, Frustum};
use crate::render::in_draw::DrawItem;
use crate::render::materials::{GLASS, SMOOTH_PLASTIC};
use crate::render::prepared::PreparedGeometry;
use crate::scene::{Decal, Part, Scene};

/// Exact reference `c682d2665` Microsoft STL sort (`THIRD_PARTY_NOTICES.md`).
fn ref_sort<T>(items: &mut [T], order: &impl Fn(&T, &T) -> Ordering) {
	ref_sort_within(items, order, items.len());
}

fn ref_sort_within<T>(mut items: &mut [T], order: &impl Fn(&T, &T) -> Ordering, mut budget: usize) {
	while items.len() > KEPT && budget > 0 {
		budget = budget / 2 + budget / 4;
		let ties = ref_part(items, order);
		let (before, rest) = items.split_at_mut(ties.start);
		let after = &mut rest[ties.len()..];
		if before.len() < after.len() {
			ref_sort_within(before, order, budget);
			items = after;
		} else {
			ref_sort_within(after, order, budget);
			items = before;
		}
	}
	items.sort_by(order);
}

fn ref_part<T>(items: &mut [T], order: &impl Fn(&T, &T) -> Ordering) -> Range<usize> {
	let (len, middle, last) = (items.len(), items.len() / 2, items.len() - 1);
	if len > 41 {
		let step = len / 8;
		for three in [[0, step, 2 * step], [middle - step, middle, middle + step], [last - 2 * step, last - step, last], [step, middle, last - step]] {
			ref_sort_three(items, three, order);
		}
	} else {
		ref_sort_three(items, [0, middle, last], order);
	}
	let (mut from, mut to) = (middle, middle + 1);
	while from > 0 && order(&items[from - 1], &items[from]).is_eq() {
		from -= 1;
	}
	while to < len && order(&items[to], &items[from]).is_eq() {
		to += 1;
	}
	let (mut low, mut high) = (from, to);
	loop {
		while high < len {
			match order(&items[from], &items[high]) {
				Ordering::Less => {}
				Ordering::Equal => {
					items.swap(to, high);
					to += 1;
				}
				Ordering::Greater => break,
			}
			high += 1;
		}
		while low > 0 {
			match order(&items[low - 1], &items[from]) {
				Ordering::Less => {}
				Ordering::Equal => {
					from -= 1;
					items.swap(from, low - 1);
				}
				Ordering::Greater => break,
			}
			low -= 1;
		}
		match (low > 0, high < len) {
			(false, false) => return from..to,
			(true, true) => {
				low -= 1;
				items.swap(low, high);
				high += 1;
			}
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

fn ref_sort_three<T>(items: &mut [T], [a, b, c]: [usize; 3], order: &impl Fn(&T, &T) -> Ordering) {
	if order(&items[b], &items[a]).is_lt() {
		items.swap(a, b);
	}
	if order(&items[c], &items[b]).is_lt() {
		items.swap(b, c);
		if order(&items[b], &items[a]).is_lt() {
			items.swap(a, b);
		}
	}
}

/// Frozen copy of `c682d2665` (+ `e05c484b8`, `94c511d47`, `6a2245c5e`) `Listing::of` so changes to shipped `Listing::of` cannot move the oracle.
fn ref_listing_of(draw: &DrawItem, part: &Part) -> Listing {
	if !draw.transparent || draw.highlight_only || draw.glass || draw.with_glass {
		Listing::Beside
	} else if part.adorned.is_some()
		|| part.in_character
		|| draw.drawn_last
		|| part.blends_opaque
		|| part.material == GLASS
		|| part.material == crate::cost::FORCEFIELD
		|| part.own_material == Some(crate::cost::FORCEFIELD)
	{
		Listing::Unknown
	} else if draw.write_depth {
		Listing::Blended
	} else {
		Listing::In
	}
}

struct RefCell {
	low: Vec3,
	high: Vec3,
	first: u32,
	things: Vec<Thing>,
	unknown: bool,
}

fn ref_build_cells(scene: &Scene, draws: &[DrawItem], draw_parts: &[u32]) -> Vec<RefCell> {
	let mut cells: Vec<RefCell> = Vec::new();
	let mut held: HashMap<IVec3, usize, RandomState> = HashMap::default();
	for (index, (draw, &owner)) in draws.iter().zip(draw_parts).enumerate() {
		let part = &scene.parts[owner as usize];
		let listing = ref_listing_of(draw, part);
		if draw.finished || (part.adorned.is_some() && listing == Listing::Beside) {
			continue;
		}
		let (low, high) = world_box(&part.cframe, part.size);
		let (place, point) = (Vec3::from(part.cframe.translation), draw.blend_point());
		let middle = match part.decals.get(draw.decal_order.2 as usize).filter(|_| draw.decal) {
			_ if point != place => point,
			Some(decal) => part.cframe.transform_point3(FACES.get(decal.face as usize).copied().unwrap_or(Vec3::ZERO) * part.size * 0.5),
			None => (low + high) * 0.5,
		};
		if !place.is_finite() || !low.is_finite() || !high.is_finite() {
			continue;
		}
		let index_cell = *held.entry((place / CLUSTER_CELL).floor().as_ivec3()).or_insert_with(|| {
			cells.push(RefCell { low, high, first: owner, things: Vec::new(), unknown: false });
			cells.len() - 1
		});
		let cell = &mut cells[index_cell];
		(cell.low, cell.high, cell.first) = (cell.low.min(low), cell.high.max(high), cell.first.min(owner));
		match listing {
			Listing::Beside => {}
			Listing::Unknown => cell.unknown = true,
			Listing::In | Listing::Blended => cell.things.push(Thing { draw: index as u32, part: owner, decal: draw.decal, middle, listing }),
		}
	}
	cells.retain(|cell| cell.unknown || !cell.things.is_empty());
	for cell in &mut cells {
		cell.things.sort_by_key(|thing| (thing.part, thing.decal, thing.draw));
	}
	cells
}

fn ref_places_from_cells(
	cells: &[RefCell],
	draws_len: usize,
	camera: &Camera,
	frustum: &Frustum,
	coverage: bool,
	mut emitters: Vec<(usize, f32, f32)>,
) -> Option<Vec<usize>> {
	let in_view = |cell: &&RefCell| frustum.intersects(Bounds::new((cell.low, cell.high), Affine3A::IDENTITY));
	let mut vis: Vec<(f32, &RefCell)> = cells.iter().filter(in_view).map(|cell| (box_distance(camera.eye, cell.low, cell.high), cell)).collect();
	if vis.iter().any(|(_, cell)| cell.unknown) {
		return None;
	}
	vis.sort_by(|(a, one), (b, other)| a.total_cmp(b).then(one.first.cmp(&other.first)));
	let things = vis.iter().flat_map(|(_, cell)| &cell.things).filter(|thing| !(coverage && thing.listing == Listing::Blended));
	let mut list: Vec<(f32, usize)> = things.map(|thing| (camera.depth(thing.middle), thing.draw as usize)).collect();
	let count = draws_len + emitters.iter().map(|&(emitter, ..)| emitter + 1).max().unwrap_or(0);
	emitters.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
	list.extend(emitters.into_iter().map(|(emitter, _, depth)| (depth, draws_len + emitter)));
	ref_sort(&mut list, &|(a, _), (b, _)| b.total_cmp(a));
	let mut places = vec![usize::MAX; count];
	for (place, (_, thing)) in list.into_iter().enumerate() {
		places[thing] = place;
	}
	Some(places)
}

/// Exact reference `c682d2665` (+ `e05c484b8`) implementation held as the oracle for all differential tests.
fn ref_places(
	scene: &Scene,
	draws: &[DrawItem],
	draw_parts: &[u32],
	camera: &Camera,
	frustum: &Frustum,
	coverage: bool,
	emitters: Vec<(usize, f32, f32)>,
) -> Option<Vec<usize>> {
	let cells = ref_build_cells(scene, draws, draw_parts);
	ref_places_from_cells(&cells, draws.len(), camera, frustum, coverage, emitters)
}

struct Rng(u64);
impl Rng {
	fn next(&mut self) -> u64 {
		let mut x = self.0;
		x ^= x << 13;
		x ^= x >> 7;
		x ^= x << 17;
		self.0 = x;
		x
	}
	fn f32(&mut self, lo: f32, hi: f32) -> f32 {
		let t = (self.next() >> 40) as f32 / ((1u64 << 24) as f32);
		lo + (hi - lo) * t
	}
}

/// `n` items of `kinds` kinds in a mixed order, sorted by kind.
fn sorted(n: usize, kinds: usize) -> Vec<usize> {
	let mut items: Vec<usize> = (0..n).collect();
	ref_sort(&mut items, &|a, b| (a * 7 % kinds).cmp(&(b * 7 % kinds)));
	items
}

#[test]
fn every_length_comes_out_sorted_and_whole_and_ties_stay_in_order_up_to_32() {
	for n in (0..100).chain([500, 3000]) {
		for kinds in [1, 2, 3, n / 2 + 1, 4099] {
			let items = sorted(n, kinds);
			assert!(items.windows(2).all(|two| two[0] * 7 % kinds <= two[1] * 7 % kinds), "{n} of {kinds} kinds: {items:?}");
			let mut all = items.clone();
			all.sort_unstable();
			assert!(all.into_iter().eq(0..n), "{n} of {kinds} kinds: {items:?}");
			let kept = items.windows(2).all(|two| two[0] * 7 % kinds != two[1] * 7 % kinds || two[0] < two[1]);
			assert!(kept || n > 32, "{n} of {kinds} kinds: {items:?}");
		}
	}
}

/// The same order on every machine: written down from the public library's steps, worked out apart from this file.
#[test]
fn thirty_three_items_come_out_in_one_known_order() {
	let known = [0, 32, 16, 7, 23, 14, 30, 5, 21, 12, 28, 3, 19, 10, 26, 1, 17, 8, 24, 15, 31, 6, 22, 13, 29, 4, 20, 11, 27, 2, 18, 9, 25];
	assert_eq!(sorted(33, 16), known);
}

/// `part_fast_u64` (modes 0/1/2), `gather_chunks_packed`, `for_each_in_cell_u16`/`u32`, `cell_coord`,
/// `CellMap` (with delete & adversarial coordinates), and `PartCellIdx`/`PartThingIdx` widening.
#[test]
fn fast_part_and_kernels_match_scalar_and_reference() {
	let mut rng = Rng(0xDEAD_BEEF_1234_5678);
	for case in 0..3_000usize {
		let n = match case % 11 {
			0 => 3,
			1 => 32,
			2 => 33,
			3 => 41,
			4 => 42,
			5 => 95,
			6 => 127,
			7 => 128,
			8 => 192,
			_ => 33 + (rng.next() as usize % 560),
		};
		let kinds = [1, 2, 3, 7, 30, 100_000][case % 6];
		let skew = case % 13;
		let mut ref_v: Vec<(f32, usize)> = (0..n)
			.map(|i| {
				let v = if skew == 11 {
					if i < n / 3 { rng.f32(-50.0, 0.0) } else { rng.f32(500.0, 550.0) }
				} else if skew == 12 {
					if i < (n * 2) / 3 { rng.f32(500.0, 550.0) } else { rng.f32(-50.0, 0.0) }
				} else {
					match rng.next() % 120 {
						0 => 0.0f32,
						1 => -0.0f32,
						2 => f32::INFINITY,
						3 => f32::NEG_INFINITY,
						4 => f32::NAN,
						5 => -f32::NAN,
						_ => ((rng.next() % kinds) as f32) - (kinds as f32 * 0.5),
					}
				};
				(v, i)
			})
			.collect();
		let orig_packed: Vec<u64> = ref_v.iter().map(|&(d, i)| pack_entry(f32_desc_key(d), i as u32)).collect();
		let ref_ties = ref_part(&mut ref_v, &|(a, _), (b, _)| b.total_cmp(a));
		for force_scalar in [false, true] {
			let mut v0 = orig_packed.clone();
			let r0 = with_force_scalar(force_scalar, || {
				let (f, t, p) = choose_pivot_u64(&mut v0);
				part_fast_u64::<0>(&mut v0, f, t, p)
			});
			assert_eq!(ref_ties, r0, "case {case} n={n} scalar={force_scalar} mode=0: ties range mismatch");
			for (i, &(ref_d, ref_id)) in ref_v.iter().enumerate() {
				assert_eq!(ref_id as u32, entry_id(v0[i]), "case {case} n={n} pos={i} scalar={force_scalar}: id mismatch");
				assert_eq!(f32_desc_key(ref_d), entry_key(v0[i]), "case {case} n={n} pos={i} scalar={force_scalar}: key mismatch");
			}

			// One-sided left-only (MODE=1) and right-only (MODE=2) exactness on their target halves.
			let mut v1 = orig_packed.clone();
			let r1 = with_force_scalar(force_scalar, || {
				let (f, t, p) = choose_pivot_u64(&mut v1);
				part_fast_u64::<1>(&mut v1, f, t, p)
			});
			assert_eq!(ref_ties, r1);
			assert_eq!(&v0[..r0.start], &v1[..r1.start], "case {case} n={n} mode=1 left mismatch");

			let mut v2 = orig_packed.clone();
			let r2 = with_force_scalar(force_scalar, || {
				let (f, t, p) = choose_pivot_u64(&mut v2);
				part_fast_u64::<2>(&mut v2, f, t, p)
			});
			assert_eq!(ref_ties, r2);
			assert_eq!(&v0[r0.end..], &v2[r2.end..], "case {case} n={n} mode=2 right mismatch");
		}
	}

	// Verify `gather_chunks_packed` AVX2 == forced-scalar across lengths 0..=257 (MASK_ID false and true).
	let eye = Vec3::new(12.5, -34.25, 1_000_000.0);
	let fwd = Vec3::new(0.26726124, -0.5345225, 0.8017837);
	for n in 0..=257usize {
		let mut chunks = vec![MidChunk8::default(); (n + 7) >> 3];
		let mut draw_flags = Vec::with_capacity(n);
		for i in 0..n {
			let ch = &mut chunks[i >> 3];
			let l = i & 7;
			ch.x[l] = if i == 5 { f32::NAN } else if i == 11 { -0.0 } else { rng.f32(-1e5, 1e5) };
			ch.y[l] = if i == 7 { f32::INFINITY } else { rng.f32(-1e5, 1e5) };
			ch.z[l] = if i == 9 { f32::NEG_INFINITY } else { rng.f32(-1e5, 1e5) };
			draw_flags.push((i as u32) | if i.is_multiple_of(3) { 0x8000_0000 } else { 0 });
		}
		let mut avx_a = vec![0u64; n];
		let mut sca_a = vec![0u64; n];
		let mut avx_b = vec![0u64; n];
		let mut sca_b = vec![0u64; n];
		with_force_scalar(false, || {
			gather_chunks_packed::<false>(&chunks, &draw_flags, n, eye, fwd, &mut avx_a);
			gather_chunks_packed::<true>(&chunks, &draw_flags, n, eye, fwd, &mut avx_b);
		});
		with_force_scalar(true, || {
			gather_chunks_packed::<false>(&chunks, &draw_flags, n, eye, fwd, &mut sca_a);
			gather_chunks_packed::<true>(&chunks, &draw_flags, n, eye, fwd, &mut sca_b);
		});
		assert_eq!(avx_a, sca_a, "gather_chunks_packed<false> n={n}: AVX2 != scalar");
		assert_eq!(avx_b, sca_b, "gather_chunks_packed<true> n={n}: AVX2 != scalar");
		for i in 0..n {
			assert_eq!(entry_id(avx_b[i]), draw_flags[i] & DRAW_MASK);
		}
	}

	// Verify `for_each_in_cell_u16` and `for_each_in_cell_u32` AVX2 == forced-scalar across lengths 0..=257.
	for n in 0..=257usize {
		let pc16: Vec<u16> = (0..n).map(|_| (rng.next() % 7) as u16).collect();
		let pc32: Vec<u32> = pc16.iter().map(|&c| u32::from(c)).collect();
		let (mut a16, mut s16, mut a32, mut s32) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
		with_force_scalar(false, || {
			for_each_in_cell_u16(&pc16, 3, |i| a16.push(i));
			for_each_in_cell_u32(&pc32, 3, |i| a32.push(i));
		});
		with_force_scalar(true, || {
			for_each_in_cell_u16(&pc16, 3, |i| s16.push(i));
			for_each_in_cell_u32(&pc32, 3, |i| s32.push(i));
		});
		assert_eq!(a16, s16, "for_each_in_cell_u16 n={n}");
		assert_eq!(a32, s32, "for_each_in_cell_u32 n={n}");
		assert_eq!(a16, a32, "u16 != u32 n={n}");
	}

	// Verify `cell_coord` matches `(place / CLUSTER_CELL).floor().as_ivec3()` on subnormals and edge floats.
	for &x in &[-1e-44f32, -1e-43, -1e-38, -f32::MIN_POSITIVE, -0.0, 0.0, 1e-44, -128.0, 128.0, 1e6, -1e6, 1e12] {
		let p = Vec3::new(x, x * 0.5, -x);
		assert_eq!(cell_coord(p), (p / CLUSTER_CELL).floor().as_ivec3(), "cell_coord mismatch at {x:?}");
	}

	// Verify `CellMap` insert/get/remove (backward-shift deletion) against std HashMap across 5,000 ops + adversarial 2^24 keys.
	let mut cm = CellMap::with_capacity(16);
	let mut hm: HashMap<IVec3, u32, RandomState> = HashMap::default();
	for step in 0..5_000u32 {
		let c = if step.is_multiple_of(5) {
			IVec3::new(((rng.next() % 64) as i32) << 24, 0, 0)
		} else {
			IVec3::new((rng.next() % 40) as i32 - 20, (rng.next() % 10) as i32, (rng.next() % 40) as i32 - 20)
		};
		if rng.next().is_multiple_of(3) {
			assert_eq!(cm.remove(c), hm.remove(&c));
		} else {
			cm.insert(c, step);
			hm.insert(c, step);
		}
		assert_eq!(cm.get(c), hm.get(&c).copied());
	}
	for (&k, &v) in &hm {
		assert_eq!(cm.get(k), Some(v));
	}

	// Verify `PartCellIdx` and `PartThingIdx` compact u16 -> wide u32 transparent promotion.
	let mut pci = PartCellIdx::new(10);
	pci.set(0, 0);
	pci.set(1, 65_534);
	pci.set(2, NO_CELL);
	pci.set(3, 70_000); // triggers widen
	assert_eq!((pci.get(0), pci.get(1), pci.get(2), pci.get(3)), (0, 65_534, NO_CELL, 70_000));

	let mut pti = PartThingIdx::new(10);
	pti.set(0, 12 | PLAIN_MIDDLE_BIT);
	pti.set(1, 16_381 | MULTI_THING_BIT);
	pti.set(2, PART_HAS_UNKNOWN);
	pti.set(3, NO_THING);
	pti.set(4, 20_000 | PLAIN_MIDDLE_BIT); // triggers widen
	assert_eq!(
		(pti.get(0), pti.get(1), pti.get(2), pti.get(3), pti.get(4)),
		(12 | PLAIN_MIDDLE_BIT, 16_381 | MULTI_THING_BIT, PART_HAS_UNKNOWN, NO_THING, 20_000 | PLAIN_MIDDLE_BIT)
	);

	// Verify inlined `world_box_fast` and `box_distance_fast` match `crate::lod` bit-for-bit.
	for _ in 0..200 {
		let rot = glam::Quat::from_euler(glam::EulerRot::YXZ, rng.f32(-3.0, 3.0), rng.f32(-2.0, 2.0), rng.f32(-2.0, 2.0));
		let pos = Vec3::new(rng.f32(-1e5, 1e5), rng.f32(-1e5, 1e5), rng.f32(-1e5, 1e5));
		let size = Vec3::new(rng.f32(0.1, 50.0), rng.f32(0.1, 50.0), rng.f32(0.1, 50.0));
		let cf = Affine3A::from_rotation_translation(rot, pos);
		let (l0, h0) = world_box(&cf, size);
		let (l1, h1) = world_box_fast(&cf, size);
		assert_eq!((l0.to_array().map(f32::to_bits), h0.to_array().map(f32::to_bits)), (l1.to_array().map(f32::to_bits), h1.to_array().map(f32::to_bits)));
		let e = Vec3::new(rng.f32(-1e5, 1e5), rng.f32(-1e5, 1e5), rng.f32(-1e5, 1e5));
		assert_eq!(box_distance(e, l0, h0).to_bits(), box_distance_fast(e, l0, h0).to_bits());
	}
}

fn test_dummy_gpu_fixtures() -> (crate::render::gpu::Gpu, Arc<crate::render::resources::GpuMesh>, Arc<crate::render::in_draw::MaterialBinding>) {
	let gpu = crate::render::gpu::Gpu::new().expect("gpu for test buffers");
	let dummy_mesh = Arc::new(crate::render::resources::GpuMesh::upload(&gpu, "blend-order-test", &crate::render::geometry::block()));
	let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("blend-order-empty"), entries: &[] });
	let feedback = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("blend-order-empty"), layout: &layout, entries: &[] });
	let info = gpu.device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("blend-order-mat"),
		size: 64,
		usage: wgpu::BufferUsages::UNIFORM,
		mapped_at_creation: false,
	});
	let dummy_mat = Arc::new(crate::render::in_draw::MaterialBinding {
		maps: Default::default(),
		clamped: false,
		info,
		feedback,
		group: parking_lot::Mutex::new(None),
	});
	(gpu, dummy_mesh, dummy_mat)
}

fn test_dummy_geom(gpu: &crate::render::gpu::Gpu, draws: Vec<DrawItem>, draw_parts: Vec<u32>) -> PreparedGeometry {
	let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("blend-order-test"),
		size: 64,
		usage: wgpu::BufferUsages::STORAGE,
		mapped_at_creation: false,
	});
	PreparedGeometry {
		draws,
		instances: buf.clone(),
		no_lights: buf,
		light_grid: None,
		light_grid_texture: None,
		grid_for: None,
		grid_place: None,
		framing: Default::default(),
		organic_noise: None,
		surface_maps: None,
		detail_maps: None,
		part_draws: Vec::new(),
		parts: Vec::new(),
		draw_parts,
		instance_count: 1,
		bytes: 0,
		held: 0,
		missing: Vec::new(),
		families: std::sync::OnceLock::new(),
		local_fillers: Arc::new(std::sync::OnceLock::new()),
		listed: Arc::new(std::sync::OnceLock::new()),
		clip_geom_id: 0,
		frame_views: Arc::new(std::sync::OnceLock::new()),
		since: Default::default(),
	}
}

#[allow(clippy::too_many_arguments)]
fn test_make_draw(
	mesh: &Arc<crate::render::resources::GpuMesh>,
	mat: &Arc<crate::render::in_draw::MaterialBinding>,
	transparent: bool,
	decal: bool,
	write_depth: bool,
	glass: bool,
	finished: bool,
	decal_idx: u32,
	center: Vec3,
	file_mesh: bool,
) -> DrawItem {
	DrawItem {
		mesh: mesh.clone(),
		material: mat.clone(),
		indices: 0..3,
		runs: None,
		instance: 0,
		transparent,
		double_sided: false,
		casts_shadow: false,
		casts_light_shadow: false,
		shadow_cutout: false,
		center,
		file_mesh,
		bound: (center, 1.0),
		drawn_bounds: Bounds::new((center - Vec3::splat(0.5), center + Vec3::splat(0.5)), Affine3A::IDENTITY),
		line_handle: false,
		ball_outline: false,
		hollow: (center, 0.0),
		decal,
		forcefield: false,
		write_depth,
		cuts_highlight: false,
		glass,
		water: false,
		water_mirrors: false,
		water_reflects: false,
		with_glass: false,
		by_size: false,
		drawn_last: false,
		decal_order: (0, 0, decal_idx),
		highlight_only: false,
		on_top: None,
		finished,
		occludes: !transparent,
		simple_opaque: false,
	}
}

fn test_make_part(pos: Vec3, size: Vec3, material: u32, own_material: Option<u32>, decals: Vec<Decal>) -> Arc<Part> {
	Arc::new(Part {
		path: String::new(),
		class: "Part".into(),
		cframe: Affine3A::from_translation(pos),
		size,
		geometry: crate::scene::Geometry::Block,
		color: Vec3::ONE,
		material,
		own_material,
		material_variant: String::new(),
		transparency: 0.5,
		reflectance: 0.0,
		ripples: None,
		cast_shadow: false,
		shadow_only: false,
		double_sided: false,
		texture: None,
		vertex_color: Vec3::ONE,
		decals,
		surface_appearance: None,
		surfaces: [0; 6],
		skeleton: None,
		body_part: None,
		composite: None,
		in_character: false,
		blends_opaque: false,
		adorned: None,
		seed: 0,
		collision: None,
		referent: None,
	})
}

type TransRuns = (Vec<(f32, usize, bool)>, Vec<Range<usize>>);

fn build_transparent_and_ties(
	geom: &PreparedGeometry,
	camera: &Camera,
	coverage: bool,
	emitters: &[(usize, f32, f32)],
) -> TransRuns {
	let draws_len = geom.draws.len();
	let mut trans: Vec<(f32, usize, bool)> = Vec::new();
	for (idx, draw) in geom.draws.iter().enumerate() {
		if !draw.transparent || draw.finished || draw.decal || draw.glass || draw.with_glass {
			continue;
		}
		if coverage && draw.write_depth {
			continue;
		}
		let depth = camera.depth(draw.blend_point()) + 0.10;
		trans.push((depth, idx, false));
	}
	for &(em, _, depth) in emitters {
		trans.push((depth + 0.10, draws_len + em, true));
	}
	trans.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
	let alike = |a: &(f32, usize, bool), b: &(f32, usize, bool)| a.0 == b.0 && a.2 == b.2;
	let mut tied_runs: Vec<Range<usize>> = Vec::new();
	for idx in 1..trans.len() {
		if alike(&trans[idx - 1], &trans[idx]) {
			if let Some(last) = tied_runs.last_mut()
				&& last.end == idx
			{
				last.end = idx + 1;
			} else {
				tied_runs.push(idx - 1..idx + 1);
			}
		}
	}
	(trans, tied_runs)
}

#[allow(clippy::too_many_arguments)]
fn compare_ref_and_fast(
	scene: &Scene,
	geom: &PreparedGeometry,
	listed_avx2: &mut Listed,
	listed_scalar: &mut Listed,
	camera: &Camera,
	frustum: &Frustum,
	coverage: bool,
	emitters: &[(usize, f32, f32)],
	label: &str,
) -> (bool, bool) {
	let (mut trans_ref, tied_runs) = build_transparent_and_ties(geom, camera, coverage, emitters);
	if tied_runs.is_empty() {
		return (false, false);
	}
	let trans_before = trans_ref.clone();
	let mut trans_avx2 = trans_ref.clone();
	let mut trans_scalar = trans_ref.clone();
	let alike = |a: &(f32, usize, bool), b: &(f32, usize, bool)| a.0 == b.0 && a.2 == b.2;

	let ref_some = if let Some(places) = ref_places(scene, &geom.draws, &geom.draw_parts, camera, frustum, coverage, emitters.to_vec()) {
		for tied in trans_ref.chunk_by_mut(alike) {
			tied.sort_by_key(|&(_, id, _)| places[id]);
		}
		true
	} else {
		false
	};

	let draws_len = geom.draws.len();
	with_force_scalar(false, || {
		listed_avx2.apply_pending(scene, geom);
		listed_avx2.reorder_tied(
			scene,
			geom,
			camera,
			frustum,
			coverage,
			draws_len,
			emitters.iter().copied(),
			&mut trans_avx2,
			&tied_runs,
			|&(_, id, _)| Some(id),
		);
	});
	with_force_scalar(true, || {
		listed_scalar.apply_pending(scene, geom);
		listed_scalar.reorder_tied(
			scene,
			geom,
			camera,
			frustum,
			coverage,
			draws_len,
			emitters.iter().copied(),
			&mut trans_scalar,
			&tied_runs,
			|&(_, id, _)| Some(id),
		);
	});

	let bits_of = |v: &[(f32, usize, bool)]| -> Vec<(u32, usize, bool)> {
		v.iter().map(|&(d, id, is_p)| (d.to_bits(), id, is_p)).collect()
	};
	let ref_bits = bits_of(&trans_ref);
	assert_eq!(ref_bits, bits_of(&trans_avx2), "{label} (AVX2): fast path diverged from c682d2665!");
	assert_eq!(ref_bits, bits_of(&trans_scalar), "{label} (scalar): fast path diverged from c682d2665!");
	let changed = ref_bits != bits_of(&trans_before);
	(ref_some, changed)
}

fn make_plain_transparent(scene: &mut Scene, geom: &mut PreparedGeometry, part_ranges: &[(usize, usize)], p: usize, pos: Vec3, size: Vec3) -> PendingEdit {
	let pm = Arc::make_mut(&mut scene.parts[p]);
	pm.cframe = Affine3A::from_translation(pos);
	pm.size = size;
	pm.material = SMOOTH_PLASTIC;
	pm.own_material = None;
	let (fd, dc) = part_ranges[p];
	for off in 0..dc {
		let d = &mut geom.draws[fd + off];
		d.transparent = true;
		d.write_depth = false;
		d.glass = false;
		d.finished = false;
		d.center = pos;
		d.drawn_bounds = Bounds::new((pos - Vec3::splat(0.5), pos + Vec3::splat(0.5)), Affine3A::IDENTITY);
	}
	PendingEdit { part: p as u32, first_draw: fd as u32, draw_count: dc as u32, full: true }
}

fn move_part(scene: &mut Scene, geom: &mut PreparedGeometry, part_ranges: &[(usize, usize)], p: usize, cframe: Affine3A, offset: Vec3) -> PendingEdit {
	Arc::make_mut(&mut scene.parts[p]).cframe = cframe;
	let pos = Vec3::from(cframe.translation);
	let (fd, dc) = part_ranges[p];
	for off in 0..dc {
		let d = &mut geom.draws[fd + off];
		let c = pos + offset;
		d.center = c;
		d.drawn_bounds = Bounds::new((c - Vec3::splat(0.5), c + Vec3::splat(0.5)), Affine3A::IDENTITY);
	}
	PendingEdit { part: p as u32, first_draw: fd as u32, draw_count: dc as u32, full: false }
}

/// Finding 1: a cell flushed in pass 0 (lost inner box) first appears in pass 1 and overlaps a cell still out of date.
#[test]
fn finding_1_overlapping_dirty_cells_across_multi_pass_flush() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();

	let specs = [
		// Cell Y (0,0,1), x = 1: a (low 130), b (low 140), c (low 200, center z 201)
		(Vec3::new(1.0, 32.0, 131.0), Vec3::new(4.0, 4.0, 2.0)),
		(Vec3::new(1.0, 32.0, 141.0), Vec3::new(4.0, 4.0, 2.0)),
		(Vec3::new(1.0, 32.0, 201.0), Vec3::new(4.0, 4.0, 2.0)),
		// Cell X (-1,0,1), x = -1: p (low 150), q (low 160), r (low 170, 62 deep, center z 201)
		(Vec3::new(-1.0, 32.0, 151.0), Vec3::new(4.0, 4.0, 2.0)),
		(Vec3::new(-1.0, 32.0, 161.0), Vec3::new(4.0, 4.0, 2.0)),
		(Vec3::new(-1.0, 32.0, 201.0), Vec3::new(4.0, 4.0, 62.0)),
	];
	for (p, &(pos, size)) in specs.iter().enumerate() {
		scene.parts.push(test_make_part(pos, size, SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let camera = CameraSpec::LookAt { eye: [0.0, 32.0, -100.0], target: [0.0, 32.0, 0.0], fov: 50.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);

	let (ref_some, _) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding1 frame 0");
	assert!(ref_some);

	// Frame A: a moves to low 195 (center 196), p moves to low 180 (center 181).
	let edits_a = [
		move_part(&mut scene, &mut geom, &part_ranges, 0, Affine3A::from_translation(Vec3::new(1.0, 32.0, 196.0)), Vec3::ZERO),
		move_part(&mut scene, &mut geom, &part_ranges, 3, Affine3A::from_translation(Vec3::new(-1.0, 32.0, 181.0)), Vec3::ZERO),
	];
	listed_avx2.record_live_edits(edits_a.into_iter(), scene.parts.len());
	listed_scalar.record_live_edits(edits_a.into_iter(), scene.parts.len());
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding1 frame A");

	// Frame B: b moves to low 190 (center 191), q leaves cell X to z = 301 (cell (-1,0,2)).
	let edits_b = [
		move_part(&mut scene, &mut geom, &part_ranges, 1, Affine3A::from_translation(Vec3::new(1.0, 32.0, 191.0)), Vec3::ZERO),
		move_part(&mut scene, &mut geom, &part_ranges, 4, Affine3A::from_translation(Vec3::new(-1.0, 32.0, 301.0)), Vec3::ZERO),
	];
	listed_avx2.record_live_edits(edits_b.into_iter(), scene.parts.len());
	listed_scalar.record_live_edits(edits_b.into_iter(), scene.parts.len());
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding1 frame B");

	// Frame C (still): cached order must stay right.
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding1 frame C");
}

/// Finding 2: a ForceField part with >255 draws that changes material or leaves its cell must not leave the cell unknown.
#[test]
fn finding_2_more_than_255_unrecorded_draws_on_one_part() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();

	for p in 0..36usize {
		let pos = Vec3::new((p % 2) as f32 * 2.0, 2.0, 40.0 + (p / 2) as f32 * 1.5);
		scene.parts.push(test_make_part(pos, Vec3::ONE, SMOOTH_PLASTIC, None, Vec::new()));
		let fd = draws.len();
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((fd, 1));
	}
	let unk_part = 36usize;
	let unk_pos = Vec3::new(4.0, 2.0, 50.0);
	let decals: Vec<Decal> = (0..259)
		.map(|i| Decal {
			face: (i % 6) as u32,
			texture: String::new(),
			color: Vec3::ONE,
			transparency: 0.5,
			z_index: 0,
			tiling: None,
			uv_offset: [0.0; 2],
			uv_scale: [1.0; 2],
			surface: Default::default(),
		})
		.collect();
	scene.parts.push(test_make_part(unk_pos, Vec3::ONE, crate::cost::FORCEFIELD, None, decals));
	let fd = draws.len();
	draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, unk_pos, false));
	draw_parts.push(unk_part as u32);
	for i in 0..259u32 {
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, true, false, false, false, i, unk_pos, false));
		draw_parts.push(unk_part as u32);
	}
	part_ranges.push((fd, 260));

	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let camera = CameraSpec::LookAt { eye: [2.0, 2.0, -30.0], target: [2.0, 2.0, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));

	// Case A: ForceField -> SmoothPlastic (full edit).
	{
		let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
		let mut listed_scalar = Listed::new_for(&scene, &geom, true);
		let (ref_some, _) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding2A step 0");
		assert!(!ref_some);

		Arc::make_mut(&mut scene.parts[unk_part]).material = SMOOTH_PLASTIC;
		let edit = PendingEdit { part: unk_part as u32, first_draw: fd as u32, draw_count: 260, full: true };
		listed_avx2.record_live_edits(std::iter::once(edit), scene.parts.len());
		listed_scalar.record_live_edits(std::iter::once(edit), scene.parts.len());
		let (ref_some, changed) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding2A step 1");
		assert!(ref_some && changed);
	}

	// Case B: ForceField moves out of cell (0,0,0) behind the camera (move edit).
	Arc::make_mut(&mut scene.parts[unk_part]).material = crate::cost::FORCEFIELD;
	{
		let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
		let mut listed_scalar = Listed::new_for(&scene, &geom, true);
		let edit = move_part(&mut scene, &mut geom, &part_ranges, unk_part, Affine3A::from_translation(Vec3::new(4.0, 2.0, -500.0)), Vec3::ZERO);
		listed_avx2.record_live_edits(std::iter::once(edit), scene.parts.len());
		listed_scalar.record_live_edits(std::iter::once(edit), scene.parts.len());
		let (ref_some, changed) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding2B step 1");
		assert!(ref_some && changed);
	}
}

/// Finding 3: `strictly_outside_box` at y = 1,000,000 must not reject a dirty cell that `Bounds::new` + `intersects` accepts.
#[test]
fn finding_3_strictly_outside_box_at_1e6_coordinates() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let y = 1_000_000.0f32;
	let camera = CameraSpec::LookAt { eye: [0.0, y, -50.0], target: [0.0, y, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
	let half_w = 30.0f32.to_radians().tan() * 150.0 * (640.0 / 400.0);

	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();

	for p in 0..32usize {
		let pos = Vec3::new((p % 2) as f32 * 2.0, y, 50.0 + (p / 2) as f32 * 1.0);
		scene.parts.push(test_make_part(pos, Vec3::ONE, SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let edge_xs = [half_w + 0.8, half_w + 1.0, half_w + 1.2];
	for (k, &x) in edge_xs.iter().enumerate() {
		let p = 32 + k;
		let pos = Vec3::new(x, y, 100.0);
		scene.parts.push(test_make_part(pos, Vec3::splat(0.2), SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}

	let dirty_low = Vec3::new(half_w + 0.9, y - 0.1, 99.9);
	let dirty_high = Vec3::new(half_w + 1.3, y + 0.1, 100.1);
	assert!(frustum.intersects(Bounds::new((dirty_low, dirty_high), Affine3A::IDENTITY)));
	assert!(!frustum.strictly_outside_box(dirty_low, dirty_high));

	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);

	let (ref_some, changed) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding3 frame 0");
	assert!(ref_some && changed);

	let e1 = move_part(&mut scene, &mut geom, &part_ranges, 32, Affine3A::from_translation(Vec3::new(half_w + 1.1, y, 100.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e1), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e1), scene.parts.len());
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding3 frame 1");

	let e2 = move_part(&mut scene, &mut geom, &part_ranges, 33, Affine3A::from_translation(Vec3::new(half_w + 1.15, y, 100.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e2), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e2), scene.parts.len());
	let (ref_some, changed) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding3 frame 2");
	assert!(ref_some && changed);
}

/// Finding 4: moving a part within its old cell's AABB to a tiny negative subnormal (`-1e-44`, where `x / 128` rounds to `-0.0` -> cell 0).
#[test]
fn finding_4_tiny_negative_coordinate_subnormal_cell() {
	assert_eq!(((-1e-44f32) / CLUSTER_CELL.x).floor() as i32, 0);
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();

	// Part 2 spans x = [-6..+4] inside cell (-1, 0, 0) so moving Part 0 to x = -1e-44 stays strictly inside cell (-1, 0, 0)'s AABB!
	let specs = [
		(Vec3::new(-5.0, 2.0, 50.0), Vec3::ONE),
		(Vec3::new(20.0, 2.0, 50.0), Vec3::ONE),
		(Vec3::new(-1.0, 2.0, 60.0), Vec3::new(10.0, 1.0, 25.0)),
	];
	for (p, &(pos, size)) in specs.iter().enumerate() {
		scene.parts.push(test_make_part(pos, size, SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let camera = CameraSpec::LookAt { eye: [20.0, 2.0, -50.0], target: [20.0, 2.0, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);

	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding4 frame 0");

	let edit = move_part(&mut scene, &mut geom, &part_ranges, 0, Affine3A::from_translation(Vec3::new(-1e-44f32, 2.0, 50.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(edit), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(edit), scene.parts.len());
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "finding4 frame 1");
}

/// Follow-ups 6–10: non-quadratic `record_live_edits`, linear mass cell crossings, bounded cell reuse for flying parts,
/// seeded hash against 2^24-stride coordinates, and fast lookup for many tied emitters.
#[test]
fn follow_ups_6_to_10_bounded_time_and_memory_with_exact_order() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let n = 400usize;
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();
	for p in 0..n {
		let pos = Vec3::new((p % 4) as f32, 2.0, 40.0 + (p / 4) as f32 * 0.5);
		scene.parts.push(test_make_part(pos, Vec3::ONE, SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let camera = CameraSpec::LookAt { eye: [0.0, 2.0, -50.0], target: [0.0, 2.0, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);

	// Follow-up 6: 1 full edit + 15 frames of all parts moving without `apply_pending` must not degrade to O(N^2).
	listed_avx2.record_live_edits(std::iter::once(PendingEdit { part: 0, first_draw: 0, draw_count: 1, full: true }), n);
	listed_scalar.record_live_edits(std::iter::once(PendingEdit { part: 0, first_draw: 0, draw_count: 1, full: true }), n);
	for _ in 0..15 {
		let batch = (1..n).map(|p| PendingEdit { part: p as u32, first_draw: p as u32, draw_count: 1, full: false });
		listed_avx2.record_live_edits(batch.clone(), n);
		listed_scalar.record_live_edits(batch, n);
	}
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "followup6");

	// Follow-up 7: half the parts leave cell (0,0,0) in one batch (exercises mark-and-compact without O(N^2)).
	let mut edits = Vec::new();
	for p in (2..180).step_by(2) {
		edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, Affine3A::from_translation(Vec3::new(150.0, 2.0, 40.0 + (p / 4) as f32 * 0.5)), Vec3::ZERO));
	}
	listed_avx2.record_live_edits(edits.iter().copied(), n);
	listed_scalar.record_live_edits(edits.iter().copied(), n);
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "followup7");

	// Follow-up 8: one part flies through 1,500 distinct cells; dead cells are freed and reused (`cells.len()` stays tiny!).
	for step in 0..1_500usize {
		let x = (step as f32 + 5.0) * 128.0;
		let e = move_part(&mut scene, &mut geom, &part_ranges, n - 1, Affine3A::from_translation(Vec3::new(x, 2.0, 60.0)), Vec3::ZERO);
		listed_avx2.record_live_edits(std::iter::once(e), n);
		listed_scalar.record_live_edits(std::iter::once(e), n);
		listed_avx2.apply_pending(&scene, &geom);
		listed_scalar.apply_pending(&scene, &geom);
	}
	assert!(listed_avx2.cells.len() <= 32, "empty cells leaked: cells.len()={}", listed_avx2.cells.len());
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "followup8");

	// Follow-up 10: 300 tied emitters verified against c682d2665.
	let emitters: Vec<(usize, f32, f32)> = (0..300).map(|em| (em, 10.0 + (em % 17) as f32, 80.0 + (em % 5) as f32)).collect();
	compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &emitters, "followup10");
}

/// Regression tests for second-review findings F1 (tail compaction when `first_removed` lies inside the
/// unsorted tail), F2 (shared scan for >2 `first_dirty`-only cells including >1024 cells), and F3 (shrinking
/// cell storage below 1/4 capacity and guarding `sort_things_with` against oversized scratch swaps).
#[test]
fn review_2b_f1_f2_f3_regressions() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();

	// F1: three `apply_pending` calls with no `reorder_tied` between:
	// P (part 0) enters cell (0,0,0) out of order, Q (part 1) enters, then Q leaves.
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();
	let n = 42usize;
	for p in 0..n {
		let pos = if p < 2 {
			// Start P and Q in cell (2, 0, 0).
			Vec3::new(300.0 + p as f32 * 2.0, 2.0, 50.0)
		} else if p == 10 || p == 11 {
			Vec3::new(10.0, 2.0, 50.0)
		} else {
			Vec3::new(10.0 + (p % 7) as f32 * 2.0, 2.0, 30.0 + (p as f32) * 1.5)
		};
		scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);
	let camera = CameraSpec::LookAt { eye: [10.0, 2.0, -50.0], target: [10.0, 2.0, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
	// Call 1: P (part 0) enters cell (0,0,0) at the tied depth (out of order relative to parts 2..42).
	let e1 = move_part(&mut scene, &mut geom, &part_ranges, 0, Affine3A::from_translation(Vec3::new(10.0, 2.0, 50.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e1), n);
	listed_scalar.record_live_edits(std::iter::once(e1), n);
	listed_avx2.apply_pending(&scene, &geom);
	listed_scalar.apply_pending(&scene, &geom);
	// Call 2: Q (part 1) enters cell (0,0,0).
	let e2 = move_part(&mut scene, &mut geom, &part_ranges, 1, Affine3A::from_translation(Vec3::new(12.0, 2.0, 52.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e2), n);
	listed_scalar.record_live_edits(std::iter::once(e2), n);
	listed_avx2.apply_pending(&scene, &geom);
	listed_scalar.apply_pending(&scene, &geom);
	// Call 3: Q (part 1) leaves cell (0,0,0) -> `first_removed` is inside the unsorted tail after P.
	let e3 = move_part(&mut scene, &mut geom, &part_ranges, 1, Affine3A::from_translation(Vec3::new(302.0, 2.0, 50.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e3), n);
	listed_scalar.record_live_edits(std::iter::once(e3), n);
	listed_avx2.apply_pending(&scene, &geom);
	listed_scalar.apply_pending(&scene, &geom);
	let cid0 = listed_avx2.part_cell.get(0) as usize;
	assert!(listed_avx2.cells[cid0].things_dirty, "F1: P is still out of order at tail after Q left");
	assert_eq!(listed_avx2.cells[cid0].unsorted_tail, 1);
	let (ref_some, _) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "F1 three-call tail");
	assert!(ref_some);

	// F2: >1024 cells each losing their first part are resolved in one shared pass (exercises heap bitset too).
	let n_cells = 1_200usize;
	let mut f2_scene = Scene { live: true, ..Default::default() };
	let mut f2_draws = Vec::with_capacity(n_cells * 2);
	let mut f2_draw_parts = Vec::with_capacity(n_cells * 2);
	let mut f2_ranges = Vec::with_capacity(n_cells * 2);
	for c in 0..n_cells {
		for k in 0..2usize {
			let p = c * 2 + k;
			let pos = Vec3::new((c as f32) * 128.0 + 10.0 + k as f32 * 2.0, 2.0, 20.0);
			f2_scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
			f2_draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
			f2_draw_parts.push(p as u32);
			f2_ranges.push((p, 1));
		}
	}
	let mut f2_geom = test_dummy_geom(&gpu, f2_draws, f2_draw_parts);
	let mut f2_listed = Listed::new_for(&f2_scene, &f2_geom, true);
	let mut cids_to_flush = Vec::with_capacity(n_cells);
	let mut f2_edits = Vec::with_capacity(n_cells);
	for c in 0..n_cells {
		let first_p = c * 2;
		cids_to_flush.push(f2_listed.part_cell.get(first_p));
		// Move the first part of cell `c` far away (only half the parts move, under `structural_limit`? Use 500 cells!).
		if c < 500 {
			f2_edits.push(move_part(&mut f2_scene, &mut f2_geom, &f2_ranges, first_p, Affine3A::from_translation(Vec3::new(-5000.0, 2.0, 20.0)), Vec3::ZERO));
		}
	}
	f2_listed.record_live_edits(f2_edits.into_iter(), f2_scene.parts.len());
	f2_listed.apply_pending(&f2_scene, &f2_geom);
	// Clear `box_dirty` on all 500 cells and mark remaining cells `first_dirty` to directly hammer the shared `first_dirty`-only path over 1,200 cells.
	for &cid in &cids_to_flush {
		let cell = &mut f2_listed.cells[cid as usize];
		cell.faces.box_dirty = false;
		cell.first_dirty = true;
	}
	let part_ext = &mut f2_listed.part_ext;
	flush_cells(&mut f2_listed.cells, &f2_listed.part_cell, &f2_scene, &cids_to_flush, |p| set_ext_bit(part_ext, p as usize));
	for (c, &cid) in cids_to_flush.iter().enumerate() {
		let cell = &f2_listed.cells[cid as usize];
		assert!(!cell.first_dirty, "F2: cell {c} remained first_dirty");
		let expected = if c < 500 { (c * 2 + 1) as u32 } else { (c * 2) as u32 };
		assert_eq!(cell.first, expected, "F2: cell {c} wrong first part");
	}

	// F3: bulk movers enter then leave an anchored cell -> storage shrinks back down;
	// sorting a tiny cell after a large cell must not hand it the large scratch buffer.
	let f3_n = 700usize;
	let mut f3_scene = Scene { live: true, ..Default::default() };
	let mut f3_draws = Vec::with_capacity(f3_n);
	let mut f3_draw_parts = Vec::with_capacity(f3_n);
	let mut f3_ranges = Vec::with_capacity(f3_n);
	for p in 0..f3_n {
		let pos = if p == 0 {
			Vec3::new(10.0, 2.0, 40.0)
		} else if p == 1 || p == 2 {
			Vec3::new(-200.0, 2.0, 40.0)
		} else {
			Vec3::new(200.0 + (p % 10) as f32, 2.0, 40.0 + (p / 10) as f32)
		};
		f3_scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
		f3_draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		f3_draw_parts.push(p as u32);
		f3_ranges.push((p, 1));
	}
	let mut f3_geom = test_dummy_geom(&gpu, f3_draws, f3_draw_parts);
	let mut f3_listed = Listed::new_for(&f3_scene, &f3_geom, true);
	let anchor_cid = f3_listed.part_cell.get(0) as usize;
	// Move 300 parts into cell 0 (under structural_limit = 366 so incremental path runs).
	let into_edits: Vec<_> = (10..310)
		.map(|p| move_part(&mut f3_scene, &mut f3_geom, &f3_ranges, p, Affine3A::from_translation(Vec3::new(12.0, 2.0, 40.0 + (p as f32) * 0.1)), Vec3::ZERO))
		.collect();
	f3_listed.record_live_edits(into_edits.into_iter(), f3_n);
	f3_listed.apply_pending(&f3_scene, &f3_geom);
	// Force full sort on cell 0 (grows `sort_scratch` to >= 300 items).
	let mut scratch = SortScratch::default();
	f3_listed.cells[anchor_cid].sort_things_with(&f3_geom.draws, &f3_geom.draw_parts, Some(&mut f3_listed.part_thing), &mut scratch);
	assert!(f3_listed.cells[anchor_cid].draw_flags.capacity() >= 300);
	// Now sort the tiny 2-item cell (parts 1 & 2) using the same `scratch`: it must NOT inherit the 300-item capacity.
	let tiny_cid = f3_listed.part_cell.get(1) as usize;
	f3_listed.cells[tiny_cid].sort_things_with(&f3_geom.draws, &f3_geom.draw_parts, Some(&mut f3_listed.part_thing), &mut scratch);
	assert!(
		f3_listed.cells[tiny_cid].draw_flags.capacity() <= 128 && f3_listed.cells[tiny_cid].chunks.capacity() <= 16,
		"F3: tiny cell inherited oversized scratch buffer: df_cap={}, ch_cap={}",
		f3_listed.cells[tiny_cid].draw_flags.capacity(),
		f3_listed.cells[tiny_cid].chunks.capacity()
	);
	// Move all 300 parts back out of cell 0, leaving only anchor part 0 -> `compact` shrinks cell 0's capacity!
	let out_edits: Vec<_> = (10..310)
		.map(|p| move_part(&mut f3_scene, &mut f3_geom, &f3_ranges, p, Affine3A::from_translation(Vec3::new(200.0, 2.0, 40.0)), Vec3::ZERO))
		.collect();
	f3_listed.record_live_edits(out_edits.into_iter(), f3_n);
	f3_listed.apply_pending(&f3_scene, &f3_geom);
	assert_eq!(f3_listed.cells[anchor_cid].len, 1);
	assert!(
		f3_listed.cells[anchor_cid].draw_flags.capacity() <= 128 && f3_listed.cells[anchor_cid].chunks.capacity() <= 16,
		"F3: emptied cell did not shrink: df_cap={}, ch_cap={}",
		f3_listed.cells[anchor_cid].draw_flags.capacity(),
		f3_listed.cells[anchor_cid].chunks.capacity()
	);
}

/// Verifies `drawn_last` (`94c511d47`) and `blends_opaque` (`6a2245c5e`) parts match the full reference sort
/// both when their cell is in view (keeping made order) and when they move out of view (resuming tie turns).
#[test]
fn drawn_last_and_blends_opaque_match_full_sort_in_and_out_of_view() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();
	// 40 tied see-through parts (20 pairs) in cell (0,0,0), plus 2 probe parts starting behind the camera.
	for p in 0..42usize {
		let pos = if p < 40 {
			let pair = p / 2;
			Vec3::new((pair % 5) as f32 * 4.0 - 8.0, 2.0, 40.0 + (pair / 5) as f32 * 4.0)
		} else {
			Vec3::new(0.0, 2.0, -400.0)
		};
		scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	// Part 40: character see-through part (`drawn_last` + `in_character`).
	Arc::make_mut(&mut scene.parts[40]).in_character = true;
	draws[40].drawn_last = true;
	// Part 41: untextured ForceField FileMesh (`blends_opaque` at Transparency 0).
	{
		let p = Arc::make_mut(&mut scene.parts[41]);
		p.blends_opaque = true;
		p.own_material = Some(crate::cost::FORCEFIELD);
		p.transparency = 0.0;
	}

	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);
	let camera = CameraSpec::LookAt { eye: [0.0, 2.0, -50.0], target: [0.0, 2.0, 50.0], fov: 60.0 }.place(None, 640, 400);
	let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));

	// Both probe parts behind camera: tie order turns identically to full sort.
	let (s0, changed0) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "probes out of view");
	assert!(s0 && changed0, "40 visible tied parts should turn pairs when probes are out of view");

	// Move `drawn_last` part 40 into view: cell is unknown -> keeps made order (matches `ref_places == None`).
	let e_in = move_part(&mut scene, &mut geom, &part_ranges, 40, Affine3A::from_translation(Vec3::new(0.0, 2.0, 44.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e_in), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e_in), scene.parts.len());
	let (s1, changed1) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "drawn_last in view");
	assert!(!s1 && !changed1, "drawn_last in view must leave made order untouched");

	// Move `drawn_last` part 40 back out of view: tie turns resume identically to full sort.
	let e_out = move_part(&mut scene, &mut geom, &part_ranges, 40, Affine3A::from_translation(Vec3::new(0.0, 2.0, -400.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e_out), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e_out), scene.parts.len());
	let (s2, changed2) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "drawn_last out of view");
	assert!(s2 && changed2);

	// Move `blends_opaque` part 41 into view: cell is unknown -> keeps made order.
	let e_bo_in = move_part(&mut scene, &mut geom, &part_ranges, 41, Affine3A::from_translation(Vec3::new(0.0, 2.0, 44.0)), Vec3::ZERO);
	listed_avx2.record_live_edits(std::iter::once(e_bo_in), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e_bo_in), scene.parts.len());
	let (s3, changed3) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "blends_opaque in view");
	assert!(!s3 && !changed3, "blends_opaque in view must leave made order untouched");

	// Toggle `blends_opaque` off via full edit while still in view: tie turns resume.
	{
		let p = Arc::make_mut(&mut scene.parts[41]);
		p.blends_opaque = false;
		p.own_material = None;
		p.transparency = 0.5;
	}
	let e_bo_off = PendingEdit { part: 41, first_draw: 41, draw_count: 1, full: true };
	listed_avx2.record_live_edits(std::iter::once(e_bo_off), scene.parts.len());
	listed_scalar.record_live_edits(std::iter::once(e_bo_off), scene.parts.len());
	let (s4, changed4) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &camera, &frustum, true, &[], "blends_opaque cleared");
	assert!(s4 && changed4);
}

/// 10,000-step randomized differential test holding BOTH AVX2 and forced-scalar incremental `Listed` +
/// `reorder_tied` paths to `c682d2665`'s exact reference function across moves, cell crossings, overlapping
/// dirty boxes, >255-draw ForceField edits, 1e6+ coordinates, tiny negative subnormals, rotated and skinned
/// parts, FileMesh offsets, multi-draw decals, emitters, `record_live_edits`/`apply_pending` rebuilds,
/// two cameras per frame, NaNs, ±0.0, and turning cameras.
#[test]
fn fast_path_matches_c682d2665_across_10000_random_live_steps() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();

	let mut rng = Rng(0x2026_1227_9500_F00D);
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws: Vec<DrawItem> = Vec::new();
	let mut draw_parts: Vec<u32> = Vec::new();
	let mut part_ranges: Vec<(usize, usize)> = Vec::new();
	let mut part_offsets: Vec<Vec3> = Vec::new();

	let initial_parts = 220usize;
	// Reserve part 0 for rare Unknown (>255 draws) toggles so >=9,000 steps compare real Some(places) orders.
	let unk_part = 0usize;
	let reserved_plain = |p: usize| matches!(p, 2 | 3 | 4 | 10..=15 | 40..=42 | 50 | 51);
	let mut eye = Vec3::new(0.0, 20.0, -260.0);
	let mut target = Vec3::new(0.0, 10.0, 20.0);
	for p in 0..initial_parts {
		let pos = if p == 50 || p == 51 {
			target + Vec3::new(0.0, 0.0, 20.0)
		} else {
			Vec3::new(rng.f32(-180.0, 180.0), rng.f32(-30.0, 60.0), rng.f32(-100.0, 180.0))
		};
		let size = Vec3::new(rng.f32(1.0, 6.0), rng.f32(1.0, 6.0), rng.f32(1.0, 6.0));
		let plain = reserved_plain(p);
		let decal_count = if p == unk_part {
			258
		} else if !plain && p.is_multiple_of(11) {
			1
		} else {
			0
		};
		let decals: Vec<Decal> = (0..decal_count)
			.map(|i| Decal {
				face: ((p + i) % 6) as u32,
				texture: String::new(),
				color: Vec3::ONE,
				transparency: 0.0,
				z_index: 0,
				tiling: None,
				uv_offset: [0.0; 2],
				uv_scale: [1.0; 2],
				surface: Default::default(),
			})
			.collect();
		let mut part = test_make_part(pos, size, SMOOTH_PLASTIC, None, decals);
		if p > 0 && !plain && p.is_multiple_of(9) {
			Arc::make_mut(&mut part).cframe = Affine3A::from_rotation_translation(
				glam::Quat::from_euler(glam::EulerRot::YXZ, rng.f32(-3.0, 3.0), rng.f32(-1.0, 1.0), rng.f32(-1.0, 1.0)),
				pos,
			);
		}
		let skinned = p > 0 && !plain && p.is_multiple_of(17);
		if skinned {
			Arc::make_mut(&mut part).skeleton = Some(Arc::new(crate::scene::Skeleton::default()));
		}
		scene.parts.push(part);

		let fd = draws.len();
		let trans = p == unk_part || plain || p % 10 < 8;
		let wd = p != unk_part && !plain && trans && p.is_multiple_of(13);
		let fm = p != unk_part && !plain && trans && !skinned && p.is_multiple_of(15);
		let offset = if fm {
			Vec3::new(3.0, 0.0, -2.0)
		} else if skinned {
			Vec3::new(0.0, 2.5, 1.25)
		} else {
			Vec3::ZERO
		};
		let draw_center = pos + offset;
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, trans, false, wd, false, false, 0, draw_center, fm));
		draw_parts.push(p as u32);
		for d_i in 0..decal_count {
			draws.push(test_make_draw(&dummy_mesh, &dummy_mat, trans, true, false, false, false, d_i as u32, draw_center, fm));
			draw_parts.push(p as u32);
		}
		part_ranges.push((fd, draws.len() - fd));
		part_offsets.push(offset);
	}

	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);
	let mut unk_active = false;
	let mut real_tied_steps = 0usize;
	let mut order_changed_steps = 0usize;

	for step in 0..10_000usize {
		let mut edits: Vec<PendingEdit> = Vec::new();
		let mut layout_changed = false;
		let mut second_camera = false;

		if unk_active {
			let p_mut = Arc::make_mut(&mut scene.parts[unk_part]);
			p_mut.material = SMOOTH_PLASTIC;
			p_mut.own_material = None;
			p_mut.in_character = false;
			p_mut.blends_opaque = false;
			p_mut.transparency = 0.5;
			let (fd, dc) = part_ranges[unk_part];
			for off in 0..dc {
				geom.draws[fd + off].transparent = true;
				geom.draws[fd + off].glass = false;
				geom.draws[fd + off].drawn_last = false;
				geom.draws[fd + off].finished = false;
			}
			edits.push(PendingEdit { part: unk_part as u32, first_draw: fd as u32, draw_count: dc as u32, full: true });
			unk_active = false;
		}

		let action = rng.next() % 25;
		if step % 200 == 50 {
			// Finding 2 + 94c511d47 + 6a2245c5e: 259-draw part toggles ForceField, blends_opaque, Glass+Decal, and drawn_last.
			let p_mut = Arc::make_mut(&mut scene.parts[unk_part]);
			let mut drawn_last = false;
			match (step / 200) % 5 {
				0 => {
					p_mut.material = crate::cost::FORCEFIELD;
					p_mut.own_material = None;
				}
				1 => {
					p_mut.material = SMOOTH_PLASTIC;
					p_mut.own_material = Some(crate::cost::FORCEFIELD);
					p_mut.blends_opaque = true;
					p_mut.transparency = 0.0;
				}
				2 => {
					p_mut.material = GLASS;
					p_mut.own_material = None;
				}
				3 => {
					p_mut.material = SMOOTH_PLASTIC;
					p_mut.own_material = None;
					p_mut.in_character = true;
					drawn_last = true;
				}
				_ => {
					p_mut.material = SMOOTH_PLASTIC;
					p_mut.own_material = None;
					p_mut.blends_opaque = true;
					p_mut.transparency = 0.0;
				}
			}
			let (fd, dc) = part_ranges[unk_part];
			for off in 0..dc {
				geom.draws[fd + off].transparent = true;
				geom.draws[fd + off].glass = !geom.draws[fd + off].decal && p_mut.material == GLASS;
				geom.draws[fd + off].drawn_last = drawn_last;
				geom.draws[fd + off].finished = false;
			}
			edits.push(PendingEdit { part: unk_part as u32, first_draw: fd as u32, draw_count: dc as u32, full: true });
			unk_active = true;
		} else if step % 500 == 120 {
			// Trigger `record_live_edits` full_limit -> internal `apply_pending` rebuild.
			let n = scene.parts.len();
			let batch = n / 2 + 24;
			for (p, &(fd, dc)) in part_ranges.iter().enumerate().take(batch.min(n)).skip(1) {
				Arc::make_mut(&mut scene.parts[p]).size = Vec3::splat(rng.f32(1.0, 5.0));
				edits.push(PendingEdit { part: p as u32, first_draw: fd as u32, draw_count: dc as u32, full: true });
			}
		} else if step % 400 == 220 {
			// Finding 4: move part 2 within cell (-1,0,0)'s AABB to tiny negative subnormal -1e-44.
			eye = Vec3::new(20.0, 10.0, -240.0);
			target = Vec3::new(20.0, 10.0, 40.0);
			edits.push(make_plain_transparent(&mut scene, &mut geom, &part_ranges, 2, Vec3::new(-5.0, 10.0, 40.0), Vec3::ONE));
			edits.push(make_plain_transparent(&mut scene, &mut geom, &part_ranges, 3, Vec3::new(15.0, 10.0, 40.0), Vec3::ONE));
			edits.push(make_plain_transparent(&mut scene, &mut geom, &part_ranges, 4, Vec3::new(-1.0, 10.0, 40.0), Vec3::new(10.0, 2.0, 2.0)));
			listed_avx2.record_live_edits(edits.iter().copied(), scene.parts.len());
			listed_scalar.record_live_edits(edits.iter().copied(), scene.parts.len());
			listed_avx2.apply_pending(&scene, &geom);
			listed_scalar.apply_pending(&scene, &geom);
			edits.clear();
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 2, Affine3A::from_translation(Vec3::new(-1e-44f32, 10.0, 40.0)), Vec3::ZERO));
		} else if step % 400 == 260 {
			// Finding 3: shift camera & edge cell to y = 1_000_000.
			let y_hi = 1_000_000.0f32;
			eye = Vec3::new(0.0, y_hi, -260.0);
			target = Vec3::new(0.0, y_hi, 20.0);
			for (p, &offset) in part_offsets.iter().enumerate().take(40).skip(1) {
				let pos = Vec3::new((p % 2) as f32 * 3.0, y_hi, 20.0 + (p / 2) as f32 * 2.0);
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, Affine3A::from_translation(pos), offset));
			}
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 50, Affine3A::from_translation(Vec3::new(0.0, y_hi, 40.0)), Vec3::ZERO));
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 51, Affine3A::from_translation(Vec3::new(2.0, y_hi, 40.0)), Vec3::ZERO));
			let half_w = 27.5f32.to_radians().tan() * 320.0 * (640.0 / 400.0);
			for (k, dx) in [0.6f32, 0.9, 1.2].into_iter().enumerate() {
				let p = 40 + k;
				edits.push(make_plain_transparent(&mut scene, &mut geom, &part_ranges, p, Vec3::new(half_w + dx, y_hi, 60.0), Vec3::splat(0.2)));
			}
		} else if step % 400 == 261 {
			let y_hi = 1_000_000.0f32;
			let half_w = 27.5f32.to_radians().tan() * 320.0 * (640.0 / 400.0);
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 40, Affine3A::from_translation(Vec3::new(half_w + 1.0, y_hi, 60.0)), Vec3::ZERO));
		} else if step % 400 == 262 {
			let y_hi = 1_000_000.0f32;
			let half_w = 27.5f32.to_radians().tan() * 320.0 * (640.0 / 400.0);
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 41, Affine3A::from_translation(Vec3::new(half_w + 1.1, y_hi, 60.0)), Vec3::ZERO));
		} else if step % 400 == 263 {
			eye = Vec3::new(0.0, 20.0, -260.0);
			target = Vec3::new(0.0, 10.0, 20.0);
			for (p, &offset) in part_offsets.iter().enumerate().take(43).skip(1) {
				let pos = Vec3::new(rng.f32(-120.0, 120.0), rng.f32(-20.0, 50.0), rng.f32(-40.0, 140.0));
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, Affine3A::from_translation(pos), offset));
			}
			let p_base = target + Vec3::new(0.0, 0.0, 20.0);
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 50, Affine3A::from_translation(p_base), Vec3::ZERO));
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 51, Affine3A::from_translation(p_base), Vec3::ZERO));
		} else if step % 400 == 300 || step % 400 == 301 {
			// Finding 1: overlapping dirty cells across two consecutive frames.
			if step % 400 == 300 {
				eye = Vec3::new(0.0, 32.0, -100.0);
				target = Vec3::new(0.0, 32.0, 0.0);
				let setup = [
					(10, Vec3::new(1.0, 32.0, 131.0), Vec3::new(4.0, 4.0, 2.0)),
					(11, Vec3::new(1.0, 32.0, 141.0), Vec3::new(4.0, 4.0, 2.0)),
					(12, Vec3::new(1.0, 32.0, 201.0), Vec3::new(4.0, 4.0, 2.0)),
					(13, Vec3::new(-1.0, 32.0, 151.0), Vec3::new(4.0, 4.0, 2.0)),
					(14, Vec3::new(-1.0, 32.0, 161.0), Vec3::new(4.0, 4.0, 2.0)),
					(15, Vec3::new(-1.0, 32.0, 201.0), Vec3::new(4.0, 4.0, 62.0)),
				];
				for (p, pos, size) in setup {
					edits.push(make_plain_transparent(&mut scene, &mut geom, &part_ranges, p, pos, size));
				}
				listed_avx2.record_live_edits(edits.iter().copied(), scene.parts.len());
				listed_scalar.record_live_edits(edits.iter().copied(), scene.parts.len());
				listed_avx2.apply_pending(&scene, &geom);
				listed_scalar.apply_pending(&scene, &geom);
				edits.clear();
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, 10, Affine3A::from_translation(Vec3::new(1.0, 32.0, 196.0)), Vec3::ZERO));
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, 13, Affine3A::from_translation(Vec3::new(-1.0, 32.0, 181.0)), Vec3::ZERO));
			} else {
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, 11, Affine3A::from_translation(Vec3::new(1.0, 32.0, 191.0)), Vec3::ZERO));
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, 14, Affine3A::from_translation(Vec3::new(-1.0, 32.0, 301.0)), Vec3::ZERO));
			}
		} else if action <= 1 {
			// Static frame -> still_hits.
		} else if action <= 11 {
			// Move 1..4 parts (interior, cell crossing, rotated, or NaN).
			let count = 1 + (rng.next() as usize % 4);
			for _ in 0..count {
				let mut p = 1 + (rng.next() as usize % (scene.parts.len() - 1));
				if p == 50 || p == 51 {
					p = 52;
				}
				let old_pos = Vec3::from(scene.parts[p].cframe.translation);
				let new_pos = if rng.next().is_multiple_of(80) {
					Vec3::new(f32::NAN, 0.0, 0.0)
				} else if !old_pos.is_finite() || rng.next().is_multiple_of(5) {
					Vec3::new(rng.f32(-180.0, 180.0), rng.f32(-30.0, 60.0), rng.f32(-100.0, 180.0))
				} else {
					old_pos + Vec3::new(rng.f32(-2.0, 2.0), rng.f32(-2.0, 2.0), rng.f32(-2.0, 2.0))
				};
				let cf = if p.is_multiple_of(9) && !reserved_plain(p) && new_pos.is_finite() {
					Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(rng.f32(-3.0, 3.0)), new_pos)
				} else {
					Affine3A::from_translation(new_pos)
				};
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, cf, part_offsets[p]));
			}
		} else if action <= 15 {
			// Full edit (Opaque, Transparent In, Blended, Glass without decal, Finished).
			let mut p = 1 + (rng.next() as usize % (scene.parts.len() - 1));
			if p == 50 || p == 51 {
				p = 52;
			}
			let (fd, dc) = part_ranges[p];
			let has_decal = dc > 1;
			let kind = rng.next() % 5;
			let part_mut = Arc::make_mut(&mut scene.parts[p]);
			part_mut.size = Vec3::splat(rng.f32(0.5, 8.0));
			part_mut.material = SMOOTH_PLASTIC;
			part_mut.own_material = None;
			match kind {
				0 => {
					for off in 0..dc {
						geom.draws[fd + off].transparent = false;
						geom.draws[fd + off].write_depth = false;
						geom.draws[fd + off].glass = false;
						geom.draws[fd + off].finished = false;
					}
				}
				1 => {
					for off in 0..dc {
						geom.draws[fd + off].transparent = true;
						geom.draws[fd + off].write_depth = false;
						geom.draws[fd + off].glass = false;
						geom.draws[fd + off].finished = false;
					}
				}
				2 => {
					for off in 0..dc {
						geom.draws[fd + off].transparent = true;
						geom.draws[fd + off].write_depth = true;
						geom.draws[fd + off].glass = false;
						geom.draws[fd + off].finished = false;
					}
				}
				3 if !has_decal => {
					part_mut.material = GLASS;
					geom.draws[fd].transparent = true;
					geom.draws[fd].glass = true;
					geom.draws[fd].finished = false;
				}
				_ => {
					for off in 0..dc {
						geom.draws[fd + off].finished = true;
					}
				}
			}
			edits.push(PendingEdit { part: p as u32, first_draw: fd as u32, draw_count: dc as u32, full: true });
		} else if action == 16 {
			// Spawn or despawn a part (layout change).
			if scene.parts.len() < 260 && (scene.parts.len() <= 180 || rng.next().is_multiple_of(2)) {
				let p = scene.parts.len();
				let pos = Vec3::new(rng.f32(-160.0, 160.0), rng.f32(-20.0, 50.0), rng.f32(-80.0, 160.0));
				scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
				let fd = geom.draws.len();
				geom.draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
				geom.draw_parts.push(p as u32);
				part_ranges.push((fd, 1));
				part_offsets.push(Vec3::ZERO);
			} else if scene.parts.len() > 180 {
				let (_, dc) = part_ranges.pop().unwrap();
				part_offsets.pop();
				scene.parts.pop();
				let new_len = geom.draws.len() - dc;
				geom.draws.truncate(new_len);
				geom.draw_parts.truncate(new_len);
			}
			layout_changed = true;
		} else if action <= 19 {
			// Large batch (>DIRTY_PATCH_LIMIT moving parts -> exercises `dirty_overflow` / `vis_gather_hits`).
			let n = scene.parts.len();
			for (p, &offset) in part_offsets.iter().enumerate().take(n.min(160)).skip(1) {
				if p == 50 || p == 51 {
					continue;
				}
				let old_pos = Vec3::from(scene.parts[p].cframe.translation);
				if !old_pos.is_finite() {
					continue;
				}
				let new_pos = old_pos + Vec3::new(rng.f32(-1.0, 1.0), 0.0, rng.f32(-1.0, 1.0));
				edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, Affine3A::from_translation(new_pos), offset));
			}
		} else if action <= 21 {
			second_camera = true;
		} else {
			eye = Vec3::new(rng.f32(-80.0, 80.0), rng.f32(-10.0, 50.0), rng.f32(-300.0, -220.0));
			target = Vec3::new(rng.f32(-40.0, 40.0), rng.f32(-10.0, 30.0), rng.f32(-10.0, 40.0));
			let p_base = target + Vec3::new(0.0, 0.0, 20.0);
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 50, Affine3A::from_translation(p_base), Vec3::ZERO));
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, 51, Affine3A::from_translation(p_base), Vec3::ZERO));
		}

		if layout_changed {
			let s_avx2 = listed_avx2.scratch.stats;
			let s_scalar = listed_scalar.scratch.stats;
			listed_avx2 = Listed::new_for(&scene, &geom, true);
			listed_scalar = Listed::new_for(&scene, &geom, true);
			listed_avx2.scratch.stats = s_avx2;
			listed_scalar.scratch.stats = s_scalar;
		} else if !edits.is_empty() {
			if step % 17 == 1 && edits.len() > 1 {
				let mid = edits.len() / 2;
				listed_avx2.record_live_edits(edits[..mid].iter().copied(), scene.parts.len());
				listed_scalar.record_live_edits(edits[..mid].iter().copied(), scene.parts.len());
				listed_avx2.record_live_edits(edits[mid..].iter().copied(), scene.parts.len());
				listed_scalar.record_live_edits(edits[mid..].iter().copied(), scene.parts.len());
			} else {
				listed_avx2.record_live_edits(edits.iter().copied(), scene.parts.len());
				listed_scalar.record_live_edits(edits.iter().copied(), scene.parts.len());
			}
		}

		let camera = CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov: 55.0 }.place(None, 640, 400);
		let frustum = Frustum::new(camera.view_projection(640.0 / 400.0));
		let coverage = !step.is_multiple_of(3);
		let emitters: Vec<(usize, f32, f32)> = if step.is_multiple_of(11) {
			let ec = 1 + (rng.next() as usize % 5);
			(0..ec).map(|em| (em, rng.f32(5.0, 200.0), if em.is_multiple_of(2) { 120.0 } else { rng.f32(50.0, 300.0) })).collect()
		} else {
			Vec::new()
		};

		let (ref_some, changed) = compare_ref_and_fast(
			&scene,
			&geom,
			&mut listed_avx2,
			&mut listed_scalar,
			&camera,
			&frustum,
			coverage,
			&emitters,
			&format!("step {step} (action={action}, coverage={coverage})"),
		);
		if ref_some {
			real_tied_steps += 1;
			if changed {
				order_changed_steps += 1;
			}
		}

		// F4: also exercise the non-live list (`Listed::new_for(..., false)`) every 10th step against `c682d2665`.
		if step.is_multiple_of(10) {
			let mut static_avx2 = Listed::new_for(&scene, &geom, false);
			let mut static_scalar = Listed::new_for(&scene, &geom, false);
			compare_ref_and_fast(
				&scene,
				&geom,
				&mut static_avx2,
				&mut static_scalar,
				&camera,
				&frustum,
				coverage,
				&emitters,
				&format!("step {step} non-live"),
			);
		}

		if second_camera {
			let cam2 = CameraSpec::LookAt {
				eye: [eye.x + 40.0, eye.y + 15.0, eye.z - 20.0],
				target: target.to_array(),
				fov: 55.0,
			}
			.place(None, 640, 400);
			let fru2 = Frustum::new(cam2.view_projection(640.0 / 400.0));
			compare_ref_and_fast(
				&scene,
				&geom,
				&mut listed_avx2,
				&mut listed_scalar,
				&cam2,
				&fru2,
				coverage,
				&emitters,
				&format!("step {step} cam2"),
			);
		}
	}

	assert!(real_tied_steps >= 9_000, "expected >= 9,000 steps with a real tie worked out, got {real_tied_steps}");
	assert!(order_changed_steps >= 1_000, "expected >= 1,000 steps where ties actually turned round, got {order_changed_steps}");
	for (label, stats) in [("AVX2", listed_avx2.scratch.stats), ("scalar", listed_scalar.scratch.stats)] {
		assert!(stats.still_hits > 0, "{label}: still cache path never hit ({stats:?})");
		assert!(stats.tree_invariant_hits > 0, "{label}: tree_invariant path never hit ({stats:?})");
		assert!(stats.base_patch_sort_hits > 0, "{label}: base_patch_sort path never hit ({stats:?})");
		assert!(stats.vis_gather_hits > 0, "{label}: vis_gather path never hit ({stats:?})");
		assert!(stats.full_gather_hits > 0, "{label}: full_gather path never hit ({stats:?})");
		assert!(stats.rebuild_hits > 0, "{label}: apply_pending rebuild path never hit ({stats:?})");
		assert!(stats.unknown_early_returns > 0, "{label}: unknown early return path never hit ({stats:?})");
	}
}

/// Larger scene (800 transparent things) with two cameras per frame across AVX2 and scalar paths.
#[test]
fn fast_path_matches_c682d2665_on_large_scene_with_two_cameras() {
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let mut rng = Rng(0x9595_2026_CAFE_BABE);
	let mut scene = Scene { live: true, ..Default::default() };
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_ranges = Vec::new();
	let n = 800usize;
	for p in 0..n {
		let pos = if p < 20 {
			// Identical (x, y, z) per pair so every pair ties from BOTH cameras!
			Vec3::new(0.0, 10.0, 60.0 + (p / 2) as f32 * 4.0)
		} else {
			Vec3::new(rng.f32(-220.0, 220.0), rng.f32(-40.0, 80.0), rng.f32(0.0, 260.0))
		};
		scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
		draws.push(test_make_draw(&dummy_mesh, &dummy_mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(p as u32);
		part_ranges.push((p, 1));
	}
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let mut listed_avx2 = Listed::new_for(&scene, &geom, true);
	let mut listed_scalar = Listed::new_for(&scene, &geom, true);
	let cam1 = CameraSpec::LookAt { eye: [0.0, 20.0, -160.0], target: [0.0, 10.0, 80.0], fov: 60.0 }.place(None, 640, 400);
	let fru1 = Frustum::new(cam1.view_projection(640.0 / 400.0));
	let cam2 = CameraSpec::LookAt { eye: [90.0, 40.0, -140.0], target: [0.0, 10.0, 80.0], fov: 60.0 }.place(None, 640, 400);
	let fru2 = Frustum::new(cam2.view_projection(640.0 / 400.0));

	for step in 0..200usize {
		let movers = if step.is_multiple_of(5) { 160 } else { 3 };
		let mut edits = Vec::with_capacity(movers);
		for _ in 0..movers {
			let p = 20 + (rng.next() as usize % (n - 20));
			let old = Vec3::from(scene.parts[p].cframe.translation);
			let next = old + Vec3::new(rng.f32(-5.0, 5.0), rng.f32(-2.0, 2.0), rng.f32(-5.0, 5.0));
			edits.push(move_part(&mut scene, &mut geom, &part_ranges, p, Affine3A::from_translation(next), Vec3::ZERO));
		}
		listed_avx2.record_live_edits(edits.iter().copied(), scene.parts.len());
		listed_scalar.record_live_edits(edits.iter().copied(), scene.parts.len());
		let (s1, _) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &cam1, &fru1, true, &[], &format!("large step {step} cam1"));
		assert!(s1);
		if step.is_multiple_of(3) {
			let (s2, _) = compare_ref_and_fast(&scene, &geom, &mut listed_avx2, &mut listed_scalar, &cam2, &fru2, true, &[], &format!("large step {step} cam2"));
			assert!(s2);
		}
	}
}

/// Side-by-side scaling benchmark comparing `c682d2665` (`ref_build_cells` / `ref_places_from_cells`) vs
/// incremental `Listed::reorder_tied` across 100 / 1,000 / 10,000 / 100,000 parts (build, still, 1 moving,
/// 1,000 moving, camera moving, memory).
#[test]
#[ignore = "manual benchmark"]
fn bench_blend_order_scaling() {
	use std::time::Instant;
	let (gpu, dummy_mesh, dummy_mat) = test_dummy_gpu_fixtures();
	let configs = [
		(100usize, 50usize, 5usize),
		(1_000, 100, 10),
		(10_000, 1_000, 10),
		(10_000, 5_000, 10),
		(10_000, 10_000, 10),
		(100_000, 10_000, 10),
	];
	eprintln!(
		"{:<18} {:>8} {:>8} {:>8} {:>8} {:>7} {:>7} {:>7} {:>8} {:>8} {:>8} {:>7} {:>7}",
		"case", "ref_bld", "bld_us", "ref_mv", "ref_st", "still", "1m_op", "1m_tr", "1k_mix", "1k_tr", "cam_mv", "ref_kb", "mem_kb"
	);
	let median = |mut v: Vec<f64>| {
		v.sort_by(f64::total_cmp);
		v[v.len() / 2]
	};
	for &(n, n_trans, n_ties) in &configs {
		let mut rng = Rng(0x517C_C1B7_2722_0A95 ^ (n as u64));
		let mut scene = Scene { live: true, ..Default::default() };
		let mut draws = Vec::with_capacity(n);
		let mut draw_parts = Vec::with_capacity(n);
		for p in 0..n {
			let pos = if p < n_ties * 2 {
				let pair = p / 2;
				Vec3::new((pair as f32) * 3.0 - 15.0, 2.0, 40.0 + (pair as f32) * 5.0)
			} else {
				Vec3::new(rng.f32(-300.0, 300.0), rng.f32(-30.0, 90.0), rng.f32(10.0, 400.0))
			};
			scene.parts.push(test_make_part(pos, Vec3::splat(2.0), SMOOTH_PLASTIC, None, Vec::new()));
			let trans = p < n_trans;
			draws.push(test_make_draw(&dummy_mesh, &dummy_mat, trans, false, false, false, false, 0, pos, false));
			draw_parts.push(p as u32);
		}
		let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
		let camera = CameraSpec::LookAt { eye: [0.0, 20.0, -80.0], target: [0.0, 10.0, 100.0], fov: 60.0 }.place(None, 1280, 720);
		let frustum = Frustum::new(camera.view_projection(1280.0 / 720.0));
		let alike = |a: &(f32, usize), b: &(f32, usize)| a.0 == b.0;

		let mut base_trans: Vec<(f32, usize)> = geom
			.draws
			.iter()
			.enumerate()
			.filter(|(_, d)| d.transparent)
			.map(|(i, d)| (camera.depth(d.blend_point()) + 0.10, i))
			.collect();
		base_trans.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
		let mut tied_runs: Vec<Range<usize>> = Vec::new();
		for idx in 1..base_trans.len() {
			if alike(&base_trans[idx - 1], &base_trans[idx]) {
				if let Some(last) = tied_runs.last_mut()
					&& last.end == idx
				{
					last.end = idx + 1;
				} else {
					tied_runs.push(idx - 1..idx + 1);
				}
			}
		}

		let bld_iters = if n >= 100_000 { 5 } else { 15 };
		let mut ref_bld_samples = Vec::with_capacity(bld_iters);
		let mut ref_cells = ref_build_cells(&scene, &geom.draws, &geom.draw_parts);
		for _ in 0..bld_iters {
			let s = Instant::now();
			ref_cells = ref_build_cells(&scene, &geom.draws, &geom.draw_parts);
			ref_bld_samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let ref_bld_us = median(ref_bld_samples);
		let ref_kb = (ref_cells.capacity() * std::mem::size_of::<RefCell>()
			+ ref_cells.iter().map(|c| c.things.capacity() * std::mem::size_of::<Thing>()).sum::<usize>()) as f64
			/ 1024.0;

		let mut fast_bld_samples = Vec::with_capacity(bld_iters);
		let mut listed = Listed::new_for(&scene, &geom, true);
		for _ in 0..bld_iters {
			let s = Instant::now();
			listed = Listed::new_for(&scene, &geom, true);
			fast_bld_samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let bld_us = median(fast_bld_samples);

		let ref_iters = if n >= 100_000 { 5 } else { 30 };
		let mut ref_samples = Vec::with_capacity(ref_iters);
		for _ in 0..ref_iters {
			let mut t = base_trans.clone();
			let s = Instant::now();
			if let Some(places) = ref_places(&scene, &geom.draws, &geom.draw_parts, &camera, &frustum, true, Vec::new()) {
				for tied in t.chunk_by_mut(alike) {
					tied.sort_by_key(|&(_, id)| places[id]);
				}
			}
			ref_samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let ref_mv_us = median(ref_samples);

		let mut ref_st_samples = Vec::with_capacity(ref_iters);
		for _ in 0..ref_iters {
			let mut t = base_trans.clone();
			let s = Instant::now();
			if let Some(places) = ref_places_from_cells(&ref_cells, n, &camera, &frustum, true, Vec::new()) {
				for tied in t.chunk_by_mut(alike) {
					tied.sort_by_key(|&(_, id)| places[id]);
				}
			}
			ref_st_samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let ref_st_us = median(ref_st_samples);

		let mut t = base_trans.clone();
		listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
		let mut t_ref = base_trans.clone();
		let places = ref_places(&scene, &geom.draws, &geom.draw_parts, &camera, &frustum, true, Vec::new()).unwrap();
		for tied in t_ref.chunk_by_mut(alike) {
			tied.sort_by_key(|&(_, id)| places[id]);
		}
		assert_eq!(t, t_ref, "n={n} n_trans={n_trans} frame-0 parity mismatch");

		let iters = if n >= 100_000 { 25 } else { 200 };

		// 1. Still
		let mut samples = Vec::with_capacity(iters);
		for _ in 0..iters {
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.apply_pending(&scene, &geom);
			listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let still_us = median(samples);

		// 2a. 1 moving opaque part (when 100%T, picks a non-sample transparent part)
		let op_mover = if n_trans < n { n - 1 } else { n / 3 };
		let mut samples = Vec::with_capacity(iters);
		for iter in 0..iters {
			let mut p = Vec3::from(scene.parts[op_mover].cframe.translation);
			p.z += if iter.is_multiple_of(2) { 0.5 } else { -0.5 };
			Arc::make_mut(&mut scene.parts[op_mover]).cframe = Affine3A::from_translation(p);
			geom.draws[op_mover].center = p;
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.record_live_edits(std::iter::once(PendingEdit { part: op_mover as u32, first_draw: op_mover as u32, draw_count: 1, full: false }), n);
			listed.apply_pending(&scene, &geom);
			listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let one_op_us = median(samples);

		// 2b. 1 moving transparent part
		let mut samples = Vec::with_capacity(iters);
		let tr_mover = (n_ties * 2).min(n_trans.saturating_sub(1));
		for iter in 0..iters {
			let mut p = Vec3::from(scene.parts[tr_mover].cframe.translation);
			p.z += if iter.is_multiple_of(2) { 0.5 } else { -0.5 };
			Arc::make_mut(&mut scene.parts[tr_mover]).cframe = Affine3A::from_translation(p);
			geom.draws[tr_mover].center = p;
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.record_live_edits(std::iter::once(PendingEdit { part: tr_mover as u32, first_draw: tr_mover as u32, draw_count: 1, full: false }), n);
			listed.apply_pending(&scene, &geom);
			listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let one_tr_us = median(samples);

		// 3a. 1,000 moving parts distributed proportionally across scene (opaque + transparent)
		let mov_count = 1_000usize.min(n.saturating_sub(n_ties * 2));
		let stride = ((n - n_ties * 2) / mov_count.max(1)).max(1);
		let mix_indices: Vec<usize> = (0..mov_count).map(|k| n_ties * 2 + k * stride).collect();
		let mut samples = Vec::with_capacity(iters / 2 + 1);
		for iter in 0..(iters / 2 + 1) {
			let dz = if iter.is_multiple_of(2) { 0.25 } else { -0.25 };
			for &p_idx in &mix_indices {
				let mut p = Vec3::from(scene.parts[p_idx].cframe.translation);
				p.z += dz;
				Arc::make_mut(&mut scene.parts[p_idx]).cframe = Affine3A::from_translation(p);
				geom.draws[p_idx].center = p;
			}
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.record_live_edits(
				mix_indices.iter().map(|&p_idx| PendingEdit { part: p_idx as u32, first_draw: p_idx as u32, draw_count: 1, full: false }),
				n,
			);
			listed.apply_pending(&scene, &geom);
			listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let k_mix_us = median(samples);

		let mut t_ref = base_trans.clone();
		let places = ref_places(&scene, &geom.draws, &geom.draw_parts, &camera, &frustum, true, Vec::new()).unwrap();
		for tied in t_ref.chunk_by_mut(alike) {
			tied.sort_by_key(|&(_, id)| places[id]);
		}
		assert_eq!(t, t_ref, "n={n} n_trans={n_trans} post-1k-mix parity mismatch");

		// 3b. 1,000 moving transparent parts
		let mov_start = n_ties * 2;
		let mut samples = Vec::with_capacity(iters / 2 + 1);
		for iter in 0..(iters / 2 + 1) {
			let dz = if iter.is_multiple_of(2) { 0.25 } else { -0.25 };
			for p_idx in mov_start..mov_start + mov_count {
				let mut p = Vec3::from(scene.parts[p_idx].cframe.translation);
				p.z += dz;
				Arc::make_mut(&mut scene.parts[p_idx]).cframe = Affine3A::from_translation(p);
				geom.draws[p_idx].center = p;
			}
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.record_live_edits(
				(mov_start..mov_start + mov_count).map(|p_idx| PendingEdit { part: p_idx as u32, first_draw: p_idx as u32, draw_count: 1, full: false }),
				n,
			);
			listed.apply_pending(&scene, &geom);
			listed.reorder_tied(&scene, &geom, &camera, &frustum, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let k_tr_us = median(samples);

		// 4. Camera moving every frame
		let mut samples = Vec::with_capacity(iters / 2 + 1);
		for iter in 0..(iters / 2 + 1) {
			let cam_m = CameraSpec::LookAt { eye: [(iter as f32) * 0.1, 20.0, -80.0], target: [0.0, 10.0, 100.0], fov: 60.0 }.place(None, 1280, 720);
			let fru_m = Frustum::new(cam_m.view_projection(1280.0 / 720.0));
			t.copy_from_slice(&base_trans);
			let s = Instant::now();
			listed.reorder_tied(&scene, &geom, &cam_m, &fru_m, true, n, std::iter::empty(), &mut t, &tied_runs, |&(_, id)| Some(id));
			samples.push(s.elapsed().as_secs_f64() * 1e6);
		}
		let cam_mov_us = median(samples);

		let mem_kb = listed.heap_bytes() as f64 / 1024.0;
		let label = format!("{n}p {n_trans}T {n_ties}t");
		eprintln!(
			"{label:<18} {ref_bld_us:>8.1} {bld_us:>8.1} {ref_mv_us:>8.1} {ref_st_us:>8.1} {still_us:>7.2} {one_op_us:>7.2} {one_tr_us:>7.2} {k_mix_us:>8.2} {k_tr_us:>8.2} {cam_mov_us:>8.2} {ref_kb:>7.1} {mem_kb:>7.1}"
		);
	}
}

#[test]
fn depth_desc_u32_and_radix_sort_match_total_cmp_on_all_edge_floats() {
	let edges: [f32; 16] = [
		f32::from_bits(0xFFFF_FFFF), // -NaN max payload
		f32::from_bits(0xFFC0_0001), // -qNaN
		f32::NEG_INFINITY,
		-f32::MAX,
		-1000.5,
		-1.0,
		-f32::MIN_POSITIVE,
		-f32::from_bits(1), // -smallest subnormal
		-0.0,
		0.0,
		f32::from_bits(1), // +smallest subnormal
		f32::MIN_POSITIVE,
		1.0,
		1000.5,
		f32::MAX,
		f32::INFINITY,
	];
	let mut all = edges.to_vec();
	all.push(f32::from_bits(0x7FC0_0001)); // +qNaN
	all.push(f32::from_bits(0x7FFF_FFFF)); // +NaN max payload
	for &a in &all {
		for &b in &all {
			let ka = depth_desc_u32(a);
			let kb = depth_desc_u32(b);
			assert_eq!(ka.cmp(&kb), b.total_cmp(&a), "desc key order mismatch for {a:?} ({:#x}) vs {b:?} ({:#x})", a.to_bits(), b.to_bits());
			if ka <= kb {
				assert_eq!(desc_u32_f32_eq(ka, kb), a == b, "eq mismatch for {a:?} ({:#x}) vs {b:?} ({:#x})", a.to_bits(), b.to_bits());
			}
		}
	}

	let mut rng = Rng(0x5A17_9502);
	for n in [0usize, 1, 2, 32, 64, 65, 100, 1000, 10000] {
		let mut keys = Vec::with_capacity(n);
		for i in 0..n {
			let d = match i % 23 {
				0 => -0.0f32,
				1 => 0.0f32,
				2 => f32::NAN,
				3 => -f32::NAN,
				4 => f32::INFINITY,
				5 => f32::NEG_INFINITY,
				6 | 7 => 42.5f32, // ties to verify stability on lo32
				_ => rng.f32(-500.0, 500.0),
			};
			keys.push((u64::from(depth_desc_u32(d)) << 32) | (i as u64));
		}
		let mut expected = keys.clone();
		expected.sort_unstable();
		sort_desc_keys_u64(&mut keys);
		assert_eq!(keys, expected, "sort_desc_keys_u64 diverged at n={n}");
	}
	// Constant high bytes (all positive depths in [50.0, 51.0]) exercises pass skipping.
	let mut narrow: Vec<u64> = (0..500usize)
		.map(|i| {
			let d = 50.0 + ((i * 37) % 100) as f32 * 0.01;
			(u64::from(depth_desc_u32(d)) << 32) | (i as u64)
		})
		.collect();
	let mut expected = narrow.clone();
	expected.sort_unstable();
	sort_desc_keys_u64(&mut narrow);
	assert_eq!(narrow, expected, "narrow-range radix sort diverged");
}

#[test]
fn sort_u64_for_ranks_matches_sort_u64_bit_for_bit() {
	let mut rng = Rng(0x9502_5027);
	for force_scalar in [false, true] {
		with_force_scalar(force_scalar, || {
			for n in [1usize, 2, 16, 31, 32, 33, 41, 42, 64, 127, 128, 129, 500, 2800] {
				for pattern in 0..4u32 {
					let base: Vec<u64> = (0..n as u32)
						.map(|id| {
							let d = match pattern {
								0 => 10.0f32, // all equal (exercises budget / equal-pivot)
								1 => ((id / 2) as f32) * 0.25, // 100% tied pairs
								2 => (rng.next() % 7) as f32, // heavy ties
								_ => rng.f32(-100.0, 100.0), // general
							};
							pack_entry(f32_desc_key(d), id)
						})
						.collect();
					let mut full = base.clone();
					sort_u64(&mut full);
					let mut by_pos = vec![0usize; n];
					for (pos, &e) in full.iter().enumerate() {
						by_pos[entry_id(e) as usize] = pos;
					}

					let mut ranked = base;
					sort_u64_for_ranks(&mut ranked);
					let mut order: Vec<(u64, u32)> = ranked
						.iter()
						.enumerate()
						.map(|(pos, &e)| ((u64::from(key_to_u32(entry_key(e))) << 32) | (pos as u64), entry_id(e)))
						.collect();
					order.sort_unstable();
					for (pos, &(_, id)) in order.iter().enumerate() {
						assert_eq!(by_pos[id as usize], pos, "scalar={force_scalar} n={n} pattern={pattern} id={id}");
					}
				}
			}
		});
	}
}

#[test]
fn bulk_mode_still_cache_and_clip_listed_match_c682d2665_across_mutations_and_32_boundary() {
	let (gpu, mesh, mat) = test_dummy_gpu_fixtures();
	let n_pairs = 500usize;
	let n_solid = 200usize;
	let n = n_pairs * 2 + n_solid;
	let side = 16usize;
	let mut parts = Vec::with_capacity(n);
	let mut draws = Vec::with_capacity(n);
	let mut draw_parts = Vec::with_capacity(n);
	for i in 0..n {
		let (pos, transparent, mat_id) = if i < n_pairs * 2 {
			let p = i / 2;
			let x = (p % side) as f32 - 8.0;
			let y = ((p / side) % side) as f32 - 8.0;
			let z = (p / (side * side)) as f32;
			(Vec3::new(x, y, z), true, SMOOTH_PLASTIC)
		} else {
			let s = i - n_pairs * 2;
			(Vec3::new((s % 20) as f32 * 5.0 - 50.0, -12.0, (s / 20) as f32 * 5.0 - 25.0), false, 512) // Wood
		};
		let mut part = test_make_part(pos, Vec3::splat(0.5), mat_id, None, Vec::new());
		Arc::make_mut(&mut part).transparency = if transparent { 0.4 } else { 0.0 };
		parts.push(part);
		draws.push(test_make_draw(&mesh, &mat, transparent, false, false, false, false, 0, pos, false));
		draw_parts.push(i as u32);
	}
	let mut scene = Scene { parts, ..Default::default() };
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	geom.clip_geom_id = next_clip_geom_id();

	let build_trans_and_runs = |geom: &PreparedGeometry, cam: &Camera| -> (Vec<(f32, usize)>, Vec<Range<usize>>) {
		let mut trans: Vec<(f32, usize)> = geom
			.draws
			.iter()
			.enumerate()
			.filter(|(_, d)| d.transparent && !d.glass && !d.finished)
			.map(|(id, d)| (cam.depth(d.blend_point()) + 0.10, id))
			.collect();
		trans.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
		let mut runs: Vec<Range<usize>> = Vec::new();
		for idx in 1..trans.len() {
			if trans[idx - 1].0 == trans[idx].0 {
				if let Some(last) = runs.last_mut()
					&& last.end == idx
				{
					last.end = idx + 1;
				} else {
					runs.push(idx - 1..idx + 1);
				}
			}
		}
		(trans, runs)
	};

	let check_parity = |listed: &mut Listed, scene: &Scene, geom: &PreparedGeometry, cam: &Camera, fru: &Frustum, label: &str| {
		let (mut fast, runs) = build_trans_and_runs(geom, cam);
		let mut expected = fast.clone();
		listed.reorder_tied(scene, geom, cam, fru, true, geom.draws.len(), std::iter::empty(), &mut fast, &runs, |&(_, id)| Some(id));
		if let Some(places) = ref_places(scene, &geom.draws, &geom.draw_parts, cam, fru, true, Vec::new()) {
			for run in &runs {
				expected[run.clone()].sort_by_key(|&(_, id)| places[id]);
			}
		}
		assert_eq!(fast, expected, "{label}: fast order diverged from c682d2665 reference");
	};

	// 1. Bulk mode on cold cameras (AVX2 & scalar) + non-live bulk + opaque-mover still cache hit.
	for force_scalar in [false, true] {
		with_force_scalar(force_scalar, || {
			let mut non_live = Listed::new_for(&scene, &geom, false);
			for k in 0..4 {
				let cam = CameraSpec::LookAt { eye: [-30.0 + k as f32 * 10.0, 18.0, -55.0], target: [0.0, 0.0, 1.0], fov: 50.0 }.place(None, 320, 180);
				let fru = Frustum::new(cam.view_projection(320.0 / 180.0));
				check_parity(&mut non_live, &scene, &geom, &cam, &fru, "non_live bulk");
			}
			assert_eq!(non_live.scratch.stats.bulk_sort_hits, 4);
		});
	}

	// 2. ClipListed delta replay: opaque move -> still_hits, transparent move, Wood solid<->transparent,
	//    ahead-prepared frame delta pushed BEFORE previous frame renders, skipped untied frame, and crossing 32.
	let clip = ClipListed::default();
	let cam = CameraSpec::LookAt { eye: [-24.0, 16.0, -52.0], target: [0.0, 0.0, 1.0], fov: 50.0 }.place(None, 320, 180);
	let fru = Frustum::new(cam.view_projection(320.0 / 180.0));

	// Frame 0: initial full frame.
	let id0 = geom.clip_geom_id;
	clip.record_delta(0, id0, None, scene.parts.len());
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 0");
		assert_eq!(listed.scratch.stats.bulk_sort_hits, 1);
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	assert_eq!(clip.clip_stats().builds, 1);
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Simulate ahead preparation: prepare Frame 1 delta AND Frame 2 delta before rendering Frame 1.
	let solid_idx = n_pairs * 2;
	let id1 = next_clip_geom_id();
	clip.record_delta(id0, id1, Some(vec![PendingEdit { part: solid_idx as u32, first_draw: solid_idx as u32, draw_count: 1, full: false }]), scene.parts.len());
	let id2 = next_clip_geom_id();
	clip.record_delta(id1, id2, Some(vec![PendingEdit { part: 0, first_draw: 0, draw_count: 1, full: false }]), scene.parts.len());

	// Render Frame 1 (opaque interior move -> must hit still_hits with zero rebuild/sort).
	geom.clip_geom_id = id1;
	Arc::make_mut(&mut scene.parts[solid_idx]).cframe.translation.x += 0.25;
	geom.draws[solid_idx].center.x += 0.25;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 1 opaque move");
		assert_eq!(listed.scratch.stats.still_hits, 1);
		assert_eq!(listed.scratch.stats.bulk_sort_hits, 1);
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	let s1 = clip.clip_stats();
	assert_eq!((s1.rebuilds, s1.applied_edits, s1.auto_move_edits, s1.auto_full_edits), (0, 1, 1, 0));

	// Render Frame 2 (transparent move -> bulk vis_gather_hits, ahead delta id1->id2 must still be intact).
	geom.clip_geom_id = id2;
	Arc::make_mut(&mut scene.parts[0]).cframe.translation.z += 0.5;
	geom.draws[0].center.z += 0.5;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 2 trans move");
		assert_eq!(listed.scratch.stats.vis_gather_hits, 1);
		assert_eq!(listed.scratch.stats.bulk_sort_hits, 2);
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	let s2 = clip.clip_stats();
	assert_eq!((s2.rebuilds, s2.applied_edits, s2.auto_move_edits, s2.auto_full_edits), (0, 2, 2, 0));

	// Frame 3 (skipped / untied frame: Wood solid -> transparent) + Frame 4 (another solid move) replayed together.
	let id3 = next_clip_geom_id();
	clip.record_delta(id2, id3, Some(vec![PendingEdit { part: solid_idx as u32, first_draw: solid_idx as u32, draw_count: 1, full: false }]), scene.parts.len());
	let id4 = next_clip_geom_id();
	clip.record_delta(id3, id4, Some(vec![PendingEdit { part: (solid_idx + 1) as u32, first_draw: (solid_idx + 1) as u32, draw_count: 1, full: false }]), scene.parts.len());
	Arc::make_mut(&mut scene.parts[solid_idx]).transparency = 0.4;
	geom.draws[solid_idx].transparent = true;
	Arc::make_mut(&mut scene.parts[solid_idx + 1]).cframe.translation.x += 0.5;
	geom.draws[solid_idx + 1].center.x += 0.5;
	geom.clip_geom_id = id4;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 4 replayed wood toggle + move");
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	let s4 = clip.clip_stats();
	assert_eq!((s4.rebuilds, s4.applied_edits, s4.auto_move_edits, s4.auto_full_edits), (0, 4, 3, 1));

	// Cross 32 see-through boundary downward in two delta-sized steps (1001 -> 501 -> 30) and back upward (30 -> 34)
	// strictly through incremental deltas (`rebuilds` must stay 0 across every step).
	let id5a = next_clip_geom_id();
	let mut step_a = Vec::new();
	for i in 500..(n_pairs * 2) {
		Arc::make_mut(&mut scene.parts[i]).transparency = 0.0;
		geom.draws[i].transparent = false;
		step_a.push(PendingEdit { part: i as u32, first_draw: i as u32, draw_count: 1, full: false });
	}
	clip.record_delta(id4, id5a, Some(step_a), scene.parts.len());
	geom.clip_geom_id = id5a;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 5a half-down delta");
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	assert_eq!(clip.clip_stats().rebuilds, 0, "step 5a must apply via delta, not rebuild");

	let id5b = next_clip_geom_id();
	let mut step_b = Vec::new();
	for i in 30..500 {
		Arc::make_mut(&mut scene.parts[i]).transparency = 0.0;
		geom.draws[i].transparent = false;
		step_b.push(PendingEdit { part: i as u32, first_draw: i as u32, draw_count: 1, full: false });
	}
	Arc::make_mut(&mut scene.parts[solid_idx]).transparency = 0.0;
	geom.draws[solid_idx].transparent = false;
	step_b.push(PendingEdit { part: solid_idx as u32, first_draw: solid_idx as u32, draw_count: 1, full: false });
	clip.record_delta(id5a, id5b, Some(step_b), scene.parts.len());
	geom.clip_geom_id = id5b;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 5b crossed below 32 via delta");
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	assert_eq!(clip.clip_stats().rebuilds, 0, "crossing below 32 must apply via delta, not rebuild");

	let id6 = next_clip_geom_id();
	let mut up_edits = Vec::new();
	for i in 30..34 {
		Arc::make_mut(&mut scene.parts[i]).transparency = 0.4;
		geom.draws[i].transparent = true;
		up_edits.push(PendingEdit { part: i as u32, first_draw: i as u32, draw_count: 1, full: false });
	}
	clip.record_delta(id5b, id6, Some(up_edits), scene.parts.len());
	geom.clip_geom_id = id6;
	{
		let mut listed = clip.sync_for(&scene, &geom);
		check_parity(&mut listed, &scene, &geom, &cam, &fru, "clip frame 6 crossed above 32 via delta");
	}
	assert_eq!(clip.diff_against_fresh(&scene, &geom), Ok(()));
	assert_eq!(clip.clip_stats().rebuilds, 0, "crossing above 32 must apply via delta, not rebuild");
	assert_eq!(clip.clip_stats().applied_edits, 4 + 500 + 471 + 4);
}

#[test]
fn clip_listed_edit_cap_and_edge_cases_match_c682d2665_and_fresh_list() {
	let (gpu, mesh, mat) = test_dummy_gpu_fixtures();

	// 1. F2 memory cap: 100,000-part untied clip moving 50,000 parts every frame must never accumulate
	//    64 * 50,000 edits (~51 MB); total queued edits stays <= edit_cap (50,016) and collapses to 1 None entry.
	let cap_clip = ClipListed::default();
	let part_count_100k = 100_000usize;
	let expected_cap = (part_count_100k / 2) + 16;
	let mut prev_id = next_clip_geom_id();
	cap_clip.record_delta(0, prev_id, None, part_count_100k);
	for step in 0..80usize {
		let next_id = next_clip_geom_id();
		let edits: Vec<PendingEdit> = (0..50_000u32).map(|p| PendingEdit { part: p, first_draw: p, draw_count: 1, full: false }).collect();
		cap_clip.record_delta(prev_id, next_id, Some(edits), part_count_100k);
		let st = cap_clip.clip_stats();
		assert!(st.queued_edits <= expected_cap, "step {step}: queued_edits {} exceeded cap {expected_cap}", st.queued_edits);
		assert!(st.queued_entries <= 64, "step {step}: queued_entries {} exceeded 64", st.queued_entries);
		if step % 2 == 1 {
			assert_eq!(st.queued_edits, 0, "step {step}: cumulative overflow must collapse to one None entry");
			assert_eq!(st.queued_entries, 1);
		}
		prev_id = next_id;
	}

	// 2. Build a realistic 60-part scene covering F1 missing cases 1..7:
	//    - 25 tied see-through pairs (50 parts > 32)
	//    - part 50: see-through part with a listed Decal (2 draws: decal pushed first as `prepare_part` does, then part draw)
	//    - part 51: see-through part that starts with a hidden (non-transparent) decal slot and later gains a listed Decal
	//    - part 52: ordinary solid part that will toggle character / ForceField and cross into/out of view
	//    - parts 53..60: solid Wood/SmoothPlastic parts for resize, material change, swap, >64 untied frames, and failed frame.
	let mut parts = Vec::new();
	let mut draws = Vec::new();
	let mut draw_parts = Vec::new();
	let mut part_first_draw = Vec::new();
	let mut part_draw_count = Vec::new();

	for p in 0..25usize {
		let pos = Vec3::new((p % 5) as f32 * 2.0 - 4.0, (p / 5) as f32 * 1.5 - 3.0, 0.0);
		for side in 0..2usize {
			let idx = parts.len() as u32;
			let mut part = test_make_part(pos, Vec3::splat(if side == 0 { 0.7 } else { 0.35 }), SMOOTH_PLASTIC, None, Vec::new());
			Arc::make_mut(&mut part).transparency = 0.4;
			parts.push(part);
			part_first_draw.push(draws.len() as u32);
			part_draw_count.push(1u32);
			draws.push(test_make_draw(&mesh, &mat, true, false, false, false, false, 0, pos, false));
			draw_parts.push(idx);
		}
	}

	// Part 50: see-through part with a listed Decal (decal draw pushed before part draw, matching `prepare_part`).
	let decal_mover_idx = parts.len();
	{
		let pos = Vec3::new(-3.0, 4.0, 1.0);
		let mut part = test_make_part(
			pos,
			Vec3::splat(0.8),
			SMOOTH_PLASTIC,
			None,
			vec![Decal { surface: Default::default(), face: 5, texture: "test://decal".into(), color: Vec3::ONE, transparency: 0.0, z_index: 1, tiling: None, uv_offset: [0.0; 2], uv_scale: [1.0; 2] }],
		);
		Arc::make_mut(&mut part).transparency = 0.4;
		parts.push(part);
		part_first_draw.push(draws.len() as u32);
		part_draw_count.push(2u32);
		// Decal draw first, part draw second.
		draws.push(test_make_draw(&mesh, &mat, true, true, false, false, false, 0, pos, false));
		draw_parts.push(decal_mover_idx as u32);
		draws.push(test_make_draw(&mesh, &mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(decal_mover_idx as u32);
	}

	// Part 51: see-through part whose second draw starts non-listed (`transparent = false`) and later becomes a listed Decal.
	let decal_gain_idx = parts.len();
	{
		let pos = Vec3::new(3.0, 4.0, 1.0);
		let mut part = test_make_part(
			pos,
			Vec3::splat(0.8),
			SMOOTH_PLASTIC,
			None,
			vec![Decal { surface: Default::default(), face: 5, texture: "test://decal2".into(), color: Vec3::ONE, transparency: 0.0, z_index: 1, tiling: None, uv_offset: [0.0; 2], uv_scale: [1.0; 2] }],
		);
		Arc::make_mut(&mut part).transparency = 0.4;
		parts.push(part);
		part_first_draw.push(draws.len() as u32);
		part_draw_count.push(2u32);
		draws.push(test_make_draw(&mesh, &mat, false, true, false, false, false, 0, pos, false));
		draw_parts.push(decal_gain_idx as u32);
		draws.push(test_make_draw(&mesh, &mat, true, false, false, false, false, 0, pos, false));
		draw_parts.push(decal_gain_idx as u32);
	}

	// Part 52: starts outside view (far behind camera) and will become a character/ForceField part moving into and out of view.
	let unknown_mover_idx = parts.len();
	{
		let pos = Vec3::new(0.0, 0.0, -300.0);
		let mut part = test_make_part(pos, Vec3::splat(1.0), 512, None, Vec::new());
		Arc::make_mut(&mut part).transparency = 0.4;
		Arc::make_mut(&mut part).in_character = true;
		parts.push(part);
		part_first_draw.push(draws.len() as u32);
		part_draw_count.push(1u32);
		let mut d = test_make_draw(&mesh, &mat, true, false, false, false, false, 0, pos, false);
		d.drawn_last = true;
		draws.push(d);
		draw_parts.push(unknown_mover_idx as u32);
	}

	// Parts 53..60: Wood see-through/solid parts for resize, material change, swap, >64 untied frames.
	let extra_start = parts.len();
	for k in 0..7usize {
		let pos = Vec3::new(-6.0 + k as f32 * 2.0, -5.0, 2.0);
		let idx = parts.len() as u32;
		let mut part = test_make_part(pos, Vec3::splat(0.6), 512, None, Vec::new());
		Arc::make_mut(&mut part).transparency = if k < 2 { 0.4 } else { 0.0 };
		parts.push(part);
		part_first_draw.push(draws.len() as u32);
		part_draw_count.push(1u32);
		draws.push(test_make_draw(&mesh, &mat, k < 2, false, false, false, false, 0, pos, false));
		draw_parts.push(idx);
	}

	let mut scene = Scene { parts, ..Default::default() };
	let mut geom = test_dummy_geom(&gpu, draws, draw_parts);
	let cam = CameraSpec::LookAt { eye: [-14.0, 8.0, -32.0], target: [0.0, 0.0, 0.0], fov: 50.0 }.place(None, 320, 180);
	let fru = Frustum::new(cam.view_projection(320.0 / 180.0));
	let clip = ClipListed::default();

	let edit_for = |p: usize| PendingEdit { part: p as u32, first_draw: part_first_draw[p], draw_count: part_draw_count[p], full: false };

	let verify = |clip: &ClipListed, scene: &Scene, geom: &PreparedGeometry, emitters: &[(usize, f32, f32)], label: &str| {
		for force_scalar in [false, true] {
			with_force_scalar(force_scalar, || {
				let mut trans: Vec<(f32, usize)> = geom
					.draws
					.iter()
					.enumerate()
					.filter(|(_, d)| d.transparent && !d.glass && !d.finished)
					.map(|(id, d)| (cam.depth(d.blend_point()) + 0.10, id))
					.collect();
				for &(em, _, depth) in emitters {
					trans.push((depth + 0.10, geom.draws.len() + em));
				}
				trans.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
				let mut runs: Vec<Range<usize>> = Vec::new();
				for idx in 1..trans.len() {
					if trans[idx - 1].0 == trans[idx].0 {
						if let Some(last) = runs.last_mut()
							&& last.end == idx
						{
							last.end = idx + 1;
						} else {
							runs.push(idx - 1..idx + 1);
						}
					}
				}
				let mut expected = trans.clone();
				{
					let mut listed = clip.sync_for(scene, geom);
					listed.reorder_tied(
						scene,
						geom,
						&cam,
						&fru,
						true,
						geom.draws.len(),
						emitters.iter().copied(),
						&mut trans,
						&runs,
						|&(_, id)| Some(id),
					);
				}
				if let Some(places) = ref_places(scene, &geom.draws, &geom.draw_parts, &cam, &fru, true, emitters.to_vec()) {
					for run in &runs {
						expected[run.clone()].sort_by_key(|&(_, id)| places[id]);
					}
				}
				assert_eq!(trans, expected, "{label} (scalar={force_scalar}): order diverged from c682d2665");
			});
		}
		assert_eq!(clip.diff_against_fresh(scene, geom), Ok(()), "{label}: kept list drifted from fresh Listed");
	};

	// Frame 0: initial build.
	let id0 = next_clip_geom_id();
	geom.clip_geom_id = id0;
	clip.record_delta(0, id0, None, scene.parts.len());
	verify(&clip, &scene, &geom, &[], "edge frame 0 initial");
	assert_eq!(clip.clip_stats().builds, 1);
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 1a: see-through part with listed Decal moves inside cell (F4: must take O(1) move path, not full!).
	let id1 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[decal_mover_idx]).cframe.translation.x += 1.25;
	let fd = part_first_draw[decal_mover_idx] as usize;
	geom.draws[fd].center.x += 1.25;
	geom.draws[fd + 1].center.x += 1.25;
	clip.record_delta(id0, id1, Some(vec![edit_for(decal_mover_idx)]), scene.parts.len());
	geom.clip_geom_id = id1;
	verify(&clip, &scene, &geom, &[], "case 1a decal part move");
	let st1 = clip.clip_stats();
	assert_eq!((st1.rebuilds, st1.applied_edits, st1.auto_move_edits, st1.auto_full_edits), (0, 1, 1, 0));

	// Case 1b: see-through part gains a listed Decal (previously non-listed draw becomes transparent -> Auto->Full).
	let id2 = next_clip_geom_id();
	let fd_gain = part_first_draw[decal_gain_idx] as usize;
	geom.draws[fd_gain].transparent = true;
	clip.record_delta(id1, id2, Some(vec![edit_for(decal_gain_idx)]), scene.parts.len());
	geom.clip_geom_id = id2;
	verify(&clip, &scene, &geom, &[], "case 1b gain listed decal");
	let st2 = clip.clip_stats();
	assert_eq!((st2.rebuilds, st2.applied_edits, st2.auto_move_edits, st2.auto_full_edits), (0, 2, 1, 1));

	// Case 2a: character's see-through part enters visible cell, then leaves.
	let id3 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[unknown_mover_idx]).cframe.translation = Vec3::new(0.0, 0.0, 0.0).into();
	geom.draws[part_first_draw[unknown_mover_idx] as usize].center = Vec3::new(0.0, 0.0, 0.0);
	clip.record_delta(id2, id3, Some(vec![edit_for(unknown_mover_idx)]), scene.parts.len());
	geom.clip_geom_id = id3;
	verify(&clip, &scene, &geom, &[], "case 2a character part enters view");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	let id4 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[unknown_mover_idx]).cframe.translation = Vec3::new(0.0, 0.0, -300.0).into();
	geom.draws[part_first_draw[unknown_mover_idx] as usize].center = Vec3::new(0.0, 0.0, -300.0);
	clip.record_delta(id3, id4, Some(vec![edit_for(unknown_mover_idx)]), scene.parts.len());
	geom.clip_geom_id = id4;
	verify(&clip, &scene, &geom, &[], "case 2a character part leaves view");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 2b: ForceField enters visible cell, then leaves.
	let id5 = next_clip_geom_id();
	{
		let p = Arc::make_mut(&mut scene.parts[unknown_mover_idx]);
		p.in_character = false;
		p.material = crate::cost::FORCEFIELD;
		p.cframe.translation = Vec3::new(1.0, 1.0, 1.0).into();
	}
	let fd_unk = part_first_draw[unknown_mover_idx] as usize;
	geom.draws[fd_unk].drawn_last = false;
	geom.draws[fd_unk].center = Vec3::new(1.0, 1.0, 1.0);
	clip.record_delta(id4, id5, Some(vec![edit_for(unknown_mover_idx)]), scene.parts.len());
	geom.clip_geom_id = id5;
	verify(&clip, &scene, &geom, &[], "case 2b ForceField enters view");

	let id6 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[unknown_mover_idx]).cframe.translation = Vec3::new(0.0, 0.0, -300.0).into();
	geom.draws[fd_unk].center = Vec3::new(0.0, 0.0, -300.0);
	clip.record_delta(id5, id6, Some(vec![edit_for(unknown_mover_idx)]), scene.parts.len());
	geom.clip_geom_id = id6;
	verify(&clip, &scene, &geom, &[], "case 2b ForceField leaves view");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 3: resize (growing part size) + material change keeping layout (Wood -> Slate).
	let id7 = next_clip_geom_id();
	let resize_idx = extra_start;
	Arc::make_mut(&mut scene.parts[resize_idx]).size = Vec3::new(4.0, 3.0, 2.0);
	Arc::make_mut(&mut scene.parts[extra_start + 1]).material = 800; // Slate
	clip.record_delta(id6, id7, Some(vec![edit_for(resize_idx), edit_for(extra_start + 1)]), scene.parts.len());
	geom.clip_geom_id = id7;
	verify(&clip, &scene, &geom, &[], "case 3 resize + material change");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 4: particle emitter in view (at same depth as pair 0), then gone.
	let pair0_depth = cam.depth(geom.draws[0].blend_point());
	verify(&clip, &scene, &geom, &[(0, 1.5, pair0_depth), (1, 0.8, pair0_depth)], "case 4 emitters in view");
	verify(&clip, &scene, &geom, &[], "case 4 emitters gone");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 7: two parts swap places in the list at the same part count.
	let id8 = next_clip_geom_id();
	let swap_a = extra_start;
	let swap_b = extra_start + 1;
	scene.parts.swap(swap_a, swap_b);
	let da = part_first_draw[swap_a] as usize;
	let db = part_first_draw[swap_b] as usize;
	let ca = geom.draws[da].center;
	geom.draws[da].center = geom.draws[db].center;
	geom.draws[db].center = ca;
	clip.record_delta(id7, id8, Some(vec![edit_for(swap_a), edit_for(swap_b)]), scene.parts.len());
	geom.clip_geom_id = id8;
	verify(&clip, &scene, &geom, &[], "case 7 swap two parts at same count");
	assert_eq!(clip.clip_stats().rebuilds, 0);

	// Case 5: going back to an earlier scene whose geometry comes from the shared table with an older id.
	let rebuilds_before_case5 = clip.clip_stats().rebuilds;
	geom.clip_geom_id = id0;
	verify(&clip, &scene, &geom, &[], "case 5 older id from shared table");
	assert_eq!(clip.clip_stats().rebuilds, rebuilds_before_case5 + 1, "older id must trigger clean rebuild");
	// Move forward to a new frame after returning from the older id.
	let id9 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[extra_start + 2]).cframe.translation.x += 0.75;
	geom.draws[part_first_draw[extra_start + 2] as usize].center.x += 0.75;
	clip.record_delta(id0, id9, Some(vec![edit_for(extra_start + 2)]), scene.parts.len());
	geom.clip_geom_id = id9;
	verify(&clip, &scene, &geom, &[], "case 5 delta after older id");
	assert_eq!(clip.clip_stats().rebuilds, rebuilds_before_case5 + 1);

	// Case 6a: a frame fails after its delta was recorded (`id9 -> id_failed` never rendered, next frame resets from `0`).
	let id_failed = next_clip_geom_id();
	clip.record_delta(id9, id_failed, Some(vec![edit_for(extra_start + 3)]), scene.parts.len());
	let id10 = next_clip_geom_id();
	Arc::make_mut(&mut scene.parts[extra_start + 3]).cframe.translation.x += 1.0;
	geom.draws[part_first_draw[extra_start + 3] as usize].center.x += 1.0;
	clip.record_delta(0, id10, None, scene.parts.len());
	geom.clip_geom_id = id10;
	let rebuilds_before_6a = clip.clip_stats().rebuilds;
	verify(&clip, &scene, &geom, &[], "case 6a recovery after failed frame");
	assert_eq!(clip.clip_stats().rebuilds, rebuilds_before_6a + 1);

	// Case 6b: more than 64 frames without a tie (70 consecutive deltas without calling sync_for), then a tied frame.
	// First test 70 empty-edit frames (hits MAX_DELTAS = 64 eviction without triggering edit_cap), then 70 1-edit
	// frames (hits edit_cap = 46 collapse); both must rebuild cleanly on the next tied frame.
	let mut cur_id = id10;
	for _ in 0..70 {
		let next_id = next_clip_geom_id();
		clip.record_delta(cur_id, next_id, Some(Vec::new()), scene.parts.len());
		cur_id = next_id;
	}
	assert_eq!(clip.clip_stats().queued_entries, 64, "70 zero-edit frames must stay capped at MAX_DELTAS=64");
	let rebuilds_before_6b = clip.clip_stats().rebuilds;
	geom.clip_geom_id = cur_id;
	verify(&clip, &scene, &geom, &[], "case 6b after >64 untied empty-edit frames");
	assert_eq!(clip.clip_stats().rebuilds, rebuilds_before_6b + 1, "evicted >64 chain must cleanly rebuild");

	let edit_cap = (scene.parts.len() / 2) + 16;
	let slider = extra_start + 4;
	let fd_slider = part_first_draw[slider] as usize;
	for _ in 0..70 {
		let next_id = next_clip_geom_id();
		Arc::make_mut(&mut scene.parts[slider]).cframe.translation.x += 0.05;
		geom.draws[fd_slider].center.x += 0.05;
		clip.record_delta(cur_id, next_id, Some(vec![edit_for(slider)]), scene.parts.len());
		let q = clip.clip_stats();
		assert!(q.queued_edits <= edit_cap, "queued_edits {} exceeded cap {edit_cap}", q.queued_edits);
		assert!(q.queued_entries <= 64);
		cur_id = next_id;
	}
	let rebuilds_before_6c = clip.clip_stats().rebuilds;
	geom.clip_geom_id = cur_id;
	verify(&clip, &scene, &geom, &[], "case 6c after >64 untied moving frames");
	assert_eq!(clip.clip_stats().rebuilds, rebuilds_before_6c + 1, "edit-cap collapsed chain must cleanly rebuild");
}
