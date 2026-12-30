pub const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;
pub const PART_ID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;

/// A pair of id/depth pipelines matching the main pass's culling: back-face culled for single-sided
/// parts, unculled for `DoubleSided` ones (measured on Roblox client 0.748: cameras inside a
/// single-sided part see through its back faces in the main pass, in Highlights, and in Highlight
/// occlusion; `DoubleSided = true` MeshParts draw and occlude from inside).
pub struct CullPair {
	pub single: wgpu::RenderPipeline,
	pub double: wgpu::RenderPipeline,
}

impl CullPair {
	pub fn get(&self, double_sided: bool) -> &wgpu::RenderPipeline {
		if double_sided { &self.double } else { &self.single }
	}
}

/// An id target being copied out: its buffer and row pitch in bytes.
pub struct Readback {
	pub buffer: wgpu::Buffer,
	pub bytes_per_row: u32,
}
