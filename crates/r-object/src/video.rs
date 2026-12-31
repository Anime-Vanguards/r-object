//! Video: a model or an effect over a stretch of its timeline, drawn frame by frame by one warm
//! renderer and encoded while it draws: an H.264 MP4 through ffmpeg (a VP9 WebM keeping a transparent
//! background, a GIF on request), an animated PNG where ffmpeg is missing; and a contact sheet of
//! moments for a reader that cannot play video. `r-object video`; the render service's `POST /video`.
//!
//! The work frames share is done once: the model is read once, and a playback that only emits (an
//! effect played by its emitters' attributes) has its scene extracted once, each
//! frame then working out its particles and trails alone; any other playback gives each thread a
//! copy of the document, which holds what the thread changed alone, its changes undone after every moment. Scenes are built ahead on every core while the GPU draws,
//! and the encoder takes each frame while the next one draws.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use glam::Vec3;
use parking_lot::Mutex;
use serde::Serialize;

use crate::scene::extract::{Reuse, scene_reuse};
use crate::job::{SceneCache, ViewResult, input_bytes, input_name};
use crate::output;
use crate::render::camera::CameraSpec;
use crate::render::chrome::ClipGuis;
use crate::render::guis::FrameGuis;
use crate::render::{Background, PartsKey, PendingView, PreparedSky, RenderStats, Renderer, VideoReadback, ViewRequest};
use crate::scene::load::Document;
use crate::scene::{self, Playback, Scene};
use crate::budget::GpuGate;

#[doc(hidden)]
pub use r_object_render::video::in_render;
pub(crate) use in_render::subject_box;
use in_render::{Drawn, clip_box, drawn};

/// The most frames a video may have (two minutes at 60 a second).
const MAX_FRAMES: usize = 7200;

pub use r_object_video::video::*;

/// Per-frame timing carried from scene construction through drawing into [`FrameStats`].
#[derive(Clone, Copy, Debug, Default)]
struct FrameTiming {
	playback_ms: f64,
	particle_ms: f64,
	particle_substeps: u64,
	prepare_ms: f64,
	draw_ms: f64,
	readback_ms: f64,
	repeated: bool,
}

fn three_places(value: f64) -> f64 {
	(value * 1000.0).round() / 1000.0
}

fn build_frame_stats(brightness: &[Brightness], times: &[f32], frame_timings: &[FrameTiming], encoder_readbacks: &[f64], profile: bool) -> Vec<FrameStats> {
	brightness
		.iter()
		.enumerate()
		.map(|(frame, b)| {
			let timing = frame_timings.get(frame).copied().unwrap_or_default();
			let readback_ms = timing.readback_ms + encoder_readbacks.get(frame).copied().unwrap_or(0.0);
			FrameStats {
				time: four_places(f64::from(times[frame])),
				frame,
				near_white: b.near_white,
				bright: b.bright,
				luma: four_places(b.luma),
				playback_ms: profile.then(|| three_places(timing.playback_ms)),
				particle_ms: profile.then(|| three_places(timing.particle_ms)),
				particle_substeps: profile.then_some(timing.particle_substeps),
				prepare_ms: profile.then(|| three_places(timing.prepare_ms)),
				draw_ms: profile.then(|| three_places(timing.draw_ms)),
				readback_ms: profile.then(|| three_places(readback_ms)),
				repeated: profile && timing.repeated,
			}
		})
		.collect()
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoResult {
	/// A sheet-first result sent ahead of its clip ([`run_with`]): this file stands in the output folder
	/// until the clip and `summary.json` are written (`clip.failed` replaces it if they are not), and
	/// what needs every frame (the video, `frameStats`, the lints, the census) is still to come; `stats`
	/// and `moments` are the sheet's moments'.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub pending: Option<PathBuf>,
	/// Stage totals when `R_OBJECT_VIDEO_PROFILE` is set on the renderer process.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub output_profile: Option<OutputProfile>,
	/// What was drawn: the model or place file (absolute), else the asset as given; and the playback
	/// file, when the playback was read from one.
	pub input: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub playback: Option<PathBuf>,
	pub out: PathBuf,
	/// The video file (the frames' folder for `png`).
	pub video: PathBuf,
	pub format: VideoFormat,
	/// What encoded it: ffmpeg's encoder (libx264, libvpx-vp9, gif), else r-object's own (apng, png).
	pub encoder: String,
	pub sheet: Option<PathBuf>,
	pub width: u32,
	pub height: u32,
	pub frames: usize,
	pub fps: f32,
	/// The playback drawn: from `start`, `duration` seconds, at `speed`; the video lasts `seconds`.
	pub start: f32,
	pub duration: f32,
	pub speed: f32,
	pub seconds: f32,
	pub moments: Vec<Moment>,
	/// The box the camera keeps in view: what every moment sampled draws, parts and effects.
	pub framed: Option<[[f32; 3]; 2]>,
	/// The first frame's camera, as `r-object render --camera-from <out>` reads it.
	pub views: Vec<ViewResult>,
	pub stats: VideoStats,
	/// Which GUIs were drawn and which were skipped (with reasons) across the clip.
	pub guis: scene::guis::GuiReport,
	/// The ParticleEmitters emitting in some frame whose particles fly weightless (crate::lint).
	pub weightless: crate::lint::Weightless,
	/// The other authoring lints over the clip (crate::lint::Lint): linear fades, restraint within a
	/// form, frozen clouds, refused images.
	pub lint: crate::lint::Lint,
	/// Each effect's emitters, textures, beams and trails over the clip (crate::lint::Counts).
	pub counts: crate::lint::Counts,
	/// Every encoded frame's brightness, in order.
	pub frame_stats: Vec<FrameStats>,
	/// The summary's lines, which `r-object video` prints to stderr: the frames' brightness peaks, the
	/// effects' counts and each lint that found something.
	pub lines: Vec<String>,
	pub warnings: Vec<String>,
	pub timings: VideoTimings,
	/// The job's copies, in its order.
	#[serde(skip_serializing_if = "Vec::is_empty")]
	pub copies: Vec<CopyResult>,
	/// The recording's sounds in the clip, for a playback file with a sound log beside it
	/// ([`crate::audio`]): whether they were mixed into its sound track, and why not.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub audio: Option<crate::audio::AudioReport>,
}

/// Builds the scene at any moment of the job's playback.
/// A clip's input as every frame starts from, for a playback that changes no property and names no
/// Lighting: its document, what it draws, where its effects hang and whether it holds GUIs. The
/// service keeps the last few while their files are unchanged ([`SceneCache::video_input`]): a map
/// clip read and extracted the map again for every job, 65-70 ms of it.
pub(crate) struct FixedInput {
	document: Document,
	scene: Scene,
	roots: crate::lint::EffectRoots,
	guis: bool,
}

#[doc(hidden)]
pub struct Builder<'a> {
	/// The input's bytes (none when its [`FixedInput`] was kept)
	bytes: Vec<u8>,
	select: Option<&'a str>,
	playback: Playback,
	scenes: &'a SceneCache,
	/// Where the input's relative local paths are read from (VideoJob::relative_to)
	relative_to: Option<&'a Path>,
	/// A world drawn around the model (`--map`)
	map: Option<&'a crate::job::MapSetting>,
	/// Another place's MaterialService and Lighting (the map's own unless others are named)
	lend: (Option<&'a str>, Option<&'a str>),
	/// Whether the documents hold that place's Lighting and Terrain's Clouds, for a playback that changes them
	lent: bool,
	/// What every moment draws, extracted once with its document, for a playback that changes no
	/// property (`fixed`) or only the Lighting (`lit`: each moment reads the Lighting of a copy of
	/// that document, changed, into it; the copies keep its referents, which the scene names)
	fixed: Option<Arc<FixedInput>>,
	#[doc(hidden)]
	pub lit: Option<(Document, Scene)>,
	/// Otherwise the document as it was read: each thread's is a copy of it, which shares every instance the playback
	/// doesn't change (a map read again for each of a dozen threads was 30 MB and 130 ms each).
	base: Option<Document>,
	/// What the first frame's document kept of the stretches no moment changes, for the other threads to go on from
	first_roots: Mutex<Option<scene::extract::RootReuse>>,
	/// The first thread's moving parts' keys, which the others' playbacks hold too ([`scene::playback::Resolved::share_keys`])
	first_keys: Mutex<Vec<Arc<Vec<scene::playback::Key<glam::Affine3A>>>>>,
	/// And documents for threads to take, change, put back as they were and return.
	#[doc(hidden)]
	pub documents: Mutex<Vec<Document>>,
	/// Whether the model holds SurfaceGuis or BillboardGuis, whose images are found for several
	/// frames together.
	guis: bool,
	/// The playback's tweens that fade linearly, and where the effects hang (crate::lint).
	fades: Vec<crate::lint::Fade>,
	#[doc(hidden)]
	pub roots: crate::lint::EffectRoots,
	/// Input, map, or lending place files hashed in full because their volume provided no trusted OS stamp.
	untrusted_hashes: usize,
}

impl<'a> Builder<'a> {
	/// The builder of `job`'s frames, its input's bytes from `read` unless `scenes` kept its
	/// [`FixedInput`].
	#[doc(hidden)]
	pub fn new(read: impl FnOnce() -> Result<Vec<u8>>, job: &'a VideoJob, scenes: &'a SceneCache) -> Result<Self> {
		Self::with_playback(read, job, watched(job)?, scenes)
	}

	/// [`Builder::new`] with an already-resolved `playback`, avoiding cloning large inline
	/// `job.playback` payloads when overriding the camera track or camera-follow motion.
	fn with_playback(read: impl FnOnce() -> Result<Vec<u8>>, job: &'a VideoJob, playback: Playback, scenes: &'a SceneCache) -> Result<Self> {
		let mut builder = Builder {
			bytes: Vec::new(),
			select: job.select.as_deref(),
			playback,
			scenes,
			relative_to: job.relative_to.as_deref(),
			map: job.map.as_ref(),
			lend: scenes.lenders(job.map.as_ref(), job.materials_from.as_deref(), job.lighting_from.as_deref())?,
			lent: false,
			fixed: None,
			lit: None,
			base: None,
			first_roots: Mutex::new(None),
			first_keys: Mutex::new(Vec::new()),
			documents: Mutex::new(Vec::new()),
			guis: false,
			fades: Vec::new(),
			roots: Default::default(),
			untrusted_hashes: 0,
		};
		let fixed = builder.playback.changes_nothing() && !builder.playback.touches_lighting() && !builder.playback.play;
		let key = fixed.then(|| scenes.video_key_checked(&job.input, builder.select, builder.map, builder.lend, builder.relative_to)).flatten();
		if let Some(vk) = key.as_ref() {
			builder.untrusted_hashes = vk.untrusted_hashes();
		}
		if let Some(input) = key.as_ref().and_then(|key| scenes.video_input(&key.key)) {
			builder.fades = crate::lint::tween_fades(&input.document, &builder.playback);
			builder.roots = input.roots.clone();
			builder.guis = input.guis;
			builder.fixed = Some(input);
			return Ok(builder);
		}
		builder.bytes = read()?;
		let (document, lent, map_proven) = builder.document_proven()?;
		if key.is_none() && map_proven.is_some_and(|s| s.is_untrusted_hash()) {
			builder.untrusted_hashes += 1;
		}
		builder.lent = lent;
		builder.fades = crate::lint::tween_fades(&document, &builder.playback);
		builder.roots = crate::lint::EffectRoots::of(&document);
		builder.guis = document.dom.descendants().any(|instance| matches!(instance.class.as_str(), "SurfaceGui" | "BillboardGui"));
		if builder.playback.changes_nothing() {
			let (scene, mat_proven, light_proven) = builder.extracted_proven(&document)?;
			let input = Arc::new(FixedInput { document, scene, roots: builder.roots.clone(), guis: builder.guis });
			if let Some(vk) = key {
				let input_ok = vk.input.1.verify_read(&vk.input.0, &builder.bytes);
				let map_ok = vk.map.is_none_or(|stamp| map_proven == Some(stamp));
				let mat_ok = vk.materials.is_none_or(|stamp| mat_proven == Some(stamp));
				let light_ok = vk.lighting.is_none_or(|stamp| light_proven == Some(stamp));
				if input_ok && map_ok && mat_ok && light_ok {
					scenes.keep_video_input(vk.key, input.clone());
				}
			}
			builder.fixed = Some(input);
		} else if builder.playback.resolve(&document)?.changes_only_lighting(&document) {
			let scene = builder.extracted(&document)?;
			builder.lit = Some((document, scene));
		} else {
			if !a_document_per_thread() {
				builder.base = Some(document.copy());
			}
			builder.documents.lock().push(document);
		}
		Ok(builder)
	}

	/// The input as a document, with the map drawn around it and the Lighting the playback changes.
	fn document(&self) -> Result<(Document, bool)> {
		self.document_proven().map(|(document, lent, _)| (document, lent))
	}

	fn document_proven(&self) -> Result<(Document, bool, Option<r_object_assets::FileStamp>)> {
		let mut document = scene::load::read_bytes_as(&self.bytes, self.playback.play)?;
		if let Some(select) = self.select {
			document.select(select)?;
		}
		if let Some(folder) = self.relative_to {
			document.read_relative_to(folder);
		}
		let map_proven = if let Some(map) = self.map { self.scenes.add_map(&mut document, map)? } else { None };
		self.playback.played_on(&mut document);
		let lent = self.scenes.give_lighting(&mut document, &self.playback, self.lend.1)?;
		Ok((document, lent, map_proven))
	}

