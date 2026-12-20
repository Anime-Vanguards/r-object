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

/// DepthOfFieldEffect's largest blur and its middle level (sigma px at 1116 px; post-depth: the far
/// checkers stop growing at 6.1-6.6 px).
const DOF_SIGMA: f32 = 6.6;
const DOF_MID_SIGMA: f32 = 3.0;
/// The near image's blur at NearIntensity 0.5 and over (the boards 8 and 16 studs off before a band from 35: 8.3 to 9.2 px
/// in a view 1620 px tall).
const DOF_NEAR_SIGMA: f32 = 6.3;
/// The share of a pixel's view depth past the sharp band at which the far blur is as wide as the middle layer, and the one
/// at which it is as wide as it gets (post.wgsl `dof_blurs`, which mirrors them). From the edge between the white and the dark
/// half of six boards 8 to 110 studs away in four recorded scenes (studio-harness 3d-light/
/// audit-depthoffieldeffect-depthoffieldeffect-{focusdistance-10, focusdistance-40, infocusradius-30, nearintensity-1},
/// 2026-12-17, a view 1620 px tall), on linear light. Behind the band, at FarIntensity 0.75, the edge is a mix of the sharp
/// one and a blur: at shares 0.06, 0.25, 0.36, 0.46, 0.59 and 0.63 of the depth 0, 0.16, 0.35, 0.46, 0.86 and 0.88 of it
/// blurred, (1.54 share)^2 (a free power fits 2.09), by 4.2 px, the middle layer's width; then all of it, by 6.3 and 8.2 px at
/// 0.75 and 0.86. Before the band 0.15 to 0.19 of it is blurred at a share of 0.25 and all of it from 1.19, its edge where the
/// board's is. The four scenes' points off by more than 2 of 255 went from 18 of 96 to 3.
const DOF_BEND: f32 = 0.648;
const DOF_WIDEST: f32 = 0.92;

/// How much a DepthOfFieldEffect's widths, given in px of a view REFERENCE_HEIGHT tall, grow with the view: slower than its
/// height, as its power 0.784. Two heights say so: 1620 px (the recorded scenes of [`DOF_BEND`]) and 404 px, where the scene
/// board's fifteen scenes with the effect draw closest at 1.35 times the width the height alone would give (1.2 to 1.6
/// tried). Between and beyond them it is a guess.
fn dof_scale(height: u32) -> f32 {
	let height = height as f32;
	height / REFERENCE_HEIGHT * (1620.0 / height).powf(0.216)
}

/// SunRaysEffect in open sky: what it adds per unit Intensity by the angle from the sun
/// ([`SUN_RAYS_ANGLES`] degrees), relative to Spread 1 at 6 degrees, per Spread (post-sunrays-sky,
/// post-sunrays-time: the sun hidden or shown, over black, white and the default skies, at 25, 50
/// and 90 degree views alike; tools/analysis/post_fit.py). Past 40 degrees (61 at Spread 1) a power
/// law of the last measured ten. Several effects: their Intensities add, the strongest one's Spread.
const SUN_RAYS_ANGLES: [f32; 22] = [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0, 35.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 120.0, 180.0];
const SUN_RAYS_PROFILE: [(f32, [f32; 22]); 8] = [
	(0.0, [2.045, 2.045, 2.072, 2.085, 1.666, 1.162, 0.735, 0.4643, 0.31, 0.217, 0.1579, 0.07991, 0.04542, 0.02832, 0.02118, 0.01108, 0.006528, 0.004173, 0.002832, 0.002012, 0.0008728, 0.000269]),
	(0.05, [5.608, 5.608, 5.882, 6.017, 4.731, 3.287, 2.082, 1.339, 0.9054, 0.6424, 0.4687, 0.2474, 0.1416, 0.1059, 0.07039, 0.03786, 0.02281, 0.01486, 0.01026, 0.007393, 0.003324, 0.001077]),
	(0.1, [10.22, 10.22, 10.15, 9.476, 7.263, 4.892, 3.094, 2.038, 1.4, 0.9976, 0.7297, 0.3712, 0.208, 0.1272, 0.08382, 0.041, 0.02286, 0.01395, 0.009093, 0.006235, 0.00248, 0.0006764]),
	(0.15, [13.69, 13.69, 13.82, 12.25, 8.574, 5.556, 3.673, 2.534, 1.797, 1.319, 0.9868, 0.5267, 0.3059, 0.1946, 0.1416, 0.07441, 0.04399, 0.02821, 0.01919, 0.01367, 0.005963, 0.001853]),
	(0.25, [12.91, 12.91, 12.72, 9.647, 7.31, 5.324, 3.927, 2.915, 2.193, 1.672, 1.297, 0.7292, 0.4335, 0.2749, 0.1886, 0.09724, 0.05661, 0.03583, 0.0241, 0.01699, 0.007236, 0.002172]),
	(0.5, [4.291, 4.291, 4.119, 3.838, 3.429, 3.003, 2.596, 2.234, 1.904, 1.62, 1.376, 0.9256, 0.6297, 0.4371, 0.3171, 0.1835, 0.1174, 0.08046, 0.058, 0.04346, 0.02147, 0.007949]),
	(0.75, [1.84, 1.84, 1.863, 1.824, 1.717, 1.615, 1.5, 1.388, 1.274, 1.163, 1.056, 0.8184, 0.6275, 0.4792, 0.3724, 0.246, 0.1753, 0.1317, 0.1027, 0.08253, 0.04836, 0.02276]),
	(1.0, [1.029, 1.024, 1.013, 1.012, 0.9848, 0.9555, 0.9183, 0.8777, 0.8362, 0.7923, 0.7466, 0.6371, 0.5339, 0.4414, 0.3639, 0.2359, 0.1529, 0.1067, 0.07738, 0.0583, 0.02919, 0.01101]),
];

