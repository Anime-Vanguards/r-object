//! The order see-through things draw in where some of them lie at one distance from the camera, as recordings of a Roblox client show it
//! (`recorded_many_ties.txt`). They are listed cell by cell ([`Listed`]), and that list is sorted back to front by a sort that keeps ties
//! up to 32 things and turns many of them round from the 33rd on. So a pair's order also hangs on what else is in view, and can change
//! while the camera turns.

mod cells;
mod sort;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use glam::{Affine3A, IVec3, Vec3};
use parking_lot::{MappedMutexGuard, Mutex, MutexGuard};

use self::cells::{Cell, CellMap, PartCellIdx, PartThingIdx, SortScratch, box_distance_fast, flush_cells, world_box_fast};
use self::sort::{
	TREE_NONE, TreeNode, entry_id, entry_key, f32_desc_key, key_to_u32, pack_entry, sort_targeted, sort_u64, sort_u64_for_ranks, tree_invariant_for_edit,
};
pub use self::sort::{depth_desc_u32, desc_u32_f32_eq, sort_desc_keys_u64};
use super::culling::{Bounds, CLUSTER_CELL, Frustum};
use super::{DrawItem, camera::Camera, materials, prepared::PreparedGeometry};
use crate::scene::{Part, Scene};

/// Which way each face of a part looks, by `Enum.NormalId`.
const FACES: [Vec3; 6] = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z];

/// Maximum in-cell transparent edits patched incrementally into `base` before falling back to a single AVX2 gather.
const DIRTY_PATCH_LIMIT: usize = 128;

/// Sentinel cell index for a part with no contributing draws or non-finite bounds.
const NO_CELL: u32 = u32::MAX;

/// Sentinel `part_thing` values (`NO_THING` = none; `PART_HAS_UNKNOWN` = part has >=1 `Listing::Unknown` draw).
const NO_THING: u32 = u32::MAX;
const PART_HAS_UNKNOWN: u32 = u32::MAX - 1;

/// Bit in `part_thing[part]` marking a part with more than one listed draw in its cell (e.g. a part with Decals).
const MULTI_THING_BIT: u32 = 0x8000_0000;
/// Bit in `part_thing[part]` marking a single plain non-decal draw whose `middle` is always `(low + high) * 0.5`.
const PLAIN_MIDDLE_BIT: u32 = 0x4000_0000;
const THING_FLAGS_MASK: u32 = MULTI_THING_BIT | PLAIN_MIDDLE_BIT;
const THING_IDX_MASK: u32 = 0x3FFF_FFFF;

/// Bit in `draw_flags` marking a `Listing::Blended` draw (skipped when `coverage` is enabled).
const BLENDED_FLAG: u32 = 0x8000_0000;
const DRAW_MASK: u32 = 0x7FFF_FFFF;
/// Sentinel `draw_flags` value marking a lazily removed entry awaiting per-cell compaction.
const REMOVED_DRAW: u32 = u32::MAX;

/// One pending part mutation queued from `live_gpu` and applied lazily on the next view that has a tie.
#[derive(Clone, Copy)]
pub struct PendingEdit {
	pub part: u32,
	pub first_draw: u32,
	pub draw_count: u32,
	pub full: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EditKind {
	Full = 0,
	Auto = 1,
	Move = 2,
}

#[derive(Clone, Copy)]
struct QueuedEdit {
	part: u32,
	first_draw: u32,
	draw_count: u32,
	kind: EditKind,
}

/// Process-unique monotonic ID for clip-frame `PreparedGeometry` instances (`0` = unclipped or live).
pub fn next_clip_geom_id() -> u64 {
	static NEXT: AtomicU64 = AtomicU64::new(1);
	NEXT.fetch_add(1, AtomicOrdering::Relaxed)
}

struct ClipDeltaEntry {
	from_id: u64,
	to_id: u64,
	edits: Option<Vec<PendingEdit>>,
}

#[derive(Default)]
struct ClipDeltaQueue {
	entries: VecDeque<ClipDeltaEntry>,
	queued_edits: usize,
}

impl ClipDeltaQueue {
	fn push_back(&mut self, entry: ClipDeltaEntry) {
		self.queued_edits += entry.edits.as_ref().map_or(0, Vec::len);
		self.entries.push_back(entry);
	}

	fn pop_front(&mut self) -> Option<ClipDeltaEntry> {
		let entry = self.entries.pop_front()?;
		self.queued_edits -= entry.edits.as_ref().map_or(0, Vec::len);
		Some(entry)
	}

	fn clear(&mut self) {
		self.entries.clear();
		self.queued_edits = 0;
	}
}

/// Diagnostic counters for clip-kept [`Listed`] reuse and delta replay.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipListedStats {
	pub builds: u64,
	pub rebuilds: u64,
	pub applied_edits: u64,
	pub auto_move_edits: u64,
	pub auto_full_edits: u64,
	pub queued_entries: usize,
	pub queued_edits: usize,
	pub synced_id: u64,
}

#[derive(Default)]
struct ClipListedState {
	listed: Option<Listed>,
	synced_id: u64,
	builds: u64,
}

/// Thread-safe persistent [`Listed`] carrier for video clips (`ClipKept::new()`): `prepare_frame`
/// appends compact patch deltas on its ahead thread while `render_view` sequentially replays them
/// onto the kept `Listed` on the drawing thread without contending on the sort mutex.
#[derive(Default)]
pub struct ClipListed {
	deltas: Mutex<ClipDeltaQueue>,
	state: Mutex<ClipListedState>,
}

impl ClipListed {
	const MAX_DELTAS: usize = 64;
	const MAX_QUEUED_EDITS: usize = 65_536;

	/// Records a clip frame transition `from_id -> to_id` (`edits == None` marks a full layout rebuild).
	pub fn record_delta(&self, from_id: u64, to_id: u64, edits: Option<Vec<PendingEdit>>, part_count: usize) {
		let edit_cap = (part_count / 2).saturating_add(16).min(Self::MAX_QUEUED_EDITS);
		let incoming = edits.as_ref().map_or(0, Vec::len);
		let mut deltas = self.deltas.lock();
		if deltas.queued_edits.saturating_add(incoming) > edit_cap {
			// Cumulative queued edits exceed the rebuild threshold: release buffered edit vectors
			// and keep a single rebuild marker so untied clips stay bounded in memory.
			deltas.clear();
			deltas.push_back(ClipDeltaEntry { from_id, to_id, edits: None });
			return;
		}
		if deltas.entries.len() >= Self::MAX_DELTAS {
			deltas.pop_front();
		}
		deltas.push_back(ClipDeltaEntry { from_id, to_id, edits });
	}

	/// Synchronizes the clip's kept [`Listed`] to `casters` (replaying any contiguous patch chain or
	/// rebuilding if the layout changed) and returns a lock guard to it.
	pub fn sync_for(&self, scene: &Scene, casters: &PreparedGeometry) -> MappedMutexGuard<'_, Listed> {
		let target_id = casters.clip_geom_id;
		let mut state = self.state.lock();
		if state.listed.is_none() || target_id == 0 {
			if target_id != 0 {
				let mut deltas = self.deltas.lock();
				while deltas.entries.front().is_some_and(|entry| entry.to_id <= target_id) {
					deltas.pop_front();
				}
			}
			state.listed = Some(Listed::new_for(scene, casters, true));
			state.synced_id = target_id;
			state.builds += 1;
		} else if state.synced_id != target_id {
			let mut cursor = state.synced_id;
			let mut need_rebuild = false;
			let mut batch: Vec<PendingEdit> = Vec::new();
			{
				let mut deltas = self.deltas.lock();
				while deltas.entries.front().is_some_and(|entry| entry.to_id <= target_id) {
					let entry = deltas.pop_front().expect("checked front");
					if entry.to_id <= cursor {
						continue;
					}
					if entry.from_id == cursor {
						if !need_rebuild {
							if let Some(edits) = entry.edits {
								batch.extend(edits);
							} else {
								need_rebuild = true;
								batch.clear();
							}
						}
						cursor = entry.to_id;
					} else {
						need_rebuild = true;
						batch.clear();
					}
				}
			}
			if cursor != target_id {
				need_rebuild = true;
			}
			let listed = state.listed.as_mut().expect("checked is_some");
			if need_rebuild {
				listed.rebuild_from(scene, casters);
			} else if !batch.is_empty() {
				listed.record_clip_edits(batch.into_iter(), scene.parts.len());
				listed.apply_pending(scene, casters);
			}
			state.synced_id = target_id;
		}
		MutexGuard::map(state, |inner| inner.listed.as_mut().expect("initialized above"))
	}

	/// Snapshot of build, rebuild, edit, and queue counters for tests.
	#[doc(hidden)]
	pub fn clip_stats(&self) -> ClipListedStats {
		let state = self.state.lock();
		let deltas = self.deltas.lock();
		let (rebuilds, applied_edits, auto_move_edits, auto_full_edits) = state.listed.as_ref().map_or((0, 0, 0, 0), |listed| {
			(listed.scratch.rebuilds, listed.scratch.applied_edits, listed.scratch.auto_move_edits, listed.scratch.auto_full_edits)
		});
		ClipListedStats {
			builds: state.builds,
			rebuilds,
			applied_edits,
			auto_move_edits,
			auto_full_edits,
			queued_entries: deltas.entries.len(),
			queued_edits: deltas.queued_edits,
			synced_id: state.synced_id,
		}
	}

	/// Compares the currently kept [`Listed`] against a freshly constructed `Listed::new_for(scene, casters, true)`.
	#[doc(hidden)]
	pub fn diff_against_fresh(&self, scene: &Scene, casters: &PreparedGeometry) -> Result<(), String> {
		let state = self.state.lock();
		let Some(listed) = state.listed.as_ref() else {
			return Err("clip kept list is uninitialized".into());
		};
		listed.diff_against_fresh(scene, casters)
	}
}

/// A part's draw, or one of its Decals'.
#[derive(Clone, Copy)]
pub struct Thing {
	/// The draw's number among the scene's, and its part's among the parts
	pub draw: u32,
	pub part: u32,
	pub decal: bool,
	/// What its depth is taken at: the middle of its part's box, a Decal's the middle of the face it is on
	pub middle: Vec3,
	pub listing: Listing,
}

/// How a draw stands to the list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Listing {
	/// Not in it, though its part counts for its cell's box: what is opaque, with its Decals, and Glass, which draws in a pass of its own
	Beside,
	In,
	/// In it unless the view draws it by coverage, with the opaque parts (`DrawItem::write_depth`)
	Blended,
	/// Not recorded: a ForceField (one on a FileMesh that looks as SmoothPlastic too), an adornment, a character's part, a Decal on Glass
	Unknown,
}

impl Listing {
	fn of(draw: &DrawItem, part: &Part) -> Self {
		if !draw.transparent || draw.highlight_only || draw.glass || draw.with_glass {
			Self::Beside
		} else if part.adorned.is_some()
			|| part.in_character
			|| draw.drawn_last
			|| part.blends_opaque
			|| part.material == materials::GLASS
			|| part.material == crate::cost::FORCEFIELD
			|| part.own_material == Some(crate::cost::FORCEFIELD)
		{
			Self::Unknown
		} else if draw.write_depth {
			Self::Blended
		} else {
			Self::In
		}
	}
}