	/// Fetches the files the clip draws that are not on disk yet, many at a time
	/// ([`r_object_assets::Assets::warm`], as `r-object render` does: job::run_admitted): those of the scene a
	/// fixed or lit clip draws, else of the input before its playback. Not for an input the service
	/// kept (`bytes` empty), whose files came with its first clip.
	fn warm(&self, assets: &r_object_assets::Assets) {
		// offline there is nothing to fetch, and the document and scene below are all this step would make
		if self.bytes.is_empty() || assets.offline() {
			return;
		}
		let fresh;
		let scene = match (&self.fixed, &self.lit) {
			(Some(input), _) => &input.scene,
			(None, Some((_, scene))) => scene,
			(None, None) => match self.document().and_then(|(document, _)| self.extracted(&document)) {
				Ok(scene) => {
					fresh = scene;
					&fresh
				}
				Err(_) => return,
			},
		};
		assets.warm(&crate::render::view_downloads(scene));
	}

	/// What a document draws as it stands, in the other places' MaterialService and Lighting.
	fn extracted(&self, document: &Document) -> Result<Scene> {
		self.extracted_proven(document).map(|(scene, _, _)| scene)
	}

	fn extracted_proven(&self, document: &Document) -> Result<(Scene, Option<r_object_assets::FileStamp>, Option<r_object_assets::FileStamp>)> {
		let mut scene = scene::extract::extract(document);
		let (mat_proven, light_proven) = self.scenes.lend(&mut scene, self.lend.0, self.lend.1.filter(|_| !self.lent))?;
		Ok((scene, mat_proven, light_proven))
	}

	/// The other places' MaterialService and Lighting (unless the documents carry that Lighting).
	fn finish(&self, scene: &mut Scene) -> Result<()> {
		self.scenes.lend(scene, self.lend.0, self.lend.1.filter(|_| !self.lent))?;
		Ok(())
	}

	/// The scene `time` seconds after the playback's start, on a document of its own.
	#[doc(hidden)]
	pub fn scene_at(&self, time: f32) -> Result<Scene> {
		self.scene_with(time, None)
	}

	/// [`Builder::scene_at`], a document and its resolved playback taken from `kept` and put back
	/// there: a later moment of the same document resolves no target or event again
	/// ([`scene::playback::Resolved::at`]).
	#[doc(hidden)]
	pub fn scene_with<'s>(&'s self, time: f32, kept: Option<&Mutex<Vec<Kept<'s>>>>) -> Result<Scene> {
		Ok(self.scene_checked(time, kept, scene_reuse(), true)?.0)
	}

	/// [`Builder::scene_with`], also returning per-frame playback and particle stepping timings.
	fn scene_timed<'s>(&'s self, time: f32, kept: Option<&Mutex<Vec<Kept<'s>>>>) -> Result<(Scene, FrameTiming)> {
		self.scene_checked(time, kept, scene_reuse(), true)
	}

	/// Extracts only the document's state at `time` without stepping particle/trail/beam history
	/// (used by [`follow_playback`] so checking `emitter.follow` never rewinds incremental scans).
	fn scene_state_with<'s>(&'s self, time: f32, kept: Option<&Mutex<Vec<Kept<'s>>>>) -> Result<Scene> {
		Ok(self.scene_checked(time, kept, scene_reuse(), false)?.0)
	}

	/// [`Builder::scene_with`] reusing the untouched roots' entries as `reuse` says (`Check`: and the
	/// whole extraction compared with it, an error where they differ).
	fn scene_checked<'s>(&'s self, time: f32, kept: Option<&Mutex<Vec<Kept<'s>>>>, reuse: Reuse, with_history: bool) -> Result<(Scene, FrameTiming)> {
		let started = Instant::now();
		let taken = kept.and_then(|kept| take_kept(kept, time));
		let resolve = |document: &Document| -> Result<scene::playback::Resolved<'s>> {
			let mut resolved = self.playback.resolve_at(document, time)?;
			if kept.is_some() {
				resolved.share_keys(&mut self.first_keys.lock());
			}
			Ok(resolved)
		};
		let resolved_for = |document: &Document, earlier: Option<scene::playback::Resolved<'s>>| -> Result<scene::playback::Resolved<'s>> {
			match earlier {
				Some(mut resolved) => {
					if resolved.at(time) {
						Ok(resolved)
					} else {
						resolve(document)
					}
				}
				None => resolve(document),
			}
		};
		if let Some(input) = &self.fixed {
			let resolved = resolved_for(&input.document, taken.map(|kept| kept.resolved))?;
			let mut scene = input.scene.clone();
			let history = if with_history {
				resolved.apply_history_timed(&input.document, &mut scene)
			} else {
				resolved.warn_of_unread(&mut scene);
				Default::default()
			};
			if let Some(kept) = kept {
				kept.lock().push(Kept { document: None, resolved, roots: None });
			}
			let total_ms = started.elapsed().as_secs_f64() * 1000.0;
			let timing = FrameTiming {
				playback_ms: (total_ms - history.particle_ms).max(0.0),
				particle_ms: history.particle_ms,
				particle_substeps: history.particle_substeps,
				..Default::default()
			};
			return Ok((scene, timing));
		}
		let (taken, earlier, mut roots) = match taken {
			Some(Kept { document: Some(document), resolved, roots }) => (Some(document), Some(resolved), roots),
			_ => (self.documents.lock().pop(), None, None),
		};
		let mut document = match (taken, &self.lit) {
			(Some(document), _) => document,
			(None, Some((template, _))) => template.copy(),
			(None, None) => match &self.base {
				Some(base) => base.copy(),
				None => self.document()?.0,
			},
		};
		let resolved = resolved_for(&document, earlier)?;
		// Initialize RootReuse on the unmutated base document before apply_state so every thread
		// builds the exact same stretch and leaf-part index regardless of which frame it starts on.
		if self.lit.is_none() && kept.is_some() && reuse != Reuse::Off && roots.is_none() {
			let first = self.first_roots.lock().clone();
			roots = Some(first.unwrap_or_else(|| scene::extract::RootReuse::new(&document, &resolved.touched())));
		}
		// a document whose state failed half-way is dropped, not reused
		let undo = resolved.apply_state(&mut document)?;
		let mut scene = match &self.lit {
			// what is drawn stays as in the file: only the Lighting is read again
			Some((_, base)) => {
				let mut scene = base.clone();
				// (whatever the playback names: an effect can come into the active camera, or be in one of any name. Another place's
				// Lighting that is not in the document stays as [`SceneCache::lend`] gave it to the base)
				if self.lent || self.lend.1.is_none() {
					scene.set_environment(scene::extract::environment(&document).unwrap_or_default());
				}
				scene
			}
			// the roots no moment changes extracted once for this document (kept with it)
			None if kept.is_some() && reuse != Reuse::Off => {
				let roots = roots.get_or_insert_with(|| scene::extract::RootReuse::new(&document, &resolved.touched()));
				let scene = scene::extract::extract_reusing(&document, roots, &undo);
				if reuse == Reuse::Check {
					let whole = scene::extract::extract(&document);
					if scene != whole {
						bail!("R_OBJECT_SCENE_REUSE=check: the scene at {time} s with {} of {} roots extracted once differs from the whole extraction", roots.count(), document.roots.len());
					}
				}
				scene
			}
			None => scene::extract::extract(&document),
		};
		let history = if with_history {
			resolved.apply_history_timed(&document, &mut scene)
		} else {
			resolved.warn_of_unread(&mut scene);
			Default::default()
		};
		undo.restore(&mut document);
		if self.base.is_some()
			&& let Some(roots) = &roots
		{
			self.first_roots.lock().get_or_insert_with(|| roots.clone());
		}
		match kept {
			Some(kept) => kept.lock().push(Kept { document: Some(document), resolved, roots }),
			None => self.documents.lock().push(document),
		}
		if self.lit.is_none() {
			self.finish(&mut scene)?;
		}
		let total_ms = started.elapsed().as_secs_f64() * 1000.0;
		let timing = FrameTiming {
			playback_ms: (total_ms - history.particle_ms).max(0.0),
			particle_ms: history.particle_ms,
			particle_substeps: history.particle_substeps,
			..Default::default()
		};
		Ok((scene, timing))
	}

	/// Every scene of `times` in order, each with the sky's maps for its Lighting made, sent on as it
	/// is made while the frames before it draw. One document makes them one after another (each
	/// moment's emitters read and played on rayon's threads); while the draws wait for scenes, a helper
	/// with a document of its own makes later ones too ([`Ahead`]), up to one a core. A document per
	/// thread from the start, sixteen frames side by side, held a clip's model (8-10 MB for a
	/// cosmetic's) and its playback (5-6 MB) sixteen times, most of them idle while the GPU drew.
	fn produce<'s>(&'s self, renderer: &Renderer, times: &[f32], kept: &Mutex<Vec<Kept<'s>>>, sender: SyncSender<Result<(Scene, PreparedSky, FrameTiming)>>) {
		// a fixed input's frames all have its parts: one preparation key for the clip
		let parts = PartsKey::default();
		let build = |index: usize| {
			self.scene_timed(times[index], Some(kept)).map(|(scene, mut timing)| {
				let sky = if self.fixed.is_some() { renderer.prepare_environment_sharing(&scene, &parts) } else { renderer.prepare_environment(&scene) };
				timing.prepare_ms += sky.env_ms;
				timing.particle_ms += sky.particle_sim_ms;
				(scene, sky, timing)
			})
		};
		let ahead = Ahead::new(times.len());
		let _producing = Producing::new();
		std::thread::scope(|scope| {
			let (mut helpers, mut unblocked) = (0, 0);
			let most = rayon::current_num_threads().clamp(2, 16) - 1;
			let mut second = f64::INFINITY;
			for index in 0..times.len() {
				let started = Instant::now();
				let built = ahead.take(index, &build);
				let remaining = times.len().saturating_sub(index + 1);
				// slow second and third frames (the first reads the untouched roots once, and the second
				// alone may still settle: an attack clip's took 12 ms, its others 2.4): helpers from now, as
				// many as it takes for scenes to come about as fast as the draws take them, rather than
				// one at a time each after the draws ran dry (a 5,053-part map sim's frames take ~25 ms to
				// make, a helper's own document ~130 ms before its first). Skip for short/sparse clips
				// where re-parsing and re-resolving on helper threads costs more than sequential stepping.
				if index == 1 {
					second = started.elapsed().as_secs_f64() * 1000.0;
				}
				if index == 2 && helpers == 0 && remaining >= EARLY_HELPERS_MIN_REMAINING {
					let ms = second.min(started.elapsed().as_secs_f64() * 1000.0);
					let (free, others) = (crate::available_memory(), PRODUCING.load(std::sync::atomic::Ordering::Relaxed).saturating_sub(1));
					let roomy = early_helpers_roomy(free, others);
					if std::env::var_os("R_OBJECT_PROFILE").is_some() {
						let free = free.map_or("free memory not known".to_string(), |free| format!("{} GB free", free >> 30));
						eprintln!("profile: the producer's second and third frames {ms:.1} ms or more; {free}, {others} other clips making scenes: {}", if roomy { "helpers now" } else { "helpers only as the draws wait" });
					}
					if ms > EARLY_HELPERS_FROM_MS && roomy {
						for _ in 0..((ms / EARLY_HELPERS_PACE_MS).ceil() as usize).min(EARLY_HELPERS).min(most) {
							let Some(slot) = HelperSlot::take(most) else { break };
							helpers += 1;
							scope.spawn(|| {
								let (_slot, _clip) = (slot, crate::par::ClipThread::enter());
								ahead.help(&build)
							});
						}
					}
				}
				match sender.try_send(built) {
					Ok(()) => unblocked += 1,
					Err(std::sync::mpsc::TrySendError::Full(built)) => {
						unblocked = 0;
						if sender.send(built).is_err() {
							break;
						}
					}
					Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
				}
				ahead.sent(index);
				// the draws took every scene as it came, half the queue's length in a row: the producer is
				// what they wait for (a helper's first scene comes some 0.2 s after it starts: its own document)
				if unblocked >= SCENES_AHEAD / 2
					&& remaining > SCENES_AHEAD
					&& helpers < most
					&& let Some(slot) = HelperSlot::take(most)
				{
					helpers += 1;
					unblocked = 0;
					scope.spawn(|| {
						let (_slot, _clip) = (slot, crate::par::ClipThread::enter());
						ahead.help(&build)
					});
				}
			}
			ahead.stop();
		});
	}
}

/// The frames a clip's producer has made ahead of the one it sends next, by helpers
/// ([`Builder::produce`]): each takes the next frame nobody has, a few past the last sent at most.
#[doc(hidden)]
pub struct Ahead<T> {
	count: usize,
	#[doc(hidden)]
	pub state: Mutex<AheadState<T>>,
	changed: parking_lot::Condvar,
}

#[doc(hidden)]
pub struct AheadState<T> {
	/// The next frame nobody has taken
	#[doc(hidden)]
	pub next: usize,
	/// Frames made, waiting to be sent
	#[doc(hidden)]
	pub made: std::collections::BTreeMap<usize, T>,
	/// The last frame sent, plus one
	sent: usize,
	stopped: bool,
}

impl<T> Ahead<T> {
	#[doc(hidden)]
	pub fn new(count: usize) -> Self {
		Self { count, state: Mutex::new(AheadState { next: 0, made: Default::default(), sent: 0, stopped: false }), changed: parking_lot::Condvar::new() }
	}

	/// Frame `index`: made by a helper (waiting for it while one makes it), else made here.
	#[doc(hidden)]
	pub fn take(&self, index: usize, build: &(dyn Fn(usize) -> T + Sync)) -> T {
		let mut state = self.state.lock();
		loop {
			if let Some(built) = state.made.remove(&index) {
				return built;
			}
			if state.next <= index {
				state.next = index + 1;
				drop(state);
				return build(index);
			}
			self.changed.wait(&mut state);
		}
	}

	#[doc(hidden)]
	pub fn sent(&self, index: usize) {
		self.state.lock().sent = index + 1;
		self.changed.notify_all();
	}

	#[doc(hidden)]
	pub fn stop(&self) {
		self.state.lock().stopped = true;
		self.changed.notify_all();
	}

