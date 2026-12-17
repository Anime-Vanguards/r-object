//! The pre-2022 materials' detail normal maps as one array texture, a layer each, that mesh.wgsl reads over a part's own relief
//! (render::materials::DETAIL_PRE2022).
//!
//! Every layer is 512 x 512 RGBA8 with the normal's x in red and y in green. The one layer there is is Plastic's grain, r-object's
//! own ([`plastic_grain`]), made here and not read from anywhere: no Roblox install is asked for one.

use super::{Renderer, plastic_grain};
use std::sync::Arc;

/// A layer's side in texels.
const SIDE: u32 = plastic_grain::SIDE as u32;
/// The levels of a 512 x 512 chain.
const LEVELS: u32 = 10;

pub(super) struct DetailMaps {
	pub view: wgpu::TextureView,
}

impl Renderer {
	/// The detail maps, made the first time a scene draws a material that has one.
	pub(super) fn detail_maps(&self) -> Arc<DetailMaps> {
		self.detail_maps.get_or_init(|| Arc::new(self.make_detail_maps())).clone()
	}

	fn make_detail_maps(&self) -> DetailMaps {
		// a layer each, in the order materials::DETAIL_PRE2022 names them
		let layers = [plastic_grain::levels()];
		let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
			label: Some("detail normal maps"),
			size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: layers.len() as u32 },
			mip_level_count: LEVELS,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Rgba8Unorm,
			usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
			view_formats: &[],
		});
		let mut bytes = 0u64;
		for (layer, levels) in layers.iter().enumerate() {
			assert_eq!(levels.len(), LEVELS as usize, "detail layer {layer}'s levels");
			for (level, data) in levels.iter().enumerate() {
				let side = SIDE >> level;
				self.gpu.write_texture(
					wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
					data,
					wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
					wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
				);
				bytes += data.len() as u64;
			}
		}
		self.gpu.uploaded(bytes);
		DetailMaps { view: texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }) }
	}
}

#[cfg(test)]
mod tests {
	use super::super::*;
	use crate::scene::build::{ModelBuilder, PartSpec};

	/// A white 40-stud slab of `material` seen straight down from 3 studs under a low sun from the east: the red channel of its
	/// 320 x 180 picture, row by row.
	fn rows(renderer: &Renderer, material: u32, use_2022: bool) -> Vec<Vec<f32>> {
		let mut model = ModelBuilder::new("Slab");
		model.part(&PartSpec { name: "Slab".into(), size: Vec3::new(40.0, 1.0, 40.0), color: [255; 3], material, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.materials.use_2022 = use_2022;
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 2.0);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
		(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (8.0, 0.0, false);
		let request = ViewRequest {
			width: 320,
			height: 180,
			camera: CameraSpec::LookAt { eye: [0.0, 3.5, -0.003], target: [0.0, 0.5, 0.0], fov: 70.0 },
			background: Background::Color([0.0; 3]),
			bloom: false,
			..Default::default()
		};
		let (images, stats) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		// (the sky is missing without an install; the grain is not)
		assert!(!stats.missing.iter().any(|missing| missing.contains("detail") || missing.contains("plastic")), "{:?}", stats.missing);
		(0..180).map(|y| (0..320).map(|x| images[0].rgba[(y * 320 + x) * 4] as f32).collect()).collect()
	}

	/// Each row less its 9-pixel mean: the relief without the light's slow change across the view.
	fn relief(rows: &[Vec<f32>]) -> Vec<Vec<f32>> {
		rows.iter().map(|row| (4..row.len() - 4).map(|x| row[x] - row[x - 4..=x + 4].iter().sum::<f32>() / 9.0).collect()).collect()
	}

	fn spread(relief: &[Vec<f32>]) -> f32 {
		let count: usize = relief.iter().map(Vec::len).sum();
		(relief.iter().flatten().map(|value| value * value).sum::<f32>() / count as f32).sqrt()
	}

	/// Pre-2022 Plastic shows r-object's own grain with no Roblox install to read (render::plastic_grain), a tile every 1 / 1.3 studs;
	/// SmoothPlastic and 2022 Plastic show none (render::materials::DETAIL_PRE2022).
	#[test]
	fn pre_2022_plastic_shows_its_grain_without_an_install() {
		let state = std::env::temp_dir().join(format!("r-object-detail-maps-{}", std::process::id()));
		// (a folder that is not there: no install at all, r_object_assets::studio)
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(state.join("no-install")), ..r_object_assets::AssetConfig::new(&state) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let plastic = relief(&rows(&renderer, materials::PLASTIC, false));
		let smooth = relief(&rows(&renderer, 272, false));
		let plastic_2022 = relief(&rows(&renderer, materials::PLASTIC, true));
		let _ = std::fs::remove_dir_all(&state);
		assert!(spread(&plastic) > 1.0, "pre-2022 Plastic: {}", spread(&plastic));
		assert!(spread(&smooth) < 0.5 && spread(&plastic_2022) < 0.5, "SmoothPlastic {}, 2022 Plastic {}", spread(&smooth), spread(&plastic_2022));
		// the grain repeats every tile: 1 / 1.3 studs, 180 / (2 x 3 x tan 35 degrees) = 42.84 pixels a stud
		let at = |lag: usize| plastic.iter().map(|row| row.iter().zip(&row[lag..]).map(|(x, y)| x * y).sum::<f32>()).sum::<f32>() / (plastic[0].len() - lag) as f32;
		let period = (20..50).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
		assert!((period as f32 - 42.84 / 1.3).abs() <= 1.0, "period {period} px");
	}
}
