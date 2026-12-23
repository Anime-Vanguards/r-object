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
//! how many levels it keeps follows the bloom's Size times the square root of the picture's area
//! ([`bloom_levels`]): a larger picture of the same scene keeps more levels, so its glow is wider in pixels and
//! stronger beside the source.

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
/// The picture size, √(width x height) in pixels, at which a bloom's Size counts as it is: the levels a bloom keeps
/// follow Size x √(width x height) / this ([`bloom_levels`]). Measured on Studio 0.751 pictures taken through its
/// public API, the glow beside a white Neon block in linear light by distance from its edge: in a 644 x 404 view
/// (the scene board's `color/rgb-*-neon` against the same scenes with a plain part, and `neon/white-night`) it is 1.35 at
/// 1-2 px, 0.50 at 5-6, 0.11 at 10-12 and ends 26 px out; in a 2880 x 1620 one (studio-harness
/// `3d-surface/neon-ladder/2026-12-17-023450-0262b3`) 4.95 at 2 px, 2.07 at 10, 0.94 at 20, 0.23 at 40 and ends
/// 90 px out. The chain on a grid of one fixed height, as before, gave 2.77 / 0.73 / 0.11 and an end 18 px out at
/// the first and a glow a third as wide as Studio's at the second (rms of the log error against Studio's profile
/// 0.71 and 2.89). It follows the area, not the height: the same white Neon cube at night in a 1284 x 404 view
/// (the board's side set `neon-sizes`, recorded with our own automation tool; Studio's takes of the board's 40 Neon
/// scenes fall within that tool's own spread) glows as a height rule would draw it at 571 px, 404 x √2: 0.50 % of
/// the pixels within 32 px of the cube 3 or more of 255 off counted at 571, 3.73 % at 404 (the height), 5.29 % at 808
/// (the width). Drawn by r-object against the board's 14 glowing Neon scenes (644 x 404) and the side set's nine
/// (views of 1284 x 764, 1924 x 1124 and 1284 x 404, the cube and BloomEffects of Size 8 and 56), the share of
/// those pixels off by 3 or more is lowest at 1335: 0.94 % and 0.57 % (1.00 / 0.58 at 1340, 0.99 / 0.81 at 1325,
/// 2.05 / 1.88 at 1300), and the glow is neither brighter nor darker than Studio's at any size, under 0.03 in
/// linear light on average.
const BLOOM_SIZE_SCALE: f32 = 1335.0;
/// Each level's full weight, first to last: on the way up a level adds the coarser one (upsampled
/// bilinearly, then blurred by a tent of BLOOM_TENTS texels) to its own texels times its weight. The
/// built-in bloom kept log2(24) - 0.9 = 3.68 levels when they were fitted, the fourth at 0.685 of its weight
/// (bloom_levels): inside large sources they add up to 3.76 x the excess (neon-slabs-bloom: the weaker channels
/// inside saturated panels, 3.4-3.85; at 3.88 they read 3 of 255 over Studio's); the first fades
/// within ~3 px of a source's edge, the fourth ends the halo ~52 px out (bloom-wide, bloom-kernel).
/// Refitted with the deeper levels' taps (BLOOM_TAPS) on the halo metric of the whole bloom set
/// (0.940, 1.140, 0.943, 0.978 and 1.060 before).
/// The fifth weight and its tent are fitted together on the widest halos (bloom_levels).
const BLOOM_LEVEL_WEIGHTS: [f32; 5] = [0.986, 1.010, 1.037, 1.056, 0.970];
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
/// With flat texels preserved on the way down, the widest tent at 4.24 spread too much light
/// into the tail. At 4.20 the mean error over the 128 pixels left of the slab in the offline
/// model falls from 1.61 to 0.86 at Intensity 3 and 0.71 to 0.45 at Threshold 0.5 (bloom_levels).
const BLOOM_TENTS: [f32; 4] = [3.44, 4.00, 4.11, 4.20];

