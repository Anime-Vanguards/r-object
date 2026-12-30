use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, OnceLock};
use anyhow::{Context, Result, bail};
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use crate::output;
use crate::scene::{self, Playback, Scene};
#[doc(hidden)]
pub use r_object_playback::video::in_playback;
pub use in_playback::{
    CameraKey, default_camera_cframe, is_default_camera_key, normalize_camera_track, track_camera,
};
use crate::render::{in_scene::ViewRequest, r_interface::no_window};
/// A world drawn around the model (`--map`, [`scene::load::Document::add_setting`]): never framed, and
/// lighting the model with its Lighting and MaterialService unless `materials_from` / `lighting_from`
/// name others.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSetting {
	/// A place file (its Workspace is drawn) or a model file (its top-level instances).
	pub file: String,
	/// The point of the map that lands on the model's origin, and a yaw in degrees turning the map
	/// about it: x, y, z, yaw.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub origin: Option<[f32; 4]>,
}

impl MapSetting {
	/// `--map-origin`'s text: x,y,z or x,y,z,yaw.
	pub fn parse_origin(text: &str) -> Result<[f32; 4]> {
		let numbers: Vec<f32> = text.split(',').map(|word| word.trim().parse::<f32>().with_context(|| format!("--map-origin: {word:?} is not a number"))).collect::<Result<_>>()?;
		match numbers[..] {
			[x, y, z] => Ok([x, y, z, 0.0]),
			[x, y, z, yaw] => Ok([x, y, z, yaw]),
			_ => bail!("--map-origin takes x,y,z or x,y,z,yaw (got {} numbers)", numbers.len()),
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoFormat {
	/// H.264 in MP4 (ffmpeg): plays everywhere, no alpha.
	#[default]
	Mp4,
	/// VP9 in WebM (ffmpeg), with alpha over a transparent background.
	Webm,
	/// GIF (ffmpeg, one palette for the clip).
	Gif,
	/// Animated PNG, written by r-object: lossless with alpha, large; what r-object writes without ffmpeg.
	Apng,
	/// One PNG per frame in `frames/`.
	Png,
}

impl VideoFormat {
	pub fn parse(text: &str) -> Result<Self> {
		Ok(match text.trim().to_ascii_lowercase().as_str() {
			"mp4" | "h264" => VideoFormat::Mp4,
			"webm" | "vp9" => VideoFormat::Webm,
			"gif" => VideoFormat::Gif,
			"apng" => VideoFormat::Apng,
			"png" | "frames" => VideoFormat::Png,
			other => bail!("--format {other:?}: mp4, webm, gif, apng or png"),
		})
	}

	/// Whether ffmpeg encodes this format (an MP4 too, where x264 is not built in).
	pub fn needs_ffmpeg(self) -> bool {
		matches!(self, VideoFormat::Mp4 | VideoFormat::Webm | VideoFormat::Gif)
	}

	#[doc(hidden)]
	pub fn file_name(self) -> &'static str {
		match self {
			VideoFormat::Mp4 => "video.mp4",
			VideoFormat::Webm => "video.webm",
			VideoFormat::Gif => "video.gif",
			VideoFormat::Apng => "video.png",
			VideoFormat::Png => "frames",
		}
	}
}

fn one() -> f32 {
	1.0
}

fn default_sheet() -> usize {
	12
}

#[doc(hidden)]
pub fn default_name() -> String {
	"video".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoJob {
	/// A model or place file, or an asset URI / id (as [`crate::job::Job::input`]).
	pub input: String,
	#[serde(default)]
	pub select: Option<String>,
	/// Output directory; `<state dir>/out/<input name>-video` when absent.
	#[serde(default)]
	pub out: Option<PathBuf>,
	/// The view drawn every frame: size, camera (an orbit is fitted once to what the whole clip
	/// draws), background, MSAA, bloom.
	pub view: ViewRequest,
	/// The view's name in the summary (`r-object render --views <name> --camera-from <out>` draws a still
	/// from the video's camera).
	#[serde(default = "default_name")]
	pub name: String,
	/// What happens when (docs/playback.md); each frame draws it at its own moment.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub playback: Option<Playback>,
	/// The file the playback is read from (loaded on the runner side when `playback` is `None`,
	/// keeping large recordings off the HTTP request body; also recorded in `summary.json`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub playback_file: Option<PathBuf>,
	/// CLI overrides (`--emit`, `--enable`, `--disable`, `--set`, `--tween`, `--parent`, salt) merged
	/// on top of `playback_file` (or `playback`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub playback_overlay: Option<Playback>,
	/// The first frame's moment, seconds after the playback's start.
	#[serde(default)]
	pub start: f32,
	/// Seconds of the playback drawn from `start`.
	pub duration: f32,
	/// Frames per second of video.
	pub fps: f32,
	/// The speed the video plays the effect at: 0.25 shows `duration` four times slower.
	#[serde(default = "one")]
	pub speed: f32,
	/// Exactly these moments, seconds after the playback's start, one frame each in order, in place of
	/// `start` + `duration` at `fps` (the video still plays at `fps`): stills taken at their own times.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub times: Option<Vec<f32>>,
	/// Degrees an orbit camera turns about what it frames over the clip (360: once round).
	#[serde(default)]
	pub orbit: f32,
	#[serde(default)]
	pub format: VideoFormat,
	/// Moments on the contact sheet (0: none).
	#[serde(default = "default_sheet")]
	pub sheet: usize,
	#[serde(default)]
	pub materials_from: Option<String>,
	#[serde(default)]
	pub lighting_from: Option<String>,
	/// Another file's world drawn around the model, never framed (MapSetting).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub map: Option<MapSetting>,
	/// The orbit frames this box (min, max) instead of what the clip draws.
	#[serde(default)]
	pub frame: Option<[[f32; 3]; 2]>,
	/// The orbit frames what is at or under this instance over the clip.
	#[serde(default)]
	pub focus: Option<String>,
	/// ffmpeg's executable (the client's: a service may run with another PATH); [`find_ffmpeg`] when
	/// absent, an animated PNG when there is none.
	#[serde(default)]
	pub ffmpeg: Option<PathBuf>,
	/// A moving camera, in place of the view's: each key from its moment until the update before the
	/// next, then on to it as a part's motion goes (the first before its own: [`track_camera`]), as a
	/// recording's game camera moved (r-engine's `camera.json`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub camera_track: Option<Vec<CameraKey>>,
	/// Keep a leading engine-default camera key at `t = 0` in `camera_track` (by default it is
	/// skipped when a later key exists, because `r-engine` records Roblox's default `(0, 20, 20)` camera
	/// at frame 0 before scripts position `CurrentCamera`).
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub keep_default_camera: bool,
	/// Through the service: the sheet's moments drawn first, and the result sent back once `sheet.png`
	/// is written (the clip itself finished after it: [`run_with`]).
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub sheet_first: bool,
	/// Other files made from the same frames while the clip encodes ([`VideoCopy`]): an MP4 clip's.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub copies: Vec<VideoCopy>,
	/// An MP4 encoded by the GPU's hardware encoder in the process ([`crate::nvenc`]) at this quality and
	/// ceiling, in place of x264; the clip fails where there is none.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub nvenc: Option<crate::nvenc::Rate>,
	/// The folder a relative local path in the input's content is read from (as
	/// [`crate::job::Job::relative_to`]).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub relative_to: Option<PathBuf>,
}

/// A file ffmpeg makes from the clip's frames as they are drawn (the NV12 the clip's encoder takes),
/// its arguments between that input and the file: a smaller copy to share without decoding the clip
/// again once it is written (a 4K clip's: ready with the clip, where encoding it after took 2.4-7.8 s).
/// The file's extension names the container.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VideoCopy {
	pub file: PathBuf,
	#[serde(default)]
	pub args: Vec<String>,
}

/// What became of a [`VideoCopy`]: written, or why not, and how long the clip waited for it once its
/// own file was done.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyResult {
	pub file: PathBuf,
	pub written: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
	pub waited_ms: f64,
}

fn effective_camera_track(job: &VideoJob) -> Option<Vec<CameraKey>> {
	job.camera_track.as_ref().filter(|track| !track.is_empty()).map(|track| normalize_camera_track(track.clone(), job.keep_default_camera).0)
}

/// The job's playback (loaded from `playback_file` when not supplied inline, with any CLI overlay
/// merged in), watched through its camera track when it has one (Studio updates only the emitters
/// that camera could draw: [`scene::playback::ViewerKey`]).
#[doc(hidden)]
pub fn watched(job: &VideoJob) -> Result<Playback> {
	let track = effective_camera_track(job);
	watched_with(job, track.as_deref())
}

/// [`watched`] through `track`, as [`normalize_camera_track`] orders it.
#[doc(hidden)]
pub fn watched_with(job: &VideoJob, track: Option<&[CameraKey]>) -> Result<Playback> {
	let mut playback = Playback::resolve_source(job.playback.as_ref(), job.playback_file.as_deref(), job.playback_overlay.as_ref(), None)?.unwrap_or_default();
	if let Some(track) = track.filter(|track| !track.is_empty() && playback.viewer.is_empty()) {
		let aspect = job.view.width.max(1) as f32 / job.view.height.max(1) as f32;
		playback.viewer = track.iter().map(|key| scene::playback::ViewerKey { at: key.at, cframe: key.cframe, fov: key.fov, aspect }).collect();
	}
	// a clip from one camera: its trails space their points by the distance from it
	if playback.viewer.is_empty() && playback.trail_eye.is_none() {
		playback.trail_eye = job.view.camera.fixed_eye();
	}
	Ok(playback)
}

/// A moment on the contact sheet.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
	pub time: f32,
	pub frame: usize,
	pub particles: usize,
}

