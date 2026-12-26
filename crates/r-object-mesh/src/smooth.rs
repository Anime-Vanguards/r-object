//! `PartOperation.SmoothingAngle`.

use std::collections::HashMap;

use crate::Mesh;

/// The most corners at one point that are simply compared with each other. Past it, corners with the same normal share one comparison.
const FEW_CORNERS: usize = 32;
/// The most normals at one point that are each compared with every corner there. Past it, near normals are taken together ([`roughly`]).
/// Far above what a model has: the tip of a cone has as many as the cone has sides.
const MOST_NORMALS: usize = 1024;
/// How many steps from 0 to 1 [`roughly`] tells apart on each axis of a normal: about 7 degrees, some 1,200 directions in all.
const ROUGH_STEPS: f32 = 8.0;

/// A corner's normal and the angle its triangles cover there.
type Corner = ([f32; 3], f32);

/// What [`Mesh::smooth`] did.
#[derive(Default)]
struct Work {
	/// Normals compared with each other.
	compared: u64,
	/// Points smoothed by the rougher rule.
	rough: usize,
}

impl Mesh {
	/// Smooths the normals of a solid modeled part at its SmoothingAngle, in degrees: "a threshold value between face normals on a
	/// solid modeled part. If the normal difference is less than the value, normals will be adjusted to smooth the difference", and
	/// "smoothing does not affect the normals between different materials or different colors"
	/// (reference/engine/classes/PartOperation). Where corners of one colour meet, each takes the mean of the normals there that
	/// lean less than the angle from its own, each weighted by the angle its triangles' corners cover. Normals that already agree
	/// stay as they are.
	///
	/// Gives the number of points where more than [`MOST_NORMALS`] different normals meet: there, normals a few degrees apart are taken
	/// as one. So the time grows with the size of the mesh, however its corners meet.
	#[must_use = "says how many points were only smoothed roughly"]
	pub fn smooth(&mut self, degrees: f32) -> usize {
		self.smooth_counted(degrees).rough
	}

	fn smooth_counted(&mut self, degrees: f32) -> Work {
		let mut work = Work::default();
		if degrees.is_nan() || degrees <= 0.0 || self.normals.len() != self.positions.len() {
			return work;
		}
		let mut weights = vec![0.0f32; self.positions.len()];
		for triangle in self.indices.chunks_exact(3) {
			for corner in 0..3 {
				let at = |step: usize| self.positions[triangle[(corner + step) % 3] as usize];
				let (here, next, last) = (at(0), at(1), at(2));
				let (a, b) = (unit(sub(next, here)), unit(sub(last, here)));
				weights[triangle[corner] as usize] += dot(a, b).clamp(-1.0, 1.0).acos();
			}
		}
		let least = degrees.min(180.0).to_radians().cos();
		let (order, ends) = self.meeting(&weights);
		let mut corners: Vec<Corner> = Vec::new();
		let mut start = 0;
		for end in ends {
			let here = &order[start..end];
			start = end;
			if here.len() < 2 {
				continue;
			}
			corners.clear();
			corners.extend(here.iter().map(|&vertex| (self.normals[vertex as usize], weights[vertex as usize])));
			let mut set = |corner: usize, sum: [f32; 3]| {
				let smoothed = unit(sum);
				if smoothed != [0.0; 3] {
					self.normals[here[corner] as usize] = smoothed;
				}
			};
			if corners.len() <= FEW_CORNERS {
				for corner in 0..corners.len() {
					set(corner, gather(&corners, corner, least).0);
				}
				work.compared += (corners.len() * corners.len()) as u64;
			} else if !by_normal(&corners, least, &mut work, &mut set) {
				roughly(&corners, least, &mut work, |corner, normal| self.normals[here[corner] as usize] = normal);
			}
		}
		work
	}

