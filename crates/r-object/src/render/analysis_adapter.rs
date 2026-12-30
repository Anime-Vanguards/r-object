use super::{Renderer, Scene, ViewRequest};
use glam::Vec3;
use r_object_scene::render::analysis::{Adapter, ImageRenderer, RenderStats, ViewImage};

impl ImageRenderer for Renderer {
	fn assets(&self) -> &r_object_assets::Assets {
		&self.assets
	}

	fn framing_bounds(&self, scene: &Scene) -> Option<(Vec3, Vec3)> {
		self.framing_bounds(scene)
	}

	fn subject_box(&self, scene: &Scene) -> Option<(Vec3, Vec3)> {
		crate::video::in_render::subject_box(self, scene)
	}

	fn render_gated(&self, scene: &Scene, views: &[ViewRequest], gate: Option<&crate::budget::GpuGate>) -> anyhow::Result<(Vec<ViewImage>, RenderStats)> {
		let (images, stats) = self.render_gated(scene, views, gate)?;
		let views = images.into_iter().map(|image| ViewImage {
			width: image.width,
			height: image.height,
			rgba: image.rgba,
			layers: image.layers,
			lod: image.lod,
		}).collect();
		Ok((views, RenderStats { missing: stats.missing, warnings: stats.warnings }))
	}

	fn adapter(&self) -> Adapter {
		let info = &self.gpu.adapter_info;
		Adapter { backend: format!("{:?}", info.backend), device_type: format!("{:?}", info.device_type), vendor: info.vendor, device: info.device }
	}

	fn fresh(&self) -> anyhow::Result<Box<dyn ImageRenderer>> {
		Ok(Box::new(Self::new(self.gpu.clone(), self.assets.clone())?))
	}
}
