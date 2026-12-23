//! Image-space post effects (shaders/post.wgsl, sun_rays.wgsl; notes/render.md "Post effects"):
//! DepthOfFieldEffect and BlurEffect blur the scene's radiance before the bloom, SunRaysEffect adds
//! to it from a quarter of the resolution. Every blur runs on a level boxed down
//! until its sigma is at most [`MAX_SIGMA`] texels and is read back bilinearly, so no pass takes many
//! taps a pixel however large the render (long passes can reset the driver).

use bytemuck::{Pod, Zeroable};

use super::pipelines::{HDR_FORMAT, Lazy, Maker};
use super::reuse::Lease;
use crate::scene::environment::PostEffect;

/// The most texels a blur's sigma spans on its level: 2 · ceil(3.5 · 4) + 1 = 29 taps a pass.
const MAX_SIGMA: f32 = 4.0;
/// The most texels a blur that ends at a reach spans to either side on its level: 33 taps a pass.
const MAX_REACH: f32 = 15.5;

/// Studio's capture viewport height, where the effects' sizes were measured.
const REFERENCE_HEIGHT: f32 = 1116.0;

/// BlurEffect, as recorded in Studio on flat white and red shapes at Size 1 to 48 (0.751.0.7511587; blur-sizes/*,
/// 2026-12-20) and at Size 2 and 12 (0.751.630.7511057; 3d-light/audit-blureffect-*): the light, before the tone curve,
/// is blurred as the sRGB curve encodes it by a Gaussian of 0.75 pixels a Size that gives nothing past 60 pixels, in a
/// view 1620 pixels tall. One such rule draws each Size from 12 to 48 within 0.6 of 255 on average with that Size left
/// out of the fit, and Size 56, kept out of all of it, within 0.7. Under Size 12 the width stands still and the blurred
/// picture is mixed with the sharp one, as light, by a share of Size / 12. What a view of
/// another height draws is not measured yet.
const BLUR_HEIGHT: f32 = 1620.0;
const BLUR_SIGMA_A_SIZE: f32 = 0.75;
const BLUR_REACH: f32 = 60.0;
const BLUR_SMALLEST_SIGMA: f32 = 6.4;
const BLUR_WHOLE_SIZE: f32 = 12.0;
/// The largest Size recorded. What a larger one draws is not measured yet.
const BLUR_LARGEST_SIZE: f32 = 56.0;

/// The scale of DepthOfFieldEffect's near blur (px at 1116 px; post.wgsl's near image lies off by shares of it).
const DOF_SIGMA: f32 = 6.6;
/// The near image's blur at NearIntensity 0.5 and over (the boards 8 and 16 studs off before a band from 35: 8.3 to 9.2 px
/// in a view 1620 px tall: studio-harness 3d-light/audit-depthoffieldeffect-depthoffieldeffect-{focusdistance-10, focusdistance-40,
/// infocusradius-30, nearintensity-1}, 2026-12-17). Before the band 0.15 to 0.19 of the edge between a board's white and dark half is
/// blurred at a share of 0.25 of the view depth and all of it from 1.19 (post.wgsl DOF_NEAR_SLOPE), its edge where the board's is.
const DOF_NEAR_SIGMA: f32 = 6.3;
/// DepthOfFieldEffect behind its sharp band (post.wgsl `dof_far`, fs_post_far, fs_post_far_gather). What lies `d` studs from the
/// camera (the distance, not the view depth) has the size s = (DOF_FAR_SLOPE (d - FocusDistance - InFocusRadius - DOF_FAR_START) / d)^2.
/// Its light spreads evenly over a disc of radius DOF_FAR_REACH x the view's height x FarIntensity x s, on a level of half the
/// view's pixels, and then over a small disc of DOF_FAR_SMOOTH of that level's texels, whatever the height; the result shows by the
/// share s, all of it from 1. Under a FarIntensity of DOF_FAR_FINE_BELOW the level is as large as the view and the second disc as
/// large as the first.
///
/// Measured in Roblox Studio 0.752 at quality level 21, on linear light: grey boards 15 to 350 studs off with an edge and a 4 px line
/// across each, 3 degrees aslant, in a view 1063 x 1189 at FarIntensity 0.25, 0.5, 0.75 and 1, the band ending 14 and 40 studs off
/// (the same picture whatever part of that is InFocusRadius). The rule draws them within 0.8 of 255 (root mean square), white dots
/// show the disc. A line's variance grows as a constant, the small disc's, and FarIntensity squared; at 0.05 to 0.21 as FarIntensity
/// squared alone, twice the disc's; at 0.22 the constant is there. That the reach goes by the height and the small disc by nothing:
/// a board in focus before boards 13 to 200 studs off in views 1063 x 1189, 581 x 1163 and 1037 x 580.
const DOF_FAR_START: f32 = 0.55;
const DOF_FAR_SLOPE: f32 = 1.5;
const DOF_FAR_REACH: f32 = 1.0 / 64.0 / (DOF_FAR_SLOPE * DOF_FAR_SLOPE);
const DOF_FAR_SMOOTH: f32 = 2.32;
const DOF_FAR_FINE_BELOW: f32 = 0.215;

/// How much the near blur's widths, given in px of a view REFERENCE_HEIGHT tall, grow with the view: slower than its
/// height, as its power 0.784. Two heights say so: 1620 px (the recorded scenes of [`DOF_NEAR_SIGMA`]) and 404 px, where the scene
/// board's fifteen scenes with the effect draw closest at 1.35 times the width the height alone would give (1.2 to 1.6
/// tried). Between and beyond them it is a guess.
fn dof_scale(height: u32) -> f32 {
	let height = height as f32;
	height / REFERENCE_HEIGHT * (1620.0 / height).powf(0.216)
}