/// How bright one encoded frame is (a summary's `frameStats`, one per frame), plus per-frame
/// timing breakdowns when `R_OBJECT_PROFILE` is set so default `summary.json` stays deterministic across
/// runs. Measured on the pixels the encoder takes, after the tone curve and every post effect: an
/// MP4's BT.709 NV12 as the video decodes it (luma from each pixel's Y, in steps of 1/219; red,
/// green and blue with its 2 x 2 block's chroma), any other format's RGBA, both over black where
/// the background is transparent.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FrameStats {
	/// The frame's moment (seconds of the playback, to four places) and index.
	pub time: f64,
	pub frame: usize,
	/// Pixels whose red, green and blue are all 230 or more of 255.
	pub near_white: u64,
	/// Pixels whose Rec.709 luma is 0.8 or more.
	pub bright: u64,
	/// The mean Rec.709 luma, 0-1, to four places.
	pub luma: f64,
	/// CPU time advancing playback state, extracting the scene, and stepping trails/beams (ms; `R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub playback_ms: Option<f64>,
	/// CPU time stepping particle birth history and simulating live particles (ms; `R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub particle_ms: Option<f64>,
	/// Number of 60 Hz Rate emission substeps evaluated across emitters for this frame (`R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub particle_substeps: Option<u64>,
	/// Environment/key preparation plus `Renderer::prepare` time for this frame (ms; `R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub prepare_ms: Option<f64>,
	/// GPU command encoding and submission time for this frame (ms; `R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub draw_ms: Option<f64>,
	/// GPU readback wait time for this frame (ms; `R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub readback_ms: Option<f64>,
	/// True when frame reuse copied the previous frame's pixels without redrawing (`R_OBJECT_PROFILE`).
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub repeated: bool,
}

/// A frame's pixels measured ([`FrameStats`] without its moment).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[doc(hidden)]
pub struct Brightness {
	#[doc(hidden)]
	pub near_white: u64,
	#[doc(hidden)]
	pub bright: u64,
	#[doc(hidden)]
	pub luma: f64,
}

/// A near-white pixel's red, green and blue are all at least this (8-bit display values).
const NEAR_WHITE: u32 = 230;

/// Rec.709 luma weights in ten-thousandths (red, green, blue), and 0.8 of their full 255 x 10,000.
const LUMA_WEIGHTS: [u32; 3] = [2126, 7152, 722];
const BRIGHT_LUMA: u32 = 2_040_000;

