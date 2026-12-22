//! Screen-space ambient occlusion (experiments ao-distance, ao-gap, ao-scale, ao-corner, ao-fade, ao-depth, ao-dolly,
//! ao-size, ao-layers, ao-relief, ao-thin, ao-sees): the opaque parts' depths and face normals taken with 4 samples a
//! pixel and resolved to the farthest, halved, the occlusion of each half-resolution pixel by what its 16 disk samples
//! see in front of it, held a depth tolerance below the pixel's plane, eased past a quarter so that the deepest crease
//! keeps 0.32 of its light, and faded with the view depth, a blur among
//! neighbours near its view depth, then each pixel's of the four results round it by their distance and depth; the
//! forward pass multiplies the flat ambient and the sky's diffuse light by it. The passes are the open literature's, the
//! figures fitted to Studio's pictures (tools/analysis/ao_fit.py).

use bytemuck::{Pod, Zeroable};
use parking_lot::Mutex;
use wgpu::util::DeviceExt;

use super::camera::Camera;
use super::pipelines::{AO_FORMAT, AO_HALF_FORMAT, AO_NORMAL_FORMAT, AO_SURFACE_FORMAT, AO_SAMPLES, DEPTH_FORMAT, Key, Pipelines, Wanted};
use super::reuse::Lease;

/// The disk's radius in pixels of the render, whatever its size: the same in pixels at every distance and field of view
/// (ao-distance from 12.5 to 100 studs, ao-depth through 88 to 3.3 degrees, ao-relief's strips from 15 to 80 studs).
///
/// The disk grows a little with the picture and levels off: RADIUS in a picture RADIUS_HEIGHT pixels tall or less, and up to
/// RADIUS_GROWTH more in a taller one ([`disk_radius`]): the same flat-lit scenes recorded at 360, 720 and 1,080 rows (cut from
/// views 44 taller) want disks 1 / 1.09 / 1.11 times as wide. Taller pictures go by the same curve, 1.12 times at 1,664.
const RADIUS: f32 = 37.75;
const RADIUS_HEIGHT: f32 = 404.0;
const RADIUS_GROWTH: f32 = 4.72;
/// The AO runs at about this many pixels tall (an integer fraction of the render), whatever the
/// render's size: every pixel of the capture's view; the disk keeps its size in the render's pixels.
const WORKING_HEIGHT: f32 = 1116.0;
/// The same on the mobile path (render::mobile_fast_from_env): a quarter of the pixels of a 720p view, its contact
/// shading still soft (a Galaxy A30's 1280 x 720 turntable, SSIM 0.999 against the full path's)
pub const MOBILE_HEIGHT: f32 = 360.0;
/// A = max(0, 1 - STRENGTH mean(max(0, c - BIAS) near (1 - SLOPE d) + far)), near = 1 / (1 + (d / RANGE)^12),
/// far = TAIL u (1 - u / TAIL_DISK) (1 - (d / TAIL_RANGE)^4) max(0, c - 0.018) (1 - near): d how far a sample's point P is from
/// the pixel's C in studs, c the cosine of v = P - n t - C with the normal n, t the depth tolerance, u the sample's distance from the
/// pixel in the disk over the disk's radius. A sample with c <= 0 counts nothing and each bracket is at least 0.
///
/// Solved from recordings: in flat-lit scenes made of boxes every point's place is known, so the light a Roblox client leaves, over
/// the light drawn without the occlusion, is linear in what each sample counts, and the least-squares weights by d, c and r are
/// these curves. The samples lie evenly along the radius, not over the area; one under about 5 degrees over the surface counts
/// nothing (a crease's two sides see much of each other at low angles); an occluder counts almost in full to 2.5 studs, for 0.8 of
/// that at 3 and 0.1 at 4.
const STRENGTH: f32 = 2.242;
const BIAS: f32 = 0.087;
const RANGE: f32 = 3.394;
const SLOPE: f32 = 0.095;
/// What a sample past RANGE still counts. A Roblox client darkens a wall 10 studs behind a ball by ~4 % beside the ball's edge, 40
/// studs behind by under 1 %, 160 studs not at all (the scene board's silhouette-ball-d1 to d64, the same picture at four sizes,
/// gaps of 2.5 to 160 studs), and a wall 30 studs behind a thin bar by 1-3 %, the bar's own edge pixels with it (the edges group's
/// bars). It falls off from the occluder's edge (2.2-2.4 % to 7 pixels of a 0.3-stud bar at 45 degrees, 1.2 % at 10-15, under
/// 0.3 % past 15), so it fades to nothing at TAIL_DISK of the disk's radius. The factor u makes the samples, even along the radius,
/// count evenly over the disk's area here: on average this is the halo r-object had with samples spread over the area.
const TAIL: f32 = 0.3782;
const TAIL_DISK: f32 = 0.9086;
const TAIL_RANGE: f32 = 42.0;
/// The depth tolerance: a sample counts as t = TOLERANCE 50^(2 - POWER) depth^POWER studs lower than it is over the
/// pixel's plane (0.11 studs at 50 studs of view depth, 0.23 at 100, 1.1 at 400), so that a crease's occlusion goes with
/// distance and in narrow fields of view (the scene board's coplanar panels, one size in the picture from 6 to 600 studs).
const TOLERANCE: f32 = 4.39e-5;
const POWER: f32 = 1.091;
/// The fade with the view depth, 1 / (1 + e^((depth - FADE_DEPTH) / FADE_WIDTH)): a Roblox client keeps a crease's band out to
/// 400 studs (the scene board's coplanar-d400).
const FADE_DEPTH: f32 = 600.0;
const FADE_WIDTH: f32 = 4.1;
/// The half-resolution results are blurred with those whose view depth is within BLUR_TOLERANCE (depth / 50)^2 studs
/// (ao-relief, ao-thin). A pixel takes the four round it by their distance over OWN of its depth and the difference in
/// depth.
const BLUR_TOLERANCE: f32 = 6.0;
const OWN: f32 = 2e-3;
/// How far the last pass and the blur reach: a result round the pixel's, two more round that.
const GATHER: f32 = 3.0;
/// The tiles a clip's kept occlusion is compared and made again in (ao.wgsl `HISTORY_TILE`)
const HISTORY_TILE: u32 = 16;
/// Where the disk's and the blur's list of tiles starts in a kept occlusion's lists (ao.wgsl `DISK_LIST`, words)
const DISK_LIST: u64 = 64;

/// The disk's radius in a picture `height` pixels tall, from `radius`, its size up to RADIUS_HEIGHT.
fn disk_radius(radius: f32, height: u32) -> f32 {
	let below = (RADIUS_HEIGHT / height as f32).min(1.0);
	radius + RADIUS_GROWTH * (1.0 - below * below)
}

/// The model's parameters: `R_OBJECT_TUNE_AO="radius=37.75,strength=2.242,..."` (keys radius, strength, bias, range,
/// slope, tail, tail_range, depth, power, fade, fade_width, blur, samples) overrides them; tools/analysis/ao_fit.py fits through it.
#[derive(Clone, Copy)]
struct Tune {
	radius: f32,
	strength: f32,
	bias: f32,
	range: f32,
	slope: f32,
	tail: f32,
	tail_range: f32,
	tolerance: f32,
	power: f32,
	fade_depth: f32,
	fade_width: f32,
	blur: f32,
	/// the prepass's samples per pixel, AO_SAMPLES resolved to the farthest or 1, when tuned ([`multisampled`])
	samples: Option<f32>,
}

/// Whether the prepass takes AO_SAMPLES a pixel: unless on the mobile path (`mobile`), or as `R_OBJECT_TUNE_AO=samples=` says.
fn multisampled(mobile: bool) -> bool {
	tune().samples.map_or(!mobile, |samples| samples > 1.0)
}

/// About how many pixels tall the AO runs: [`WORKING_HEIGHT`], [`MOBILE_HEIGHT`] on the mobile path, or `R_OBJECT_AO_HEIGHT`.
fn working_height(mobile: bool) -> f32 {
	let default = if mobile { MOBILE_HEIGHT } else { WORKING_HEIGHT };
	std::env::var("R_OBJECT_AO_HEIGHT").ok().and_then(|value| value.parse::<f32>().ok()).unwrap_or(default)
}

