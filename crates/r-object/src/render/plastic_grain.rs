//! Pre-2022 Plastic's grain, for a machine without a Roblox install to read its own from (own_art). The documentation says of it only that "The default
//! Plastic material has a very light texture, while the SmoothPlastic material has no texture at all" (reference/engine/classes/BasePart,
//! Material), so what the grain looks like is r-object's own choice: low round bumps of four widths over one another, the widest
//! about a tenth of a tile across, the same on every machine. It is the normal map of one tile, and tiles join: mesh.wgsl repeats it
//! (detail_slopes) as often as render::materials::DETAIL_PRE2022 says.

use super::texels;
use r_object_image::Image;

/// A tile's side in texels.
pub(super) const SIDE: usize = 512;

/// The widths bumps are smoothed over, in texels. The widest still show in the level 16 texels a side, so the grain shows across a
/// room and leaves with distance, as the smaller levels flatten.
const BUMPS: [usize; 4] = [4, 8, 16, 32];

/// How steep the bumps of each width are: the root mean square of their slopes.
const STEEP: f64 = 0.03;

/// Each height the sum of the `across` heights from it on, along its row or (`down`) down its column, past the tile's edge from its
/// other edge on.
fn summed(heights: &[i64], across: usize, down: bool) -> Vec<i64> {
	let mut sums = vec![0; heights.len()];
	for line in 0..SIDE {
		// the texel `along` texels into this row or column
		let at = |along: usize| if down { along % SIDE * SIDE + line } else { line * SIDE + along % SIDE };
		let mut sum: i64 = (0..across).map(|along| heights[at(along)]).sum();
		for along in 0..SIDE {
			sums[at(along)] = sum;
			sum += heights[at(along + across)] - heights[at(along)];
		}
	}
	sums
}

/// The heights of bumps `across` texels wide, row by row: a height picked for every texel, then, three times over, each the sum of
/// the `across` by `across` heights from it on, which rounds the bumps. Whole numbers: no machine rounds them its own way.
fn bumps(state: &mut u32, across: usize) -> Vec<i64> {
	let mut heights: Vec<i64> = (0..SIDE * SIDE)
		.map(|_| {
			// the top byte of each step of a 32-bit xorshift generator (Marsaglia, "Xorshift RNGs", Journal of Statistical Software
			// 8 (14), 2003, with its shifts of 13, 17 and 5)
			*state ^= *state << 13;
			*state ^= *state >> 17;
			*state ^= *state << 5;
			(*state >> 24) as i64
		})
		.collect();
	for _ in 0..3 {
		heights = summed(&summed(&heights, across, false), across, true);
	}
	heights
}

/// The grain's slopes to the right and down, a texel each, row by row: the bumps of every width, each width's scaled to [`STEEP`].
fn slopes() -> Vec<[f64; 2]> {
	let mut state = 0x9e37_79b9_u32;
	let mut slopes = vec![[0.0; 2]; SIDE * SIDE];
	for across in BUMPS {
		let heights = bumps(&mut state, across);
		let steps: Vec<[f64; 2]> = (0..SIDE * SIDE)
			.map(|texel| {
				let (x, y) = (texel % SIDE, texel / SIDE);
				let right = heights[y * SIDE + (x + 1) % SIDE] - heights[y * SIDE + (x + SIDE - 1) % SIDE];
				let down = heights[(y + 1) % SIDE * SIDE + x] - heights[(y + SIDE - 1) % SIDE * SIDE + x];
				[right as f64, down as f64]
			})
			.collect();
		let squares: f64 = steps.iter().map(|[right, down]| right * right + down * down).sum();
		let scale = STEEP / (squares / (2 * SIDE * SIDE) as f64).sqrt();
		for (slope, [right, down]) in slopes.iter_mut().zip(steps) {
			slope[0] += right * scale;
			slope[1] += down * scale;
		}
	}
	slopes
}

