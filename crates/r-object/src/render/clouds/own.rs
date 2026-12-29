//! Terrain Clouds' two volumes where a machine has no Roblox install (public CI, a server): the shape the clouds are cut out of and
//! the detail that eats into their edges (clouds.wgsl `cloud_field`), standing in for the install's `sky/clouds.dds` and
//! `sky/cloudDetail3D.dds` (`super::stand_in`), which r-object reads where there is one. The documentation says what Cover, Density and Color do to the clouds
//! (reference/engine/classes/Clouds, environment/clouds) and nothing of their shapes, so those are r-object's own choice: smooth
//! noise, in heaps that keep off the layer's bottom and thin out towards its top. The same on every machine: whole numbers and
//! floats' sums and products alone make them.

use super::TUNING;

/// A volume: its size (across, across and up through the layer) and each level's texels, the first across fastest; every level
/// after the first is half as large each way, down to one texel.
pub(in crate::render) struct Volume {
	pub size: [u32; 3],
	pub levels: Vec<Vec<u8>>,
}

/// Numbers from 0 up to 1 in a fixed order: the top 24 bits of each step of a linear congruential generator (Knuth, The Art of
/// Computer Programming, volume 2, section 3.2.1; the multiplier and increment are the ones Numerical Recipes gives for 32 bits).
struct Numbers(u32);

impl Numbers {
	fn next(&mut self) -> f32 {
		self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
		(self.0 >> 8) as f32 / 16_777_216.0
	}
}

/// Smooth noise over a volume of `size` that repeats past its edges: for each of `octaves` (a lattice's cells each way and its
/// weight) a lattice of numbers, blended between its points by a smooth step, the octaves summed.
fn noise(size: [u32; 3], octaves: &[([u32; 3], f32)], numbers: &mut Numbers) -> Vec<f32> {
	let mut field = vec![0.0f32; (size[0] * size[1] * size[2]) as usize];
	for &(cells, weight) in octaves {
		let lattice: Vec<f32> = (0..cells[0] * cells[1] * cells[2]).map(|_| numbers.next()).collect();
		let at = |x: u32, y: u32, z: u32| lattice[(((z % cells[2]) * cells[1] + y % cells[1]) * cells[0] + x % cells[0]) as usize];
		// each texel's cell along an axis and how far through it the texel's middle is, smoothed
		let along = |axis: usize| -> Vec<(u32, f32)> {
			(0..size[axis])
				.map(|texel| {
					let place = (texel as f32 + 0.5) * cells[axis] as f32 / size[axis] as f32;
					let through = place - place.floor();
					(place.floor() as u32, through * through * (3.0 - 2.0 * through))
				})
				.collect()
		};
		let (across, along_y, up) = (along(0), along(1), along(2));
		let mix = |from: f32, to: f32, by: f32| from + (to - from) * by;
		let mut index = 0;
		for &(z, by_z) in &up {
			for &(y, by_y) in &along_y {
				for &(x, by_x) in &across {
					let low = mix(mix(at(x, y, z), at(x + 1, y, z), by_x), mix(at(x, y + 1, z), at(x + 1, y + 1, z), by_x), by_y);
					let high = mix(mix(at(x, y, z + 1), at(x + 1, y, z + 1), by_x), mix(at(x, y + 1, z + 1), at(x + 1, y + 1, z + 1), by_x), by_y);
					field[index] += weight * mix(low, high, by_z);
					index += 1;
				}
			}
		}
	}
	field
}

/// A field's values as bytes spread evenly from `lowest` to 1 in their order: as many texels at every level between, so a
/// threshold a share of the way up cuts that share of the volume off.
fn spread(field: &[f32], lowest: f32) -> Vec<u8> {
	let mut order: Vec<u32> = (0..field.len() as u32).collect();
	order.sort_unstable_by(|a, b| field[*a as usize].total_cmp(&field[*b as usize]).then(a.cmp(b)));
	let last = (field.len() - 1).max(1) as f32;
	let mut texels = vec![0u8; field.len()];
	for (rank, index) in order.into_iter().enumerate() {
		texels[index as usize] = ((lowest + (1.0 - lowest) * rank as f32 / last) * 255.0).round() as u8;
	}
	texels
}

/// A volume from its first level: each next level's texel is the mean of the texels it covers.
fn with_levels(size: [u32; 3], first: Vec<u8>) -> Volume {
	let mut levels = vec![first];
	let mut from = size;
	while from != [1, 1, 1] {
		let to = from.map(|side| (side / 2).max(1));
		let covers = [from[0] / to[0], from[1] / to[1], from[2] / to[2]];
		let last = levels.last().unwrap_or_else(|| unreachable!());
		let mut texels = Vec::with_capacity((to[0] * to[1] * to[2]) as usize);
		for z in 0..to[2] {
			for y in 0..to[1] {
				for x in 0..to[0] {
					let mut sum = 0;
					for dz in 0..covers[2] {
						for dy in 0..covers[1] {
							for dx in 0..covers[0] {
								sum += last[(((z * covers[2] + dz) * from[1] + y * covers[1] + dy) * from[0] + x * covers[0] + dx) as usize] as u32;
							}
						}
					}
					let count = covers[0] * covers[1] * covers[2];
					texels.push(((sum + count / 2) / count) as u8);
				}
			}
		}
		levels.push(texels);
		from = to;
	}
	Volume { size, levels }
}

