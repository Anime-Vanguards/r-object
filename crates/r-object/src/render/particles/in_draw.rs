//! What the crate `draw` has of `render::particles`, which itself is in `effects`

use bytemuck::Pod;
use bytemuck::Zeroable;

include!("vertex.rs");

impl From<r_object_scene::render::particles::ParticleVertex> for ParticleVertex {
	fn from(vertex: r_object_scene::render::particles::ParticleVertex) -> Self {
		bytemuck::cast(vertex)
	}
}

impl ParticleVertex {
	const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32, 4 => Float32x4, 5 => Float32x4, 6 => Float32, 12 => Float32x4];

	#[doc(hidden)]
	pub fn layout() -> wgpu::VertexBufferLayout<'static> {
		wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<ParticleVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRIBUTES }
	}
}
