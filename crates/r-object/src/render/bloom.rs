//! Studio's built-in bloom and BloomEffect: everything the bloom chain (shaders/bloom.wgsl, run by
//! `Renderer::render_views`) reads, decided in one place, [`bloom_parameters`] (notes/render.md
//! "Bloom"; tools/analysis/bloom_fit.py).
//!
//! The chain: the exposed scene (each sample already clamped at EXPOSED_CAP, shaders/common.wgsl) clamped at the cap; half-size
//! levels, each from nine samples of the finer one, the first keeping its brightest channel's excess over the threshold; then
//! back up the chain, every level stored as R11G11B10 floats keep it; the first level is added to x before the tone curve.
//! Threshold and cap in tone-curve input units. The chain runs on the picture's own pixels, and how many levels it keeps follows
//! the bloom's Size times the square root of the picture's area ([`bloom_levels`]): a larger picture of the same scene keeps
//! more levels, so its glow is wider in pixels and stronger beside the source.
//!
//! Every number here but the lower graphics quality levels' comes from one set of recordings: SurfaceGui bars, rows and dots
//! 1 to 64 pixels wide on every phase of the pixel grid, white and coloured, on black and on colours, in a 644 x 404 picture
//! under the built-in glow (94 views), and one bar under 28 Sizes from 0 to 1000, 5 Intensities and 13 Thresholds and in pictures
//! from 322 x 202 to 1924 x 1124 (simulator recordings, Roblox Studio 0.751, `studio-automation`). The chain drawn from them is within 0.36 of a
//! level of 255 of all of them (rms), where rounding alone leaves 0.29.

use crate::quality::Quality;
use crate::scene::Environment;
use crate::scene::environment::PostEffect;

/// What a white surface that shines at Brightness 1 shows, in tone-curve input units, and what the bloom counts in: a BloomEffect's
/// Threshold is so many of these (13 Thresholds from 0 to 4; [`BLOOM_THRESHOLD_OFFSET`] comes on top), the built-in glow's is 2 and the scene target
/// holds at most 4 ([`BLOOM_CAP`]). 1.935 fits as well, 1.930 and 1.945 worse.
const LIGHT_UNIT: f32 = 1.9375;
pub(super) const BLOOM_THRESHOLD: f32 = 2.0 * LIGHT_UNIT;
/// What a BloomEffect's threshold lies above its Threshold: six faint sheets (Brightness 0.0005 to 0.008, at an exposure of 0 and -2,
/// the fog's light on them) under a Threshold of 0 show every level the client's do from 0.0005 to 0.0007, four bright bars from
/// 0.0002 to 0.0006. Without it faint sheets are up to a level too bright.
const BLOOM_THRESHOLD_OFFSET: f32 = 0.0005;
const BLOOM_CAP: f32 = 4.0 * LIGHT_UNIT;
/// Size x √(width x height) of the picture, in pixels, over this is 2 to the number of levels a bloom keeps ([`bloom_levels`]).
/// The 44 views whose number of levels isn't whole are drawn best at 2510 to 2515, seven older recordings of 2880 x 1620 at 2515 to 2523.
const BLOOM_SIZE_SCALE: f32 = 2515.0;
/// The most levels a bloom keeps: Sizes 200, 400 and 1000 draw the same five in a 644 x 404 picture, 100 and 300 in one of 1288 x 808.
const MAX_LEVELS: usize = 5;