/// SunRaysEffect's colour (radiance per unit Intensity at the profile's 1) follows the sun's elevation
/// alone (post-sunrays-clock: the same at 16:00 40 degrees south as at 17:00 on the equator; nothing
/// from Brightness, ColorShift_Top, the Atmosphere, the sky or the sun's texture and size): blue-grey
/// above 23.5 degrees, orange below 14.3, between the two linear in √ space; from 5.75 degrees down to
/// the horizon it fades linearly to nothing; no rays from the moon.
const SUN_RAYS_DAY: [f32; 3] = [6.17, 7.05, 10.78];
const SUN_RAYS_LOW: [f32; 3] = [11.01, 4.25, 0.0];
const SUN_RAYS_LOW_BELOW: f32 = 14.3;
const SUN_RAYS_DAY_ABOVE: f32 = 23.5;
const SUN_RAYS_FADE_BELOW: f32 = 5.75;

/// A sun away from the view's axis gives weaker rays and bends their profile (a Roblox client,
/// fixtures/post-effects.luau "rays": the sun at 15 to 55 degrees off the axis, on the view and past its
/// edges, at Spreads 0, 0.1, 0.25 and 1, through 50 and 90 degree fields of view). Beside the sun the rays
/// are the open-sky profile times the cosine of the sun's angle from the axis, whatever the field of view
/// (0.966 / 0.927 / 0.866 / 0.742 at 15 / 22 / 30 / 42 degrees); towards the view's centre the profile
/// reads a smaller angle and away from it a larger one, θ (1 - SUN_RAYS_TOWARD α θ cos φ) with α the
/// sun's angle from the axis, θ the pixel's from the sun (radians) and φ the angle on the view between
/// the way to the pixel and the way to the centre from the sun (sun_rays.wgsl): 30 degrees off the axis a
/// Spread 1 wash is 1.12 times as strong 55 degrees towards the centre as beside the sun. Mean |log| error of
/// the rays against the client's over the in-view suns: Spread 1 0.004-0.112 → 0.004-0.009, Spread 0.25
/// 0.013-0.212 → 0.013-0.052, Spread 0.1 0.025-0.260 → 0.025-0.098 (r-object faded by exp(-0.09 r²) with r
/// the sun's distance from the centre in half heights, right at 50 degrees beside the sun alone).
const SUN_RAYS_TOWARD: f32 = 0.221;