/// SunRaysEffect, per unit Intensity: [`SUN_RAYS_DAY`] times the cosine of the sun's angle from the view's axis times the mean of
///
/// (1 - g²) / min(1 + g² - 2 g cos θ, 1)^1.5, g from SUN_RAYS_G at Spread 0 to SUN_RAYS_G_WIDE at Spread 1 in a straight line,
///
/// over [`sun_rays_steps`] equal steps from the pixel along the straight way on the view towards the sun: half of that way in all, the last
/// step at its middle. θ is the angle between a step's direction and the sun (the Henyey-Greenstein phase function, its denominator at most 1).
/// The way to a sun past the view's edge ends where it leaves the view; θ still goes by the sun itself. Each step counts by the open share of
/// the rest of its way ([`SUN_RAYS_COVER_STEPS`]). Several effects: their Intensities add, the strongest one's Spread.
///
/// Recorded with our own automation tool (studio-automation, Roblox Studio 0.751): SunRaysEffect over a black sky at ten Spreads with the sun in
/// the view's middle and 30 to 55 degrees off it (lane-rays-profile-*, automation/obj-light/rays-off), and 2 to 60 degrees past the edges and
/// corners of 30, 50, 60 and 90 degree views (lane-rays-low-*). Fitted to the views with the sun inside: g 0.990 and 0.600, the share of the way 0.500
/// at 12 steps, the denominator's cap 1 at each of Spreads 0.25, 0.5 and 1. All 38 views come out 0.19 of 255 off (root mean square: 8-bit
/// rounding), those past the edge with nothing fitted to them.
const SUN_RAYS_G: f32 = 0.99;
const SUN_RAYS_G_WIDE: f32 = 0.6;

/// The steps of [`SUN_RAYS_G`]'s mean in a view `height` pixels tall: 12, and 6 in a small one. Recorded: 12 in views 1116 and 1620 tall
/// (post_tests, lane-rays-*), 6 in the scene board's 404 (its 24 SunRays scenes past the board's rule, from 9.01: 0.87 with 6, 8.85 with 12, both before
/// the cover's mask was fitted). Where between 404 and 1116 the number changes is not yet measured: 720 stands in for it until recordings of views in between
/// are in, and no scene or recorded case here lies between.
const SUN_RAYS_FEW_STEPS_BELOW: u32 = 720;

fn sun_rays_steps(height: u32) -> u32 {
	if height < SUN_RAYS_FEW_STEPS_BELOW { 6 } else { 12 }
}

/// What covers the way to the sun: each step counts by the share of sky among SUN_RAYS_COVER_STEPS points spread evenly over the rest of its way,
/// up to the sun (or to where the way leaves the view). Sky is a half-size mask, open where any of its 2 x 2 pixels is, read linearly and at a
/// pixel's first sample (Direct3D's standard pattern: an eighth of a pixel left of the centre, three eighths up). Studio jitters the points from
/// pixel to pixel (two takes of one scene differ by 0.6 to 1.9 of 255, their means by 0.03); r-object draws what they average to.
///
/// Recorded with our own automation tool (studio-automation): a ceiling with a hole round the sun (audit-sunrayseffect-*, lane-sunrays-ceiling-spread-0-5)
/// and a 3 x 3 plate over it (lane-sunrays-slab-*). Blocks of 20 x 20 pixels are 0.80 of 255 off beside the hole and 0.28 beside the plate (root mean
/// square). Read at the pixels' centres 0.82 and 0.29, at the other three samples 0.84 to 0.95 and 0.30 to 0.35; not linearly 0.89 and 0.32; with no
/// blocks 1.02 and 0.37; with blocks of 4 about half as much again. 24 points in place of 48 draw bands a level wide.
const SUN_RAYS_COVER_STEPS: f32 = 48.0;

/// SunRaysEffect's colour (radiance per unit Intensity where [`SUN_RAYS_G`]'s mean is 1) follows the sun's elevation
/// alone (post-sunrays-clock: the same at 16:00 40 degrees south as at 17:00 on the equator; nothing
/// from Brightness, ColorShift_Top, the Atmosphere, the sky or the sun's texture and size): blue-grey
/// above 23.5 degrees, orange below 14.3, between the two linear in √ space; from 5.75 degrees down to
/// the horizon it fades linearly to nothing; no rays from the moon.
const SUN_RAYS_DAY: [f32; 3] = [0.647, 0.736, 1.136];
const SUN_RAYS_LOW: [f32; 3] = [1.155, 0.444, 0.0];
const SUN_RAYS_LOW_BELOW: f32 = 14.3;
const SUN_RAYS_DAY_ABOVE: f32 = 23.5;
const SUN_RAYS_FADE_BELOW: f32 = 5.75;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct PostUniform {
	blur: [f32; 4],
	focus: [f32; 4],
	lens: [f32; 4],
	texels: [f32; 4],
}

/// shaders/sun_rays.wgsl's uniform: `sun.w` g at its Spread ([`SUN_RAYS_G`]), `place.xy` the sun's place on the view (clip space, past ±1
/// outside it), `place.z` [`sun_rays_steps`], `place.w` SUN_RAYS_COVER_STEPS, `color` times the Intensity and the cosine of the sun's angle from
/// the view's axis.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SunRaysUniform {
	rays: [[f32; 4]; 4],
	sun: [f32; 4],
	place: [f32; 4],
	color: [f32; 4],
}

/// The post effects' passes ([`PostPipelines::pipeline`]).
#[derive(Clone, Copy, Debug)]
enum Pass {
	Down,
	Blur,
	/// The near blur's level
	Radiance,
	/// The far blur's level, then a disc over it
	Far,
	FarGather,
	Dof,
	/// A premultiplied layer (the level binding) over the source
	Over,
	/// BlurEffect: the blurred level mixed with the scene
	BlurOut,
	/// SunRaysEffect: where the sky shows, how much of each pixel's way to the sun is open sky, then the rays
	SunRaysSky,
	SunRaysOpen,
	SunRays,
}

pub struct PostPipelines {
	maker: Maker,
	layout: wgpu::BindGroupLayout,
	pipeline_layout: wgpu::PipelineLayout,
	common: &'static str,
	fullscreen: &'static str,
	/// The effects' module (post.wgsl) and SunRaysEffect's (sun_rays.wgsl), each read the first time a
	/// pass of its is made
	modules: [std::sync::OnceLock<wgpu::ShaderModule>; 2],
	/// Each [`Pass`]'s pipeline, made the first time an effect draws with it
	pipelines: [std::sync::OnceLock<wgpu::RenderPipeline>; 12],
	sampler: wgpu::Sampler,
}