#[cfg(test)]
#[derive(Default, Debug, Clone, Copy)]
struct TestPathStats {
	still_hits: usize,
	tree_invariant_hits: usize,
	base_patch_sort_hits: usize,
	vis_gather_hits: usize,
	full_gather_hits: usize,
	bulk_sort_hits: usize,
	rebuild_hits: usize,
	unknown_early_returns: usize,
}

/// Reusable scratch and view-order cache owned by [`Listed`].
#[derive(Default)]
struct Scratch {
	cache_valid: bool,
	base_valid: bool,
	tree_valid: bool,
	cache_full_rank_ready: bool,
	cache_resolved_table_ready: bool,
	tree_root: u16,
	cache_cam: [u32; 6],
	cache_frustum: [u32; 24],
	cache_coverage: bool,
	cache_box_gen: u64,
	cache_struct_gen: u64,
	cache_thing_gen: u64,
	cache_has_emitters: bool,
	/// Snapshot of `f32_desc_key(depth)` from the last stationary visible gather (4 bytes/item, for tree-invariance checks).
	base_keys: Vec<i32>,
	/// Working packed `(key: i32, id: u32)` slice partitioned by [`sort_targeted`].
	work: Vec<u64>,
	prev_vis_cids: Vec<u32>,
	tree: Vec<TreeNode>,
	last_targets: Vec<i32>,
	vis_cells: Vec<(f32, f32, u32, u32)>,
	to_flush: Vec<u32>,
	targets: Vec<i32>,
	emitters: Vec<(usize, f32, f32)>,
	resolved: Vec<(u32, u64)>,
	rank_epoch: u32,
	rank_table: Vec<(u32, u64)>,
	sort_scratch: SortScratch,
	rebuilds: u64,
	applied_edits: u64,
	auto_move_edits: u64,
	auto_full_edits: u64,
	#[cfg(test)]
	stats: TestPathStats,
}

/// A scene's see-through parts and their Decals by the cells of the world their parts lie in ([`CLUSTER_CELL`]), in each cell in the order
/// they were made in, a part's Decals right after it. The same for every view of the scene: nothing here hangs on the camera.
///
/// Maintained incrementally in O(dirty) across live frames, with a per-view target-guided sort and static/tree-invariance caches so
/// reordering tied depths allocates nothing per frame.
pub struct Listed {
	live: bool,
	cells: Vec<Cell>,
	free_cells: Vec<u32>,
	cell_map: CellMap,
	active_cells: Vec<u32>,
	/// Per-part cell index (`u16` compact, auto-widened to `u32` at 65,535 cells); populated when `live == true`.
	part_cell: PartCellIdx,
	/// Per-part first thing index + flags (`u16` compact, auto-widened to `u32` at 16,382 things/cell).
	part_thing: PartThingIdx,
	/// Conservative 1-bit membership bitset: bit `p` is 1 whenever part `p` is an extreme or runner-up in its cell.
	part_ext: Vec<u64>,
	box_gen: u64,
	struct_gen: u64,
	thing_gen: u64,
	/// Deferred edits from `live_gpu` or `ClipListed`, flushed lazily only when a view actually ties.
	pending: Vec<QueuedEdit>,
	pending_buf: Vec<QueuedEdit>,
	pending_any_non_move: bool,
	next_dedup_at: usize,
	needs_rebuild: bool,
	/// Cells whose `draw_flags` hold `REMOVED_DRAW` entries awaiting single-pass compaction at the end of `apply_pending`.
	cells_to_compact: Vec<u32>,
	/// In-cell transparent updates since the last cached view (`(cell_id, thing_idx)`).
	dirty_in_cell: Vec<(u32, u32)>,
	dirty_overflow: bool,
	scratch: Scratch,
}

#[inline(always)]
fn cell_coord(place: Vec3) -> IVec3 {
	// CLUSTER_CELL = (128, 64, 128) are exact powers of 2, so multiplication by reciprocals is bit-exact in IEEE-754
	// across all 2^32 floats including subnormals and -0.0.
	const INV_CELL: Vec3 = Vec3::new(1.0 / CLUSTER_CELL.x, 1.0 / CLUSTER_CELL.y, 1.0 / CLUSTER_CELL.z);
	(place * INV_CELL).floor().as_ivec3()
}

#[inline(always)]
fn camera_bits(camera: &Camera) -> [u32; 6] {
	let z = Vec3::from(camera.world.matrix3.z_axis);
	[camera.eye.x.to_bits(), camera.eye.y.to_bits(), camera.eye.z.to_bits(), z.x.to_bits(), z.y.to_bits(), z.z.to_bits()]
}

#[inline(always)]
fn is_plain_middle(draw: &DrawItem, part: &Part, place: Vec3) -> bool {
	!draw.decal
		&& !draw.file_mesh
		&& part.skeleton.is_none()
		&& !matches!(part.geometry, crate::scene::Geometry::Special { .. })
		&& draw.center == place
}

#[inline(always)]
fn draw_middle(draw: &DrawItem, part: &Part, place: Vec3, low: Vec3, high: Vec3) -> Vec3 {
	// (what sorts by another point than its part's place, as a FileMesh does, keeps that one)
	let point = draw.blend_point();
	if point != place {
		point
	} else if draw.decal
		&& let Some(decal) = part.decals.get(draw.decal_order.2 as usize)
	{
		part.cframe.transform_point3(FACES.get(decal.face as usize).copied().unwrap_or(Vec3::ZERO) * part.size * 0.5)
	} else {
		(low + high) * 0.5
	}
}

#[inline(always)]
fn draw_skips(draw: &DrawItem, part: &Part, listing: Listing) -> bool {
	draw.finished || (part.adorned.is_some() && listing == Listing::Beside)
}

#[inline(always)]
fn part_world_bounds(part: &Part) -> (Vec3, Vec3, Vec3) {
	let (low, high) = world_box_fast(&part.cframe, part.size);
	(Vec3::from(part.cframe.translation), low, high)
}

#[inline(always)]
fn set_ext_bit(part_ext: &mut [u64], part_idx: usize) {
	part_ext[part_idx >> 6] |= 1u64 << (part_idx & 63);
}

#[inline(always)]
fn clear_ext_bit(part_ext: &mut [u64], part_idx: usize) {
	part_ext[part_idx >> 6] &= !(1u64 << (part_idx & 63));
}

#[inline(always)]
fn is_ext_bit(part_ext: &[u64], part_idx: usize) -> bool {
	(part_ext[part_idx >> 6] & (1u64 << (part_idx & 63))) != 0
}

impl Listed {
	/// Builds the scene's list; when `live` is true, keeps compact per-part indices (`~4` bytes/part) for O(dirty) live updates.
	pub fn new_for(scene: &Scene, geometry: &PreparedGeometry, live: bool) -> Self {
		let num_parts = scene.parts.len();
		let mut cells: Vec<Cell> = Vec::with_capacity(64);
		let mut cell_map = CellMap::with_capacity(128);
		let mut cell_last: Vec<(u32, u32)> = Vec::with_capacity(64);
		let mut staged: Vec<(u32, u32, Vec3)> = Vec::new();
		let mut part_cell = if live { PartCellIdx::new(num_parts) } else { PartCellIdx::empty() };
		let mut part_thing = if live { PartThingIdx::new(num_parts) } else { PartThingIdx::empty() };
		let mut part_ext = if live { vec![0u64; (num_parts + 63) >> 6] } else { Vec::new() };
		let mut last_part = u32::MAX;
		let mut last_part_cid = NO_CELL;
		let mut last_part_geom = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
		let mut last_coord = IVec3::splat(i32::MIN);
		let mut last_cid = NO_CELL;
		let mut last_part_unk = false;

		for (index, (draw, &owner)) in geometry.draws.iter().zip(&geometry.draw_parts).enumerate() {
			let part = &scene.parts[owner as usize];
			let listing = Listing::of(draw, part);
			if draw_skips(draw, part, listing) {
				continue;
			}
			let (place, low, high, cid) = if owner == last_part {
				if last_part_cid == NO_CELL {
					continue;
				}
				(last_part_geom.0, last_part_geom.1, last_part_geom.2, last_part_cid)
			} else {
				let (place, low, high) = part_world_bounds(part);
				last_part = owner;
				last_part_geom = (place, low, high);
				last_part_unk = false;
				if !(place.is_finite() & low.is_finite() & high.is_finite()) {
					last_part_cid = NO_CELL;
					continue;
				}
				let coord = cell_coord(place);
				let cid = if coord == last_coord && last_cid != NO_CELL {
					last_cid
				} else if let Some(existing) = cell_map.get(coord) {
					last_coord = coord;
					last_cid = existing;
					existing
				} else {
					let id = cells.len() as u32;
					cells.push(Cell::new(coord, low, high, owner));
					cell_last.push((0, 0));
					cell_map.insert(coord, id);
					last_coord = coord;
					last_cid = id;
					id
				};
				let cell = &mut cells[cid as usize];
				let first_time = !live || part_cell.get(owner as usize) == NO_CELL;
				if first_time {
					cell.member_count += 1;
					if live {
						if cell.member_count == 1 || cell.faces.expand_build(owner, low, high) {
							set_ext_bit(&mut part_ext, owner as usize);
						}
						part_cell.set(owner as usize, cid);
					} else {
						cell.faces.low = cell.faces.low.min(low);
						cell.faces.high = cell.faces.high.max(high);
					}
					cell.first = cell.first.min(owner);
				} else if live {
					last_part_unk = part_thing.get(owner as usize) == PART_HAS_UNKNOWN;
				}
				last_part_cid = cid;
				(place, low, high, cid)
			};

			let cell = &mut cells[cid as usize];
			match listing {
				Listing::Beside => {}
				Listing::Unknown => {
					if !last_part_unk {
						cell.unknown_count += 1;
						last_part_unk = true;
						if live {
							part_thing.set(owner as usize, PART_HAS_UNKNOWN);
						}
					}
				}
				Listing::In | Listing::Blended => {
					let blended = listing == Listing::Blended;
					if blended {
						cell.blended_count += 1;
					}
					let draw_id = index as u32;
					let pd = (owner << 1) | u32::from(draw.decal);
					let df = draw_id | if blended { BLENDED_FLAG } else { 0 };
					let tpos = cell.live_things;
					if tpos > 0 {
						let (last_pd, last_draw) = cell_last[cid as usize];
						if last_pd > pd || (last_pd == pd && last_draw > draw_id) {
							cell.things_dirty = true;
							cell.unsorted_tail = u16::MAX;
						}
					}
					cell_last[cid as usize] = (pd, draw_id);
					cell.live_things = tpos + 1;
					let plain = is_plain_middle(draw, part, place);
					if live {
						let cur = part_thing.get(owner as usize);
						if cur == NO_THING {
							part_thing.set(owner as usize, tpos | if plain { PLAIN_MIDDLE_BIT } else { 0 });
						} else {
							part_thing.set(owner as usize, (cur & !PLAIN_MIDDLE_BIT) | MULTI_THING_BIT);
						}
					}
					let middle = if plain { (low + high) * 0.5 } else { draw_middle(draw, part, place, low, high) };
					staged.push((cid, df, middle));
				}
			}
		}

		// Pass 2: exact-capacity per-cell allocation and linear scatter (zero reallocs, zero Vec doubling slack).
		for cell in &mut cells {
			if cell.live_things > 0 {
				let count = cell.live_things as usize;
				cell.reserve_exact_things(count);
				cell.live_things = 0;
			}
		}
		for (cid, df, middle) in staged {
			cells[cid as usize].push_thing(middle, df);
		}
		if cells.capacity() > cells.len() * 2 + 16 {
			cells.shrink_to_fit();
		}

		let mut active_cells = Vec::new();
		let mut sort_scratch = SortScratch::default();
		if !live {
			cells.retain(|cell| cell.unknown_count > 0 || cell.len > 0);
			cell_map = CellMap::empty();
			for (cid, cell) in cells.iter_mut().enumerate() {
				cell.active_pos = active_cells.len() as u32;
				active_cells.push(cid as u32);
				cell.faces.inner_low = cell.faces.low;
				cell.faces.inner_high = cell.faces.high;
				cell.sync_guard();
				cell.bounds = Bounds::new((cell.faces.low, cell.faces.high), Affine3A::IDENTITY);
				cell.bounds_dirty = false;
				if cell.things_dirty {
					cell.sort_things_with(&geometry.draws, &geometry.draw_parts, None, &mut sort_scratch);
				}
			}
		} else {
			for (cid, cell) in cells.iter_mut().enumerate() {
				cell.faces.inner_low = cell.faces.low;
				cell.faces.inner_high = cell.faces.high;
				cell.sync_guard();
				if cell.unknown_count > 0 || cell.len > 0 {
					cell.active_pos = active_cells.len() as u32;
					active_cells.push(cid as u32);
					cell.bounds = Bounds::new((cell.faces.low, cell.faces.high), Affine3A::IDENTITY);
					cell.bounds_dirty = false;
					if cell.things_dirty {
						cell.sort_things_with(&geometry.draws, &geometry.draw_parts, Some(&mut part_thing), &mut sort_scratch);
					}
				}
			}
		}

		Self {
			live,
			cells,
			free_cells: Vec::new(),
			cell_map,
			active_cells,
			part_cell,
			part_thing,
			part_ext,
			box_gen: 1,
			struct_gen: 1,
			thing_gen: 1,
			pending: Vec::new(),
			pending_buf: Vec::new(),
			pending_any_non_move: false,
			next_dedup_at: 0,
			needs_rebuild: false,
			cells_to_compact: Vec::new(),
			dirty_in_cell: Vec::new(),
			dirty_overflow: false,
			scratch: Scratch::default(),
		}
	}