/// Limited-range BT.709 Y (16-235): the least at luma 0.8 ((192 - 16) / 219 = 0.804; 191's 0.799),
/// and the least whose decoded red, green and blue can all be 229.5 or more (Y decodes to their
/// Rec.709 mean: 213 to 229.4, 214 to 230.5).
const BRIGHT_Y: u8 = 192;
const NEAR_WHITE_Y: u8 = 214;

/// An RGBA frame's brightness, each pixel over black by its alpha as MP4 flattens a transparent
/// background (`(c * a + 127) / 255`, the colour itself at alpha 255).
#[doc(hidden)]
pub fn rgba_brightness(rgba: &[u8]) -> Brightness {
	let (pixels, _) = rgba.as_chunks::<4>();
	let (mut near_white, mut bright, mut sum) = (0u64, 0u64, 0u64);
	// u32 sums of 1,024 pixels' luma (at most 2,550,000 each) cannot overflow
	for block in pixels.chunks(1024) {
		let (mut white, mut lit, mut total) = (0u32, 0u32, 0u32);
		for &[red, green, blue, alpha] in block {
			// (c * a + 127) / 255 without a division: c * a / 255 rounded (never a half)
			let over = |value: u8| {
				let scaled = value as u32 * alpha as u32 + 128;
				(scaled + (scaled >> 8)) >> 8
			};
			let (red, green, blue) = (over(red), over(green), over(blue));
			let luma = red * LUMA_WEIGHTS[0] + green * LUMA_WEIGHTS[1] + blue * LUMA_WEIGHTS[2];
			total += luma;
			lit += (luma >= BRIGHT_LUMA) as u32;
			white += (red.min(green).min(blue) >= NEAR_WHITE) as u32;
		}
		(near_white, bright, sum) = (near_white + white as u64, bright + lit as u64, sum + total as u64);
	}
	Brightness { near_white, bright, luma: sum as f64 / (pixels.len().max(1) as f64 * 2_550_000.0) }
}

/// A limited-range BT.709 NV12 frame's brightness (`width` x `height`, even): luma from Y, near white
/// decoded with the chroma of each pixel's 2 x 2 block.
#[doc(hidden)]
pub fn nv12_brightness(nv12: &[u8], width: usize, height: usize) -> Brightness {
	let pixels = width * height;
	if width == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) || nv12.len() < pixels + pixels / 2 {
		return Brightness::default();
	}
	let (luma, chroma) = nv12.split_at(pixels);
	// bands of rows, on the thread pool unless a clip's own thread measures: whole-number sums, so the same
	// however the rows are split
	const BAND: usize = 64;
	let measure = |(band, rows): (usize, &[u8])| {
		let (mut sum, mut bright, mut near_white) = (0u64, 0u64, 0u64);
		for (offset, line) in rows.chunks_exact(width).enumerate() {
			let row = band * BAND + offset;
			let pairs = &chroma[row / 2 * width..(row / 2 + 1) * width];
			let (total, lit, white) = row_levels(line, pairs);
			(sum, bright, near_white) = (sum + total, bright + lit, near_white + white);
		}
		(sum, bright, near_white)
	};
	let add = |a: (u64, u64, u64), b: (u64, u64, u64)| (a.0 + b.0, a.1 + b.1, a.2 + b.2);
	let (sum, bright, near_white) = if crate::par::spread(0, usize::MAX) {
		luma.par_chunks(width * BAND).enumerate().map(measure).reduce(|| (0, 0, 0), add)
	} else {
		luma.chunks(width * BAND).enumerate().map(measure).fold((0, 0, 0), add)
	};
	let mean = sum as f64 / pixels as f64;
	Brightness { near_white, bright, luma: ((mean - 16.0) / 219.0).clamp(0.0, 1.0) }
}

/// A row of luma's sum (each pixel within 16-235), its pixels at least [`BRIGHT_Y`] and those near white
/// ([`near_white_yuv`] with the row's chroma `pairs`; only pixels light enough are decoded).
#[doc(hidden)]
pub fn row_levels_plain(line: &[u8], pairs: &[u8], from: usize) -> (u64, u64, u64) {
	let (mut total, mut lit, mut white) = (0u64, 0u64, 0u64);
	for (column, &y) in line.iter().enumerate().skip(from) {
		total += y.clamp(16, 235) as u64;
		lit += (y >= BRIGHT_Y) as u64;
		white += (y >= NEAR_WHITE_Y && near_white_yuv(y, pairs[column & !1], pairs[column | 1])) as u64;
	}
	(total, lit, white)
}

/// [`row_levels_plain`] sixteen pixels at a time: a 1440p frame's 3.7 million took 1.25 ms one by one on
/// the thread that hands the frame to the encoder, a third of that thread's time.
#[cfg(target_arch = "x86_64")]
#[doc(hidden)]
pub fn row_levels(line: &[u8], pairs: &[u8]) -> (u64, u64, u64) {
	use std::arch::x86_64::*;
	let blocks = line.len() / 16;
	let mut white = 0u64;
	// SAFETY: SSE2 is part of x86_64; each load reads 16 bytes inside `line`
	let (total, lit) = unsafe {
		let (zero, one) = (_mm_setzero_si128(), _mm_set1_epi8(1));
		let (low, high) = (_mm_set1_epi8(16), _mm_set1_epi8(235u8 as i8));
		let (bright, light) = (_mm_set1_epi8(BRIGHT_Y as i8), _mm_set1_epi8(NEAR_WHITE_Y as i8));
		let (mut total, mut lit) = (zero, zero);
		for block in 0..blocks {
			let pixels = _mm_loadu_si128(line.as_ptr().add(block * 16).cast());
			total = _mm_add_epi64(total, _mm_sad_epu8(_mm_min_epu8(_mm_max_epu8(pixels, low), high), zero));
			// unsigned y >= level: the larger of the two is y
			let is_bright = _mm_cmpeq_epi8(_mm_max_epu8(pixels, bright), pixels);
			lit = _mm_add_epi64(lit, _mm_sad_epu8(_mm_and_si128(is_bright, one), zero));
			let mut is_light = _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_max_epu8(pixels, light), pixels)) as u32;
			while is_light != 0 {
				let column = block * 16 + is_light.trailing_zeros() as usize;
				white += near_white_yuv(line[column], pairs[column & !1], pairs[column | 1]) as u64;
				is_light &= is_light - 1;
			}
		}
		let lanes = |sums: __m128i| _mm_cvtsi128_si64(sums) as u64 + _mm_cvtsi128_si64(_mm_unpackhi_epi64(sums, sums)) as u64;
		(lanes(total), lanes(lit))
	};
	let rest = row_levels_plain(line, pairs, blocks * 16);
	(total + rest.0, lit + rest.1, white + rest.2)
}

