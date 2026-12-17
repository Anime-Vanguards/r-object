//! `PartOperation.SmoothingAngle`.

use std::collections::HashMap;

use crate::Mesh;

impl Mesh {
	/// Smooths the normals of a solid modeled part at its SmoothingAngle, in degrees: "a threshold value between face normals on a
	/// solid modeled part. If the normal difference is less than the value, normals will be adjusted to smooth the difference", and
	/// "smoothing does not affect the normals between different materials or different colors"
	/// (reference/engine/classes/PartOperation). Where corners of one colour meet, each takes the mean of the normals there that
	/// lean less than the angle from its own, each weighted by the angle its triangles' corners cover. Normals that already agree
	/// stay as they are.
	pub fn smooth(&mut self, degrees: f32) {
		if degrees.is_nan() || degrees <= 0.0 || self.normals.len() != self.positions.len() {
			return;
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
		let key = |vertex: usize| (self.positions[vertex].map(|value| (value * 1e4).round() as i64), self.colors.get(vertex).copied());
		let mut meeting: HashMap<_, Vec<usize>> = HashMap::with_capacity(self.positions.len());
		for (vertex, weight) in weights.iter().enumerate() {
			if *weight > 0.0 {
				meeting.entry(key(vertex)).or_default().push(vertex);
			}
		}
		let least = degrees.min(180.0).to_radians().cos();
		let own = self.normals.clone();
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
					self.normals[vertex] = smoothed;
				}
			}
		}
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
