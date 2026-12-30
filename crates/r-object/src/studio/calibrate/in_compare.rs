//! What the crate `compare` has of `studio::calibrate`, which itself is in `calibrate`

use super::*;
use anyhow::Context;
use anyhow::Result;
use crate::render::ImageRenderer;
use crate::render::ViewRequest;
use crate::render::camera::Camera;
use glam::Vec3;
use serde::Serialize;
use std::path::Path;
use super::super::CaptureStudio;
use super::super::compare::CaptureSession;
use super::super::compare::derived_images;
use super::super::evidence::Evidence;
use super::super::evidence::Picture;

#[derive(Serialize)]
struct RunResult {
	label: String,
	capture: Evidence,
	environment: serde_json::Value,
	camera: [f32; 12],
	fov: f32,
	samples: Vec<Sample>,
}

pub(crate) fn project(camera: &Camera, width: u32, height: u32, point: Vec3) -> Option<[f32; 2]> {
	let clip = camera.view_projection(width as f32 / height as f32) * point.extend(1.0);
	if clip.w <= 0.0 {
		return None;
	}
	let ndc = clip.truncate() / clip.w;
	Some([(ndc.x * 0.5 + 0.5) * width as f32, (0.5 - ndc.y * 0.5) * height as f32])
}

/// For live runs, r-object's mean image over its setup's `seeds` snapshots (each emitter's seed varied).
#[cfg(windows)]
fn mean_renders(setup: &particles::Setup, renderer: &dyn ImageRenderer, scene: &scene::Scene, request: &ViewRequest, dir: &Path) -> Result<()> {
	if setup.seeds == 0 {
		return Ok(());
	}
	let mut sum: Vec<f32> = Vec::new();
	let (mut width, mut height) = (0, 0);
	for index in 0..setup.seeds {
		let mut scene = scene.clone();
		for emitter in &mut scene.particles {
			emitter.seed ^= (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
		}
		let (images, _) = renderer.render(&scene, std::slice::from_ref(request))?;
		let image = images.into_iter().next().context("no image")?;
		(width, height) = (image.width, image.height);
		if sum.is_empty() {
			sum = vec![0.0; image.rgba.len()];
		}
		for (total, &value) in sum.iter_mut().zip(&image.rgba) {
			*total += value as f32;
		}
	}
	let mean: Vec<u8> = sum.iter().map(|total| (total / setup.seeds as f32).round() as u8).collect();
	output::write_png(&dir.join("r-object-mean.png"), width, height, &mean, true)
}

/// What a run's render left out or had to say.
#[cfg(windows)]
fn tell(experiment: &str, run: &str, stats: &crate::render::RenderStats) {
	for missing in &stats.missing {
		eprintln!("r-object: calibrate {experiment}/{run}: missing {missing}");
	}
	for warning in &stats.warnings {
		eprintln!("r-object: calibrate {experiment}/{run}: {warning}");
	}
}

#[cfg(windows)]
pub fn run(renderer: &dyn ImageRenderer, experiment: Experiment, out: &Path) -> Result<()> {
	// long exposures play and average a whole timeline (exposure.rs)
	if let Some(exposure) = exposure::get(&experiment.name) {
		return exposure::run(renderer, experiment, &exposure, out);
	}
	// effect sweeps play their batches themselves (sweep.rs)
	if let Some(spec) = sweep::get(&experiment.name) {
		return sweep::run(renderer, &spec, out);
	}
	let bytes = experiment.model.to_rbxm()?;
	let setup = setup_script(&experiment.model);
	let document = experiment.model.into_document();
	let mut base_scene = scene::extract::extract(&document);
	let bounds = base_scene.framing_bounds();
	// R_OBJECT_RERENDER=1: r-object's side alone, against each run's studio.png from its last capture
	let rerender = std::env::var_os("R_OBJECT_RERENDER").is_some();
	let write_comparison = if rerender { super::super::compare::write_render } else { super::super::compare::write_comparison };
	let mut studio = match super::super::compare::offline_studio() {
		None if !rerender => Some(CaptureStudio::measured(None)?),
		_ => None,
	};
	// captured at edit quality 21, read back, as `r-object compare` captures; put back when the capture Studio drops
	if let Some(studio) = studio.as_mut() {
		studio.set_capture_quality(None)?;
	}
	let mut session = match studio.as_mut() {
		Some(studio) => CaptureSession::start(studio, &bytes)?,
		None => CaptureSession::offline(&bytes, &super::super::compare::offline_studio().unwrap_or_default()),
	};
	session.key_quality(None);
	if !rerender {
		output::write_atomic(&out.join("model.rbxm"), &bytes)?;
	}
	base_scene.materials.use_2022 = session.materials_2022;
	// offline the setup is part of the model the capture cache keys on
	if let Some(code) = &setup
		&& let Some(studio) = session.studio.as_mut()
	{
		let result = studio.luau(code).context("running the experiment's setup Luau")?;
		eprintln!("r-object: calibrate {}: setup {}", experiment.name, result.trim());
	}
	let (width, height) = (session.width, session.height);
	let mut results = Vec::new();
	// `R_OBJECT_CALIBRATE_FILTER=a,b`: only the runs whose label contains one of these
	let filter: Vec<String> = std::env::var("R_OBJECT_CALIBRATE_FILTER").map(|text| text.split(',').map(str::to_string).filter(|part| !part.is_empty()).collect()).unwrap_or_default();
	for run in &experiment.runs {
		if !filter.is_empty() && !filter.iter().any(|part| run.label.contains(part.as_str())) {
			continue;
		}
		session.set_environment(&run.environment)?;
		let camera = run.camera.place(bounds, width, height);
		let directory = out.join(&run.label);
		// timeline runs play in Studio frame by frame; r-object draws the frame Studio showed
		if let Some(timeline) = timeline::get(&experiment.name, &run.label) {
			let document = scene::load::read_bytes(&bytes)?;
			let key = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ *byte as u64).wrapping_mul(0x100_0000_01b3));
			let Picture { rgba: captured, companion, origin, .. } = timeline::capture(&mut session, &camera, &timeline, &document, key, run.environment.exposure_compensation, rerender.then_some(&directory))?;
			let times = companion.context("missing timeline frame record")?;
			let record: timeline::Captured = serde_json::from_slice(&times)?;
			// R_OBJECT_BASELINE=playback: the model as authored, what r-object drew before playbacks
			let mut scene = if baseline_has("playback") { scene::extract::extract(&scene::load::read_bytes(&bytes)?) } else { timeline::scene(&bytes, &timeline, &record)? };
			// R_OBJECT_BASELINE=scroll: beams at rest, as before they scrolled
			if baseline_has("scroll") {
				for beam in &mut scene.beams {
					beam.texture_offset = 0.0;
				}
			}
			scene.environment = run.environment.clone();
			baseline(&mut scene.environment);
			scene.materials.use_2022 = session.materials_2022;
			let request = captured_view(&camera, width, height, session.gui_scale);
			let (images, stats) = renderer.render(&scene, std::slice::from_ref(&request))?;
			tell(&experiment.name, &run.label, &stats);
			let mut image = images.into_iter().next().context("no image")?;
			timeline::blank(&mut image.rgba, width, timeline::marker_rect(&camera, width, height));
			if !rerender {
				output::write_atomic(&directory.join("playback.json"), serde_json::to_string_pretty(&timeline.playback)?.as_bytes())?;
				output::write_atomic(&directory.join("studio.json"), &times)?;
			}
			write_comparison(&directory, width, height, &captured, &image.rgba, derived_images())?;
			origin.save(&directory)?;
			// the same without particles, trails and beams: what the effects add (vfx_metrics.py)
			let mut bare = scene.clone();
			bare.particles.clear();
			bare.trails.clear();
			bare.beams.clear();
			let (images, _) = renderer.render(&bare, std::slice::from_ref(&request))?;
			if let Some(mut background) = images.into_iter().next() {
				timeline::blank(&mut background.rgba, width, timeline::marker_rect(&camera, width, height));
				output::write_png(&directory.join("background.png"), width, height, &background.rgba, true)?;
			}
			eprintln!("r-object: calibrate {}/{}: frame at {:.4} s ({} frames)", experiment.name, run.label, record.time, record.frames.len());
			results.push(RunResult {
				label: run.label.clone(),
				capture: origin.report(renderer, &request)?,
				environment: environment_json(&run.environment),
				camera: camera.cframe_components(),
				fov: camera.fov,
				samples: Vec::new(),
			});
			continue;
		}
		// particle runs emit and freeze their particles first (r-object gets the same as bursts), with the
		// camera already on them: Studio does not age particles it does not see
		let setup = particles::setup(&experiment.name, &run.label);
		if let Some(setup) = &setup {
			session.key_setup(&setup.luau);
		}
		let Picture { rgba: captured, attempts, origin, .. } = if rerender {
			session.rerender(&directory, &camera, false)?
		} else {
			session.capture(&camera, setup.as_ref().map(|setup| setup.luau.as_str()), burst(&experiment.name).is_some())?
		};
		let mut scene = base_scene.clone();
		scene.materials.use_2022 = session.materials_2022;
		scene.environment = run.environment.clone();
		baseline(&mut scene.environment);
		if let Some(setup) = &setup {
			setup.apply(&mut scene);
		}
		// the camera Studio captured from, exactly (r-object's own framing widens the bounds by what
		// meshes draw)
		let request = captured_view(&camera, width, height, session.gui_scale);
		let (images, stats) = renderer.render(&scene, std::slice::from_ref(&request))?;
		tell(&experiment.name, &run.label, &stats);
		let image = images.into_iter().next().context("no image")?;
		write_comparison(&directory, width, height, &captured, &image.rgba, derived_images())?;
		origin.save(&directory)?;
		// `R_OBJECT_CALIBRATE_SOURCE=1`: what r-object's bloom reads, the exposed radiance x without the tone
		// curve, as √(x / 16) and √(x / 2) (`linear16.png`, `linear2.png`; tools/analysis/bloom_fit.py)
		if std::env::var_os("R_OBJECT_CALIBRATE_SOURCE").is_some() {
			for scale in [16u32, 2] {
				let request = ViewRequest { linear_scale: Some(1.0 / scale as f32), ..request.clone() };
				let (images, _) = renderer.render(&scene, std::slice::from_ref(&request))?;
				let image = images.into_iter().next().context("no image")?;
				output::write_png(&out.join(&run.label).join(format!("linear{scale}.png")), width, height, &image.rgba, true)?;
			}
		}
		// random particles: r-object's mean over several snapshots, against Studio's burst of frames
		if let Some(setup) = &setup {
			mean_renders(setup, renderer, &scene, &request, &out.join(&run.label))?;
		}
		// offline the frames of the last run with a Studio stay
		if let Some((count, interval)) = burst(&experiment.name)
			&& session.studio.is_some()
		{
			let frames = session.capture_frames(&camera, count, interval)?;
			let mut pixels = blake3::Hasher::new();
			for (index, (_, frame)) in frames.iter().enumerate() {
				pixels.update(frame);
				output::write_png(&directory.join(format!("frame{index}.png")), width, height, frame, true)?;
			}
			let times: Vec<f64> = frames.iter().map(|(time, _)| *time).collect();
			let times = serde_json::to_vec(&times)?;
			let burst = session.new_origin(&camera, pixels.finalize().as_bytes(), Some(&times))?;
			output::write_atomic(&directory.join("frames.json"), &times)?;
			output::write_json_atomic(&directory.join("frames.capture.json"), &burst.report(renderer, &request)?, true)?;
		}
		let mut samples = Vec::new();
		for probe in &experiment.probes {
			let Some(pixel) = project(&camera, width, height, Vec3::from(probe.position)) else {
				continue;
			};
			samples.push(Sample {
				probe: probe.label.clone(),
				pixel,
				studio: sample(&captured, width, height, pixel[0], pixel[1], 3),
				r_object: sample(&image.rgba, width, height, pixel[0], pixel[1], 3),
				inputs: probe.inputs.clone(),
			});
		}
		eprintln!("r-object: calibrate {}/{}: {} captures, {} samples", experiment.name, run.label, attempts, samples.len());
		results.push(RunResult {
			label: run.label.clone(),
			capture: origin.report(renderer, &request)?,
			environment: environment_json(&run.environment),
			camera: camera.cframe_components(),
			fov: camera.fov,
			samples,
		});
	}
	output::write_atomic(&out.join("samples.json"), serde_json::to_string_pretty(&results)?.as_bytes())?;
	Ok(())
}