#[cfg(not(target_arch = "x86_64"))]
#[doc(hidden)]
pub fn row_levels(line: &[u8], pairs: &[u8]) -> (u64, u64, u64) {
	row_levels_plain(line, pairs, 0)
}

/// Whether a limited-range BT.709 pixel decodes to red, green and blue all at least 229.5 of 255
/// (the inverse of the NV12 conversion's matrix).
fn near_white_yuv(y: u8, u: u8, v: u8) -> bool {
	// grey, as most of a white flash is
	if u == 128 && v == 128 {
		return y >= NEAR_WHITE_Y;
	}
	let luma = (y as f32 - 16.0) * (255.0 / 219.0);
	let blue = luma + (u as f32 - 128.0) * (255.0 * 1.8556 / 224.0);
	let red = luma + (v as f32 - 128.0) * (255.0 * 1.5748 / 224.0);
	let green = (luma - 0.2126 * red - 0.0722 * blue) / 0.7152;
	let least = NEAR_WHITE as f32 - 0.5;
	red >= least && green >= least && blue >= least
}

/// `value` to four places.
#[doc(hidden)]
pub fn four_places(value: f64) -> f64 {
	(value * 10_000.0).round() / 10_000.0
}

/// The summary's frames line: the frame with the most near-white pixels and the one with the highest
/// mean luma, the moments a hit frame should be.
#[doc(hidden)]
pub fn frames_line(frames: &[FrameStats], pixels: u64) -> Option<String> {
	let share = |count: u64| format!("{:.2} %", count as f64 * 100.0 / pixels.max(1) as f64);
	let lightest = frames.iter().max_by(|a, b| a.luma.total_cmp(&b.luma).then(b.frame.cmp(&a.frame)))?;
	let luma = format!("mean luma peaks at {:.2} s (frame {}, {:.3}, {} bright)", lightest.time, lightest.frame, lightest.luma, share(lightest.bright));
	match frames.iter().filter(|frame| frame.near_white > 0).max_by(|a, b| a.near_white.cmp(&b.near_white).then(b.frame.cmp(&a.frame))) {
		Some(whitest) => Some(format!("frames: near white peaks at {:.2} s (frame {}, {} of pixels), {luma}", whitest.time, whitest.frame, share(whitest.near_white))),
		None => Some(format!("frames: no near-white pixel in any frame, {luma}")),
	}
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStats {
	/// The parts, ParticleEmitters (the legacy effects' among them), beams and trails in the world in
	/// any frame, each counted once (`Census`): an effect a playback parents in after the first frame
	/// counts too.
	pub parts: usize,
	pub emitters: usize,
	pub beams: usize,
	pub trails: usize,
	/// The most particles a frame drew, and that frame's moment.
	pub particles_max: usize,
	pub particles_max_at: f32,
	/// Frames that drew no particle while the scene has emitters (an effect not started or over).
	pub frames_without_particles: usize,
	pub missing: Vec<String>,
	/// When some of `missing` need a Roblox account, what to do (`RenderStats::account`).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub account: Option<String>,
	/// Local files hashed in full because their volume provided no trusted OS change token
	/// (docs/local-files.md).
	pub untrusted_stamp_hashes: usize,
}

/// The parts, ParticleEmitters, beams and trails a clip's frames hold, each counted once however many
/// frames it is in. Frames' scenes are extracted from documents of their own (a file read again names
/// its instances anew), so an instance is known by its path and its place among those of that path,
/// as `crate::lint::Motion` knows emitters.
#[derive(Default)]
#[doc(hidden)]
pub struct Census {
	parts: Copies,
	emitters: Copies,
	beams: Copies,
	trails: Copies,
}

impl Census {
	#[doc(hidden)]
	pub fn add(&mut self, scene: &Scene) {
		self.add_after(scene, None);
	}

	/// [`Census::add`] of the frame after `last`'s, both counted here: a kind whose paths are the last
	/// frame's in the same order adds nothing (a map clip hashed its 2,100 part paths every frame, 0.55 ms).
	#[doc(hidden)]
	pub fn add_after(&mut self, scene: &Scene, last: Option<&Scene>) {
		fn paths<'a, T: 'a>(items: &'a [T], path: fn(&T) -> &str) -> impl Iterator<Item = &'a str> + Clone {
			items.iter().map(path)
		}
		fn add<'a, T: 'a>(copies: &mut Copies, items: &'a [T], last: Option<&'a [T]>, path: fn(&T) -> &str) {
			if !last.is_some_and(|last| last.len() == items.len() && paths(last, path).eq(paths(items, path))) {
				copies.add(paths(items, path));
			}
		}
		add(&mut self.parts, &scene.parts, last.map(|last| &last.parts[..]), |part| part.path.as_str());
		add(&mut self.emitters, &scene.particles, last.map(|last| &last.particles[..]), |emitter| emitter.path.as_str());
		add(&mut self.beams, &scene.beams, last.map(|last| &last.beams[..]), |beam| beam.path.as_str());
		add(&mut self.trails, &scene.trails, last.map(|last| &last.trails[..]), |trail| trail.path.as_str());
	}

	/// (parts, emitters, beams, trails)
	#[doc(hidden)]
	pub fn counts(&self) -> (usize, usize, usize, usize) {
		(self.parts.count(), self.emitters.count(), self.beams.count(), self.trails.count())
	}
}

/// Instances by path: the most of one path a frame held (copies, same-named siblings).
#[derive(Default)]
struct Copies(HashMap<String, usize, foldhash::fast::RandomState>);

impl Copies {
	fn add<'a>(&mut self, paths: impl Iterator<Item = &'a str>) {
		let mut frame: HashMap<&str, usize, foldhash::fast::RandomState> = Default::default();
		for path in paths {
			*frame.entry(path).or_default() += 1;
		}
		for (path, copies) in frame {
			match self.0.get_mut(path) {
				Some(most) => *most = (*most).max(copies),
				None => {
					self.0.insert(path.to_owned(), copies);
				}
			}
		}
	}

	fn count(&self) -> usize {
		self.0.values().sum()
	}
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTimings {
	/// Reading the input and its first scene.
	pub load_ms: f64,
	/// Fitting the camera to what the clip draws; the warm runs beside it.
	pub framing_ms: f64,
	/// Fetching the clip's files not yet on disk ahead of its frames.
	pub warm_ms: f64,
	/// Preparing and submitting every frame, including waits for the bounded output queue.
	pub render_ms: f64,
	/// Draining the remaining readbacks and encoder after the last frame was submitted.
	pub encode_ms: f64,
	pub sheet_ms: f64,
	pub total_ms: f64,
	/// Preparing and submitting per frame, on average; `total_ms` also includes the output tail.
	pub frame_ms: f64,
}

/// Accumulated output stages; waits overlap the producer and encoder's work.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputProfile {
	pub scene_wait_ms: f64,
	/// Uploading each frame's GUI images (found ahead by the GUI stage), while earlier frames draw.
	pub gui_upload_ms: f64,
	/// Waiting for the GPU memory a frame's targets add ([`GpuGate`])
	pub gpu_wait_ms: f64,
	pub prepare_ms: f64,
	pub draw_ms: f64,
	pub readback_ms: f64,
	pub thumbnail_ms: f64,
	pub encoder_wait_ms: f64,
	pub pipe_ms: f64,
	pub flatten_ms: f64,
	/// Measuring each frame's brightness (`frameStats`), after its pixels went to the encoder.
	pub measure_ms: f64,
	/// Waiting for the clip's sound once its frames were encoded, and putting it in the clip's file and its
	/// copies' ([`crate::audio`]).
	pub audio_ms: f64,
	/// Making the sound beside the frames: the log read, its assets fetched and decoded, the mix encoded.
	pub audio_made_ms: f64,
	/// Frames that were the frame before's image again ([`same_scene`]): not drawn (drawn and compared
	/// with `R_OBJECT_FRAME_REUSE=check`).
	pub repeated: usize,
}

/// ffmpeg's executable: `R_OBJECT_FFMPEG`, else the first on PATH, else winget's (Gyan.FFmpeg) install.
pub fn find_ffmpeg() -> Option<PathBuf> {
	if let Some(path) = std::env::var_os("R_OBJECT_FFMPEG").map(PathBuf::from).filter(|path| path.is_file()) {
		return Some(path);
	}
	let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
	if let Some(found) = std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join(name)).find(|path| path.is_file())) {
		return Some(found);
	}
	let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?.join("Microsoft").join("WinGet");
	if local.join("Links").join(name).is_file() {
		return Some(local.join("Links").join(name));
	}
	let packages = std::fs::read_dir(local.join("Packages")).ok()?;
	for package in packages.flatten().filter(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase().contains("ffmpeg")) {
		for build in std::fs::read_dir(package.path()).into_iter().flatten().flatten() {
			let candidate = build.path().join("bin").join(name);
			if candidate.is_file() {
				return Some(candidate);
			}
		}
	}
	None
}

