//! Studio's built-in bloom and BloomEffect: everything the bloom chain (shaders/bloom.wgsl, run by
//! `Renderer::render_views`) reads, decided in one place, [`bloom_parameters`] (notes/render.md
//! "Bloom"; tools/analysis/bloom_fit.py).
//!
//! Measured on Neon lines and dots at every phase of the pixel grid, squares, ladders over the threshold
//! and coloured sources at a 1116 px tall viewport: the exposed scene (each sample already clamped at
//! EXPOSED_CAP, shaders/common.wgsl) clamped at the cap; a chain of half-resolution levels whose
//! texels weigh the 4 x 4 finer texels around their centre and each by its brightness
//! (BLOOM_WEIGHTING), the first keeping its brightest channel's excess over the threshold, then back up
//! the chain, every level stored as R11G11B10 floats keep it; the first level is added to x before the
//! tone curve. Threshold and cap in tone-curve input units. The chain runs on the picture's own pixels, and
//! how many levels it keeps follows the bloom's Size times the picture's height ([`bloom_levels`]): a taller
//! picture of the same scene keeps more levels, so its glow is wider in pixels and stronger beside the source.

use crate::quality::Quality;
use crate::scene::Environment;
use crate::scene::environment::PostEffect;

/// Wide sources start glowing between x 3.87 (none) and 3.90 (bloom-threshold: the halo outside each
/// ladder tile; inside neon-slabs-bloom's red 3.99 panel; in a Roblox client, 3-stud squares at x 3.869
/// show no halo and at 3.900 one of 3.7 of 255 4-10 px out), and with the brightness weighing thin
/// ones fit the same threshold: a linear first level made it depend on the source's width (4.03 for
/// lines up to 3.5 px, 3.89 for 10-16 px, 4.16 for pairs of 2 px lines). Refitted through the tone
/// curve's refitted toe on r-object's own images: at 3.904 the ladders' tiles
/// just over it glowed 10-30 % under Studio. The excess starts at the threshold, without a knee: a
/// soft knee from 0.06 under it (0.06 before) left a halo at x 3.87 (0.0025 4-10 px out, a decal at
/// x 3.84 glowing 1-2 levels) where Studio and the client show none, and moved the halo metric of the
/// whole bloom set by under 0.1 point.
pub(super) const BLOOM_THRESHOLD: f32 = 3.885;
/// The working grid's cap, exactly a half float: the grid is an Rgba16Float texture, and a capped
/// source's excess is then stored as R11G11B10 keeps it (6 mantissa bits, 3.84375 here). With 7.78
/// that excess (3.873 where the GPU rounds 7.78 down to 7.777, 3.877 where it rounds to 7.781) fell
/// on either side of a storage step at 3.875: every capped halo 0.8 % apart by GPU.
const BLOOM_CAP: f32 = 7.75;
/// Each downsample weighs its texels by 1 / (1 + this x their brightest channel) and normalises (a
/// weak Karis average), the first level's and the others': a texel partly covered by a source reads
/// under its linear mean, a uniform area keeps its value (bloom-phase, bloom-lines, bloom-pairs: a
/// 3 px line at EV -2 whose best texel is 4.44 glows less than a 4 px one whose texel is 4.55 and
/// fully covered, as a threshold of 4.10 against 3.92 would).
const BLOOM_WEIGHTING: [f32; 2] = [0.016, 0.010];
/// The picture height at which a bloom's Size counts as it is: the levels a bloom keeps follow Size x the picture's
/// height / this ([`bloom_levels`]). Measured on Studio 0.751 pictures taken through its public API at two view
/// heights, the glow beside a white Neon block in linear light by distance from its edge: in a 404 px tall view
/// (the scene board's `color/rgb-*-neon` against the same scenes with a plain part, and `neon/white-night`) it is 1.35 at
/// 1-2 px, 0.50 at 5-6, 0.11 at 10-12 and ends 26 px out; in a 1620 px tall one (studio-harness
/// `3d-surface/neon-ladder/2026-12-17-023450-0262b3`) 4.95 at 2 px, 2.07 at 10, 0.94 at 20, 0.23 at 40 and ends
/// 90 px out. The chain on a grid of one fixed height, as before, gave 2.77 / 0.73 / 0.11 and an end 18 px out at
/// the first and a glow a third as wide as Studio's at the second (rms of the log error against Studio's profile
/// 0.71 and 2.89); on the picture's pixels with this at 1050 the two fit to 0.07 and 0.09, at 1097 to 0.12 and
/// 0.20. Drawn by r-object at 404 px with this from 950 to 1070 against the board's 14 glowing Neon scenes, the share
/// of pixels within 32 px of the part that are 3 or more of 255 off is lowest at 1050-1060 (0.98 %, 2.11 % at 1080,
/// 2.26 % at 1025, 4.81 % at 950), and the glow there is neither brighter nor darker than Studio's on average. Not
/// measured: a view between 404 and 1620 px tall.
const BLOOM_SIZE_HEIGHT: f32 = 1050.0;
/// Each level's full weight, first to last: on the way up a level adds the coarser one (upsampled
/// bilinearly, then blurred by a tent of BLOOM_TENTS texels) to its own texels times its weight. The
/// built-in bloom kept log2(24) - 0.9 = 3.68 levels when they were fitted, the fourth at 0.685 of its weight
/// (bloom_levels): inside large sources they add up to 3.76 x the excess (neon-slabs-bloom: the weaker channels
/// inside saturated panels, 3.4-3.85; at 3.88 they read 3 of 255 over Studio's); the first fades
/// within ~3 px of a source's edge, the fourth ends the halo ~52 px out (bloom-wide, bloom-kernel).
/// Refitted with the deeper levels' taps (BLOOM_TAPS) on the halo metric of the whole bloom set
/// (0.940, 1.140, 0.943, 0.978 and 1.060 before).
const BLOOM_LEVEL_WEIGHTS: [f32; 5] = [0.986, 1.010, 1.037, 1.056, 1.073];
/// Each level's downsample weighs the 4 x 4 finer texels around its texel's centre by (a, 0.5 - a,
/// 0.5 - a, a) per axis; a for the first level, the second, ... The first two's outer-heavy taps (as
/// 4 bilinear taps 1.12 px out would give) set where thin sources glow (bloom-phase: a 4 px line
/// centred on a half-resolution texel glows 3x as much as one centred between two; bloom-dots: 4 x 4
/// squares on even pixel phases do not glow at all, on odd phases in both axes 1.4x as much as in
/// one). The deeper ones are (1, 3, 3, 1) / 8 (4 bilinear taps 0.75 texels out): they set the halo's
/// tail, which past 40 px ends sooner in Studio than with the first's taps and shifts with where a
/// source sits on the coarse grids (bloom-shape under Retro, whose curve shows the faint end: per-level
/// taps fit its squares' profiles to 0.64 display levels rms, the tents refitted 1.12, Gaussian blurs
/// 1.19, a fifth level 1.14; levels 3-4 fit 0.116 there, 0.116-0.146 over the whole bloom set).
const BLOOM_TAPS: [f32; 5] = [0.3103, 0.3103, 0.125, 0.125, 0.125];
/// The tents' radii in texels of the level they blur, up to the first level, the second, ... (refitted
/// with the deeper taps from 4.10, 3.93 and 3.45: the compact deeper levels take wider tents up)
const BLOOM_TENTS: [f32; 4] = [3.44, 4.00, 4.11, 4.11];

