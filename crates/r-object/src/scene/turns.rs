//! Turning from one CFrame's rotation to another's the way round `CFrame:Lerp` does, for whatever goes between two: a flat Beam's
//! width between its Attachments, a motion between its keys, a tweened CFrame. Half a turn apart both ways are as long, and only the
//! last bits of the two rotations' dot decide (render::recorded_beam_half_turn_tests). So its sum is written out: the order of the
//! sums here, the steps of [`rotation`] and 0.99981 are those of r-engine's `CFrame:Lerp` (`quat_dot`, `quat_from_rot` and
//! `BLEND_ABOVE` in its patches/lune.patch, measured by what a script prints), all but one sign. glam's `Quat::dot`, which adds in
//! another order, sends 30 of the 476 pairs measured the other way.

use glam::{Affine3A, Mat3, Quat, Vec3};

/// `f` of the way from one [`rotation`] to another, as `CFrame:Lerp` turns.
pub fn lerp(rotation0: Quat, rotation1: Quat, f: f32) -> Quat {
	let (a, b) = (rotation0.to_array(), rotation1.to_array());
	let dot = (a[0] * b[0] + a[1] * b[1]) + (a[2] * b[2] + a[3] * b[3]);
	let (rotation1, dot) = if dot < 0.0 { (-rotation1, -dot) } else { (rotation1, dot) };
	// too near for a slerp's sines, and a blend gives the same there
	let (weight0, weight1) = if dot > 0.99981 {
		(1.0 - f, f)
	} else {
		let angle = dot.acos();
		(((1.0 - f) * angle).sin(), (f * angle).sin())
	};
	(rotation0 * weight0 + rotation1 * weight1).normalize()
}

/// A CFrame's rotation (it may carry scale from an odd parent; only the axes count), as [`lerp`] needs it: from the CFrame's own
/// numbers, down to their last bits, with the sign Studio's has.
pub fn rotation(cframe: &Affine3A) -> Quat {
	let mut m = Mat3::from(cframe.matrix3);
	if !(m.transpose() * m).abs_diff_eq(Mat3::IDENTITY, 1e-4) || m.determinant() < 0.0 {
		let x = m.x_axis.normalize_or(Vec3::X);
		let z = x.cross(m.y_axis).normalize_or(Vec3::Z);
		m = Mat3::from_cols(x, z.cross(x), z);
	}
	let diagonal = [m.x_axis.x, m.y_axis.y, m.z_axis.z];
	let trace = (diagonal[0] + diagonal[1]) + diagonal[2];
	if trace > 0.0 {
		let root = (trace + 1.0).sqrt();
		let scale = 0.5 / root;
		return Quat::from_xyzw((m.y_axis.z - m.z_axis.y) * scale, (m.z_axis.x - m.x_axis.z) * scale, (m.x_axis.y - m.y_axis.x) * scale, root * 0.5);
	}
	// around the largest of the diagonal, which comes out negative, where r-engine has it positive: for 10 of the
	// 476 pairs measured the dot with a rotation from above is exactly 0, and only this sign gives Studio's way. It
	// is fitted to those pairs, not seen in a number. Which branch a trace of exactly 0 takes isn't settled: the one
	// pair with one (the test's 11th) goes the same way in both
	let mut i = if diagonal[1] > diagonal[0] { 1 } else { 0 };
	if diagonal[2] > diagonal[i] {
		i = 2;
	}
	let (j, k) = ((i + 1) % 3, (i + 2) % 3);
	let root = (((1.0 + diagonal[i]) - diagonal[j.min(k)]) - diagonal[j.max(k)]).sqrt();
	let scale = -0.5 / root;
	let mut q = [0.0; 4];
	q[i] = root * -0.5;
	q[j] = (m.col(i)[j] + m.col(j)[i]) * scale;
	q[k] = (m.col(i)[k] + m.col(k)[i]) * scale;
	q[3] = (m.col(j)[k] - m.col(k)[j]) * scale;
	Quat::from_array(q)
}