/// A BloomEffect's threshold in tone-curve input units is 1.951 Threshold plus this: at Threshold 0 a
/// uniform area of x glows as 3.42 (x - 0.001) in a Roblox client (0.747; fixtures/tone-bloom.luau's
/// gray tiles under a BloomEffect of Intensity 1, Size 24, Threshold 0 at EV 0 and -2: 1.65 x at x
/// 0.002, 2.9 x at 0.008, 3.35 x at 0.03, 3.4 x from 0.07, where r-object's threshold of 0 gave 3.55 x).
/// Below x 0.001 the client still glows 0.6-1.1 x, which this leaves out (bloom-shape retro-threshold0:
/// fog-lit black at EV -2 reads 1 of 255 in Studio and the client, 2 in r-object before, 0 now).
/// Refitted from 0.001 on the same tiles once the downsamples kept a uniform area's value (bloom.wgsl fs_down):
/// at EV -2 the client's grays 16 and 32 show 2.1 and 12.8 of 255, r-object's 2.0 and 13.8 at 0.001, 2.0 and 13.0
/// from 0.0013 to 0.0015, and 1.4 and 12.9 at 0.0016.
const BLOOM_EFFECT_THRESHOLD_OFFSET: f32 = 0.0014;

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
/// where the strength made up for the chain's grid of a fixed height: [`BLOOM_SIZE_SCALE`]. materials::LOCAL_LIGHT_FRESNEL
/// was fitted together with that 1.2.) The board's glowing Neon scenes and the `neon-sizes`
/// side set chose BLOOM_SIZE_SCALE, so their matching proves no more than the fit; the neon-ladder recording is in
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

/// `R_OBJECT_TUNE_BLOOM="scale=1335,view=510,glow=1,size=24"`, for fits: [`BLOOM_SIZE_SCALE`], the √(width x height)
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

