//! The smaller levels of a published image on a Texture, against a client our own automation tool ran (studio-automation sim-84ee404, Studio
//! 0.751.0.7511587, graphics quality level 21, 1600 x 900). recorded_scenes.rs draws the scene.

use super::recorded_scenes::{Shot, Verdict};

/// How far the spread of the slab's levels may be from the client's, per channel, in levels of 255, and how far their mean. With the
/// image's levels averaged 2 x 2 in linear light the spread is up to 0.45 too small and the mean up to 1.3 too high (seen far; 0.1 and 0.2
/// near); averaged as a material's colour map, 1-3-3-1, 2.0 and 1.7 (near 1.2 and 0.4), which a commit that never landed gave every
/// downloaded image unseen; on the stored values 0.3 and 0.6. All these packed as BC7. On the stored values and in a client's own blocks
/// (`r_object_image::encode_bc3`) 0.1 and 0.4.
const SPREAD: f64 = 0.2;
const MEAN: f64 = 0.5;

static FAR: Shot = Shot::installed_at("image-on-texture", [-50.0, 55.0, -50.0], [-50.0, 0.0, -50.0], 50.0, (1600, 900), 21);
static NEAR: Shot = Shot::installed_at("image-on-texture", [-50.0, 14.0, -50.0], [-50.0, 0.0, -50.0], 50.0, (1600, 900), 21);

/// The mean and spread (standard deviation) of the levels in the middle of the slab, the client's beside them.
fn as_the_clients(shot: &'static Shot, mean: [f64; 3], spread: [f64; 3]) {
	/// A square inside the slab, whichever way up the picture is seen.
	const LEFT: usize = 400;
	const TOP: usize = 20;
	const SIDE: usize = 860;
	shot.judged(|picture| {
		let (mut worst, mut misses) = (0.0f64, Vec::new());
		for channel in 0..3 {
			let (mut sum, mut squares) = (0.0, 0.0);
			for y in TOP..TOP + SIDE {
				for x in LEFT..LEFT + SIDE {
					let level = f64::from(picture.at(x, y)[channel]);
					sum += level;
					squares += level * level;
				}
			}
			let count = (SIDE * SIDE) as f64;
			let ours = (sum / count, (squares / count - (sum / count).powi(2)).sqrt());
			let off = ((ours.0 - mean[channel]).abs(), (ours.1 - spread[channel]).abs());
			worst = worst.max(off.0).max(off.1);
			if off.0 > MEAN || off.1 > SPREAD {
				misses.push(format!("channel {channel}: mean {:.2}, spread {:.2}, the client's {:.2} and {:.2}", ours.0, ours.1, mean[channel], spread[channel]));
			}
		}
		Verdict { worst: worst as f32, misses, of: 3 }
	});
}

/// A white slab of 160 studs with a published image as a Texture of 4 studs, seen from 55 studs up under flat ambient light: a tile is 70
/// pixels wide, so the image's 64 x 64 level shows. Recording: maps2, session of 2026-12-24 18:46 UTC (tex4-near). Needs
/// Roblox's default sky from an install.
#[test]
fn an_image_on_a_far_texture_is_as_contrasty_as_a_clients() {
	as_the_clients(&FAR, [174.51, 174.62, 175.45], [11.29, 11.04, 10.08]);
}

/// The same slab from 14 studs up: the 256 x 256 level. Recording: maps2, session of 2026-12-24 18:46 UTC (tex4-close).
/// Needs Roblox's default sky from an install.
#[test]
fn an_image_on_a_near_texture_is_as_contrasty_as_a_clients() {
	as_the_clients(&NEAR, [174.42, 174.74, 175.65], [17.55, 16.98, 15.47]);
}
