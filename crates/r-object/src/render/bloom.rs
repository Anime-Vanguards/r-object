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
/// Threshold is so many of these (13 Thresholds from 0 to 4), the built-in glow's is 2 and the scene target
/// holds at most 4 ([`BLOOM_CAP`]). 1.935 fits as well, 1.930 and 1.945 worse. The glow's levels are stored in it too (shaders/bloom.wgsl
/// `stored`, the same number there), so the finished glow is multiplied by it (render/mod.rs `bloom_weight`).
#[doc(hidden)]
pub const LIGHT_UNIT: f32 = super::WHITE_RADIANCE;
pub(super) const BLOOM_THRESHOLD: f32 = 2.0 * LIGHT_UNIT;
#[doc(hidden)]
pub const BLOOM_CAP: f32 = super::SCENE_CAP;
/// Size x √(width x height) of the picture, in pixels, over this is 2 to the number of levels a bloom keeps ([`bloom_levels`]).
/// Read off two sets of recordings, worked out with a halving's nine samples 1.5 texels beside the middle and 1.414 both ways across the corners.
/// Of the 1673 pixels beside 41 upright bars that glow, 486 have another green and 360 another blue level at 2515, 365 and 273 at 2518, 303 and 202
/// at 2520, 296 and 210 at 2522 and 317 and 275 at 2525. Five views of dots and two of turned bars are 0.418 levels of 255 off in green (root mean
/// square) at 2515, 0.390 at 2519, 0.391 at 2520 and 0.402 at 2522 (counted with the levels' steps in this renderer's light). Both count the fog's
/// faint light on the wall behind (0.002 at the bars' 143 studs); without it the dots ask for 2515.
/// It shows where a level has only just begun, as at Size 40 in a 644 x 404 picture (3.02 levels).
const BLOOM_SIZE_SCALE: f32 = 2520.0;
/// The least BloomEffect.Size: a smaller one draws what this one does. Size 0 needs 1.09 levels in a 966 x 606 picture, 1.50 in 1288 x 808
/// and 2.03 in 1924 x 1124, and Size 4 needs 1.97 in 1608 x 1238, which are Sizes 7.00, 6.97, 6.98 and 6.98; Sizes 0, 2, 4 and 6 draw
/// the same picture.
const BLOOM_LEAST_SIZE: f32 = 7.0;
/// The most levels a bloom keeps: Sizes 200, 400 and 1000 draw the same five in a 644 x 404 picture, 100 and 300 in one of 1288 x 808.
#[doc(hidden)]
pub const MAX_LEVELS: usize = 5;

/// The built-in glow is a BloomEffect at its defaults: Intensity 1, Size 24 and Threshold 2. In Studio 0.751 a BloomEffect with
/// those leaves the picture as it is without one: the scene board's (tools/board) `neon/red` and `neon/red-bloom`,
/// `neon/white` and `neon/white-bloom`, by day and at night, differ by under 0.003 in linear light at every distance
/// from the block.
const BUILT_IN_GLOW: f32 = 1.0;
/// As a BloomEffect.Size.
const BUILT_IN_GLOW_SIZE: f32 = 24.0;

/// `R_OBJECT_TUNE_BLOOM="scale=2520,view=510,glow=1,size=24"`, for fits: [`BLOOM_SIZE_SCALE`], the √(width x height)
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
#[doc(hidden)]
pub struct Bloom {
	/// The brightest channel's excess over this (tone-curve input units) glows
	pub threshold: f32,
	/// What the first level is multiplied by before it is stored (shaders/bloom.wgsl fs_down): BloomEffect.Intensity, 0 for no bloom
	pub intensity: f32,
	/// Each level's weight, first to last (0 past the last level used)
	pub levels: [f32; MAX_LEVELS],
	/// The working grid's cap on the exposed radiance
	pub cap: f32,
	/// At graphics quality levels 6 to 11, whose glow is made another way (shaders/bloom.wgsl fs_low_read, fs_low_down, fs_low_up): the first
	/// level is a picture an eighth of the view's size ([`LOW_SCALE`]) and holds at most one [`LIGHT_UNIT`], after the Intensity: white
	/// Neon glows the same at Intensity 1 and 4, only wider at a larger Size. Its blur is a Gaussian of one texel, two texels out.
	///
	/// Read off Neon plates 2 to 160 pixels wide on black, white, 40 grays and 40 colours, in pictures of 644 x 404 and
	/// 1280 x 720 at level 8, and at 6 and 11, under the built-in glow and three BloomEffects (simulator recordings, Roblox Studio
	/// 0.751, `studio-automation`): this is within 0.3 to 0.4 of a level of 255 of them (rms), where rounding alone leaves 0.29. How much
	/// of a texel must be lit took more to see: in Roblox a texel keeps what it held a frame before, between its two reads,
	/// so plates on the same pixels glow differently from one recording to the next (of 45 texels with one read on a plate that the
	/// scene before had lit, 44 stayed lit; of 21 dark ones none lit up). Not explained: under Intensity 4, Size 56 and Threshold 0.5 at
	/// levels 8 and 11 six texels round two of the plates hold light though neither read is over the threshold.
	pub low: bool,
}

