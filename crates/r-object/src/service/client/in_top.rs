use std::path::Path;
use std::time::Duration;
use anyhow::Result;
use crate::job::Job;
use super::{RENDER_TIMEOUT, absolute, file_here, post, relative_here};

/// Sends a job to the service (starting it if needed) and returns its result JSON.
pub fn render(state_dir: &Path, job: &Job, offline: bool) -> Result<serde_json::Value> {
	let mut job = job.clone();
	job.relative_to = relative_here(job.relative_to);
	job.input = file_here(&job.input);
	job.materials_from = job.materials_from.as_deref().map(file_here);
	job.lighting_from = job.lighting_from.as_deref().map(file_here);
	if let Some(map) = &mut job.map {
		map.file = file_here(&map.file);
	}
	job.playback_file = job.playback_file.as_deref().map(absolute);
	job.out = job.out.as_deref().map(absolute);
	post(state_dir, "/render", &serde_json::to_vec(&job)?, offline, RENDER_TIMEOUT)
}

/// Sends a video job to the service (starting it if needed) and returns its result JSON.
pub fn video(state_dir: &Path, job: &crate::video::VideoJob, offline: bool) -> Result<serde_json::Value> {
	let mut job = job.clone();
	job.relative_to = relative_here(job.relative_to);
	job.input = file_here(&job.input);
	job.materials_from = job.materials_from.as_deref().map(file_here);
	job.lighting_from = job.lighting_from.as_deref().map(file_here);
	if let Some(map) = &mut job.map {
		map.file = file_here(&map.file);
	}
	job.playback_file = job.playback_file.as_deref().map(absolute);
	job.ffmpeg = job.ffmpeg.map(|ffmpeg| if ffmpeg.exists() { absolute(&ffmpeg) } else { ffmpeg });
	job.out = job.out.as_deref().map(absolute);
	post(state_dir, "/video", &serde_json::to_vec(&job)?, offline, Duration::from_secs(3600))
}