	/// A helper's loop: the next frame nobody has, while it is within [`SCENES_AHEAD`] of the queue's
	/// end, until the clip ends or the producer stops.
	#[doc(hidden)]
	pub fn help(&self, build: &(dyn Fn(usize) -> T + Sync)) {
		let mut state = self.state.lock();
		loop {
			if state.stopped || state.next >= self.count {
				return;
			}
			if state.next >= state.sent + 2 * SCENES_AHEAD {
				self.changed.wait(&mut state);
				continue;
			}
			let index = state.next;
			state.next += 1;
			drop(state);
			let built = build(index);
			state = self.state.lock();
			state.made.insert(index, built);
			self.changed.notify_all();
		}
	}
}

/// A document a clip's producer drew a moment of, with the playback resolved against it (none: the
/// builder's own document, for a playback that changes no property), and its roots no moment changes
/// once extracted.
#[doc(hidden)]
pub struct Kept<'s> {
	document: Option<Document>,
	resolved: scene::playback::Resolved<'s>,
	roots: Option<scene::extract::RootReuse>,
}

/// Picks the kept document/resolved entry closest behind `time` (largest `resolved.time()` at or before the moment
/// `time` stands at: [`scene::playback::Resolved::moment`]) so incremental emitter/trail/beam scans continue forward
/// rather than rewinding to `t = 0`.
fn take_kept<'s>(kept: &Mutex<Vec<Kept<'s>>>, time: f32) -> Option<Kept<'s>> {
	let mut list = kept.lock();
	if list.is_empty() {
		return None;
	}
	let best = list
		.iter()
		.enumerate()
		.filter(|(_, entry)| entry.resolved.time() <= entry.resolved.moment(time) + 1e-6)
		.max_by(|(_, a), (_, b)| a.resolved.time().total_cmp(&b.resolved.time()))
		.or_else(|| list.iter().enumerate().min_by(|(_, a), (_, b)| a.resolved.time().total_cmp(&b.resolved.time())))
		.map(|(index, _)| index)?;
	Some(list.swap_remove(best))
}

/// Whether each of a clip's threads reads the input again for a document that shares nothing
/// (`R_OBJECT_DOCUMENT_PER_THREAD=1`), as before copies shared their instances.
fn a_document_per_thread() -> bool {
	std::env::var("R_OBJECT_DOCUMENT_PER_THREAD").as_deref() == Ok("1")
}

/// Whether a frame whose scene and camera are the frame before's ([`same_scene`]) is that frame's image
/// again, not drawn (`R_OBJECT_FRAME_REUSE`: `off`, or `check`: drawn all the same and its pixels compared
/// with the frame before's, an error where they differ).
fn frame_reuse() -> Reuse {
	static REUSE: OnceLock<Reuse> = OnceLock::new();
	*REUSE.get_or_init(|| match std::env::var("R_OBJECT_FRAME_REUSE").as_deref() {
		Ok("off") => Reuse::Off,
		Ok("check") => Reuse::Check,
		_ => Reuse::On,
	})
}

/// Every moment of `times` of `job` made with its untouched roots extracted once and compared with
/// the whole extraction (`R_OBJECT_SCENE_REUSE=check`, without a GPU): the frames compared, the roots
/// extracted once, and both ways' milliseconds (examples/scene_reuse.rs over recordings on disk).
#[doc(hidden)]
pub fn check_scene_reuse(job: &VideoJob, scenes: &SceneCache, times: &[f32]) -> Result<(usize, usize, usize, f64, f64)> {
	let builder = Builder::new(|| Ok(std::fs::read(&job.input)?), job, scenes)?;
	if builder.fixed.is_some() || builder.lit.is_some() {
		return Ok((0, 0, 0, 0.0, 0.0));
	}
	let held = Mutex::new(Vec::new());
	let (mut whole_ms, mut reused_ms) = (0.0, 0.0);
	for &time in times {
		let started = Instant::now();
		let _ = builder.scene_checked(time, Some(&held), Reuse::Off, true)?;
		whole_ms += started.elapsed().as_secs_f64() * 1000.0;
		let started = Instant::now();
		let _ = builder.scene_checked(time, Some(&held), Reuse::On, true)?;
		reused_ms += started.elapsed().as_secs_f64() * 1000.0;
		builder.scene_checked(time, Some(&held), Reuse::Check, true)?;
	}
	let kept = held.lock();
	let (reused, roots) = kept.iter().find_map(|kept| kept.roots.as_ref().zip(kept.document.as_ref()).map(|(roots, document)| (roots.count(), document.roots.len()))).unwrap_or((0, 0));
	Ok((times.len(), reused, roots, whole_ms, reused_ms))
}

/// Whether two frames' scenes draw the same image under the same camera: every field but the warnings
/// (they are merged either way), the moment (but for a ForceField's texture, which moves with it) and the terrain (its drawn
/// parts are compared), compared value for value, the cheap ones first. Scenes of different
/// documents (a producer's helpers each read the file again) name their instances by other referents
/// and never compare equal: the frame is drawn.
#[doc(hidden)]
pub fn same_scene(a: &Scene, b: &Scene) -> bool {
	let Scene { parts, lights, beams, highlights, kept_glass, particles, trails, guis, skipped_guis: _, environment, materials, warnings: _, lineage, live, setting, time, play, folder: _, live_edits: _, terrain: _, camera: _ } = a;
	*live == b.live
		&& *play == b.play
		&& *setting == b.setting
		&& parts.len() == b.parts.len()
		&& *environment == b.environment
		&& *materials == b.materials
		&& *kept_glass == b.kept_glass
		&& *lights == b.lights
		&& *highlights == b.highlights
		&& *beams == b.beams
		&& *trails == b.trails
		&& *guis == b.guis
		&& *particles == b.particles
		&& *parts == b.parts
		&& *lineage == b.lineage
		&& (*time == b.time || !parts.iter().any(|part| part.forcefield_texture().is_some()))
}

/// The most frames whose GUIs are found together ([`find_guis`]), and how many found wait for their
/// upload: their images are in memory meanwhile (13 telegraphs: 34 MB a frame).
const GUI_FRAMES: usize = 16;
const FOUND_FRAMES: usize = 8;
/// Scenes made ahead of the GUI stage: as many as it finds together for a clip with GUIs, a few
/// otherwise (each cosmetic's 2-3 MB; the producer outpaces the draws).
#[doc(hidden)]
pub const SCENES_AHEAD: usize = 8;
/// A clip's second and third frames both taking longer than this to make start a helper for every
/// [`EARLY_HELPERS_PACE_MS`] of the quicker one's time, up to [`EARLY_HELPERS`] ([`Builder::produce`]): a cosmetic's take
/// 2-4 ms and start none.
/// Only with more than [`EARLY_HELPERS_FREE`] of memory free and no other clip making scenes in this
/// process ([`early_helpers_roomy`]): their documents sooner cost a map sim ~200 MB more at its peak.
const EARLY_HELPERS_FROM_MS: f64 = 5.0;
/// The pace the draws take a clip's scenes at, about: the early helpers are as many as make scenes come that fast.
const EARLY_HELPERS_PACE_MS: f64 = 2.5;
const EARLY_HELPERS: usize = 6;
#[doc(hidden)]
pub const EARLY_HELPERS_FREE: u64 = 8 << 30;
/// Minimum frames still left after frame 2 before spawning early helper threads (avoids re-parsing
/// and re-resolving large playbacks on short sparse `--times` sheets).
const EARLY_HELPERS_MIN_REMAINING: usize = 16;

/// Whether a clip has room for its early helpers: no other clip is making scenes in this process, and more
/// than [`EARLY_HELPERS_FREE`] of memory is free. Where free memory is not known (`free` none: off Windows,
/// [`crate::available_memory`]) memory holds them back no more than it holds a job back there (docs/service.md
/// "Memory admission and concurrency limits": no floors, queues or caps), so a clip there starts them by its frames' times alone.
#[doc(hidden)]
pub fn early_helpers_roomy(free: Option<u64>, others: usize) -> bool {
	others == 0 && free.is_none_or(|free| free > EARLY_HELPERS_FREE)
}

/// Clips making scenes in this process now (the service's jobs side by side).
static PRODUCING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Producer helpers in this process now, every clip's together ([`HelperSlot`]).
static HELPERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// One of the process's producer helpers: as many in all as one clip may start (one a worker thread less
/// one), not that many a clip. Each holds a document of its own (a cutscene's ~135 MB), and the
/// scenes they make share rayon's threads: four cutscenes side by side in one service started 7 each,
/// 1.2-1.5 GB more at the peak than with one each, in the same wall time (66.4-66.7 s against 63.8-68.4).
struct HelperSlot;

impl HelperSlot {
	fn take(most: usize) -> Option<Self> {
		let mut helpers = HELPERS.load(std::sync::atomic::Ordering::Acquire);
		while helpers < most {
			match HELPERS.compare_exchange_weak(helpers, helpers + 1, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire) {
				Ok(_) => return Some(Self),
				Err(current) => helpers = current,
			}
		}
		None
	}
}

impl Drop for HelperSlot {
	fn drop(&mut self) {
		HELPERS.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
	}
}

/// One clip counted in [`PRODUCING`] while it lives.
struct Producing;

impl Producing {
	fn new() -> Self {
		PRODUCING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		Self
	}
}

impl Drop for Producing {
	fn drop(&mut self) {
		PRODUCING.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
	}
}

/// The GUI stage between the producer and the draws: the GUI images of every batch of scenes the
/// producer has ready (as many as wait, up to [`GUI_FRAMES`]), found in one go
/// ([`Renderer::resolve_clip_guis`]: from the GPU cache, disk or one set of r-interface calls), so that an
/// animated GUI costs a share of a few r-interface calls rather than one each frame, and no draw waits on
/// r-interface with its GPU memory admitted. Frames go on in order, each with its camera's GUIs. `times` are the clip's moments
/// (Roblox's own GUI over a recording of play is drawn for frames to come too: [`ClipGuis`]).
fn find_guis(renderer: &Renderer, view: &ViewRequest, cameras: &[CameraSpec], times: &[f32], receiver: Receiver<Result<(Scene, PreparedSky, FrameTiming)>>, sender: SyncSender<Result<(Scene, PreparedSky, FrameTiming, FrameGuis)>>) {
	let mut index = 0;
	let mut clip = ClipGuis::new(times);
	while let Ok(first) = receiver.recv() {
		let mut batch = vec![first];
		while batch.len() < GUI_FRAMES
			&& let Ok(more) = receiver.try_recv()
		{
			batch.push(more);
		}
		let requests: Vec<ViewRequest> = (0..batch.len())
			.map(|offset| {
				let mut request = view.clone();
				if let Some(camera) = cameras.get(index + offset) {
					request.camera = camera.clone();
				}
				request
			})
			.collect();
		let frames: Vec<(&Scene, &ViewRequest)> = batch.iter().zip(&requests).filter_map(|(built, request)| built.as_ref().ok().map(|(scene, ..)| (scene, request))).collect();
		clip.resolving(index + batch.len());
		let mut found = renderer.resolve_clip_guis(&frames, Some(&mut clip)).into_iter();
		for built in batch {
			let frame = built.map(|(scene, sky, timing)| (scene, sky, timing, found.next().unwrap_or_default()));
			if sender.send(frame).is_err() {
				return;
			}
			index += 1;
		}
	}
}

/// The frame after the one drawing, taken from the queue while that one's commands were recorded (video::run_admitted):
/// as it came, or with its preparation under way on a thread of its own (render::Renderer::prepare_frame), its scene
/// moved there and back.
enum NextFrame<'scope, 'r> {
	Taken(Box<Result<(ReadyFrame, f64)>>),
	Preparing {
		rest: (FrameTiming, crate::render::guis::GuiTextures, HashMap<crate::render::guis::GuiKey, String>, Vec<String>, f64),
		handle: std::thread::ScopedJoinHandle<'scope, (Scene, Result<crate::render::FrameAhead<'r>>)>,
	},
}

/// A frame ready to draw: its scene, its sky's maps, its build timings, its GUI textures on the GPU,
/// any per-key GUI failures, and what went wrong finding them.
type ReadyFrame = (Scene, PreparedSky, FrameTiming, crate::render::guis::GuiTextures, HashMap<crate::render::guis::GuiKey, String>, Vec<String>);

/// The upload stage between the GUI stage and the draws: each frame's GUI images onto the GPU while
/// the frames before it draw (7.7 ms a frame of 13 telegraphs in the draw loop before), a frame or
/// two ahead, so that only the frames about to draw hold them in GPU memory.
fn upload_guis(renderer: &Renderer, receiver: Receiver<Result<(Scene, PreparedSky, FrameTiming, FrameGuis)>>, sender: SyncSender<Result<(ReadyFrame, f64)>>) {
	for found in receiver {
		let ready = found.map(|(scene, sky, timing, guis)| {
			let started = Instant::now();
			let mut warnings = Vec::new();
			let (textures, skipped) = renderer.upload_frame_guis_reported(guis, &mut warnings);
			((scene, sky, timing, textures, skipped, warnings), started.elapsed().as_secs_f64() * 1000.0)
		});
		if sender.send(ready).is_err() {
			return;
		}
	}
}

/// Up to `count` indices spread over `0..frames`, the first and the last among them.
#[doc(hidden)]
pub fn spread(frames: usize, count: usize) -> Vec<usize> {
	if frames == 0 || count == 0 {
		return Vec::new();
	}
	if count == 1 || frames == 1 {
		return vec![0];
	}
	let mut indices: Vec<usize> = (0..count).map(|index| ((index as f64 * (frames - 1) as f64) / (count - 1) as f64).round() as usize).collect();
	indices.dedup();
	indices
}

/// Every frame's camera, and the box they frame.
type Framing = (Vec<CameraSpec>, Option<(Vec3, Vec3)>);

