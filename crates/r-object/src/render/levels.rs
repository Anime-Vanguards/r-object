//! A view's draws as Roblox draws them from its camera at a graphics quality level (`ViewRequest::lod`, crate::lod, or
//! `ViewRequest::quality`): each MeshPart and union at the level of its chain its
//! distance and fidelity give, and the parts too far or too small at that quality (crate::quality::drawn) drawing
//! nothing. The preparation is shared by every view and kept between
//! renders, so a view under levels of detail draws a copy of its draw list (the same draws in the same
//! order, with its index ranges and clip bounds). Shadow maps keep the shared full-detail draws.

use glam::{Affine3A, Vec3};

use super::DrawItem;
use super::camera::Camera;
use super::prepared::{Move, PreparedGeometry};
use crate::lod::{self, Lod};
use crate::scene::{Geometry, Scene};

pub use r_object_scene::render::LodView;
/// One part's lot in a view: left out, or drawn at a level.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
	Out,
	Level(usize),
}

/// What a view makes of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lot {
	shown: Shown,
	/// Of a mesh whose fidelity steps: the level it is at, and whether it has no chain to step through ([`LodView::unchained`])
	stepping: Option<(usize, bool)>,
}

/// The same envelope for a lower level and for planning its material bindings before the view is drawn.
#[doc(hidden)]
pub fn clip_bounds(scene: &Scene, geometry: &PreparedGeometry, index: usize) -> super::culling::Bounds {
	let draw = &geometry.draws[index];
	let Some(bounds) = draw.mesh.lod_bounds else { return draw.drawn_bounds };
	let position = geometry.draw_parts[index] as usize;
	let world = scene.parts[position].cframe * geometry.parts[position].local;
	super::culling::Bounds::new(bounds, world)
}

/// `geometry`'s draws as `lod` has Roblox draw them from `camera`, and what they were; `None` when
/// every draw shows as prepared (all at full detail, nothing left out). Parts are left out by their distance from the
/// camera, wherever Camera.Focus is (a client at level 1 with its Focus held 1,020 studs ahead draws the floor and the pillars
/// near its camera: the board's view-distance scenes). `client`: the level comes from [`super::ViewRequest::quality`].
/// `mirrors`: the view's water mirrors the parts (crate::quality::Quality::water_mirror over 0); where it doesn't, opaque water draws with the opaque parts.
#[doc(hidden)]
pub fn for_view(scene: &Scene, geometry: &PreparedGeometry, camera: &Camera, lod: Lod, client: bool, mirrors: bool) -> (Option<PreparedGeometry>, LodView) {
	let mut report = LodView { quality: lod.quality, cull: lod.cull, client, ..Default::default() };
	let mut lots: Vec<Option<Shown>> = vec![None; scene.parts.len()];
	let mut changed = false;
	let mut draws: Vec<DrawItem> = Vec::with_capacity(geometry.draws.len());
	for (index, draw) in geometry.draws.iter().enumerate() {
		let position = geometry.draw_parts[index] as usize;
		let shown = *lots[position].get_or_insert_with(|| {
			let lot = lot(scene, geometry, camera, lod, position, draw);
			count(&mut report, lot);
			if let Some((level, _)) = lot.stepping {
				let mesh = match &scene.parts[position].geometry {
					Geometry::MeshPart { mesh, .. } => mesh.clone(),
					Geometry::Union { asset, .. } => asset.clone().unwrap_or_else(|| scene.parts[position].path.clone()),
					_ => unreachable!("only these step"),
				};
				report.meshes.entry(mesh).or_default()[if lot.shown == Shown::Out { 5 } else { level }] += 1;
			}
			lot.shown
		});
		let (draw, other) = shown_draw(scene, geometry, index, shown, mirrors);
		changed |= other;
		draws.push(draw);
	}
	(changed.then(|| geometry.with_draws(draws)), report)
}

/// Counts a part's lot in a view's report.
fn count(report: &mut LodView, lot: Lot) {
	report.culled += usize::from(lot.shown == Shown::Out);
	if let (Some((level, unchained)), true) = (lot.stepping, lot.shown != Shown::Out) {
		report.levels[level] += 1;
		report.unchained += usize::from(unchained);
	}
}