/// A sun past the view's edge fades further, pixel by pixel: by θ, the pixel's angle from the sun, and `past`, the sun's angle
/// from the point of the view's border that stands in for it (both in degrees; nothing more while the sun is on the view):
///
/// far + (near - far) exp(-(θ - past) / SUN_RAYS_EDGE_REACH), near = 1 / (1 + (past / a)^b) with a and b SUN_RAYS_EDGE_NEAR
/// at the Spread, far = 1 / (1 + (past / a)^b) with SUN_RAYS_EDGE_FAR's.
///
/// The border point lies on the way from the pixel to the sun, moved SUN_RAYS_EDGE_MIDDLE of the way to where the line from
/// the view's middle to the sun leaves the view. Recorded with our own automation tool (studio-automation, Roblox Studio
/// 0.751): SunRaysEffect at Intensity 0.1 over a black sky, the sun 40 degrees up and 10, 21, 29 and 38 degrees past the
/// upper, lower and side edges and a corner of 30 and 60 degree views, at Spreads 0.1 to 1 (lane-rays-low-*). Over the sun's
/// cosine and the on-axis rays at the same angle the light depends on θ, `past` and Spread alone: at the border 0.94, 0.757,
/// 0.621 and 0.500 at 10, 21, 29 and 38 degrees past it at Spread 1, 0.418 and 0.246 at 21 and 38 at Spread 0.4, and far
/// from it 0.79, 0.58, 0.46 and 0.37 at either. The smaller the Spread the faster it fades right past the edge: 0.49, 0.33 and 0.22
/// at 10, 21 and 38 degrees at Spread 0.25 and 0.38, 0.28 and 0.21 at 0.1. Root mean square error over the whole of the 23 views
/// 1.6 of 255, the most beside the sun at Spread 0.25 and 10 degrees (4.1, where the rays fall steepest); with the sun past a
/// corner the far corners come out up to 5 bright. The nine views of automation/obj-light/rays-off with the sun 2 to 15
/// degrees past the edge stay within 0.01. Straight between the Spreads measured, and under 0.1 as at 0.1
/// (unmeasured). The fade by the nearest border point alone, fitted to those nine, reached nothing 52 degrees past.
const SUN_RAYS_EDGE_NEAR: [(f32, [f32; 2]); 5] = [(0.1, [4.4, 0.62]), (0.25, [9.6, 0.91]), (0.4, [15.3, 1.25]), (0.7, [26.1, 1.27]), (1.0, [37.7, 2.02])];
const SUN_RAYS_EDGE_FAR: [f32; 2] = [24.6, 1.45];
const SUN_RAYS_EDGE_REACH: f32 = 33.0;
const SUN_RAYS_EDGE_MIDDLE: f32 = 0.25;

/// [`SUN_RAYS_EDGE_NEAR`] at a Spread, straight between its rows.
fn sun_rays_edge_near(spread: f32) -> [f32; 2] {
	let after = SUN_RAYS_EDGE_NEAR.iter().position(|&(at, _)| at > spread).unwrap_or(SUN_RAYS_EDGE_NEAR.len() - 1).max(1);
	let ((s0, v0), (s1, v1)) = (SUN_RAYS_EDGE_NEAR[after - 1], SUN_RAYS_EDGE_NEAR[after]);
	let t = ((spread - s0) / (s1 - s0)).clamp(0.0, 1.0);
	std::array::from_fn(|index| v0[index] + (v1[index] - v0[index]) * t)
}

/// What covers the path from a pixel to the sun shades its rays by a weight along the path (f 0 at the pixel, 1 at the sun)
/// that rises from 0 to 1 across SUN_RAYS_COVER_SOFT either side of SUN_RAYS_COVER_FROM (a smoothstep), both by Spread
/// (straight between, held past either end): the rays are the weighted share of the path left open. Recorded with our own
/// automation tool (studio-automation): a ceiling with a hole round the sun at 9 o'clock (the recorded audit-sunrayseffect-*
/// cases: Spread 1 at Intensity 0.05, 0.25 and 0.5, Spread 0.1 at 0.25) reads the rays over it 1.14 to 1.23 times r-object's
/// earlier ones at Spread 1 (weights (f / 0.33)^1.72 below 0.33, 1 beyond) and 1.27 to 1.34 at Spread 0.1, at every distance
/// from the hole: the part of the path near the pixel counts for little. A 3 x 3 plate over the sun (lane-sunrays-slab-spread-
/// 1, -0-1) shows the rays coming back smoothly from its edge, which a hard cut there drew 7 (Spread 1) and 33 (Spread 0.1) of
/// 255 dark 40 to 80 pixels out and the old weights 2.5 and 8 bright. With these widths the cases' points within
/// 2 of 255: 0 -> 22 of 24 (two at Spread 0.1 2.3 and 3.1 bright); the plate within 2.5 at every distance from it; a ceiling at Spread 0.5, held out
/// (lane-sunrays-ceiling-spread-0-5), 4 of its 6 points within 2 and the others 2.0 and 2.5 off.
const SUN_RAYS_COVER_FROM: [(f32, f32); 2] = [(0.1, 0.385), (1.0, 0.32)];
const SUN_RAYS_COVER_SOFT: [(f32, f32); 2] = [(0.1, 0.4), (1.0, 0.3)];