/// Each frame's camera: a camera track's key at its moment; else an orbit fitted once to the box every
/// sampled moment draws (or the box or instance given), the same distance all round when it turns;
/// any other camera as given. Also the box framed.
fn cameras<'s>(renderer: &Renderer, builder: &'s Builder, times: &[f32], job: &VideoJob, track: Option<&[CameraKey]>, held: &Mutex<Vec<Kept<'s>>>) -> Result<Framing> {
	if let Some(track) = track.filter(|track| !track.is_empty()) {
		let frames = builder.playback.frames.as_deref();
		return Ok((times.iter().map(|&time| track_camera(track, time, frames).0).collect(), None));
	}
	let (width, height) = (job.view.width.max(1), job.view.height.max(1));
	let CameraSpec::Orbit { yaw, pitch, distance, padding, target, fov } = job.view.camera else {
		return Ok((vec![job.view.camera.clone(); times.len()], None));
	};
	let framed = match (&job.frame, &job.focus) {
		(Some([min, max]), _) => Some((Vec3::from(*min).min(Vec3::from(*max)), Vec3::from(*min).max(Vec3::from(*max)))),
		_ if distance.is_some() && target.is_some() => None,
		(None, focus) => {
			let samples = spread(times.len(), 9);
			// on the clip's own document, one moment after another (each spread over the cores)
			if let Some(focus) = focus {
				let moments: Vec<_> = samples
					.iter()
					.map(|&index| {
						let scene = builder.scene_with(times[index], Some(held))?;
						Ok((scene.bounds_near(focus), scene.bounds_at(focus)))
					})
					.collect::<Result<_>>()?;
				// (a moment whose focus is all parked out of the world frames nothing where another's isn't)
				let (near, any): (Vec<_>, Vec<_>) = moments.into_iter().unzip();
				let joined = |boxes: Vec<Option<(Vec3, Vec3)>>| boxes.into_iter().flatten().reduce(|(low, high), (min, max)| (low.min(min), high.max(max)));
				Some(joined(near).or_else(|| joined(any)).with_context(|| format!("focus {focus:?}: no part or effect is at or under it at any moment"))?)
			} else {
				let moments: Vec<Result<Drawn>> = samples
					.iter()
					.map(|&index| {
						let scene = builder.scene_with(times[index], Some(held))?;
						Ok(drawn(renderer, scene.framing_subject().as_ref().unwrap_or(&scene)))
					})
					.collect();
				clip_box(moments.into_iter().collect::<Result<Vec<_>>>()?)
			}
		}
	};
	let Some(bounds) = framed else {
		return Ok((vec![job.view.camera.clone(); times.len()], None));
	};
	let orbit_at = |index: usize| yaw + job.orbit * index as f32 / times.len().max(1) as f32;
	// one distance for the clip: the farthest any yaw it turns through needs
	let yaws: Vec<f32> = if job.orbit == 0.0 { vec![yaw] } else { (0..24).map(|step| yaw + job.orbit * step as f32 / 24.0).collect() };
	let mut fitted = distance;
	let mut center = target;
	for sample in yaws {
		if let CameraSpec::Orbit { distance: Some(needed), target: Some(middle), .. } = (CameraSpec::Orbit { yaw: sample, pitch, distance, padding, target, fov }).framing(bounds, width, height) {
			fitted = Some(fitted.map_or(needed, |known: f32| known.max(needed)));
			center = Some(middle);
		}
	}
	let cameras = (0..times.len()).map(|index| CameraSpec::Orbit { yaw: orbit_at(index), pitch, distance: fitted, padding, target: center, fov }).collect();
	Ok((cameras, Some(bounds)))
}

/// The playback of a clip whose model has parts the game keeps under the camera (scene::follow): a
/// motion key for each such part at every frame's moment, where it stands for that frame's camera
/// (the first key holds before the clip starts), so their emitters' particles stay in the world where
/// they were emitted as the camera moves on, as the game's are. None when no emitter rides on one.
fn follow_playback<'s>(builder: &'s Builder, held: &Mutex<Vec<Kept<'s>>>, job: &VideoJob, cameras: &[CameraSpec], framed: Option<(Vec3, Vec3)>, times: &[f32]) -> Result<Option<Playback>> {
	let Some(&first) = times.first() else { return Ok(None) };
	let scene = builder.scene_state_with(first, Some(held))?;
	let mut parts: Vec<(String, scene::follow::Follow)> = Vec::new();
	for emitter in &scene.particles {
		let Some(follow) = emitter.follow else { continue };
		let Some(part) = scene.lineage.get(&emitter.path).and_then(|lineage| lineage.len().checked_sub(1 + follow.levels as usize).map(|index| lineage[index].as_ref())) else { continue };
		if !parts.iter().any(|(path, _)| path == part) {
			parts.push((part.to_owned(), follow));
		}
	}
	if parts.is_empty() {
		return Ok(None);
	}
	let (width, height) = (job.view.width.max(1), job.view.height.max(1));
	let placed: Vec<crate::render::camera::Camera> = cameras.iter().map(|spec| spec.place(framed, width, height)).collect();
	let mut playback = builder.playback.clone();
	for (path, follow) in parts {
		// a playback that moves the part already says where it is
		if playback.motion.iter().any(|motion| motion.target == path) {
			continue;
		}
		let keys = times
			.iter()
			.zip(&placed)
			.map(|(&at, camera)| {
				let at_camera = follow.position(camera.eye, -Vec3::from(camera.world.matrix3.z_axis));
				scene::playback::MotionKey { at, cframe: vec![at_camera.x, at_camera.y, at_camera.z], easing: None, direction: None }
			})
			.collect();
		playback.motion.push(scene::playback::Motion { target: path, keys, relative: false, tagged: Some(scene::follow::TAG.to_string()), physics_from: None });
	}
	Ok(Some(playback))
}

/// Where frames go: x264 in the process into r-object's MP4, ffmpeg's stdin, r-object's animated PNG, or a folder
/// of PNGs.
enum Encoder {
	#[cfg(r_object_x264)]
	X264 { encoder: crate::x264::Encoder, mp4: crate::mp4::Mp4Writer, sei: Vec<u8>, temporary: PathBuf, target: PathBuf, defer_finish: bool },
	Nvenc { encoder: crate::nvenc::Encoder, mp4: crate::mp4::Mp4Writer, temporary: PathBuf, target: PathBuf, defer_finish: bool },
	Ffmpeg { child: std::process::Child, input: Option<std::fs::File>, errors: std::thread::JoinHandle<String>, temporary: PathBuf, target: PathBuf, name: String, nv12: bool },
	Apng { writer: Box<crate::apng::Writer>, temporary: PathBuf, target: PathBuf },
	Frames { dir: PathBuf, width: u32, height: u32 },
}

/// An encoder started with its clip ([`run`]): one the clip never fed (it failed before its frames)
/// has its process stopped and its partial file removed.
struct EncoderStarted(Option<Encoder>);

impl EncoderStarted {
	fn take(mut self) -> Encoder {
		self.0.take().expect("the encoder, once")
	}
}

impl Drop for EncoderStarted {
	fn drop(&mut self) {
		match self.0.take() {
			Some(Encoder::Ffmpeg { mut child, input, temporary, .. }) => {
				drop(input);
				let _ = child.kill();
				let _ = child.wait();
				let _ = std::fs::remove_file(&temporary);
			}
			Some(Encoder::Apng { writer, temporary, .. }) => {
				drop(writer);
				let _ = std::fs::remove_file(&temporary);
			}
			#[cfg(r_object_x264)]
			Some(Encoder::X264 { encoder, mp4, temporary, .. }) => {
				drop((encoder, mp4));
				let _ = std::fs::remove_file(&temporary);
			}
			Some(Encoder::Nvenc { encoder, mp4, temporary, .. }) => {
				drop((encoder, mp4));
				let _ = std::fs::remove_file(&temporary);
			}
			_ => {}
		}
	}
}

/// The job's copies being made ([`VideoCopy`]): an ffmpeg each, fed every frame's NV12 by a writer
/// thread of its own, so the clip's encoder only copies the frame once and goes on (writing on the
/// encoder's thread slowed a 4K clip's frames 14.2 -> 16.1 ms). One that stops (no NVENC, a bad
/// argument) takes no more frames and says why; the clip goes on. Dropped unfinished (the clip
/// failed), each is stopped and its partial file removed.
struct CopyRuns {
	runs: Vec<CopyRun>,
	/// Frames' buffers, each taken again once no writer holds it
	buffers: Vec<Arc<Vec<u8>>>,
}

/// Frames a copy's writer may have queued before the clip's encoder waits for it.
const COPY_QUEUE: usize = 4;

struct CopyRun {
	child: std::process::Child,
	/// To the writer, which holds ffmpeg's stdin; none once it stopped
	frames: Option<SyncSender<Arc<Vec<u8>>>>,
	writer: Option<std::thread::JoinHandle<std::io::Result<()>>>,
	errors: Option<std::thread::JoinHandle<String>>,
	temporary: PathBuf,
	target: PathBuf,
}

impl CopyRuns {
	fn none() -> CopyRuns {
		CopyRuns { runs: Vec::new(), buffers: Vec::new() }
	}

	fn start(copies: &[VideoCopy], ffmpeg: Option<&Path>, (width, height): (u32, u32), fps: f32) -> Result<CopyRuns> {
		// (a copy that cannot start stops the ones before it: dropped)
		let mut started = CopyRuns::none();
		for copy in copies {
			let ffmpeg = ffmpeg.context("a copy needs ffmpeg (R_OBJECT_FFMPEG, PATH or winget's Gyan.FFmpeg)")?;
			let muxer = match copy.file.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase).as_deref() {
				Some("mp4" | "m4v") => "mp4",
				Some("mov") => "mov",
				Some("mkv") => "matroska",
				Some("webm") => "webm",
				_ => bail!("copy {}: an .mp4, .m4v, .mov, .mkv or .webm file", copy.file.display()),
			};
			if let Some(parent) = copy.file.parent().filter(|parent| !parent.as_os_str().is_empty()) {
				std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
			}
			let temporary = output::temporary_of(&copy.file);
			let rate = format!("{}", (fps * 1000.0).round() / 1000.0);
			let tags = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "iec61966-2-1", "-color_range", "tv", "-chroma_sample_location", "center"];
			let mut command = Command::new(ffmpeg);
			r_object_assets::hide_api_key(&mut command);
			command.args(["-hide_banner", "-nostats", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "nv12", "-s", &format!("{width}x{height}"), "-framerate", &rate]);
			command.args(tags).args(["-i", "-"]).args(&copy.args).args(tags);
			command.args(["-f", muxer]).arg(&temporary).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
			let input = encoder_input(&mut command);
			below_normal(&mut command);
			let child = command.spawn().with_context(|| format!("starting {}", ffmpeg.display()))?;
			started.runs.push(CopyRun { child, frames: None, writer: None, errors: None, temporary, target: copy.file.clone() });
			let run = started.runs.last_mut().expect("the one just started");
			let mut stderr = run.child.stderr.take().context("ffmpeg's stderr")?;
			run.errors = Some(std::thread::spawn(move || {
				let mut text = String::new();
				let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
				text
			}));
			let mut input: Box<dyn Write + Send> = match input {
				Some(file) => Box::new(file),
				None => Box::new(run.child.stdin.take().context("ffmpeg's stdin")?),
			};
			let (frames, queue) = sync_channel::<Arc<Vec<u8>>>(COPY_QUEUE);
			run.writer = Some(std::thread::Builder::new().name("r-object-copy".into()).spawn(move || -> std::io::Result<()> {
				for frame in queue {
					input.write_all(&frame)?;
				}
				Ok(())
			})?);
			run.frames = Some(frames);
		}
		Ok(started)
	}

	fn is_empty(&self) -> bool {
		self.runs.is_empty()
	}

	/// One frame's NV12 copied once, into a buffer every copy's writer takes.
	fn write(&mut self, nv12: &[u8]) {
		if self.runs.iter().all(|run| run.frames.is_none()) {
			return;
		}
		let mut frame = match self.buffers.iter().position(|buffer| Arc::strong_count(buffer) == 1) {
			Some(index) => self.buffers.swap_remove(index),
			None => Arc::new(Vec::with_capacity(nv12.len())),
		};
		let bytes = Arc::get_mut(&mut frame).expect("a buffer no writer holds");
		bytes.clear();
		bytes.extend_from_slice(nv12);
		for run in &mut self.runs {
			if let Some(frames) = &run.frames
				&& frames.send(frame.clone()).is_err()
			{
				run.frames = None;
			}
		}
		self.buffers.push(frame);
	}

	/// Each copy's input closed, its ffmpeg waited for and its file put in place.
	fn finish(mut self) -> Vec<CopyResult> {
		let started = Instant::now();
		std::mem::take(&mut self.runs)
			.into_iter()
			.map(|mut run| {
				drop(run.frames.take());
				let broken = run.writer.take().and_then(|writer| writer.join().unwrap_or_else(|_| Err(std::io::Error::other("its writer panicked"))).err());
				let status = run.child.wait();
				let said = run.errors.take().and_then(|errors| errors.join().ok()).unwrap_or_default();
				let error = match status {
					Ok(status) if status.success() && broken.is_none() => std::fs::rename(&run.temporary, &run.target).err().map(|error| format!("writing {}: {error}", run.target.display())),
					Ok(status) => Some(format!("ffmpeg ({status}): {}{}", said.trim().lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" / "), broken.map(|broken| format!(" / {broken}")).unwrap_or_default())),
					Err(error) => Some(format!("ffmpeg: {error}")),
				};
				if error.is_some() {
					let _ = std::fs::remove_file(&run.temporary);
				}
				CopyResult { file: run.target.clone(), written: error.is_none(), error, waited_ms: started.elapsed().as_secs_f64() * 1000.0 }
			})
			.collect()
	}
}

impl Drop for CopyRuns {
	fn drop(&mut self) {
		for mut run in self.runs.drain(..) {
			drop(run.frames.take());
			// a writer stuck on a full pipe fails once its ffmpeg is gone
			let _ = run.child.kill();
			if let Some(writer) = run.writer.take() {
				let _ = writer.join();
			}
			let _ = run.child.wait();
			let _ = std::fs::remove_file(&run.temporary);
		}
	}
}

