//! The grid of light the client keeps up around the camera (client 0.751, notes/cost.md "The grid of light"): 8 x 4 x 8 blocks of 128 x 64 x 128 studs, whose
//! middle lies near a point 64 studs ahead of the eye. Once that point is more than one block from the middle, along any axis, the grid takes its place
//! anew. Two frames later the card starts making the new blocks, up to [`A_FRAME`] per frame. A full grid takes 64 frames.
//! A step of 128 studs sideways can take 8 frames, 64 studs up can take 16. A turn on the spot or a small step takes none. As anything of a group
//! changes ([`super::groups`]) the card goes over every block that the box round all of the group reaches into.

use glam::{IVec3, Vec3};
use serde::Serialize;

use super::{Bounds, View, groups::FRAME};

/// A block's size, how many of them the grid has each way, and how far before the eye its middle is looked for.
const BLOCK: Vec3 = Vec3::new(128.0, 64.0, 128.0);
const SIZE: IVec3 = IVec3::new(8, 4, 8);
const AHEAD: f32 = 64.0;

/// The blocks the card makes in a frame at most.
const A_FRAME: u32 = 4;

/// Where the grid is, over a timeline.
#[derive(Default)]
pub(super) struct Held {
	/// The corner between its eight middle blocks, in blocks.
	middle: Option<IVec3>,
	/// Blocks still to schedule.
	waiting: u32,
	/// New blocks due on this frame and the next.
	scheduled: [u32; 2],
	/// When it was looked at last, seconds.
	at: f32,
}

/// What a frame has the card do for the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct LightGrid {
	/// The blocks made because they came in.
	pub made: u32,
	/// How many different blocks the groups that changed reach into.
	pub stirred: u32,
}

fn centre(eye: Vec3, look: Vec3) -> Vec3 {
	(eye + look * AHEAD) / BLOCK
}

impl Held {
	pub(super) fn work(&mut self, view: &View, was: &View, changed: impl Iterator<Item = Bounds>, at: f32) -> LightGrid {
		// The first pair can already contain a cut.
		self.middle.get_or_insert_with(|| centre(was.eye, was.look).round().as_ivec3());
		self.drawn(view.eye, view.look, changed.filter(|bounds| view.sees_box(bounds)), at)
	}

	fn advance(&mut self) -> u32 {
		let [made, next] = self.scheduled;
		let blocks = self.waiting.min(A_FRAME);
		self.waiting -= blocks;
		self.scheduled = [next, blocks];
		made
	}