/// The levels a bloom of BloomEffect.Size `size` keeps in a picture of `extent` = √(width x height) pixels, and their
/// weights: log2(radius) - 0.9 through the fourth, for a radius of size x extent / [`BLOOM_SIZE_SCALE`]
/// pixels, at most 56 (the documentation: Size "determines the radius of the bloom effect in pixels"; that it grows
/// with the picture's size is measured, BLOOM_SIZE_SCALE). Each level's texels are twice the one before's, in the
/// picture's pixels, so one more level doubles how far the glow reaches. Chain fits per run at 1644 x 1116 (bloom-effect,
/// bloom-effect-size) keep 2.1 levels at Size 8, 2.67 at 12, 3.05 at 16, 3.69 at 24, 4.1 at 32, 4.46 at 40 and 4.9 at
/// 56. Size 80 draws as 56. However small the radius, one whole level stays:
/// beside a cyan Neon cube under a BloomEffect of Size 8 and Threshold 0.8 in a 644 x 404
/// view (a 3 px radius: the scene board's `neon/bloom-1-8-0.8`, recorded with our own automation tool) the light is 1.74
/// at 0-1 px out, 0.73 at 1-2, 0.31 at 2-3 and the floor's own 0.20 from 3 px on, as one level gives (1.88 / 0.80 / 0.33 /
/// 0.20); 0.71 of one gives 1.46 / 0.64 / 0.29, and the radius held at 6 px, as before, reached 12 px. The same recording tool's
/// takes of a 2-stud Neon block in a 196 x 236 picture (the board's side set `neon-tiny`, a 3.9 px radius) read 181, 16, 12, 9 of
/// 255 in blue at 1-4 px past its edge, one level 181, 22, 17, 12, the 6 px radius 219, 159, 135, 108. On main 6a9d6486 the board's
/// 15 scenes under 6 px, pixels past its floor with 6 px and with one level: neon/fuzz-20 91.20 -> 6.90 %, bloom-1-8-0.8 18.46 ->
/// 1.49, post/fuzz-12 4.86 -> 1.97, neon/fuzz-11 4.05 -> 1.26, fuzz-28 2.10 -> 1.00, post/bloom-2-8-1.5 4.00 -> 3.32, neon/fuzz-12
/// 2.12 -> 1.54, post/fuzz-26 1.25 -> 0.79, neon/fuzz-21 4.70 -> 4.25, fuzz-10 0.84 -> 0.49, the other five unchanged; the 236
/// scenes matching there, scored with the board's own inputs, all still match. Unmodified Studio in Edit mode, two takes each of
/// three of those scenes in the same view, agrees with that tool's takes, and against them the share past the floor is, with
/// 6 px and with one level: neon/bloom-1-8-0.8 18.43 -> 1.28 %, post/bloom-2-8-1.5 4.00 -> 3.32, neon/fuzz-20 91.20 -> 6.87.
///
/// The fifth level fades in from the end of the fourth to the radius limit. On the white Neon slab in Studio
/// 0.751.630.7511057 (3d-light/audit-bloomeffect-bloomeffect-{threshold-2,size-56}, 2880 x 1620), a logarithmic
/// ramp gave too much light at a radius of 38.8 px and too little at the limit. Fitting the weight and tent on
/// the slab's edge profile, a ramp in the square root of the radius fits closer than a straight or logarithmic
/// one. In an offline model of the chain the mean error along that row falls from 1.41 to 0.40 and 2.33 to
/// 0.90 of 255. On the other slab profiles, intensity-0-4, intensity-3 and threshold-0-5, the errors fall
/// from 1.28 to 0.40, 1.93 to 1.51 and 1.40 to 0.54.
/// Whether the 56 px end holds the radius, as here, or the Size before the picture's size comes in
/// is not measured.
fn bloom_levels(size: f32, extent: f32, amplitude: f32) -> [f32; 5] {
	if size <= 0.0 {
		return [0.0; 5];
	}
	let radius = (size * extent / tuned_bloom("scale").unwrap_or(BLOOM_SIZE_SCALE)).min(56.0);
	let fifth_start = 2.0_f32.powf(4.0 + 0.9);
	let count = if radius > fifth_start {
		4.0 + (radius.sqrt() - fifth_start.sqrt()) / (56.0_f32.sqrt() - fifth_start.sqrt())
	} else {
		(radius.log2() - 0.9).max(1.0)
	};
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
pub(super) fn bloom_parameters(environment: &Environment, quality: &Quality, width: u32, height: u32) -> Bloom {
	let extent = tuned_bloom("view").unwrap_or((width as f32 * height as f32).sqrt());
	let (glow, glow_size) = (tuned_bloom("glow").unwrap_or(BUILT_IN_GLOW), tuned_bloom("size").unwrap_or(BUILT_IN_GLOW_SIZE));
	let built_in = Bloom { threshold: BLOOM_THRESHOLD, levels: bloom_levels(glow_size, extent, glow), cap: BLOOM_CAP, weighting: BLOOM_WEIGHTING, taps: BLOOM_TAPS, tents: BLOOM_TENTS, luminance: [0.0; 2], own: 0.0 };
	if !quality.bloom_effect || quality.glow < 2 {
		let [threshold, amplitude, weighting, luminance_weighting, luminance_peak] = match quality.glow {
			tier @ 0..=1 => tuned_glow().unwrap_or(GLOW_TIERS[tier as usize]),
			_ => GLOW_TIERS[2],
		};
		return Bloom { threshold, levels: bloom_levels(glow_size, extent, amplitude), weighting: [weighting, BLOOM_WEIGHTING[1] * weighting / BLOOM_WEIGHTING[0]], luminance: [luminance_weighting, luminance_peak], ..built_in };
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
			levels: bloom_levels(size, extent, intensity),
			own: if size > 0.0 { 0.0 } else { intensity },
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
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).levels, [0.0; 5], "Intensity 0 removes every halo");
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).level_count(), 0);
		assert_eq!(bloom_of(Vec::new()).level_count(), 4, "the built-in bloom keeps 3.71 levels at 1644 x 1116");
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

	/// The levels follow Size times √(width x height): the built-in glow keeps 2.30 levels in a 644 x 404 view (its glow
	/// ends 26 px from a Neon block in Studio), 3.82 in 1924 x 1124 and 4.38 in 2880 x 1620 (90 px); a view twice as
	/// wide keeps what one √2 times as tall and wide does, and a Size twice as large in a picture half as wide and tall
	/// the same levels (the recordings [`BLOOM_SIZE_SCALE`] names).
	#[test]
	fn a_larger_picture_keeps_more_levels() {
		let at = |size: f32, width: u32, height: u32| bloom_parameters(&Environment { effects: vec![PostEffect::Bloom { intensity: 1.0, size, threshold: 2.0 }], ..Default::default() }, &Quality::top(), width, height);
		let built_in = |width: u32, height: u32| bloom_parameters(&Environment::default(), &Quality::top(), width, height);
		for (width, height, levels, last) in [(644, 404, 3, 0.30), (1924, 1124, 4, 0.82), (2880, 1620, 5, 0.38)] {
			let bloom = built_in(width, height);
			assert_eq!(bloom.level_count(), levels, "{width} x {height}");
			let share = bloom.levels[levels - 1] / BLOOM_LEVEL_WEIGHTS[levels - 1];
			assert!((share - last).abs() < 0.01, "{width} x {height}: the last level at {share}");
			assert_eq!(bloom.levels, at(24.0, width, height).levels);
		}
		assert_ne!(at(24.0, 1288, 404).levels, at(24.0, 644, 404).levels, "a wider view glows wider");
		assert_eq!(at(24.0, 1288, 404).levels, at(24.0, 644, 808).levels);
		assert_eq!(at(48.0, 640, 360).levels, at(24.0, 1280, 720).levels);
		// a small radius keeps one whole level, whatever the Size; the radius is held to 56 px
		for (size, width, height) in [(8.0, 644, 404), (4.0, 644, 404), (1.0, 644, 404), (24.0, 96, 96)] {
			assert_eq!(at(size, width, height).levels, [BLOOM_LEVEL_WEIGHTS[0], 0.0, 0.0, 0.0, 0.0], "Size {size} at {width} x {height}");
		}
		assert_eq!(at(56.0, 3840, 2160).levels, at(56.0, 1920, 1080).levels);
	}

	/// The fifth level at the two radii of the slab recordings in bloom_levels. The first four already
	/// have their full weight there, so widening the halo only adds light from the coarsest level.
	#[test]
	fn the_widest_bloom_fades_in_up_to_the_radius_limit() {
		let at = |size| bloom_levels(size, 2160.0, 1.0);
		let narrow = at(18.0);
		let middle = at(24.0);
		let wide = at(56.0);
		assert_eq!(narrow[4], 0.0);
		assert_eq!(&middle[..4], &wide[..4]);
		assert!((middle[4] - 0.369).abs() < 0.001);
		assert!((wide[4] - 0.970).abs() < 0.001);
		assert_eq!(wide, at(80.0));
	}

	/// The second level sees 5.75 in all channels inside a capped white source at Threshold 1.
	/// Repeat one texel at all sixteen taps and read the actual shader result before the blur.
	#[test]
	fn downsampling_keeps_a_uniform_bloom_level() {
		use crate::render::{BloomUniform, DevicePipelines, HDR_FORMAT, Key, test_gpu};
		use wgpu::util::DeviceExt;

		let gpu = test_gpu();
		let pipelines = DevicePipelines::take(&gpu).0;
		let device = &gpu.device;
		let bloom = bloom_of(vec![PostEffect::Bloom { intensity: 0.4, size: 24.0, threshold: 1.0 }]);
		let params = BloomUniform { source: [1.0, bloom.threshold, bloom.cap, 0.0], footprint: [1.0, 1.0, 0.0, bloom.weighting[1]], blur: [0.0, 0.0, 0.0, bloom.taps[1]] };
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
		let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: None,
			layout: &pipelines.bloom_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&input.create_view(&Default::default())) },
				wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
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