enum OutputFrame<'a> {
	/// A frame drawn: its pixels once the GPU has them, its contact-sheet index, whether the encoder keeps
	/// its pixels for a frame repeating it, and (`R_OBJECT_FRAME_REUSE=check`) whether they must be the kept
	/// ones.
	Drawn { view: Box<PendingView<'a>>, sheet: Option<usize>, keep: bool, compare: bool },
	/// The frame before's image again: its scene and camera the same ([`same_scene`]).
	Repeat,
}

struct EncodedVideo {
	name: String,
	profile: OutputProfile,
	thumbnails: Vec<(usize, Vec<u8>)>,
	/// Each frame's, in order.
	brightness: Vec<Brightness>,
	/// Each frame's encoder-side GPU readback wait time (ms), in order.
	readback_ms: Vec<f64>,
	copies: Vec<CopyResult>,
	/// Open MP4 waiting for the sound thread's AAC track ([`PendingMp4::finish_with_audio`]).
	pending_mp4: Option<PendingMp4>,
}

impl Encoder {
	/// What encodes the clip, as the summary's `encoder` names it.
	fn name(&self) -> String {
		match self {
			#[cfg(r_object_x264)]
			Encoder::X264 { .. } => "x264".into(),
			Encoder::Nvenc { .. } => "nvenc".into(),
			Encoder::Ffmpeg { name, .. } => name.clone(),
			Encoder::Apng { .. } => "apng".into(),
			Encoder::Frames { .. } => "png".into(),
		}
	}

	/// Whether it takes each frame as NV12 (an MP4's), which a [`VideoCopy`] is fed.
	fn takes_nv12(&self) -> bool {
		match self {
			#[cfg(r_object_x264)]
			Encoder::X264 { .. } => true,
			Encoder::Nvenc { .. } => true,
			Encoder::Ffmpeg { nv12, .. } => *nv12,
			_ => false,
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn new(format: VideoFormat, ffmpeg: Option<&Path>, out: &Path, (width, height): (u32, u32), fps: f32, frames: usize, nvenc: Option<crate::nvenc::Rate>, audio_frames: Option<usize>) -> Result<Encoder> {
		match format {
			VideoFormat::Mp4 if nvenc.is_some() => {
				let target = out.join(format.file_name());
				let temporary = crate::output::temporary_of(&target);
				let rate = crate::mp4::frame_rate(fps);
				let mut encoder = crate::nvenc::Encoder::open(&crate::nvenc::Settings { width, height, fps: rate, rate: nvenc.expect("checked") })?;
				let headers = encoder.headers()?;
				let mp4 = match audio_frames {
					Some(af) => crate::mp4::Mp4Writer::create_for_audio(&temporary, width, height, rate, &headers.sps, &headers.pps, frames, "r-object nvenc", true, af)?,
					None => crate::mp4::Mp4Writer::create(&temporary, width, height, rate, &headers.sps, &headers.pps, frames, "r-object nvenc", true)?,
				};
				Ok(Encoder::Nvenc { encoder, mp4, temporary, target, defer_finish: audio_frames.is_some() })
			}
			VideoFormat::Png => {
				let dir = out.join(format.file_name());
				if dir.is_dir() {
					std::fs::remove_dir_all(&dir).with_context(|| format!("clearing {}", dir.display()))?;
				}
				std::fs::create_dir_all(&dir)?;
				Ok(Encoder::Frames { dir, width, height })
			}
			VideoFormat::Apng => {
				let target = out.join(format.file_name());
				let temporary = crate::output::temporary_of(&target);
				// each frame the rectangle that changed, packed on the thread pool (crate::apng)
				let writer = Box::new(crate::apng::Writer::create(&temporary, (width, height), frames as u32, (100, (fps * 100.0).round().clamp(1.0, 65535.0) as u16))?);
				Ok(Encoder::Apng { writer, temporary, target })
			}
			#[cfg(r_object_x264)]
			VideoFormat::Mp4 if x264_in_process(format)? => {
				let target = out.join(format.file_name());
				let temporary = crate::output::temporary_of(&target);
				let rate = crate::mp4::frame_rate(fps);
				let settings = crate::x264::Settings { width, height, fps: rate, preset: X264_PRESET.into(), crf: X264_CRF, threads: x264_threads(width, height) };
				let mut encoder = crate::x264::Encoder::open(&settings)?;
				let headers = encoder.headers()?;
				let mp4 = match audio_frames {
					Some(af) => crate::mp4::Mp4Writer::create_for_audio(&temporary, width, height, rate, &headers.sps, &headers.pps, frames, "r-object x264", false, af)?,
					None => crate::mp4::Mp4Writer::create(&temporary, width, height, rate, &headers.sps, &headers.pps, frames, "r-object x264", false)?,
				};
				Ok(Encoder::X264 { encoder, mp4, sei: headers.sei, temporary, target, defer_finish: audio_frames.is_some() })
			}
			_ => {
				let ffmpeg = ffmpeg.context("no ffmpeg")?;
				let listed = ffmpeg_encoders(ffmpeg)?;
				let choice = std::env::var("R_OBJECT_VIDEO_ENCODER").unwrap_or_else(|_| "auto".into());
				let name = video_encoder(format, ffmpeg, &listed, width, height, &choice)?;
				let target = out.join(format.file_name());
				let temporary = crate::output::temporary_of(&target);
				let rate = format!("{}", (fps * 1000.0).round() / 1000.0);
				let mut command = Command::new(ffmpeg);
				r_object_assets::hide_api_key(&mut command);
				let nv12 = format == VideoFormat::Mp4;
				command.args(["-hide_banner", "-nostats", "-loglevel", "error", "-y", "-filter_threads", "2", "-f", "rawvideo", "-pix_fmt", if nv12 { "nv12" } else { "rgba" }, "-s", &format!("{width}x{height}"), "-framerate", &rate]);
				if nv12 {
					command.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "iec61966-2-1", "-color_range", "tv", "-chroma_sample_location", "center"]);
				}
				command.args(["-i", "-"]);
				match (format, name) {
					(VideoFormat::Mp4, "libx264") => command.args(x264_arguments(width, height)),
					(VideoFormat::Mp4, "h264_nvenc") => { nvenc_options(&mut command); &mut command },
					(VideoFormat::Mp4, other) => command.args(["-c:v", other, "-b:v", "8M", "-pix_fmt", "yuv420p"]),
					(VideoFormat::Webm, "libvpx-vp9") => command.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-crf", "30", "-b:v", "0", "-deadline", "realtime", "-cpu-used", "8", "-row-mt", "1", "-auto-alt-ref", "0"]),
					(VideoFormat::Webm, other) => command.args(["-c:v", other, "-pix_fmt", "yuva420p", "-crf", "10", "-b:v", "4M", "-auto-alt-ref", "0"]),
					(_, _) => command.args(["-filter_complex", "[0:v]split[a][b];[a]palettegen=stats_mode=diff:reserve_transparent=1[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle:alpha_threshold=128", "-loop", "0"]),
				};
				let muxer = match format {
					VideoFormat::Mp4 => "mp4",
					VideoFormat::Webm => "webm",
					_ => "gif",
				};
				if format == VideoFormat::Mp4 {
					command.args(["-movflags", "+faststart", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "iec61966-2-1", "-color_range", "tv", "-chroma_sample_location", "center"]);
				}
				command.args(["-f", muxer]).arg(&temporary).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
				let input = encoder_input(&mut command);
				below_normal(&mut command);
				let mut child = command.spawn().with_context(|| format!("starting {}", ffmpeg.display()))?;
				let mut stderr = child.stderr.take().context("ffmpeg's stderr")?;
				let errors = std::thread::spawn(move || {
					let mut text = String::new();
					let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
					text
				});
				Ok(Encoder::Ffmpeg { child, input, errors, temporary, target, name: name.to_string(), nv12 })
			}
		}
	}

	/// Takes every frame `receiver` gives (to `copies` too), then finishes the file and theirs.
	fn consume<'r>(self, receiver: Receiver<OutputFrame<'r>>, (width, height): (u32, u32), mut copies: CopyRuns) -> Result<EncodedVideo> {
		let mut profile = OutputProfile::default();
		let mut kept = Vec::new();
		let mut brightness = Vec::new();
		let mut readback_ms = Vec::new();
		let (tile_width, tile_height) = thumbnail_size(width, height);
		let nv12 = self.takes_nv12();
		// NVENC takes a frame in the time of a copy: its thread measures the frame itself, where x264's
		// hands that to the pool to encode meanwhile
		let inline = matches!(&self, Encoder::Nvenc { .. }) && copies.is_empty();
		// the last drawn frame's pixels, while a frame may repeat it
		let mut held: Option<crate::render::Held<'r>> = None;
		let mut consume = |frame: OutputFrame<'r>, write: &mut dyn FnMut(&[u8], &mut OutputProfile) -> Result<()>| -> Result<()> {
			let (view, sheet_index, keep, compare) = match frame {
				OutputFrame::Drawn { view, sheet, keep, compare } => (*view, sheet, keep, compare),
				OutputFrame::Repeat => {
					// the same pixels, so the same brightness
					let measured = *brightness.last().context("a repeated first frame")?;
					brightness.push(measured);
					readback_ms.push(0.0);
					return held.as_ref().context("a repeated frame with none kept")?.with(|pixels| {
						copies.write(pixels);
						write(pixels, &mut profile)
					})?;
				}
			};
			let mut stats = RenderStats::default();
			let earlier = held.take();
			let mut consume_pixels = |pixels: &[u8], rgba: Option<&[u8]>, gpu_stats: Option<crate::render::nv12::Nv12Stats>| -> Result<()> {
				if compare
					&& let Some(earlier) = &earlier
					&& !earlier.with(|kept| kept == pixels)?
				{
					bail!("R_OBJECT_FRAME_REUSE=check: frame {} (its scene and camera the frame before's) drew other pixels", brightness.len());
				}
				let sheet = match sheet_index {
					Some(_) => Some(rgba.context("sheet RGBA readback")?),
					None => None,
				};
				let gpu_measured = gpu_stats.map(|s| {
					let count = (width as u64 * height as u64).max(1) as f64;
					let mean = s.sum as f64 / count;
					Brightness { near_white: s.near_white as u64, bright: s.bright as u64, luma: ((mean - 16.0) / 219.0).clamp(0.0, 1.0) }
				});
				// the frame's brightness and its sheet thumbnail made on the thread pool while the encoder
				// takes it: on this thread they held up the next frame (a 1440p clip's brightness took
				// 0.93 ms a frame, 234 of its 564 ms, with a free encoder no less). When the GPU NV12 pass
				// already computed exact brightness stats, skip the full-frame CPU read completely.
				let (mut measured, mut thumbnail, mut measure_ms, mut thumbnail_ms) = (gpu_measured.unwrap_or_default(), None, 0.0, 0.0);
				let written = if gpu_measured.is_some() && sheet.is_none() && copies.is_empty() {
					write(pixels, &mut profile)
				} else if inline {
					if gpu_measured.is_none() {
						let started = Instant::now();
						measured = nv12_brightness(pixels, width as usize, height as usize);
						measure_ms = started.elapsed().as_secs_f64() * 1000.0;
					}
					if let Some(rgba) = sheet {
						let started = Instant::now();
						thumbnail = Some(downscale(rgba, width, height, tile_width, tile_height));
						thumbnail_ms = started.elapsed().as_secs_f64() * 1000.0;
					}
					write(pixels, &mut profile)
				} else {
					rayon::in_place_scope(|scope| {
						if gpu_measured.is_none() {
							scope.spawn(|_| {
								let started = Instant::now();
								measured = if nv12 { nv12_brightness(pixels, width as usize, height as usize) } else { rgba_brightness(pixels) };
								measure_ms = started.elapsed().as_secs_f64() * 1000.0;
							});
						}
						if let Some(rgba) = sheet {
							scope.spawn(|_| {
								let started = Instant::now();
								thumbnail = Some(downscale(rgba, width, height, tile_width, tile_height));
								thumbnail_ms = started.elapsed().as_secs_f64() * 1000.0;
							});
						}
						if !copies.is_empty() {
							scope.spawn(|_| copies.write(pixels));
						}
						write(pixels, &mut profile)
					})
				};
				profile.measure_ms += measure_ms;
				profile.thumbnail_ms += thumbnail_ms;
				if let (Some(index), Some(thumbnail)) = (sheet_index, thumbnail) {
					kept.push((index, thumbnail));
				}
				brightness.push(measured);
				written
			};
			let result = match (keep, nv12) {
				(false, true) => view.with_nv12(&mut stats, consume_pixels),
				(false, false) => view.with_rgba(&mut stats, |_, rgba| consume_pixels(rgba, Some(rgba), None)),
				(true, true) => view.with_nv12_held(&mut stats, consume_pixels).map(|(result, kept)| {
					held = Some(kept);
					result
				}),
				(true, false) => view.with_rgba_held(&mut stats, |_, rgba| consume_pixels(rgba, Some(rgba), None)).map(|(result, kept)| {
					held = Some(kept);
					result
				}),
			};
			drop(earlier);
			profile.readback_ms += stats.readback_ms;
			readback_ms.push(stats.readback_ms);
			result
		};
		let mut pending_mp4 = None;
		let name = self.name();
		match self {
			#[cfg(r_object_x264)]
			Encoder::X264 { mut encoder, mut mp4, sei, temporary, target, defer_finish } => {
				let mut flush_ms = 0.0;
				let written = (|| -> Result<Option<crate::mp4::Mp4Writer>> {
					// x264's version SEI goes before the first frame's units, as ffmpeg puts it (its MP4
					// keeps only the parameter sets aside)
					let mut first = Some(sei);
					let mut put = |packet: Option<crate::x264::Packet<'_>>, mp4: &mut crate::mp4::Mp4Writer| -> Result<()> {
						let Some(packet) = packet else { return Ok(()) };
						if packet.pts != packet.dts {
							bail!("x264 put out frame {} at {}: frames out of order", packet.pts, packet.dts);
						}
						match first.take().filter(|sei| !sei.is_empty()) {
							Some(sei) => mp4.write(&[sei.as_slice(), packet.data].concat(), packet.keyframe),
							None => mp4.write(packet.data, packet.keyframe),
						}
					};
					for (index, frame) in receiver.into_iter().enumerate() {
						consume(frame, &mut |nv12, profile| {
							let started = Instant::now();
							let packet = encoder.encode(Some(nv12), index as i64)?;
							put(packet, &mut mp4)?;
							profile.pipe_ms += started.elapsed().as_secs_f64() * 1000.0;
							Ok(())
						})?;
					}
					let started = Instant::now();
					while encoder.delayed() > 0 {
						let packet = encoder.encode(None, 0)?;
						put(packet, &mut mp4)?;
					}
					flush_ms = started.elapsed().as_secs_f64() * 1000.0;
					drop(encoder);
					if defer_finish { Ok(Some(mp4)) } else { mp4.finish()?; Ok(None) }
				})();
				profile.pipe_ms += flush_ms;
				match written {
					Ok(Some(mp4)) => pending_mp4 = Some(PendingMp4::new(mp4, temporary, target)),
					Ok(None) => std::fs::rename(&temporary, &target).with_context(|| format!("writing {}", target.display()))?,
					Err(error) => {
						let _ = std::fs::remove_file(&temporary);
						return Err(error);
					}
				}
			}
			Encoder::Nvenc { mut encoder, mut mp4, temporary, target, defer_finish } => {
				let written = (|| -> Result<Option<crate::mp4::Mp4Writer>> {
					for frame in receiver {
						consume(frame, &mut |nv12, profile| {
							let started = Instant::now();
							encoder.send(nv12)?;
							while let Some(packet) = encoder.receive()? {
								mp4.write_at(packet.data, packet.keyframe, packet.display)?;
							}
							profile.pipe_ms += started.elapsed().as_secs_f64() * 1000.0;
							Ok(())
						})?;
					}
					encoder.finish()?;
					while let Some(packet) = encoder.receive()? {
						mp4.write_at(packet.data, packet.keyframe, packet.display)?;
					}
					drop(encoder);
					if defer_finish { Ok(Some(mp4)) } else { mp4.finish()?; Ok(None) }
				})();
				match written {
					Ok(Some(mp4)) => pending_mp4 = Some(PendingMp4::new(mp4, temporary, target)),
					Ok(None) => std::fs::rename(&temporary, &target).with_context(|| format!("writing {}", target.display()))?,
					Err(error) => {
						let _ = std::fs::remove_file(&temporary);
						return Err(error);
					}
				}
			}
			Encoder::Frames { dir, width, height } => {
				for (index, frame) in receiver.into_iter().enumerate() {
					consume(frame, &mut |rgba, _| output::write_png(&dir.join(format!("{index:04}.png")), width, height, rgba, true))?;
				}
			}
			Encoder::Apng { mut writer, temporary, target } => {
				let mut finish_ms = 0.0;
				let written = (|| -> Result<()> {
					for frame in receiver {
						consume(frame, &mut |rgba, profile| {
							let started = Instant::now();
							writer.write(rgba)?;
							profile.pipe_ms += started.elapsed().as_secs_f64() * 1000.0;
							Ok(())
						})?;
					}
					let started = Instant::now();
					writer.finish()?;
					finish_ms = started.elapsed().as_secs_f64() * 1000.0;
					Ok(())
				})();
				profile.pipe_ms += finish_ms;
				if let Err(error) = written {
					let _ = std::fs::remove_file(&temporary);
					return Err(error);
				}
				std::fs::rename(&temporary, &target).with_context(|| format!("writing {}", target.display()))?;
			}
			Encoder::Ffmpeg { mut child, input, errors, temporary, target, name, .. } => {
				let mut stdin: Box<dyn Write> = match input {
					Some(file) => Box::new(file),
					None => Box::new(child.stdin.take().context("ffmpeg's stdin")?),
				};
				let mut broken = None;
				for frame in receiver {
					let written = consume(frame, &mut |pixels, profile| {
						let pipe_start = Instant::now();
						let written = stdin.write_all(pixels);
						profile.pipe_ms += pipe_start.elapsed().as_secs_f64() * 1000.0;
						Ok(written?)
					});
					if let Err(error) = written {
						broken = Some(error);
						break;
					}
				}
				drop(stdin);
				let status = child.wait()?;
				let errors = errors.join().unwrap_or_default();
				if !status.success() || broken.is_some() {
					let _ = std::fs::remove_file(&temporary);
					bail!("ffmpeg ({name}) failed: {}{}", errors.trim().lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" / "), broken.map(|error| format!(" / {error:#}")).unwrap_or_default());
				}
				std::fs::rename(&temporary, &target).with_context(|| format!("writing {}", target.display()))?;
			}
		}
		Ok(EncodedVideo { name, profile, thumbnails: kept, brightness, readback_ms, copies: copies.finish(), pending_mp4 })
	}
}