	/// The vertices that triangles use, those at one point and of one colour side by side and in their own order, and where each such
	/// point's end.
	fn meeting(&self, weights: &[f32]) -> (Vec<u32>, Vec<usize>) {
		let mut points: HashMap<([i64; 3], u64), u32> = HashMap::with_capacity(self.positions.len());
		let mut ends: Vec<usize> = Vec::new();
		let mut point_of = vec![u32::MAX; self.positions.len()];
		for (vertex, weight) in weights.iter().enumerate() {
			if *weight > 0.0 {
				let color = self.colors.get(vertex).map_or(u64::MAX, |color| u32::from_le_bytes(*color).into());
				let point = *points.entry((self.positions[vertex].map(|value| (value * 1e4).round() as i64), color)).or_insert_with(|| {
					ends.push(0);
					ends.len() as u32 - 1
				});
				point_of[vertex] = point;
				ends[point as usize] += 1;
			}
		}
		// each point's count becomes where its vertices start, and filling them in moves that to their end
		let mut total = 0;
		for end in &mut ends {
			total += std::mem::replace(end, total);
		}
		let mut order = vec![0u32; total];
		for (vertex, &point) in point_of.iter().enumerate() {
			if point != u32::MAX {
				let next = &mut ends[point as usize];
				order[*next] = vertex as u32;
				*next += 1;
			}
		}
		(order, ends)
	}
}

/// The weighted sum of the normals that lean less than the angle from a corner's own, its own always among them, and whether any does.
fn gather(corners: &[Corner], corner: usize, least: f32) -> ([f32; 3], bool) {
	let own = corners[corner].0;
	let (mut sum, mut any) = ([0.0f32; 3], false);
	for (at, &(normal, weight)) in corners.iter().enumerate() {
		let near = dot(own, normal) > least;
		if at == corner || near {
			sum = std::array::from_fn(|axis| sum[axis] + normal[axis] * weight);
		}
		any |= near;
	}
	(sum, any)
}

/// Smooths the corners at one point to the bit as [`gather`] does for each, but gathers only once for each different normal. False,
/// with corners left over, when that is more than [`MOST_NORMALS`] times.
fn by_normal(corners: &[Corner], least: f32, work: &mut Work, set: &mut impl FnMut(usize, [f32; 3])) -> bool {
	enum Known {
		/// Every corner with this normal has this sum.
		Sum([f32; 3]),
		/// No normal is near this one, itself included (the angle is so small that rounding decides, or its length isn't 1).
		Alone,
		/// This normal isn't near itself but another is near it, so each corner has a sum of its own.
		Each,
	}
	let mut known: HashMap<[u32; 3], Known> = HashMap::new();
	let mut gathered = 0;
	for (corner, &(normal, weight)) in corners.iter().enumerate() {
		let bits = normal.map(f32::to_bits);
		match known.get(&bits) {
			Some(Known::Sum(sum)) => {
				set(corner, *sum);
				continue;
			}
			Some(Known::Alone) => {
				set(corner, normal.map(|value| 0.0 + value * weight));
				continue;
			}
			Some(Known::Each) | None => {}
		}
		if gathered == MOST_NORMALS {
			return false;
		}
		gathered += 1;
		work.compared += corners.len() as u64;
		let (sum, any) = gather(corners, corner, least);
		let same = match (dot(normal, normal) > least, any) {
			(true, _) => Known::Sum(sum),
			(false, true) => Known::Each,
			(false, false) => Known::Alone,
		};
		known.insert(bits, same);
		set(corner, sum);
	}
	true
}