fn tune() -> Tune {
	static TUNE: std::sync::OnceLock<Tune> = std::sync::OnceLock::new();
	*TUNE.get_or_init(|| {
		let mut tune = Tune {
			radius: RADIUS,
			strength: STRENGTH,
			bias: BIAS,
			range: RANGE,
			slope: SLOPE,
			tail: TAIL,
			tail_range: TAIL_RANGE,
			tolerance: TOLERANCE,
			power: POWER,
			fade_depth: FADE_DEPTH,
			fade_width: FADE_WIDTH,
			blur: BLUR_TOLERANCE,
			samples: None,
		};
		for pair in std::env::var("R_OBJECT_TUNE_AO").unwrap_or_default().split(',') {
			let Some((key, value)) = pair.split_once('=') else {
				continue;
			};
			let Ok(value) = value.trim().parse::<f32>() else {
				continue;
			};
			match key.trim() {
				"radius" => tune.radius = value,
				"strength" => tune.strength = value,
				"bias" => tune.bias = value,
				"range" => tune.range = value,
				"slope" => tune.slope = value,
				"tail" => tune.tail = value,
				"tail_range" => tune.tail_range = value,
				"depth" => tune.tolerance = value,
				"power" => tune.power = value,
				"fade" => tune.fade_depth = value,
				"fade_width" => tune.fade_width = value,
				"blur" => tune.blur = value,
				"samples" => tune.samples = Some(value),
				_ => {}
			}
		}
		tune
	})
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AoUniform {
	/// xyz the camera's forward, w its near plane
	forward: [f32; 4],
	/// xyz what a unit of ndc x adds to a ray one stud deep, w the disk's radius (half-resolution pixels)
	right: [f32; 4],
	/// xyz what a unit of ndc y adds, w the strength
	up: [f32; 4],
	/// x the depth tolerance's factor, y its power of the view depth, z the range, w the bias
	params: [f32; 4],
	/// x the blur's tolerance, y the difference in depth that counts as none, z the fade's depth, w its width
	extra: [f32; 4],
	/// x what a far sample counts (TAIL), y the square of its reach (studs²), z what a near one loses a stud (SLOPE), w where in the disk
	/// the far ones end, as 1 over the share of its radius (TAIL_DISK)
	tail: [f32; 4],
}

impl AoUniform {
	/// The parameters for a view of `camera` at `aspect` whose disk is `radius` half-resolution pixels wide.
	fn new(camera: &Camera, aspect: f32, radius: f32) -> Self {
		let tune = tune();
		let matrix = camera.world.matrix3;
		let tan = (camera.fov.to_radians() * 0.5).tan();
		let axis = |axis: glam::Vec3A, w: f32| [axis.x, axis.y, axis.z, w];
		Self {
			forward: axis(-matrix.z_axis, camera.near),
			right: axis(matrix.x_axis * (tan * aspect), radius),
			up: axis(matrix.y_axis * tan, tune.strength),
			params: [tune.tolerance * 50f32.powf(2.0 - tune.power), tune.power, tune.range, tune.bias],
			extra: [tune.blur, OWN, tune.fade_depth, tune.fade_width],
			tail: [tune.tail, tune.tail_range * tune.tail_range, tune.slope, 1.0 / TAIL_DISK],
		}
	}
}

/// A clip's occlusion kept from one frame to the next while its camera holds still (video.rs), so that
/// a frame makes again only what changed: the last kept frame's surface depths and normals, its final
/// occlusion and the AO's parameters it was made with (the camera's among them).
///
/// A pixel's occlusion is a function of those parameters, of the half-resolution results round it and
/// their depths, and they of the surface depths within the disk's reach (16 samples)
/// and their own normal: where none of those changed, the kept occlusion is this frame's. A
/// frame made with the same parameters compares its depths and normals with the kept ones bit for bit,
/// in tiles of 16 x 16 AO pixels (ao.wgsl `cs_ao_changed`), and runs the last pass on the tiles within the
/// disk's and the blur's reach of a changed one, the disk and the blur on those and the ones next to them, each listed on
/// the GPU (`cs_ao_tiles`) and drawn indirectly by the same shaders as the whole frame's, on tile quads:
/// the same arithmetic on the same values, the rest of the occlusion as the last frame left it. A still camera's clip whose unit moves
/// makes the disk and the blur again round the unit alone.
///
/// Held in memory while a clip runs: the kept depths (R32Float), normals (Rgba16Float) and occlusion
/// (R8), 13 bytes an AO pixel (48 MB at 2560 x 1440), the inputs only once a frame keeps them (the next
/// frame's camera is this one's). `R_OBJECT_AO_HISTORY=off` makes every frame whole.
#[derive(Default)]
pub struct AoHistory {
	kept: Mutex<Option<Kept>>,
}

/// What a clip keeps of its last frame's occlusion ([`AoHistory`]).
struct Kept {
	size: (u32, u32),
	/// Tiles across and down
	tiles: (u32, u32),
	/// The parameters the kept occlusion was made with, while the kept inputs are that frame's
	uniform: Option<[u8; std::mem::size_of::<AoUniform>()]>,
	/// That frame's surface depths and normals (made the first time a frame keeps them)
	inputs: Option<(wgpu::Texture, wgpu::Texture)>,
	occlusion: wgpu::Texture,
	/// A word a tile: whether its inputs changed
	changed: wgpu::Buffer,
	/// The indirect arguments, then the disk's and the blur's tiles, then (from `up_start`, a word) the last pass's
	lists: wgpu::Buffer,
	up_start: u32,
	/// ao.wgsl `History`: keeping the changed tiles' inputs, and every tile's
	params: wgpu::Buffer,
	params_all: wgpu::Buffer,
}

impl AoHistory {
	pub fn new() -> Self {
		Self::default()
	}

	/// Whether clips keep their occlusion between frames (`R_OBJECT_AO_HISTORY=off`: not).
	pub fn enabled() -> bool {
		static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
		*ENABLED.get_or_init(|| std::env::var("R_OBJECT_AO_HISTORY").map_or(true, |value| value != "off"))
	}
}

/// A frame's use of its clip's [`AoHistory`]: `keep` when the next frame's camera is this one's (its
/// inputs are worth keeping).
#[derive(Clone, Copy)]
pub struct HistoryUse<'a> {
	pub history: &'a AoHistory,
	pub keep: bool,
}

/// The textures of one view's occlusion.
pub struct AoTargets<'a> {
	surfaces: wgpu::TextureView,
	normals: wgpu::TextureView,
	/// The single-sampled prepass's depth (without `samples`)
	depth: Option<wgpu::TextureView>,
	/// The half-resolution depth (as a client's depth buffer holds it) and normals the disk reads, and its
	/// results
	half_depths: wgpu::TextureView,
	half_normals: wgpu::TextureView,
	settled: wgpu::TextureView,
	/// Those blurred
	blurred: wgpu::TextureView,
	/// The occlusion the forward pass reads (and squares).
	pub occlusion: wgpu::TextureView,
	/// The multisampled prepass (normals, depth), resolved into `surfaces` and `normals`
	samples: Option<(wgpu::TextureView, wgpu::TextureView)>,
	/// That depth's texture ([`AoTargets::depth`])
	samples_depth: Option<wgpu::Texture>,
	/// Every texture but the occlusion's: no pass after [`AoTargets::encode`] reads them
	textures: Vec<wgpu::Texture>,
	/// The disk's radius in half-resolution pixels, the view's aspect
	radius: f32,
	aspect: f32,
	/// The clip's kept occlusion, `occlusion` its texture
	history: Option<HistoryUse<'a>>,
	/// Sized and sampled for the mobile path ([`AoTargets::size`])
	mobile: bool,
}

/// The prepass's pipeline for the opaque parts of a side, into one sample per pixel or several.
fn prepass_key(multisampled: bool, double_sided: bool) -> Key {
	if multisampled { Key::AoPrepassSamples(double_sided) } else { Key::AoPrepass(double_sided) }
}

/// The same for the parts drawn by coverage.
fn prepass_coverage_key(multisampled: bool, double_sided: bool) -> Key {
	if multisampled { Key::AoPrepassCoverageSamples(double_sided) } else { Key::AoPrepassCoverage(double_sided) }
}

fn color(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
	wgpu::RenderPassColorAttachment {
		view,
		depth_slice: None,
		resolve_target: None,
		ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
	}
}