/// Draws `job`: every frame on `renderer` (each admitted within the GPU's free memory by `gpu`), the
/// video, the contact sheet and `summary.json` into its folder.
pub fn run(renderer: &Renderer, scenes: &SceneCache, job: &VideoJob, gpu: Option<&GpuGate>) -> Result<VideoResult> {
	run_with(renderer, scenes, job, gpu, None)
}

/// The marker a sheet-first clip leaves in its folder while it is finished ([`VideoResult::pending`]),
/// and the one a clip that failed after its sheet leaves (its error). Not `video.*`: an atomic write's
/// temporary is `<stem>.tmp<pid>` (output::write_atomic), the in-process encoder's file's too.
pub const PENDING_FILE: &str = "clip.pending";
pub const FAILED_FILE: &str = "clip.failed";

/// The clips one output folder takes are drawn one after another ([`run_with`]: a sheet-first clip
/// finishing in the background holds its folder until it is done).
fn folder_lock(out: &Path) -> Arc<Mutex<()>> {
	static FOLDERS: OnceLock<Mutex<HashMap<PathBuf, std::sync::Weak<Mutex<()>>>>> = OnceLock::new();
	let key = std::path::absolute(out).unwrap_or_else(|_| out.to_path_buf());
	let key = PathBuf::from(key.to_string_lossy().to_lowercase());
	let mut folders = FOLDERS.get_or_init(Default::default).lock();
	folders.retain(|_, lock| lock.strong_count() > 0);
	if let Some(lock) = folders.get(&key).and_then(std::sync::Weak::upgrade) {
		return lock;
	}
	let lock = Arc::new(Mutex::new(()));
	folders.insert(key, Arc::downgrade(&lock));
	lock
}

/// A sheet-first clip that failed after its sheet was sent: its error in `clip.failed` beside the
/// sheet, in place of `clip.pending` (what a reader waiting for the clip finds instead).
pub fn fail_pending(pending: &Path, error: &str) {
	if let Some(dir) = pending.parent() {
		let _ = output::write_atomic(&dir.join(FAILED_FILE), serde_json::json!({ "error": error }).to_string().as_bytes());
	}
	let _ = std::fs::remove_file(pending);
}

/// [`run`], and for a job that asks for its sheet first (`sheet_first`) with `early` given: the sheet's
/// moments drawn ahead of the clip, `sheet.png` written and `early` given the result so far (its
/// `pending` the marker standing in the folder) before the clip is drawn and encoded; the marker goes
/// once `summary.json` is written (a caller whose job then fails writes `clip.failed`: [`fail_pending`]).
/// The sheet's frames are drawn twice (once ahead, once in the clip), the same pixels both times, and
/// the clip's own sheet, the same bytes, written again over the early one.
pub fn run_with(renderer: &Renderer, scenes: &SceneCache, job: &VideoJob, gpu: Option<&GpuGate>, early: Option<&mut dyn FnMut(&VideoResult)>) -> Result<VideoResult> {
	// within the memory the machine has free, beside the process's other jobs (crate::budget::admit): a
	// clip holds its memory to its end
	let view = &job.view;
	let pixels = view.width as u64 * view.height as u64 * (view.supersample.max(1) as u64).pow(2);
	let key = format!("video {} {:?} {}x{}x{} {:?}", job.input, job.playback_file, view.width, view.height, view.supersample, job.format);
	let input_bytes = crate::budget::file_bytes([Some(std::path::Path::new(&job.input)), job.playback_file.as_deref(), job.map.as_ref().map(|map| std::path::Path::new(&map.file))].into_iter().flatten());
	// Inspect events.json once (fast tail check skips empty sound logs without parsing or spawning a
	// thread), so decoded audio sources are counted in memory admission and never parsed twice.
	let sound_sidecar = crate::audio::inspect_sidecar(job.playback_file.as_deref());
	let audio_bytes = match &sound_sidecar {
		Some(Ok((_, log))) if job.times.is_none() && job.fps > 0.0 && job.fps <= 240.0 && job.duration > 0.0 && job.duration.is_finite() && job.speed > 0.0 && job.speed.is_finite() => {
			let count = ((job.duration / job.speed * job.fps).round() as usize).max(1);
			crate::audio::estimate_bytes(log, &crate::audio::Clip::new(job.start, job.speed, count, job.fps), job.format, false)
		}
		_ => 0,
	};
	let mut admitted = crate::job::admit(renderer, scenes, &format!("video of {}", job.input), key, crate::budget::clip_need_with_audio(pixels, input_bytes, audio_bytes))?;
	let result = run_admitted(renderer, scenes, job, gpu, early, std::env::var_os("R_OBJECT_PROFILE").is_some(), sound_sidecar);
	if result.is_ok() {
		admitted.finished();
	}
	result
}