	/// From where each draw's part stands, its box's corners and the draw.
	pub fn of(draws: impl Iterator<Item = (Vec3, [Vec3; 2], Thing)>) -> Self {
		let mut cells: Vec<Cell> = Vec::with_capacity(64);
		let mut cell_map = CellMap::with_capacity(64);
		let mut cell_staged: Vec<Vec<(u32, u32, Vec3)>> = Vec::with_capacity(64);
		let mut last_coord = IVec3::splat(i32::MIN);
		let mut last_cid = NO_CELL;
		for (place, [low, high], thing) in draws {
			if !(place.is_finite() & low.is_finite() & high.is_finite()) {
				continue;
			}
			let coord = cell_coord(place);
			let cid = if coord == last_coord && last_cid != NO_CELL {
				last_cid
			} else if let Some(existing) = cell_map.get(coord) {
				last_coord = coord;
				last_cid = existing;
				existing
			} else {
				let id = cells.len() as u32;
				cells.push(Cell::new(coord, low, high, thing.part));
				cell_staged.push(Vec::new());
				cell_map.insert(coord, id);
				last_coord = coord;
				last_cid = id;
				id
			};
			let cell = &mut cells[cid as usize];
			cell.faces.low = cell.faces.low.min(low);
			cell.faces.high = cell.faces.high.max(high);
			cell.first = cell.first.min(thing.part);
			match thing.listing {
				Listing::Beside => {}
				Listing::Unknown => cell.unknown_count += 1,
				Listing::In | Listing::Blended => {
					let blended = thing.listing == Listing::Blended;
					if blended {
						cell.blended_count += 1;
					}
					let pd = (thing.part << 1) | u32::from(thing.decal);
					let df = thing.draw | if blended { BLENDED_FLAG } else { 0 };
					let list = &mut cell_staged[cid as usize];
					if let Some(&(last_pd, last_df, _)) = list.last()
						&& (last_pd > pd || (last_pd == pd && (last_df & DRAW_MASK) > thing.draw))
					{
						cell.things_dirty = true;
					}
					list.push((pd, df, thing.middle));
				}
			}
		}
		for (cell, mut list) in cells.iter_mut().zip(cell_staged) {
			if list.is_empty() {
				continue;
			}
			if cell.things_dirty {
				list.sort_unstable_by_key(|&(pd, df, _)| (pd, df & DRAW_MASK));
				cell.things_dirty = false;
			}
			cell.reserve_exact_things(list.len());
			for (_, df, middle) in list {
				cell.push_thing(middle, df);
			}
		}
		cells.retain(|cell| cell.unknown_count > 0 || cell.len > 0);
		let mut active_cells = Vec::with_capacity(cells.len());
		for (cid, cell) in cells.iter_mut().enumerate() {
			cell.active_pos = active_cells.len() as u32;
			active_cells.push(cid as u32);
			cell.faces.inner_low = cell.faces.low;
			cell.faces.inner_high = cell.faces.high;
			cell.sync_guard();
			cell.bounds = Bounds::new((cell.faces.low, cell.faces.high), Affine3A::IDENTITY);
			cell.bounds_dirty = false;
		}
		Self {
			live: false,
			cells,
			free_cells: Vec::new(),
			cell_map: CellMap::empty(),
			active_cells,
			part_cell: PartCellIdx::empty(),
			part_thing: PartThingIdx::empty(),
			part_ext: Vec::new(),
			box_gen: 1,
			struct_gen: 1,
			thing_gen: 1,
			pending: Vec::new(),
			pending_buf: Vec::new(),
			pending_any_non_move: false,
			next_dedup_at: 0,
			needs_rebuild: false,
			cells_to_compact: Vec::new(),
			dirty_in_cell: Vec::new(),
			dirty_overflow: false,
			scratch: Scratch::default(),
		}
	}

	/// Queues part mutations from `live_gpu` in amortized O(1) per edit, costing nothing on frames where nothing ties.
	pub fn record_live_edits(&mut self, edits: impl Iterator<Item = PendingEdit>, part_count: usize) {
		self.record_queued_edits(
			edits.map(|edit| QueuedEdit {
				part: edit.part,
				first_draw: edit.first_draw,
				draw_count: edit.draw_count,
				kind: if edit.full { EditKind::Full } else { EditKind::Move },
			}),
			part_count,
		);
	}

	/// Queues patched clip-frame edits whose listing stability is checked automatically per part in `apply_pending`.
	fn record_clip_edits(&mut self, edits: impl Iterator<Item = PendingEdit>, part_count: usize) {
		self.record_queued_edits(
			edits.map(|edit| QueuedEdit {
				part: edit.part,
				first_draw: edit.first_draw,
				draw_count: edit.draw_count,
				kind: if edit.full { EditKind::Full } else { EditKind::Auto },
			}),
			part_count,
		);
	}

	fn record_queued_edits(&mut self, edits: impl Iterator<Item = QueuedEdit>, part_count: usize) {
		if self.needs_rebuild {
			return;
		}
		if !self.live || self.part_cell.len() != part_count {
			self.needs_rebuild = true;
			self.pending.clear();
			self.pending_any_non_move = false;
			self.next_dedup_at = 0;
			return;
		}
		let hint = edits.size_hint().0.min(part_count);
		if hint > 0 {
			self.pending.reserve(hint);
		}
		let full_limit = (part_count / 2).saturating_add(16);
		let dedup_floor = part_count.saturating_mul(2).saturating_add(64);
		if self.next_dedup_at == 0 {
			self.next_dedup_at = if self.pending_any_non_move { full_limit } else { dedup_floor };
		}
		for edit in edits {
			if let Some(last) = self.pending.last_mut()
				&& last.part == edit.part
			{
				if edit.kind < last.kind {
					*last = edit;
					if !self.pending_any_non_move {
						self.pending_any_non_move = true;
						self.next_dedup_at = self.next_dedup_at.min(full_limit).max(self.pending.len().saturating_add(1));
					}
				}
				continue;
			}
			if edit.kind != EditKind::Move && !self.pending_any_non_move {
				self.pending_any_non_move = true;
				self.next_dedup_at = self.next_dedup_at.min(full_limit).max(self.pending.len().saturating_add(1));
			}
			self.pending.push(edit);
			if self.pending.len() >= self.next_dedup_at {
				self.pending.sort_unstable_by_key(|e| (e.part, e.kind));
				let mut write = 0usize;
				let mut prev_part = u32::MAX;
				let mut full_count = 0usize;
				for read in 0..self.pending.len() {
					let e = self.pending[read];
					if e.part != prev_part {
						self.pending[write] = e;
						write += 1;
						prev_part = e.part;
						if e.kind == EditKind::Full {
							full_count += 1;
						}
					}
				}
				self.pending.truncate(write);
				if full_count >= full_limit {
					self.needs_rebuild = true;
					self.pending.clear();
					self.pending_any_non_move = false;
					self.next_dedup_at = 0;
					return;
				}
				// Exponentially raise the next dedup threshold so repeated pushes stay strictly amortized O(1).
				self.next_dedup_at = self.pending.len().saturating_mul(2).max(full_limit).max(64);
			}
		}
	}

	fn rebuild_from(&mut self, scene: &Scene, geometry: &PreparedGeometry) {
		let mut rebuilt = Self::new_for(scene, geometry, true);
		std::mem::swap(&mut rebuilt.scratch, &mut self.scratch);
		rebuilt.scratch.cache_valid = false;
		rebuilt.scratch.base_valid = false;
		rebuilt.scratch.tree_valid = false;
		rebuilt.scratch.cache_full_rank_ready = false;
		rebuilt.scratch.cache_resolved_table_ready = false;
		rebuilt.scratch.prev_vis_cids.clear();
		rebuilt.scratch.rebuilds += 1;
		#[cfg(test)]
		{
			rebuilt.scratch.stats.rebuild_hits += 1;
		}
		*self = rebuilt;
	}