/// A BloomEffect's threshold in tone-curve input units is 1.951 Threshold plus this: at Threshold 0 a
/// uniform area of x glows as 3.42 (x - 0.001) in a Roblox client (0.747; fixtures/tone-bloom.luau's
/// gray tiles under a BloomEffect of Intensity 1, Size 24, Threshold 0 at EV 0 and -2: 1.65 x at x
/// 0.002, 2.9 x at 0.008, 3.35 x at 0.03, 3.4 x from 0.07, where r-object's threshold of 0 gave 3.55 x).
/// Below x 0.001 the client still glows 0.6-1.1 x, which this leaves out (bloom-shape retro-threshold0:
/// fog-lit black at EV -2 reads 1 of 255 in Studio and the client, 2 in r-object before, 0 now).
const BLOOM_EFFECT_THRESHOLD_OFFSET: f32 = 0.001;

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
const GLOW_TIERS: [[f32; 5]; 3] = [
	[BLOOM_THRESHOLD, 0.8 * BUILT_IN_GLOW, 0.6, 0.0, 0.4],
	[BLOOM_THRESHOLD, 0.8 * BUILT_IN_GLOW, 0.2, 1.0, 0.0],
	[BLOOM_THRESHOLD, BUILT_IN_GLOW, BLOOM_WEIGHTING[0], 0.0, 0.0],
];

