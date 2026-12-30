// Shared field definition. The draw crate also gives the vertex its native wgpu layout.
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
