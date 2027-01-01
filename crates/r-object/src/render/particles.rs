//! ParticleEmitters (notes/render.md "Particles"): a deterministic, seeded snapshot of each emitter's
//! steady state (Studio's own particles are random), turned into quads for every view on the CPU
//! (their orientation depends on the camera) and drawn with the transparent geometry into the
//! √-space scene target.

use std::ops::Range;
use glam::{Mat4, Vec3};
use crate::scene::particles::{ParticleEmitter, from_box};
pub use r_object_scene::render::particles::*;
use wgpu::util::DeviceExt;
use super::camera::Camera;
use super::pipelines::{DEPTH_FORMAT, HDR_FORMAT, Maker, SAMPLE_COUNTS};
#[doc(hidden)]
pub use r_object_scene::render::particles::in_scene;
#[doc(hidden)]
pub mod in_draw;
#[doc(hidden)]
pub mod in_light;
pub use in_draw::ParticleVertex;
pub(crate) use in_light::ParticleGroup;
pub use in_light::{Particle, PreparedParticles, lights_aside};


const PARTICLE: &str = include_str!("../../shaders/particle.wgsl");
const LEGACY: &str = include_str!("../../shaders/legacy.wgsl");

/// Which emitters a view leaves out for having more than [`MOST_OUT`] particles in it: none (an empty list) up to there. The emitters
/// whose box is in the view take their room by turns, the nearest first, by how far the nearest point of that box
/// ([`ParticleEmitter::reach`]) is from the eye, whatever their ZOffset; one that no longer fits is left out whole, and those after it
/// still get their turn. Of two as near the one made first goes first, and one behind a wall takes its room as well (19 views in a Roblox
/// client, to the last emitter: recorded_crowd_tests). The quads of a FacingCameraWorldUp emitter reach further than that box where they
/// lean: one of which some shows takes its room too, in the same turn, and so does one of another Orientation whose ZOffset brings its box into the
/// view from before the near plane or past the far one, or leaves a part of it behind the eye where a tilted square could still show (both our
/// own choice, not measured). A legacy effect takes the room of a client's own, one system after another
/// (`ParticleEmitter::room`; systems of ours that stand for one of a client's stay or go together). `rate` is what the graphics quality
/// leaves of every Rate. Also which FacingCameraWorldUp emitters it found to show nothing, in order, so that they aren't clipped again.
#[doc(hidden)]
pub fn crowded_out(emitters: &[ParticleEmitter], prepared: &PreparedParticles, camera: &Camera, aspect: f32, rate: f32) -> (Vec<bool>, Vec<usize>) {
	let summaries = &prepared.summaries;
	let out: usize = emitters.iter().zip(summaries).map(|(emitter, summary)| emitter.room.taken(summary.out, 1.0).ceil() as usize).sum();
	if out <= MOST_OUT {
		return (Vec::new(), Vec::new());
	}
	let view = camera.view_projection(aspect);
	let frustum = super::culling::Frustum::new(view);
	let forward = -Vec3::from(camera.world.matrix3.z_axis);
	let bounds = |low: Vec3, high: Vec3| super::culling::Bounds::new((low, high), glam::Affine3A::IDENTITY);
	let holds = |low: Vec3, high: Vec3| frustum.intersects(bounds(low, high));
	// (at the depths a ZOffset gives a box: it stays where it is on the screen, and what is behind the eye doesn't show)
	let holds_moved = |low: Vec3, high: Vec3, emitter: &ParticleEmitter| {
		let z_offset = emitter.z_offset;
		let bounds = bounds(low, high);
		let (middle, extent) = bounds.center_extent();
		let (depth, half) = (camera.depth(middle), forward.abs().dot(extent) + 16.0 * f32::EPSILON * (camera.near + z_offset.abs()));
		let (nearest, farthest) = (depth - half - z_offset, depth + half - z_offset);
		// (a tilted square before the near plane still shows a strip if some of it is behind the eye, where it stands or at those depths, and
		// some ahead: [`offset_clipped`])
		let strip = emitter.orientation != 0 && z_offset != 0.0 && nearest.min(depth - half) < 0.0 && farthest > 0.0;
		depth + half > 0.0 && (farthest >= camera.near || strip) && camera.far().is_none_or(|far| nearest <= far) && frustum.intersects_sides(bounds)
	};
	// (how near it is, whose turn it is among those as near, which emitter, how many it takes)
	let mut turns: Vec<(f32, i64, usize, f32)> = Vec::new();
	let mut unseen = Vec::new();
	for (index, (emitter, summary)) in emitters.iter().zip(summaries).enumerate() {
		let follows = emitter.follow.filter(|_| emitter.births.is_none()).map_or(Vec3::ZERO, |follow| follow.offset(camera.stand(), forward));
		let middle = Vec3::from(emitter.cframe.translation) + follows;
		let (low, high) = emitter.room.half.map_or(summary.reach, |half| (Vec3::splat(-half), Vec3::splat(half)));
		let share = (super::distance_lod(camera.distance(middle)) * rate).clamp(0.0, 1.0);
		let leans_in = || {
			let reach = Vec3::splat(summary.corner_reach);
			emitter.orientation == 1
				&& summary.pos_bounds.is_some_and(|(from, to)| holds_moved(from + follows - reach, to + follows + reach, emitter))
				&& world_up_shows(emitter, &prepared.particles[index], camera, &view, share, follows)
		};
		let in_view = || holds(middle + low, middle + high) || (emitter.orientation != 1 && emitter.z_offset != 0.0 && holds_moved(middle + low, middle + high, emitter));
		if summary.out == [0, 0] || !(in_view() || leans_in()) {
			if emitter.orientation == 1 {
				unseen.push(index);
			}
			continue;
		}
		turns.push((from_box((low, high), camera.eye - middle), index as i64 + i64::from(emitter.room.later), index, emitter.room.taken(summary.out, share)));
	}
	turns.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
	let mut room = MOST_OUT;
	let mut left_out = vec![false; emitters.len()];
	for turn in turns.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
		match room.checked_sub(turn.iter().map(|&(.., out)| out).sum::<f32>().round() as usize) {
			Some(rest) => room = rest,
			None => turn.iter().for_each(|&(_, _, index, _)| left_out[index] = true),
		}
	}
	(left_out, unseen)
}
struct LayerLayout;
impl LayerLayout {
	const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4];

	fn layout() -> wgpu::VertexBufferLayout<'static> {
		wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<LayerVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRIBUTES }
	}
}