/// The encoders an ffmpeg has (`ffmpeg -encoders`): asked once per executable, and kept on disk
/// (`<state dir>/ffmpeg/<path, size and time of the executable>.txt`) for every process after,
/// until ffmpeg itself changes (a launch each, 15-55 ms; the 2.76 s one once seen was the network
/// lookup [`crate::output::work_from`] explains, paid by every ffmpeg the service started).
#[doc(hidden)]
pub fn ffmpeg_encoders(ffmpeg: &Path) -> Result<Arc<String>> {
	static KNOWN: OnceLock<Mutex<std::collections::HashMap<PathBuf, Arc<String>>>> = OnceLock::new();
	let known = KNOWN.get_or_init(Default::default);
	if let Some(listed) = known.lock().get(ffmpeg) {
		return Ok(listed.clone());
	}
	let file = ffmpeg_list_file(ffmpeg);
	if let Some(listed) = file.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).filter(|text| text.contains("libx264") || text.contains("Encoders:")) {
		let listed = Arc::new(listed);
		known.lock().insert(ffmpeg.to_path_buf(), listed.clone());
		return Ok(listed);
	}
	let mut command = Command::new(ffmpeg);
	r_object_assets::hide_api_key(&mut command);
	command.args(["-hide_banner", "-encoders"]).stdin(Stdio::null());
	no_window(&mut command);
	let output = command.output().with_context(|| format!("running {}", ffmpeg.display()))?;
	let listed = Arc::new(String::from_utf8_lossy(&output.stdout).into_owned());
	if output.status.success()
		&& let Some(file) = file
	{
		if let Some(parent) = file.parent() {
			let _ = std::fs::create_dir_all(parent);
		}
		let _ = crate::output::write_atomic(&file, listed.as_bytes());
	}
	known.lock().insert(ffmpeg.to_path_buf(), listed.clone());
	Ok(listed)
}

/// Where an ffmpeg's encoder list is kept: named by its path, size and modification time.
fn ffmpeg_list_file(ffmpeg: &Path) -> Option<PathBuf> {
	use std::hash::{Hash, Hasher};
	let metadata = std::fs::metadata(ffmpeg).ok()?;
	let modified = metadata.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
	let mut hasher = std::collections::hash_map::DefaultHasher::new();
	(ffmpeg, metadata.len(), modified).hash(&mut hasher);
	Some(output::state_dir().join("ffmpeg").join(format!("{:016x}.txt", hasher.finish())))
}

