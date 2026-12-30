//! What the crate `draw` has of `render::beams`, which itself is in `effects`

use bytemuck::Pod;
use bytemuck::Zeroable;
pub use r_object_scene::render::beams::{control, extent};

include!("vertex.rs");

impl From<r_object_scene::render::beams::BeamVertex> for BeamVertex {
	fn from(vertex: r_object_scene::render::beams::BeamVertex) -> Self {
		bytemuck::cast(vertex)
	}
}

impl BeamVertex {
	const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4];

	#[doc(hidden)]
	pub fn layout() -> wgpu::VertexBufferLayout<'static> {
		wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<BeamVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRIBUTES }
	}
}