	/// Checks whether `part_idx`'s current draws preserve its stored cell-listing state (allowing the O(1)
	/// move path without bumping `struct_gen` when a patched clip part only changed transform or size).
	#[inline]
	fn listing_matches_stored(&self, part_idx: usize, part: &Part, geometry: &PreparedGeometry, first_draw: usize, draw_count: usize) -> bool {
		let old_cid = self.part_cell.get(part_idx);
		if old_cid == NO_CELL {
			return false;
		}
		let tslot = self.part_thing.get(part_idx);
		let place = Vec3::from(part.cframe.translation);
		let mut any = false;
		let mut has_unknown = false;
		let mut listed_count = 0usize;
		let mut single_df = 0u32;
		let mut single_plain = false;
		for offset in 0..draw_count {
			let draw_idx = first_draw + offset;
			let draw = &geometry.draws[draw_idx];
			let listing = Listing::of(draw, part);
			if draw_skips(draw, part, listing) {
				continue;
			}
			any = true;
			match listing {
				Listing::Beside => {}
				Listing::Unknown => has_unknown = true,
				Listing::In | Listing::Blended => {
					listed_count += 1;
					if listed_count == 1 {
						single_df = (draw_idx as u32) | if listing == Listing::Blended { BLENDED_FLAG } else { 0 };
						single_plain = is_plain_middle(draw, part, place);
					}
				}
			}
		}
		if !any {
			return false;
		}
		if has_unknown {
			return tslot == PART_HAS_UNKNOWN;
		}
		if listed_count == 0 {
			return tslot == NO_THING;
		}
		if tslot >= PART_HAS_UNKNOWN {
			return false;
		}
		let start = (tslot & THING_IDX_MASK) as usize;
		let cell = &self.cells[old_cid as usize];
		if listed_count == 1 {
			if (tslot & MULTI_THING_BIT) != 0 || ((tslot & PLAIN_MIDDLE_BIT) != 0) != single_plain {
				return false;
			}
			return start < cell.len && cell.draw_flags[start] == single_df;
		}
		if (tslot & MULTI_THING_BIT) == 0 {
			return false;
		}
		let mut idx = start;
		for want_decal in [false, true] {
			for offset in 0..draw_count {
				let draw_idx = first_draw + offset;
				let draw = &geometry.draws[draw_idx];
				if draw.decal != want_decal {
					continue;
				}
				let listing = Listing::of(draw, part);
				if draw_skips(draw, part, listing) || !matches!(listing, Listing::In | Listing::Blended) {
					continue;
				}
				let expected_df = (draw_idx as u32) | if listing == Listing::Blended { BLENDED_FLAG } else { 0 };
				if idx >= cell.len || cell.draw_flags[idx] != expected_df {
					return false;
				}
				idx += 1;
			}
		}
		idx == start + listed_count
			&& (idx >= cell.len
				|| cell.draw_flags[idx] == REMOVED_DRAW
				|| geometry.draw_parts[(cell.draw_flags[idx] & DRAW_MASK) as usize] != part_idx as u32)
	}

	/// Applies any queued live or clip edits against the current `scene` and `geometry`.
	pub fn apply_pending(&mut self, scene: &Scene, geometry: &PreparedGeometry) {
		let part_count = scene.parts.len();
		if self.needs_rebuild
			|| (self.live && self.part_cell.len() != part_count)
			|| (self.live && self.cells.len() > part_count.max(64) * 2 + 64)
		{
			self.rebuild_from(scene, geometry);
			return;
		}
		if self.pending.is_empty() {
			return;
		}
		std::mem::swap(&mut self.pending, &mut self.pending_buf);
		let any_non_move = self.pending_any_non_move;
		self.pending_any_non_move = false;
		self.next_dedup_at = 0;

		if any_non_move && self.pending_buf.len() > 1 {
			// Ensure a stronger edit (`Full < Auto < Move`) wins for the same part.
			self.pending_buf.sort_unstable_by_key(|edit| (edit.part, edit.kind));
			let mut write = 0usize;
			let mut prev_part = u32::MAX;
			for read in 0..self.pending_buf.len() {
				let edit = self.pending_buf[read];
				if edit.part != prev_part {
					self.pending_buf[write] = edit;
					write += 1;
					prev_part = edit.part;
				}
			}
			self.pending_buf.truncate(write);
		}

		let count = self.pending_buf.len();
		let structural_limit = (part_count / 2).saturating_add(16);
		let mut structural_edits = 0usize;
		let mut batch_applied = 0u64;
		let mut batch_auto_move = 0u64;
		let mut batch_auto_full = 0u64;
		if count > DIRTY_PATCH_LIMIT {
			self.dirty_overflow = true;
			for idx in 0..count {
				let edit = self.pending_buf[idx];
				let p = edit.part as usize;
				let fd = edit.first_draw as usize;
				let dc = edit.draw_count as usize;
				match edit.kind {
					EditKind::Full => {
						self.update_part_full(p, scene, geometry, fd, dc);
						structural_edits += 1;
					}
					EditKind::Auto => {
						if self.listing_matches_stored(p, &scene.parts[p], geometry, fd, dc) {
							batch_auto_move += 1;
							if self.update_part_move::<false>(p, scene, geometry, fd, dc) {
								structural_edits += 1;
							}
						} else {
							batch_auto_full += 1;
							self.update_part_full(p, scene, geometry, fd, dc);
							structural_edits += 1;
						}
					}
					EditKind::Move => {
						if self.update_part_move::<false>(p, scene, geometry, fd, dc) {
							structural_edits += 1;
						}
					}
				}
				batch_applied += 1;
				if structural_edits >= structural_limit && idx + 1 < count {
					self.pending_buf.clear();
					self.cells_to_compact.clear();
					self.rebuild_from(scene, geometry);
					return;
				}
			}
		} else {
			for idx in 0..count {
				let edit = self.pending_buf[idx];
				let p = edit.part as usize;
				let fd = edit.first_draw as usize;
				let dc = edit.draw_count as usize;
				match edit.kind {
					EditKind::Full => {
						self.update_part_full(p, scene, geometry, fd, dc);
						structural_edits += 1;
					}
					EditKind::Auto => {
						if self.listing_matches_stored(p, &scene.parts[p], geometry, fd, dc) {
							batch_auto_move += 1;
							if self.update_part_move::<true>(p, scene, geometry, fd, dc) {
								structural_edits += 1;
							}
						} else {
							batch_auto_full += 1;
							self.update_part_full(p, scene, geometry, fd, dc);
							structural_edits += 1;
						}
					}
					EditKind::Move => {
						if self.update_part_move::<true>(p, scene, geometry, fd, dc) {
							structural_edits += 1;
						}
					}
				}
				batch_applied += 1;
				if structural_edits >= structural_limit && idx + 1 < count {
					self.pending_buf.clear();
					self.cells_to_compact.clear();
					self.rebuild_from(scene, geometry);
					return;
				}
			}
		}
		self.pending_buf.clear();

		// Single-pass compaction per cell that had removals during this batch (prevents quadratic cell crossings).
		if !self.cells_to_compact.is_empty() {
			for &cid in &self.cells_to_compact {
				self.cells[cid as usize].compact(&mut self.part_thing, &geometry.draw_parts);
			}
			self.cells_to_compact.clear();
		}

		// Cap total cell slots if parts flew across many transient cells.
		if self.cells.len() > part_count.max(64) * 2 + 64 {
			self.rebuild_from(scene, geometry);
			return;
		}
		self.scratch.applied_edits += batch_applied;
		self.scratch.auto_move_edits += batch_auto_move;
		self.scratch.auto_full_edits += batch_auto_full;
	}

	/// Incremental O(1) update of one part whose transform changed while its draw count and listings held.
	/// Returns `true` iff the part crossed a cell boundary or toggled finite <-> non-finite.
	#[inline]
	fn update_part_move<const TRACK_DIRTY: bool>(
		&mut self,
		part_idx: usize,
		scene: &Scene,
		geometry: &PreparedGeometry,
		first_draw: usize,
		draw_count: usize,
	) -> bool {
		let part = &scene.parts[part_idx];
		let (new_place, new_low, new_high) = part_world_bounds(part);
		let old_cid = self.part_cell.get(part_idx);

		if old_cid != NO_CELL {
			let cell = &mut self.cells[old_cid as usize];
			let finite = new_place.is_finite() & new_low.is_finite() & new_high.is_finite();
			if finite && cell_coord(new_place) == cell.coord {
				debug_assert_eq!(cell.guard_low, cell.faces.low.max(cell.faces.ext2_low));
				debug_assert_eq!(cell.guard_high, cell.faces.high.min(cell.faces.ext2_high));
				if !(new_low.cmpge(cell.guard_low).all() && new_high.cmple(cell.guard_high).all())
					|| is_ext_bit(&self.part_ext, part_idx)
				{
					let p_u32 = part_idx as u32;
					let (box_changed, entered_ext) = cell.faces.update_member_box(p_u32, new_low, new_high);
					cell.sync_guard();
					if entered_ext {
						set_ext_bit(&mut self.part_ext, part_idx);
					} else if !cell.faces.holds_part(p_u32) {
						clear_ext_bit(&mut self.part_ext, part_idx);
					}
					if box_changed {
						cell.bounds_dirty = true;
						if cell.active_pos != u32::MAX {
							self.box_gen += 1;
						}
					}
				}
				let tslot = self.part_thing.get(part_idx);
				if tslot < PART_HAS_UNKNOWN {
					if (tslot & THING_FLAGS_MASK) == PLAIN_MIDDLE_BIT {
						let idx = (tslot & THING_IDX_MASK) as usize;
						cell.set_middle(idx, (new_low + new_high) * 0.5);
						if TRACK_DIRTY && !self.dirty_overflow {
							if self.dirty_in_cell.len() < DIRTY_PATCH_LIMIT {
								self.dirty_in_cell.push((old_cid, idx as u32));
							} else {
								self.dirty_overflow = true;
							}
						}
						self.thing_gen += 1;
					} else {
						self.update_part_things_in_cell::<TRACK_DIRTY>(old_cid, part_idx, part, geometry, (new_place, new_low, new_high));
					}
				}
				return false;
			}
		}

		self.update_part_move_cross(part_idx, part, geometry, first_draw, draw_count, new_place, new_low, new_high)
	}