/// [`SUN_RAYS_COVER_FROM`] and [`SUN_RAYS_COVER_SOFT`] at a Spread.
fn sun_rays_cover(spread: f32) -> [f32; 2] {
	let at = |[(s0, v0), (s1, v1)]: [(f32, f32); 2]| v0 + (v1 - v0) * ((spread - s0) / (s1 - s0)).clamp(0.0, 1.0);
	[at(SUN_RAYS_COVER_FROM), at(SUN_RAYS_COVER_SOFT)]
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct PostUniform {
	blur: [f32; 4],
	focus: [f32; 4],
	lens: [f32; 4],
	texels: [f32; 4],
}

/// shaders/sun_rays.wgsl's uniform: `sun.w` the sun's angle from the view's axis (radians), `color.w`
/// the view's aspect, `screen.z` the cosine of `sun.w`, `screen.w` SUN_RAYS_TOWARD, `path.xy` SUN_RAYS_COVER_FROM and SUN_RAYS_COVER_SOFT at its
/// Spread, `path.zw` SUN_RAYS_EDGE_REACH and SUN_RAYS_EDGE_MIDDLE, `edge` SUN_RAYS_EDGE_NEAR at its Spread and SUN_RAYS_EDGE_FAR.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SunRaysUniform {
	rays: [[f32; 4]; 4],
	sun: [f32; 4],
	screen: [f32; 4],
	color: [f32; 4],
	angles: [[f32; 4]; 6],
	profile: [[f32; 4]; 6],
	path: [f32; 4],
	edge: [f32; 4],
}

