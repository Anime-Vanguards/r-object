//! The Organic pattern's noise, for a machine without a Roblox install to read its own from (own_art). The documentation says of the pattern only that it
//! "has less repetition, like stone or dirt" (reference/engine/enums/MaterialPattern), so what the noise holds is r-object's own
//! choice: a gray for every texel, each as likely as any other, the same on every machine. mesh.wgsl reads it between texels and
//! past its edges, where it wraps (organic_layers).

use r_object_image::Image;

/// Texels a side: at the 0.03 to 0.05 of the noise a tile that materials read it by (materials::VARIANT_ORGANIC_NOISE), a tile is one
/// to two texels on.
pub(super) const SIDE: u32 = 32;

/// The grays, row by row: the top byte of each step of a linear congruential generator (Knuth, The Art of Computer Programming,
/// volume 2, section 3.2.1; the multiplier and increment are the ones Numerical Recipes gives for 32 bits).
fn grays() -> Vec<u8> {
	let mut state = 1u32;
	(0..SIDE * SIDE)
		.map(|_| {
			state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
			(state >> 24) as u8
		})
		.collect()
}

/// The noise as an image, its gray in every colour channel.
pub(super) fn image() -> Image {
	Image::from_rgba8(SIDE, SIDE, grays().into_iter().flat_map(|gray| [gray, gray, gray, 255]).collect())
}

#[cfg(test)]
mod tests {
	use super::*;

	/// mesh.wgsl turns a gray into one of eight shifts of the tile (common.wgsl ORGANIC_LEVELS): the noise holds every one of them
	/// about as often, so no shift takes over a surface.
	#[test]
	fn every_shift_is_about_as_likely() {
		let mut counts = [0usize; 8];
		for gray in grays() {
			counts[gray as usize / 32] += 1;
		}
		let even = (SIDE * SIDE) as usize / 8;
		assert!(counts.iter().all(|count| count.abs_diff(even) < even / 3), "{counts:?}");
	}

	/// A texel's shift says little of its neighbour's: next to one another and under one another they differ by a third of the range
	/// on average, as grays picked apart do.
	#[test]
	fn neighbours_are_picked_apart() {
		let (grays, side) = (grays(), SIDE as usize);
		for step in [1, side] {
			let apart: usize = (0..grays.len()).map(|index| grays[index].abs_diff(grays[(index + step) % grays.len()]) as usize).sum();
			let mean = apart as f32 / grays.len() as f32 / 255.0;
			assert!((0.28..0.39).contains(&mean), "{step} texels on: {mean}");
		}
	}

	/// The same on every machine: it is worked out, not read.
	#[test]
	fn the_noise_is_worked_out_the_same_every_time() {
		let image = image();
		assert_eq!((image.width, image.height), (SIDE, SIDE));
		assert_eq!(&grays()[..4], [0x3c, 0x5e, 0x81, 0xb4]);
	}
}