	/// Updates listed things of `part_idx` in-place without re-sorting `cell` (inserts append and removals mark,
	/// so `part_thing[part_idx]` always addresses `part_idx`'s contiguous draw slice until compaction/sort).
	#[inline]
	fn update_part_things_in_cell<const TRACK_DIRTY: bool>(
		&mut self,
		cid: u32,
		part_idx: usize,
		part: &Part,
		geometry: &PreparedGeometry,
		part_geom: (Vec3, Vec3, Vec3),
	) {
		let (place, low, high) = part_geom;
		let cell = &mut self.cells[cid as usize];
		let tslot = self.part_thing.get(part_idx);
		let mut idx = (tslot & THING_IDX_MASK) as usize;
		if (tslot & MULTI_THING_BIT) == 0 {
			let middle = if (tslot & PLAIN_MIDDLE_BIT) != 0 {
				(low + high) * 0.5
			} else {
				let draw_idx = (cell.draw_flags[idx] & DRAW_MASK) as usize;
				draw_middle(&geometry.draws[draw_idx], part, place, low, high)
			};
			cell.set_middle(idx, middle);
			if TRACK_DIRTY && !self.dirty_overflow {
				if self.dirty_in_cell.len() < DIRTY_PATCH_LIMIT {
					self.dirty_in_cell.push((cid, idx as u32));
				} else {
					self.dirty_overflow = true;
				}
			}
		} else {
			let p_u32 = part_idx as u32;
			while idx < cell.len {
				let df = cell.draw_flags[idx];
				if df == REMOVED_DRAW {
					break;
				}
				let draw_idx = (df & DRAW_MASK) as usize;
				if geometry.draw_parts[draw_idx] != p_u32 {
					break;
				}
				let middle = draw_middle(&geometry.draws[draw_idx], part, place, low, high);
				cell.set_middle(idx, middle);
				if TRACK_DIRTY && !self.dirty_overflow {
					if self.dirty_in_cell.len() < DIRTY_PATCH_LIMIT {
						self.dirty_in_cell.push((cid, idx as u32));
					} else {
						self.dirty_overflow = true;
					}
				}
				idx += 1;
			}
		}
		self.thing_gen += 1;
	}

	#[cold]
	#[allow(clippy::too_many_arguments)]
	fn update_part_move_cross(
		&mut self,
		part_idx: usize,
		part: &Part,
		geometry: &PreparedGeometry,
		first_draw: usize,
		draw_count: usize,
		new_place: Vec3,
		new_low: Vec3,
		new_high: Vec3,
	) -> bool {
		let finite = new_place.is_finite() & new_low.is_finite() & new_high.is_finite();
		let new_coord = finite.then(|| cell_coord(new_place));
		// Crossed cell boundary or toggled finite <-> non-finite: remove from old cell and insert into new cell.
		self.remove_part(part_idx, &geometry.draw_parts);
		if let Some(coord) = new_coord {
			self.insert_part(part_idx, part, &geometry.draws, &geometry.draw_parts, first_draw, draw_count, coord, new_place, new_low, new_high);
		}
		true
	}

	/// Full per-part update (listing, size, decals, material, or cell may all have changed).
	fn update_part_full(&mut self, part_idx: usize, scene: &Scene, geometry: &PreparedGeometry, first_draw: usize, draw_count: usize) {
		self.remove_part(part_idx, &geometry.draw_parts);
		let part = &scene.parts[part_idx];
		let (place, low, high) = part_world_bounds(part);
		if place.is_finite() & low.is_finite() & high.is_finite() {
			let coord = cell_coord(place);
			self.insert_part(part_idx, part, &geometry.draws, &geometry.draw_parts, first_draw, draw_count, coord, place, low, high);
		}
	}

	fn remove_part(&mut self, part_idx: usize, draw_parts: &[u32]) {
		let old_cid = self.part_cell.get(part_idx);
		if old_cid == NO_CELL {
			return;
		}
		clear_ext_bit(&mut self.part_ext, part_idx);
		let p_u32 = part_idx as u32;
		let tslot = self.part_thing.get(part_idx);
		let cell = &mut self.cells[old_cid as usize];
		cell.member_count = cell.member_count.saturating_sub(1);
		let emptied = cell.member_count == 0;
		if !emptied {
			if cell.faces.remove_member_extremes(p_u32) {
				cell.bounds_dirty = true;
			}
			cell.sync_guard();
			if cell.first == p_u32 {
				cell.first_dirty = true;
			}
		}

		if tslot == PART_HAS_UNKNOWN {
			cell.unknown_count = cell.unknown_count.saturating_sub(1);
			self.struct_gen += 1;
		} else if tslot != NO_THING {
			// Lazily mark this part's contiguous draws as removed in O(part_draws), compacted once at end of `apply_pending`.
			let mut idx = (tslot & THING_IDX_MASK) as usize;
			cell.first_removed = cell.first_removed.min(idx as u32);
			if (tslot & MULTI_THING_BIT) == 0 {
				let df = cell.draw_flags[idx];
				if (df & BLENDED_FLAG) != 0 {
					cell.blended_count = cell.blended_count.saturating_sub(1);
				}
				cell.draw_flags[idx] = REMOVED_DRAW;
				cell.live_things = cell.live_things.saturating_sub(1);
			} else {
				while idx < cell.len {
					let df = cell.draw_flags[idx];
					if df == REMOVED_DRAW || draw_parts[(df & DRAW_MASK) as usize] != p_u32 {
						break;
					}
					if (df & BLENDED_FLAG) != 0 {
						cell.blended_count = cell.blended_count.saturating_sub(1);
					}
					cell.draw_flags[idx] = REMOVED_DRAW;
					cell.live_things = cell.live_things.saturating_sub(1);
					idx += 1;
				}
			}
			if !emptied && !cell.needs_compact {
				cell.needs_compact = true;
				self.cells_to_compact.push(old_cid);
			}
			self.thing_gen += 1;
			self.struct_gen += 1;
		}

		if cell.active_pos != u32::MAX {
			self.box_gen += 1;
			if cell.unknown_count == 0 && cell.live_things == 0 {
				let apos = cell.active_pos as usize;
				cell.active_pos = u32::MAX;
				let last_active = *self.active_cells.last().expect("active cell present");
				self.active_cells.swap_remove(apos);
				if apos < self.active_cells.len() {
					self.cells[last_active as usize].active_pos = apos as u32;
				}
				self.struct_gen += 1;
			}
		}

		if emptied {
			let coord = self.cells[old_cid as usize].coord;
			self.cell_map.remove(coord);
			self.cells[old_cid as usize].clear_dead();
			self.free_cells.push(old_cid);
		}

		self.part_cell.set(part_idx, NO_CELL);
		self.part_thing.set(part_idx, NO_THING);
	}

	#[allow(clippy::too_many_arguments)]
	fn insert_part(
		&mut self,
		part_idx: usize,
		part: &Part,
		draws: &[DrawItem],
		draw_parts: &[u32],
		first_draw: usize,
		draw_count: usize,
		coord: IVec3,
		place: Vec3,
		low: Vec3,
		high: Vec3,
	) {
		let mut any = false;
		let mut has_unknown = false;
		for offset in 0..draw_count {
			let draw = &draws[first_draw + offset];
			let listing = Listing::of(draw, part);
			if !draw_skips(draw, part, listing) {
				any = true;
				if listing == Listing::Unknown {
					has_unknown = true;
				}
			}
		}
		if !any {
			return;
		}
		let p_u32 = part_idx as u32;
		let cid = if let Some(id) = self.cell_map.get(coord) {
			id
		} else if let Some(reused) = self.free_cells.pop() {
			self.cells[reused as usize].reset_for(coord, low, high, p_u32);
			self.cell_map.insert(coord, reused);
			reused
		} else {
			let id = self.cells.len() as u32;
			self.cells.push(Cell::new(coord, low, high, p_u32));
			self.cell_map.insert(coord, id);
			id
		};
		let cell = &mut self.cells[cid as usize];
		let was_empty = cell.member_count == 0;
		cell.member_count += 1;
		if was_empty {
			cell.faces = self::cells::FaceExtremes::single(p_u32, low, high);
			cell.sync_guard();
			cell.bounds_dirty = true;
			cell.first = p_u32;
			cell.first_dirty = false;
			set_ext_bit(&mut self.part_ext, part_idx);
		} else {
			let (box_changed, entered_ext) = cell.faces.insert_member_box(p_u32, low, high);
			cell.sync_guard();
			if entered_ext {
				set_ext_bit(&mut self.part_ext, part_idx);
			}
			if box_changed {
				cell.bounds_dirty = true;
			}
			if !cell.first_dirty {
				cell.first = cell.first.min(p_u32);
			}
		}
		self.part_cell.set(part_idx, cid);

		if has_unknown {
			cell.unknown_count += 1;
			self.part_thing.set(part_idx, PART_HAS_UNKNOWN);
			self.struct_gen += 1;
		} else {
			let mut thing_slot = NO_THING;
			for want_decal in [false, true] {
				for offset in 0..draw_count {
					let draw_idx = first_draw + offset;
					let draw = &draws[draw_idx];
					if draw.decal != want_decal {
						continue;
					}
					let listing = Listing::of(draw, part);
					if draw_skips(draw, part, listing) {
						continue;
					}
					if matches!(listing, Listing::In | Listing::Blended) {
						let blended = listing == Listing::Blended;
						if blended {
							cell.blended_count += 1;
						}
						let draw_u32 = draw_idx as u32;
						let pd = (p_u32 << 1) | u32::from(draw.decal);
						let df = draw_u32 | if blended { BLENDED_FLAG } else { 0 };
						if cell.things_dirty {
							cell.unsorted_tail = if cell.unsorted_tail < 8 { cell.unsorted_tail + 1 } else { u16::MAX };
						} else if cell.needs_compact {
							cell.things_dirty = true;
							cell.unsorted_tail = 1;
						} else if cell.len > 0 {
							let prev_did = cell.draw_flags[cell.len - 1] & DRAW_MASK;
							let prev_pd = (draw_parts[prev_did as usize] << 1) | u32::from(draws[prev_did as usize].decal);
							if prev_pd > pd || (prev_pd == pd && prev_did > draw_u32) {
								cell.things_dirty = true;
								cell.unsorted_tail = 1;
							}
						}
						let tpos = cell.len as u32;
						let plain = is_plain_middle(draw, part, place);
						if thing_slot == NO_THING {
							thing_slot = tpos | if plain { PLAIN_MIDDLE_BIT } else { 0 };
						} else {
							thing_slot = (thing_slot & !PLAIN_MIDDLE_BIT) | MULTI_THING_BIT;
						}
						let middle = if plain { (low + high) * 0.5 } else { draw_middle(draw, part, place, low, high) };
						cell.push_thing(middle, df);
					}
				}
			}
			self.part_thing.set(part_idx, thing_slot);
			if thing_slot != NO_THING {
				self.thing_gen += 1;
				self.struct_gen += 1;
			}
		}

		if (cell.unknown_count > 0 || cell.live_things > 0) && cell.active_pos == u32::MAX {
			cell.active_pos = self.active_cells.len() as u32;
			self.active_cells.push(cid);
			cell.bounds_dirty = true;
			self.struct_gen += 1;
		}
		if cell.active_pos != u32::MAX {
			self.box_gen += 1;
		}
	}