/// A target of the occlusion's, its texture kept in `textures`. Its uses are the main pass's of the
/// same kind (render::Renderer::render_view), so a view of the AO's size draws its scene into these
/// once the occlusion is encoded ([`AoTargets::release`]): the normals' 4 samples and depth's are the
/// main pass's colour and depth, the resolved normals its single-sampled colour (copy source too).
fn target(lease: &Lease, textures: &mut Vec<wgpu::Texture>, label: &str, width: u32, height: u32, format: wgpu::TextureFormat, samples: u32) -> wgpu::TextureView {
	let copy = if format == AO_NORMAL_FORMAT && samples == 1 { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() };
	let texture = lease.scratch(&wgpu::TextureDescriptor {
		label: Some(label),
		size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: samples,
		dimension: wgpu::TextureDimension::D2,
		format,
		usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | copy,
		view_formats: &[],
	});
	let view = texture.create_view(&Default::default());
	textures.push(texture);
	view
}

/// One full-screen triangle into `outputs`
fn fullscreen(encoder: &mut wgpu::CommandEncoder, profile: &super::profile::Profile, label: &str, pipeline: &wgpu::RenderPipeline, bind_group: &wgpu::BindGroup, outputs: &[Option<wgpu::RenderPassColorAttachment<'_>>]) {
	let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
		label: Some(label),
		color_attachments: outputs,
		depth_stencil_attachment: None,
		timestamp_writes: profile.pass(label),
		occlusion_query_set: None,
	});
	pass.set_pipeline(pipeline);
	pass.set_bind_group(0, bind_group, &[]);
	pass.draw(0..3, 0..1);
}

/// How far a pixel's occlusion reaches in AO pixels: a disk of `radius` half-resolution pixels and the 2 x 2 pixels
/// those stand for, then the results round the pixel.
fn reach(radius: f32) -> (f32, f32) {
	((radius + 1.0).ceil() * 2.0 + 2.0, (GATHER + 1.0) * 2.0)
}

/// Whether a clip drawn on an adapter of `kind` keeps its occlusion between frames ([`AoHistory`]): on one
/// that draws on a GPU. The passes that compare a frame's tiles and list them are compute passes, whose
/// compiling on an adapter that draws on the CPU (Windows' WARP, llvmpipe) takes longer than they save
/// there: its clips make each frame's whole, the same bytes.
pub fn keeps(kind: wgpu::DeviceType) -> bool {
	kind != wgpu::DeviceType::Cpu
}

/// Half a size, rounded down
fn half((width, height): (u32, u32)) -> (u32, u32) {
	((width / 2).max(1), (height / 2).max(1))
}

impl<'a> AoTargets<'a> {
	/// The prepass's size and samples for a view of `render_width` x `render_height`: a whole fraction
	/// of it, about [`WORKING_HEIGHT`] tall (or its own size when smaller); `mobile`: the mobile path's.
	pub fn size(render_width: u32, render_height: u32, mobile: bool) -> ((u32, u32), u32) {
		let working = working_height(mobile);
		let factor = (render_height as f32 / working).round().max(1.0);
		let width = (render_width as f32 / factor).ceil() as u32;
		let height = (render_height as f32 / factor).ceil() as u32;
		((width, height), if multisampled(mobile) { AO_SAMPLES } else { 1 })
	}

	/// `keeps`: whether the renderer's adapter keeps a clip's occlusion ([`keeps`]).
	/// `mobile`: the mobile path's size and samples ([`AoTargets::size`]).
	pub fn new(lease: &Lease, render_width: u32, render_height: u32, history: Option<HistoryUse<'a>>, keeps: bool, mobile: bool) -> Self {
		let factor = (render_height as f32 / working_height(mobile)).round().max(1.0);
		let ((width, height), prepass_samples) = Self::size(render_width, render_height, mobile);
		let tune = tune();
		let mut textures = Vec::new();
		let samples = (prepass_samples > 1).then(|| (target(lease, &mut textures, "ao normal samples", width, height, AO_NORMAL_FORMAT, AO_SAMPLES), target(lease, &mut textures, "ao depth samples", width, height, DEPTH_FORMAT, AO_SAMPLES)));
		let samples_depth = samples.as_ref().and_then(|_| textures.last().cloned());
		let surfaces = target(lease, &mut textures, "ao surface depths", width, height, AO_SURFACE_FORMAT, 1);
		let normals = target(lease, &mut textures, "ao normals", width, height, AO_NORMAL_FORMAT, 1);
		let depth = samples.is_none().then(|| target(lease, &mut textures, "ao depth", width, height, DEPTH_FORMAT, 1));
		let (half_width, half_height) = half((width, height));
		let half_depths = target(lease, &mut textures, "ao half depths", half_width, half_height, AO_HALF_FORMAT, 1);
		let half_normals = target(lease, &mut textures, "ao half normals", half_width, half_height, AO_NORMAL_FORMAT, 1);
		let settled = target(lease, &mut textures, "ao settled", half_width, half_height, AO_HALF_FORMAT, 1);
		let blurred = target(lease, &mut textures, "ao blurred", half_width, half_height, AO_HALF_FORMAT, 1);
		let radius = disk_radius(tune.radius, render_height) * 0.5 / factor;
		// read by the main pass: not released; a clip's kept one when it keeps its occlusion
		let history = history.filter(|_| keeps && AoHistory::enabled());
		let occlusion = match history {
			Some(HistoryUse { history, .. }) => history.occlusion(lease.device(), (width, height), radius),
			None => target(lease, &mut Vec::new(), "ao", width, height, AO_FORMAT, 1),
		};
		Self { surfaces, normals, depth, half_depths, half_normals, settled, blurred, occlusion, samples, samples_depth, textures, radius, aspect: render_width as f32 / render_height as f32, history, mobile }
	}

	/// The multisampled prepass's depth once [`AoTargets::encode`] drew it: each sample's frontmost
	/// of the opaque draws and of the coverage draws on all 4 samples, as `vs_main` places them. A
	/// main pass given this texture as its depth (a view of the AO's size and samples) loads it
	/// instead of clearing it: its own opaque and coverage draws reach each of those depths with the
	/// same clip calculation, so each sample still ends with the last fragment at its frontmost depth,
	/// and the fragments behind are rejected before they shade (notes/render.md "Ambient occlusion").
	pub fn depth(&self) -> Option<&wgpu::Texture> {
		self.samples_depth.as_ref()
	}

	/// Gives `lease` back every target but the occlusion, for the passes it records after
	/// [`AoTargets::encode`] (`Lease::release`).
	pub fn release(&self, lease: &Lease) {
		for texture in &self.textures {
			lease.release(texture);
		}
	}

	/// Whether the multisampled prepass is drawn at `size`, the view's: its first samples then lie where
	/// the view's single-sampled depth pass draws its pixels' middles ([`AoTargets::encode`]'s `first_samples`).
	pub fn samples_at(&self, size: (u32, u32)) -> bool {
		self.samples.is_some() && Self::size(size.0, size.1, self.mobile).0 == size
	}