/// The particle pipelines (per MSAA sample count, whether the draw's flipbook cross-fades and whether its emitter has
/// layers), their texture bind group layout and samplers (the layers' repeat); the legacy effects' linear-light
/// pipelines, the composite of their layer over the scene and the layer of what blends after them laid over that. Each
/// pipeline is made the first time an emitter draws with it.
pub struct ParticlePipelines {
	maker: Maker,
	#[doc(hidden)]
	pub layout: wgpu::BindGroupLayout,
	#[doc(hidden)]
	pub sampler: wgpu::Sampler,
	#[doc(hidden)]
	pub layer_sampler: wgpu::Sampler,
	module: wgpu::ShaderModule,
	pipeline_layout: wgpu::PipelineLayout,
	/// [into the legacy effects' linear-light layer?][sample count][cross-fades?][layers?]
	pipelines: [[[[std::sync::OnceLock<wgpu::RenderPipeline>; 2]; 2]; SAMPLE_COUNTS.len()]; 2],
	pub composite_layout: wgpu::BindGroupLayout,
	composite_module: wgpu::ShaderModule,
	composite_pipeline_layout: wgpu::PipelineLayout,
	/// `fs_legacy_composite`, `fs_blended_over`
	composites: [std::sync::OnceLock<wgpu::RenderPipeline>; 2],
	/// `fs_target_cap` (the frame's group alone) for each sample count
	cap_layout: wgpu::PipelineLayout,
	caps: [std::sync::OnceLock<wgpu::RenderPipeline>; SAMPLE_COUNTS.len()],
	/// `vs_target_cap_quad` + `fs_target_cap` for GPU-driven indirect cap quads
	cap_quads: [std::sync::OnceLock<wgpu::RenderPipeline>; SAMPLE_COUNTS.len()],
	/// Shared static `u32` quad index buffer covering `MAX_PARTICLES` quads (`[0,2,3, 0,3,1, ...]`).
	quad_ib: std::sync::OnceLock<wgpu::Buffer>,
	/// The large particles' light pictures ([`in_light::LightPicture`]) as particles read them, the pipeline that draws them
	/// (`fs_light_picture`), and one for a view without any
	pictures_layout: wgpu::BindGroupLayout,
	pictures_pipeline_layout: wgpu::PipelineLayout,
	pictures: std::sync::OnceLock<wgpu::RenderPipeline>,
	no_pictures: std::sync::OnceLock<wgpu::BindGroup>,
}