	/// Where everything listed comes in a view's order, the scene's `draws` by their numbers and after them its ParticleEmitters by theirs.
	/// The cells whose boxes the view meets go into the list first, the nearest to the camera before the others (of two as near the one
	/// that holds the first part made), each with all its things, those out of view too. Then come the emitters in view (`emitters`: each
	/// one's number, how far its box is from the camera, and its depth), the nearest first again. None where a cell in view holds
	/// something no recording has.
	pub fn places(&self, camera: &Camera, frustum: &Frustum, coverage: bool, draws: usize, mut emitters: Vec<(usize, f32, f32)>) -> Option<Vec<usize>> {
		let mut vis: Vec<(f32, u32, usize)> = Vec::new();
		for &cid in &self.active_cells {
			let cell = &self.cells[cid as usize];
			let bounds = if cell.bounds_dirty { Bounds::new((cell.faces.low, cell.faces.high), Affine3A::IDENTITY) } else { cell.bounds };
			if frustum.intersects(bounds) {
				if cell.unknown_count > 0 {
					return None;
				}
				vis.push((box_distance_fast(camera.eye, cell.faces.low, cell.faces.high), cell.first, cid as usize));
			}
		}
		vis.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
		let total_things: usize = vis
			.iter()
			.map(|&(_, _, cid)| {
				let cell = &self.cells[cid];
				if coverage { cell.len - cell.blended_count as usize } else { cell.len }
			})
			.sum();
		let count = draws + emitters.iter().map(|&(emitter, ..)| emitter + 1).max().unwrap_or(0);
		let total_len = total_things + emitters.len();
		let mut items = vec![0u64; total_len];
		let eye = camera.eye;
		let fwd = -Vec3::from(camera.world.matrix3.z_axis);
		let mut cursor = 0usize;
		for &(_, _, cid) in &vis {
			cursor += self.cells[cid].gather_packed(coverage, eye, fwd, &mut items[cursor..]);
		}
		emitters.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
		for (emitter, _, depth) in emitters {
			items[cursor] = pack_entry(f32_desc_key(depth), (draws + emitter) as u32);
			cursor += 1;
		}
		debug_assert_eq!(cursor, total_len);
		sort_u64(&mut items);
		let mut places = vec![usize::MAX; count];
		for (place, &entry) in items.iter().enumerate() {
			places[entry_id(entry) as usize] = place;
		}
		Some(places)
	}

	/// Reorders only the pre-identified tied runs (`tied_runs`) of `transparent` in place to match [`Listed::places`]
	/// bit-for-bit, skipping all untied subranges of the sort and allocating nothing per frame.
	#[allow(clippy::too_many_arguments)]
	pub fn reorder_tied<T>(
		&mut self,
		scene: &Scene,
		casters: &PreparedGeometry,
		camera: &Camera,
		frustum: &Frustum,
		coverage: bool,
		draws_len: usize,
		emitters: impl Iterator<Item = (usize, f32, f32)>,
		transparent: &mut [T],
		tied_runs: &[Range<usize>],
		id_of: impl Fn(&T) -> Option<usize>,
	) {
		if tied_runs.is_empty() {
			return;
		}
		self.scratch.emitters.clear();
		self.scratch.emitters.extend(emitters);
		let has_emitters = !self.scratch.emitters.is_empty();

		let cam_bits = camera_bits(camera);
		let frustum_bits = frustum.bits();
		let same_cam_struct = self.scratch.cache_valid
			&& !has_emitters
			&& !self.scratch.cache_has_emitters
			&& self.scratch.cache_cam == cam_bits
			&& self.scratch.cache_frustum == frustum_bits
			&& self.scratch.cache_coverage == coverage
			&& self.scratch.cache_struct_gen == self.struct_gen;

		// Fast path 1a: camera, boxes, structure, and listed things all unchanged and `rank_table`
		// already holds the complete visible order -> skip target extraction, sort, and table rebuild.
		if same_cam_struct
			&& self.scratch.cache_box_gen == self.box_gen
			&& self.scratch.cache_thing_gen == self.thing_gen
			&& self.scratch.cache_full_rank_ready
		{
			#[cfg(test)]
			{
				self.scratch.stats.still_hits += 1;
			}
			lay_over_from_table(&self.scratch.rank_table, self.scratch.rank_epoch, transparent, tied_runs, &id_of);
			return;
		}

		// High-tie scenes skip per-item target extraction and `sort_targeted` binary searches, running a
		// single partition-only sort straight into `rank_table` while keeping sparse tree invariance for low-tie live views.
		let tied_items: usize = tied_runs.iter().map(|r| r.len()).sum();
		let bulk_eager = tied_runs.len() >= 128 || (!self.live && tied_runs.len() >= 32);

		if bulk_eager {
			let any_tied_id = tied_runs.iter().any(|run| transparent[run.clone()].iter().any(|item| id_of(item).is_some()));
			if !any_tied_id {
				return;
			}
		} else {
			if has_emitters {
				// Sort emitters once by ID so tied-target depth lookup is O(log E) instead of O(ties * E).
				self.scratch.emitters.sort_unstable_by_key(|&(em, _, _)| em);
			}

			// Collect the exact unique `f32_desc_key(depth)` values of all tied items so the sort only descends into their branches.
			self.scratch.targets.clear();
			let mut any_tied_id = false;
			for run in tied_runs {
				for item in &transparent[run.clone()] {
					let Some(id) = id_of(item) else { continue };
					any_tied_id = true;
					if id < draws_len {
						let draw = &casters.draws[id];
						let owner = casters.draw_parts[id] as usize;
						let part = &scene.parts[owner];
						let (place, low, high) = part_world_bounds(part);
						if !place.is_finite() || !low.is_finite() || !high.is_finite() {
							continue;
						}
						let middle = draw_middle(draw, part, place, low, high);
						self.scratch.targets.push(f32_desc_key(camera.depth(middle)));
					} else {
						let em_idx = id - draws_len;
						let mut pos = self.scratch.emitters.partition_point(|&(em, _, _)| em < em_idx);
						while pos < self.scratch.emitters.len() && self.scratch.emitters[pos].0 == em_idx {
							self.scratch.targets.push(f32_desc_key(self.scratch.emitters[pos].2));
							pos += 1;
						}
					}
				}
			}
			if !any_tied_id {
				return;
			}
			self.scratch.targets.sort_unstable();
			self.scratch.targets.dedup();

			// Fast path 1b: sparse camera, boxes, listed things and tied targets all unchanged -> reuse last ranks.
			if same_cam_struct
				&& self.scratch.cache_box_gen == self.box_gen
				&& self.scratch.cache_thing_gen == self.thing_gen
				&& self.scratch.last_targets == self.scratch.targets
			{
				#[cfg(test)]
				{
					self.scratch.stats.still_hits += 1;
				}
				lay_over_tied(&mut self.scratch, transparent, tied_runs, &id_of);
				return;
			}
		}

		// Recompute visible cells when camera, boxes or structure changed.
		// Invariant: we NEVER exit this loop until `to_flush` is empty, so no cell in view can still change
		// visibility or trade places with any other cell.
		let mut vis_unchanged = same_cam_struct && self.scratch.cache_box_gen == self.box_gen;
		if !vis_unchanged {
			for &cid in &self.active_cells {
				let cell = &mut self.cells[cid as usize];
				if cell.things_dirty {
					let pt = self.live.then_some(&mut self.part_thing);
					cell.fixup_dirty_things(&casters.draws, &casters.draw_parts, pt, &mut self.scratch.sort_scratch);
				}
			}

			loop {
				self.scratch.vis_cells.clear();
				self.scratch.to_flush.clear();
				for &cid in &self.active_cells {
					let cell = &mut self.cells[cid as usize];
					if !cell.faces.box_dirty {
						let bounds = cell.ensure_bounds();
						if frustum.intersects(bounds) {
							if cell.unknown_count > 0 {
								self.scratch.cache_valid = false;
								self.scratch.base_valid = false;
								self.scratch.cache_full_rank_ready = false;
								self.scratch.cache_resolved_table_ready = false;
								#[cfg(test)]
								{
									self.scratch.stats.unknown_early_returns += 1;
								}
								return;
							}
							if cell.first_dirty {
								self.scratch.to_flush.push(cid);
							}
							let d = box_distance_fast(camera.eye, cell.faces.low, cell.faces.high);
							self.scratch.vis_cells.push((d, d, cell.first, cid));
						}
					} else if frustum.strictly_outside_box(cell.faces.low, cell.faces.high) {
						// Guaranteed outside frustum for every sub-box of `[low, high]`; no flush needed.
						continue;
					} else if cell.faces.inner_valid && frustum.strictly_intersects_box(cell.faces.inner_low, cell.faces.inner_high) {
						// Guaranteed inside frustum for every super-box of `[inner_low, inner_high]`.
						if cell.unknown_count > 0 {
							self.scratch.cache_valid = false;
							self.scratch.base_valid = false;
							self.scratch.cache_full_rank_ready = false;
							self.scratch.cache_resolved_table_ready = false;
							#[cfg(test)]
							{
								self.scratch.stats.unknown_early_returns += 1;
							}
							return;
						}
						if cell.first_dirty {
							self.scratch.to_flush.push(cid);
						}
						let d_lo = box_distance_fast(camera.eye, cell.faces.low, cell.faces.high);
						let d_hi = box_distance_fast(camera.eye, cell.faces.inner_low, cell.faces.inner_high);
						self.scratch.vis_cells.push((d_lo, d_hi.max(d_lo), cell.first, cid));
					} else {
						// Straddles frustum boundary or lost inner bound -> must flush exact box.
						self.scratch.to_flush.push(cid);
					}
				}
				self.scratch.vis_cells.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));

				// Check interval overlap on EVERY pass so a cell newly added after an earlier flush is always
				// compared against every cell still `box_dirty`.
				let mut max_hi = f32::NEG_INFINITY;
				let mut max_hi_cid = NO_CELL;
				for (i, &(d_lo, d_hi, _, cid)) in self.scratch.vis_cells.iter().enumerate() {
					let limit = max_hi + 1e-4 * (max_hi.abs() + 1.0);
					if i > 0 && !matches!(d_lo.partial_cmp(&limit), Some(std::cmp::Ordering::Greater)) {
						let prev_dirty = max_hi_cid != NO_CELL
							&& (self.cells[max_hi_cid as usize].faces.box_dirty || self.cells[max_hi_cid as usize].first_dirty);
						let curr_dirty = self.cells[cid as usize].faces.box_dirty || self.cells[cid as usize].first_dirty;
						if prev_dirty {
							self.scratch.to_flush.push(max_hi_cid);
						}
						if curr_dirty {
							self.scratch.to_flush.push(cid);
						}
					}
					if d_hi > max_hi {
						max_hi = d_hi;
						max_hi_cid = cid;
					}
				}

				if self.scratch.to_flush.is_empty() {
					break;
				}
				self.scratch.to_flush.sort_unstable();
				self.scratch.to_flush.dedup();
				let flush_list = std::mem::take(&mut self.scratch.to_flush);
				let part_ext = &mut self.part_ext;
				flush_cells(&mut self.cells, &self.part_cell, scene, &flush_list, |p| {
					set_ext_bit(part_ext, p as usize);
				});
				self.scratch.to_flush = flush_list;
			}

