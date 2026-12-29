//! Draws issued as runs: consecutive draws of one mesh's index range and one material whose instances
//! follow one another become one instanced draw, and a mesh's buffers or a material's bind group are
//! set only when they change. The order is the draws' own: the GPU draws an instanced draw's
//! instances one after another (Vulkan's primitive order: by instance, then by primitive), so the
//! image is the one the separate draws made, depth ties included. A map's 1080p clip drew 612-648
//! opaque parts a frame in its main pass as 279-285 runs, with 230 material binds instead of 640.

use std::ops::Range;

struct Run<'b> {
	vertices: &'b wgpu::Buffer,
	indices: &'b wgpu::Buffer,
	range: Range<u32>,
	material: Option<&'b wgpu::BindGroup>,
	instances: Range<u32>,
}

/// The draws of one pipeline in a pass: [`Runs::draw`] each in order, then [`Runs::finish`]. A new
/// `Runs` after every `set_pipeline` or other change of the pass's state.
#[doc(hidden)]
pub struct Runs<'b> {
	/// The bind group slot the materials go to
	slot: u32,
	pending: Option<Run<'b>>,
	vertices: Option<&'b wgpu::Buffer>,
	indices: Option<&'b wgpu::Buffer>,
	material: Option<&'b wgpu::BindGroup>,
}

impl<'b> Runs<'b> {
	pub fn new(slot: u32) -> Self {
		Self { slot, pending: None, vertices: None, indices: None, material: None }
	}

	/// Draws `range` of a mesh's indices for `instance` (with `material` in the slot, when given),
	/// joining the run before it when that is the same mesh range and material at the instance before. (Buffers and bind groups
	/// are compared by what they are, not by where the caller keeps its handle: the shadows' cutouts each hold a clone.)
	pub fn draw(&mut self, pass: &mut wgpu::RenderPass<'_>, vertices: &'b wgpu::Buffer, indices: &'b wgpu::Buffer, range: Range<u32>, instance: u32, material: Option<&'b wgpu::BindGroup>) {
		if let Some(run) = &mut self.pending
			&& run.instances.end == instance
			&& run.vertices == vertices
			&& run.indices == indices
			&& run.range == range
			&& run.material == material
		{
			run.instances.end += 1;
			return;
		}
		self.flush(pass);
		self.pending = Some(Run { vertices, indices, range, material, instances: instance..instance + 1 });
	}

	/// Draws the last run.
	pub fn finish(mut self, pass: &mut wgpu::RenderPass<'_>) {
		self.flush(pass);
	}

	fn flush(&mut self, pass: &mut wgpu::RenderPass<'_>) {
		let Some(run) = self.pending.take() else { return };
		if let Some(material) = run.material
			&& self.material != Some(material)
		{
			pass.set_bind_group(self.slot, material, &[]);
			self.material = Some(material);
		}
		if self.vertices != Some(run.vertices) {
			pass.set_vertex_buffer(0, run.vertices.slice(..));
			self.vertices = Some(run.vertices);
		}
		if self.indices != Some(run.indices) {
			pass.set_index_buffer(run.indices.slice(..), wgpu::IndexFormat::Uint32);
			self.indices = Some(run.indices);
		}
		pass.draw_indexed(run.range, 0, run.instances);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Draws of one mesh and material join, whichever clone of their handles each brings: a shadow map's leaves are looked up part by
	/// part, each with a clone of its material's bind group, and were a draw each. Another material still ends the run.
	#[test]
	fn clones_of_a_handle_are_one_run() {
		let gpu = super::super::gpu::Gpu::counting().expect("the device that draws nothing");
		let device = &gpu.device;
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[] });
		let group = || device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[] });
		let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage, mapped_at_creation: false });
		let (vertices, indices, material, other) = (buffer(wgpu::BufferUsages::VERTEX), buffer(wgpu::BufferUsages::INDEX), group(), group());
		let (vertices_again, indices_again, material_again) = (vertices.clone(), indices.clone(), material.clone());
		let target = device.create_texture(&wgpu::TextureDescriptor {
			label: None,
			size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Rgba8Unorm,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
			view_formats: &[],
		});
		let view = target.create_view(&Default::default());
		let mut encoder = device.create_command_encoder(&Default::default());
		let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: None,
			color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: Default::default() })],
			..Default::default()
		});
		let mut runs = Runs::new(0);
		runs.draw(&mut pass, &vertices, &indices, 0..3, 4, Some(&material));
		runs.draw(&mut pass, &vertices_again, &indices_again, 0..3, 5, Some(&material_again));
		assert_eq!(runs.pending.as_ref().map(|run| run.instances.clone()), Some(4..6));
		// (the run that ends here is drawn without a pipeline, which is an error once the pass ends)
		device.push_error_scope(wgpu::ErrorFilter::Validation);
		runs.draw(&mut pass, &vertices, &indices, 0..3, 6, Some(&other));
		assert_eq!(runs.pending.as_ref().map(|run| (run.instances.clone(), run.material == Some(&other))), Some((6..7, true)));
		drop(pass);
		let _ = pollster::block_on(device.pop_error_scope());
	}
}