/// The built-in glow's three strengths by graphics quality level (crate::quality::Quality::glow: levels 1-5, 6-11,
/// 12 and up), each [threshold, amplitude, the downsamples' brightness weighting, how much of it reads the
/// luminance instead of the brightest channel, how much of the threshold's peak does]; 12 and up is the fit above.
/// Measured in a Roblox client (0.747, fixtures/quality-levels.luau `bloom`: white, red and cyan Neon bars and a
/// 0.4-stud speck in the dark, 1600 x 900, two sessions a level alike), each halo in linear light as a share of
/// level 12's 0.8 / 1.5 studs out: at 6-11 white 0.67 / 0.67, red 0.94 / 0.84, cyan 0.70 / 0.60, the speck 0.58 (the
/// red bar's least dimmed: the luminance weighs it down least); at 1-5 white 0.64 / 0.58, red 0.37 / 0.28, cyan 0.56
/// / 0.46, the speck 0.24 (a red source's peak read partly as luminance glows least; a small one is weighed down
/// most). Fitted on r-object's chain against those shares times r-object's own level-21 halo (rms of the log ratio over the
/// seven: 6-11 0.38 drawn as 12 → 0.11, 1-5 0.92 → 0.21, its white bar 0.79 / 0.68 and the speck 1.33 of the
/// client's share). The threshold stays 12's: a lower one fitted these Neon bars a little better (0.29 at 0.8) but
/// made a daylight scene's sky and sunlit surfaces glow, 20 of 255 over the client at level 4.
/// The amplitudes are shares of the built-in glow's ([`BUILT_IN_GLOW`]), so the levels below 12 keep their share of it.
/// (Fitted on an earlier chain, which weighed a level's texels; level 12's own weighing turned out to be the scene's √x,
/// shaders/bloom.wgsl fs_down.)
const GLOW_TIERS: [[f32; 5]; 3] = [
	[BLOOM_THRESHOLD, 0.8 * BUILT_IN_GLOW, 0.6, 0.0, 0.4],
	[BLOOM_THRESHOLD, 0.8 * BUILT_IN_GLOW, 0.2, 1.0, 0.0],
	[BLOOM_THRESHOLD, BUILT_IN_GLOW, 0.0, 0.0, 0.0],
];

/// The built-in glow is a BloomEffect at its defaults: Intensity 1, Size 24 and Threshold 2. In Studio 0.751 a BloomEffect with
/// those leaves the picture as it is without one: the scene board's (tools/board) `neon/red` and `neon/red-bloom`,
/// `neon/white` and `neon/white-bloom`, by day and at night, differ by under 0.003 in linear light at every distance
/// from the block.
const BUILT_IN_GLOW: f32 = 1.0;
/// As a BloomEffect.Size.
const BUILT_IN_GLOW_SIZE: f32 = 24.0;

/// `R_OBJECT_TUNE_GLOW="threshold,amplitude,weighting,luminance weighting,luminance peak"` replaces the glow tier
/// below 12 a view draws, for fits.
fn tuned_glow() -> Option<[f32; 5]> {
	let values: Vec<f32> = std::env::var("R_OBJECT_TUNE_GLOW").ok()?.split(',').filter_map(|part| part.trim().parse().ok()).collect();
	values.try_into().ok()
}

/// `R_OBJECT_TUNE_BLOOM="scale=2515,view=510,glow=1,size=24"`, for fits: [`BLOOM_SIZE_SCALE`], the √(width x height)
/// the levels are counted for instead of the picture's, and the built-in glow's strength and Size. Keys left out keep
/// their values.
fn tuned_bloom(key: &str) -> Option<f32> {
	static TUNED: std::sync::OnceLock<Vec<(String, f32)>> = std::sync::OnceLock::new();
	let tuned = TUNED.get_or_init(|| {
		let text = std::env::var("R_OBJECT_TUNE_BLOOM").unwrap_or_default();
		text.split(',').filter_map(|pair| pair.split_once('=')).filter_map(|(key, value)| Some((key.trim().to_string(), value.trim().parse().ok()?))).collect()
	});
	tuned.iter().find(|(name, _)| name == key).map(|(_, value)| *value)
}

/// The bloom a view draws: every value of the chain that a scene's effects or a graphics quality level
/// change. [`bloom_parameters`] is the one place that sets them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bloom {
	/// The brightest channel's excess over this (tone-curve input units) glows
	pub threshold: f32,
	/// Each level's weight, first to last (0 past the last level used, all 0 for no bloom)
	pub levels: [f32; MAX_LEVELS],
	/// The working grid's cap on the exposed radiance
	pub cap: f32,
	/// How much the first level's downsample, and the deeper ones', weigh a sample down by its brightness: 0 but on the
	/// lower graphics quality levels
	pub weighting: [f32; 2],
	/// How much the downsamples' weighting, and the first level's peak against the threshold, read the
	/// luminance instead of the brightest channel (0 for the brightest channel)
	pub luminance: [f32; 2],
}

impl Bloom {
	/// The levels the chain runs: up to the last with a weight
	pub fn level_count(&self) -> usize {
		self.levels.iter().rposition(|weight| *weight > 0.0).map_or(0, |last| last + 1)
	}
}