			if same_cam_struct
				&& self.scratch.vis_cells.len() == self.scratch.prev_vis_cids.len()
				&& self.scratch.vis_cells.iter().zip(&self.scratch.prev_vis_cids).all(|(a, &b)| a.3 == b)
			{
				vis_unchanged = true;
				self.scratch.cache_box_gen = self.box_gen;
			}
		}

		let eye = camera.eye;
		let fwd = -Vec3::from(camera.world.matrix3.z_axis);

		let mut can_patch_base = !bulk_eager && vis_unchanged && self.scratch.base_valid && !self.dirty_overflow;
		if can_patch_base && coverage {
			for &(cid, _) in &self.dirty_in_cell {
				let cell = &self.cells[cid as usize];
				if cell.base_offset != u32::MAX && cell.blended_count > 0 {
					can_patch_base = false;
					break;
				}
			}
		}

		if can_patch_base {
			let mut tree_invariant = self.scratch.tree_valid && self.scratch.last_targets == self.scratch.targets;

			for &(cid, tidx) in &self.dirty_in_cell {
				let cell = &self.cells[cid as usize];
				let bo = cell.base_offset;
				if bo == u32::MAX {
					continue;
				}
				let bpos = (bo + tidx) as usize;
				let m = cell.get_middle(tidx as usize);
				let new_key = f32_desc_key(((m.x - eye.x) * fwd.x + (m.y - eye.y) * fwd.y) + (m.z - eye.z) * fwd.z);
				let old_key = self.scratch.base_keys[bpos];
				if new_key != old_key {
					let id = cell.draw_flags[tidx as usize] & DRAW_MASK;
					self.scratch.base_keys[bpos] = new_key;
					if tree_invariant
						&& !tree_invariant_for_edit(&self.scratch.tree, self.scratch.tree_root, &self.scratch.last_targets, id, old_key, new_key)
					{
						tree_invariant = false;
					}
				}
			}
			self.dirty_in_cell.clear();
			self.scratch.cache_thing_gen = self.thing_gen;

			// Multi-level tree-path invariance: no moved thing altered any visited pivot sample, crossed any visited
			// pivot on a target branch, or entered/left a target key inside a leaf.
			if tree_invariant {
				#[cfg(test)]
				{
					self.scratch.stats.tree_invariant_hits += 1;
				}
				lay_over_tied(&mut self.scratch, transparent, tied_runs, &id_of);
				return;
			}

			#[cfg(test)]
			{
				self.scratch.stats.base_patch_sort_hits += 1;
			}
			let total_len = self.scratch.base_keys.len();
			self.scratch.work.resize(total_len, 0);
			let mut cursor = 0usize;
			for &cid in &self.scratch.prev_vis_cids {
				cursor += self.cells[cid as usize].gather_packed(coverage, eye, fwd, &mut self.scratch.work[cursor..]);
			}
			debug_assert_eq!(cursor, total_len);
		} else if vis_unchanged && !self.scratch.prev_vis_cids.is_empty() {
			#[cfg(test)]
			{
				self.scratch.stats.vis_gather_hits += 1;
			}
			// Same visible cells, >DIRTY_PATCH_LIMIT movers or `base_keys` skipped: AVX2 packed gather directly into `work`.
			let want_base = !bulk_eager && !self.dirty_overflow;
			self.dirty_in_cell.clear();
			self.dirty_overflow = false;
			let total_len: usize = self
				.scratch
				.prev_vis_cids
				.iter()
				.map(|&cid| {
					let cell = &self.cells[cid as usize];
					if coverage { cell.len - cell.blended_count as usize } else { cell.len }
				})
				.sum();
			self.scratch.work.resize(total_len, 0);
			let mut cursor = 0usize;
			for &cid in &self.scratch.prev_vis_cids {
				let cell = &mut self.cells[cid as usize];
				cell.base_offset = cursor as u32;
				cursor += cell.gather_packed(coverage, eye, fwd, &mut self.scratch.work[cursor..]);
			}
			debug_assert_eq!(cursor, total_len);
			if want_base {
				self.scratch.base_keys.clear();
				self.scratch.base_keys.extend(self.scratch.work.iter().map(|&e| entry_key(e)));
				self.scratch.base_valid = true;
			} else {
				self.scratch.base_valid = false;
			}
			self.scratch.cache_thing_gen = self.thing_gen;
		} else {
			#[cfg(test)]
			{
				self.scratch.stats.full_gather_hits += 1;
			}
			// Full packed gather directly into `work` (skip `base_keys` while camera moves, in bulk mode, or >DIRTY_PATCH_LIMIT movers).
			let cam_moving = self.scratch.cache_valid && self.scratch.cache_cam != cam_bits;
			let want_base = !bulk_eager && !cam_moving && !has_emitters && !self.dirty_overflow;
			self.dirty_in_cell.clear();
			self.dirty_overflow = false;
			for &cid in &self.scratch.prev_vis_cids {
				self.cells[cid as usize].base_offset = u32::MAX;
			}
			self.scratch.prev_vis_cids.clear();
			let mut total_things = 0usize;
			for &(_, _, _, cid) in &self.scratch.vis_cells {
				self.scratch.prev_vis_cids.push(cid);
				let cell = &self.cells[cid as usize];
				total_things += if coverage { cell.len - cell.blended_count as usize } else { cell.len };
			}
			let total_len = total_things + self.scratch.emitters.len();
			self.scratch.work.resize(total_len, 0);
			let mut cursor = 0usize;
			for &(_, _, _, cid) in &self.scratch.vis_cells {
				let cell = &mut self.cells[cid as usize];
				cell.base_offset = cursor as u32;
				cursor += cell.gather_packed(coverage, eye, fwd, &mut self.scratch.work[cursor..]);
			}
			if has_emitters {
				self.scratch.emitters.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
				for &(emitter, _, depth) in &self.scratch.emitters {
					self.scratch.work[cursor] = pack_entry(f32_desc_key(depth), (draws_len + emitter) as u32);
					cursor += 1;
				}
			}
			debug_assert_eq!(cursor, total_len);
			if want_base {
				self.scratch.base_keys.clear();
				self.scratch.base_keys.extend(self.scratch.work.iter().map(|&e| entry_key(e)));
				self.scratch.base_valid = true;
			} else {
				self.scratch.base_valid = false;
			}
			self.scratch.cache_valid = true;
			self.scratch.cache_cam = cam_bits;
			self.scratch.cache_frustum = frustum_bits;
			self.scratch.cache_coverage = coverage;
			self.scratch.cache_box_gen = self.box_gen;
			self.scratch.cache_struct_gen = self.struct_gen;
			self.scratch.cache_thing_gen = self.thing_gen;
			self.scratch.cache_has_emitters = has_emitters;
		}

		let total_len = self.scratch.work.len();
		let use_bulk = bulk_eager || (tied_runs.len() >= 32 && tied_items.saturating_mul(4) >= total_len);
		if use_bulk {
			#[cfg(test)]
			{
				self.scratch.stats.bulk_sort_hits += 1;
			}
			self.scratch.resolved.clear();
			self.scratch.tree.clear();
			self.scratch.tree_valid = false;
			self.scratch.tree_root = TREE_NONE;
			self.scratch.cache_resolved_table_ready = false;
			if total_len > 0 {
				sort_u64_for_ranks(&mut self.scratch.work);
				fill_rank_table_from_work(&mut self.scratch);
				self.scratch.cache_full_rank_ready = !has_emitters;
				lay_over_from_table(&self.scratch.rank_table, self.scratch.rank_epoch, transparent, tied_runs, &id_of);
			} else {
				self.scratch.cache_full_rank_ready = false;
				lay_over_runs(transparent, tied_runs, |item| if id_of(item).is_some() { u64::MAX } else { 0u64 });
			}
			return;
		}

		self.scratch.resolved.clear();
		self.scratch.tree.clear();
		self.scratch.tree_valid = false;
		self.scratch.tree_root = TREE_NONE;
		self.scratch.cache_full_rank_ready = false;
		self.scratch.cache_resolved_table_ready = false;
		if !self.scratch.targets.is_empty() && total_len > 0 {
			let mut tree_ok = self.scratch.base_valid;
			let root = sort_targeted(
				&mut self.scratch.work,
				0,
				&self.scratch.targets,
				total_len,
				&mut self.scratch.resolved,
				&mut self.scratch.tree,
				&mut tree_ok,
			);
			self.scratch.tree_valid = tree_ok;
			self.scratch.tree_root = root;
			if self.scratch.resolved.len() <= 64 {
				// Keep the largest rank if any id ever appeared twice (matching `places[thing] = place` in ascending order).
				self.scratch.resolved.sort_unstable_by_key(|&(id, rank)| (id, rank));
				let mut write = 0usize;
				let len = self.scratch.resolved.len();
				for i in 0..len {
					if i + 1 == len || self.scratch.resolved[i].0 != self.scratch.resolved[i + 1].0 {
						self.scratch.resolved[write] = self.scratch.resolved[i];
						write += 1;
					}
				}
				self.scratch.resolved.truncate(write);
			}
		}
		self.scratch.last_targets.clear();
		self.scratch.last_targets.extend_from_slice(&self.scratch.targets);
		lay_over_tied(&mut self.scratch, transparent, tied_runs, &id_of);
	}

	/// Current heap bytes held by the list (for tests and memory accounting).
	#[doc(hidden)]
	pub fn heap_bytes(&self) -> usize {
		self.part_cell.heap_bytes()
			+ self.part_thing.heap_bytes()
			+ self.part_ext.capacity() * std::mem::size_of::<u64>()
			+ self.cell_map.heap_bytes()
			+ self.active_cells.capacity() * std::mem::size_of::<u32>()
			+ self.free_cells.capacity() * std::mem::size_of::<u32>()
			+ self.cells.capacity() * std::mem::size_of::<Cell>()
			+ self.cells.iter().map(Cell::heap_bytes).sum::<usize>()
			+ self.scratch.base_keys.capacity() * std::mem::size_of::<i32>()
			+ self.scratch.work.capacity() * std::mem::size_of::<u64>()
	}

	/// Number of live cell/thing updates applied so far (for live-reuse tests).
	#[doc(hidden)]
	pub fn generations(&self) -> (u64, u64, u64) {
		(self.box_gen, self.struct_gen, self.thing_gen)
	}

	/// Number of full rebuilds (`rebuild_from`) performed on this list so far (for reuse tests).
	#[doc(hidden)]
	pub fn rebuilds(&self) -> u64 {
		self.scratch.rebuilds
	}

	/// Compares this kept [`Listed`] structurally against a fresh `Listed::new_for(scene, geometry, self.live)`.
	/// Any drift in cell membership, bounds, `first`, `unknown_count`, `blended_count`, draw flags,
	/// middles, or per-part indices returns an error describing the first mismatch.
	#[doc(hidden)]
	pub fn diff_against_fresh(&self, scene: &Scene, geometry: &PreparedGeometry) -> Result<(), String> {
		let fresh = Self::new_for(scene, geometry, self.live);
		let collect_cells = |listed: &Listed| -> std::collections::HashMap<IVec3, usize> {
			listed
				.cells
				.iter()
				.enumerate()
				.filter(|(_, cell)| cell.member_count > 0)
				.map(|(cid, cell)| (cell.coord, cid))
				.collect()
		};
		let kept_cells = collect_cells(self);
		let fresh_cells = collect_cells(&fresh);
		if kept_cells.len() != fresh_cells.len() {
			return Err(format!("non-empty cell count mismatch: kept {} vs fresh {}", kept_cells.len(), fresh_cells.len()));
		}
		let vec_bits = |v: Vec3| v.to_array().map(f32::to_bits);
		let cell_things = |cell: &Cell| -> Vec<(u32, [u32; 3])> {
			(0..cell.len).map(|i| (cell.draw_flags[i], vec_bits(cell.get_middle(i)))).collect()
		};

		for (&coord, &f_cid) in &fresh_cells {
			let Some(&k_cid) = kept_cells.get(&coord) else {
				return Err(format!("missing cell {coord:?} in kept list"));
			};
			let kc = &self.cells[k_cid];
			let fc = &fresh.cells[f_cid];
			if kc.needs_compact {
				return Err(format!("cell {coord:?} still needs compaction"));
			}
			if kc.member_count != fc.member_count
				|| kc.unknown_count != fc.unknown_count
				|| kc.blended_count != fc.blended_count
				|| kc.len != fc.len
				|| kc.live_things != fc.live_things
			{
				return Err(format!(
					"cell {coord:?} counts differ: kept ({},{},{},{},{}) vs fresh ({},{},{},{},{})",
					kc.member_count,
					kc.unknown_count,
					kc.blended_count,
					kc.len,
					kc.live_things,
					fc.member_count,
					fc.unknown_count,
					fc.blended_count,
					fc.len,
					fc.live_things
				));
			}
			let k_active = kc.active_pos != u32::MAX;
			let f_active = fc.active_pos != u32::MAX;
			if k_active != f_active {
				return Err(format!("cell {coord:?} active flag differs: kept {k_active} vs fresh {f_active}"));
			}
			if k_active && self.active_cells.get(kc.active_pos as usize).copied() != Some(k_cid as u32) {
				return Err(format!("cell {coord:?} active_pos {} does not point back to {k_cid}", kc.active_pos));
			}
			if !kc.first_dirty {
				if kc.first != fc.first {
					return Err(format!("cell {coord:?} first differs: kept {} vs fresh {}", kc.first, fc.first));
				}
			} else if self.live && self.part_cell.find_first_in(k_cid as u32) != Some(fc.first) {
				return Err(format!("cell {coord:?} dirty first scan differs from fresh {}", fc.first));
			}
			if !kc.faces.box_dirty {
				if vec_bits(kc.faces.low) != vec_bits(fc.faces.low) || vec_bits(kc.faces.high) != vec_bits(fc.faces.high) {
					return Err(format!(
						"cell {coord:?} box differs: kept ({:?},{:?}) vs fresh ({:?},{:?})",
						kc.faces.low, kc.faces.high, fc.faces.low, fc.faces.high
					));
				}
			} else {
				if !(kc.faces.low.cmple(fc.faces.low).all() && kc.faces.high.cmpge(fc.faces.high).all()) {
					return Err(format!(
						"cell {coord:?} dirty outer box ({:?},{:?}) fails to enclose fresh ({:?},{:?})",
						kc.faces.low, kc.faces.high, fc.faces.low, fc.faces.high
					));
				}
				if kc.faces.inner_valid && !(kc.faces.inner_low.cmpge(fc.faces.low).all() && kc.faces.inner_high.cmple(fc.faces.high).all()) {
					return Err(format!(
						"cell {coord:?} dirty inner box ({:?},{:?}) exceeds fresh ({:?},{:?})",
						kc.faces.inner_low, kc.faces.inner_high, fc.faces.low, fc.faces.high
					));
				}
				if self.live {
					let mut exact_low = Vec3::splat(f32::INFINITY);
					let mut exact_high = Vec3::splat(f32::NEG_INFINITY);
					self.part_cell.for_each_in(k_cid as u32, |p| {
						let (_, low, high) = part_world_bounds(&scene.parts[p]);
						exact_low = exact_low.min(low);
						exact_high = exact_high.max(high);
					});
					if vec_bits(exact_low) != vec_bits(fc.faces.low) || vec_bits(exact_high) != vec_bits(fc.faces.high) {
						return Err(format!("cell {coord:?} dirty member-box scan differs from fresh"));
					}
				}
			}
			let mut k_things = cell_things(kc);
			if kc.things_dirty {
				k_things.sort_unstable_by_key(|&(df, _)| {
					let d = df & DRAW_MASK;
					((geometry.draw_parts[d as usize] << 1) | u32::from(geometry.draws[d as usize].decal), d)
				});
			}
			let f_things = cell_things(fc);
			if k_things != f_things {
				return Err(format!("cell {coord:?} things differ (things_dirty={})", kc.things_dirty));
			}
		}

		if self.live {
			if self.part_cell.len() != scene.parts.len() {
				return Err(format!("part_cell len {} != parts {}", self.part_cell.len(), scene.parts.len()));
			}
			for p in 0..scene.parts.len() {
				let k_cid = self.part_cell.get(p);
				let f_cid = fresh.part_cell.get(p);
				if (k_cid == NO_CELL) != (f_cid == NO_CELL) {
					return Err(format!("part {p} cell presence differs: kept {k_cid} vs fresh {f_cid}"));
				}
				if k_cid != NO_CELL && self.cells[k_cid as usize].coord != fresh.cells[f_cid as usize].coord {
					return Err(format!(
						"part {p} cell coord differs: kept {:?} vs fresh {:?}",
						self.cells[k_cid as usize].coord, fresh.cells[f_cid as usize].coord
					));
				}
				let k_ts = self.part_thing.get(p);
				let f_ts = fresh.part_thing.get(p);
				if (k_ts == NO_THING) != (f_ts == NO_THING) || (k_ts == PART_HAS_UNKNOWN) != (f_ts == PART_HAS_UNKNOWN) {
					return Err(format!("part {p} thing sentinel differs: kept {k_ts:#x} vs fresh {f_ts:#x}"));
				}
				if k_ts < PART_HAS_UNKNOWN {
					if (k_ts & THING_FLAGS_MASK) != (f_ts & THING_FLAGS_MASK) {
						return Err(format!(
							"part {p} thing flags differ: kept {:#x} vs fresh {:#x}",
							k_ts & THING_FLAGS_MASK,
							f_ts & THING_FLAGS_MASK
						));
					}
					let kc = &self.cells[k_cid as usize];
					let fc = &fresh.cells[f_cid as usize];
					let slice_of = |cell: &Cell, start: usize| -> Vec<(u32, [u32; 3])> {
						let mut out = Vec::new();
						let mut i = start;
						while i < cell.len {
							let df = cell.draw_flags[i];
							if df == REMOVED_DRAW || geometry.draw_parts[(df & DRAW_MASK) as usize] != p as u32 {
								break;
							}
							out.push((df, vec_bits(cell.get_middle(i))));
							i += 1;
						}
						out
					};
					let mut k_slice = slice_of(kc, (k_ts & THING_IDX_MASK) as usize);
					if kc.things_dirty {
						k_slice.sort_unstable_by_key(|&(df, _)| {
							let d = df & DRAW_MASK;
							(u32::from(geometry.draws[d as usize].decal), d)
						});
					}
					let f_slice = slice_of(fc, (f_ts & THING_IDX_MASK) as usize);
					if k_slice != f_slice {
						return Err(format!("part {p} thing slice differs: kept {k_slice:?} vs fresh {f_slice:?}"));
					}
				}
			}
		}
		Ok(())
	}
}