/// The built-in glow is a BloomEffect at its defaults: Intensity 1 and Size 24 (its default Threshold of 2 is
/// [`BLOOM_THRESHOLD`] within half a percent). In Studio 0.751 a BloomEffect of Intensity 1, Size 24 and Threshold 2
/// leaves the picture as it is without one: the scene board's (tools/board) `neon/red` and `neon/red-bloom`,
/// `neon/white` and `neon/white-bloom`, by day and at night, differ by under 0.003 in linear light at every distance
/// from the block. (1.3 at Size 24 and then 1.2 at Size 26 were fitted before on recordings of one picture height,
/// where the strength made up for the chain's grid of a fixed height: [`BLOOM_SIZE_HEIGHT`]. materials::LOCAL_LIGHT_WIDEN
/// and LOCAL_LIGHT_FRESNEL were fitted together with that 1.2.) The board's glowing Neon scenes chose
/// BLOOM_SIZE_HEIGHT, so their matching proves no more than the fit; the neon-ladder recording is in
/// tools/parity-page/collect.mjs FITTED_ON.
const BUILT_IN_GLOW: f32 = 1.0;
/// As a BloomEffect.Size.
const BUILT_IN_GLOW_SIZE: f32 = 24.0;

/// `R_OBJECT_TUNE_GLOW="threshold,amplitude,weighting,luminance weighting,luminance peak"` replaces the glow tier
/// below 12 a view draws, for fits.
fn tuned_glow() -> Option<[f32; 5]> {
	let values: Vec<f32> = std::env::var("R_OBJECT_TUNE_GLOW").ok()?.split(',').filter_map(|part| part.trim().parse().ok()).collect();
	values.try_into().ok()
}

/// `R_OBJECT_TUNE_BLOOM="height=1050,view=404,glow=1,size=24"`, for fits: [`BLOOM_SIZE_HEIGHT`], the height the levels
/// are counted for instead of the picture's (a picture cut from a taller view), and the built-in glow's strength and
/// Size. Keys left out keep their values.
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
	pub levels: [f32; 5],
	/// The working grid's cap on the exposed radiance
	pub cap: f32,
	/// How much the first level's downsample, and the deeper ones', weigh a texel down by its brightness
	pub weighting: [f32; 2],
	/// Each level's outer tap weight (BLOOM_TAPS)
	pub taps: [f32; 5],
	/// Each level's tent radius on the way up, in texels of the level it blurs (BLOOM_TENTS)
	pub tents: [f32; 4],
	/// How much the downsamples' weighting, and the first level's peak against the threshold, read the
	/// luminance instead of the brightest channel (0 for the brightest channel)
	pub luminance: [f32; 2],
	/// The intensity a bloom of Size 0 keeps: each pixel's own light over the threshold, without any bleed
	pub own: f32,
}

impl Bloom {
	/// The levels the chain runs: up to the last with a weight
	pub fn level_count(&self) -> usize {
		self.levels.iter().rposition(|weight| *weight > 0.0).map_or(0, |last| last + 1)
	}
}

