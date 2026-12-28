//! What a client draws and batches at each graphics quality level, 1 to 21, as the count takes it (notes/cost.md "A client's levels"). Every
//! figure comes from client 0.751's own counters (`Stats.SceneDrawcallCount`), the level set as a player's setting; Studio's edit mode, which
//! `r-object cost --check` compares with, has its own ([`Level::studio`]).

use glam::Vec3;

use crate::scene::playback::StreamShare;

const NONE: f32 = f32::INFINITY;

/// How far a part's box may be from the camera and still draw in Studio's edit mode, in studs, levels 1 to 21 (cost-probes l10, l16).
#[rustfmt::skip]
const STUDIO_VIEW_DISTANCE: [f32; 21] = [300.0, 300.0, 300.0, 450.0, 470.0, 550.0, 570.0, 600.0, 600.0, 700.0, 1_131.0, 1_600.0, 2_263.0, 2_263.0, 3_200.0, 4_525.0, 6_400.0, 9_051.0, 100_000.0, 100_000.0, 100_000.0];

/// How far a part's box, an emitter's or a beam's may be from the camera and still draw, in studs, levels 1 to 21 (a block, a deep block and an
/// emitter stepped across each by halves). From 18 none was found within 12,000 studs, and Studio's own reach stands.
const VIEW_DISTANCE: [f32; 21] = [500.0, 800.0, 1_200.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 1_600.0, 2_200.0, 3_000.0, 4_000.0, 6_000.0, 10_000.0, 100_000.0, 100_000.0, 100_000.0, 100_000.0];

/// Where copies of one batch part by their cell's distance ([`super::Analysis::distance_band`]), in studs, levels 1 to 21: two blocks of one
/// batch either side of the camera, found by halves to a thousandth of the distance or so.
#[rustfmt::skip]
const BANDS: [[f32; 3]; 21] = [
	[NONE, NONE, NONE],
	[NONE, NONE, NONE],
	[NONE, NONE, NONE],
	[NONE, NONE, NONE],
	[10.0, NONE, NONE],
	[6.0, 35.0, NONE],
	[20.0, 72.0, NONE],
	[40.0, 119.0, NONE],
	[67.0, 175.0, NONE],
	[2.0, 99.0, 241.0],
	[7.0, 136.0, 316.0],
	[18.0, 178.0, 399.0],
	[38.0, 225.0, 491.0],
	[69.0, 277.0, 590.0],
	[119.0, 333.0, 697.0],
	[190.0, 393.0, 812.0],
	[289.0, 458.0, 934.0],
	[424.0, 527.0, 1_064.0],
	[600.0, 1_200.0, NONE],
	[600.0, 1_200.0, NONE],
	[600.0, 1_200.0, NONE],
];

/// Studio's edit mode, at every level read there (cost-probes m8).
const STUDIO_BANDS: [f32; 3] = [600.0, 1200.0, NONE];

/// A quality level as the count takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
	/// A part farther from the camera, to its box, is not drawn.
	view_distance: f32,
	/// A part whose Size's length · 3,780 is under its centre's distance · tan(fov / 2) times this is not drawn.
	size_cull: f32,
	/// Copies of one batch whose cells lie on either side of one of these distances draw apart.
	pub bands: [f32; 3],
	/// An emitter or a beam farther from the camera, to its box, is not drawn.
	pub effects: f32,
	/// How it thins the streams in the view, where it does.
	pub streams: Option<StreamShare>,
}

impl Level {
	/// What a client draws at a level (1-21).
	pub fn client(level: u32) -> Self {
		let level = level.clamp(1, 21);
		let view_distance = VIEW_DISTANCE[level as usize - 1];
		// (read at levels 1, 3, 5 and 21)
		let streams = Some(StreamShare { room: 1_800.0 + 600.0 * f64::from(level) });
		// (all 21 levels read lie within 0.2 of this line)
		Self { view_distance, size_cull: 7.0 + (21 - level) as f32 * 7.0 / 3.0, bands: BANDS[level as usize - 1], effects: view_distance, streams }
	}

	/// What Studio's edit mode draws at a level: its own culling, and effects however far they are, every stream whole.
	pub fn studio(level: u32) -> Self {
		let level = level.clamp(1, 21);
		let view_distance = STUDIO_VIEW_DISTANCE[level as usize - 1];
		Self { view_distance, size_cull: (28 - level) as f32, bands: STUDIO_BANDS, effects: NONE, streams: None }
	}

	pub fn view_distance(self) -> f32 {
		self.view_distance
	}

	/// Whether a part with this box, centre and Size length shows from `eye` under a vertical field of view of `fov` degrees.
	pub fn drawn(self, eye: Vec3, fov: f32, (min, max): (Vec3, Vec3), center: Vec3, diameter: f32) -> bool {
		if crate::lod::box_distance(eye, min, max) > self.view_distance {
			return false;
		}
		let distance = center.distance(eye) * (fov.to_radians() * 0.5).tan();
		distance <= 0.0 || diameter * 3780.0 >= distance * self.size_cull
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Client 0.751: the smallest block drawn 120 studs off under a field of view of 70 degrees, its sides in studs, to 0.001.
	#[test]
	fn small_blocks_go_where_the_client_drops_them() {
		for (level, side) in [(1, 0.689), (4, 0.597), (7, 0.51), (10, 0.418), (13, 0.33), (16, 0.238), (19, 0.15), (21, 0.09)] {
			let drawn = |side: f32| {
				let (center, half) = (Vec3::new(0.0, 0.0, -120.0), Vec3::splat(side * 0.5));
				Level::client(level).drawn(Vec3::ZERO, 70.0, (center - half, center + half), center, Vec3::splat(side).length())
			};
			assert!(drawn(side + 0.003) && !drawn(side - 0.003), "level {level}: {side}");
		}
	}

	/// Client 0.751: a block 40 studs deep last drew 1,597 studs off at level 10 (steps of 0.4 %), one stepped by 3.5 % was gone by 1,618.
	#[test]
	fn a_level_draws_as_far_as_the_client() {
		let drawn = |level: Level, ahead: f32| level.drawn(Vec3::ZERO, 70.0, (Vec3::new(-80.0, -80.0, -ahead - 40.0), Vec3::new(80.0, 80.0, -ahead)), Vec3::new(0.0, 0.0, -ahead - 20.0), 230.0);
		assert!(drawn(Level::client(10), 1597.0) && !drawn(Level::client(10), 1604.0));
		assert!(drawn(Level::client(1), 495.0) && !drawn(Level::client(1), 505.0));
		assert!(drawn(Level::studio(10), 695.0) && !drawn(Level::studio(10), 705.0), "Studio's edit mode keeps its own reach");
	}

	#[test]
	fn the_bands_go_outwards() {
		assert!(BANDS.iter().all(|bands| bands.is_sorted()));
		assert_eq!(Level::client(21).bands, STUDIO_BANDS);
	}
}