impl PostPipelines {
	/// The layout the effects' passes bind by and their sampler: no pipeline yet
	/// ([`PostPipelines::pipeline`]).
	pub fn new(maker: Maker, common: &'static str, fullscreen: &'static str) -> Self {
		let device = &maker.device;
		let float = wgpu::TextureSampleType::Float { filterable: true };
		let texture = |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
			binding,
			visibility: wgpu::ShaderStages::FRAGMENT,
			ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
			count: None,
		};
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("post"),
			entries: &[
				texture(0, float),
				wgpu::BindGroupLayoutEntry {
					binding: 1,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
					count: None,
				},
				wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
				texture(3, float),
				texture(4, float),
				texture(5, wgpu::TextureSampleType::Depth),
				texture(6, float),
			],
		});
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("post"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("post"),
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			..Default::default()
		});
		Self { layout, pipeline_layout, common, fullscreen, modules: Default::default(), pipelines: Default::default(), sampler, maker }
	}

	/// Pre-compiles the blur pipelines commonly needed on the first live frame.
	pub(super) fn prewarm_live(&self) {
		for pass in [Pass::Blur, Pass::BlurOut] {
			let _ = self.pipeline(pass);
		}
	}

	fn pipeline(&self, pass: Pass) -> &wgpu::RenderPipeline {
		self.maker.once(&self.pipelines[pass as usize], &pass, || {
			let device = &self.maker.device;
			let rays = matches!(pass, Pass::SunRaysSky | Pass::SunRaysOpen | Pass::SunRays);
			let module = self.modules[rays as usize].get_or_init(|| {
				let (label, source) = if rays {
					("sun rays", format!("{}\n{}", super::pipelines::shader_source("fullscreen.wgsl", self.fullscreen), super::pipelines::shader_source("sun_rays.wgsl", include_str!("../../shaders/sun_rays.wgsl"))))
				} else {
					("post", format!("{}\n{}\n{}", super::pipelines::shader_source("common.wgsl", self.common), super::pipelines::shader_source("fullscreen.wgsl", self.fullscreen), super::pipelines::shader_source("post.wgsl", include_str!("../../shaders/post.wgsl"))))
				};
				device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) })
			});
			let entry = match pass {
				Pass::Down => "fs_post_down",
				Pass::Blur => "fs_post_blur",
				Pass::Radiance => "fs_post_radiance",
				Pass::Far => "fs_post_far",
				Pass::FarGather => "fs_post_far_gather",
				Pass::Dof => "fs_post_dof",
				Pass::Over => "fs_post_over",
				Pass::BlurOut => "fs_post_blur_out",
				Pass::SunRaysSky => "fs_sun_rays_sky",
				Pass::SunRaysOpen => "fs_sun_rays_open",
				Pass::SunRays => "fs_sun_rays",
			};
			device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some(entry),
				layout: Some(&self.pipeline_layout),
				vertex: wgpu::VertexState { module, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				fragment: Some(wgpu::FragmentState {
					module,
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

/// The scene's SunRaysEffects as one: (Intensity, Spread), None without any.
pub fn sun_rays(effects: &[PostEffect]) -> Option<(f32, f32)> {
	let mut intensity = 0.0f32;
	let mut strongest = (0.0f32, 1.0f32);
	for effect in effects {
		if let PostEffect::SunRays { intensity: own, spread } = effect {
			intensity += own.max(0.0);
			if *own > strongest.0 {
				strongest = (*own, *spread);
			}
		}
	}
	(intensity > 0.0).then_some((intensity, strongest.1.clamp(0.0, 1.0)))
}

/// The rays' colour per unit Intensity with the sun `elevation` degrees up.
fn sun_rays_color(elevation: f32) -> glam::Vec3 {
	if elevation <= 0.0 {
		return glam::Vec3::ZERO;
	}
	let day = glam::Vec3::from(SUN_RAYS_DAY).map(f32::sqrt);
	let low = glam::Vec3::from(SUN_RAYS_LOW).map(f32::sqrt);
	let shown = low.lerp(day, ((elevation - SUN_RAYS_LOW_BELOW) / (SUN_RAYS_DAY_ABOVE - SUN_RAYS_LOW_BELOW)).clamp(0.0, 1.0));
	shown * shown * (elevation / SUN_RAYS_FADE_BELOW).min(1.0)
}

/// SunRaysEffect's uniform for a view `height` pixels tall, None when it adds nothing (the sun down or behind the camera).
/// `view_proj` is the camera's, `rays` its [`crate::render::camera::Camera::ray_unprojection`].
pub fn sun_rays_uniform((intensity, spread): (f32, f32), sun: glam::Vec3, view_proj: glam::Mat4, rays: glam::Mat4, height: u32) -> Option<SunRaysUniform> {
	let color = sun_rays_color(sun.y.clamp(-1.0, 1.0).asin().to_degrees()) * intensity;
	let clip = view_proj * sun.extend(0.0);
	if color.max_element() <= 0.0 || clip.w <= 1e-6 {
		return None;
	}
	Some(SunRaysUniform {
		rays: rays.to_cols_array_2d(),
		sun: sun.extend(SUN_RAYS_G + (SUN_RAYS_G_WIDE - SUN_RAYS_G) * spread).to_array(),
		place: [clip.x / clip.w, clip.y / clip.w, sun_rays_steps(height) as f32, SUN_RAYS_COVER_STEPS],
		// clip.w is the sun's share along the view's axis: the cosine of its angle from it
		color: (color * clip.w.min(1.0)).extend(0.0).to_array(),
	})
}

/// What a BlurEffect does to a view ([`BLUR_HEIGHT`]): a Gaussian of `sigma` view pixels that ends at `reach`, mixed
/// with the sharp image by `share`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blur {
	pub sigma: f32,
	pub reach: f32,
	pub share: f32,
}

/// The scene's BlurEffect for a view `height` pixels tall, None without one. Of several the one with the greatest Size
/// takes priority (docs, classes/BlurEffect).
pub fn blur(effects: &[PostEffect], height: u32) -> Option<Blur> {
	let size = effects.iter().filter_map(|effect| if let PostEffect::Blur { size } = effect { Some(*size) } else { None }).reduce(f32::max)?;
	let size = size.clamp(0.0, BLUR_LARGEST_SIZE);
	(size > 0.0).then(|| Blur {
		sigma: (BLUR_SIGMA_A_SIZE * size).max(BLUR_SMALLEST_SIGMA) * height as f32 / BLUR_HEIGHT,
		reach: BLUR_REACH,
		share: (size / BLUR_WHOLE_SIZE).min(1.0),
	})
}

/// The steps what blends takes its far blur in (render::mod: one layer each that a frame uses).
pub const FAR_STEPS: u32 = 6;

/// How wide the far blur draws what lies `distance` studs from the camera in a view `height` pixels tall (focus: FocusDistance,
/// InFocusRadius, FarIntensity, NearIntensity): the root mean square of its two discs across a line, by how much of it shows.
fn far_sigma(focus: [f32; 4], distance: f32, height: f32) -> f32 {
	let past = DOF_FAR_SLOPE * (1.0 - (focus[0] + focus[1] + DOF_FAR_START) / distance.max(1e-3)).clamp(0.0, 1.0);
	let size = past * past;
	let radius = DOF_FAR_REACH * height * focus[2] * size;
	let smooth = 2.0 * DOF_FAR_SMOOTH;
	// (a disc's variance across a line is a quarter of its radius squared)
	let second = if focus[2] < DOF_FAR_FINE_BELOW { radius } else { smooth };
	0.5 * (size.min(1.0) * (radius * radius + second * second)).sqrt()
}

/// The widest [`far_sigma`] in a view `height` pixels tall.
fn far_sigma_widest(height: f32) -> f32 {
	far_sigma([0.0, 0.0, 1.0, 0.0], f32::INFINITY, height)
}

/// [`far_sigma`] as a share of the widest, for what blends (by its depth, which it is ordered by: the shares then only fall from
/// back to front).
pub fn far_blur_share(focus: [f32; 4], distance: f32, height: u32) -> f32 {
	(far_sigma(focus, distance, height as f32) / far_sigma_widest(height as f32)).min(1.0)
}

/// What a DepthOfFieldEffect needs of the view: the camera's near plane, the tangents of half its angles (across, up) and how many
/// render pixels a side make a pixel of the view.
#[derive(Clone, Copy, Debug)]
pub struct FieldView {
	pub near_plane: f32,
	pub tangents: [f32; 2],
	pub supersample: u32,
}

/// The scene's DepthOfFieldEffect (the first one).
pub fn depth_of_field(effects: &[PostEffect]) -> Option<[f32; 4]> {
	effects.iter().find_map(|effect| match effect {
		PostEffect::DepthOfField { far_intensity, focus_distance, in_focus_radius, near_intensity } => Some([*focus_distance, in_focus_radius.max(0.0), far_intensity.clamp(0.0, 1.0), near_intensity.clamp(0.0, 1.0)]),
		_ => None,
	})
}

/// Render targets and passes of the post effects, encoded in order.
pub struct PostPasses<'a> {
	/// Made by the first effect a view draws ([`Lazy`])
	pipelines: &'a Lazy<PostPipelines>,
	views: Vec<wgpu::TextureView>,
	passes: Vec<(wgpu::BindGroup, &'a wgpu::RenderPipeline, usize)>,
}

impl<'a> PostPasses<'a> {
	pub fn new(pipelines: &'a Lazy<PostPipelines>) -> Self {
		Self { pipelines, views: Vec::new(), passes: Vec::new() }
	}

	fn target(&mut self, lease: &Lease, label: &str, (width, height): (u32, u32), format: wgpu::TextureFormat) -> usize {
		let view = lease.scratch_view(&wgpu::TextureDescriptor {
			label: Some(label),
			size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
			view_formats: &[],
		});
		self.views.push(view);
		self.views.len() - 1
	}

	pub fn view(&self, index: usize) -> &wgpu::TextureView {
		&self.views[index]
	}

	#[allow(clippy::too_many_arguments)]
	fn pass(&mut self, lease: &Lease, pipeline: &'a wgpu::RenderPipeline, source: &wgpu::TextureView, uniform: PostUniform, mid: &wgpu::TextureView, wide: &wgpu::TextureView, depth: &wgpu::TextureView, target: usize) {
		self.pass_near(lease, pipeline, source, uniform, [mid, wide, mid], depth, target);
	}

	/// [`Self::pass`] with the near level too: `levels` = middle, widest, near.
	#[allow(clippy::too_many_arguments)]
	fn pass_near(&mut self, lease: &Lease, pipeline: &'a wgpu::RenderPipeline, source: &wgpu::TextureView, uniform: PostUniform, levels: [&wgpu::TextureView; 3], depth: &wgpu::TextureView, target: usize) {
		let [mid, wide, near] = levels;
		let buffer = lease.buffer("post params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&uniform));
		let group = lease.device().create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("post"),
			layout: &self.pipelines.layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
				wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.pipelines.sampler) },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(mid) },
				wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(wide) },
				wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(depth) },
				wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(near) },
			],
		});
		self.passes.push((group, pipeline, target));
	}

	/// A Gaussian of `sigma` texels of `source` (`size` texels), boxed down while sigma exceeds
	/// MAX_SIGMA, or with a `reach` (texels of `source` past which it gives nothing) while what it
	/// spans exceeds MAX_REACH; returns the blurred level and its texel size in source texels.
	#[allow(clippy::too_many_arguments)]
	fn gaussian(&mut self, lease: &Lease, source: &wgpu::TextureView, size: (u32, u32), sigma: f32, reach: Option<f32>, filler: &wgpu::TextureView, depth: &wgpu::TextureView, label: &str) -> (usize, f32) {
		let mut level = source.clone();
		let mut level_size = size;
		let mut texels = 1.0f32;
		let coarse = |texels: f32| reach.map_or(sigma / texels > MAX_SIGMA, |reach| (3.5 * sigma).min(reach) / texels > MAX_REACH);
		while coarse(texels) && level_size.0.min(level_size.1) > 8 {
			let next = (level_size.0.div_ceil(2), level_size.1.div_ceil(2));
			let target = self.target(lease, label, next, HDR_FORMAT);
			self.pass(lease, self.pipelines.pipeline(Pass::Down), &level, PostUniform::default(), filler, filler, depth, target);
			level = self.views[target].clone();
			level_size = next;
			texels *= 2.0;
		}
		// the boxes and the bilinear read back of a coarser level blur already: their variance comes off
		let upsampling = if texels > 1.0 { texels * texels / 6.0 } else { 0.0 };
		let remaining = ((sigma * sigma - (texels * texels - 1.0) / 12.0 - upsampling).max(0.0)).sqrt() / texels;
		// (z is where the kernel ends: half a texel past its last whole tap, or the reach, which may end within one)
		let whole = (remaining * 3.5).ceil() + 0.5;
		let end = reach.map_or(whole, |reach| whole.min(reach / texels));
		let uniform = |direction: f32| PostUniform { blur: [remaining.max(0.3), direction, end, 0.0], ..Default::default() };
		let horizontal = self.target(lease, label, level_size, HDR_FORMAT);
		self.pass(lease, self.pipelines.pipeline(Pass::Blur), &level, uniform(0.0), filler, filler, depth, horizontal);
		let vertical = self.target(lease, label, level_size, HDR_FORMAT);
		let input = self.views[horizontal].clone();
		self.pass(lease, self.pipelines.pipeline(Pass::Blur), &input, uniform(1.0), filler, filler, depth, vertical);
		(vertical, texels)
	}

	/// BlurEffect on `color` (the scene's premultiplied √x, `size` render pixels; `blur` with its sigma and reach in
	/// render pixels), into a new target of the same kind; returns its index.
	pub fn blur(&mut self, lease: &Lease, color: &wgpu::TextureView, size: (u32, u32), blur: Blur, filler: &wgpu::TextureView, depth: &wgpu::TextureView) -> usize {
		let (blurred, texels) = self.gaussian(lease, color, size, blur.sigma, Some(blur.reach), filler, depth, "blur level");
		let level = self.views[blurred].clone();
		let output = self.target(lease, "blurred", size, HDR_FORMAT);
		self.pass(lease, self.pipelines.pipeline(Pass::BlurOut), color, PostUniform { blur: [blur.share, 0.0, 0.0, 0.0], texels: [texels, 0.0, 0.0, 0.0], ..Default::default() }, &level, filler, depth, output);
		output
	}

	/// The far blur's level ([`DOF_FAR_REACH`]) of the scene target `color`, by its `depth`; read back over the whole view.
	#[allow(clippy::too_many_arguments)]
	fn far_level(&mut self, lease: &Lease, color: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), focus: [f32; 4], view: FieldView, filler: &wgpu::TextureView) -> usize {
		let fine = focus[2] < DOF_FAR_FINE_BELOW;
		let cell = if fine { 1 } else { 2 };
		let level = (size.0.div_ceil(cell * view.supersample), size.1.div_ceil(cell * view.supersample));
		let reduce = PostUniform {
			blur: [view.tangents[0], view.tangents[1], 0.0, 0.0],
			focus,
			lens: [view.near_plane, 0.0, 0.0, 0.0],
			texels: [size.0 as f32 / level.0 as f32, size.1 as f32 / level.1 as f32, cell as f32, view.supersample as f32],
		};
		let mut target = self.target(lease, "dof far", level, HDR_FORMAT);
		self.pass(lease, self.pipelines.pipeline(Pass::Far), color, reduce, filler, filler, depth, target);
		let reach = DOF_FAR_REACH * level.1 as f32 * focus[2];
		for disc in [[reach, 0.0], if fine { [reach, 0.0] } else { [0.0, DOF_FAR_SMOOTH] }] {
			let source = self.views[target].clone();
			target = self.target(lease, "dof far", level, HDR_FORMAT);
			self.pass(lease, self.pipelines.pipeline(Pass::FarGather), &source, PostUniform { blur: [disc[0], disc[1], 0.0, 0.0], ..Default::default() }, filler, filler, depth, target);
		}
		target
	}

	/// The field alone: the scene target `color` (premultiplied √x, `size` render pixels) blurred by its
	/// `depth`, into a new target of the same kind; returns its index.
	#[allow(clippy::too_many_arguments)]
	fn field(&mut self, lease: &Lease, color: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), focus: [f32; 4], view: FieldView, filler: &wgpu::TextureView) -> usize {
		let scale = dof_scale(size.1);
		let factor = (size.1 / REFERENCE_HEIGHT as u32).clamp(1, 8);
		let working = (size.0.div_ceil(factor), size.1.div_ceil(factor));
		let far = if focus[2] > 0.0 {
			let far = self.far_level(lease, color, depth, size, focus, view, filler);
			self.views[far].clone()
		} else {
			filler.clone()
		};
		let lens = [view.near_plane, DOF_SIGMA * scale, 0.0, 0.0];
		// the near layer: each pixel's radiance with its membership
		let target = self.target(lease, "dof near", working, HDR_FORMAT);
		self.pass(lease, self.pipelines.pipeline(Pass::Radiance), color, PostUniform { focus, lens, texels: [0.0, 0.0, factor as f32, 0.0], ..Default::default() }, filler, filler, depth, target);
		let layer = self.views[target].clone();
		// the near layer's own width, by NearIntensity (its membership only fades it in)
		let near_sigma = DOF_NEAR_SIGMA * (2.0 * focus[3]).min(1.0);
		let (near, near_texels) = self.gaussian(lease, &layer, working, near_sigma * scale / factor as f32, None, filler, depth, "dof level");
		let output = self.target(lease, "dof", size, HDR_FORMAT);
		let uniform = PostUniform { blur: [view.tangents[0], view.tangents[1], 0.0, 0.0], focus, lens, texels: [0.0, 0.0, 0.0, near_texels * factor as f32] };
		let near = self.views[near].clone();
		self.pass_near(lease, self.pipelines.pipeline(Pass::Dof), color, uniform, [&far, filler, &near], depth, output);
		output
	}

	/// DepthOfFieldEffect on `color` (the scene's premultiplied √x, opaque) by the opaque scene's
	/// `depth`, into a new target of the same kind; `late` (what blends: layers of the same kind over
	/// transparent black, each with its far blur as a share of the largest, farthest first) is blurred
	/// by that share and laid over the field's far image in turn, the field's near blur taken after over
	/// all of it; returns its index.
	#[allow(clippy::too_many_arguments)]
	pub fn depth_of_field(&mut self, lease: &Lease, color: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), focus: [f32; 4], view: FieldView, filler: &wgpu::TextureView, late: &[(f32, &wgpu::TextureView)]) -> usize {
		if late.is_empty() {
			return self.field(lease, color, depth, size, focus, view, filler);
		}
		let widest = far_sigma_widest((size.1 / view.supersample) as f32) * view.supersample as f32;
		let mut current = self.field(lease, color, depth, size, [focus[0], focus[1], focus[2], 0.0], view, filler);
		for (share, layer) in late {
			let (level, texels) = if *share > 0.0 {
				let (index, texels) = self.gaussian(lease, layer, size, share * widest, None, filler, depth, "late level");
				(self.views[index].clone(), texels)
			} else {
				((*layer).clone(), 1.0)
			};
			let below = self.views[current].clone();
			let over = self.target(lease, "dof and what blends", size, HDR_FORMAT);
			self.pass(lease, self.pipelines.pipeline(Pass::Over), &below, PostUniform { texels: [texels, 0.0, 0.0, 0.0], ..Default::default() }, &level, filler, depth, over);
			current = over;
		}
		if focus[3] > 0.0 {
			let combined = self.views[current].clone();
			current = self.field(lease, &combined, depth, size, [focus[0], focus[1], 0.0, focus[3]], view, filler);
		}
		current
	}

	/// SunRaysEffect: what the rays add to the scene's radiance, at a quarter of the view's `size`
	/// (`depth`: the opaque parts', single-sampled); returns its index.
	pub fn sun_rays(&mut self, lease: &Lease, uniform: &SunRaysUniform, depth: &wgpu::TextureView, size: (u32, u32), filler: &wgpu::TextureView) -> usize {
		let quarter = (size.0.div_ceil(4), size.1.div_ceil(4));
		let sky = self.target(lease, "sun rays' sky", (size.0.div_ceil(2), size.1.div_ceil(2)), HDR_FORMAT);
		let open = self.target(lease, "sun rays' open way", quarter, HDR_FORMAT);
		let rays = self.target(lease, "sun rays", quarter, HDR_FORMAT);
		let buffer = lease.buffer("sun rays params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(uniform));
		let (skies, ways) = (self.views[sky].clone(), self.views[open].clone());
		for (pass, source, target) in [(Pass::SunRaysSky, filler, sky), (Pass::SunRaysOpen, &skies, open), (Pass::SunRays, &ways, rays)] {
			let group = lease.device().create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("sun rays"),
				layout: &self.pipelines.layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
					wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.pipelines.sampler) },
					wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(filler) },
					wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(filler) },
					wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(depth) },
					wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(filler) },
				],
			});
			self.passes.push((group, self.pipelines.pipeline(pass), target));
		}
		rays
	}

	/// Encodes every pass in order.
	pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, profile: &super::profile::Profile) {
		for (group, pipeline, target) in &self.passes {
			let view = &self.views[*target];
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("post"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("post"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, group, &[]);
			pass.draw(0..3, 0..1);
		}
	}
}

