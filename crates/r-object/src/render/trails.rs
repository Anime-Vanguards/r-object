//! Trails (notes/render.md "Trails"): the ribbon between the points a trail's attachments left,
//! built on the CPU for every view (FaceCamera depends on the camera) and drawn with the beams'
//! pipeline and shading into the √-space scene target.

use std::ops::Range;

use glam::Vec3;

use super::beams::BeamVertex;
use crate::scene::Trail;

/// Appends a trail's triangles (a list) seen from `eye`; returns the point it sorts by among the
/// transparent geometry (the middle of its newest point), `None` without at least two points.
pub fn triangles(trail: &Trail, eye: Vec3, out: &mut Vec<BeamVertex>) -> Option<Vec3> {
	r_object_scene::render::trails::triangles_into(trail, eye, out)
}

/// A view's trail geometry: one vertex buffer, each trail's vertex range and the point it sorts by.
pub struct ViewTrails {
	#[doc(hidden)]
	pub buffer: Option<wgpu::Buffer>,
	pub draws: Vec<TrailDraw>,
	/// The box where its trails with LightInfluence read the lights' voxels (render::voxel_field).
	pub lit: Option<(Vec3, Vec3)>,
}

pub struct TrailDraw {
	pub trail: usize,
	pub vertices: Range<u32>,
	pub center: Vec3,
	/// As `ParticleDraw`'s: whether it adds light (LightEmission above 0), whether it blends over what is there
	/// (below 1), and the box it covers in clip space, for the scene target's cap
	pub adds: bool,
	pub over: bool,
	pub screen: [f32; 4],
}
