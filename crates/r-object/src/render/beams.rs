//! Beams (notes/render.md "Beams"): a ribbon along a cubic Bézier curve between two attachments,
//! built on the CPU for every view (FaceCamera and ZOffset depend on the camera) and drawn with the
//! transparent geometry into the √-space scene target.

use std::ops::Range;

use glam::Vec3;
use wgpu::util::DeviceExt;

use super::pipelines::{DEPTH_FORMAT, HDR_FORMAT, Maker, SAMPLE_COUNTS};
use crate::scene::{Beam, turns};

#[doc(hidden)]
pub mod in_draw;
pub use r_object_scene::render::beams::*;
pub use in_draw::BeamVertex;

const BEAM: &str = include_str!("../../shaders/beam.wgsl");

/// The beam pipelines (per MSAA sample count, each made the first time a beam or a trail draws with
/// it), their texture bind group layout and sampler.
pub struct BeamPipelines {
	maker: Maker,
	layout: wgpu::BindGroupLayout,
	sampler: wgpu::Sampler,
	module: wgpu::ShaderModule,
	pipeline_layout: wgpu::PipelineLayout,
	pipelines: [std::sync::OnceLock<wgpu::RenderPipeline>; SAMPLE_COUNTS.len()],
	strip_ib: std::sync::OnceLock<wgpu::Buffer>,
}

impl BeamPipelines {
	pub fn new(maker: Maker, frame_layout: &wgpu::BindGroupLayout) -> Self {
		let device = &maker.device;
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("beam texture"),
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
		// repeats both ways: the image's first row shows along the far edge (beam-texture: stretch-1);
		// trilinear without anisotropy: a texture squeezed across the beam blurs along it too
		// (beam-texture: grid)
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("beam"),
			address_mode_u: wgpu::AddressMode::Repeat,
			address_mode_v: wgpu::AddressMode::Repeat,
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			mipmap_filter: wgpu::FilterMode::Linear,
			..Default::default()
		});
		let source = format!("{}\n{}\n{}\n{}", super::pipelines::common(maker.software), super::pipelines::shader_source("shadow.wgsl", super::pipelines::SHADOW), super::pipelines::shader_source("beam.wgsl", BEAM), super::pipelines::shader_source("voxel_read.wgsl", super::pipelines::VOXEL_READ));
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("beam"), source: wgpu::ShaderSource::Wgsl(source.into()) });
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("beam"), bind_group_layouts: &[frame_layout, &layout], push_constant_ranges: &[] });
		Self { layout, sampler, module, pipeline_layout, pipelines: Default::default(), strip_ib: std::sync::OnceLock::new(), maker }
	}

	/// Shared static quad-strip `u32` index buffer covering up to 1024 beam segments (`6,144` indices = 24 KB).
	pub fn strip_ib(&self) -> &wgpu::Buffer {
		self.strip_ib.get_or_init(|| {
			let indices = strip_indices(1024);
			self.maker.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
				label: Some("beam strip ib"),
				contents: bytemuck::cast_slice(&indices),
				usage: wgpu::BufferUsages::INDEX,
			})
		})
	}

	pub fn pipeline(&self, samples: u32) -> &wgpu::RenderPipeline {
		// (a sample count the pipelines are not made for draws with the first's)
		let index = SAMPLE_COUNTS.iter().position(|&count| count == samples).unwrap_or(0);
		self.maker.once(&self.pipelines[index], &"beam", || {
			// premultiplied in √x; the alpha written is opacity · (1 - LightEmission): 0 adds the beam
			let blend = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
			self.maker.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("beam"),
				layout: Some(&self.pipeline_layout),
				vertex: wgpu::VertexState { module: &self.module, entry_point: Some("vs_beam"), buffers: &[BeamVertex::layout()], compilation_options: Default::default() },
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
					entry_point: Some("fs_beam"),
					targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(wgpu::BlendState { color: blend, alpha: blend }), write_mask: wgpu::ColorWrites::ALL })],
					compilation_options: Default::default(),
				}),
				multiview: None,
				cache: self.maker.cache.as_ref(),
			})
		})
	}

	/// A texture's bind group for beams and trails.
	pub fn texture_group(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
		device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("beam texture"),
			layout: &self.layout,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
		})
	}
}

/// The box the vertices with LightInfluence span where they stand, before a ZOffset along `back` (beams and trails read the voxels there).
#[doc(hidden)]
pub fn lit_bounds(vertices: &[BeamVertex], back: Vec3) -> Option<(Vec3, Vec3)> {
	super::voxel_field::bounds(vertices.iter().filter(|vertex| vertex.params[1] > 0.0).map(|vertex| Vec3::from(vertex.position) - back * vertex.params[3]), 0.0)
}

