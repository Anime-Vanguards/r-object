//! What drawing a scene downloads ([`downloads`]), to fetch ahead of a render.


use crate::scene::{Geometry, Scene};

/// `R_OBJECT_PRUNE_DOWNLOADS=0` disables static pruning of shadowed/invisible material textures in
/// [`downloads`] (restoring the prior behavior of warming ForceField materials, `part.texture`
/// overridden by `SurfaceAppearance`/`composite`, and fully transparent decals).
fn prune_downloads_enabled() -> bool {
	std::env::var("R_OBJECT_PRUNE_DOWNLOADS").as_deref() != Ok("0")
}

/// The asset a texture key draws: an EmissiveMask's ([`mask_key`]), a material's colour map's ([`material_key`]) or a Pixelated map's
/// ([`raw_key`]), else the key itself.
pub(super) fn key_source(key: &str) -> &str {
	let key = key.strip_prefix(super::texels::RAW_PREFIX).unwrap_or(key);
	key.strip_prefix(super::texels::MASK_PREFIX).or_else(|| key.strip_prefix(super::texels::MATERIAL_PREFIX)).unwrap_or(key)
}

/// Everything drawing `scene` downloads: meshes and unions, SurfaceAppearances' TexturePacks and maps, textures, decals,
/// clothing templates, the built-in materials' maps, particle, beam and trail textures, as
/// [`r_object_assets::Assets::warm`] takes them, to fetch ahead of a render. Studio's own content and local files are
/// left out.
pub fn downloads(scene: &Scene) -> Vec<r_object_assets::Download> {
	scene_downloads(scene, false)
}

/// [`downloads`], with what else a view of `scene` under its sky draws with and a render fetches as it comes to it: the sky's
/// images, the sun's and the moon's, the maps of the MaterialVariants its parts are made of, and the packs its decals draw. For
/// a program that can fetch nothing during a render (r-object-web).
pub fn view_downloads(scene: &Scene) -> Vec<r_object_assets::Download> {
	scene_downloads(scene, true)
}

/// The texture packs among [`view_downloads`]: the ones that name more to download once they are there.
pub fn texture_packs(scene: &Scene) -> std::collections::HashSet<&str> {
	let of_surfaces = scene.parts.iter().filter_map(|part| part.surface_appearance.as_ref()?.texture_pack.as_ref());
	of_surfaces.chain(decal_packs(scene)).map(String::as_str).collect()
}

/// The packs the decals shown draw.
fn decal_packs(scene: &Scene) -> impl Iterator<Item = &String> {
	let shown = scene.parts.iter().filter(|part| !part.shadow_only).flat_map(|part| &part.decals).filter(|decal| decal.transparency < 1.0);
	shown.filter_map(|decal| decal.drawn_pack())
}

