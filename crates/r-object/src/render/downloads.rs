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

/// The asset a texture key draws: an EmissiveMask's ([`mask_key`]), a material's colour map's ([`material_key`], [`super::texels::older_key`]), a Decal's, Texture's
/// or mesh's image's ([`image_key`]), a material's roughness map's ([`rough_key`], which reads the normal and the metalness map too) or a Pixelated
/// map's ([`raw_key`]), CrackedLava's colour map for its glow ([`super::texels::lava_key`], which reads the roughness map too), else the
/// key itself.
#[doc(hidden)]
pub fn key_source(key: &str) -> &str {
	let key = key.strip_prefix(super::texels::RAW_PREFIX).unwrap_or(key);
	if let Some((_, roughness)) = super::texels::rough_maps(key) {
		return roughness;
	}
	if let Some((color, _)) = super::texels::lava_maps(key) {
		return color;
	}
	let key = [super::texels::MASK_PREFIX, super::texels::MATERIAL_PREFIX, super::texels::IMAGE_PREFIX].into_iter().find_map(|prefix| key.strip_prefix(prefix)).unwrap_or(key);
	super::texels::older_map(key).1
}

/// Whether the program supplied any of what the texture of `key` is made from: its [`key_source`], or the normal map whose lost
/// relief a roughness map takes in and the metalness map it lies beside ([`rough_key`]).
#[doc(hidden)]
pub fn is_supplied(assets: &r_object_assets::Assets, key: &str) -> bool {
	let rough = key.strip_prefix(super::texels::RAW_PREFIX).unwrap_or(key);
	let normal = super::texels::rough_maps(rough).map(|(normal, _)| normal);
	normal.into_iter().chain(super::texels::rough_metalness(rough)).chain([key_source(key)]).any(|uri| assets.is_provided(uri))
}

/// Everything drawing `scene` downloads: meshes and unions, SurfaceAppearances' TexturePacks and maps, textures, decals,
/// clothing templates, the materials' maps, particle, beam and trail textures, as
/// [`r_object_assets::Assets::warm`] takes them, to fetch ahead of a render. Studio's own content and local files are
/// left out.
pub fn downloads(scene: &Scene) -> Vec<r_object_assets::Download> {
	scene_downloads(scene, false)
}

/// [`downloads`], with what else a view of `scene` under its sky draws with and a render fetches as it comes to it: the sky's
/// images, the sun's and the moon's, the maps of the MaterialVariants its parts are made of, and the packs its decals draw: fetched
/// one by one as drawing comes to them, each would be a round trip of its own, and a program that can fetch nothing during a render
/// (r-object-web) would do without.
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
			// a plain part's MaterialVariant or built-in material: its maps (a terrain's own without the 2022 materials are variants too)
			let plain = part.surface_appearance.is_none() && part.texture.is_none() && part.composite.is_none() && super::in_draw::shows_material(part);
			if let Some(variant) = scene.materials.variant(part.material, &part.material_variant).filter(|_| plain) {
				for map in [&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask].into_iter().flatten() {
					out.image(map);
				}
			} else if let Some(textures) = super::materials::part_textures(&part.class, part.material, &part.material_variant, scene.materials.use_2022).filter(|_| plain) {
				for map in textures.read(super::materials::glows(&part.class, part.material)).into_iter().flatten() {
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