#[doc(hidden)]
pub fn run_admitted(
	renderer: &Renderer,
	scenes: &SceneCache,
	job: &VideoJob,
	gpu: Option<&GpuGate>,
	early: Option<&mut dyn FnMut(&VideoResult)>,
	profile_frames: bool,
	sound_sidecar: Option<Result<(PathBuf, crate::audio::Log), (PathBuf, String)>>,
) -> Result<VideoResult> {
	let started = Instant::now();
	let mut timings = VideoTimings::default();
	let mut profile = OutputProfile::default();
	if !(job.fps > 0.0 && job.fps <= 240.0) {
		bail!("fps must be above 0 and at most 240 (got {})", job.fps);
	}
	let times: Vec<f32> = match &job.times {
		Some(times) => {
			if times.is_empty() || times.iter().any(|time| !time.is_finite()) {
				bail!("times must be a list of finite seconds (got {} of them)", times.len());
			}
			times.clone()
		}
		None => {
			if !(job.duration > 0.0 && job.duration.is_finite()) {
				bail!("duration must be above 0 (got {})", job.duration);
			}
			if !(job.speed > 0.0 && job.speed.is_finite()) {
				bail!("speed must be above 0 (got {})", job.speed);
			}
			let count = ((job.duration / job.speed * job.fps).round() as usize).max(1);
			(0..count).map(|index| job.start + index as f32 * job.speed / job.fps).collect()
		}
	};
	let count = times.len();
	if count > MAX_FRAMES {
		bail!("{count} frames is more than {MAX_FRAMES}: a shorter duration, a lower fps or a higher speed");
	}
	let mut warnings = Vec::new();

	// what the files are: ffmpeg's formats need it, else an animated PNG. It is looked for only by a
	// clip that takes one (its format's encoder, its copies): PATH's folders and winget's packages
	// asked for nothing by every animated PNG
	let ffmpeg = if job.format.needs_ffmpeg() || !job.copies.is_empty() { job.ffmpeg.clone().filter(|path| path.is_file()).or_else(find_ffmpeg) } else { None };
	let mut format = job.format;
	if format.needs_ffmpeg() && ffmpeg.is_none() && !x264_in_process(format)? {
		warnings.push(format!("no ffmpeg (R_OBJECT_FFMPEG, PATH or winget's Gyan.FFmpeg): an animated PNG instead of {format:?}").to_lowercase());
		format = VideoFormat::Apng;
	}
	let transparent = job.view.background == Background::Transparent;
	let flatten = transparent && format == VideoFormat::Mp4;
	if flatten {
		warnings.push("mp4 has no alpha: the transparent background is black (--format webm keeps it)".into());
	}
	let mut view = job.view.clone();
	view.ids = false;
	view.texture = false;
	// H.264 and VP9 take even sizes
	if matches!(format, VideoFormat::Mp4 | VideoFormat::Webm) {
		view.width += view.width % 2;
		view.height += view.height % 2;
	}
	let out = job.out.clone().unwrap_or_else(|| output::state_dir().join("out").join(format!("{}-video", input_name(&job.input))));
	std::fs::create_dir_all(&out).with_context(|| format!("creating {}", out.display()))?;
	let folder = folder_lock(&out);
	let _folder = folder.lock();
	// what an earlier sheet-first clip in this folder left, should its service have ended mid-way
	let pending = out.join(PENDING_FILE);
	let _ = std::fs::remove_file(&pending);
	let _ = std::fs::remove_file(out.join(FAILED_FILE));
	// started now, while the input loads and the camera is fitted (its process's start, a cold
	// executable's first launch among it, off the clip's path); let go of if the clip fails first
	let audio_clip = crate::audio::Clip::new(job.start, job.speed, count, job.fps);
	let expect_audio_frames = match &sound_sidecar {
		Some(Ok((_, log))) if format == VideoFormat::Mp4 && job.times.is_none() && ffmpeg.is_some() && log.has_spans(&audio_clip) => Some(audio_clip.frames),
		_ => None,
	};
	let encoder = EncoderStarted(Some(Encoder::new(format, ffmpeg.as_deref(), &out, (view.width, view.height), job.fps, count, job.nvenc, expect_audio_frames)?));
	let copies = if job.copies.is_empty() || encoder.0.as_ref().is_some_and(Encoder::takes_nv12) {
		CopyRuns::start(&job.copies, ffmpeg.as_deref(), (view.width, view.height), job.fps)?
	} else {
		warnings.push(format!("copies come from an mp4 clip's frames: none made for {format:?}").to_lowercase());
		CopyRuns::none()
	};
	// the recording's sounds, mixed and encoded beside the frames (crate::audio): a clip of a playback file
	// with a sound log beside it. A copy takes them unless its arguments say `-an`
	let copies_with_sound: Vec<bool> = job.copies.iter().map(|copy| !copy.args.iter().any(|arg| arg == "-an")).collect();
	let sound = sound_sidecar.map(|sidecar| {
		let (log, parsed) = match sidecar {
			Ok((path, log)) => (path, Ok(log)),
			Err((path, error)) => (path, Err(error)),
		};
		// the clip's codec, then any other its copies take
		let made = job.copies.iter().zip(&copies_with_sound).filter(|(_, sound)| !copies.is_empty() && **sound);
		let mut codecs = Vec::new();
		for codec in crate::audio::Codec::of(&out.join(format.file_name())).into_iter().chain(made.filter_map(|(copy, _)| crate::audio::Codec::of(&copy.file))) {
			if !codecs.contains(&codec) {
				codecs.push(codec);
			}
		}
		crate::audio::Sound::start(crate::audio::Request {
			log,
			parsed: Some(parsed),
			format,
			montage: job.times.is_some(),
			ffmpeg: ffmpeg.clone(),
			assets: renderer.assets.clone(),
			cache: Some(scenes.audio_cache()),
			out: out.clone(),
			clip: audio_clip,
			codecs,
		})
	});

	let camera_track = job.camera_track.as_ref().filter(|track| !track.is_empty()).map(|track| {
		let (keys, skipped) = normalize_camera_track(track.clone(), job.keep_default_camera);
		if skipped {
			crate::say("note: skipped leading engine-default camera key at t=0 (pass --keep-default-camera / keepDefaultCamera: true to keep it)");
		}
		keys
	});
	let playback = watched_with(job, camera_track.as_deref())?;
	// over the update before a camera track's cut the world is drawn at that update, as the camera is
	// ([`track_camera`]): those frames' moments are that update's
	let times: Vec<f32> = match camera_track.as_deref() {
		Some(track) => times.iter().map(|&time| track_camera(track, time, playback.frames.as_deref()).1).collect(),
		None => times,
	};
	let builder = Builder::with_playback(|| input_bytes(renderer, &job.input), job, playback, scenes)?;
	// the document the clip's moments are made on, with its playback resolved, from the framing on
	let held = Mutex::new(Vec::new());
	timings.load_ms = started.elapsed().as_secs_f64() * 1000.0;

	let framing_start = Instant::now();
	// the clip's files fetched many at a time beside the framing, not one round trip per file as the
	// first frames ask for each
	let (framing, warm_ms) = std::thread::scope(|scope| {
		let warming = scope.spawn(|| {
			let start = Instant::now();
			builder.warm(&renderer.assets);
			start.elapsed().as_secs_f64() * 1000.0
		});
		let framing = cameras(renderer, &builder, &times, job, camera_track.as_deref(), &held);
		(framing, warming.join().unwrap_or(0.0))
	});
	let (cameras, framed) = framing?;
	timings.framing_ms = framing_start.elapsed().as_secs_f64() * 1000.0;
	timings.warm_ms = warm_ms;
	// parts the game keeps under the camera move with this clip's camera: the frames are made from a
	// playback that keys their motion (`follow_playback`), without cloning `job.playback` again.
	let followed = match follow_playback(&builder, &held, job, &cameras, framed, &times)? {
		Some(playback) => Some(Builder::with_playback(|| input_bytes(renderer, &job.input), job, playback, scenes)?),
		None => None,
	};
	let followed_held = Mutex::new(Vec::new());
	let (builder, held) = match &followed {
		Some(followed) => (followed, &followed_held),
		None => (&builder, &held),
	};

	let encoder = encoder.take();

	// what the sheet's early answer and the clip's own say alike
	let common = || VideoResult {
		input: if Path::new(&job.input).is_file() { std::path::absolute(&job.input).map_or_else(|_| job.input.clone(), |path| path.display().to_string()) } else { job.input.clone() },
		playback: job.playback_file.as_deref().map(|file| std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf())),
		video: out.join(format.file_name()),
		out: out.clone(),
		format,
		width: view.width,
		height: view.height,
		frames: count,
		fps: job.fps,
		start: job.start,
		duration: job.duration,
		speed: job.speed,
		seconds: count as f32 / job.fps,
		framed: framed.map(|(min, max)| [min.into(), max.into()]),
		..Default::default()
	};
	let sheet_frames = spread(count, job.sheet);
	let mut warned_r_interface = std::collections::HashSet::new();
	let mut sent = false;
	if job.sheet_first
		&& !sheet_frames.is_empty()
		&& let Some(early) = early
	{
		let ahead = Instant::now();
		let first = sheet_first(renderer, builder, held, &times, &cameras, &view, &sheet_frames, gpu)?;
		crate::render::guis::warn_invalid_r_interface_once(&mut warned_r_interface, &first.guis);
		let mut early_stats = VideoStats { particles_max: 0, ..Default::default() };
		(early_stats.parts, early_stats.emitters, early_stats.beams, early_stats.trails) = first.census.counts();
		for (&index, &particles) in sheet_frames.iter().zip(&first.particles) {
			if particles > early_stats.particles_max {
				early_stats.particles_max = particles;
				early_stats.particles_max_at = times[index];
			}
		}
		early_stats.frames_without_particles = if early_stats.emitters > 0 { first.particles.iter().filter(|&&particles| particles == 0).count() } else { 0 };
		early_stats.missing = first.missing.clone();
		let tiles: Vec<(String, &[u8])> = sheet_frames.iter().zip(&first.thumbnails).zip(&first.particles).map(|((&index, rgba), &particles)| (sheet_label(times[index], particles, early_stats.emitters > 0), rgba.as_slice())).collect();
		let (tile_width, tile_height) = thumbnail_size(view.width, view.height);
		let (rgba, sheet_width, sheet_height) = contact_sheet(&tiles, tile_width, tile_height, transparent);
		let sheet = out.join("sheet.png");
		output::write_png(&sheet, sheet_width, sheet_height, &rgba, true)?;
		output::write_atomic(&pending, serde_json::json!({ "pid": std::process::id() }).to_string().as_bytes())?;
		let mut early_warnings = warnings.clone();
		let mut early_warnings_seen: std::collections::HashSet<String, foldhash::fast::RandomState> = early_warnings.iter().cloned().collect();
		for warning in &first.warnings {
			push_unseen(&mut early_warnings_seen, &mut early_warnings, warning);
		}
		let early_timings = VideoTimings { load_ms: timings.load_ms, framing_ms: timings.framing_ms, sheet_ms: ahead.elapsed().as_secs_f64() * 1000.0, total_ms: started.elapsed().as_secs_f64() * 1000.0, ..Default::default() };
		early(&VideoResult {
			pending: Some(pending.clone()),
			output_profile: None,
			encoder: encoder.name(),
			sheet: Some(sheet),
			moments: sheet_frames.iter().zip(&first.particles).map(|(&frame, &particles)| Moment { time: times[frame], frame, particles }).collect(),
			views: first.view.iter().map(|image| ViewResult { name: job.name.clone(), ..image.clone() }).collect(),
			stats: early_stats,
			guis: first.guis.clone(),
			lines: vec![format!("sheet first: the clip, every frame's brightness, the lints and the counts over every frame follow in summary.json; {} stands in the folder until then", PENDING_FILE)],
			warnings: early_warnings,
			timings: early_timings,
			..common()
		});
		sent = true;
	}
	let mut particles_per_frame = vec![0usize; count];
	let mut frame_timings = Vec::with_capacity(count);
	let mut stats = VideoStats::default();
	let mut gui_report = scene::guis::GuiReport::default();
	let mut first_view = None;
	let render_start = Instant::now();
	let mut drawn_at = None;
	let (EncodedVideo { name: encoded, profile: encoder_profile, thumbnails: kept, brightness, readback_ms: encoder_readbacks, copies, pending_mp4 }, (motion, census, effects)) = std::thread::scope(|scope| -> Result<_> {
		let (batch_sender, batch_receiver) = sync_channel::<Result<(Scene, PreparedSky, FrameTiming)>>(if builder.guis { GUI_FRAMES } else { SCENES_AHEAD });
		let (found_sender, found_receiver) = sync_channel::<Result<(Scene, PreparedSky, FrameTiming, FrameGuis)>>(FOUND_FRAMES);
		let (scene_sender, scene_receiver) = sync_channel::<Result<(ReadyFrame, f64)>>(8);
		let (frame_sender, frame_receiver) = sync_channel::<OutputFrame<'_>>(8);
		let (builder, held) = (&builder, &held);
		let times_ref = &times;
		let (view_ref, cameras_ref) = (&view, &cameras);
		scope.spawn(move || {
			let _clip = crate::par::ClipThread::enter();
			builder.produce(renderer, times_ref, held, batch_sender)
		});
		scope.spawn(move || {
			let _clip = crate::par::ClipThread::enter();
			find_guis(renderer, view_ref, cameras_ref, times_ref, batch_receiver, found_sender)
		});
		scope.spawn(move || {
			let _clip = crate::par::ClipThread::enter();
			upload_guis(renderer, found_receiver, scene_sender)
		});
		let size = (view.width, view.height);
		let encoding = scope.spawn(move || {
			let _clip = crate::par::ClipThread::enter();
			encoder.consume(frame_receiver, size, copies)
		});
		// the authoring lints and effects' counts, and dropping each frame's scene, off the drawing
		// thread: in frame order, as they were taken (a map clip's 3,710 part paths hashed per frame)
		let (lint_sender, lint_receiver) = sync_channel::<Scene>(8);
		let linting = scope.spawn(move || {
			let (mut motion, mut census, mut effects) = (crate::lint::Motion::default(), Census::default(), crate::lint::Effects::default());
			let mut last: Option<Scene> = None;
			for scene in lint_receiver {
				// they read the model, not a map around it
				let subject = scene.framing_subject();
				motion.add(subject.as_ref().unwrap_or(&scene));
				census.add_after(&scene, last.as_ref());
				effects.add(subject.as_ref().unwrap_or(&scene));
				last = Some(scene);
			}
			(motion, census, effects)
		});
		// the occlusion and the residency's parts kept from frame to frame while the camera holds still
		let clip_kept = crate::render::ClipKept::new();
		let reuse = frame_reuse();
		let drawn = (|| -> Result<()> {
			let _clip = crate::par::ClipThread::enter();
			let mut scene_start = Instant::now();
			// the frame before's scene while the next may repeat it (to the lints once it is compared), and
			// whether the encoder kept its pixels
			let mut last: Option<(Scene, bool)> = None;
			let mut missing_seen: std::collections::HashSet<String, foldhash::fast::RandomState> = Default::default();
			let mut warnings_seen: std::collections::HashSet<String, foldhash::fast::RandomState> = warnings.iter().cloned().collect();
			// the next frame, taken from the queue while this one's commands were recorded, and its preparation made
			// meanwhile on a thread of its own (Renderer::prepare_frame); none for a frame that may repeat this one
			let mut frames = 0;
			let stopped = std::thread::scope(|ahead| -> Result<bool> {
				let mut next: Option<NextFrame<'_, '_>> = None;
				loop {
					let index = frames;
					let (built, prepared_ahead) = match next.take() {
						Some(NextFrame::Taken(built)) => ((*built).map(|((scene, sky, timing, guis, skipped, warnings), upload_ms)| ((scene, Some(sky), timing, guis, skipped, warnings), upload_ms)), None),
						Some(NextFrame::Preparing { rest: (timing, guis, skipped, warnings, upload_ms), handle }) => {
							let (scene, prepared) = handle.join().map_err(|_| anyhow!("a frame's preparation panicked"))?;
							(Ok(((scene, None, timing, guis, skipped, warnings), upload_ms)), Some(prepared))
						}
						None => match scene_receiver.recv() {
							Ok(built) => (built.map(|((scene, sky, timing, guis, skipped, warnings), upload_ms)| ((scene, Some(sky), timing, guis, skipped, warnings), upload_ms)), None),
							Err(_) => break,
						},
					};
					frames += 1;
					profile.scene_wait_ms += scene_start.elapsed().as_secs_f64() * 1000.0;
					let ((scene, sky, mut timing, guis, gui_skipped, gui_warnings), upload_ms) = built?;
					profile.gui_upload_ms += upload_ms;
					let mut request = view.clone();
					request.camera = cameras[index].clone();
					for warning in &gui_warnings {
						push_unseen(&mut warnings_seen, &mut warnings, warning);
					}
					// the frame before's image again: the same scene under the same camera (a sheet frame drawn
					// for its thumbnail)
					let sheet = sheet_frames.contains(&index);
					let repeats = reuse != Reuse::Off && !sheet && index > 0 && cameras[index].key() == cameras[index - 1].key() && last.as_ref().is_some_and(|(last, kept)| *kept && same_scene(last, &scene));
					if let Some((earlier, _)) = last.take()
						&& lint_sender.send(earlier).is_err()
					{
						bail!("the lint thread stopped");
					}
					profile.repeated += usize::from(repeats);
					if repeats && reuse == Reuse::On {
						drop((sky, guis, gui_skipped));
						particles_per_frame[index] = particles_per_frame[index - 1];
						timing.prepare_ms = 0.0;
						timing.draw_ms = 0.0;
						timing.readback_ms = 0.0;
						timing.repeated = true;
						frame_timings.push(timing);
						for warning in &scene.warnings {
							push_unseen(&mut warnings_seen, &mut warnings, warning);
						}
						last = Some((scene, true));
						let encoder_start = Instant::now();
						let sent = frame_sender.send(OutputFrame::Repeat);
						profile.encoder_wait_ms += encoder_start.elapsed().as_secs_f64() * 1000.0;
						if sent.is_err() {
							return Ok(true);
						}
						scene_start = Instant::now();
						continue;
					}
					let readback = (format == VideoFormat::Mp4).then_some(VideoReadback { rgba: sheet, flatten });
					// admitted within the GPU's free memory until submitted (a count of draws at once made clips
					// wait: four slots held through eight clips' CPU work cost each ~1 s)
					// what the clip keeps from frame to frame while the camera holds still (render::ClipKept)
					let keep = cameras.get(index + 1).is_some_and(|next| next.key() == cameras[index].key());
					// prepared apart (the next frame's preparation beside this one's commands): drawn in this process
					// without a GPU gate, a scene drawn as it is (not a ViewportFrame's copy, not a live one)
					let apart = |scene: &Scene| gpu.is_none() && !crate::render::Renderer::draws_apart(scene) && !scene.live;
					let (mut images, frame_stats) = if apart(&scene) {
						let prepared = match (prepared_ahead, sky) {
							(Some(prepared), _) => prepared?,
							(None, Some(sky)) => renderer.prepare_frame(&scene, std::slice::from_ref(&request), sky, &clip_kept)?,
							(None, None) => bail!("a frame prepared ahead lost its preparation"),
						};
						let next_camera = cameras.get(index + 1);
						renderer.finish_frame(prepared, &scene, std::slice::from_ref(&request), readback, (guis, gui_skipped), (&clip_kept, keep), &mut || {
							let Some(next_camera) = next_camera else { return };
							if next.is_some() {
								return;
							}
							let Ok(built) = scene_receiver.try_recv() else { return };
							// a frame that may be this one again is left to the draws' repeat (same scene, same camera)
							let ready = match &built {
								Ok(((next_scene, ..), _)) => apart(next_scene) && !(reuse != Reuse::Off && next_camera.key() == cameras[index].key() && same_scene(&scene, next_scene)),
								Err(_) => false,
							};
							if !ready {
								next = Some(NextFrame::Taken(Box::new(built)));
								return;
							}
							let Ok(((next_scene, next_sky, timing, guis, skipped, warnings), upload_ms)) = built else { return };
							let mut next_request = view.clone();
							next_request.camera = next_camera.clone();
							let clip_kept = &clip_kept;
							let handle = ahead.spawn(move || {
								let _clip = crate::par::ClipThread::enter();
								let prepared = renderer.prepare_frame(&next_scene, std::slice::from_ref(&next_request), next_sky, clip_kept);
								(next_scene, prepared)
							});
							next = Some(NextFrame::Preparing { rest: (timing, guis, skipped, warnings, upload_ms), handle });
						})?
					} else {
						let Some(sky) = sky else { bail!("a frame prepared ahead lost its preparation") };
						renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, readback, (guis, gui_skipped), gpu, Some((&clip_kept, keep)))?
					};
					crate::render::guis::warn_invalid_r_interface_once(&mut warned_r_interface, &frame_stats.gui_report);
					gui_report.merge(&frame_stats.gui_report);
					profile.gpu_wait_ms += frame_stats.gpu_wait_ms;
					let pending = images.pop().context("the render gave no image")?;
					let image = pending.image();
					profile.prepare_ms += frame_stats.prepare_ms;
					profile.draw_ms += frame_stats.draw_ms;
					profile.readback_ms += frame_stats.readback_ms;
					timing.prepare_ms += frame_stats.prepare_ms;
					timing.draw_ms = frame_stats.draw_ms;
					timing.readback_ms = frame_stats.readback_ms;
					frame_timings.push(timing);
					particles_per_frame[index] = frame_stats.particles;
					stats.untrusted_stamp_hashes = stats.untrusted_stamp_hashes.max(frame_stats.untrusted_stamp_hashes);
					if frame_stats.particles > stats.particles_max {
						stats.particles_max = frame_stats.particles;
						stats.particles_max_at = times[index];
					}
					let complete = frame_stats.missing.is_empty() && !frame_stats.any_missing;
					for missing in &frame_stats.missing {
						push_unseen(&mut missing_seen, &mut stats.missing, missing);
					}
					for warning in frame_stats.warnings.iter().chain(scene.warnings.iter()) {
						push_unseen(&mut warnings_seen, &mut warnings, warning);
					}
					// a frame drawn with an asset missing is not repeated: the asset may be there for the next
					let keep = reuse != Reuse::Off && complete;
					if reuse == Reuse::Off {
						if lint_sender.send(scene).is_err() {
							bail!("the lint thread stopped");
						}
					} else {
						last = Some((scene, keep));
					}
					if index == 0 {
						first_view = Some(ViewResult {
							name: job.name.clone(),
							file: None,
							ids_file: None,
							depth_file: None,
							width: image.width,
							height: image.height,
							camera: image.camera.cframe_components(),
							fov: image.camera.fov,
							near: image.camera.near,
							lod: image.lod.clone(),
							alone: None,
						});
					}
					let encoder_start = Instant::now();
					let sent = frame_sender.send(OutputFrame::Drawn { view: Box::new(pending), sheet: sheet.then_some(index), keep, compare: repeats });
					profile.encoder_wait_ms += encoder_start.elapsed().as_secs_f64() * 1000.0;
					if sent.is_err() {
						// the encoder stopped: its error says why
						return Ok(true);
					}
					scene_start = Instant::now();
				}
				Ok(false)
			})?;
			if stopped {
				return Ok(());
			}
			if let Some((earlier, _)) = last.take()
				&& lint_sender.send(earlier).is_err()
			{
				bail!("the lint thread stopped");
			}
			Ok(())
		})();
		drawn_at = Some(Instant::now());
		// what the frames made of the pipeline cache, while the encoder finishes
		renderer.save_clip_pipelines();
		// the producer, the encoder and the lints end once their channels close
		drop(scene_receiver);
		drop(frame_sender);
		drop(lint_sender);
		let encoded = encoding.join().map_err(|_| anyhow!("the encoder panicked"));
		let linted = linting.join().map_err(|_| anyhow!("the lint thread panicked"));
		drawn?;
		Ok((encoded??, linted?))
	})?;
	profile.readback_ms += encoder_profile.readback_ms;
	profile.pipe_ms = encoder_profile.pipe_ms;
	profile.flatten_ms = encoder_profile.flatten_ms;
	profile.thumbnail_ms = encoder_profile.thumbnail_ms;
	profile.measure_ms = encoder_profile.measure_ms;
	let drawn_at = drawn_at.unwrap_or_else(Instant::now);
	timings.render_ms = drawn_at.duration_since(render_start).as_secs_f64() * 1000.0;
	timings.encode_ms = drawn_at.elapsed().as_secs_f64() * 1000.0;
	timings.frame_ms = timings.render_ms / count as f64;
	(stats.parts, stats.emitters, stats.beams, stats.trails) = census.counts();
	stats.untrusted_stamp_hashes += builder.untrusted_hashes;
	stats.frames_without_particles = if stats.emitters > 0 { particles_per_frame.iter().filter(|&&particles| particles == 0).count() } else { 0 };

	let sheet_start = Instant::now();
	let moments: Vec<Moment> = kept.iter().map(|(index, _)| Moment { time: times[*index], frame: *index, particles: particles_per_frame[*index] }).collect();
	let sheet = if kept.is_empty() {
		None
	} else {
		let tiles: Vec<(String, &[u8])> = kept.iter().map(|(index, rgba)| (sheet_label(times[*index], particles_per_frame[*index], stats.emitters > 0), rgba.as_slice())).collect();
		let (width, height) = thumbnail_size(view.width, view.height);
		let (rgba, width, height) = contact_sheet(&tiles, width, height, transparent);
		let file = out.join("sheet.png");
		output::write_png(&file, width, height, &rgba, true)?;
		Some(file)
	};
	timings.sheet_ms = sheet_start.elapsed().as_secs_f64() * 1000.0;
	let frame_stats = build_frame_stats(&brightness, &times, &frame_timings, &encoder_readbacks, profile_frames);
	stats.account = renderer.assets.account_advice(&stats.missing);
	let lint = effects.lint(&builder.fades, &stats.missing);
	let counts = effects.counts(&builder.roots);
	let mut lines: Vec<String> = frames_line(&frame_stats, view.width as u64 * view.height as u64).into_iter().chain(counts.line()).collect();
	lines.extend(lint.lines());
	// the sound track into the clip's file and its copies', now their video is written
	let audio_start = Instant::now();
	let (audio, made_ms) = match sound {
		Some(sound) => {
			let written: Vec<(PathBuf, bool)> = copies.iter().zip(&copies_with_sound).filter(|(copy, _)| copy.written).map(|(copy, takes)| (copy.file.clone(), *takes)).collect();
			sound.finish_into(ffmpeg.as_deref(), &out.join(format.file_name()), &written, pending_mp4)?
		}
		None => {
			if let Some(pending) = pending_mp4 {
				pending.finish_video_only()?;
			}
			(None, 0.0)
		}
	};
	profile.audio_made_ms = made_ms;
	profile.audio_ms = audio_start.elapsed().as_secs_f64() * 1000.0;
	timings.total_ms = started.elapsed().as_secs_f64() * 1000.0;
	if stats.emitters > 0 && stats.particles_max == 0 {
		warnings.push("no frame drew a particle: the effect's emitters never emitted in this stretch (an emit, or another --start / --duration)".into());
	}
	for copy in copies.iter().filter(|copy| !copy.written) {
		warnings.push(format!("copy {} not written: {}", copy.file.display(), copy.error.as_deref().unwrap_or("no reason given")));
	}
	let result = VideoResult {
		pending: None,
		output_profile: std::env::var_os("R_OBJECT_VIDEO_PROFILE").map(|_| profile),
		encoder: encoded,
		sheet,
		moments,
		views: first_view.into_iter().collect(),
		stats,
		guis: gui_report,
		weightless: motion.weightless(),
		lint,
		counts,
		frame_stats,
		lines,
		warnings,
		timings,
		copies,
		audio,
		..common()
	};
	output::write_json_atomic(&out.join("summary.json"), &result, true)?;
	if sent {
		std::fs::remove_file(&pending).with_context(|| format!("removing {}", pending.display()))?;
	}
	Ok(result)
}

