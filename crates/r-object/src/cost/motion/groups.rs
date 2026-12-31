//! The groups in which the shadow maps take the world, the sky's light's and the lamps' alike (client 0.751; notes/cost.md "Shadows in
//! motion"): a change of anything in a group has the maps that its box reaches drawn again, and a map holds nothing of a group whose box it
//! doesn't meet, however near a part of it stands.
//!
//! - What stands loose in one cell of the world (128 x 64 x 128 studs, the level of detail's) is a group, whatever its mesh, seen or not, with
//!   CastShadow or without.
//! - What stands loose there and is longer than a cell and a half ([`crate::lod::LARGEST`]) is another, by the cell its middle is in: an unseen sheet of a
//!   thousand studs has every map near it hold all the large parts of its cell.
//! - What shows of a Humanoid's model is one, wherever it stands.

use std::collections::{HashMap, HashSet};

use glam::{IVec3, Vec3};
use rbx_dom_weak::types::Ref;

use super::{Bounds, hashed};

pub(super) const FRAME: f32 = 1.0 / 60.0;
const RECENT: f32 = 5.0;

/// A middle just short of a boundary can cast with the cell beyond it. In a corner test
/// at -0.01437 studs the two adjacent cells gave opposite results for two lamps.
/// Estimate the margin by the smallest power of two that covers that offset.
/// Leave the actual boxes alone, including for the planes of each lamp.
fn lamp_cell(middle: Vec3) -> Option<IVec3> {
	crate::lod::group_cell(middle + 1.0 / 64.0)
}

/// The 300 frames after a change are recent too. A copy can first be made in the next frame.
/// Count from the last frame of the change, the second one where a group comes into the world.
pub(super) fn rested(at: f32, since: f32) -> bool {
	// (half a frame between the two so rounding a clock of whole frames cannot change the answer)
	at - since > RECENT + 0.5 * FRAME
}

#[derive(Default)]
pub(super) struct Groups(pub HashMap<u64, Group>);

/// A loose, ordinary part's share of its cell in this frame.
pub(super) struct Member {
	pub cell: u64,
	pub state: u64,
	pub casters: std::ops::Range<usize>,
}

#[derive(Default)]
pub(super) struct Group {
	/// The box round all its parts.
	pub bounds: Option<Bounds>,
	/// Of all of them, casting or not.
	pub state: u64,
	/// Which parts they are.
	pub parts: u64,
	/// How many they are.
	pub all: u64,
	/// Those of them that show, and the ParticleEmitters on all of them, running or not.
	pub lively: u64,
	/// The looks of the parts with CastShadow, seen or not.
	pub looks: HashSet<u64>,
	/// A Humanoid's model: its parts are too small for a map of the sky's light together or not at all, and draw as one in a lamp's.
	pub character: bool,
	pub casters: Vec<Caster>,
	/// Casters at an edge and the neighboring cell used for the point light's Range test.
	pub edges: Vec<Edge>,
}

pub(super) struct Edge {
	pub casters: std::ops::Range<usize>,
	pub cell: u64,
}

impl Edge {
	/// The box around this part and everything in the adjacent cell, including invisible parts.
	pub fn bounds(&self, group: &Group, groups: &Groups) -> Bounds {
		let (low, high) = group.casters[self.casters.start].bounds;
		groups.0.get(&self.cell).and_then(|other| other.bounds).map_or((low, high), |(a, b)| (a.min(low), b.max(high)))
	}
}

pub(super) struct Caster {
	pub bounds: Bounds,
	pub diagonal: f32,
	/// The longest side for lamp detail, usually of its Size. A Decal alone on a FileMesh uses the mesh's.
	pub longest: f32,
	/// What it shares a draw with in the sun's maps and in a local light's.
	pub batch: u64,
	pub lamp_batch: u64,
	/// By how coarse the map takes it.
	pub triangles: super::MapTriangles,
}

/// A part, as the maps know it.
pub(super) struct Part {
	pub referent: Ref,
	/// The Humanoid's model it belongs to.
	pub rig: Option<Ref>,
	pub cell: IVec3,
	pub bounds: Bounds,
	pub state: u64,
	/// Whether anything of it shows.
	pub shown: bool,
	/// What it looks like, if it has CastShadow.
	pub look: Option<u64>,
	/// Itself, if it shows or a Highlight is over it, and its Decals if it is seen through; none without CastShadow.
	pub casters: Vec<Caster>,
}

impl Groups {
	/// The boxes of the groups that anything changed in since `before`, as they were and as they are.
	pub fn changed<'a>(&'a self, before: &'a Groups) -> impl Iterator<Item = Bounds> + 'a {
		let other = |group: &Group, was: Option<&Group>| was.is_none_or(|was| was.state != group.state);
		let now = self.0.iter().filter(move |(key, group)| other(group, before.0.get(key))).filter_map(|(_, group)| group.bounds);
		now.chain(before.0.iter().filter(move |(key, group)| other(group, self.0.get(key))).filter_map(|(_, group)| group.bounds))
	}