#[cfg(test)]
mod tests {
	use crate::render::fixture_state::FixtureState;
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, NumberSequence, NumberSequenceKeypoint, Variant};

	use super::super::camera::CameraSpec;
	use super::super::{Renderer, ViewRequest};
	use crate::scene::build::{ModelBuilder, PartSpec};
	use crate::scene::environment::PostEffect;

	/// Six steps in the scene board's views, twelve in the recorded ones 1116 and 1620 tall (where in between: not yet measured)
	#[test]
	fn sun_rays_take_fewer_steps_in_a_small_view() {
		assert_eq!([360, 404, 606, 1116, 1620].map(super::sun_rays_steps), [6, 6, 6, 12, 12]);
	}

	#[test]
	fn far_blur_share_follows_the_field() {
		let cutscene = [85.0, 30.0, 0.79, 0.0];
		assert_eq!(super::far_blur_share(cutscene, 100.0, 1116), 0.0, "in focus");
		assert!(super::far_blur_share(cutscene, 160.0, 1116) < 0.25, "just past the field's far edge");
		let default = [0.05, 10.0, 0.75, 0.75];
		assert!(super::far_blur_share([0.05, 10.0, 1.0, 0.75], 1e6, 1116) > 0.999, "the largest");
		// post.wgsl has the same figures
		let source = include_str!("../../shaders/post.wgsl");
		for (name, value) in [("DOF_FAR_START", super::DOF_FAR_START), ("DOF_FAR_SLOPE", super::DOF_FAR_SLOPE)] {
			assert!(source.contains(&format!("const {name}: f32 = {value:?};")), "post.wgsl's {name} differs");
		}
		assert!(super::far_blur_share(default, 50.0, 1116) > super::far_blur_share(default, 20.0, 1116));
	}

	/// A white Beam 60 studs out before a black backdrop 600 out: Roblox's default field blurs it by its own
	/// depth, a near-only field leaves it sharp (the backdrop behind it is far) (post-depth-blended).
	#[test]
	fn what_blends_takes_the_far_blur_of_its_own_depth() {
		let state = FixtureState::new("dof-blended");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let mut model = ModelBuilder::new("BlendedField");
		model.part(&PartSpec { name: "Backdrop".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 600.0)), size: Vec3::new(2000.0, 2000.0, 1.0), color: [0, 0, 0], material: 288, ..Default::default() });
		let anchor = model.part(&PartSpec { name: "Anchor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 60.0)), size: Vec3::splat(0.2), transparency: 1.0, ..Default::default() });
		let half = Vec3::new(0.0, 2.0, 0.0);
		let a0 = model.child(anchor, InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(-half))));
		let a1 = model.child(anchor, InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(half))));
		let white = Color3::new(1.0, 1.0, 1.0);
		model.child(
			anchor,
			InstanceBuilder::new("Beam")
				.with_property("Attachment0", Variant::Ref(a0))
				.with_property("Attachment1", Variant::Ref(a1))
				.with_property("Color", ColorSequence { keypoints: vec![ColorSequenceKeypoint::new(0.0, white), ColorSequenceKeypoint::new(1.0, white)] })
				.with_property("Transparency", NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, 0.0, 0.0), NumberSequenceKeypoint::new(1.0, 0.0, 0.0)] })
				.with_property("Width0", 4.0f32)
				.with_property("Width1", 4.0f32)
				.with_property("FaceCamera", true)
				.with_property("LightInfluence", 0.0f32)
				.with_property("TextureSpeed", 0.0f32),
		);
		let document = model.into_document();
		let (width, height) = (600usize, 1116usize);
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: [0.0, 0.0, 10.0], fov: 20.0 }, ..Default::default() };
		let draw = |effects: Vec<PostEffect>| {
			let mut scene = crate::scene::extract::extract(&document);
			scene.environment.effects = effects;
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			views.pop().unwrap().finish(&mut stats).unwrap().rgba
		};
		// the pixels of the middle row on the beam's edges, between dark and the beam's own light
		let spill = |rgba: &[u8]| {
			let row = height / 2 * width * 4;
			(0..width).map(|x| rgba[row + x * 4]).filter(|value| (16..200).contains(value)).count()
		};
		let field = |far: f32, focus: f32, radius: f32, near: f32| vec![PostEffect::DepthOfField { far_intensity: far, focus_distance: focus, in_focus_radius: radius, near_intensity: near }];
		let sharp = spill(&draw(Vec::new()));
		let default = spill(&draw(field(0.75, 0.05, 10.0, 0.75)));
		let near = spill(&draw(field(0.0, 300.0, 10.0, 1.0)));
		assert!(default >= sharp + 12, "the default field blurs the beam's edges: {default} ramp pixels against {sharp}");
		assert!(near.abs_diff(sharp) <= 1, "a near-only field leaves it sharp before the far backdrop: {near} ramp pixels against {sharp}");
		drop(renderer);
	}

	/// A board in focus 12 studs off, its edge a little aslant, before a dark backdrop 200 off: a pixel the edge crosses takes
	/// the far blur of the backdrop, however much of it the board covers (field_depth.wgsl). In Studio 0.752 (a grey board
	/// of 172 over one of 74, FocusDistance 12, InFocusRadius 2, FarIntensity 1, a view 1189 px tall) a pixel 0.7 covered
	/// carries 0.27 of the board's light before a backdrop 200 studs off and 0.30 before one 45 off, where the sharp picture's
	/// pixel carries 0.72.
	#[test]
	fn a_pixel_an_outline_crosses_blurs_as_what_lies_behind_it() {
		let state = FixtureState::new("dof-outline");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut model = ModelBuilder::new("Outline");
		model.part(&PartSpec { name: "Backdrop".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 200.5)), size: Vec3::new(600.0, 600.0, 1.0), color: [0, 0, 0], material: 288, ..Default::default() });
		let aslant = Affine3A::from_rotation_z(0.05) * Affine3A::from_translation(Vec3::new(10.0, 0.0, 12.5));
		model.part(&PartSpec { name: "Board".into(), cframe: aslant, size: Vec3::new(20.0, 40.0, 1.0), color: [150, 150, 150], cast_shadow: false, ..Default::default() });
		let document = model.into_document();
		let (width, height) = (240usize, 360usize);
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: [0.0, 0.0, 10.0], fov: 50.0 }, ..Default::default() };
		let draw = |effects: Vec<PostEffect>| {
			let mut scene = crate::scene::extract::extract(&document);
			scene.environment.effects = effects;
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			views.pop().unwrap().finish(&mut stats).unwrap().rgba
		};
		let sharp = draw(Vec::new());
		let field = draw(vec![PostEffect::DepthOfField { far_intensity: 1.0, focus_distance: 12.0, in_focus_radius: 2.0, near_intensity: 0.0 }]);
		// the board's share of a pixel's light, over the pixels of the middle rows its edge half covers or more
		let light = |rgba: &[u8], pixel: usize| (rgba[pixel * 4 + 1] as f32).powi(2);
		let mut shares = Vec::new();
		for row in height / 6..height * 5 / 6 {
			let [left, right] = [10, width - 10].map(|x| light(&sharp, row * width + x));
			let (dark, board) = (left.min(right), left.max(right));
			for x in 10..width - 10 {
				let [before, after] = [&sharp, &field].map(|picture| (light(picture, row * width + x) - dark) / (board - dark));
				if (0.4..0.9).contains(&before) {
					shares.push([before, after]);
				}
			}
		}
		let mean = |index: usize| shares.iter().map(|share| share[index]).sum::<f32>() / shares.len() as f32;
		assert!(shares.len() > 30, "{} pixels on the edge", shares.len());
		assert!(mean(1) < 0.4, "the edge's pixels keep {} of the board's light, {} without the field", mean(1), mean(0));
	}

	/// Studio's far blur of a wall 70 studs off (Roblox Studio 0.752, quality level 21, a view 1063 x 1189 turned by 0.05 radians, FocusDistance
	/// 12, InFocusRadius 2): a line 4 px wide on it, and a board in focus 12 studs off before it. The light per row, as shares of the line's
	/// light and of the board's, over the columns between 0.18 and 0.22 of the view's axis to the right.
	struct Aslant {
		width: usize,
		height: usize,
		/// (rows above the line's middle, rows above the board's upper edge) of each pixel of those columns, and its index
		pixels: Vec<([f32; 2], usize)>,
	}

	impl Aslant {
		const LINE: [f32; 2] = [0.36, 0.36314];
		const BOARD: [f32; 2] = [0.2, 0.27];

		fn new() -> Self {
			let (width, height) = (1063usize, 1189usize);
			let focal = height as f32 / 2.0 / 25f32.to_radians().tan();
			let (sin, cos) = 0.05f32.sin_cos();
			let mut pixels = Vec::new();
			for index in 0..width * height {
				let [x, y] = [(index % width) as f32 + 0.5 - width as f32 / 2.0, height as f32 / 2.0 - (index / width) as f32 - 0.5].map(|v| v / focal);
				let [across, up] = [x * cos + y * sin, y * cos - x * sin];
				if (0.18..0.22).contains(&across) {
					pixels.push(([(up - (Self::LINE[0] + Self::LINE[1]) * 0.5) * focal, (up - Self::BOARD[1]) * focal], index));
				}
			}
			Self { width, height, pixels }
		}

		/// The light (before the tone curve, resolve.wgsl) of the green channel with FarIntensity `far`, without the effect for None.
		fn draw(&self, renderer: &Renderer, far: Option<f32>) -> Vec<f32> {
			let mut model = ModelBuilder::new("Aslant");
			let mut flat = |name: &str, depth: f32, [low, high]: [f32; 2], grey: u8| {
				let turn = Affine3A::from_rotation_z(0.05) * Affine3A::from_translation(Vec3::new(0.0, (low + high) * 0.5 * depth, -depth - 0.005));
				model.part(&PartSpec { name: name.into(), cframe: turn, size: Vec3::new(4.0 * depth, (high - low) * depth, 0.01), color: [grey; 3], material: 288, ..Default::default() });
			};
			flat("Wall", 70.0, [-1.0, Self::LINE[0]], 20);
			flat("Line", 70.0, Self::LINE, 110);
			flat("Wall above", 70.0, [Self::LINE[1], 1.0], 20);
			flat("Board", 12.0, Self::BOARD, 110);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = far.map(|far| PostEffect::DepthOfField { far_intensity: far, focus_distance: 12.0, in_focus_radius: 2.0, near_intensity: 0.0 }).into_iter().collect();
			let request = ViewRequest { width: self.width as u32, height: self.height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -10.0], fov: 50.0 }, bloom: false, ..Default::default() };
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			let rgba = views.pop().unwrap().finish(&mut stats).unwrap().rgba;
			let shown = |x: f32| (x * x * (2.86323 - 0.12587 * x) / (x * (1.98625 * x + 2.2946) + 1.0)).sqrt() * 255.0;
			let light: Vec<f32> = (0..=255).map(|value| (0..16).fold([0.0f32, 2.0], |[low, high], _| if shown((low + high) * 0.5) < value as f32 { [(low + high) * 0.5, high] } else { [low, (low + high) * 0.5] })[0]).collect();
			rgba.as_chunks::<4>().0.iter().map(|pixel| light[pixel[1] as usize]).collect()
		}

		/// The mean light by whole rows from `rows.start` above the line's middle (`from` 0) or the board's edge (1).
		fn rows(&self, light: &[f32], from: usize, rows: std::ops::Range<i32>, offset: f32) -> Vec<f32> {
			let mut sums = vec![[0.0f32; 2]; rows.len()];
			for (place, index) in &self.pixels {
				let row = (place[from] + offset).floor() as i32 - rows.start;
				if let Some(sum) = usize::try_from(row).ok().and_then(|row| sums.get_mut(row)) {
					*sum = [sum[0] + light[*index], sum[1] + 1.0];
				}
			}
			sums.iter().map(|[sum, count]| sum / count).collect()
		}
	}

	/// Far behind the field a line spreads over a disc whose radius grows with FarIntensity ([`super::DOF_FAR_REACH`]), not a bell: the
	/// thousandths of its light in each row from its middle out, as Studio shows them ([`Aslant`]).
	#[test]
	fn the_far_blur_spreads_light_over_a_disc_as_in_studio() {
		let state = FixtureState::new("dof-disc");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let view = Aslant::new();
		let line = |far: Option<f32>| {
			let rows = view.rows(&view.draw(&renderer, far), 0, -24..25, 0.5);
			let wall = (rows[..3].iter().sum::<f32>() + rows[46..].iter().sum::<f32>()) / 6.0;
			rows.iter().map(|row| row - wall).collect::<Vec<f32>>()
		};
		let whole: f32 = line(None).iter().sum();
		let studio: [(f32, [f32; 21]); 4] = [
			(1.0, [50.0, 50.0, 50.0, 48.5, 47.0, 45.0, 42.5, 39.0, 35.0, 30.5, 25.0, 19.5, 14.5, 10.0, 6.0, 3.5, 2.0, 1.0, 0.0, 0.0, 0.0]),
			(0.5, [90.0, 88.0, 82.0, 73.0, 61.5, 49.5, 36.5, 25.5, 16.5, 9.5, 5.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
			(0.25, [118.0, 112.5, 99.5, 80.5, 59.5, 39.5, 23.5, 12.0, 5.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
			(0.1, [249.0, 223.5, 117.0, 29.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		];
		for (far, shares) in studio {
			let rows = line(Some(far));
			let drawn: Vec<f32> = (0..21).map(|row| (rows[24 - row] + rows[24 + row]) * 0.5 / whole * 1000.0).collect();
			let off = drawn.iter().zip(shares).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < if far < 0.2 { 25.0 } else { 4.0 }, "FarIntensity {far}: {off} thousandths off, drawn {drawn:.1?}");
		}
	}

	/// What is in focus gives little of its light to the blur behind it: the percent of the board's light in the rows past its edge, as
	/// Studio shows them ([`Aslant`]).
	#[test]
	fn what_is_in_focus_gives_the_far_blur_little_light() {
		let state = FixtureState::new("dof-in-focus");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let view = Aslant::new();
		for (far, studio) in [(1.0, [10.6, 7.7, 6.1, 5.2, 4.4, 4.0, 3.5, 3.1, 2.7, 2.1, 1.7, 1.2, 0.7, 0.4]), (0.25, [17.9, 12.7, 8.5, 5.1, 2.7, 1.2, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])] {
			let rows = view.rows(&view.draw(&renderer, Some(far)), 1, -12..40, 0.0);
			let (board, wall) = (rows[0], rows[46..].iter().sum::<f32>() / 6.0);
			let drawn: Vec<f32> = rows[13..27].iter().map(|row| (row - wall) / (board - wall) * 100.0).collect();
			let off = drawn.iter().zip(studio).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 3.5, "FarIntensity {far}: {off} percent off, drawn {drawn:.1?}");
		}
	}
}
