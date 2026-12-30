//! GUI shaders and pipeline state. The renderer supplies the atlas and vertex data.
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use r_object_gpu::render::gui_vertex::GuiVertex;
use r_object_scene::scene::guis::in_scene::GRADIENT_KEYS;
use super::pipelines::{DEPTH_FORMAT, HDR_FORMAT, LIGHTS, Maker, OUTPUT_FORMAT, SAMPLE_COUNTS, SHADOW, VOXEL_READ};

const GUI: &str = include_str!("../../shaders/gui.wgsl");
const GUI_COMPOSITE: &str = include_str!("../../shaders/gui_composite.wgsl");
const GUI_PREMULTIPLY: &str = include_str!("../../shaders/gui_premultiply.wgsl");

/// What a ViewportFrame's world adds to a GUI draw (`shaders/gui.wgsl` GuiWindow): the frame's rect in
/// the quad's uv (left, top, right, bottom) and the image's tint (ImageColor3, and its opacity in w; 0:
/// no world); for a framed one (`mode` x 1) its UIGradient: `plane` gives t over the frame, `mode` y
/// and z count `colors` (t, r, g, b) and `transparency` (t, value) keypoints; `corner` xy its UICorner's
/// radius in the quad's uv (0: square corners), z a framed one's Rotation (radians) and w the quad's pixels
/// per uv across over those down.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[doc(hidden)]
pub struct WindowUniform {
	#[doc(hidden)]
	pub rect: [f32; 4],
	#[doc(hidden)]
	pub tint: [f32; 4],
	#[doc(hidden)]
	pub mode: [f32; 4],
	/// Its gradient's t over the picture (scene::guis::Gradient::plane) and the steps it is taken in (`Gradient::drawn`).
	#[doc(hidden)]
	pub plane: [f32; 4],
	#[doc(hidden)]
	pub colors: [[f32; 4]; GRADIENT_KEYS],
	#[doc(hidden)]
	pub transparency: [[f32; 4]; GRADIENT_KEYS],
	#[doc(hidden)]
	pub corner: [f32; 4],
	/// An image's coordinates at its rect's corners (scene::guis::ImagePlace::uv), what a framed world's picture lies on (its
	/// BackgroundColor3 and scene::guis::Framed::ground), or a shape's [`ShapeEdges`] in uv down.
	#[doc(hidden)]
	pub image: [f32; 4],
	/// The TextStroke of the letters this quad shows (scene::guis::Gui::text_stroke), opacity 0 without one.
	#[doc(hidden)]
	pub text_stroke: [f32; 4],
	/// What the frames that hold an image or a shape leave of the canvas for it (scene::guis::Viewport::clip), in the quad's uv.
	#[doc(hidden)]
	pub clip: [f32; 4],
	/// How far a turned framed world is drawn, in its rect's fractions ([`FramedDraw::reach`]).
	#[doc(hidden)]
	pub reach: [f32; 4],
	/// The opacity of the CanvasGroups a framed world is in (scene::guis::Framed::group), which `tint` holds too, in x.
	#[doc(hidden)]
	pub group: [f32; 4],
}

/// The GUI pipelines: in the scene (per MSAA sample count) and over the finished image, each made the
/// first time a GUI draws with it.
pub struct GuiPipelines {
	maker: Maker,
	#[doc(hidden)]
	pub layout: wgpu::BindGroupLayout,
	#[doc(hidden)]
	pub sampler: wgpu::Sampler,
	/// A window's world as the view sees it (group 2), and the group for a GUI without one.
	#[doc(hidden)]
	pub window_layout: wgpu::BindGroupLayout,
	#[doc(hidden)]
	pub window_sampler: wgpu::Sampler,
	/// What an image is read with (scene::guis::Pictured): smooth and pixelated, each cut at its edge or repeated.
	#[doc(hidden)]
	pub image_samplers: [wgpu::Sampler; 4],
	#[doc(hidden)]
	pub no_window: wgpu::BindGroup,
	/// A GUI texture of nothing (group 1): what draws over a framed ViewportFrame when nothing does
	#[doc(hidden)]
	pub no_texture: wgpu::BindGroup,
	/// 1 x 1, zero
	#[doc(hidden)]
	pub blank: wgpu::TextureView,
	module: wgpu::ShaderModule,
	pipeline_layout: wgpu::PipelineLayout,
	scene: [std::sync::OnceLock<wgpu::RenderPipeline>; SAMPLE_COUNTS.len()],
	overlay: std::sync::OnceLock<wgpu::RenderPipeline>,
	name: std::sync::OnceLock<wgpu::RenderPipeline>,
	#[doc(hidden)]
	pub composite_layout: wgpu::BindGroupLayout,
	composite: std::sync::OnceLock<wgpu::RenderPipeline>,
	/// An in-process r-interface's atlas made GUI texels (shaders/gui_premultiply.wgsl), with its texture's layout and static
	/// zero-origin uniform buffer for single-cell atlases.
	premultiply: std::sync::OnceLock<(wgpu::BindGroupLayout, wgpu::RenderPipeline, wgpu::Buffer)>,
}

