//! A drawn frame copied to the canvas, pixel for pixel.

const SHADER: &str = "
@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
	return vec4(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
	return vec4(textureLoad(frame, vec2<i32>(at.xy), 0).rgb, 1.0);
}
";

pub struct Blit {
	pipeline: wgpu::RenderPipeline,
	layout: wgpu::BindGroupLayout,
}

impl Blit {
	pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
		let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("to the canvas"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("to the canvas"),
			entries: &[wgpu::BindGroupLayoutEntry {
				binding: 0,
				visibility: wgpu::ShaderStages::FRAGMENT,
				ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
				count: None,
			}],
		});
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("to the canvas"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
		let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("to the canvas"),
			layout: Some(&pipeline_layout),
			vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
			fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
			primitive: Default::default(),
			depth_stencil: None,
			multisample: Default::default(),
			multiview: None,
			cache: None,
		});
		Self { pipeline, layout }
	}

	pub fn encode(&self, device: &wgpu::Device, frame: &wgpu::Texture, canvas: &wgpu::Texture) -> wgpu::CommandBuffer {
		let (frame, canvas) = (frame.create_view(&Default::default()), canvas.create_view(&Default::default()));
		let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("to the canvas"), layout: &self.layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&frame) }] });
		let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("to the canvas") });
		{
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("to the canvas"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &canvas, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
			});
			pass.set_pipeline(&self.pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		encoder.finish()
	}
}