	/// The prepass, its depth cleared (`load` false) or going on from the pass before it.
	fn begin_prepass<'e>(&self, encoder: &'e mut wgpu::CommandEncoder, frame_group: &wgpu::BindGroup, profile: &super::profile::Profile, load: bool) -> wgpu::RenderPass<'e> {
		// one sample per pixel: depths and normals; several: normals and depth, resolved after
		let (mut colors, depth) = match &self.samples {
			Some((normals, depth)) => (vec![Some(color(normals))], depth),
			None => (vec![Some(color(&self.surfaces)), Some(color(&self.normals))], self.depth.as_ref().expect("the single-sampled prepass's depth")),
		};
		if load {
			for attachment in colors.iter_mut().flatten() {
				attachment.ops.load = wgpu::LoadOp::Load;
			}
		}
		let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: Some("ao prepass"),
			color_attachments: &colors,
			depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
				view: depth,
				depth_ops: Some(wgpu::Operations {
					load: if load { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(0.0) },
					store: if self.samples.is_some() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
				}),
				stencil_ops: None,
			}),
			timestamp_writes: profile.pass("ao prepass"),
			occlusion_query_set: None,
		});
		pass.set_bind_group(0, frame_group, &[]);
		pass
	}

	/// The prepass of the opaque draws `(vertex buffer, index buffer, indices, instance, double-sided)`
	/// and of the draws by coverage (the same and their material) through `frame_group`, then the
	/// occlusion of the view from `camera`. With `first_samples` (on a view the multisampled prepass is
	/// drawn at, [`AoTargets::samples_at`]) each pixel's first sample of the opaque draws' depth goes
	/// into that single-sampled target before the draws by coverage join them: the depth the view's own
	/// pass of the same draws makes, its picture moved so that a pixel's middle lies where its first
	/// sample does (`render::first_sample`), the same clip positions rasterized at the same places, though
	/// the moved picture's rounding can set a rare pixel's depth a bit apart. That pass then draws only the
	/// parts this one does not (render::Renderer::render_view, "scene depth"; with R_OBJECT_SCENE_DEPTH_COPY=1).
	#[allow(clippy::too_many_arguments)]
	pub fn encode<'d>(
		&self,
		lease: &Lease,
		encoder: &mut wgpu::CommandEncoder,
		pipelines: &Pipelines,
		frame_group: &wgpu::BindGroup,
		camera: &Camera,
		draws: impl Iterator<Item = (&'d wgpu::Buffer, &'d wgpu::Buffer, std::ops::Range<u32>, u32, bool)> + Clone,
		coverage: impl Iterator<Item = (&'d wgpu::Buffer, &'d wgpu::Buffer, std::ops::Range<u32>, u32, bool, &'d wgpu::BindGroup)> + Clone,
		first_samples: Option<&wgpu::TextureView>,
		profile: &super::profile::Profile,
	) {
		let device = lease.device();
		let uniform = AoUniform::new(camera, self.aspect, self.radius);
		let buffer = lease.buffer("ao params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&uniform));
		let resolve_group = self.samples.as_ref().map(|(normals, depth)| {
			device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("ao resolve"),
				layout: &pipelines.ao_resolve_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 2, resource: buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(depth) },
					wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(normals) },
				],
			})
		});
		{
			let multisampled = self.samples.is_some();
			let draw_coverage = |pass: &mut wgpu::RenderPass<'_>| {
				for double_sided in [false, true] {
					let mut sided = coverage.clone().filter(|draw| draw.4 == double_sided).peekable();
					if sided.peek().is_none() {
						continue;
					}
					pass.set_pipeline(pipelines.get(prepass_coverage_key(multisampled, double_sided)));
					let mut runs = super::runs::Runs::new(1);
					for (vertices, indices, range, instance, _, material) in sided {
						runs.draw(pass, vertices, indices, range, instance, Some(material));
					}
					runs.finish(pass);
				}
			};
			let first_samples = first_samples.zip(resolve_group.as_ref());
			let mut pass = self.begin_prepass(encoder, frame_group, profile, false);
			for double_sided in [false, true] {
				// (a pipeline none of them draws with is not made: Pipelines::get)
				let mut sided = draws.clone().filter(|draw| draw.4 == double_sided).peekable();
				if sided.peek().is_none() {
					continue;
				}
				pass.set_pipeline(pipelines.get(prepass_key(multisampled, double_sided)));
				let mut runs = super::runs::Runs::new(1);
				for (vertices, indices, range, instance, _) in sided {
					runs.draw(&mut pass, vertices, indices, range, instance, None);
				}
				runs.finish(&mut pass);
			}
			if first_samples.is_none() {
				draw_coverage(&mut pass);
			}
			drop(pass);
			if let Some((target, group)) = first_samples {
				let mut copy = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("scene depth"),
					color_attachments: &[],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
						view: target,
						depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
						stencil_ops: None,
					}),
					timestamp_writes: profile.pass("scene depth"),
					occlusion_query_set: None,
				});
				copy.set_pipeline(pipelines.get(Key::AoFirstSample));
				copy.set_bind_group(0, group, &[]);
				copy.draw(0..3, 0..1);
				drop(copy);
				// the draws by coverage, when there are any, in a pass going on from the first
				if coverage.clone().next().is_some() {
					draw_coverage(&mut self.begin_prepass(encoder, frame_group, profile, true));
				}
			}
		}
		self.encode_after_prepass(device, encoder, pipelines, &buffer, uniform, resolve_group.as_ref(), profile);
	}

	/// GPU-driven indirect variant of [`AoTargets::encode`]: issues 2-4 `multi_draw_indexed_indirect_count`
	/// calls from the shared megabuffer (plus any rare fallback draws not in the megabuffer) and runs the
	/// exact same AO resolve/history/blur passes.
	#[allow(clippy::too_many_arguments)]
	pub fn encode_indirect<'d>(
		&self,
		lease: &Lease,
		encoder: &mut wgpu::CommandEncoder,
		pipelines: &Pipelines,
		frame_group: &wgpu::BindGroup,
		bindless_group: &wgpu::BindGroup,
		camera: &Camera,
		mega_vb: &wgpu::Buffer,
		mega_ib: &wgpu::Buffer,
		synced: &super::indirect::SyncedIndirect,
		fallback_opaque: impl Iterator<Item = (&'d wgpu::Buffer, &'d wgpu::Buffer, std::ops::Range<u32>, u32, bool)> + Clone,
		fallback_coverage: impl Iterator<Item = (&'d wgpu::Buffer, &'d wgpu::Buffer, std::ops::Range<u32>, u32, bool, &'d wgpu::BindGroup)> + Clone,
		first_samples: Option<&wgpu::TextureView>,
		profile: &super::profile::Profile,
	) {
		let device = lease.device();
		let uniform = AoUniform::new(camera, self.aspect, self.radius);
		let buffer = lease.buffer("ao params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&uniform));
		let resolve_group = self.samples.as_ref().map(|(normals, depth)| {
			device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("ao resolve"),
				layout: &pipelines.ao_resolve_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 2, resource: buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(depth) },
					wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(normals) },
				],
			})
		});
		{
			let multisampled = self.samples.is_some();
			let stride_bytes = synced.bucket_stride as u64 * super::indirect::INDIRECT_INDEXED_STRIDE;
			let draw_coverage = |pass: &mut wgpu::RenderPass<'_>| {
				if synced.side.has_coverage {
					pass.set_bind_group(1, bindless_group, &[]);
					pass.set_vertex_buffer(0, mega_vb.slice(..));
					pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
					for (double_sided, bucket) in [(false, super::indirect::BUCKET_COVERAGE_SINGLE), (true, super::indirect::BUCKET_COVERAGE_DOUBLE)] {
						if !synced.side.has_coverage_sided[double_sided as usize] {
							continue;
						}
						pass.set_pipeline(pipelines.ao_prepass_coverage_bindless(multisampled, double_sided));
						pass.multi_draw_indexed_indirect_count(
							&synced.indirect_args_buf,
							bucket as u64 * stride_bytes,
							&synced.draw_counts_buf,
							bucket as u64 * 4,
							synced.draw_count,
						);
					}
					for double_sided in [false, true] {
						let mut sided = fallback_coverage.clone().filter(|draw| draw.4 == double_sided).peekable();
						if sided.peek().is_none() {
							continue;
						}
						pass.set_pipeline(pipelines.get(prepass_coverage_key(multisampled, double_sided)));
						let mut runs = super::runs::Runs::new(1);
						for (vertices, indices, range, instance, _, material) in sided {
							runs.draw(pass, vertices, indices, range, instance, Some(material));
						}
						runs.finish(pass);
					}
				}
			};
			let first_samples = first_samples.zip(resolve_group.as_ref());
			let mut pass = self.begin_prepass(encoder, frame_group, profile, false);
			pass.set_vertex_buffer(0, mega_vb.slice(..));
			pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
			for (double_sided, bucket) in [(false, super::indirect::BUCKET_AO_SINGLE), (true, super::indirect::BUCKET_AO_DOUBLE)] {
				if !synced.side.has_ao[double_sided as usize] {
					continue;
				}
				pass.set_pipeline(pipelines.get(prepass_key(multisampled, double_sided)));
				pass.multi_draw_indexed_indirect_count(
					&synced.indirect_args_buf,
					bucket as u64 * stride_bytes,
					&synced.draw_counts_buf,
					bucket as u64 * 4,
					synced.draw_count,
				);
			}
			for double_sided in [false, true] {
				let mut sided = fallback_opaque.clone().filter(|draw| draw.4 == double_sided).peekable();
				if sided.peek().is_none() {
					continue;
				}
				pass.set_pipeline(pipelines.get(prepass_key(multisampled, double_sided)));
				let mut runs = super::runs::Runs::new(1);
				for (vertices, indices, range, instance, _) in sided {
					runs.draw(&mut pass, vertices, indices, range, instance, None);
				}
				runs.finish(&mut pass);
			}
			if first_samples.is_none() {
				draw_coverage(&mut pass);
			}
			drop(pass);
			if let Some((target, group)) = first_samples {
				let mut copy = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("scene depth"),
					color_attachments: &[],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
						view: target,
						depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
						stencil_ops: None,
					}),
					timestamp_writes: profile.pass("scene depth"),
					occlusion_query_set: None,
				});
				copy.set_pipeline(pipelines.get(Key::AoFirstSample));
				copy.set_bind_group(0, group, &[]);
				copy.draw(0..3, 0..1);
				drop(copy);
				if synced.side.has_coverage {
					draw_coverage(&mut self.begin_prepass(encoder, frame_group, profile, true));
				}
			}
		}
		self.encode_after_prepass(device, encoder, pipelines, &buffer, uniform, resolve_group.as_ref(), profile);
	}

	#[allow(clippy::too_many_arguments)]
	fn encode_after_prepass(
		&self,
		device: &wgpu::Device,
		encoder: &mut wgpu::CommandEncoder,
		pipelines: &Pipelines,
		buffer: &wgpu::Buffer,
		uniform: AoUniform,
		resolve_group: Option<&wgpu::BindGroup>,
		profile: &super::profile::Profile,
	) {
		if let Some(bind_group) = resolve_group {
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("ao resolve"),
				color_attachments: &[Some(color(&self.surfaces)), Some(color(&self.normals))],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("ao resolve"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipelines.get(Key::AoResolve));
			pass.set_bind_group(0, bind_group, &[]);
			pass.draw(0..3, 0..1);
		}
		if let Some(use_) = self.history {
			let mut kept = use_.history.kept.lock();
			let kept = kept.as_mut().expect("a kept occlusion (AoHistory::occlusion)");
			let bytes: [u8; std::mem::size_of::<AoUniform>()] = bytemuck::cast(uniform);
			if kept.uniform == Some(bytes) && kept.inputs.is_some() {
				self.encode_changed(device, encoder, pipelines, buffer, kept, use_.keep, profile);
				kept.uniform = use_.keep.then_some(bytes);
				return;
			}
			kept.uniform = None;
			if use_.keep {
				kept.uniform = Some(bytes);
				// after the whole frame's passes, which the inputs' copies do not change
				self.encode_whole(device, encoder, pipelines, buffer, profile);
				self.keep_inputs(device, encoder, pipelines, kept, true, profile);
				return;
			}
		}
		self.encode_whole(device, encoder, pipelines, buffer, profile);
	}

	/// What [`AoTargets::encode`] draws with, the opaque parts and those drawn by coverage being of these
	/// sides (single-sided, double-sided): for [`Pipelines::ensure`]. Not what a clip's kept occlusion
	/// draws with ([`AoHistory`]), whose passes are chosen as they are encoded.
	pub fn wanted(&self, wanted: &mut Wanted, opaque: [bool; 2], coverage: [bool; 2]) {
		let multisampled = self.samples.is_some();
		for (index, double_sided) in [false, true].into_iter().enumerate() {
			if opaque[index] {
				wanted.keys.push(prepass_key(multisampled, double_sided));
			}
			if coverage[index] {
				wanted.keys.push(prepass_coverage_key(multisampled, double_sided));
			}
		}
		if multisampled {
			wanted.keys.push(Key::AoResolve);
		}
		if self.history.is_none() {
			wanted.keys.extend([Key::AoHalf, Key::Ao, Key::AoBlur, Key::AoUp]);
		}
	}

	/// The bind group of the passes over the AO's textures: `normals` at the pass's resolution, `results` what
	/// it reads as binding 3, `half_depths` the half-resolution depth (a stand-in for the pass that makes it).
	#[allow(clippy::too_many_arguments)]
	fn group(&self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buffer: &wgpu::Buffer, normals: &wgpu::TextureView, results: &wgpu::TextureView, half_depths: &wgpu::TextureView, history: Option<&wgpu::Buffer>) -> wgpu::BindGroup {
		let mut entries = vec![
			texture(0, &self.surfaces),
			texture(1, normals),
			wgpu::BindGroupEntry { binding: 2, resource: buffer.as_entire_binding() },
			texture(3, results),
			texture(7, half_depths),
		];
		entries.extend(history.map(|params| wgpu::BindGroupEntry { binding: 12, resource: params.as_entire_binding() }));
		device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ao"), layout, entries: &entries })
	}

	/// The half-resolution depth and normals of every pixel.
	fn encode_half(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipelines: &Pipelines, buffer: &wgpu::Buffer, profile: &super::profile::Profile) {
		// it reads the surfaces and their normals alone: the occlusion stands in for what it makes
		let group = self.group(device, &pipelines.ao_layout, buffer, &self.normals, &self.occlusion, &self.occlusion, None);
		fullscreen(encoder, profile, "ao half", pipelines.get(Key::AoHalf), &group, &[Some(color(&self.half_depths)), Some(color(&self.half_normals))]);
	}

	/// The occlusion of every pixel.
	fn encode_whole(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipelines: &Pipelines, buffer: &wgpu::Buffer, profile: &super::profile::Profile) {
		self.encode_half(device, encoder, pipelines, buffer, profile);
		let group = |normals: &wgpu::TextureView, results: &wgpu::TextureView| self.group(device, &pipelines.ao_layout, buffer, normals, results, &self.half_depths, None);
		// the disk reads no results (it writes them): the occlusion stands in for binding 3
		fullscreen(encoder, profile, "ao disk", pipelines.get(Key::Ao), &group(&self.half_normals, &self.occlusion), &[white(&self.settled)]);
		fullscreen(encoder, profile, "ao blur", pipelines.get(Key::AoBlur), &group(&self.half_normals, &self.settled), &[white(&self.blurred)]);
		fullscreen(encoder, profile, "ao up", pipelines.get(Key::AoUp), &group(&self.half_normals, &self.blurred), &[white(&self.occlusion)]);
	}

	/// The kept occlusion made again where this frame's inputs changed ([`AoHistory`]); this frame's
	/// inputs kept for the next where they changed, when `keep`.
	#[allow(clippy::too_many_arguments)]
	fn encode_changed(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipelines: &Pipelines, buffer: &wgpu::Buffer, kept: &mut Kept, keep: bool, profile: &super::profile::Profile) {
		let history = pipelines.ao_history(device);
		let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
		let (kept_depths, kept_normals) = kept.inputs.as_ref().expect("kept inputs");
		let (kept_depths_view, kept_normals_view) = (view(kept_depths), view(kept_normals));
		{
			let changed = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("ao changed"),
				layout: &history.changed_layout,
				entries: &[
					texture(0, &self.surfaces),
					texture(1, &self.normals),
					texture(9, &kept_depths_view),
					texture(10, &kept_normals_view),
					wgpu::BindGroupEntry { binding: 11, resource: kept.changed.as_entire_binding() },
				],
			});
			let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ao changed"), timestamp_writes: profile.compute_pass("ao changed") });
			pass.set_pipeline(&history.changed);
			pass.set_bind_group(0, &changed, &[]);
			pass.dispatch_workgroups(kept.tiles.0, kept.tiles.1, 1);
		}
		if keep {
			self.keep_inputs(device, encoder, pipelines, kept, false, profile);
		}
		encoder.clear_buffer(&kept.lists, 0, Some(64));
		{
			let tiles = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("ao tiles"),
				layout: &history.tiles_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 12, resource: kept.params.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 15, resource: kept.changed.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 16, resource: kept.lists.as_entire_binding() },
				],
			});
			let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ao tiles"), timestamp_writes: profile.compute_pass("ao tiles") });
			pass.set_pipeline(&history.tiles);
			pass.set_bind_group(0, &tiles, &[]);
			pass.dispatch_workgroups((kept.tiles.0 * kept.tiles.1).div_ceil(64), 1, 1);
		}
		let count = (kept.tiles.0 * kept.tiles.1) as u64;
		self.encode_half(device, encoder, pipelines, buffer, profile);
		// the disk and the blur on their tiles (the rest of their targets is read by no tile made again), then
		// the last pass on its own into the kept occlusion, the rest of it as it was
		let keeping = || Some(wgpu::RenderPassColorAttachment { view: &self.occlusion, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } });
		let (near, up) = (DISK_LIST * 4, kept.up_start as u64 * 4);
		for (label, pipeline, results, attachment, list, arguments) in [
			("ao disk", &history.disk, &self.half_depths, white(&self.settled), near, 0),
			("ao blur", &history.blur, &self.settled, white(&self.blurred), near, 0),
			("ao up", &history.up, &self.blurred, keeping(), up, 16),
		] {
			let group = self.group(device, &history.tile_layout, buffer, &self.half_normals, results, &self.half_depths, Some(&kept.params));
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some(label),
				color_attachments: &[attachment],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass(label),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.set_vertex_buffer(0, kept.lists.slice(list..list + count * 4));
			pass.draw_indirect(&kept.lists, arguments);
		}
	}

	/// This frame's depths and normals kept for the next: every tile's (`all`) or the changed ones'.
	fn keep_inputs(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipelines: &Pipelines, kept: &mut Kept, all: bool, profile: &super::profile::Profile) {
		let history = pipelines.ao_history(device);
		let (width, height) = kept.size;
		let (depths, normals) = kept.inputs.get_or_insert_with(|| {
			let texture = |label: &str, format: wgpu::TextureFormat| {
				device.create_texture(&wgpu::TextureDescriptor {
					label: Some(label),
					size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
					mip_level_count: 1,
					sample_count: 1,
					dimension: wgpu::TextureDimension::D2,
					format,
					usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
					view_formats: &[],
				})
			};
			(texture("ao kept depths", AO_SURFACE_FORMAT), texture("ao kept normals", AO_NORMAL_FORMAT))
		});
		let (depths_view, normals_view) = (depths.create_view(&Default::default()), normals.create_view(&Default::default()));
		let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("ao keep"),
			layout: &history.keep_layout,
			entries: &[
				texture(0, &self.surfaces),
				texture(1, &self.normals),
				wgpu::BindGroupEntry { binding: 12, resource: if all { kept.params_all.as_entire_binding() } else { kept.params.as_entire_binding() } },
				texture(13, &depths_view),
				texture(14, &normals_view),
				wgpu::BindGroupEntry { binding: 15, resource: kept.changed.as_entire_binding() },
			],
		});
		let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ao keep"), timestamp_writes: profile.compute_pass("ao keep") });
		pass.set_pipeline(&history.keep);
		pass.set_bind_group(0, &group, &[]);
		pass.dispatch_workgroups(kept.tiles.0, kept.tiles.1, 1);
	}
}