/// What a view from `camera` makes of the part at `position`; `draw`: its first.
fn lot(scene: &Scene, geometry: &PreparedGeometry, camera: &Camera, lod: Lod, position: usize, draw: &DrawItem) -> Lot {
	let part = &scene.parts[position];
	// characters and skinned meshes are left as they are (their clusters cull as one; not measured)
	if part.body_part.is_some() || part.skeleton.is_some() {
		return Lot { shown: Shown::Level(0), stepping: None };
	}
	// The cull goes by the box in world axes round what the part draws (recorded_mesh_cull_tests), wherever a mesh's Offset puts it:
	// a FileMesh at its own size times Scale, whatever its part's Size, a BlockMesh or built-in shape at the part's Size times Scale,
	// anything else at the part's Size. The draw's clip box won't do: it is wider, the more so the farther from the world's origin.
	let (frame, size) = match &part.geometry {
		Geometry::Special { .. } => {
			let (low, high) = draw.mesh.drawn;
			(part.cframe * geometry.parts[position].local * Affine3A::from_translation((low + high) * 0.5), high - low)
		}
		_ => (part.cframe, part.size),
	};
	let drawn = lod.drawn(camera, Vec3::from(frame.translation), lod::world_size(&frame, size));
	let by_distance = || {
		let bounds = lod::world_box(&frame, size);
		lod::level_at(lod::box_distance(camera.eye, bounds.0, bounds.1), camera.fov)
	};
	let stepping = match &part.geometry {
		Geometry::MeshPart { fidelity, .. } if part.class == "MeshPart" && draw.mesh.bind.is_none() => {
			let levels = draw.mesh.lods.len();
			let steps = *fidelity == lod::PERFORMANCE || (*fidelity == lod::AUTOMATIC && draw.mesh.high_quality > 1 && levels > 1);
			steps.then(|| {
				let by_distance = by_distance();
				(lod::fidelity_level(*fidelity, by_distance, levels, draw.mesh.high_quality), *fidelity == lod::PERFORMANCE && levels == 1 && by_distance > 0)
			})
		}
		Geometry::Union { fidelity, .. } if draw.mesh.lods.len() > 1 => Some((lod::union_level(*fidelity, by_distance(), draw.mesh.lods.len()), false)),
		_ => None,
	};
	Lot { shown: if drawn { Shown::Level(stepping.map_or(0, |(level, _)| level)) } else { Shown::Out }, stepping }
}

/// Draw `index` of `geometry` as its part's lot has it, and whether that is another than the prepared one.
fn shown_draw(scene: &Scene, geometry: &PreparedGeometry, index: usize, shown: Shown, mirrors: bool) -> (DrawItem, bool) {
	let mut draw = geometry.draws[index].clone();
	let mut changed = false;
	match shown {
		Shown::Out => {
			draw.indices = 0..0;
			draw.runs = None;
			changed = true;
		}
		Shown::Level(level) if level > 0 => {
			// a decal draws over its part's level too (its runs are of the finest level's triangles);
			// a level the file leaves empty draws the one above it
			let level = (0..=level).rev().find(|&level| !draw.mesh.lods[level].is_empty()).unwrap_or(0);
			draw.indices = draw.mesh.lods[level].clone();
			if level > 0 {
				draw.drawn_bounds = clip_bounds(scene, geometry, index);
			}
			draw.runs = None;
			changed = true;
		}
		Shown::Level(_) => {}
	}
	if draw.water_mirrors && !mirrors {
		(draw.transparent, draw.glass, draw.water_mirrors) = (false, false, false);
		changed = true;
	}
	(draw, changed)
}

/// A live view's draws, kept from frame to frame: only those of the parts that changed or came to another level are made again.
#[derive(Default)]
#[doc(hidden)]
pub struct KeptView {
	/// The preparation they were made of ([`super::prepared::Since::id`]; 0: none)
	of: u64,
	/// The view's own draws, as the last frame had them
	last: u64,
	/// The camera, the levels and the mirrors they were made for
	asked: Option<([u32; 15], Lod, bool)>,
	draws: Vec<DrawItem>,
	/// Whether each is another than the prepared one
	others: Vec<bool>,
	/// Each part's first draw (`u32::MAX`: none), and what the view makes of it
	first: Vec<u32>,
	lots: Vec<Lot>,
}

/// How many parts a thread looks at, at least.
const LOTS_AT_ONCE: usize = 1024;