/// A view's beam geometry: one vertex buffer, each beam's vertex range and the point it sorts by.
pub struct ViewBeams {
	#[doc(hidden)]
	pub buffer: Option<wgpu::Buffer>,
	pub draws: Vec<BeamDraw>,
	/// The box where its beams with LightInfluence read the lights' voxels (render::voxel_field).
	pub lit: Option<(Vec3, Vec3)>,
}

pub struct BeamDraw {
	pub beam: usize,
	pub vertices: Range<u32>,
	/// When `indexed`, draw `0..index_count` from `BeamPipelines::strip_ib()` with `base_vertex`.
	pub indexed: bool,
	pub base_vertex: i32,
	pub index_count: u32,
	pub center: Vec3,
	/// As `ParticleDraw`'s: whether it adds light (LightEmission above 0), whether it blends over what is there
	/// (below 1), and the box it covers in clip space, for the scene target's cap
	pub adds: bool,
	pub over: bool,
	pub screen: [f32; 4],
	/// Indirect draw slot in `GatedEffectsGpu::draw_indirect` when GPU occlusion gates this `z_offset > 0` draw.
	pub indirect_slot: Option<u32>,
	/// Indirect cap-quad slot in `GatedEffectsGpu::cap_indirect` when GPU occlusion gates this `adds && z_offset > 0` draw.
	pub cap_slot: Option<u32>,
}

#[doc(hidden)]
pub fn beam_curve_hash(beam: &Beam, segs: u32) -> u64 {
	#[inline]
	fn mix(h: &mut u64, v: u32) {
		*h ^= v as u64;
		*h = h.wrapping_mul(0x0100_0000_01b3);
	}
	let mut h = 0xcbf2_9ce4_8422_2325u64;
	for cf in [&beam.attachment0, &beam.attachment1] {
		for f in cf.to_cols_array() {
			mix(&mut h, f.to_bits());
		}
	}
	mix(&mut h, segs);
	mix(&mut h, beam.texture_mode);
	mix(&mut h, u32::from(beam.face_camera));
	mix(&mut h, beam.curve_size0.to_bits());
	mix(&mut h, beam.curve_size1.to_bits());
	mix(&mut h, beam.width0.to_bits());
	mix(&mut h, beam.width1.to_bits());
	mix(&mut h, beam.texture_length.to_bits());
	mix(&mut h, beam.brightness.to_bits());
	mix(&mut h, beam.light_influence.to_bits());
	mix(&mut h, beam.light_emission.to_bits());
	mix(&mut h, beam.color.len() as u32);
	for &(t, c) in &beam.color {
		mix(&mut h, t.to_bits());
		mix(&mut h, c.x.to_bits());
		mix(&mut h, c.y.to_bits());
		mix(&mut h, c.z.to_bits());
	}
	mix(&mut h, beam.transparency.len() as u32);
	for &(t, v, e) in &beam.transparency {
		mix(&mut h, t.to_bits());
		mix(&mut h, v.to_bits());
		mix(&mut h, e.to_bits());
	}
	h
}

