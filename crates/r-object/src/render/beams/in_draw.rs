//! What the crate `draw` has of `render::beams`, which itself is in `effects`

use bytemuck::Pod;
use bytemuck::Zeroable;
use glam::Vec3;
use r_object_scene::scene::Beam;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct BeamVertex {
	pub position: [f32; 3],
	/// (u, v) times q, and q (the local width, a beam's [`LEAST_WEIGHT`] at least): u runs along the beam (the image's y), v across it
	/// (the image's x), projectively over each segment's trapezoid (beam-texture: taper); a trail's q is 1
	pub uvq: [f32; 3],
	/// sRGB Color and opacity (1 - Transparency) here
	pub color: [f32; 4],
	/// x emission (Brightness · BEAM_RADIANCE), y LightInfluence, z LightEmission, w ZOffset: `position` is that far towards the camera from
	/// where the ribbon stands and takes its light
	pub params: [f32; 4],
}

impl BeamVertex {
	const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4];

	#[doc(hidden)]
	pub fn layout() -> wgpu::VertexBufferLayout<'static> {
		wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<BeamVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRIBUTES }
	}
}

/// The box holding every point of a beam where it stands, before its ZOffset: its curve's control points (the curve
/// stays within them), widened by half its width; for a straight beam its ends and half its width.
#[doc(hidden)]
pub fn extent(beam: &Beam) -> (Vec3, Vec3) {
	let points = control(beam);
	let reach = Vec3::splat(beam.width0.abs().max(beam.width1.abs()) * 0.5);
	let (low, high) = points.iter().fold((points[0], points[0]), |(low, high), point| (low.min(*point), high.max(*point)));
	(low - reach, high + reach)
}

/// A beam's cubic Bézier: P1 CurveSize0 along Attachment0's X axis, P2 CurveSize1 against Attachment1's (beam-shape:
/// curve); a straight beam is cut evenly (beam-color: gradient3-s10 keeps a vertex at 0.3).
#[doc(hidden)]
pub fn control(beam: &Beam) -> [Vec3; 4] {
	let (a0, a1) = (&beam.attachment0, &beam.attachment1);
	let (start, end) = (Vec3::from(a0.translation), Vec3::from(a1.translation));
	if beam.curve_size0 == 0.0 && beam.curve_size1 == 0.0 {
		[start, start.lerp(end, 1.0 / 3.0), start.lerp(end, 2.0 / 3.0), end]
	} else {
		[start, start + Vec3::from(a0.matrix3.x_axis).normalize_or_zero() * beam.curve_size0, end - Vec3::from(a1.matrix3.x_axis).normalize_or_zero() * beam.curve_size1, end]
	}
}