/// The grain's levels, the largest first, RGBA8 with the normal's x in red and y in green, as render::detail holds its layers. The
/// smaller levels are each the renormalised average of the one before ([`texels::normal_mips`]).
pub(super) fn levels() -> Vec<Vec<u8>> {
	let stored = |value: f64| ((value * 0.5 + 0.5) * 255.0 + 0.5) as u8;
	let pixels = slopes()
		.into_iter()
		.flat_map(|[right, down]| {
			// the normal of a surface that rises `right` over a texel to the right and `down` over a texel down
			let length = (1.0 + right * right + down * down).sqrt();
			[stored(-right / length), stored(-down / length), stored(1.0 / length), 255]
		})
		.collect();
	let mut image = Image::from_rgba8(SIDE as u32, SIDE as u32, pixels);
	texels::normal_mips(&mut image);
	image.levels
}

#[cfg(test)]
mod tests {
	use super::*;

	/// How far a level's normals lean from straight up: the root mean square of their x and y.
	fn lean(level: &[u8]) -> f64 {
		let squares: f64 = level.chunks_exact(4).flat_map(|texel| [texel[0], texel[1]]).map(|stored| (stored as f64 / 127.5 - 1.0).powi(2)).sum();
		(squares / (level.len() / 2) as f64).sqrt()
	}

	/// "A very light texture": the slopes are small, 0.06 as a root mean square and none over a third, and they lean no way overall,
	/// so a face is as bright with the grain as without.
	#[test]
	fn the_grain_is_very_light() {
		let slopes = slopes();
		let count = (2 * SIDE * SIDE) as f64;
		let mean_square = slopes.iter().flatten().map(|slope| slope * slope).sum::<f64>() / count;
		assert!((0.055..0.065).contains(&mean_square.sqrt()), "{}", mean_square.sqrt());
		let steepest = slopes.iter().flatten().fold(0.0f64, |steepest, slope| steepest.max(slope.abs()));
		assert!(steepest < 1.0 / 3.0, "{steepest}");
		for way in 0..2 {
			let mean = slopes.iter().map(|slope| slope[way]).sum::<f64>() / (SIDE * SIDE) as f64;
			assert!(mean.abs() < 1e-9, "way {way}: {mean}");
		}
	}

	/// Tiles join: the grain changes no more from a tile's last texel to the next tile's first than between two texels inside it.
	#[test]
	fn tiles_join() {
		let level = &levels()[0];
		let step = |a: usize, b: usize| level[a * 4].abs_diff(level[b * 4]) as usize + level[a * 4 + 1].abs_diff(level[b * 4 + 1]) as usize;
		let inside: usize = (0..SIDE * SIDE).filter(|texel| texel % SIDE != SIDE - 1).map(|texel| step(texel, texel + 1)).sum();
		let inside = inside as f64 / (SIDE * (SIDE - 1)) as f64;
		let across: usize = (0..SIDE).map(|y| step(y * SIDE + SIDE - 1, y * SIDE)).sum();
		let under: usize = (0..SIDE).map(|x| step((SIDE - 1) * SIDE + x, x)).sum();
		for edge in [across, under] {
			let edge = edge as f64 / SIDE as f64;
			assert!(edge < inside * 1.5, "{edge} across an edge, {inside} inside");
		}
	}

	/// The grain shows across a room and leaves with distance: a level a side long, the chain down to one texel; the level 16 texels a
	/// side still leans over a third as much as the largest, the level 4 texels a side under an eighth.
	#[test]
	fn the_grain_leaves_with_distance() {
		let levels = levels();
		assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), (0..10).map(|level| (SIDE >> level) * (SIDE >> level) * 4).collect::<Vec<_>>());
		let leans: Vec<f64> = levels.iter().map(|level| lean(level)).collect();
		assert!(leans.windows(2).take(7).all(|pair| pair[1] < pair[0]), "{leans:?}");
		assert!(leans[5] > leans[0] / 3.0 && leans[7] < leans[0] / 8.0, "{leans:?}");
	}

	/// The same on every machine: it is worked out, not read.
	#[test]
	fn the_grain_is_worked_out_the_same_every_time() {
		assert_eq!(&levels()[0][..16], [137, 133, 255, 255, 133, 135, 255, 255, 132, 136, 255, 255, 132, 136, 255, 255]);
	}
}