impl KeptView {
	/// [`for_view`] of a live view, whose report names no meshes ([`LodView::meshes`]). What it drew is to be given back
	/// ([`KeptView::give_back`]), or the next is made anew.
	pub fn view(&mut self, scene: &Scene, geometry: &PreparedGeometry, camera: &Camera, lod: Lod, client: bool, mirrors: bool) -> (Option<PreparedGeometry>, LodView) {
		use rayon::prelude::*;
		let world = camera.world.to_cols_array();
		let asked = (std::array::from_fn(|at| world.get(at).copied().unwrap_or([camera.fov, camera.near, camera.pull][at.saturating_sub(12).min(2)]).to_bits()), lod, mirrors);
		let since = &geometry.since;
		let goes_on = self.of != 0
			&& (self.of == since.id || self.of == since.from)
			&& self.draws.len() == geometry.draws.len()
			&& self.lots.len() == scene.parts.len()
			&& self.asked.is_some_and(|(_, _, was)| was == mirrors);
		// (which parts' draws are others than the last frame's)
		let mut told = Vec::new();
		let lot_of = |first: &[u32], position: usize| match first[position] {
			u32::MAX => Lot { shown: Shown::Level(0), stepping: None },
			draw => lot(scene, geometry, camera, lod, position, &geometry.draws[draw as usize]),
		};
		if goes_on {
			let (moved, moves): (&[u32], &[Move]) = if self.of == since.id { (&[], &[]) } else { (&since.parts, &since.moves) };
			for moved in moves {
				moved.apply(&mut self.draws);
				moved.apply(&mut self.others);
			}
			for index in moves.iter().flat_map(Move::range) {
				let owner = geometry.draw_parts[index];
				if index == 0 || geometry.draw_parts[index - 1] != owner {
					self.first[owner as usize] = index as u32;
				}
				self.draws[index].decal_order = geometry.draws[index].decal_order;
			}
			let first = &self.first;
			let turned: Vec<(u32, Lot)> = if self.asked == Some(asked) {
				moved.iter().map(|&position| (position, lot_of(first, position as usize))).collect()
			} else {
				let other = |position: usize| Some(lot_of(first, position)).filter(|lot| *lot != self.lots[position]).map(|lot| (position as u32, lot));
				(0..scene.parts.len()).into_par_iter().with_min_len(LOTS_AT_ONCE).filter_map(other).collect()
			};
			let mut again = vec![false; if moved.is_empty() && turned.is_empty() { 0 } else { scene.parts.len() }];
			for &position in moved {
				again[position as usize] = true;
			}
			told.extend_from_slice(moved);
			for (position, lot) in turned {
				if lot.shown != self.lots[position as usize].shown {
					again[position as usize] = true;
					told.push(position);
				}
				self.lots[position as usize] = lot;
			}
			if !again.is_empty() {
				for (index, &position) in geometry.draw_parts.iter().enumerate() {
					if again[position as usize] {
						(self.draws[index], self.others[index]) = shown_draw(scene, geometry, index, self.lots[position as usize].shown, mirrors);
					}
				}
			}
		} else {
			self.first.clear();
			self.first.resize(scene.parts.len(), u32::MAX);
			for (index, &position) in geometry.draw_parts.iter().enumerate() {
				let first = &mut self.first[position as usize];
				*first = (*first).min(index as u32);
			}
			let first = &self.first;
			self.lots = (0..scene.parts.len()).into_par_iter().with_min_len(LOTS_AT_ONCE).map(|position| lot_of(first, position)).collect();
			(self.draws, self.others) = geometry.draw_parts.iter().enumerate().map(|(index, &position)| shown_draw(scene, geometry, index, self.lots[position as usize].shown, mirrors)).unzip();
		}
		let before = std::mem::replace(&mut self.of, since.id);
		self.asked = Some(asked);
		let mut report = LodView { quality: lod.quality, cull: lod.cull, client, ..Default::default() };
		for (&lot, _) in self.lots.iter().zip(&self.first).filter(|&(_, &first)| first != u32::MAX) {
			count(&mut report, lot);
		}
		let moves = if goes_on && before != since.id { since.moves.clone() } else { Vec::new() };
		let since = super::prepared::Since::new(if goes_on { self.last } else { 0 }, told, moves);
		self.last = since.id;
		let drawn = self.others.contains(&true).then(|| super::prepared::PreparedGeometry { since, ..geometry.with_draws(std::mem::take(&mut self.draws)) });
		(drawn, report)
	}

	/// Takes back the draws of the geometry [`KeptView::view`] last made. (Those of one before it are of no use: a view drawn beside this one
	/// has been made since, or all was forgotten.)
	pub fn give_back(&mut self, drawn: PreparedGeometry) {
		if drawn.since.id == self.last {
			self.draws = drawn.draws;
		}
	}

	/// Nothing is kept: the next view is not of the same preparation, or doesn't draw at levels of its own.
	pub fn forget(&mut self) {
		*self = Self::default();
	}

	/// How many draws it holds.
	pub fn held(&self) -> usize {
		self.draws.len()
	}
}