/// The levels a bloom of BloomEffect.Size `size` keeps in a picture `height` pixels tall, and their weights:
/// log2(radius) - 0.9 of them, the last one partly, for a radius of size x height / [`BLOOM_SIZE_HEIGHT`] pixels held
/// to 6-56 (the documentation: Size "determines the radius of the bloom effect in pixels"; that it grows with the
/// picture's height is measured, BLOOM_SIZE_HEIGHT). Each level's texels are twice the one before's, in the picture's
/// pixels, so one more level doubles how far the glow reaches. Chain fits per run at a 1116 px tall picture
/// (bloom-effect, bloom-effect-size) keep 2.1 levels at Size 8, 2.67 at 12, 3.05 at 16, 3.69 at 24, 4.1 at 32, 4.46
/// at 40 and 4.9 at 56 (this gives 0.09 more than each); Size 2 and 4 draw alike there (~1.7) and 80 as 56. Whether
/// those two ends hold the radius, as here, or the Size before the height comes in is not measured: no recording
/// has a small Size in a small picture or a large one in a tall picture.
fn bloom_levels(size: f32, height: f32, amplitude: f32) -> [f32; 5] {
	if size <= 0.0 {
		return [0.0; 5];
	}
	let radius = size * height / tuned_bloom("height").unwrap_or(BLOOM_SIZE_HEIGHT);
	let count = radius.clamp(6.0, 56.0).log2() - 0.9;
	std::array::from_fn(|index| BLOOM_LEVEL_WEIGHTS[index] * (count - index as f32).clamp(0.0, 1.0) * amplitude)
}

