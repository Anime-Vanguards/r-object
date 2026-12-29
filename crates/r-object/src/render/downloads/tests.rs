	use super::*;
	use std::collections::HashMap;
	use crate::scene::Scene;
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
