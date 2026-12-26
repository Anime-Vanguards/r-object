//! What drawing a scene downloads ([`downloads`]), to fetch ahead of a render.


use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::scene::{Decal, Geometry, MaterialVariant, Scene};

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

/// The texture packs among [`view_downloads`], the ones that name more to download once they are there, and how many surfaces each
/// is drawn on.
pub fn texture_packs(scene: &Scene) -> HashMap<&str, u64> {
	let of_surfaces = scene.parts.iter().filter_map(|part| part.surface_appearance.as_ref()?.texture_pack.as_ref());
	let mut packs = HashMap::new();
	for pack in of_surfaces.chain(decal_packs(scene)) {
		*packs.entry(pack.as_str()).or_default() += 1;
	}
	packs
}

/// The bytes of the names of the images and meshes `scene`'s parts are drawn with, a name counted again for each part that has it:
/// a render writes them out so. A MaterialVariant's are in the scene once and in the material of every part it is on.
pub fn name_bytes(scene: &Scene) -> u64 {
	let length = |names: &[&Option<String>]| names.iter().map(|name| name.as_ref().map_or(0, String::len) as u64).sum::<u64>();
	let of_variants: HashMap<*const MaterialVariant, u64> = scene.materials.variants.iter().map(|variant| (std::ptr::from_ref(variant), length(&variant_maps(variant)))).collect();
	let of_decal = |decal: &Decal| {
		let surface = &decal.surface;
		decal.texture.len() as u64 + length(&[&surface.normal_map, &surface.metalness_map, &surface.roughness_map, &surface.emissive_mask, &surface.texture_pack])
	};
	let of_part = |part: &crate::scene::Part| {
		let mesh = match &part.geometry {
			Geometry::MeshPart { mesh, .. } | Geometry::Special { mesh: Some(mesh), .. } | Geometry::Union { asset: Some(mesh), .. } => mesh.len() as u64,
			_ => 0,
		};
		let surface = match &part.surface_appearance {
			Some(own) => length(&[&own.color_map, &own.normal_map, &own.metalness_map, &own.roughness_map, &own.emissive_mask, &own.texture_pack]),
			None => scene.materials.variant(part.material, &part.material_variant).map_or(0, |variant| of_variants[&std::ptr::from_ref(variant)]),
		};
		let worn = part.composite.iter().flat_map(|composite| composite.layers()).map(|layer| layer.image.len() as u64).sum::<u64>();
		mesh + surface + worn + length(&[&part.texture]) + part.decals.iter().map(of_decal).sum::<u64>()
	};
	scene.parts.iter().map(|part| of_part(part)).sum()
}

fn variant_maps(variant: &MaterialVariant) -> [&Option<String>; 5] {
	[&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask]
}

/// The downloads of a scene in the order it first names them. Many parts name the same ones, so each is copied once.
#[derive(Default)]
struct Named<'a> {
	seen: HashSet<Cow<'a, str>>,
	out: Vec<r_object_assets::Download>,
}

impl<'a> Named<'a> {
	fn add(&mut self, uri: impl Into<Cow<'a, str>>) {
		let uri = uri.into();
		if !self.seen.contains(&uri) {
			self.out.push(r_object_assets::Download::Asset(uri.to_string()));
			self.seen.insert(uri);
		}
	}

	/// An image, where it is one to download.
	fn image(&mut self, uri: &'a str) {
		use r_object_assets::ContentId;
		if !self.seen.contains(uri) && matches!(ContentId::parse(uri), Ok(ContentId::Asset { .. } | ContentId::Thumbnail(_))) {
			self.add(uri);
		}
	}
}

/// The packs the decals shown draw.
fn decal_packs(scene: &Scene) -> impl Iterator<Item = &String> {
	let shown = scene.parts.iter().filter(|part| !part.shadow_only).flat_map(|part| &part.decals).filter(|decal| decal.transparency < 1.0);
	shown.filter_map(|decal| decal.drawn_pack())
}