fn scene_downloads(scene: &Scene, view: bool) -> Vec<r_object_assets::Download> {
	use r_object_assets::Download;
	let prune = prune_downloads_enabled();
	let mut out: Vec<Download> = Vec::new();
	let image = |uri: &str, out: &mut Vec<Download>| {
		if matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. } | r_object_assets::ContentId::Thumbnail(_))) {
			out.push(Download::Asset(uri.to_string()));
		}
	};
	for part in &scene.parts {
		match &part.geometry {
			Geometry::MeshPart { mesh, .. } | Geometry::Special { mesh: Some(mesh), .. } => out.push(Download::Asset(mesh.clone())),
			Geometry::Union { asset: Some(asset), .. } => out.push(Download::Asset(asset.clone())),
			_ => {}
		}
		let forcefield = prune && super::materials::params(part.material).shading == super::materials::SHADING_FORCEFIELD;
		if forcefield {
			if let Some(texture) = part.forcefield_texture() {
				image(texture, &mut out);
			}
		} else {
			if let Some(appearance) = &part.surface_appearance {
				let maps = [&appearance.color_map, &appearance.normal_map, &appearance.metalness_map, &appearance.roughness_map];
				// (a published pack's maps stand in where the appearance names none of its own)
				if let Some(pack) = appearance.texture_pack.as_ref().filter(|_| maps.iter().all(|map| map.is_none())) {
					out.push(Download::Asset(pack.clone()));
				}
				for map in maps.into_iter().chain([&appearance.emissive_mask]).flatten() {
					image(map, &mut out);
				}
			}
			// `part_material` ignores `part.texture` whenever `surface_appearance` or `composite` wins
			let texture_used = !prune || (part.surface_appearance.is_none() && part.composite.is_none());
			if texture_used && let Some(texture) = &part.texture {
				image(texture, &mut out);
			}
			if let Some(composite) = &part.composite {
				for layer in composite.layers() {
					out.push(Download::Asset(layer.image.clone()));
				}
			}
			// a plain part's built-in material: its maps
			let plain = part.surface_appearance.is_none() && part.texture.is_none() && part.composite.is_none() && !matches!(part.geometry, Geometry::Special { .. });
			if let Some(textures) = super::materials::built_in_textures(part.material, super::materials::shows_2022(&part.class, scene.materials.use_2022)).filter(|_| plain) {
				for map in textures.maps.into_iter().flatten() {
					out.push(Download::Asset(format!("rbxassetid://{map}")));
				}
			}
		}
		for decal in &part.decals {
			if prune && (part.shadow_only || decal.transparency >= 1.0) {
				continue;
			}
			image(&decal.texture, &mut out);
			let surface = &decal.surface;
			for map in [&surface.normal_map, &surface.metalness_map, &surface.roughness_map, &surface.emissive_mask].into_iter().flatten() {
				image(map, &mut out);
			}
		}
	}
	for emitter in &scene.particles {
		let (detail, warp) = emitter.layer_textures();
		for texture in emitter.texture.as_deref().into_iter().chain(detail).chain(warp) {
			image(texture, &mut out);
		}
	}
	let effects = scene.beams.iter().map(|beam| &beam.texture).chain(scene.trails.iter().map(|trail| &trail.texture));
	for texture in effects.flatten() {
		image(texture, &mut out);
	}
	if view {
		for pack in decal_packs(scene) {
			image(pack, &mut out);
		}
		let sky = scene.environment.sky.clone().unwrap_or_default();
		let bodies = [&sky.sun_texture, &sky.moon_texture].into_iter().filter(|_| sky.celestial_bodies_shown);
		for uri in sky.skybox.iter().chain(bodies) {
			image(uri, &mut out);
		}
		for part in scene.parts.iter().filter(|part| part.surface_appearance.is_none()) {
			if let Some(variant) = scene.materials.variant(part.material, &part.material_variant) {
				for map in [&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask].into_iter().flatten() {
					image(map, &mut out);
				}
			}
		}
	}
	let mut seen = std::collections::HashSet::new();
	out.retain(|download| seen.insert(download.clone()));
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use crate::scene::environment::Sky;
	use r_object_assets::Download;

	fn uris(downloads: Vec<Download>) -> Vec<String> {
		downloads.into_iter().map(|Download::Asset(uri)| uri).collect()
	}

	#[test]
	fn a_views_downloads_have_the_skys_images_and_the_bodies_it_shows() {
		let mut model = ModelBuilder::new("Plate");
		model.part(&PartSpec { name: "Plate".into(), ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(uris(view_downloads(&scene)), uris(downloads(&scene)), "the default sky is the install's own files");
		let mut sky = Sky { sun_texture: "rbxassetid://21".into(), moon_texture: "rbxassetid://22".into(), ..Default::default() };
		sky.skybox = std::array::from_fn(|face| format!("rbxassetid://{}", 11 + face));
		scene.environment.sky = Some(sky.clone());
		let of_sky = |scene: &Scene| uris(view_downloads(scene)).into_iter().filter(|uri| !uris(downloads(scene)).contains(uri)).collect::<Vec<_>>();
		assert_eq!(of_sky(&scene), [11, 12, 13, 14, 15, 16, 21, 22].map(|id| format!("rbxassetid://{id}")));
		scene.environment.sky = Some(Sky { celestial_bodies_shown: false, ..sky });
		assert_eq!(of_sky(&scene).len(), 6, "neither body is drawn");
	}

	/// A decal's pack is in both lists where the renderer draws it, and in neither where the decal has an image or a map of its
	/// own or is not shown. What a native caller fetches ahead stays as it was.
	#[test]
	fn a_views_downloads_have_the_packs_its_decals_draw() {
		use crate::scene::{Decal, DecalSurface};
		let mut model = ModelBuilder::new("Plate");
		model.part(&PartSpec { name: "Plate".into(), ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let packed = |id: u32| Decal {
			face: 0,
			texture: String::new(),
			color: glam::Vec3::ONE,
			transparency: 0.0,
			z_index: 1,
			tiling: None,
			uv_offset: [0.0; 2],
			uv_scale: [1.0; 2],
			surface: DecalSurface { texture_pack: Some(format!("rbxassetid://{id}")), ..Default::default() },
		};
		let decals = vec![
			packed(1),
			Decal { texture: "rbxassetid://20".into(), ..packed(2) },
			Decal { surface: DecalSurface { normal_map: Some("rbxassetid://30".into()), ..packed(3).surface }, ..packed(3) },
			Decal { transparency: 1.0, ..packed(4) },
		];
		std::sync::Arc::make_mut(&mut scene.parts[0]).decals = decals;
		assert_eq!(texture_packs(&scene), std::collections::HashSet::from(["rbxassetid://1"]));
		assert_eq!(uris(downloads(&scene)), ["rbxassetid://20", "rbxassetid://30"]);
		assert_eq!(uris(view_downloads(&scene)), ["rbxassetid://20", "rbxassetid://30", "rbxassetid://1"]);
		std::sync::Arc::make_mut(&mut scene.parts[0]).shadow_only = true;
		assert!(texture_packs(&scene).is_empty() && view_downloads(&scene).is_empty());
	}
}