impl GuiPipelines {
	/// Draw one cell from the bound atlas, using its placement in the origins buffer.
	#[doc(hidden)]
	pub fn draw_cell(pipeline: &wgpu::RenderPipeline, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, atlas: &wgpu::BindGroup, offset: u32) {
		let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: Some("gui premultiply"),
			color_attachments: &[Some(wgpu::RenderPassColorAttachment {
				view,
				depth_slice: None,
				resolve_target: None,
				ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
			})],
			depth_stencil_attachment: None,
			timestamp_writes: None,
			occlusion_query_set: None,
		});
		pass.set_pipeline(pipeline);
		pass.set_bind_group(0, atlas, &[offset]);
		pass.draw(0..3, 0..1);
	}

	pub fn new(maker: Maker, frame_layout: &wgpu::BindGroupLayout) -> Self {
		let device = &maker.device;
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("gui texture"),
			entries: &[
				wgpu::BindGroupLayoutEntry {
					binding: 0,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
					count: None,
				},
				wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
			],
		});
		let window_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("gui window"),
			entries: &[
				wgpu::BindGroupLayoutEntry {
					binding: 0,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
					count: None,
				},
				wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
				wgpu::BindGroupLayoutEntry {
					binding: 2,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
					count: None,
				},
				// the share of each pixel an opaque surface of the world covers (ViewImage::opaque_share)
				wgpu::BindGroupLayoutEntry {
					binding: 3,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
					count: None,
				},
			],
		});
		// the world is drawn at the view's size and read pixel for pixel: no mips, no anisotropy
		let window_sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("gui window"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
		let image_samplers = [(false, false), (false, true), (true, false), (true, true)].map(|(pixelated, repeated)| {
			let filter = if pixelated { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
			let address = if repeated { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge };
			device.create_sampler(&wgpu::SamplerDescriptor { label: Some("gui image"), mag_filter: filter, min_filter: filter, mipmap_filter: filter, address_mode_u: address, address_mode_v: address, ..Default::default() })
		});
		// wgpu clears a new texture to zero: transparent, nothing opaque (a window drawn without its share)
		let blank = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("gui no window"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rgba8Unorm,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&Default::default());
		let no_window = {
			// the uniform's zero opacity draws none
			let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("gui no window"), contents: bytemuck::bytes_of(&WindowUniform::default()), usage: wgpu::BufferUsages::UNIFORM });
			device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("gui no window"),
				layout: &window_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&blank) },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&window_sampler) },
					wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&blank) },
				],
			})
		};
		// Text on a flat panel reads at the pixel centre with a linear filter (gui.wgsl `fs_gui_covered`).
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("gui"),
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			mipmap_filter: wgpu::FilterMode::Linear,
			anisotropy_clamp: 16,
			..Default::default()
		});
		let no_texture = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("gui no texture"),
			layout: &layout,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&blank) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) }],
		});
		let source = format!("{}\n{}\n{}\n{}\n{}", super::pipelines::common(maker.software), super::pipelines::shader_source("shadow.wgsl", SHADOW), super::pipelines::shader_source("lights.wgsl", LIGHTS), super::pipelines::shader_source("gui.wgsl", GUI), super::pipelines::shader_source("voxel_read.wgsl", VOXEL_READ));
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gui"), source: wgpu::ShaderSource::Wgsl(source.into()) });
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("gui"), bind_group_layouts: &[frame_layout, &layout, &window_layout], push_constant_ranges: &[] });
		let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("gui composite"),
			entries: &[
				wgpu::BindGroupLayoutEntry {
					binding: 0,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
					count: None,
				},
				wgpu::BindGroupLayoutEntry {
					binding: 1,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
					count: None,
				},
			],
		});
		Self { layout, sampler, window_layout, window_sampler, image_samplers, no_window, no_texture, blank, module, pipeline_layout, scene: Default::default(), overlay: std::sync::OnceLock::new(), name: std::sync::OnceLock::new(), composite_layout, composite: std::sync::OnceLock::new(), premultiply: std::sync::OnceLock::new(), maker }
	}

	fn pipeline(&self, label: &str, entry: &str, samples: u32, format: wgpu::TextureFormat, depth: Option<wgpu::DepthStencilState>, blend: wgpu::BlendState) -> wgpu::RenderPipeline {
		self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some(label),
			layout: Some(&self.pipeline_layout),
			vertex: wgpu::VertexState { module: &self.module, entry_point: Some("vs_gui"), buffers: &[GuiVertex::layout()], compilation_options: Default::default() },
			primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
			depth_stencil: depth,
			multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
			fragment: Some(wgpu::FragmentState {
				module: &self.module,
				entry_point: Some(entry),
				targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
				compilation_options: Default::default(),
			}),
			multiview: None,
			cache: self.maker.cache.as_ref(),
		})
	}

	#[doc(hidden)]
	pub fn prewarm_live(&self, samples: u32) {
		let _ = self.scene(samples);
		let _ = self.overlay();
		let _ = self.name();
		let _ = self.premultiply();
	}

	#[doc(hidden)]
	pub fn scene(&self, samples: u32) -> &wgpu::RenderPipeline {
		// (a sample count the pipelines are not made for draws with the first's)
		let index = SAMPLE_COUNTS.iter().position(|&count| count == samples).unwrap_or(0);
		self.maker.once(&self.scene[index], &"gui", || {
			// a SurfaceGui lies in its face's plane (gui.wgsl GUI_DEPTH_BIAS draws it over the face), but its quad
			// reaches past the face by its margins, so the two are made of other vertices: thousands of studs from
			// the origin their f32 transforms tilt one against the other by a few ulps, and seen at a grazing angle
			// the face won over a third of the canvas (fixtures/world-guis.luau "sampling" P-fine-a75, a 300 x 300
			// canvas 6,000 studs out at 75 degrees, its margins a thousandth of a stud wider); a pixel's own depth
			// slope more keeps it over its face, and moves what crosses it by at most a pixel
			let depth = wgpu::DepthStencilState {
				format: DEPTH_FORMAT,
				depth_write_enabled: false,
				depth_compare: wgpu::CompareFunction::GreaterEqual,
				stencil: Default::default(),
				bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.0, clamp: 0.0 },
			};
			// Match the GUI's texel reads and mask to the scene target.
			let entry = match SAMPLE_COUNTS[index] {
				4 => "fs_gui_covered",
				2 => "fs_gui_covered_two",
				_ => "fs_gui",
			};
			self.pipeline("gui", entry, SAMPLE_COUNTS[index], HDR_FORMAT, Some(depth), wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)
		})
	}

	#[doc(hidden)]
	pub fn overlay(&self) -> &wgpu::RenderPipeline {
		self.maker.once(&self.overlay, &"gui overlay", || self.pipeline("gui overlay", "fs_gui_overlay", 1, OUTPUT_FORMAT, None, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))
	}

	/// What a name over a head is drawn with ([`name_quads`]), its colour multiplied by its opacity in the blend.
	#[doc(hidden)]
	pub fn name(&self) -> &wgpu::RenderPipeline {
		self.maker.once(&self.name, &"gui name", || self.pipeline("gui name", "fs_gui_name", 1, OUTPUT_FORMAT, None, wgpu::BlendState::ALPHA_BLENDING))
	}

	#[doc(hidden)]
	pub fn composite(&self) -> &wgpu::RenderPipeline {
		self.maker.once(&self.composite, &"gui composite", || {
			let source = format!("{}\n{}", super::pipelines::shader_source("fullscreen.wgsl", super::pipelines::FULLSCREEN), super::pipelines::shader_source("gui_composite.wgsl", GUI_COMPOSITE));
			let module = self.maker.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gui composite"), source: wgpu::ShaderSource::Wgsl(source.into()) });
			let layout = self.maker.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
				label: Some("gui composite"),
				bind_group_layouts: &[&self.composite_layout],
				push_constant_ranges: &[],
			});
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("gui composite"),
				layout: Some(&layout),
				vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
				primitive: wgpu::PrimitiveState::default(),
				depth_stencil: None,
				multisample: wgpu::MultisampleState::default(),
				fragment: Some(wgpu::FragmentState {
					module: &module,
					entry_point: Some("fs_main"),
					targets: &[Some(wgpu::ColorTargetState { format: OUTPUT_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	#[doc(hidden)]
	pub fn premultiply(&self) -> &(wgpu::BindGroupLayout, wgpu::RenderPipeline, wgpu::Buffer) {
		self.maker.once(&self.premultiply, &"gui premultiply", || {
			let device = &self.maker.device;
			let source = format!("{}\n{}", super::pipelines::shader_source("fullscreen.wgsl", super::pipelines::FULLSCREEN), super::pipelines::shader_source("gui_premultiply.wgsl", GUI_PREMULTIPLY));
			let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("gui premultiply"), source: wgpu::ShaderSource::Wgsl(source.into()) });
			let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
				label: Some("gui premultiply"),
				entries: &[
					wgpu::BindGroupLayoutEntry {
						binding: 0,
						visibility: wgpu::ShaderStages::FRAGMENT,
						ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
						count: None,
					},
					wgpu::BindGroupLayoutEntry {
						binding: 1,
						visibility: wgpu::ShaderStages::FRAGMENT,
						ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: std::num::NonZeroU64::new(16) },
						count: None,
					},
				],
			});
			let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("gui premultiply"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
			let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("gui premultiply"),
				layout: Some(&pipeline_layout),
				vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
				primitive: wgpu::PrimitiveState::default(),
				depth_stencil: None,
				multisample: wgpu::MultisampleState::default(),
				fragment: Some(wgpu::FragmentState {
					module: &module,
					entry_point: Some("fs_main"),
					targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			});
			let zero_origin = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
				label: Some("gui premultiply origin zero"),
				contents: bytemuck::bytes_of(&[0i32; 4]),
				usage: wgpu::BufferUsages::UNIFORM,
			});
			(layout, pipeline, zero_origin)
		})
	}
}