impl Bloom {
	/// The levels the chain runs: up to the last with a weight, none at an intensity of 0
	pub fn level_count(&self) -> usize {
		if self.intensity <= 0.0 {
			return 0;
		}
		self.levels.iter().rposition(|weight| *weight > 0.0).map_or(0, |last| last + 1)
	}
}

/// What a picture's extent is divided by at graphics quality levels 6 to 11 before its levels are counted ([`bloom_levels`]): the first
/// is an eighth of the view, a quarter of the first above. So a 644 x 404 picture has one level at Size 24 and 1.50 at 56, and one of
/// 1280 x 720 1.19 at 24; the recorded ones fit 0.505 and 0.195 of a second level.
const LOW_SCALE: f32 = 4.0;

/// The levels a bloom of BloomEffect.Size `size` keeps in a picture of `extent` = √(width x height) pixels, and their
/// weights: log2(size x extent / [`BLOOM_SIZE_SCALE`]) of them, from one to [`MAX_LEVELS`], each at its full weight but the last, which has
/// the fraction left. A level's texels are twice the one before's, so one more level doubles how far the glow reaches. Read
/// off a white bar's glow at 24 Sizes in a 644 x 404 picture (1.29 levels at Size 12, 1.70 at 16, 2.29 at 24, 2.70 at 32, 3.02
/// at 40, 3.51 at 56, 4.02 at 80: each within 0.01 of this) and at Size 24 in pictures of 322 x 202 to 1924 x 1124. Sizes 0 to 8
/// draw the same picture there, one level, whose glow ends within two pixels; in larger pictures the least Size ([`BLOOM_LEAST_SIZE`]) keeps more.
#[doc(hidden)]
pub fn bloom_levels(size: f32, extent: f32) -> [f32; MAX_LEVELS] {
	let count = (size.max(BLOOM_LEAST_SIZE) * extent / tuned_bloom("scale").unwrap_or(BLOOM_SIZE_SCALE)).log2().max(1.0);
	std::array::from_fn(|index| (count - index as f32).clamp(0.0, 1.0))
}

/// The bloom a scene draws. A BloomEffect replaces the built-in bloom (bloom-effect: Intensity 0
/// removes every halo): its Threshold in [`LIGHT_UNIT`]s, its Intensity times the first level,
/// and Size picks how many levels it keeps (bloom_levels). Several BloomEffects (in the Lighting
/// or the Camera alike) act as one of their Intensities added, their largest Size and their lowest
/// Threshold, whatever their order (bloom-combine in the capture Studio, 2026-10-17: 1 + 8 at Sizes 24
/// and 60 matched 9 at 60 exactly, 4 + 4 matched 8, Thresholds 1 and 2 matched 1, 3 and 2 matched 2,
/// Sizes 30 and 40 matched 40; a Camera's BloomEffect and ColorCorrectionEffect drew exactly as the
/// Lighting's).
///
/// At graphics quality levels 1 to 5 nothing glows, with a BloomEffect or without, and at 6 to 11 the glow is made another
/// way ([`Bloom::low`]).
#[doc(hidden)]
pub fn bloom_parameters(environment: &Environment, quality: &Quality, width: u32, height: u32) -> Bloom {
	let extent = tuned_bloom("view").unwrap_or((width as f32 * height as f32).sqrt());
	let built_in = (tuned_bloom("glow").unwrap_or(BUILT_IN_GLOW), tuned_bloom("size").unwrap_or(BUILT_IN_GLOW_SIZE), BLOOM_THRESHOLD / LIGHT_UNIT);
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
	let (intensity, size, threshold) = combined.unwrap_or(built_in);
	let low = quality.glow == 1;
	let levels = if quality.glow == 0 { [0.0; MAX_LEVELS] } else { bloom_levels(size, if low { extent / LOW_SCALE } else { extent }) };
	Bloom { threshold: LIGHT_UNIT * threshold, intensity, levels, cap: BLOOM_CAP, low }
}