impl AoHistory {
	/// The kept occlusion's texture for AO targets of `size` (made, or made again for another size),
	/// with the tiles' reaches for a disk of `radius` half-resolution pixels.
	fn occlusion(&self, device: &wgpu::Device, size: (u32, u32), radius: f32) -> wgpu::TextureView {
		let mut kept = self.kept.lock();
		if kept.as_ref().is_none_or(|kept| kept.size != size) {
			let (width, height) = size;
			let tiles = (width.div_ceil(HISTORY_TILE), height.div_ceil(HISTORY_TILE));
			let count = tiles.0 * tiles.1;
			// a pixel's occlusion reads the depths within the disk's reach and the results' (reach); a tile k
			// tiles off another is at least (k - 1) 16 + 1 pixels off it
			let (disk, gather) = reach(radius.max(0.0));
			let reach = disk as u32 + gather as u32;
			let up_reach = (reach - 1) / HISTORY_TILE + 1;
			// the disk's and the blur's tiles: those the last pass and the blur read round its own (their
			// reach under a tile)
			let disk_reach = up_reach + 1;
			let up_start = DISK_LIST as u32 + count;
			let params = |all: u32| {
				let (half_width, half_height) = half(size);
				let words: [u32; 12] = [all, tiles.0, disk_reach, up_reach, (width as f32).to_bits(), (height as f32).to_bits(), (half_width as f32).to_bits(), (half_height as f32).to_bits(), up_start, count, 0, 0];
				device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ao history"), contents: bytemuck::cast_slice(&words), usage: wgpu::BufferUsages::UNIFORM })
			};
			let occlusion = device.create_texture(&wgpu::TextureDescriptor {
				label: Some("ao kept"),
				size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: AO_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			});
			let buffer = |label: &str, words: u32, usage: wgpu::BufferUsages| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: words as u64 * 4, usage, mapped_at_creation: false });
			*kept = Some(Kept {
				size,
				tiles,
				uniform: None,
				inputs: None,
				occlusion,
				changed: buffer("ao changed tiles", count, wgpu::BufferUsages::STORAGE),
				lists: buffer("ao tile lists", up_start + count, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST),
				up_start,
				params: params(0),
				params_all: params(1),
			});
		}
		kept.as_ref().map(|kept| kept.occlusion.create_view(&Default::default())).expect("made above")
	}
}