/// The bloom a scene draws. A BloomEffect replaces the built-in bloom (bloom-effect: Intensity 0
/// removes every halo). Fitted per run with the built-in's chain: its threshold is 1.951 Threshold
/// (plus BLOOM_EFFECT_THRESHOLD_OFFSET)
/// (0.5, 0.95 and 1.5 fit 1.04, 1.87-1.88 and 2.92; at 3 only saturated sources glow and the
/// threshold trades with the weights, 5.9 with the built-in's; 1.966 before the toe's refit), its
/// levels weigh the built-in's times Intensity (levels 2-4 per unit of Intensity 1.15, 0.94, 0.64 at
/// Intensity 0.4, 1.20, 0.90, 0.65 at 1 and 1.24, 0.89, 0.66 at 2; the built-in's 1.16, 0.92, 0.64
/// then) and Size picks how many levels it keeps (bloom_levels). Several BloomEffects (in the Lighting
/// or the Camera alike) act as one of their Intensities added, their largest Size and their lowest
/// Threshold, whatever their order (bloom-combine in the capture Studio, 2026-10-17: 1 + 8 at Sizes 24
/// and 60 matched 9 at 60 exactly, 4 + 4 matched 8, Thresholds 1 and 2 matched 1, 3 and 2 matched 2,
/// Sizes 30 and 40 matched 40; a Camera's BloomEffect and ColorCorrectionEffect drew exactly as the
/// Lighting's).
///
/// At a graphics quality level (crate::quality::Quality) below 12 BloomEffects add nothing (a white
/// Neon bar's halo in the dark 0.8 studs out reads 78 of 255 at level 11 with a BloomEffect of Threshold
/// 0.8 and without, 145 with it at 12) and the built-in glow takes the level's strength (GLOW_TIERS).
pub(super) fn bloom_parameters(environment: &Environment, quality: &Quality, height: u32) -> Bloom {
	let height = tuned_bloom("view").unwrap_or(height as f32);
	let (glow, glow_size) = (tuned_bloom("glow").unwrap_or(BUILT_IN_GLOW), tuned_bloom("size").unwrap_or(BUILT_IN_GLOW_SIZE));
	let built_in = Bloom { threshold: BLOOM_THRESHOLD, levels: bloom_levels(glow_size, height, glow), cap: BLOOM_CAP, weighting: BLOOM_WEIGHTING, taps: BLOOM_TAPS, tents: BLOOM_TENTS, luminance: [0.0; 2], own: 0.0 };
	if !quality.bloom_effect || quality.glow < 2 {
		let [threshold, amplitude, weighting, luminance_weighting, luminance_peak] = match quality.glow {
			tier @ 0..=1 => tuned_glow().unwrap_or(GLOW_TIERS[tier as usize]),
			_ => GLOW_TIERS[2],
		};
		return Bloom { threshold, levels: bloom_levels(glow_size, height, amplitude), weighting: [weighting, BLOOM_WEIGHTING[1] * weighting / BLOOM_WEIGHTING[0]], luminance: [luminance_weighting, luminance_peak], ..built_in };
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
			threshold: 1.951 * threshold + BLOOM_EFFECT_THRESHOLD_OFFSET,
			levels: bloom_levels(size, height, intensity),
			own: if size > 0.0 { 0.0 } else { intensity },
			..built_in
		},
		None => built_in,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The picture height the chain's fits per run were made at
	const HEIGHT: u32 = 1116;

	fn bloom_of(effects: Vec<PostEffect>) -> Bloom {
		bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::top(), HEIGHT)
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
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).levels, [0.0; 5], "Intensity 0 removes every halo");
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).level_count(), 0);
		assert_eq!(bloom_of(Vec::new()).level_count(), 4, "the built-in bloom keeps 3.77 levels at 1116 px");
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
		let at = |level: u32| bloom_parameters(&Environment::default(), &Quality::new(level, false, true), HEIGHT);
		assert!((at(6).levels[0] / built_in.levels[0] - 0.8).abs() < 1e-5, "levels 6-11 keep 0.8 of it");
		assert_eq!(at(12).levels, built_in.levels);
	}

	/// The levels follow Size times the picture's height: the built-in glow keeps 2.31 levels in a 404 px tall picture
	/// (its glow ends 26 px from a Neon block in Studio), 3.73 at 1080 and 4.31 at 1620 (90 px), and a Size twice as
	/// large in a picture half as tall keeps the same levels (the recordings [`BLOOM_SIZE_HEIGHT`] names).
	#[test]
	fn a_taller_picture_keeps_more_levels() {
		let at = |size: f32, height: u32| bloom_parameters(&Environment { effects: vec![PostEffect::Bloom { intensity: 1.0, size, threshold: 2.0 }], ..Default::default() }, &Quality::top(), height);
		let built_in = |height: u32| bloom_parameters(&Environment::default(), &Quality::top(), height);
		for (height, levels, last) in [(404, 3, 0.31), (1080, 4, 0.73), (1620, 5, 0.31)] {
			let bloom = built_in(height);
			assert_eq!(bloom.level_count(), levels, "{height} px");
			let share = bloom.levels[levels - 1] / BLOOM_LEVEL_WEIGHTS[levels - 1];
			assert!((share - last).abs() < 0.01, "{height} px: the last level at {share}");
			assert_eq!(bloom.levels, at(24.0, height).levels);
		}
		assert_eq!(at(48.0, 540).levels, at(24.0, 1080).levels);
		assert_eq!(at(12.0, 1620).levels, at(18.0, 1080).levels);
		// the radius is held to 6-56 px: a small Size in a small picture keeps the levels of 6 px, a large one in a
		// tall picture those of 56
		assert_eq!(at(8.0, 404).levels, at(2.0, 1080).levels);
		assert_eq!(at(56.0, 2160).levels, at(56.0, 1080).levels);
	}

	/// Below graphics quality level 12 a BloomEffect adds nothing and the built-in glow takes the level's tier:
	/// weaker, its weighting reading the luminance (6-11) and its peak too (1-5); from 12 as without a level.
	#[test]
	fn a_quality_level_picks_its_glow() {
		let effect = vec![PostEffect::Bloom { intensity: 1.0, size: 24.0, threshold: 0.8 }];
		let at = |level: u32, effects: Vec<PostEffect>| bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::new(level, false, true), HEIGHT);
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
