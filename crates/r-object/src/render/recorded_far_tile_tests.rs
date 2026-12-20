//! Far tiles against a recording of an unmodified Studio through its public API (studio-harness, Studio 0.751.0.7511587) at graphics
//! quality level 21. recorded_scenes.rs draws the scene.

use super::recorded_scenes::{Shot, VIEW, Verdict};

/// How far the spread of a slab's levels may be from Studio's, per channel, in levels of 255.
const MATCH: f64 = 1.0;

static CORRODED_METAL: Shot = Shot::installed("far-corrodedmetal-off-wide2", [0.0, 1000.0, 0.0], [0.0, 1000.0, -1.0], 50.0);

/// Where a material's colour map blends into its far tiling, its alpha, which masks where the part's colour tints it, blends with it
/// (mesh.wgsl, "far tiling"): slabs of pre-2022 CorrodedMetal that face the camera 48 to 168 studs away under flat light, each read as
/// the standard deviation of the levels in a square of 600 pixels (Studio shifts the texture on every build, so no point is compared).
/// With the near tile's alpha kept, a slab's spread is 2.6 to 7.0 levels too large. Recording:
/// far-tiles/far-corrodedmetal-off-wide2/2026-12-20-060710-613b15. Needs Roblox's default sky from an install.
#[test]
fn a_far_tile_brings_its_own_tint_mask() {
	const TOP: usize = 100;
	const SIDE: usize = 600;
	/// The square's left edge, and Studio's spread.
	const SLABS: [(usize, [f64; 3]); 4] = [
		(60, [12.43, 3.11, 4.49]), // 84 studs
		(780, [14.56, 3.4, 5.26]), // 168 studs
		(1500, [13.65, 3.24, 4.94]), // 108 studs
		(2220, [11.9, 2.94, 4.3]), // 48 studs
	];
	CORRODED_METAL.judged(|picture| {
		let mut worst = 0.0f64;
		let mut misses = Vec::new();
		for (left, studio) in SLABS {
			let spread = [0, 1, 2].map(|channel| {
				let (mut sum, mut squares) = (0.0, 0.0);
				for y in TOP..TOP + SIDE {
					for x in left..left + SIDE {
						let level = f64::from(picture.rgba[(y * VIEW.0 as usize + x) * 4 + channel]);
						sum += level;
						squares += level * level;
					}
				}
				let count = (SIDE * SIDE) as f64;
				(squares / count - (sum / count).powi(2)).sqrt()
			});
			let off = spread.iter().zip(studio).map(|(spread, studio)| (spread - studio).abs()).fold(0.0, f64::max);
			worst = worst.max(off);
			if off > MATCH {
				misses.push(format!("the slab from x {left}: {spread:.1?}, Studio {studio:?}"));
			}
		}
		Verdict { worst: worst as f32, misses, of: SLABS.len() }
	});
}