/// The catalog cap's dark crown reads 0.4-1.1 of 255 brighter in r-object in green and blue (its sky
/// specular 2-3 % over Studio's, the sun's term 1-2 %): the cap (its asset file, a Plastic block with
/// a textured FileMesh) in tools/parity.py's iso view, with a dark and a white Plastic ball and a dark
/// SmoothPlastic one beside it as far from the camera; under the sky specular alone at 0 and +2 EV
/// (the tone curve's toe against the reflection), the sun alone and the default lighting.
pub fn cap_terms(path: &std::path::Path) -> Result<Experiment> {
	let document = crate::scene::load::read_file(path)?;
	let center = crate::scene::extract::extract(&document).parts.first().map(|part| Vec3::from(part.cframe.translation)).unwrap_or(Vec3::ZERO);
	let mut experiment = decompose(path)?;
	experiment.name = "cap-terms".into();
	// tools/parity.py's catalog-cap iso view (its report's camera)
	let eye = Vec3::new(1.627_135_3, 7.053_428, -1.192_503);
	let look = Vec3::new(-0.577_353, -0.577_344_7, 0.577_353);
	let right = look.cross(Vec3::Y).normalize();
	let up = right.cross(look).normalize();
	let distance = (center - eye).length();
	for (name, offset, color, material) in [("dark-plastic", right * 2.4, 70u8, 256u32), ("white-plastic", -right * 2.4, 255, 256), ("dark-smooth", -up * 2.2, 70, 272)] {
		// as far from the eye as the cap
		let position = eye + (center + offset - eye).normalize() * distance;
		experiment.model.part(&PartSpec { name: name.into(), cframe: glam::Affine3A::from_translation(position), size: Vec3::splat(1.6), color: [color; 3], material, shape: Some(0), cast_shadow: false, ..Default::default() });
	}
	let camera = CameraSpec::LookAt { eye: eye.into(), target: (eye + look * 10.0).into(), fov: 70.0 };
	let off = Environment { brightness: 0.0, ambient: Vec3::ZERO, outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, ..Environment::default() };
	let sky = Environment { environment_specular_scale: 1.0, ..off.clone() };
	experiment.runs = vec![
		Run { label: "sky-ev0".into(), environment: sky.clone(), camera: camera.clone() },
		Run { label: "sky-ev2".into(), environment: Environment { exposure_compensation: 2.0, ..sky }, camera: camera.clone() },
		Run { label: "sun-ev0".into(), environment: Environment { brightness: 2.0, ..off }, camera: camera.clone() },
		Run { label: "all-ev0".into(), environment: Environment::default(), camera },
	];
	Ok(experiment)
}