	fn drawn(&mut self, eye: Vec3, look: Vec3, changed: impl Iterator<Item = Bounds>, at: f32) -> LightGrid {
		let point = centre(eye, look);
		let near = point.round().as_ivec3();
		let middle = *self.middle.get_or_insert(near);
		let frames = ((at - self.at) / FRAME).round().max(1.0) as u32;
		// Of the skipped frames, only the last two can still have work due.
		let skipped = frames - 1;
		let delay = self.scheduled.len() as u32;
		self.waiting = self.waiting.saturating_sub(skipped.saturating_sub(delay).saturating_mul(A_FRAME));
		for _ in 0..skipped.min(delay) {
			self.advance();
		}
		self.at = at;
		if (point - middle.as_vec3()).abs().max_element() > 1.0 {
			let shift = (near.as_vec3() - middle.as_vec3()).abs().min(SIZE.as_vec3());
			let kept = SIZE - shift.as_ivec3();
			self.waiting = (self.waiting + (SIZE.element_product() - kept.element_product()) as u32).min(SIZE.element_product() as u32);
			self.middle = Some(near);
		}
		let middle = self.middle.unwrap_or(near);
		let made = self.advance();
		// One byte for each row along X. The old and new boxes often cover the same blocks.
		let start = middle.as_vec3() - (SIZE / 2).as_vec3();
		let mut rows = [[0u8; SIZE.z as usize]; SIZE.y as usize];
		for (low, high) in changed {
			let from = ((low / BLOCK).floor() - start).as_ivec3().max(IVec3::ZERO);
			let to = ((high / BLOCK).floor() - start).as_ivec3().min(SIZE - IVec3::ONE);
			if from.cmple(to).all() {
				let mask = (u8::MAX << from.x) & (u8::MAX >> (SIZE.x - 1 - to.x));
				for layer in &mut rows[from.y as usize..=to.y as usize] {
					for row in &mut layer[from.z as usize..=to.z as usize] {
						*row |= mask;
					}
				}
			}
		}
		LightGrid { made, stirred: rows.into_iter().flatten().map(u8::count_ones).sum() }
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const NORTH: Vec3 = Vec3::NEG_Z;

	/// The frames in which a grid that rested around `from` makes blocks after a cut to `to`.
	fn frames(held: &mut Held, to: Vec3, look: Vec3) -> usize {
		let mut at = held.at;
		let made: Vec<u32> = (0..100)
			.map(|_| {
				at += FRAME;
				held.drawn(to, look, std::iter::empty(), at).made
			})
			.collect();
		made.iter().filter(|&&made| made > 0).count()
	}

	/// Automated Studio run, client 0.751 (2026-12-29). Move the camera from (40, 5140, 40) along one axis and back. Count the frames that took .21 ms more.
	#[test]
	fn a_cut_has_the_blocks_that_come_in_made_four_a_frame() {
		let home = Vec3::new(40.0, 5140.0, 40.0);
		for (by, away, back) in [
			(Vec3::X * 64.0, 0, 0),
			(Vec3::X * 192.0, 16, 16),
			(Vec3::X * 384.0, 24, 24),
			(Vec3::X * 1024.0, 64, 64),
			(Vec3::X * 4096.0, 64, 64),
			(Vec3::Y * 32.0, 0, 0),
			(Vec3::Y * 64.0, 16, 0),
			(Vec3::Y * 256.0, 64, 64),
			(Vec3::Z * 128.0, 0, 0),
			(Vec3::Z * 256.0, 16, 16),
			(Vec3::Z * 512.0, 32, 32),
			(Vec3::new(128.0, 0.0, 128.0), 15, 15),
		] {
			let mut held = Held::default();
			assert_eq!(frames(&mut held, home, NORTH), 0, "a grid starts at rest");
			assert_eq!((frames(&mut held, home + by, NORTH), frames(&mut held, home, NORTH)), (away, back), "{by}");
		}
		// facing east it is the other way round
		let east = |by: Vec3| {
			let mut held = Held::default();
			frames(&mut held, home, Vec3::X);
			frames(&mut held, home + by, Vec3::X)
		};
		assert_eq!([Vec3::X * 120.0, Vec3::X * -136.0, Vec3::Z * 120.0, Vec3::Z * -136.0].map(east), [0, 8, 8, 0]);
	}

	#[test]
	fn a_cut_delays_new_blocks_but_not_changes_to_the_grid() {
		let mut held = Held::default();
		held.drawn(Vec3::ZERO, NORTH, std::iter::empty(), 0.0);
		let eye = Vec3::X * 256.0;
		let changed = (eye + Vec3::ONE, eye + Vec3::splat(2.0));
		let first = held.drawn(eye, NORTH, [changed].into_iter(), FRAME);
		assert_eq!(first, LightGrid { made: 0, stirred: 1 });
		for frame in 2..=19 {
			let grid = held.drawn(eye, NORTH, std::iter::empty(), frame as f32 * FRAME);
			assert_eq!(grid.made, if (3..=18).contains(&frame) { A_FRAME } else { 0 });
		}
	}

	/// A timeline that takes one frame of several skips the blocks made between.
	#[test]
	fn the_blocks_between_two_moments_are_made_too() {
		let mut held = Held::default();
		held.drawn(Vec3::ZERO, NORTH, std::iter::empty(), 0.0);
		assert_eq!(held.drawn(Vec3::X * 5000.0, NORTH, std::iter::empty(), 0.5).made, 0);
		assert_eq!(held.waiting, 252);
		assert_eq!(held.drawn(Vec3::X * 5000.0, NORTH, std::iter::empty(), 1.0).made, A_FRAME);
		assert_eq!(held.waiting, 252 - 29 * 4 - 4);
		assert_eq!(held.drawn(Vec3::X * 5000.0, NORTH, std::iter::empty(), 2.0).made, 0);
	}

	#[test]
	fn skipping_one_frame_keeps_both_ends_of_the_step() {
		let mut held = Held::default();
		held.drawn(Vec3::ZERO, NORTH, std::iter::empty(), 0.0);
		let mut at = |frame: u32| held.drawn(Vec3::X * 256.0, NORTH, std::iter::empty(), frame as f32 * FRAME).made;
		assert_eq!(at(1), 0);
		assert_eq!(at(3), A_FRAME);
		assert_eq!(at(16), A_FRAME);
		assert_eq!(at(18), A_FRAME);
		assert_eq!(at(19), 0);
	}

	#[test]
	fn a_group_stirs_every_block_its_box_reaches_into() {
		let mut held = Held::default();
		let mut of = |low: [f32; 3], high: [f32; 3]| held.drawn(Vec3::ZERO, NORTH, [(Vec3::from(low), Vec3::from(high))].into_iter(), 0.0).stirred;
		assert_eq!(of([1.0; 3], [3.0; 3]), 1);
		assert_eq!(of([-1.0; 3], [1.0; 3]), 8);
		assert_eq!(of([600.0, 0.0, 0.0], [601.0, 1.0, 1.0]), 0, "outside the grid");
		assert_eq!(of([-1000.0; 3], [1000.0; 3]), 256);
		let both = [(Vec3::splat(-1.0), Vec3::ONE), (Vec3::ZERO, Vec3::new(129.0, 1.0, 1.0))];
		assert_eq!(held.drawn(Vec3::ZERO, NORTH, both.into_iter(), 0.0).stirred, 9);
	}
}