	#[cfg(test)]
	pub fn take(&mut self, part: Part) {
		self.add(part, 0);
	}

	/// `emitters`: the ParticleEmitters on it.
	pub fn add(&mut self, part: Part, emitters: u64) -> Option<Member> {
		let (low, high) = part.bounds;
		let large = (high - low).cmpgt(crate::lod::LARGEST).any();
		let key = match part.rig {
			Some(_) if !part.shown => return None,
			Some(model) => hashed(&("character", model)),
			None => hashed(&(large, part.cell.to_array())),
		};
		let group = self.0.entry(key).or_default();
		let state = hashed(&(part.referent, part.state));
		group.state = group.state.wrapping_add(state);
		group.character = part.rig.is_some();
		group.parts = group.parts.wrapping_add(hashed(&part.referent));
		group.all += 1;
		group.lively += u64::from(part.shown) + emitters;
		group.looks.extend(part.look);
		group.bounds = Some(group.bounds.map_or((low, high), |bounds| (bounds.0.min(low), bounds.1.max(high))));
		let start = group.casters.len();
		group.casters.extend(part.casters);
		if part.rig.is_none() && group.casters.len() > start
			&& let Some(cell) = lamp_cell((low + high) * 0.5)
			&& cell != part.cell
		{
			group.edges.push(Edge { casters: start..group.casters.len(), cell: hashed(&(large, cell.to_array())) });
		}
		(!large && part.rig.is_none()).then_some(Member { cell: key, state, casters: start..group.casters.len() })
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_middle_just_short_of_a_shadow_cell_counts_with_it_on_either_side_of_zero() {
		for corner in [IVec3::ZERO, IVec3::new(1, -3, 5), IVec3::new(-3, 2, -1)] {
			let edge = corner.as_vec3() * crate::lod::GROUP_CELL;
			for axis in IVec3::AXES {
				assert_eq!(lamp_cell(edge - axis.as_vec3() * 0.01437), Some(corner));
				assert_eq!(lamp_cell(edge), Some(corner));
				assert_eq!(lamp_cell(edge + axis.as_vec3() * 0.01437), Some(corner));
				assert_eq!(lamp_cell(edge - axis.as_vec3() * 0.02), Some(corner - axis));
			}
		}
		assert_eq!(lamp_cell(Vec3::NAN), None);
	}

	fn part(rig: Option<Ref>, size: Vec3, shown: bool) -> Part {
		let middle = Vec3::splat(64.0);
		Part { referent: Ref::new(), rig, cell: IVec3::ZERO, bounds: (middle - size * 0.5, middle + size * 0.5), state: 0, shown, look: Some(0), casters: Vec::new() }
	}

	#[test]
	fn a_part_counts_with_its_cell_or_with_the_large_ones_of_it() {
		// (client 0.751: whether a slab in a lamp's Range made a small mover elsewhere in its cell draw the lamp)
		for (size, with) in [((190.0, 1.0, 1.0), true), ((200.0, 1.0, 1.0), false), ((1.0, 94.0, 1.0), true), ((1.0, 98.0, 1.0), false), ((1.0, 1.0, 180.0), true), ((1.0, 1.0, 200.0), false)] {
			let mut groups = Groups::default();
			groups.take(part(None, Vec3::ONE, true));
			groups.take(part(None, size.into(), false));
			assert_eq!(groups.0.len() == 1, with, "{size:?}");
		}
		let mut groups = Groups::default();
		groups.take(part(None, Vec3::new(200.0, 1.0, 1.0), true));
		groups.take(part(None, Vec3::new(1.0, 300.0, 1.0), false));
		let [group] = groups.0.values().collect::<Vec<_>>()[..] else { panic!("the large ones of a cell are one group") };
		assert_eq!(group.bounds.map(|(low, high)| high - low), Some(Vec3::new(200.0, 300.0, 1.0)), "with those that don't show");
	}

	#[test]
	fn a_character_is_a_group_of_what_shows_of_it() {
		let model = Some(Ref::new());
		let mut groups = Groups::default();
		groups.take(part(None, Vec3::ONE, true));
		groups.take(part(model, Vec3::ONE, true));
		groups.take(part(model, Vec3::splat(2.0), true));
		groups.take(part(model, Vec3::splat(8.0), false));
		let character = groups.0.values().find(|group| group.character).unwrap();
		assert_eq!((groups.0.len(), character.bounds.map(|(low, high)| high - low)), (2, Some(Vec3::splat(2.0))));
	}
}