/// The post effects' passes ([`PostPipelines::pipeline`]).
#[derive(Clone, Copy, Debug)]
enum Pass {
	Down,
	Blur,
	Radiance,
	Dof,
	/// A premultiplied layer (the level binding) over the source
	Over,
	/// BlurEffect: the blurred level mixed with the scene
	BlurOut,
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
	pipelines: [std::sync::OnceLock<wgpu::RenderPipeline>; 8],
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
			let rays = matches!(pass, Pass::SunRays);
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
				Pass::Dof => "fs_post_dof",
				Pass::Over => "fs_post_over",
				Pass::BlurOut => "fs_post_blur_out",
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

/// The open-sky profile at `spread`, between the measured Spreads.
fn sun_rays_profile(spread: f32) -> [f32; 22] {
	let mut profile = SUN_RAYS_PROFILE[SUN_RAYS_PROFILE.len() - 1].1;
	for pair in SUN_RAYS_PROFILE.windows(2) {
		let ((s0, p0), (s1, p1)) = (pair[0], pair[1]);
		if spread <= s1 {
			let t = ((spread - s0) / (s1 - s0)).clamp(0.0, 1.0);
			profile = std::array::from_fn(|index| p0[index] + (p1[index] - p0[index]) * t);
			break;
		}
	}
	profile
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

/// SunRaysEffect's uniform for a view, None when it adds nothing (the sun down or behind the camera).
/// `view_proj` is the camera's, `rays` its [`crate::render::camera::Camera::ray_unprojection`],
/// `aspect` width / height.
pub fn sun_rays_uniform((intensity, spread): (f32, f32), sun: glam::Vec3, view_proj: glam::Mat4, rays: glam::Mat4, aspect: f32) -> Option<SunRaysUniform> {
	let color = sun_rays_color(sun.y.clamp(-1.0, 1.0).asin().to_degrees()) * intensity;
	let clip = view_proj * sun.extend(0.0);
	if color.max_element() <= 0.0 || clip.w <= 1e-6 {
		return None;
	}
	let ndc = glam::Vec2::new(clip.x, clip.y) / clip.w;
	// clip.w is the sun's share along the view's axis: the cosine of its angle from it
	let cos_alpha = clip.w.min(1.0);
	let profile = sun_rays_profile(spread);
	let [cover_from, cover_soft] = sun_rays_cover(spread);
	let ([near, near_power], [far, far_power]) = (sun_rays_edge_near(spread), SUN_RAYS_EDGE_FAR);
	// 22 values in 6 vec4s, the last two repeating the last
	let rows = |values: &[f32; 22]| std::array::from_fn(|row| std::array::from_fn(|column| values[(row * 4 + column).min(21)]));
	Some(SunRaysUniform {
		rays: rays.to_cols_array_2d(),
		sun: sun.extend(cos_alpha.acos()).to_array(),
		screen: [ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, cos_alpha, SUN_RAYS_TOWARD],
		color: color.extend(aspect).to_array(),
		angles: rows(&SUN_RAYS_ANGLES),
		profile: rows(&profile),
		path: [cover_from, cover_soft, SUN_RAYS_EDGE_REACH, SUN_RAYS_EDGE_MIDDLE],
		edge: [near, near_power, far, far_power],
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

/// The far blur's width at a view depth as a share of the largest, as post.wgsl's dof_blurs has it for the
/// opaque scene (focus: FocusDistance, InFocusRadius, FarIntensity, NearIntensity).
pub fn far_blur_share(focus: [f32; 4], depth: f32) -> f32 {
	let behind = ((depth - (focus[0] + focus[1])) / depth.max(1e-3)).clamp(0.0, 1.0);
	let middle = DOF_MID_SIGMA / DOF_SIGMA;
	let width = if behind < DOF_BEND { middle * behind / DOF_BEND } else { middle + (1.0 - middle) * (behind - DOF_BEND) / (DOF_WIDEST - DOF_BEND) };
	let intensity = (2.0 * focus[2]).min(1.0);
	(width * intensity).min(1.0)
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

	/// The field alone: the scene target `color` (premultiplied √x, `size` render pixels) blurred by its
	/// `depth`, into a new target of the same kind; returns its index.
	#[allow(clippy::too_many_arguments)]
	fn field(&mut self, lease: &Lease, color: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), focus: [f32; 4], near_plane: f32, filler: &wgpu::TextureView) -> usize {
		let scale = dof_scale(size.1);
		let factor = (size.1 / REFERENCE_HEIGHT as u32).clamp(1, 8);
		let working = (size.0.div_ceil(factor), size.1.div_ceil(factor));
		let lens = [near_plane, DOF_SIGMA * scale, DOF_MID_SIGMA * scale, DOF_SIGMA * scale];
		// the layers: each pixel's membership of the middle, widest and near layer with its radiance (the
		// middle and near ones' plain, the widest's times the membership)
		let layer = |which: f32| PostUniform { blur: [0.0, 0.0, 0.0, which], focus, lens, texels: [0.0, 0.0, factor as f32, 0.0] };
		let mut layers = Vec::new();
		for (which, label) in [(0.0, "dof middle"), (1.0, "dof widest"), (2.0, "dof near")] {
			let target = self.target(lease, label, working, HDR_FORMAT);
			self.pass(lease, self.pipelines.pipeline(Pass::Radiance), color, layer(which), filler, filler, depth, target);
			layers.push(self.views[target].clone());
		}
		let (mid, mid_texels) = self.gaussian(lease, &layers[0], working, DOF_MID_SIGMA * scale / factor as f32, None, filler, depth, "dof level");
		let (wide, wide_texels) = self.gaussian(lease, &layers[1], working, DOF_SIGMA * scale / factor as f32, None, filler, depth, "dof level");
		// the near layer's own width, by NearIntensity (its membership only fades it in)
		let near_sigma = DOF_NEAR_SIGMA * (2.0 * focus[3]).min(1.0);
		let (near, near_texels) = self.gaussian(lease, &layers[2], working, near_sigma * scale / factor as f32, None, filler, depth, "dof level");
		let output = self.target(lease, "dof", size, HDR_FORMAT);
		let uniform = PostUniform { focus, lens, texels: [mid_texels * factor as f32, wide_texels * factor as f32, 0.0, near_texels * factor as f32], ..Default::default() };
		let (mid, wide, near) = (self.views[mid].clone(), self.views[wide].clone(), self.views[near].clone());
		self.pass_near(lease, self.pipelines.pipeline(Pass::Dof), color, uniform, [&mid, &wide, &near], depth, output);
		output
	}

	/// DepthOfFieldEffect on `color` (the scene's premultiplied √x, opaque) by the opaque scene's
	/// `depth`, into a new target of the same kind; `late` (what blends: layers of the same kind over
	/// transparent black, each with its far blur as a share of the largest, farthest first) is blurred
	/// by that share and laid over the field's far image in turn, the field's near blur taken after over
	/// all of it; returns its index.
	#[allow(clippy::too_many_arguments)]
	pub fn depth_of_field(&mut self, lease: &Lease, color: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), focus: [f32; 4], near_plane: f32, filler: &wgpu::TextureView, late: &[(f32, &wgpu::TextureView)]) -> usize {
		if late.is_empty() {
			return self.field(lease, color, depth, size, focus, near_plane, filler);
		}
		let scale = dof_scale(size.1);
		let mut current = self.field(lease, color, depth, size, [focus[0], focus[1], focus[2], 0.0], near_plane, filler);
		for (share, layer) in late {
			let (level, texels) = if *share > 0.0 {
				let (index, texels) = self.gaussian(lease, layer, size, share * DOF_SIGMA * scale, None, filler, depth, "late level");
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
			current = self.field(lease, &combined, depth, size, [focus[0], focus[1], 0.0, focus[3]], near_plane, filler);
		}
		current
	}

	/// SunRaysEffect: what the rays add to the scene's radiance, at a quarter of the view's `size`
	/// (`depth`: the opaque parts', single-sampled); returns its index.
	pub fn sun_rays(&mut self, lease: &Lease, uniform: &SunRaysUniform, depth: &wgpu::TextureView, size: (u32, u32), filler: &wgpu::TextureView) -> usize {
		let target = self.target(lease, "sun rays", (size.0.div_ceil(4), size.1.div_ceil(4)), HDR_FORMAT);
		let buffer = lease.buffer("sun rays params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(uniform));
		let group = lease.device().create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("sun rays"),
			layout: &self.pipelines.layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(filler) },
				wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.pipelines.sampler) },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(filler) },
				wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(filler) },
				wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(depth) },
				wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(filler) },
			],
		});
		self.passes.push((group, self.pipelines.pipeline(Pass::SunRays), target));
		target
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
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, NumberSequence, NumberSequenceKeypoint, Variant};

	use super::super::camera::CameraSpec;
	use super::super::{Renderer, ViewRequest};
	use crate::scene::build::{ModelBuilder, PartSpec};
	use crate::scene::environment::PostEffect;

	#[test]
	fn far_blur_share_follows_the_field() {
		let cutscene = [85.0, 30.0, 0.79, 0.0];
		assert_eq!(super::far_blur_share(cutscene, 100.0), 0.0, "in focus");
		assert!(super::far_blur_share(cutscene, 160.0) < 0.25, "just past the field's far edge");
		let default = [0.05, 10.0, 0.75, 0.75];
		assert_eq!(super::far_blur_share(default, 1e6), 1.0, "the largest");
		// post.wgsl has the same figures
		let source = include_str!("../../shaders/post.wgsl");
		for (name, value) in [("DOF_BEND", super::DOF_BEND), ("DOF_WIDEST", super::DOF_WIDEST)] {
			assert!(source.contains(&format!("const {name}: f32 = {value:?};")), "post.wgsl's {name} differs");
		}
		assert!(super::far_blur_share(default, 50.0) > super::far_blur_share(default, 20.0));
	}

	/// A white Beam 60 studs out before a black backdrop 600 out: Roblox's default field blurs it by its own
	/// depth, a near-only field leaves it sharp (the backdrop behind it is far) (post-depth-blended).
	#[test]
	fn what_blends_takes_the_far_blur_of_its_own_depth() {
		let state = std::env::temp_dir().join(format!("r-object-dof-blended-test-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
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
		// at the height the field was measured at, so its largest blur is 6.6 px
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
		let _ = std::fs::remove_dir_all(&state);
	}
}