/// Readies the ffmpeg clips would use, off the caller's thread: its encoder list (from disk, else
/// asked), and one short run of it, so the first clip's encoder starts from an executable already
/// read in. Once a process: the render service does this when it is told a clip is coming
/// (`r-object service warm`), not as it starts, since many a service never encodes a clip; a clip that
/// comes unannounced starts its encoder while its input loads.
pub fn warm_ffmpeg() {
	static ONCE: std::sync::Once = std::sync::Once::new();
	ONCE.call_once(|| {
		std::thread::Builder::new()
			.name("r-object-ffmpeg-warm".into())
			.spawn(|| {
				let Some(ffmpeg) = find_ffmpeg() else { return };
				let _ = ffmpeg_encoders(&ffmpeg);
				let mut command = Command::new(&ffmpeg);
				r_object_assets::hide_api_key(&mut command);
				command.args(["-hide_banner", "-version"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
				no_window(&mut command);
				let _ = command.status();
			})
			.ok();
	});
}

/// The encoder a format takes from what an ffmpeg has, best first.
#[doc(hidden)]
pub fn pick_encoder(format: VideoFormat, listed: &str) -> Option<&'static str> {
	let has = |name: &str| listed.lines().any(|line| line.split_whitespace().nth(1) == Some(name));
	let choices: &[&'static str] = match format {
		VideoFormat::Mp4 => &["libx264", "h264_nvenc", "h264_amf", "h264_qsv", "h264_mf", "mpeg4"],
		VideoFormat::Webm => &["libvpx-vp9", "libvpx"],
		VideoFormat::Gif => &["gif"],
		_ => &[],
	};
	choices.iter().copied().find(|name| has(name))
}

#[doc(hidden)]
pub fn nvenc_options(command: &mut Command) {
	command.args(["-c:v", "h264_nvenc", "-preset", "p1", "-tune", "hq", "-rc", "vbr", "-cq", "19", "-b:v", "0", "-bf", "3", "-pix_fmt", "nv12"]);
	// Spatial AQ preserves smooth skies and faint effects that a fast uniform quantizer loses.
	command.args(["-spatial-aq", "1", "-aq-strength", "8"]);
	// NVENC does not propagate ffmpeg's chroma-location option into the H.264 VUI.
	command.args(["-bsf:v", "h264_metadata=chroma_sample_loc_type=1"]);
}

#[derive(Hash, PartialEq, Eq)]
struct NvencProbe { executable: PathBuf, width: u32, height: u32 }

fn nvenc_probes() -> &'static Mutex<std::collections::HashMap<NvencProbe, bool>> {
	static KNOWN: OnceLock<Mutex<std::collections::HashMap<NvencProbe, bool>>> = OnceLock::new();
	KNOWN.get_or_init(Default::default)
}

/// An encoder in ffmpeg's list may have no usable device or driver. Open it at the requested size
/// before choosing it, once per executable and size in the warm service.
fn nvenc_available(ffmpeg: &Path, width: u32, height: u32) -> bool {
	let known = nvenc_probes();
	let key = NvencProbe { executable: ffmpeg.to_path_buf(), width, height };
	if let Some(&works) = known.lock().get(&key) {
		return works;
	}
	let mut command = Command::new(ffmpeg);
	r_object_assets::hide_api_key(&mut command);
	command.args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", &format!("color=c=black:s={width}x{height}:r=1"), "-frames:v", "1"]);
	nvenc_options(&mut command);
	command.args(["-f", "null", "-"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
	no_window(&mut command);
	let works = command.status().is_ok_and(|status| status.success());
	known.lock().insert(key, works);
	works
}

/// libx264's arguments: `ultrafast` at CRF 19 on a thread count set by the frame size (the same
/// bytes on any machine), unless `R_OBJECT_VIDEO_X264=veryfast` asks for the arguments before 2026-10-15
/// (`veryfast`, CRF 17, as many threads as x264 takes for the machine's cores).
///
/// Measured on the suite's clips (1080p, 60-78 frames; notes/video-encode.md "Fast preset"): one clip
/// encodes 1.6-2x faster (map 240 -> 124 ms, still 247 -> 123, VFX 199 -> 122, GUI 218 -> 153) and
/// eight at once 1.4-2.1x (map 961 -> 464 ms, 24.6 -> 10.6 core-s), 4K 240 frames 968 ms against
/// NVENC's 1,324; PSNR against r-object's own NV12 input as high or higher on every clip (map 43.8 -> 44.6
/// dB, still 45.6 -> 46.9, VFX 53.1 -> 53.3, GUI 50.3 -> 51.1), SSIM 0.982-0.996 (today's
/// 0.984-0.997, no frame under 0.978 where today's had 0.978), files 1.9-3.3 times as large.
#[doc(hidden)]
pub fn x264_arguments(width: u32, height: u32) -> Vec<String> {
	let mut arguments: Vec<String> = Vec::new();
	if x264_veryfast() {
		arguments.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "nv12"].map(String::from));
	} else {
		let threads = x264_threads(width, height).to_string();
		arguments.extend(["-c:v", "libx264", "-preset", X264_PRESET, "-crf", "19", "-threads", &threads, "-pix_fmt", "nv12"].map(String::from));
	}
	arguments
}

/// libx264's preset and CRF for an MP4, through ffmpeg or in the process ([`crate::x264`]).
#[doc(hidden)]
pub const X264_PRESET: &str = "ultrafast";
#[cfg(r_object_x264)]
#[doc(hidden)]
pub const X264_CRF: f32 = 19.0;

/// `R_OBJECT_VIDEO_X264=veryfast`: the arguments before 2026-10-15 (through ffmpeg only).
fn x264_veryfast() -> bool {
	std::env::var("R_OBJECT_VIDEO_X264").is_ok_and(|value| value == "veryfast")
}

/// libx264's frame threads: the fewest that encode as fast as sixteen (each holds a frame set: 26 MB at 1440p, 57 at 4K).
#[doc(hidden)]
pub fn x264_threads(width: u32, height: u32) -> u32 {
	if width as u64 * height as u64 >= 6_000_000 { 8 } else { 6 }
}

const WITHOUT_X264: &str = "R_OBJECT_VIDEO_ENCODER=x264: this r-object is built without x264 (the x264 feature, vendor/x264)";

