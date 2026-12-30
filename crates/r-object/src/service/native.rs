//! The service's adapter, retained between wakes, and the renderer that lives for one wake.
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use anyhow::Result;
use serde_json::Value;

use super::{Backend, warm};
use crate::{budget::{GpuFree, GpuGate}, job, render::{Renderer, gpu::{Gpu, GpuAdapter}}, video};

pub(super) struct Native {
	adapter: GpuAdapter,
	scenes: job::SceneCache,
}

pub(super) struct Awake {
	renderer: Renderer,
	offline: Renderer,
	warmer: OnceLock<warm::Warmer>,
}

impl Awake {
	pub(super) fn renderer(&self, offline: bool) -> &Renderer {
		let renderer = if offline { &self.offline } else { &self.renderer };
		renderer.fit_vram();
		renderer
	}
}

impl Backend for Native {
	type Device = Awake;
	type Job = job::Job;
	type Video = video::VideoJob;

	fn find() -> Result<(Self, wgpu::AdapterInfo)> {
		let adapter = GpuAdapter::find()?;
		let info = adapter.adapter.get_info();
		Ok((Self { adapter, scenes: job::SceneCache::default() }, info))
	}

	fn wake(&self, assets: &r_object_assets::Assets, lost: impl Fn(&str) + Send + Sync + 'static) -> Result<Awake> {
		let start = Instant::now();
		let gpu = Arc::new(Gpu::on_adapter(&self.adapter)?);
		let device_ms = start.elapsed().as_secs_f64() * 1000.0;
		let renderer = Renderer::new(gpu, assets.clone())?;
		let offline = renderer.with_assets(assets.with_offline(true));
		let total_ms = start.elapsed().as_secs_f64() * 1000.0;
		eprintln!("r-object: GPU device and renderer made in {total_ms:.0} ms (device {device_ms:.0}, renderer {:.0} ms)", total_ms - device_ms);
		renderer.gpu.on_lost(lost);
		Ok(Awake { renderer, offline, warmer: OnceLock::new() })
	}

	fn release_idle(device: &Awake) {
		device.renderer.release_idle();
	}

	fn release_scenes(&self) {
		self.scenes.release_all();
	}

	fn trim(device: &Awake) {
		device.renderer.trim();
		let _ = device.renderer.gpu.poll(wgpu::PollType::Poll);
	}

	fn relieve(&self, device: &Awake, goal: u64) -> u64 {
		job::relieve(&device.renderer, &self.scenes, goal)
	}

	fn health(device: &Awake) -> (Value, Option<GpuFree>) {
		(device.renderer.cache_stats(), device.renderer.gpu.free_memory())
	}

	fn draws_shared(&self) -> u64 {
		self.scenes.draws_shared()
	}

	fn warm(device: &Awake, stop: impl Fn() -> bool) {
		warm::burst(&device.renderer.gpu, &device.warmer, stop);
	}

	fn warm_ffmpeg() {
		video::warm_ffmpeg();
	}

	fn render(&self, device: &Awake, offline: bool, gate: &GpuGate, job: &job::Job) -> Result<Value> {
		Ok(serde_json::to_value(job::run_gated(device.renderer(offline), &self.scenes, job, Some(gate))?)?)
	}

	fn video(&self, device: &Awake, offline: bool, gate: &GpuGate, job: &video::VideoJob, early: &mut dyn FnMut(serde_json::Result<Vec<u8>>, Option<PathBuf>)) -> Result<Value> {
		let mut sheet = |result: &video::VideoResult| early(serde_json::to_vec(result), result.pending.clone());
		Ok(serde_json::to_value(video::run_with(device.renderer(offline), &self.scenes, job, Some(gate), Some(&mut sheet))?)?)
	}

	fn fail_pending(path: &Path, error: &str) {
		video::fail_pending(path, error);
	}
}
