//! CPU instance and light records and the view bounds shared by passes.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct InstanceData {
	#[doc(hidden)]
	pub model: [[f32; 4]; 4],
	#[doc(hidden)]
	pub normal_matrix: [[f32; 4]; 4],
	#[doc(hidden)]
	pub color: [f32; 4],
	#[doc(hidden)]
	pub params: [f32; 4],
	#[doc(hidden)]
	pub size: [f32; 4],
	#[doc(hidden)]
	pub flags: [u32; 4],
	#[doc(hidden)]
	pub tiling: [f32; 4],
	#[doc(hidden)]
	pub part_inverse: [[f32; 4]; 4],
	#[doc(hidden)]
	pub specular: [f32; 4],
	#[doc(hidden)]
	pub material: [f32; 4],
	#[doc(hidden)]
	pub texture: [f32; 4],
	#[doc(hidden)]
	pub tint: [f32; 4],
	#[doc(hidden)]
	pub lobe: [f32; 4],
	/// The box round the part's cluster (xyz, w unused; [`cluster_boxes`]), for faces turned from the sun
	#[doc(hidden)]
	pub cluster_low: [f32; 4],
	#[doc(hidden)]
	pub cluster_high: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct LightData {
	#[doc(hidden)]
	pub position: [f32; 4],
	#[doc(hidden)]
	pub direction: [f32; 4],
	#[doc(hidden)]
	pub color: [f32; 4],
	#[doc(hidden)]
	pub right: [f32; 4],
	#[doc(hidden)]
	pub up: [f32; 4],
	/// x: the first of its six shadow map layers (-1 without Shadows), y 1 with Shadows, z how far
	/// behind a SurfaceLight's face its shadow is cast from, w its faces' texels a side
	#[doc(hidden)]
	pub shadow: [f32; 4],
	/// What its voxels give particles, beams, trails and far surfaces (common.wgsl `voxel_light`):
	/// rgb 1.98 · Brightness · Color², Color as `voxel_channel` has it, w how far from the light they reach
	#[doc(hidden)]
	pub voxel_color: [f32; 4],
	/// x: 1 when far surfaces take its voxels, 0 for a light placed with a playback (light-latency);
	/// y: what its shadow's depth goes over: its Range ([`shared_graze_ranges`]), a SurfaceLight's from its shadow's point
	/// behind the face; z: the tangent of half its Angle when its map is one aimed face (0: six faces); w: the first of its
	/// shadow's moment layers in `light_point_moments`
	#[doc(hidden)]
	pub extra: [f32; 4],
	/// rgb: 1 for each channel of its Color a client cannot light with ([`light_void`]), 0 otherwise; w unused
	#[doc(hidden)]
	pub blackout: [f32; 4],
}

impl LightData {
	/// Where it is and how far its voxels reach round there, a SurfaceLight's face's half extents added.
	#[doc(hidden)]
	pub fn voxel_reach(&self) -> (Vec3, f32) {
		(Vec3::new(self.position[0], self.position[1], self.position[2]), self.voxel_color[3] + self.right[3] + self.up[3])
	}
}

/// A view's four sides and its near plane (reversed Z: depth at most 1), a place in the view on the positive side of each.
#[doc(hidden)]
pub fn view_planes(view_projection: Mat4) -> [Vec4; 5] {
	let rows = [view_projection.row(0), view_projection.row(1), view_projection.row(2), view_projection.row(3)];
	[rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[3] - rows[2]]
}

/// From this distance surfaces start taking the lights' voxels (common.wgsl LOCAL_LIGHT_FAR_START)
#[doc(hidden)]
pub const LOCAL_LIGHT_FAR_START: f32 = 580.0;

/// How far towards the camera the corners of a particle read the voxels (`particles::in_light::carried`), studs.
pub const PARTICLE_READ: f32 = 6.0;

/// The box `points` span, grown by `margin` (None without any).
#[doc(hidden)]
pub fn bounds(points: impl Iterator<Item = Vec3>, margin: f32) -> Option<(Vec3, Vec3)> {
	points.fold(None, |bounds: Option<(Vec3, Vec3)>, point| Some(bounds.map_or((point, point), |(low, high)| (low.min(point), high.max(point))))).map(|(low, high)| (low - Vec3::splat(margin), high + Vec3::splat(margin)))
}

/// Two boxes' union.
#[doc(hidden)]
pub fn union(a: Option<(Vec3, Vec3)>, b: Option<(Vec3, Vec3)>) -> Option<(Vec3, Vec3)> {
	match (a, b) {
		(Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
		(a, b) => a.or(b),
	}
}

/// f32 → IEEE half (round to nearest, no denormal handling needed for colour data).
#[doc(hidden)]
pub fn half(value: f32) -> u16 {
	let bits = value.to_bits();
	let sign = ((bits >> 16) & 0x8000) as u16;
	let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
	let mantissa = bits & 0x7f_ffff;
	if exponent <= 0 {
		return sign;
	}
	if exponent >= 31 {
		return sign | 0x7c00;
	}
	// (added: a mantissa that rounds up to the next power of two carries into the exponent)
	let rounded = ((exponent as u32) << 10) + ((mantissa + 0x1000) >> 13);
	sign | rounded.min(0x7bff) as u16
}

/// How far from the camera effects take the voxels' light (common.wgsl VOXEL_LIGHT_REACH), studs.
pub const LIGHT_REACH: f32 = 493.0;

/// The point a view's focus is at, which the client's per-pixel lighting follows (Camera.Focus; crate::quality::
/// Quality::lit_radius): what a look-at or orbit camera looks at, else the camera itself.
#[doc(hidden)]
pub fn view_focus(spec: &super::camera::CameraSpec, camera: &super::camera::Camera, bounds: Option<(Vec3, Vec3)>) -> Vec3 {
	use super::camera::CameraSpec;
	match spec {
		CameraSpec::LookAt { target, .. } => Vec3::from(*target),
		CameraSpec::Orbit { target: Some(target), .. } => Vec3::from(*target),
		CameraSpec::Orbit { target: None, .. } => bounds.map_or(camera.eye, |(low, high)| (low + high) * 0.5),
		CameraSpec::Instance(instance) => instance.focus.map_or(camera.stand(), Vec3::from),
		CameraSpec::CFrame { .. } | CameraSpec::Current => camera.stand(),
	}
}