/// The levels a bloom of BloomEffect.Size `size` keeps in a picture of `extent` = √(width x height) pixels, and their
/// weights: log2(size x extent / [`BLOOM_SIZE_SCALE`]) of them, from one to [`MAX_LEVELS`], each at its full weight but the last, which has
/// the fraction left. A level's texels are twice the one before's, so one more level doubles how far the glow reaches. Read
/// off a white bar's glow at 24 Sizes in a 644 x 404 picture (1.29 levels at Size 12, 1.70 at 16, 2.29 at 24, 2.70 at 32, 3.02
/// at 40, 3.51 at 56, 4.02 at 80: each within 0.01 of this) and at Size 24 in pictures of 322 x 202 to 1924 x 1124. Sizes 0 to 8
/// draw the same picture there, one level, whose glow ends within two pixels.
fn bloom_levels(size: f32, extent: f32, amplitude: f32) -> [f32; MAX_LEVELS] {
	let count = (size.max(0.0) * extent / tuned_bloom("scale").unwrap_or(BLOOM_SIZE_SCALE)).log2().max(1.0);
	std::array::from_fn(|index| (count - index as f32).clamp(0.0, 1.0) * amplitude)
}

/// The bloom a scene draws. A BloomEffect replaces the built-in bloom (bloom-effect: Intensity 0
/// removes every halo): its Threshold in [`LIGHT_UNIT`]s, its Intensity times each level's weight,
/// and Size picks how many levels it keeps (bloom_levels). Several BloomEffects (in the Lighting
/// or the Camera alike) act as one of their Intensities added, their largest Size and their lowest
/// Threshold, whatever their order (bloom-combine in the capture Studio, 2026-10-17: 1 + 8 at Sizes 24
/// and 60 matched 9 at 60 exactly, 4 + 4 matched 8, Thresholds 1 and 2 matched 1, 3 and 2 matched 2,
/// Sizes 30 and 40 matched 40; a Camera's BloomEffect and ColorCorrectionEffect drew exactly as the
/// Lighting's).
///
/// At a graphics quality level (crate::quality::Quality) below 12 BloomEffects add nothing (a white
/// Neon bar's halo in the dark 0.8 studs out reads 78 of 255 at level 11 with a BloomEffect of Threshold
/// 0.8 and without, 145 with it at 12) and the built-in glow takes the level's strength (GLOW_TIERS).
pub(super) fn bloom_parameters(environment: &Environment, quality: &Quality, width: u32, height: u32) -> Bloom {
	let extent = tuned_bloom("view").unwrap_or((width as f32 * height as f32).sqrt());
	let (glow, glow_size) = (tuned_bloom("glow").unwrap_or(BUILT_IN_GLOW), tuned_bloom("size").unwrap_or(BUILT_IN_GLOW_SIZE));
	let built_in = Bloom { threshold: BLOOM_THRESHOLD, levels: bloom_levels(glow_size, extent, glow), cap: BLOOM_CAP, weighting: [0.0; 2], luminance: [0.0; 2] };
	if !quality.bloom_effect || quality.glow < 2 {
		let [threshold, amplitude, weighting, luminance_weighting, luminance_peak] = match quality.glow {
			tier @ 0..=1 => tuned_glow().unwrap_or(GLOW_TIERS[tier as usize]),
			_ => GLOW_TIERS[2],
		};
		return Bloom { threshold, levels: bloom_levels(glow_size, extent, amplitude), weighting: [weighting, 0.625 * weighting], luminance: [luminance_weighting, luminance_peak], ..built_in };
	}
	let mut combined: Option<(f32, f32, f32)> = None;
	for effect in &environment.effects {
		if let PostEffect::Bloom { intensity, size, threshold } = effect {
			let (intensity, size, threshold) = (intensity.max(0.0), *size, threshold.max(0.0));
			combined = Some(match combined {
				Some((sum, largest, lowest)) => (sum + intensity, largest.max(size), lowest.min(threshold)),
				None => (intensity, size, threshold),
			});
		}
	}
	match combined {
		Some((intensity, size, threshold)) => Bloom {
			threshold: LIGHT_UNIT * threshold + BLOOM_THRESHOLD_OFFSET,
			levels: bloom_levels(size, extent, intensity),
			..built_in
		},
		None => built_in,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The picture the chain's fits per run were made at
	const SIZE: (u32, u32) = (1644, 1116);

	fn bloom_of(effects: Vec<PostEffect>) -> Bloom {
		bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::top(), SIZE.0, SIZE.1)
	}

	/// A cutscene lights its impact with a Size-60 Intensity-8 BloomEffect in the Camera over
	/// the cutscene's own Intensity-1 bloom in the Lighting: Studio draws the two as one of Intensity
	/// 9 at Size 60, in either order (bloom-combine).
	#[test]
	fn several_blooms_act_as_one() {
		let bloom = |intensity, size, threshold| PostEffect::Bloom { intensity, size, threshold };
		let one = bloom_of(vec![bloom(9.0, 60.0, 1.0)]);
		for pair in [vec![bloom(1.0, 24.0, 2.0), bloom(8.0, 60.0, 1.0)], vec![bloom(8.0, 60.0, 1.0), bloom(1.0, 24.0, 2.0)]] {
			assert_eq!(bloom_of(pair), one);
		}
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).levels, [0.0; MAX_LEVELS], "Intensity 0 removes every halo");
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).level_count(), 0);
		assert_eq!(bloom_of(Vec::new()).level_count(), 4, "the built-in bloom keeps 3.69 levels at 1644 x 1116");
	}

	/// Studio's built-in glow is a BloomEffect at its defaults: a scene with a BloomEffect of Intensity 1, Size 24 and
	/// Threshold 2 is drawn as the same scene without one (the recordings [`BUILT_IN_GLOW`] names).
	#[test]
	fn the_built_in_glow_is_a_bloom_effect_at_its_defaults() {
		let built_in = bloom_of(Vec::new());
		let effect = bloom_of(vec![PostEffect::Bloom { intensity: 1.0, size: 24.0, threshold: 2.0 }]);
		assert_eq!(built_in.levels, effect.levels);
		assert!((effect.threshold / built_in.threshold - 1.0).abs() < 0.005, "{} against {}", effect.threshold, built_in.threshold);
		assert_eq!(Bloom { threshold: built_in.threshold, ..effect }, built_in);
		let at = |level: u32| bloom_parameters(&Environment::default(), &Quality::new(level, false, true), SIZE.0, SIZE.1);
		assert!((at(6).levels[0] / built_in.levels[0] - 0.8).abs() < 1e-5, "levels 6-11 keep 0.8 of it");
		assert_eq!(at(12).levels, built_in.levels);
	}

	/// The levels follow Size times √(width x height): a view twice as wide keeps what one twice as tall does, and a Size twice
	/// as large in a picture half as wide and tall the same levels (the recordings [`bloom_levels`] names).
	#[test]
	fn a_larger_picture_keeps_more_levels() {
		let at = |size: f32, width: u32, height: u32| bloom_parameters(&Environment { effects: vec![PostEffect::Bloom { intensity: 1.0, size, threshold: 2.0 }], ..Default::default() }, &Quality::top(), width, height);
		let built_in = |width: u32, height: u32| bloom_parameters(&Environment::default(), &Quality::top(), width, height);
		for (width, height, levels, last) in [(644, 404, 3, 0.285), (1288, 404, 3, 0.785), (1924, 1124, 4, 0.813), (2880, 1620, 5, 0.368)] {
			let bloom = built_in(width, height);
			assert_eq!(bloom.level_count(), levels, "{width} x {height}");
			assert!((bloom.levels[levels - 1] - last).abs() < 0.005, "{width} x {height}: the last level at {}", bloom.levels[levels - 1]);
			assert_eq!(bloom.levels, at(24.0, width, height).levels);
		}
		assert_eq!(at(24.0, 1288, 404).levels, at(24.0, 644, 808).levels);
		assert_eq!(at(48.0, 640, 360).levels, at(24.0, 1280, 720).levels);
	}

	/// How many levels a bloom keeps, as read off a bar's recorded glow in a 644 x 404 picture (the recordings [`bloom_levels`]
	/// names): one more for twice the Size, from one to five.
	#[test]
	fn a_blooms_size_is_how_many_levels_it_keeps() {
		let kept = |size: f32| bloom_levels(size, (644.0f32 * 404.0).sqrt(), 1.0);
		for (size, recorded) in [(12.0, 1.29), (16.0, 1.70), (24.0, 2.29), (32.0, 2.70), (40.0, 3.02), (56.0, 3.51), (80.0, 4.02)] {
			let levels = kept(size);
			let count: f32 = levels.iter().sum();
			assert!((count - recorded).abs() < 0.02, "Size {size}: {count} levels against {recorded}");
			assert!(levels.windows(2).all(|pair| pair[0] == 1.0 || pair[1] == 0.0), "only the last level has a fraction: {levels:?}");
		}
		for size in [0.0, 1.0, 4.0, 8.0] {
			assert_eq!(kept(size), [1.0, 0.0, 0.0, 0.0, 0.0], "Size {size}");
		}
		for size in [200.0, 400.0, 1000.0] {
			assert_eq!(kept(size), [1.0; 5], "Size {size}");
		}
	}

	/// The second level sees 5.75 in all channels inside a capped white source at Threshold 1.
	/// Repeat one texel at all nine samples and read the actual shader result.
	#[test]
	fn downsampling_keeps_a_uniform_bloom_level() {
		use crate::render::{BloomUniform, DevicePipelines, HDR_FORMAT, Key, test_gpu};
		use wgpu::util::DeviceExt;

		let gpu = test_gpu();
		let pipelines = DevicePipelines::take(&gpu).0;
		let device = &gpu.device;
		let bloom = bloom_of(vec![PostEffect::Bloom { intensity: 0.4, size: 24.0, threshold: 1.0 }]);
		let params = BloomUniform { source: [1.0, bloom.threshold, bloom.cap, 0.0], footprint: [1.0, 1.0, 0.0, bloom.weighting[1]], chain: [1.0, 1.0, 0.0, 0.0] };
		let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM });
		let texture = |usage| wgpu::TextureDescriptor {
			label: None,
			size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: HDR_FORMAT,
			usage,
			view_formats: &[],
		};
		// Half floats for [5.75, 5.75, 5.75, 1].
		let pixel = [0x45c0u16, 0x45c0, 0x45c0, 0x3c00];
		let input = gpu.create_texture_with_data(&texture(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST), wgpu::util::TextureDataOrder::LayerMajor, bytemuck::bytes_of(&pixel));
		let output = device.create_texture(&texture(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC));
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
		let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: None,
			layout: &pipelines.bloom_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&input.create_view(&Default::default())) },
				wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&input.create_view(&Default::default())) },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
			],
		});
		let mut encoder = device.create_command_encoder(&Default::default());
		{
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("uniform bloom"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &output.create_view(&Default::default()),
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipelines.get(Key::BloomDown));
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 8, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
		encoder.copy_texture_to_buffer(output.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: Default::default() }, output.size());
		let submitted = gpu.submit([encoder.finish()]);
		let (sender, mapped) = std::sync::mpsc::channel();
		read.slice(..).map_async(wgpu::MapMode::Read, move |result| {
			let _ = sender.send(result);
		});
		gpu.wait_mapped(submitted, &mapped).unwrap().unwrap();
		assert_eq!(&*read.slice(..).get_mapped_range(), bytemuck::bytes_of(&pixel));
	}

	/// Below graphics quality level 12 a BloomEffect adds nothing and the built-in glow takes the level's tier:
	/// weaker, its weighting reading the luminance (6-11) and its peak too (1-5); from 12 as without a level.
	#[test]
	fn a_quality_level_picks_its_glow() {
		let effect = vec![PostEffect::Bloom { intensity: 1.0, size: 24.0, threshold: 0.8 }];
		let at = |level: u32, effects: Vec<PostEffect>| bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::new(level, false, true), SIZE.0, SIZE.1);
		assert_eq!(at(12, effect.clone()), bloom_of(effect.clone()), "12 draws the BloomEffect");
		assert_eq!(at(21, Vec::new()), bloom_of(Vec::new()));
		for level in [1, 5, 6, 11] {
			assert_eq!(at(level, effect.clone()), at(level, Vec::new()), "level {level}: the BloomEffect adds nothing");
		}
		let (low, middle, top) = (at(5, Vec::new()), at(6, Vec::new()), at(12, Vec::new()));
		assert_eq!(at(1, Vec::new()), low);
		assert_eq!(at(11, Vec::new()), middle);
		assert!(middle.levels[0] < top.levels[0] && low.levels[0] < top.levels[0], "weaker below 12");
		assert!(low.weighting[0] > middle.weighting[0] && middle.weighting[0] > top.weighting[0], "small sources weighed down most below 6");
		assert_eq!((low.threshold, middle.threshold), (top.threshold, top.threshold), "no lower threshold: daylight does not glow");
		assert_eq!((top.luminance, middle.luminance[1]), ([0.0; 2], 0.0));
		assert!(middle.luminance[0] > 0.0 && low.luminance[1] > 0.0);
	}
}