fn lay_over_runs<T>(transparent: &mut [T], tied_runs: &[Range<usize>], rank_of: impl Fn(&T) -> u64) {
	for run in tied_runs {
		let tied = &mut transparent[run.clone()];
		if tied.len() == 2 {
			if rank_of(&tied[0]) > rank_of(&tied[1]) {
				tied.swap(0, 1);
			}
		} else if tied.len() > 2 {
			tied.sort_by_key(&rank_of);
		}
	}
}

fn fill_rank_table_from_work(scratch: &mut Scratch) {
	let mut max_id = 0usize;
	for &e in &scratch.work {
		let id = entry_id(e) as usize;
		if id > max_id {
			max_id = id;
		}
	}
	let need = max_id + 1;
	if scratch.rank_table.len() < need {
		scratch.rank_table.resize(need, (0, 0));
	}
	scratch.rank_epoch = scratch.rank_epoch.wrapping_add(1);
	if scratch.rank_epoch == 0 {
		scratch.rank_table.fill((0, 0));
		scratch.rank_epoch = 1;
	}
	let epoch = scratch.rank_epoch;
	let table = &mut scratch.rank_table;
	for (pos, &e) in scratch.work.iter().enumerate() {
		let id = entry_id(e) as usize;
		let rank = (u64::from(key_to_u32(entry_key(e))) << 32) | (pos as u64);
		let slot = &mut table[id];
		if slot.0 != epoch || rank > slot.1 {
			*slot = (epoch, rank);
		}
	}
}

fn lay_over_from_table<T>(
	table: &[(u32, u64)],
	epoch: u32,
	transparent: &mut [T],
	tied_runs: &[Range<usize>],
	id_of: &impl Fn(&T) -> Option<usize>,
) {
	lay_over_runs(transparent, tied_runs, |item| {
		let Some(id) = id_of(item) else { return 0u64 };
		if id < table.len() && table[id].0 == epoch { table[id].1 } else { u64::MAX }
	});
}

fn lay_over_tied<T>(
	scratch: &mut Scratch,
	transparent: &mut [T],
	tied_runs: &[Range<usize>],
	id_of: &impl Fn(&T) -> Option<usize>,
) {
	if scratch.resolved.len() <= 64 {
		let resolved = &scratch.resolved;
		lay_over_runs(transparent, tied_runs, |item| {
			let Some(id) = id_of(item) else { return 0u64 };
			resolved.binary_search_by_key(&(id as u32), |&(k, _)| k).map_or(u64::MAX, |p| resolved[p].1)
		});
	} else {
		if !scratch.cache_resolved_table_ready {
			let max_id = scratch.resolved.iter().map(|&(id, _)| id as usize).max().unwrap_or(0) + 1;
			if scratch.rank_table.len() < max_id {
				scratch.rank_table.resize(max_id, (0, 0));
			}
			scratch.rank_epoch = scratch.rank_epoch.wrapping_add(1);
			if scratch.rank_epoch == 0 {
				scratch.rank_table.fill((0, 0));
				scratch.rank_epoch = 1;
			}
			let epoch = scratch.rank_epoch;
			for &(id, rank) in &scratch.resolved {
				let slot = &mut scratch.rank_table[id as usize];
				if slot.0 != epoch || rank > slot.1 {
					*slot = (epoch, rank);
				}
			}
			scratch.cache_resolved_table_ready = true;
		}
		lay_over_from_table(&scratch.rank_table, scratch.rank_epoch, transparent, tied_runs, id_of);
	}
}