impl ParticlePipelines {
	pub fn new(maker: Maker, frame_layout: &wgpu::BindGroupLayout) -> Self {
		let device = &maker.device;
		let filtered = |binding: u32| wgpu::BindGroupLayoutEntry {
			binding,
			visibility: wgpu::ShaderStages::FRAGMENT,
			ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
			count: None,
		};
		let sampling = |binding: u32| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
		// the particle's texture and sampler, its detail's and warp's textures and their repeating sampler
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("particle texture"), entries: &[filtered(0), sampling(1), filtered(2), filtered(3), sampling(4)] });
		let sampler = |label: &str, address_mode: wgpu::AddressMode| {
			device.create_sampler(&wgpu::SamplerDescriptor {
				label: Some(label),
				address_mode_u: address_mode,
				address_mode_v: address_mode,
				mag_filter: wgpu::FilterMode::Linear,
				min_filter: wgpu::FilterMode::Linear,
				mipmap_filter: wgpu::FilterMode::Linear,
				..Default::default()
			})
		};
		let (sampler, layer_sampler) = (sampler("particle", wgpu::AddressMode::ClampToEdge), sampler("particle layers", wgpu::AddressMode::Repeat));
		let particle_source = format!("{}\n{}\n{}\n{}", super::pipelines::common(maker.software), super::pipelines::shader_source("shadow.wgsl", super::pipelines::SHADOW), super::pipelines::shader_source("particle.wgsl", PARTICLE), super::pipelines::shader_source("voxel_read.wgsl", super::pipelines::VOXEL_READ));
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("particle"), source: wgpu::ShaderSource::Wgsl(particle_source.into()) });
		let pictures_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("particle light"), entries: &[filtered(0)] });
		let pictures_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("particle light"), bind_group_layouts: &[frame_layout], push_constant_ranges: &[] });
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("particle"), bind_group_layouts: &[frame_layout, &layout, &pictures_layout], push_constant_ranges: &[] });
		let texture = |binding: u32| wgpu::BindGroupLayoutEntry {
			binding,
			visibility: wgpu::ShaderStages::FRAGMENT,
			ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
			count: None,
		};
		let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("legacy composite"), entries: &[texture(0), texture(1)] });
		let composite_source = format!("{}\n{}", super::pipelines::shader_source("fullscreen.wgsl", super::pipelines::FULLSCREEN), super::pipelines::shader_source("legacy.wgsl", LEGACY));
		let composite_module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("legacy composite"), source: wgpu::ShaderSource::Wgsl(composite_source.into()) });
		let composite_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("legacy composite"), bind_group_layouts: &[&composite_layout], push_constant_ranges: &[] });
		let cap_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("target cap"), bind_group_layouts: &[frame_layout], push_constant_ranges: &[] });
		Self { layout, sampler, layer_sampler, module, pipeline_layout, pipelines: Default::default(), composite_layout, composite_module, composite_pipeline_layout, composites: Default::default(), cap_layout, caps: Default::default(), cap_quads: Default::default(), quad_ib: std::sync::OnceLock::new(), maker, pictures_layout, pictures_pipeline_layout, pictures: Default::default(), no_pictures: Default::default() }
	}

	/// Shared static quad `u32` index buffer covering up to `MAX_PARTICLES` quads per emitter (`24,576` indices = 96 KB).
	/// Exact triangle vertex order for `[tl, tr, bl, br]`: `(0, 2, 3)` and `(0, 3, 1)` matching `[tl, bl, br, tl, br, tr]`.
	pub fn quad_ib(&self) -> &wgpu::Buffer {
		self.quad_ib.get_or_init(|| {
			let mut indices = Vec::with_capacity(MAX_PARTICLES * 6);
			for q in 0..MAX_PARTICLES as u32 {
				let b = q * 4;
				indices.extend_from_slice(&[b, b + 2, b + 3, b, b + 3, b + 1]);
			}
			self.maker.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
				label: Some("particle quad ib"),
				contents: bytemuck::cast_slice(&indices),
				usage: wgpu::BufferUsages::INDEX,
			})
		})
	}

	/// Draws the lit particles' light pictures, an instance each (particle.wgsl `fs_light_picture`).
	pub fn light_pictures(&self) -> &wgpu::RenderPipeline {
		self.maker.once(&self.pictures, &"fs_light_picture", || {
			const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("fs_light_picture"),
				layout: Some(&self.pictures_pipeline_layout),
				vertex: wgpu::VertexState {
					module: &self.module,
					entry_point: Some("vs_light_picture"),
					buffers: &[wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<in_light::LightPicture>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRS }],
					compilation_options: Default::default(),
				},
				primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
				depth_stencil: None,
				multisample: Default::default(),
				fragment: Some(wgpu::FragmentState {
					module: &self.module,
					entry_point: Some("fs_light_picture"),
					targets: &[Some(wgpu::ColorTargetState { format: PICTURES_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	/// The light pictures drawn into `view`, as the particles' pipelines read them.
	#[doc(hidden)]
	pub fn pictures_group(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
		let entries = [wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }];
		self.maker.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("particle light"), layout: &self.pictures_layout, entries: &entries })
	}

	/// [`Self::pictures_group`] for a view without any.
	#[doc(hidden)]
	pub fn no_pictures(&self) -> &wgpu::BindGroup {
		self.no_pictures.get_or_init(|| self.pictures_group(&self.maker.device.create_texture(&pictures_texture(1, 1)).create_view(&Default::default())))
	}

	/// The scene target's cap drawn as an indirect GPU-computed pixel-snapped NDC quad
	/// (`vs_target_cap_quad` + `fs_target_cap`): identical pixel coverage to `target_cap` + scissor,
	/// with 0 vertices drawn when an effect is GPU-occluded or off-view.
	pub fn target_cap_quad(&self, samples: u32) -> &wgpu::RenderPipeline {
		let index = SAMPLE_COUNTS.iter().position(|&count| count == samples).unwrap_or(0);
		self.maker.once(&self.cap_quads[index], &"fs_target_cap_quad", || {
			const ATTRS: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];
			let min = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Min };
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("fs_target_cap_quad"),
				layout: Some(&self.cap_layout),
				vertex: wgpu::VertexState {
					module: &self.module,
					entry_point: Some("vs_target_cap_quad"),
					buffers: &[wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRS }],
					compilation_options: Default::default(),
				},
				primitive: Default::default(),
				depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: false, depth_compare: wgpu::CompareFunction::Always, stencil: Default::default(), bias: Default::default() }),
				multisample: wgpu::MultisampleState { count: SAMPLE_COUNTS[index], mask: !0, alpha_to_coverage_enabled: false },
				fragment: Some(wgpu::FragmentState {
					module: &self.module,
					entry_point: Some("fs_target_cap"),
					targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(wgpu::BlendState { color: min, alpha: min }), write_mask: wgpu::ColorWrites::COLOR })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	/// The scene target's cap (particle.wgsl `fs_target_cap`): the target's colour down to it, the Min of the
	/// two, over the whole view (the pass's scissor bounds it), what is below it and the depth kept.
	pub fn target_cap(&self, samples: u32) -> &wgpu::RenderPipeline {
		let index = SAMPLE_COUNTS.iter().position(|&count| count == samples).unwrap_or(0);
		self.maker.once(&self.caps[index], &"fs_target_cap", || {
			let min = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Min };
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("fs_target_cap"),
				layout: Some(&self.cap_layout),
				vertex: wgpu::VertexState { module: &self.module, entry_point: Some("vs_target_cap"), buffers: &[], compilation_options: Default::default() },
				primitive: Default::default(),
				depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: false, depth_compare: wgpu::CompareFunction::Always, stencil: Default::default(), bias: Default::default() }),
				multisample: wgpu::MultisampleState { count: SAMPLE_COUNTS[index], mask: !0, alpha_to_coverage_enabled: false },
				fragment: Some(wgpu::FragmentState {
					module: &self.module,
					entry_point: Some("fs_target_cap"),
					targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(wgpu::BlendState { color: min, alpha: min }), write_mask: wgpu::ColorWrites::COLOR })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	pub fn pipeline(&self, samples: u32, cross_fade: bool, layers: bool) -> &wgpu::RenderPipeline {
		self.made(samples, cross_fade, layers, false)
	}

	/// The legacy effects' pipeline into their linear-light layer.
	pub fn linear(&self, samples: u32, cross_fade: bool) -> &wgpu::RenderPipeline {
		self.made(samples, cross_fade, false, true)
	}

	fn made(&self, samples: u32, cross_fade: bool, layers: bool, linear: bool) -> &wgpu::RenderPipeline {
		// (a sample count the pipelines are not made for draws with the first's)
		let index = SAMPLE_COUNTS.iter().position(|&count| count == samples).unwrap_or(0);
		// the fragment entry point, which names the pipeline in profiles too
		let entry = match (linear, layers) {
			(true, _) => "fs_particle_linear",
			(false, false) => "fs_particle",
			(false, true) => "fs_particle_layered",
		};
		self.maker.once(&self.pipelines[linear as usize][index][cross_fade as usize][layers as usize], &entry, || {
			// premultiplied in √x; the alpha written is opacity · (1 - LightEmission)
			let blend = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
			// legacy effects' layer: premultiplied linear light over the layer, its alpha the transmittance
			// of what is behind (cleared to 1)
			let transmittance = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
			let blend = if linear { wgpu::BlendState { color: blend, alpha: transmittance } } else { wgpu::BlendState { color: blend, alpha: blend } };
			let constants = [("CROSS_FADE", if cross_fade { 1.0 } else { 0.0 })];
			// an emitter with layers reads them from a second buffer
			let buffers = [ParticleVertex::layout(), LayerLayout::layout()];
			let (vertex_entry, buffers) = if layers { ("vs_particle_layered", &buffers[..]) } else { ("vs_particle", &buffers[..1]) };
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some(entry),
				layout: Some(&self.pipeline_layout),
				vertex: wgpu::VertexState { module: &self.module, entry_point: Some(vertex_entry), buffers, compilation_options: Default::default() },
				primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
				depth_stencil: Some(wgpu::DepthStencilState {
					format: DEPTH_FORMAT,
					depth_write_enabled: false,
					depth_compare: wgpu::CompareFunction::GreaterEqual,
					stencil: Default::default(),
					bias: Default::default(),
				}),
				multisample: wgpu::MultisampleState { count: SAMPLE_COUNTS[index], mask: !0, alpha_to_coverage_enabled: false },
				fragment: Some(wgpu::FragmentState {
					module: &self.module,
					entry_point: Some(entry),
					targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	/// The legacy effects' layer composited over the scene.
	pub fn composite(&self) -> &wgpu::RenderPipeline {
		self.composited(0, "fs_legacy_composite")
	}

	/// The layer of what blends after the legacy effects laid over the scene with theirs.
	pub fn over(&self) -> &wgpu::RenderPipeline {
		self.composited(1, "fs_blended_over")
	}

	fn composited(&self, index: usize, entry: &str) -> &wgpu::RenderPipeline {
		self.maker.once(&self.composites[index], &entry, || {
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some(entry),
				layout: Some(&self.composite_pipeline_layout),
				vertex: wgpu::VertexState { module: &self.composite_module, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				fragment: Some(wgpu::FragmentState {
					module: &self.composite_module,
					entry_point: Some(entry),
					targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}
}

/// A client's, so that the card itself puts a particle's light on the steps that one shows, in the alpha how many times
/// brighter than the colour it is (particle.wgsl `MOST_LIGHT` and `LIGHT_TIMES`).
const PICTURES_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The texture a view's light pictures are drawn into, `across` by `down` of them.
#[doc(hidden)]
pub fn pictures_texture(across: u32, down: u32) -> wgpu::TextureDescriptor<'static> {
	let side = in_light::LIGHT_TEXELS as u32;
	wgpu::TextureDescriptor {
		label: Some("particle light"),
		size: wgpu::Extent3d { width: across * side, height: down * side, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: PICTURES_FORMAT,
		usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
		view_formats: &[],
	}
}

/// A view's particle quads: one vertex buffer, the layers' of the emitters with layers, each emitter's vertex range and
/// the point it sorts by.
pub struct ViewParticles {
	#[doc(hidden)]
	pub buffer: Option<wgpu::Buffer>,
	#[doc(hidden)]
	pub layer_buffer: Option<wgpu::Buffer>,
	pub draws: Vec<ParticleDraw>,
	/// The box where its particles with LightInfluence read the lights' voxels (render::voxel_field).
	pub lit: Option<(Vec3, Vec3)>,
	/// Its lit particles' light pictures, and those drawn (`Renderer::draw_light_pictures`).
	#[doc(hidden)]
	pub pictures: Vec<in_light::LightPicture>,
	#[doc(hidden)]
	pub pictures_group: Option<wgpu::BindGroup>,
}

pub struct ParticleDraw {
	pub emitter: usize,
	pub vertices: Range<u32>,
	/// When `indexed`, draw `0..index_count` from `ParticlePipelines::quad_ib()` with `base_vertex`.
	pub indexed: bool,
	pub base_vertex: i32,
	pub index_count: u32,
	/// Whether any of its particles shows two flipbook frames cross-faded (the others read one)
	pub cross_fades: bool,
	/// Where its [`LayerVertex`]es start in the view's layer buffer, for an emitter with layers (Detail, Warp or
	/// AlphaErosion): drawn by the pipeline that reads them
	pub layers: Option<u32>,
	pub center: Vec3,
	/// How far the eye is from the box Studio reckons its particles by (`EmitterSummary::reach`), 0 within it: what orders
	/// emitters at one distance.
	pub reach: f32,
	/// Whether it adds light (LightEmission above 0: what it leaves of the target and adds may pass the
	/// target's cap) and whether it blends over what is there (below 1), and the box its quads cover in
	/// clip space (x and y from, x and y to; the whole view where a corner is behind the eye): where the
	/// target's cap goes before what blends over it (`Renderer` transparent draws, particle.wgsl
	/// `fs_target_cap`)
	pub adds: bool,
	pub over: bool,
	pub screen: [f32; 4],
	/// Indirect draw slot in `GatedEffectsGpu::draw_indirect` when GPU occlusion gates this `z_offset > 0` draw.
	pub indirect_slot: Option<u32>,
	/// Indirect cap-quad slot in `GatedEffectsGpu::cap_indirect` when GPU occlusion gates this `adds && z_offset > 0` draw.
	pub cap_slot: Option<u32>,
}


/// FlipbookIncompatible's message for an emitter whose texture does not fit its flipbook, none for one that fits: "The flipbook
/// texture size must be an exact multiple of the flipbook layout size"
/// (create.roblox.com/docs/reference/engine/classes/ParticleEmitter#FlipbookIncompatible). It is of the emitter's own layout,
/// so it is asked for each scene and not kept with the textures' bind groups, which emitters of other layouts share.
#[doc(hidden)]
pub fn flipbook_incompatible(emitter: &ParticleEmitter, group: &ParticleGroup) -> Option<String> {
	let (width, height) = group.texture_size?;
	let (columns, rows) = emitter.flipbook_grid();
	(width % columns.max(1) != 0 || height % rows.max(1) != 0)
		.then(|| format!("{}: its {width} x {height} texture is incompatible with a {columns} x {rows} flipbook: the texture's size must be an exact multiple of the layout's", emitter.path))
}

/// Appends the particles' quads seen from `camera`, as two triangles each, in their order; `keep` below 1 draws that
/// share of them (`thinned`); with `view` (the frame's view-projection) leaving out those no pixel of the view can show
/// ([`off_view`]).
pub fn quads(emitter: &ParticleEmitter, particles: &[Particle], camera: &Camera, keep: f32, view: Option<&Mat4>, out: &mut Vec<ParticleVertex>) {
	// Cost and inspection callers retain their original unshifted triangles.
	quads_at(emitter, particles, camera, 1.0, keep, view, false, out, None);
}

/// [`quads`] where the emitter makes `rate` of what its Rate emits: a graphics quality level's share
/// (crate::quality::Quality::particle_share, by what the scene's emitters keep alive together, [`kept_alive`]),
/// thinned as the far Rate is (by each particle's fixed draw, bursts kept whole). With `layers`, for an emitter
/// with layers, each particle also writes its vertices' [`LayerVertex`] there, one for one with `out`'s, but for
/// a layer that did not load ([`particle_layers`]).
#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub fn quads_at(emitter: &ParticleEmitter, particles: &[Particle], camera: &Camera, rate: f32, keep: f32, view: Option<&Mat4>, clip_offset: bool, out: &mut Vec<ParticleVertex>, layers: Option<(&mut Vec<LayerVertex>, LayersLoaded)>) {
	r_object_scene::render::particles::quads_at(emitter, particles, camera, rate, keep, view, clip_offset, out, layers)
}