/// Whether an MP4 is encoded in the process ([`crate::x264`], built into this r-object): unless
/// `R_OBJECT_VIDEO_ENCODER` names one of ffmpeg's (`libx264`, `h264_nvenc`) or `R_OBJECT_VIDEO_X264=veryfast`
/// asks for the old arguments. `R_OBJECT_VIDEO_ENCODER=x264` insists on it.
#[doc(hidden)]
pub fn x264_in_process(format: VideoFormat) -> Result<bool> {
	if format != VideoFormat::Mp4 {
		return Ok(false);
	}
	let choice = std::env::var("R_OBJECT_VIDEO_ENCODER").unwrap_or_else(|_| "auto".into());
	match choice.as_str() {
		"auto" => Ok(cfg!(r_object_x264) && !x264_veryfast()),
		"x264" if !cfg!(r_object_x264) => bail!(WITHOUT_X264),
		"x264" if x264_veryfast() => bail!("R_OBJECT_VIDEO_ENCODER=x264 takes r-object's preset: R_OBJECT_VIDEO_X264=veryfast goes through ffmpeg"),
		"x264" => Ok(true),
		_ => Ok(false),
	}
}

#[doc(hidden)]
pub fn video_encoder(format: VideoFormat, ffmpeg: &Path, listed: &str, width: u32, height: u32, choice: &str) -> Result<&'static str> {
	let preferred = pick_encoder(format, listed).with_context(|| format!("{} has no encoder for {format:?}", ffmpeg.display()))?;
	if format != VideoFormat::Mp4 {
		return Ok(preferred);
	}
	// libx264's fast preset beats NVENC here at every size measured (4K, 240 frames: 968 against 1,324
	// ms; 1080p clips 122-153 against 296-341 ms): hardware only when asked for
	let hardware = match choice {
		"auto" => false,
		// (built in, it never comes to ffmpeg: [`x264_in_process`])
		"x264" => bail!(WITHOUT_X264),
		"libx264" => return listed.lines().any(|line| line.split_whitespace().nth(1) == Some("libx264")).then_some("libx264").context("ffmpeg has no libx264 encoder"),
		"h264_nvenc" => true,
		_ => bail!("R_OBJECT_VIDEO_ENCODER: auto, x264, libx264 or h264_nvenc (got {choice:?})"),
	};
	if hardware && listed.lines().any(|line| line.split_whitespace().nth(1) == Some("h264_nvenc")) && nvenc_available(ffmpeg, width, height) {
		return Ok("h264_nvenc");
	}
	Ok(preferred)
}

/// An in-process MP4 (`x264` or `nvenc`) whose video frames are written and flushed, kept open until
/// the parallel sound thread finishes its AAC track so [`crate::mp4::Mp4Writer::finish_with_audio`]
/// can embed the track directly without an `ffmpeg` remux. Dropped unfinished, its temporary is removed.
#[doc(hidden)]
pub struct PendingMp4 {
	mp4: Option<crate::mp4::Mp4Writer>,
	temporary: PathBuf,
	target: PathBuf,
}

impl PendingMp4 {
	pub fn new(mp4: crate::mp4::Mp4Writer, temporary: PathBuf, target: PathBuf) -> Self {
		Self { mp4: Some(mp4), temporary, target }
	}

	pub fn finish_with_audio(mut self, audio: &crate::mp4::AudioTrack) -> Result<bool> {
		let mp4 = self.mp4.take().context("pending MP4 already finished")?;
		let muxed = mp4.finish_with_audio(audio)?;
		if muxed {
			let (video_tracks, sound_tracks) = crate::audio::tracks_in(&self.temporary, "mp4")?;
			if video_tracks != 1 || sound_tracks != 1 {
				bail!("it came out with {video_tracks} video and {sound_tracks} sound tracks");
			}
		}
		std::fs::rename(&self.temporary, &self.target).with_context(|| format!("writing {}", self.target.display()))?;
		self.temporary.clear();
		Ok(muxed)
	}

	pub fn finish_video_only(mut self) -> Result<()> {
		let mp4 = self.mp4.take().context("pending MP4 already finished")?;
		mp4.finish()?;
		std::fs::rename(&self.temporary, &self.target).with_context(|| format!("writing {}", self.target.display()))?;
		self.temporary.clear();
		Ok(())
	}
}

impl Drop for PendingMp4 {
	fn drop(&mut self) {
		drop(self.mp4.take());
		if !self.temporary.as_os_str().is_empty() {
			let _ = std::fs::remove_file(&self.temporary);
		}
	}
}

#[cfg(windows)]
pub fn encoder_input(command: &mut Command) -> Option<std::fs::File> {
	use std::os::windows::io::FromRawHandle;
	use windows_sys::Win32::System::Pipes::CreatePipe;
	let (mut read, mut write) = (std::ptr::null_mut(), std::ptr::null_mut());
	// Large raw frames otherwise cross a small system pipe buffer, repeatedly waking both threads.
	// Command duplicates the read handle for its child; these handles remain owned by their files.
	if unsafe { CreatePipe(&mut read, &mut write, std::ptr::null(), 1 << 20) } == 0 {
		return None;
	}
	let read = unsafe { std::fs::File::from_raw_handle(read) };
	let write = unsafe { std::fs::File::from_raw_handle(write) };
	command.stdin(Stdio::from(read));
	Some(write)
}

#[cfg(not(windows))]
pub fn encoder_input(_: &mut Command) -> Option<std::fs::File> {
	None
}

/// The encoder below the draws: libx264's threads otherwise took the cores the draws' threads needed
/// (eight clips at once: every frame's recording 2.3 -> 4.8 ms). Its output is the same whatever
/// gets the CPU first. Without a window too, as [`no_window`] (one call sets both).
#[cfg(windows)]
pub fn below_normal(command: &mut Command) {
	use std::os::windows::process::CommandExt;
	use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};
	command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
}

#[cfg(not(windows))]
pub fn below_normal(_: &mut Command) {}

/// The calling thread below the draws (background audio mixing; the video encoder stays at normal priority).
pub fn thread_below_normal() {
	#[cfg(windows)]
	// SAFETY: the calling thread's own pseudo-handle
	unsafe {
		use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
		SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
	}
}
/// Columns for a sheet of `count` tiles: up to four across, few empty cells.
#[doc(hidden)]
pub fn sheet_columns(count: usize) -> usize {
	match count {
		0..=4 => count.max(1),
		5 | 6 | 9 => 3,
		_ => 4,
	}
}

#[doc(hidden)]
pub fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
	let tile_width = width.clamp(1, 480);
	let tile_height = ((tile_width as f64 * height as f64 / width.max(1) as f64).round() as u32).max(1);
	(tile_width, tile_height)
}