/// A texture's entry in a bind group.
fn texture(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
	wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

/// A colour attachment cleared to white.
fn white(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
	Some(wgpu::RenderPassColorAttachment {
		view,
		depth_slice: None,
		resolve_target: None,
		ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store },
	})
}

#[cfg(test)]
mod tests {
	use crate::render::fixture_state::FixtureState;
	use glam::{Affine3A, Vec3};

	use super::super::camera::CameraSpec;
	use super::super::{Renderer, ViewRequest};

	/// An open floor under flat ambient alone has nothing to occlude it. Move the floor and camera
	/// together, keeping the view oblique so the perspective interpolation varies across the floor.
	#[test]
	fn an_open_floor_does_not_occlude_itself_far_from_the_origin() {
		let state = FixtureState::new("ao-open-floor");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let level = |offset: Vec3| {
			let mut model = crate::scene::build::ModelBuilder::new("OpenFloor");
			model.part(&crate::scene::build::PartSpec {
				name: "Floor".into(),
				cframe: Affine3A::from_translation(offset - Vec3::Y * 0.5),
				size: Vec3::new(64.0, 1.0, 64.0),
				color: [200, 200, 200],
				smooth: true,
				..Default::default()
			});
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment = crate::scene::Environment { brightness: 0.0, ambient: Vec3::splat(0.5), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
			let camera = CameraSpec::LookAt { eye: (offset + Vec3::new(6.0, 4.0, 8.0)).to_array(), target: (offset + Vec3::Y * 1.25).to_array(), fov: 55.0 };
			let request = ViewRequest { width: 640, height: 400, camera, bloom: false, ..Default::default() };
			let (images, _) = renderer.render(&scene, &[request]).unwrap();
			// A strip well inside the floor, clear of the horizon and the screen edges.
			let rows = images[0].rgba.chunks_exact(640 * 4).skip(260).take(100);
			let sum: u32 = rows.flat_map(|row| row[40 * 4..600 * 4].chunks_exact(4)).map(|pixel| u32::from(pixel[0])).sum();
			sum as f32 / (560 * 100) as f32
		};
		let open = level(Vec3::ZERO);
		assert!(open > 80.0 && open < 240.0, "open floor level {open}");
		for offset in [Vec3::Y * 100_000.0, Vec3::Y * 1_000_000.0, Vec3::new(100_000.0, 0.0, -100_000.0)] {
			let far = level(offset);
			assert!((far - open).abs() < 1.0, "open floor at {offset:?}: {far} against {open}");
		}
	}

	/// A clip's kept occlusion is its frames drawn whole, as those of an adapter that keeps none.
	#[test]
	fn a_clip_s_kept_occlusion_is_its_frames_drawn_whole() {
		use std::sync::atomic::Ordering;
		assert!(!super::keeps(wgpu::DeviceType::Cpu) && super::keeps(wgpu::DeviceType::DiscreteGpu) && super::keeps(wgpu::DeviceType::IntegratedGpu));
		let state = FixtureState::new("ao-history");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		// kept, whatever the adapter the tests draw on (a runner's draws on the CPU)
		renderer.ao_keeps.store(true, Ordering::Relaxed);
		// a floor and a wall, and a block moving along the crease between them, from a still camera
		let scene_at = |x: f32| {
			let mut model = crate::scene::build::ModelBuilder::new("Crease");
			let part = |name: &str, at: Vec3, size: Vec3| crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, smooth: true, ..Default::default() };
			model.part(&part("Floor", Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0)));
			model.part(&part("Wall", Vec3::new(0.0, 5.0, 4.5), Vec3::new(40.0, 10.0, 1.0)));
			model.part(&part("Block", Vec3::new(x, 1.0, 2.0), Vec3::new(2.0, 2.0, 2.0)));
			crate::scene::extract::extract(&model.into_document())
		};
		let request = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [0.0, 6.0, -14.0], target: [0.0, 1.0, 2.0], fov: 70.0 }, ..Default::default() };
		let history = crate::render::ClipKept::new();
		let frame = |x: f32, kept: Option<&crate::render::ClipKept>| {
			let scene = scene_at(x);
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, kept.map(|history| (history, true))).unwrap();
			views.pop().unwrap().finish(&mut stats).unwrap().rgba
		};
		let mut last = None;
		for x in [-6.0, -6.0, -3.5, 0.0, 0.0, 4.0] {
			let kept = frame(x, Some(&history));
			assert!(kept == frame(x, None), "the kept occlusion's frame at {x} is the one drawn whole");
			if let Some(last) = last.replace(kept.clone())
				&& x != -6.0
				&& x != 0.0
			{
				assert!(last != kept, "the block moved");
			}
		}
		assert!(history.ao.kept.lock().as_ref().is_some_and(|kept| kept.uniform.is_some() && kept.inputs.is_some()), "frames were made from the kept occlusion");
		// the same frame, whole or as a clip's (which then keeps nothing)
		renderer.ao_keeps.store(false, Ordering::Relaxed);
		let unkept = crate::render::ClipKept::new();
		assert!(Some(frame(4.0, Some(&unkept))) == last, "a clip's frame without keeping is the kept one's");
		assert!(unkept.ao.kept.lock().is_none(), "an occlusion was kept");
		drop(renderer);
	}

	/// A wall far behind a part still darkens beside the part's edge, less the farther it is, and not at all 160 studs
	/// behind (TAIL: the scene board's silhouette-ball-d4, -d16 and -d64 read 0.957, 0.994 and 1.000 of the open wall there
	/// in a Roblox client): a black block before a white wall under the flat ambient alone, the wall 1 to 3 pixels off the
	/// block's edge against the open wall.
	#[test]
	fn a_wall_far_behind_a_part_darkens_beside_its_edge_less_with_the_gap() {
		let state = FixtureState::new("ao-tail");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let (width, height) = (320u32, 200u32);
		// the block 4 studs across, 10 studs from the camera, filling the same pixels whatever the gap
		let darkening = |gap: f32| {
			let mut model = crate::scene::build::ModelBuilder::new("Tail");
			let part = |name: &str, at: Vec3, size: Vec3, color: [u8; 3]| crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color, cast_shadow: false, ..Default::default() };
			model.part(&part("Block", Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 4.0, 1.0), [0, 0, 0]));
			model.part(&part("Wall", Vec3::new(0.0, 0.0, -0.5 - gap - 0.5), Vec3::new(4000.0, 4000.0, 1.0), [255, 255, 255]));
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment = crate::scene::Environment { brightness: 0.0, ambient: Vec3::splat(0.5), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
			let request = ViewRequest { width, height, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.5], target: [0.0, 0.0, 0.0], fov: 40.0 }, bloom: false, ..Default::default() };
			let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
			let rgba = &images[0].rgba;
			let at = |x: u32, y: u32| rgba[((y * width + x) * 4) as usize] as f32;
			// the block's right edge along the middle row, then the wall 1-3 pixels past it and 60 past it
			let row = height / 2;
			let edge = (width / 2..width).find(|&x| at(x, row) > 40.0).expect("the wall right of the block");
			let beside = (edge + 1..edge + 4).map(|x| at(x, row)).sum::<f32>() / 3.0;
			at(edge + 60, row) - beside
		};
		let (near, far, beyond) = (darkening(10.0), darkening(40.0), darkening(160.0));
		assert!(near > 2.0, "a wall 10 studs behind darkens beside the block ({near} of 255)");
		assert!(far < near, "less 40 studs behind ({far} against {near})");
		assert!(beyond.abs() < 0.5, "none 160 studs behind ({beyond})");
		drop(renderer);
	}

	/// The deepest crease keeps some of its ambient light (ao.wgsl `KNEE`): the darkest pixel at the bottom of a slot 3 studs
	/// wide and 6 deep, in white under the flat ambient alone, against the open face beside it.
	#[test]
	fn the_deepest_crease_keeps_some_of_its_light() {
		let state = FixtureState::new("ao-knee");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let (width, height) = (320u32, 200u32);
		let mut model = crate::scene::build::ModelBuilder::new("Slot");
		let part = |name: &str, at: Vec3, size: Vec3| crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color: [255, 255, 255], cast_shadow: false, ..Default::default() };
		model.part(&part("Left", Vec3::new(-11.5, 0.0, -3.0), Vec3::new(20.0, 40.0, 6.0)));
		model.part(&part("Right", Vec3::new(11.5, 0.0, -3.0), Vec3::new(20.0, 40.0, 6.0)));
		model.part(&part("Bottom", Vec3::new(0.0, 0.0, -6.5), Vec3::new(43.0, 40.0, 1.0)));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment = crate::scene::Environment { brightness: 0.0, ambient: Vec3::splat(0.5), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
		let request = ViewRequest { width, height, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0, 0.0, 0.0], fov: 40.0 }, bloom: false, ..Default::default() };
		let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let at = |x: u32| images[0].rgba[((height / 2 * width + x) * 4) as usize] as f32;
		let (open, darkest) = (at(20), (width / 2 - 40..width / 2 + 40).map(at).fold(255.0, f32::min));
		assert!(darkest < 0.9 * open, "the slot darkens ({darkest} against {open})");
		assert!(darkest > 0.52 * open, "and keeps at least 0.32 of its light ({darkest} against {open})");
		drop(renderer);
	}

	/// The same plane, z = x/2, in local or world offsets with the same view. Inspect the prepass itself:
	/// a singular model has no inverse for lighting, but still has a well-defined face.
	#[test]
	fn ao_face_normals_survive_large_offsets_and_a_flattened_axis() {
		use crate::render::{GpuTexture, InstanceData, MaterialKey, TEX_COLOR, TextureUse, geometry::Vertex, half, profile::Profile};
		use bytemuck::Zeroable;
		use glam::{Mat4, Vec4};
		use wgpu::BufferUsages;

		let state = FixtureState::new("ao-face");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu.clone(), assets).expect("a renderer");
		let lease = renderer.reuse.lease(&gpu);
		// Prepare one ordinary part for the frame and material bindings. Supply the vertices
		// and its instance directly, so no asset fitting or culling can re-centre the plane.
		let mut model = crate::scene::build::ModelBuilder::new("Plane");
		model.part(&crate::scene::build::PartSpec { size: Vec3::ONE, smooth: true, ..Default::default() });
		let scene = crate::scene::extract::extract(&model.into_document());
		let camera_at = |world: Vec3| CameraSpec::LookAt { eye: (world + Vec3::Z * 8.0).to_array(), target: world.to_array(), fov: 55.0 };
		let view = ViewRequest { width: 320, height: 200, camera: camera_at(Vec3::ZERO), ..Default::default() };
		let prepared = renderer.prepare(&scene, &mut Default::default(), &lease, None, std::slice::from_ref(&view), false, None).unwrap();
		let material = renderer.material_group(&prepared.draws[0].material);
		// Our coverage_samples rounds 223/255 to three samples and 224/255 to four.
		let image = r_object_image::Image::from_rgba8(2, 1, vec![255, 255, 255, 223, 255, 255, 255, 224]);
		let texture = GpuTexture::upload(&gpu, "coverage", &image, TextureUse::Color).unwrap();
		let key = MaterialKey { color: Some("ao-mask".into()), clamped: true, ..Default::default() };
		let mask = renderer.material_group(&renderer.bind_material(&key, &mut Vec::new(), None, Some(texture.into())));
		let equal = std::cell::LazyCell::new(|| renderer.pipelines.ao_depth_check());
		let indices = lease.buffer("plane indices", BufferUsages::INDEX, bytemuck::cast_slice(&[0u32, 1, 2, 0, 2, 3]));
		let read = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 512, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
		let expected = Vec3::new(-0.5, 0.0, 1.0).normalize();

		for (offset, flat, world) in [
			(0.0, false, Vec3::ZERO),
			(1_000_000.0, false, Vec3::ZERO),
			(0.0, true, Vec3::ZERO),
			(0.0, false, Vec3::Z * 1_000_000.0),
			(0.0, false, Vec3::new(100_000.0, -100_000.0, 0.0)),
		] {
			let camera = camera_at(world).place(None, view.width, view.height);
			let frame = renderer.frame_uniform(Some(&camera), view.width, view.height, 0);
			let uniform = lease.buffer("frame", BufferUsages::UNIFORM, bytemuck::bytes_of(&frame));
			let group = renderer.frame_bind_group(&prepared, &uniform, &renderer.no_light_bindings(&prepared), renderer.plain_frame_views());
			let vertices = [(-12.0, -12.0), (12.0, -12.0), (12.0, 12.0), (-12.0, 12.0)].map(|(x, y)| Vertex {
				position: [x, y, if flat { 0.0 } else { offset + 0.5 * x }],
				uv: [0.5 + x, 0.5],
				normal: Vec3::Z.to_array(),
				tangent: Vec4::X.to_array(),
				..Default::default()
			});
			let buffer = lease.buffer("plane vertices", BufferUsages::VERTEX, bytemuck::cast_slice(&vertices));
			let mut transform = Mat4::from_translation(world - offset * Vec3::Z);
			if flat {
				transform.z_axis = Vec4::ZERO;
				transform.x_axis.z = 0.5;
			}
			// Identity deliberately leaves the flat case's local normal facing +Z.
			let mut instance = InstanceData { model: transform.to_cols_array_2d(), normal_matrix: Mat4::IDENTITY.to_cols_array_2d(), color: [1.0; 4], ..InstanceData::zeroed() };
			for mobile in [false, true] {
				let targets = super::AoTargets::new(&lease, view.width, view.height, None, false, mobile);
				let normals = targets.textures.iter().find(|t| t.format() == super::AO_NORMAL_FORMAT && t.sample_count() == 1 && t.width() == view.width).unwrap();
				for (coverage, masked) in [(false, false), (true, false), (true, true)] {
					instance.flags[1] = if masked { TEX_COLOR } else { 0 };
					gpu.write_buffer(&prepared.instances, 0, bytemuck::bytes_of(&instance));
					let binding = if masked { &mask } else { &material };
					let mut encoder = gpu.device.create_command_encoder(&Default::default());
					let opaque = (!coverage).then_some((&buffer, &indices, 0..6, 0, true));
					let covered = coverage.then_some((&buffer, &indices, 0..6, 0, true, binding));
					targets.encode(&lease, &mut encoder, &renderer.pipelines, &group, &camera, opaque.into_iter(), covered.into_iter(), None, &Profile::new(&gpu));
					// Keep the original strip, or straddle the mask well outside its filtered transition.
					let copy = |encoder: &mut wgpu::CommandEncoder, base: u64| {
						let spans = if masked { [128, 176] } else { [144, 160] };
						for (i, x) in spans.into_iter().enumerate() {
							let mut source = normals.as_image_copy();
							source.origin = wgpu::Origin3d { x, y: 80, z: 0 };
							let layout = wgpu::TexelCopyBufferLayout { offset: base + i as u64 * 128, ..Default::default() };
							encoder.copy_texture_to_buffer(source, wgpu::TexelCopyBufferInfo { buffer: &read, layout }, wgpu::Extent3d { width: 16, height: 1, depth_or_array_layers: 1 });
						}
					};
					copy(&mut encoder, 0);
					if let Some((samples, depth)) = &targets.samples {
						// Both texels pass fs_cutout_depth. Only exact depth matches with vs_main
						// turn white samples black, so even one mismatched sample affects the resolve.
						let mut color = super::white(samples).unwrap();
						color.resolve_target = Some(&targets.normals);
						let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
							color_attachments: &[Some(color)],
							depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: None, stencil_ops: None }),
							..Default::default()
						});
						pass.set_pipeline(&equal);
						pass.set_bind_group(0, &group, &[]);
						pass.set_bind_group(1, binding, &[]);
						pass.set_vertex_buffer(0, buffer.slice(..));
						pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
						pass.draw_indexed(0..6, 0, 0..1);
						drop(pass);
						copy(&mut encoder, 256);
					}
					let submission = gpu.submit([encoder.finish()]);
					let (tx, rx) = std::sync::mpsc::channel();
					read.slice(..).map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
					gpu.wait_mapped(submission, &rx).unwrap().unwrap();
					{
						let mapped = read.slice(..).get_mapped_range();
						let pixels = bytemuck::cast_slice::<u8, [u16; 4]>(&mapped);
						for (i, &[x, y, z, a]) in pixels[..32].iter().enumerate() {
							let rejected = masked && i < 16;
							if targets.samples.is_some() {
								assert_eq!(pixels[32 + i][3], half(if rejected { 1.0 } else { 0.0 }), "depth at {world:?}, coverage {coverage}, masked {masked}, pixel {i}");
							}
							if rejected {
								assert_eq!([x, y, z, a], [0; 4], "223 at {world:?}, mobile {mobile}, pixel {i}");
								continue;
							}
							assert!(x.abs_diff(half(expected.x)) <= 8 && (y & 0x7fff) <= half(0.005) && z.abs_diff(half(expected.z)) <= 8 && a == half(1.0),
								"offset {offset}, world {world:?}, flat {flat}, mobile {mobile}, coverage {coverage}, masked {masked}, pixel {i}: {x:x} {y:x} {z:x} {a:x}");
						}
					}
					read.unmap();
				}
				targets.release(&lease);
			}
		}
	}

	/// The opaque parts' single-sampled depth the effects read (render::Renderer::render_view's "scene depth") taken from the
	/// occlusion's 4-sample prepass, each pixel's first sample (R_OBJECT_SCENE_DEPTH_COPY=1), gives the picture its own pass
	/// does but for a few edge pixels: views at 4 samples a pixel with the occlusion on, of parts at slants and curves (a
	/// turned slab, a ball, a cylinder) with ForceField (its contact glow reads that depth), Glass (bent through it) and a
	/// half-transparent part among them, each drawn both ways.
	#[test]
	fn the_scene_depth_from_the_prepass_draws_as_its_own_pass() {
		let state = FixtureState::new("scene-depth");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let mut model = crate::scene::build::ModelBuilder::new("SceneDepth");
		let part = |name: &str, cframe: Affine3A, size: Vec3, material: u32, transparency: f32, shape: Option<u32>| crate::scene::build::PartSpec { name: name.into(), cframe, size, color: [200, 180, 160], material, transparency, shape, ..Default::default() };
		let turned = |angle: f32, at: Vec3| Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::YXZ, angle, angle * 0.7, angle * 0.3), at);
		model.part(&part("Floor", Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), Vec3::new(60.0, 1.0, 60.0), 272, 0.0, None));
		model.part(&part("Slab", turned(0.6, Vec3::new(-4.0, 2.0, 0.0)), Vec3::new(8.0, 1.0, 5.0), 272, 0.0, None));
		model.part(&part("Ball", Affine3A::from_translation(Vec3::new(3.0, 2.5, -2.0)), Vec3::splat(5.0), 272, 0.0, Some(0)));
		model.part(&part("Rod", turned(1.1, Vec3::new(5.0, 3.0, 4.0)), Vec3::new(1.0, 9.0, 1.0), 272, 0.0, Some(2)));
		model.part(&part("Field", turned(0.3, Vec3::new(-1.0, 2.0, 1.0)), Vec3::new(5.0, 4.0, 4.0), 1584, 0.0, None));
		model.part(&part("Pane", turned(-0.4, Vec3::new(1.0, 3.0, 6.0)), Vec3::new(7.0, 5.0, 0.4), 1568, 0.3, None));
		model.part(&part("Veil", turned(0.9, Vec3::new(-6.0, 3.0, -5.0)), Vec3::new(4.0, 4.0, 0.5), 272, 0.5, None));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient) = (Vec3::splat(0.4), Vec3::splat(0.3));
		let views: Vec<ViewRequest> = [([14.0, 10.0, 12.0], [0.0, 2.0, 0.0], 50.0), ([-9.0, 4.0, 11.0], [1.0, 2.5, 0.0], 70.0), ([0.0, 25.0, 0.5], [0.0, 0.0, 0.0], 40.0), ([3.0, 2.0, -12.0], [0.0, 3.0, 2.0], 60.0)]
			.into_iter()
			.map(|(eye, target, fov)| ViewRequest { width: 320, height: 200, camera: CameraSpec::LookAt { eye, target, fov }, bloom: false, ..Default::default() })
			.collect();
		let draw = |own_pass: bool| {
			renderer.scene_depth_pass.store(own_pass, std::sync::atomic::Ordering::Relaxed);
			renderer.render(&scene, &views).unwrap().0
		};
		let (copied, drawn) = (draw(false), draw(true));
		renderer.scene_depth_pass.store(true, std::sync::atomic::Ordering::Relaxed);
		for (index, (copied, drawn)) in copied.iter().zip(&drawn).enumerate() {
			let differing = copied.rgba.chunks(4).zip(drawn.rgba.chunks(4)).filter(|(a, b)| a != b).count();
			assert!(differing * 100 < copied.rgba.len() / 4, "view {index}: {differing} pixels differ between the prepass's first samples and the depth pass");
		}
		drop(renderer);
	}
}