fn scene_downloads(scene: &Scene, view: bool) -> Vec<r_object_assets::Download> {
	let prune = prune_downloads_enabled();
	let default_sky = crate::scene::environment::Sky::default();
	let mut out = Named::default();
	for part in &scene.parts {
		match &part.geometry {
			Geometry::MeshPart { mesh, .. } | Geometry::Special { mesh: Some(mesh), .. } => out.add(mesh),
			Geometry::Union { asset: Some(asset), .. } => out.add(asset),
			_ => {}
		}
		let forcefield = prune && super::materials::params(part.material).shading == super::materials::SHADING_FORCEFIELD;
		if forcefield {
			if let Some(texture) = part.forcefield_texture() {
				out.image(texture);
			}
		} else {
			if let Some(appearance) = &part.surface_appearance {
				let maps = [&appearance.color_map, &appearance.normal_map, &appearance.metalness_map, &appearance.roughness_map];
				// (a published pack's maps stand in where the appearance names none of its own)
				if let Some(pack) = appearance.texture_pack.as_ref().filter(|_| maps.iter().all(|map| map.is_none())) {
					out.add(pack);
				}
				for map in maps.into_iter().chain([&appearance.emissive_mask]).flatten() {
					out.image(map);
				}
			}
			// `part_material` ignores `part.texture` whenever `surface_appearance` or `composite` wins
			let texture_used = !prune || (part.surface_appearance.is_none() && part.composite.is_none());
			if texture_used && let Some(texture) = &part.texture {
				out.image(texture);
			}
			if let Some(composite) = &part.composite {
				for layer in composite.layers() {
					out.add(&layer.image);
				}
			}
			// a plain part's built-in material: its maps
			let plain = part.surface_appearance.is_none() && part.texture.is_none() && part.composite.is_none() && !matches!(part.geometry, Geometry::Special { .. });
			if let Some(textures) = super::materials::built_in_textures(part.material, super::materials::shows_2022(&part.class, scene.materials.use_2022)).filter(|_| plain) {
				for map in textures.maps.into_iter().flatten() {
					out.add(format!("rbxassetid://{map}"));
				}
			}
		}
		for decal in &part.decals {
			if prune && (part.shadow_only || decal.transparency >= 1.0) {
				continue;
			}
			out.image(&decal.texture);
			let surface = &decal.surface;
			for map in [&surface.normal_map, &surface.metalness_map, &surface.roughness_map, &surface.emissive_mask].into_iter().flatten() {
				out.image(map);
			}
		}
	}
	for emitter in &scene.particles {
		let (detail, warp) = emitter.layer_textures();
		for texture in emitter.texture.as_deref().into_iter().chain(detail).chain(warp) {
			out.image(texture);
		}
	}
	let effects = scene.beams.iter().map(|beam| &beam.texture).chain(scene.trails.iter().map(|trail| &trail.texture));
	for texture in effects.flatten() {
		out.image(texture);
	}
	if view {
		for pack in decal_packs(scene) {
			out.image(pack);
		}
		let sky = scene.environment.sky.as_ref().unwrap_or(&default_sky);
		let bodies = [&sky.sun_texture, &sky.moon_texture].into_iter().filter(|_| sky.celestial_bodies_shown);
		for uri in sky.skybox.iter().chain(bodies) {
			out.image(uri);
		}
		let mut variants = HashSet::new();
		for part in scene.parts.iter().filter(|part| part.surface_appearance.is_none()) {
			if let Some(variant) = scene.materials.variant(part.material, &part.material_variant).filter(|variant| variants.insert(std::ptr::from_ref(*variant))) {
				for map in variant_maps(variant).into_iter().flatten() {
					out.image(map);
				}
			}
		}
	}
	out.out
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

	/// Each name a part is drawn with counts, and again for each part it is on.
	#[test]
	fn a_name_counts_for_every_part_drawn_with_it() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Content, Enum};
		const MAPS: [&str; 5] = ["ColorMapContent", "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent", "EmissiveMaskContent"];
		let long = |id: usize| Content::from_uri(format!("rbxassetid://{id}{}", "0".repeat(986)));
		let named = |class: &str, properties: &[&str]| properties.iter().zip(1..).fold(InstanceBuilder::new(class).with_name("Mine"), |of, (property, id)| of.with_property(*property, long(id)));
		let appearance = [&MAPS[..], &["TexturePackContent"]].concat();
		let decal = [&["TextureContent"], &MAPS[1..], &["TexturePackContent"]].concat();
		// the part's class, what is in it with which names, and how many names it is drawn with
		let kinds: [(&'static str, &str, &[&str], usize); 6] = [
			("Part", "", &[], 0),
			("MeshPart", "", &[], 2),
			("UnionOperation", "", &[], 1),
			("Part", "SpecialMesh", &["MeshContent", "TextureContent"], 2),
			("MeshPart", "SurfaceAppearance", &appearance, 2 + 6),
			("Part", "Decal", &decal, 6),
		];
		let bytes = |parts: usize, class: &'static str, dress: &dyn Fn(&mut ModelBuilder, rbx_dom_weak::types::Ref)| {
			let mut model = ModelBuilder::new("Names");
			model.child(model.model, named("MaterialVariant", &MAPS).with_property("BaseMaterial", Enum::from_u32(256)));
			for _ in 0..parts {
				let part = model.part(&PartSpec { name: "Torso".into(), class, material: 256, ..Default::default() });
				let own: &[&str] = match class {
					"MeshPart" => &["MeshContent", "TextureContent"],
					"UnionOperation" => &["Content"],
					_ => &[],
				};
				for (property, id) in own.iter().zip(1..) {
					model.set(part, property, long(id));
				}
				dress(&mut model, part);
			}
			name_bytes(&crate::scene::extract::extract(&model.into_document()))
		};
		let expect = |what: &str, names: usize, class: &'static str, dress: &dyn Fn(&mut ModelBuilder, rbx_dom_weak::types::Ref)| {
			assert_eq!([1, 3].map(|parts| bytes(parts, class, dress)), [1, 3].map(|parts| parts * names as u64 * 1000), "{what}");
		};
		for (class, child, properties, names) in kinds {
			expect(&format!("{class} with {child}"), names, class, &|model, part| {
				if !child.is_empty() {
					model.child(part, named(child, properties).with_property("MeshType", Enum::from_u32(5)));
				}
			});
		}
		expect("a MaterialVariant", 5, "Part", &|model, part| model.set(part, "MaterialVariantSerialized", "Mine"));
		let dressed = |parts: usize, clothes: bool| {
			let mut model = ModelBuilder::new("Clothes");
			model.child(model.model, InstanceBuilder::new("Humanoid"));
			for (class, property) in clothes.then_some([("Shirt", "ShirtTemplateContent"), ("Pants", "PantsTemplateContent"), ("ShirtGraphic", "TextureContent")]).into_iter().flatten() {
				model.child(model.model, named(class, &[property]));
			}
			for _ in 0..parts {
				model.part(&PartSpec { name: "Torso".into(), ..Default::default() });
			}
			name_bytes(&crate::scene::extract::extract(&model.into_document()))
		};
		// (a limb has a mesh of Studio's own beside them)
		assert_eq!([1, 3].map(|parts| dressed(parts, true) - dressed(parts, false)), [3000, 9000]);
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
		assert_eq!(texture_packs(&scene), HashMap::from([("rbxassetid://1", 1)]));
		assert_eq!(uris(downloads(&scene)), ["rbxassetid://20", "rbxassetid://30"]);
		assert_eq!(uris(view_downloads(&scene)), ["rbxassetid://20", "rbxassetid://30", "rbxassetid://1"]);
		std::sync::Arc::make_mut(&mut scene.parts[0]).shadow_only = true;
		assert!(texture_packs(&scene).is_empty() && view_downloads(&scene).is_empty());
	}
}