/// The frames on one image, each under its label, all `tile_width` x `tile_height` pixels ([`thumbnail_size`]).
#[doc(hidden)]
pub fn contact_sheet(tiles: &[(String, &[u8])], tile_width: u32, tile_height: u32, transparent: bool) -> (Vec<u8>, u32, u32) {
	const LABEL: u32 = 24;
	const GAP: u32 = 4;
	let columns = sheet_columns(tiles.len()) as u32;
	let rows = (tiles.len() as u32).div_ceil(columns);
	let (sheet_width, sheet_height) = (columns * tile_width + (columns + 1) * GAP, rows * (tile_height + LABEL) + (rows + 1) * GAP);
	let mut sheet = vec![0u8; (sheet_width * sheet_height * 4) as usize];
	for pixel in sheet.chunks_exact_mut(4) {
		pixel.copy_from_slice(&[21, 23, 28, 255]);
	}
	for (index, (label, rgba)) in tiles.iter().enumerate() {
		let (column, row) = (index as u32 % columns, index as u32 / columns);
		let left = GAP + column * (tile_width + GAP);
		let top = GAP + row * (tile_height + LABEL + GAP);
		fill(&mut sheet, sheet_width, left, top, tile_width, LABEL, [29, 32, 39]);
		draw_text(&mut sheet, sheet_width, left + 6, top + 5, label, [230, 230, 230]);
		for y in 0..tile_height {
			for x in 0..tile_width {
				let source = ((y * tile_width + x) * 4) as usize;
				let pixel = &rgba[source..source + 4];
				// a transparent frame over a checkerboard
				let under = if transparent && ((x / 8 + y / 8) % 2 == 0) { [42u32, 45, 53] } else { [33, 36, 43] };
				let alpha = pixel[3] as u32;
				let target = (((top + LABEL + y) * sheet_width + left + x) * 4) as usize;
				for channel in 0..3 {
					sheet[target + channel] = ((pixel[channel] as u32 * alpha + under[channel] * (255 - alpha) + 127) / 255) as u8;
				}
				sheet[target + 3] = 255;
			}
		}
	}
	(sheet, sheet_width, sheet_height)
}

fn fill(image: &mut [u8], image_width: u32, left: u32, top: u32, width: u32, height: u32, color: [u8; 3]) {
	for y in top..top + height {
		for x in left..left + width {
			let index = ((y * image_width + x) * 4) as usize;
			if index + 3 < image.len() {
				image[index..index + 3].copy_from_slice(&color);
				image[index + 3] = 255;
			}
		}
	}
}

/// An RGBA8 image scaled down by averaging each target pixel's footprint (alpha-weighted).
#[doc(hidden)]
pub fn downscale(rgba: &[u8], width: u32, height: u32, target_width: u32, target_height: u32) -> Vec<u8> {
	let mut out = vec![0u8; (target_width * target_height * 4) as usize];
	let (scale_x, scale_y) = (width as f64 / target_width as f64, height as f64 / target_height as f64);
	for y in 0..target_height {
		let (y0, y1) = ((y as f64 * scale_y) as u32, (((y + 1) as f64 * scale_y).ceil() as u32).min(height).max((y as f64 * scale_y) as u32 + 1));
		for x in 0..target_width {
			let (x0, x1) = ((x as f64 * scale_x) as u32, (((x + 1) as f64 * scale_x).ceil() as u32).min(width).max((x as f64 * scale_x) as u32 + 1));
			let mut sum = [0u64; 4];
			for sy in y0..y1 {
				for sx in x0..x1 {
					let index = ((sy * width + sx) * 4) as usize;
					let alpha = rgba[index + 3] as u64;
					for channel in 0..3 {
						sum[channel] += rgba[index + channel] as u64 * alpha;
					}
					sum[3] += alpha;
				}
			}
			let pixels = ((y1 - y0) * (x1 - x0)) as u64;
			let index = ((y * target_width + x) * 4) as usize;
			if sum[3] > 0 {
				for channel in 0..3 {
					out[index + channel] = (sum[channel] / sum[3]) as u8;
				}
			}
			out[index + 3] = (sum[3] / pixels.max(1)) as u8;
		}
	}
	out
}

/// A 5 x 7 pixel font for the sheet's labels: digits and the few letters they use.
#[doc(hidden)]
pub fn glyph(character: char) -> Option<[&'static str; 7]> {
	Some(match character {
		'0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
		'1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
		'2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
		'3' => ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
		'4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
		'5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
		'6' => ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."],
		'7' => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
		'8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
		'9' => [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."],
		'.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
		'·' => [".....", ".....", ".....", "..#..", ".....", ".....", "....."],
		's' => [".....", ".....", ".####", "#....", ".###.", "....#", "####."],
		't' => [".#...", ".#...", "####.", ".#...", ".#...", ".#..#", "..##."],
		'p' => [".....", ".....", "####.", "#...#", "####.", "#....", "#...."],
		'a' => [".....", ".....", ".###.", "....#", ".####", "#...#", ".####"],
		'r' => [".....", ".....", "#.##.", "##..#", "#....", "#....", "#...."],
		'i' => ["..#..", ".....", ".##..", "..#..", "..#..", "..#..", ".###."],
		'c' => [".....", ".....", ".###.", "#....", "#....", "#...#", ".###."],
		'l' => [".##..", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
		'e' => [".....", ".....", ".###.", "#...#", "#####", "#....", ".###."],
		' ' => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
		_ => return None,
	})
}

/// Writes `text` with the sheet's font at twice its size, its top-left at (left, top).
fn draw_text(image: &mut [u8], image_width: u32, left: u32, top: u32, text: &str, color: [u8; 3]) {
	const SCALE: u32 = 2;
	let mut x = left;
	for character in text.chars() {
		if let Some(rows) = glyph(character) {
			for (row, line) in rows.iter().enumerate() {
				for (column, bit) in line.chars().enumerate() {
					if bit == '#' {
						fill(image, image_width, x + column as u32 * SCALE, top + row as u32 * SCALE, SCALE, SCALE, color);
					}
				}
			}
		}
		x += 6 * SCALE;
	}
}