/// Adds `text` to `list` unless `seen` has it (asked for every frame: only a new one is copied).
fn push_unseen(seen: &mut std::collections::HashSet<String, foldhash::fast::RandomState>, list: &mut Vec<String>, text: &str) {
	if !seen.contains(text) {
		seen.insert(text.to_string());
		list.push(text.to_string());
	}
}

/// What the sheet's moments drew ahead of the clip ([`run_with`]).
struct SheetFirst {
	/// Each moment's thumbnail and particles drawn, in the sheet's order
	thumbnails: Vec<Vec<u8>>,
	particles: Vec<usize>,
	census: Census,
	missing: Vec<String>,
	warnings: Vec<String>,
	guis: scene::guis::GuiReport,
	/// The first frame's camera (the sheet's first moment is the clip's first frame)
	view: Option<ViewResult>,
}

/// The sheet's moments drawn as the clip draws them (each its frame's scene, sky and camera, no
/// occlusion kept between them, as the clip's first frame draws), a few submitted ahead of the one read
/// back, each thumbnail made as [`Encoder::consume`] makes it.
#[allow(clippy::too_many_arguments)]
fn sheet_first<'s>(renderer: &Renderer, builder: &'s Builder, held: &Mutex<Vec<Kept<'s>>>, times: &[f32], cameras: &[CameraSpec], view: &ViewRequest, frames: &[usize], gpu: Option<&GpuGate>) -> Result<SheetFirst> {
	let (tile_width, tile_height) = thumbnail_size(view.width, view.height);
	let mut first = SheetFirst { thumbnails: Vec::new(), particles: Vec::new(), census: Census::default(), missing: Vec::new(), warnings: Vec::new(), guis: Default::default(), view: None };
	let mut missing_seen: std::collections::HashSet<String> = std::collections::HashSet::new();
	let mut warnings_seen: std::collections::HashSet<String> = std::collections::HashSet::new();
	let parts = PartsKey::default();
	let mut queue: std::collections::VecDeque<PendingView<'_>> = std::collections::VecDeque::new();
	let take = |pending: PendingView<'_>, first: &mut SheetFirst| -> Result<()> {
		let mut stats = RenderStats::default();
		let image = pending.finish(&mut stats)?;
		first.thumbnails.push(downscale(&image.rgba, image.width, image.height, tile_width, tile_height));
		Ok(())
	};
	for &index in frames {
		let scene = builder.scene_with(times[index], Some(held))?;
		let sky = if builder.fixed.is_some() { renderer.prepare_environment_sharing(&scene, &parts) } else { renderer.prepare_environment(&scene) };
		let mut request = view.clone();
		request.camera = cameras[index].clone();
		let (mut images, frame_stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), gpu, None)?;
		first.guis.merge(&frame_stats.gui_report);
		let pending = images.pop().context("the render gave no image")?;
		if first.view.is_none() {
			let image = pending.image();
			first.view = Some(ViewResult { name: String::new(), file: None, ids_file: None, depth_file: None, width: image.width, height: image.height, camera: image.camera.cframe_components(), fov: image.camera.fov, near: image.camera.near, lod: image.lod.clone(), alone: None });
		}
		first.particles.push(frame_stats.particles);
		for missing in frame_stats.missing {
			if missing_seen.insert(missing.clone()) {
				first.missing.push(missing);
			}
		}
		for warning in frame_stats.warnings.iter().chain(scene.warnings.iter()) {
			if warnings_seen.insert(warning.clone()) {
				first.warnings.push(warning.clone());
			}
		}
		first.census.add(&scene);
		queue.push_back(pending);
		// two frames on the GPU while the oldest is read back
		if queue.len() > 2 {
			take(queue.pop_front().expect("queued"), &mut first)?;
		}
	}
	while let Some(pending) = queue.pop_front() {
		take(pending, &mut first)?;
	}
	Ok(first)
}

fn sheet_label(time: f32, particles: usize, effects: bool) -> String {
	if effects { format!("t {time:.2} s · {particles} particles") } else { format!("t {time:.2} s") }
}