#[doc(hidden)]
pub fn build_cached_beam_curve(beam: &Beam, segments: usize) -> CachedBeamCurve {
	let (a0, a1) = (&beam.attachment0, &beam.attachment1);
	let ctrl = control(beam);
	let (rotation0, rotation1) = (turns::rotation(a0), turns::rotation(a1));
	let y0 = rotation0 * Vec3::Y;
	let points: Vec<Vec3> = (0..=segments).map(|index| bezier(ctrl, index as f32 / segments as f32)).collect();
	let mut along = Vec::with_capacity(points.len());
	let mut length = 0.0f32;
	for (index, point) in points.iter().enumerate() {
		if index > 0 {
			length += point.distance(points[index - 1]);
		}
		along.push(length);
	}
	let emission = beam.brightness.max(0.0) * BEAM_RADIANCE;
	let params = [emission, beam.light_influence.clamp(0.0, 1.0), beam.light_emission, 0.0];
	if length < 1e-5 {
		return CachedBeamCurve {
			empty: true,
			y0,
			params,
			rows: Vec::new(),
			base_verts: Vec::new(),
			lit_bounds: None,
			screen_cache: None,
		};
	}
	let texture_length = if beam.texture_length.abs() > 1e-6 { beam.texture_length } else { 1e-6 };
	let colors: [Vec3; SEQUENCE_SAMPLES] = std::array::from_fn(|k| beam.color_at(k as f32 / (SEQUENCE_SAMPLES - 1) as f32));
	let transparencies: [f32; SEQUENCE_SAMPLES] = std::array::from_fn(|k| beam.transparency_at(k as f32 / (SEQUENCE_SAMPLES - 1) as f32));
	let mut rows = Vec::with_capacity(points.len());
	let mut base_verts = if beam.face_camera { Vec::new() } else { Vec::with_capacity(points.len() * 2) };
	let mut lit_min = Vec3::splat(f32::INFINITY);
	let mut lit_max = Vec3::splat(f32::NEG_INFINITY);
	for index in kept_rows(&points) {
		let point = points[index];
		let f = along[index] / length;
		let tangent = row_tangent(ctrl, index, segments);
		let half_width = (beam.width0 + (beam.width1 - beam.width0) * f).max(0.0) * 0.5;
		let (pos_a_base, pos_b_base) = if beam.face_camera {
			(Vec3::ZERO, Vec3::ZERO)
		} else {
			let side = twist(rotation0, rotation1, f);
			(point + side * half_width, point - side * half_width)
		};
		let u_base = match beam.texture_mode {
			0 => f * beam.texture_length,
			_ => along[index] / texture_length,
		};
		let color = resampled(&colors, f, |a, b, w| a + (b - a) * w);
		let opacity = 1.0 - resampled(&transparencies, f, |a, b, w| a + (b - a) * w).clamp(0.0, 1.0);
		let q = (half_width * 2.0).max(LEAST_WEIGHT);
		let col = vertex_color(color, opacity);
		if !beam.face_camera {
			let uq = u_base * q;
			base_verts.push(BeamVertex { position: pos_a_base.into(), uvq: [uq, 0.0, q], color: col, params });
			base_verts.push(BeamVertex { position: pos_b_base.into(), uvq: [uq, q, q], color: col, params });
			lit_min = lit_min.min(pos_a_base).min(pos_b_base);
			lit_max = lit_max.max(pos_a_base).max(pos_b_base);
		}
		rows.push(CachedBeamRow {
			point,
			tangent,
			half_width,
			u_base,
			color: col,
			q,
		});
	}
	let lit_bounds = (!beam.face_camera && !rows.is_empty()).then_some((lit_min, lit_max));
	CachedBeamCurve { empty: false, y0, params, rows, base_verts, lit_bounds, screen_cache: None }
}

/// Appends a beam's triangles (a list) seen from `eye` (`back`: the camera's backward axis); returns
/// the point it sorts by among transparent geometry: midway between its attachments, not the curve's
/// middle (beam-sort: a U-shaped beam sorts behind glass in front of its bulge), moved by ZOffset.
pub fn triangles(beam: &Beam, eye: Vec3, back: Vec3, out: &mut Vec<BeamVertex>) -> Vec3 {
	triangles_seen(beam, eye, (eye, back), out)
}

/// [`triangles`] before `camera`: its segments by the distance from where it stands, which an orthographic one's eye is far
/// behind.
pub fn triangles_before(beam: &Beam, camera: &super::camera::Camera, out: &mut Vec<BeamVertex>) -> Vec3 {
	triangles_seen(beam, camera.stand(), (camera.eye, camera.world.matrix3.z_axis.into()), out)
}

/// Camera-independent cached beam curve row (exact bit-for-bit match to `beams::triangles`).
#[derive(Clone, Copy)]
pub struct CachedBeamRow {
	pub point: Vec3,
	pub tangent: Vec3,
	pub half_width: f32,
	pub u_base: f32,
	pub color: [f32; 4],
	pub q: f32,
}

/// Camera-independent cached beam curve (keyed by beam geometry hash + `segs`, excluding `texture_offset`/`z_offset`).
pub struct CachedBeamCurve {
	pub empty: bool,
	pub y0: Vec3,
	pub params: [f32; 4],
	pub rows: Vec<CachedBeamRow>,
	/// Pre-built indexed ribbon vertices (`2 * rows.len()`, `z_shift = 0`, `tex_off = 0`) for `!face_camera`.
	pub base_verts: Vec<BeamVertex>,
	/// Exact min/max of `pos_a_base`/`pos_b_base` for `!face_camera` (for fast `lit` union).
	pub lit_bounds: Option<(Vec3, Vec3)>,
	/// Cached `(view_proj_bits, z_offset_bits, screen, screen_behind)` for `!face_camera` static screen rect.
	pub screen_cache: Option<([u32; 16], u32, [f32; 4], bool)>,
}