const SHAPE: [u32; 3] = [128, 128, 32];
const DETAIL: [u32; 3] = [32, 32, 32];

/// The shape: cloud where it is low. Noise of heaps a twelfth of the volume across with coarser and finer noise over it, raised
/// steeply over the layer's bottom fifth and more gently all the way up, so the clouds have a floor and round off above. No
/// texel is under the detail's amplitude ([`TUNING`]), so that at Cover 0, where the threshold is 0, the detail cuts no cloud
/// out, and every level over that holds as many texels as any other.
fn shape() -> Volume {
	let mut field = noise(SHAPE, &[([4, 4, 1], 0.6), ([12, 12, 2], 1.0), ([24, 24, 4], 0.5), ([48, 48, 8], 0.25)], &mut Numbers(1));
	for (index, value) in field.iter_mut().enumerate() {
		let up = ((index as u32 / (SHAPE[0] * SHAPE[1])) as f32 + 0.5) / SHAPE[2] as f32;
		let under = (1.0 - up / 0.2).max(0.0);
		*value += 1.5 * under * under + 0.8 * up * up;
	}
	with_levels(SHAPE, spread(&field, TUNING.detail))
}

/// The detail: finer noise, as much of it at every level from 0 to 1.
fn detail() -> Volume {
	let field = noise(DETAIL, &[([4, 4, 4], 1.0), ([8, 8, 8], 0.5), ([16, 16, 16], 0.25)], &mut Numbers(2));
	with_levels(DETAIL, spread(&field, 0.0))
}

#[cfg(test)]
thread_local! {
	/// How often this thread asked for the volumes
	pub(in crate::render) static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The shape and the detail, made once.
pub(in crate::render) fn volumes() -> &'static (Volume, Volume) {
	#[cfg(test)]
	ASKED.set(ASKED.get() + 1);
	static MADE: std::sync::OnceLock<(Volume, Volume)> = std::sync::OnceLock::new();
	MADE.get_or_init(|| (shape(), detail()))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_volumes_halve_down_to_a_texel() {
		let (shape, detail) = volumes();
		assert_eq!(shape.levels.iter().map(Vec::len).collect::<Vec<_>>(), [128 * 128 * 32, 64 * 64 * 16, 32 * 32 * 8, 16 * 16 * 4, 8 * 8 * 2, 4 * 4, 2 * 2, 1]);
		assert_eq!(detail.levels.iter().map(Vec::len).collect::<Vec<_>>(), [32 * 32 * 32, 16 * 16 * 16, 8 * 8 * 8, 4 * 4 * 4, 2 * 2 * 2, 1]);
		let level = with_levels([4, 2, 1], vec![0, 10, 20, 30, 40, 50, 60, 70]);
		assert_eq!(level.levels[1..], [vec![25, 45], vec![35]], "each texel the mean of those under it");
	}

	/// Every level of the shape from the detail's amplitude to 1 holds as much of the volume, and the detail every level from 0
	/// to 1: Cover's threshold cuts off the share of the volume that it is of the way up.
	#[test]
	fn as_much_of_a_volume_lies_at_every_level() {
		let (shape, detail) = volumes();
		let lowest = (TUNING.detail * 255.0).round() as u8;
		assert_eq!(shape.levels[0].iter().min(), Some(&lowest), "no cloud at Cover 0, whatever the detail");
		assert_eq!((shape.levels[0].iter().max(), detail.levels[0].iter().min(), detail.levels[0].iter().max()), (Some(&255), Some(&0), Some(&255)));
		for (name, texels, lowest) in [("shape", &shape.levels[0], lowest as usize), ("detail", &detail.levels[0], 0)] {
			let quarter = (255 - lowest) / 4;
			let shares: Vec<f32> = (0..4).map(|part| texels.iter().filter(|texel| (**texel as usize - lowest) / quarter.max(1) == part).count() as f32 / texels.len() as f32).collect();
			assert!(shares.iter().all(|share| (share - 0.25).abs() < 0.01), "{name}: {shares:?}");
		}
	}

	/// The clouds are heaps, not specks: a texel is mostly near its neighbour's level across the layer, and the layer's bottom and
	/// top hold less cloud than its middle.
	#[test]
	fn the_shape_is_smooth_and_keeps_off_the_layers_bottom() {
		let (shape, _) = volumes();
		let [wide, _, high] = shape.size.map(|side| side as usize);
		let texels = &shape.levels[0];
		let steps: Vec<f32> = (0..texels.len() - 1).filter(|index| index % wide != wide - 1).map(|index| (texels[index] as f32 - texels[index + 1] as f32).abs()).collect();
		let mean = steps.iter().sum::<f32>() / steps.len() as f32;
		assert!(mean < 8.0, "a neighbour is {mean} of 255 off on average");
		let low = |slice: usize| texels[slice * wide * wide..(slice + 1) * wide * wide].iter().filter(|texel| **texel < 128).count() as f32 / (wide * wide) as f32;
		assert!(low(0) < 0.01 && low(high - 1) < 0.05 && low(high / 3) > 0.6, "{} {} {}", low(0), low(high - 1), low(high / 3));
	}

	#[test]
	fn the_volumes_are_worked_out_the_same_every_time() {
		assert_eq!(shape().levels, volumes().0.levels);
		let mut numbers = Numbers(1);
		assert_eq!([numbers.next(), numbers.next()], [0.2364555, 0.36927062]);
	}
}
