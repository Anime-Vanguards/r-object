//! What an analysis can ask the native renderer for. Only read-back data crosses this boundary.

use glam::Vec3;
use super::{Layers, LodView, in_scene::ViewRequest};
use crate::{budget::GpuGate, scene::Scene};

/// The capture viewport's height in GUI pixels (1116 device pixels at DPI 144).
pub const REFERENCE_HEIGHT: f32 = 744.0;

pub struct ViewImage {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
	pub layers: Option<Layers>,
	pub lod: Option<LodView>,
}

pub struct RenderStats {
	pub missing: Vec<String>,
	pub warnings: Vec<String>,
}

pub struct Adapter {
	pub backend: String,
	pub device_type: String,
	pub vendor: u32,
	pub device: u32,
}

pub trait ImageRenderer: Sync {
	fn assets(&self) -> &r_object_assets::Assets;
	fn framing_bounds(&self, scene: &Scene) -> Option<(Vec3, Vec3)>;
	fn subject_box(&self, scene: &Scene) -> Option<(Vec3, Vec3)>;
	fn render_gated(&self, scene: &Scene, views: &[ViewRequest], gate: Option<&GpuGate>) -> anyhow::Result<(Vec<ViewImage>, RenderStats)>;
	fn render(&self, scene: &Scene, views: &[ViewRequest]) -> anyhow::Result<(Vec<ViewImage>, RenderStats)> {
		self.render_gated(scene, views, None)
	}
	fn adapter(&self) -> Adapter;
	fn fresh(&self) -> anyhow::Result<Box<dyn ImageRenderer>>;
}