/// Smooths the corners at one point with the normals of about one direction taken as one, their weighted mean. A corner that leans
/// from that mean by the angle or more keeps its normal.
fn roughly(corners: &[Corner], least: f32, work: &mut Work, mut set: impl FnMut(usize, [f32; 3])) {
	let mut directions: HashMap<[i8; 3], usize> = HashMap::new();
	let mut sums: Vec<[f32; 3]> = Vec::new();
	let mut direction_of = Vec::with_capacity(corners.len());
	for &(normal, weight) in corners {
		let direction = *directions.entry(unit(normal).map(|value| (value * ROUGH_STEPS).round() as i8)).or_insert_with(|| {
			sums.push([0.0; 3]);
			sums.len() - 1
		});
		sums[direction] = std::array::from_fn(|axis| sums[direction][axis] + normal[axis] * weight);
		direction_of.push(direction);
	}
	let means: Vec<Corner> = sums.iter().map(|&sum| (unit(sum), dot(sum, sum).sqrt())).collect();
	work.rough += 1;
	work.compared += (means.len() * means.len()) as u64;
	let smoothed: Vec<[f32; 3]> = (0..means.len()).map(|direction| unit(gather(&means, direction, least).0)).collect();
	for (corner, &direction) in direction_of.iter().enumerate() {
		let own = corners[corner].0;
		let near = dot(unit(own), means[direction].0) > least && smoothed[direction] != [0.0; 3];
		set(corner, if near { smoothed[direction] } else { own });
	}
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
	std::array::from_fn(|axis| a[axis] - b[axis])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
	a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn unit(v: [f32; 3]) -> [f32; 3] {
	let length = dot(v, v).sqrt();
	if length > 1e-12 { v.map(|value| value / length) } else { [0.0; 3] }
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The rule as it reads: every corner at a point is compared with every other there.
	fn plain(mesh: &mut Mesh, degrees: f32) {
		let mut weights = vec![0.0f32; mesh.positions.len()];
		for triangle in mesh.indices.chunks_exact(3) {
			for corner in 0..3 {
				let at = |step: usize| mesh.positions[triangle[(corner + step) % 3] as usize];
				let (here, next, last) = (at(0), at(1), at(2));
				let (a, b) = (unit(sub(next, here)), unit(sub(last, here)));
				weights[triangle[corner] as usize] += dot(a, b).clamp(-1.0, 1.0).acos();
			}
		}
		let key = |vertex: usize| (mesh.positions[vertex].map(|value| (value * 1e4).round() as i64), mesh.colors.get(vertex).copied());
		let mut meeting: HashMap<_, Vec<usize>> = HashMap::with_capacity(mesh.positions.len());
		for (vertex, weight) in weights.iter().enumerate() {
			if *weight > 0.0 {
				meeting.entry(key(vertex)).or_default().push(vertex);
			}
		}
		let least = degrees.min(180.0).to_radians().cos();
		let own = mesh.normals.clone();
		for corners in meeting.values().filter(|corners| corners.len() > 1) {
			for &vertex in corners {
				let mut sum = [0.0f32; 3];
				for &other in corners {
					if other == vertex || dot(own[vertex], own[other]) > least {
						sum = std::array::from_fn(|axis| sum[axis] + own[other][axis] * weights[other]);
					}
				}
				let smoothed = unit(sum);
				if smoothed != [0.0; 3] {
					mesh.normals[vertex] = smoothed;
				}
			}
		}
	}

	/// Normals every which way, the same every time for a seed.
	fn any_normals(mut seed: u32) -> impl FnMut() -> [f32; 3] {
		let mut number = move || {
			seed ^= seed << 13;
			seed ^= seed >> 17;
			seed ^= seed << 5;
			(seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
		};
		move || unit([number(), number(), number()])
	}

	/// Triangles that all have their first corner at one point, with these normals.
	fn fan(normals: impl IntoIterator<Item = [f32; 3]>) -> Mesh {
		let mut mesh = Mesh::default();
		for (at, normal) in normals.into_iter().enumerate() {
			let far = 1.0 + at as f32;
			mesh.positions.extend([[0.0; 3], [far, 1.0 + (at % 7) as f32, 0.0], [far, 0.0, 1.0]]);
			mesh.normals.extend([normal; 3]);
			mesh.indices.extend([0, 1, 2].map(|corner| (at * 3 + corner) as u32));
		}
		mesh
	}

	/// The normals of a cone's sides.
	fn cone(sides: usize) -> impl Iterator<Item = [f32; 3]> {
		(0..sides).map(move |side| {
			let (sin, cos) = (side as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
			unit([cos, 0.7, sin])
		})
	}

	/// A hilly sheet of flat triangles, `side` squares each way, in bands of colour. No two triangles share a vertex.
	fn hills(side: usize) -> Mesh {
		let mut mesh = Mesh::default();
		let point = |x: usize, z: usize| [x as f32, (x as f32 * 0.9).sin() + (z as f32 * 0.7).cos(), z as f32];
		for x in 0..side {
			for z in 0..side {
				for [a, b, c] in [[point(x, z), point(x, z + 1), point(x + 1, z)], [point(x + 1, z), point(x, z + 1), point(x + 1, z + 1)]] {
					let (p, q) = (sub(b, a), sub(c, a));
					let normal = unit([p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]);
					let first = mesh.positions.len() as u32;
					mesh.positions.extend([a, b, c]);
					mesh.normals.extend([normal; 3]);
					mesh.colors.extend([[(x / 5) as u8, 0, 0, 255]; 3]);
					mesh.indices.extend([first, first + 1, first + 2]);
				}
			}
		}
		mesh
	}

	fn bits(mesh: &Mesh) -> Vec<[u32; 3]> {
		mesh.normals.iter().map(|normal| normal.map(f32::to_bits)).collect()
	}

	/// Up to [`MOST_NORMALS`] different normals at a point, the normals are the plain rule's to the bit.
	#[test]
	fn smoothing_is_the_plain_rules_to_the_bit() {
		let mut any = any_normals(7);
		let few: Vec<_> = (0..40).map(|_| any()).collect();
		let mut odd: Vec<_> = (0..120).map(|at| any().map(|value| value * if at % 2 == 0 { 1.3 } else { 0.6 })).collect();
		odd.extend([[0.0; 3], [-0.0, 0.0, 0.0], [f32::NAN, 0.0, 1.0]]);
		let meshes = [
			("hills", hills(24)),
			("a cone", fan(cone(300))),
			("a cone at the limit", fan(cone(MOST_NORMALS))),
			("few corners", fan((0..FEW_CORNERS).map(|_| any()))),
			("one more", fan((0..=FEW_CORNERS).map(|_| any()))),
			("the same normals again and again", fan((0..900).map(|at| few[at * at % few.len()]))),
			("normals of other lengths", fan((0..700).map(|at| odd[at * 31 % odd.len()]))),
		];
		for (name, mesh) in meshes {
			for degrees in [0.01, 1.0, 30.0, 89.0, 180.0] {
				let (mut expected, mut smoothed) = (mesh.clone(), mesh.clone());
				plain(&mut expected, degrees);
				assert_eq!(smoothed.smooth(degrees), 0, "{name} at {degrees}");
				assert!(bits(&smoothed) == bits(&expected), "{name} at {degrees}");
			}
		}
	}

	/// However many corners meet at one point, each takes a bounded number of comparisons.
	#[test]
	fn smoothing_takes_steps_in_line_with_the_mesh() {
		const CORNERS: usize = 60_000;
		let mut any = any_normals(11);
		let different = fan((0..CORNERS).map(|_| any()));
		// by the rule (0.6, 0, 0) isn't within 60 degrees of itself, but (1, 0, 0) is within them of it
		let short = |at: usize| if at % 2 == 0 { [0.6, 0.0, 0.0] } else { [1.0, 0.0, 0.0] };
		for (name, mesh, degrees, rough) in [
			("different normals", &different, 60.0, 1),
			("different normals, a tiny angle", &different, 0.01, 1),
			("one normal", &fan((0..CORNERS).map(|_| [0.0, 1.0, 0.0])), 60.0, 0),
			("one normal, a tiny angle", &fan((0..CORNERS).map(|_| unit([0.3, 0.5, 0.1]))), 0.001, 0),
			("short normals", &fan((0..CORNERS).map(short)), 60.0, 1),
		] {
			let work = mesh.clone().smooth_counted(degrees);
			assert!(work.compared <= 1_100 * CORNERS as u64, "{name}: {} comparisons for {CORNERS} corners", work.compared);
			assert_eq!(work.rough, rough, "{name}");
		}
	}

	/// Past the limit a point is still smoothed: to within a few degrees of the plain rule where its corners weigh the same, and never
	/// with a normal that leans much more than the angle from the corner's own. (Where a few corners weigh far more than the others, one
	/// right at the angle can count by one rule and not by the other, and the two normals then differ by up to about the angle.)
	#[test]
	fn a_point_of_very_many_normals_is_smoothed_nearly_as_others() {
		let lean = |a: &[f32; 3], b: &[f32; 3]| dot(*a, *b).clamp(-1.0, 1.0).acos().to_degrees();
		let uneven = fan(cone(3 * MOST_NORMALS));
		let mut even = uneven.clone();
		for (at, triangle) in even.positions.chunks_exact_mut(3).enumerate() {
			let far = 1.0 + at as f32;
			triangle.copy_from_slice(&[[0.0; 3], [far, 0.0, 0.0], [0.0, far, 0.0]]);
		}
		for degrees in [0.01, 5.0, 30.0, 60.0, 180.0] {
			let (mut expected, mut smoothed) = (even.clone(), even.clone());
			plain(&mut expected, degrees);
			assert_eq!(smoothed.smooth(degrees), 1);
			let furthest = smoothed.normals.iter().zip(&expected.normals).map(|(a, b)| lean(a, b)).fold(0.0, f32::max);
			assert!(furthest < if degrees < 1.0 { 0.1 } else { 8.0 }, "{furthest} degrees off at {degrees}");

			let mut smoothed = uneven.clone();
			assert_eq!(smoothed.smooth(degrees), 1);
			let furthest = smoothed.normals.iter().zip(&uneven.normals).map(|(a, b)| lean(a, b)).fold(0.0, f32::max);
			assert!(furthest < degrees + 8.0, "a normal turned {furthest} degrees at {degrees}");
		}
	}
}
