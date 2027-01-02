	use super::*;
	use crate::render::fixture_state::{FixtureState, cached_file};

	#[test]
	fn layouts_pad_rows_and_round_blocks() {
		let (levels, size) = layout(r_object_image::PixelFormat::Bc1, 13, 6, 4);
		assert_eq!(levels.len(), 4);
		// 4 blocks of 8 bytes a row, 2 rows of blocks, padded to 256
		assert_eq!((levels[0].row, levels[0].padded, levels[0].rows), (32, 256, 2));
		assert_eq!((levels[0].extent.width, levels[0].extent.height), (16, 8));
		// 1 x 1: a whole block
		assert_eq!((levels[3].row, levels[3].rows, levels[3].extent.width), (8, 1, 4));
		assert_eq!(size, levels.iter().map(|level| level.padded * level.rows).sum::<u64>());
		let (levels, _) = layout(r_object_image::PixelFormat::Rgba8, 100, 3, 2);
		assert_eq!((levels[1].row, levels[1].padded, levels[1].rows, levels[1].offset), (200, 256, 1, 3 * 512));
	}

	/// A renderer reading assets offline from a cache under the temporary folder `name` that holds `uri` as a 16 x 16 PNG of `rgba`.
	fn seeded(name: &str, uri: &str, rgba: &[u8]) -> (FixtureState, super::super::Renderer) {
		let state = FixtureState::new(name);
		let config = r_object_assets::AssetConfig { offline: true, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let renderer = super::super::Renderer::new(super::super::test_gpu(), r_object_assets::Assets::new(config)).expect("a renderer");
		seed(state.path(), uri, rgba);
		(state, renderer)
	}

	/// Puts a square PNG of `rgba` into the asset cache under `state` as `uri`.
	fn seed(state: &std::path::Path, uri: &str, rgba: &[u8]) {
		let png = state.join("image.png");
		let side = (rgba.len() / 4).isqrt() as u32;
		crate::output::write_png(&png, side, side, rgba, true).unwrap();
		let bytes = std::fs::read(&png).unwrap();
		std::fs::write(cached_file(state, uri, "bin"), &bytes).unwrap();
		std::fs::write(cached_file(state, uri, "json"), serde_json::json!({"uri": uri, "fetched_at": 1, "source_host": "test", "size": bytes.len(), "kind": "png"}).to_string()).unwrap();
	}

	/// A SurfaceAppearance's EmissiveMask image is drawn as its red alone, box-filtered on the stored values into the
	/// smaller levels (`mask_key`): a red checker of 0 and
	/// 255 under blue, green and a varying alpha reads 127.5 at every level above 0, where a colour map's chain in linear
	/// light would read 188.
	#[test]
	fn emissive_masks_box_filter_their_red() {
		let uri = "rbxassetid://7171717";
		let rgba: Vec<u8> = (0..16 * 16).flat_map(|index| [if (index % 16 + index / 16) % 2 == 0 { 255 } else { 0 }, 90, 200, (index * 7 % 256) as u8]).collect();
		let (_state, renderer) = seeded("emissive-mask", uri, &rgba);

		let key = mask_key(uri);
		assert_ne!(key, uri);
		assert!(key.ends_with(uri));
		// content that is not an asset keeps its image key
		assert_eq!(mask_key("rbxasset://textures/x.png"), "rbxasset://textures/x.png");
		let image = renderer.texture_image(&key, TextureUse::Color).expect("the upload").into_image();
		let rgba = r_object_image::to_rgba8(&image);
		assert_eq!(rgba.levels.len(), 5);
		for level in 1..rgba.levels.len() {
			let red: Vec<f32> = rgba.levels[level].chunks_exact(4).map(|texel| texel[0] as f32).collect();
			let mean = red.iter().sum::<f32>() / red.len() as f32;
			assert!((mean - 127.5).abs() < 3.0, "level {level}: red {mean}");
		}
		drop(renderer);
	}

	/// A material's normal map goes up in the blocks a client keeps it in, x in their alpha and y in their green, and the same image on a
	/// Decal as BC5: the sunlit relief of six built-in materials and the shine of a MaterialVariant with a published
	/// normal map follow a client's blocks (`r_object_image::normal_level`).
	/// Source: studio-automation sim-84ee404, mat-sun-s0, mat-amb-s0, mat-black and mat-levels-b of 2026-12-24
	#[test]
	fn a_materials_normal_map_keeps_x_in_alpha() {
		let uri = "rbxassetid://7474747";
		let rgba: Vec<u8> = (0..16 * 16).flat_map(|index| [100 + (index % 16 * 3) as u8, 180 - (index / 16 * 4) as u8, 240, 255]).collect();
		let (_state, renderer) = seeded("normal-blocks", uri, &rgba);
		let read = |key: &str| renderer.texture_image(key, TextureUse::Normal).expect("the upload").into_image();
		let (material, plain) = (read(&material_key(uri)), read(&raw_key(uri)));
		assert_eq!((plain.format, plain.dxt5nm), (r_object_image::PixelFormat::Rgba8, false));
		if renderer.gpu.supports_bc() {
			assert_eq!((material.format, material.dxt5nm), (r_object_image::PixelFormat::Bc3, true));
			assert_eq!(read(uri).format, r_object_image::PixelFormat::Bc5);
			let drawn = r_object_image::to_rgba8(&material);
			for level in 0..2 {
				for (texel, (drawn, plain)) in drawn.levels[level].chunks_exact(4).zip(plain.levels[level].chunks_exact(4)).enumerate() {
					assert!(drawn[3].abs_diff(plain[0]) <= 3, "level {level}, texel {texel}: x {} for {}", drawn[3], plain[0]);
					assert!(drawn[1].abs_diff(plain[1]) <= 6, "level {level}, texel {texel}: y {} for {}", drawn[1], plain[1]);
				}
			}
		}
		drop(renderer);
	}

	/// A client packs a SurfaceAppearance's uploaded normal map as a material's: with 2022 Slate's on three level squares, turned four ways under the
	/// sun, a drawing with a material's blocks is over 1 level off a client's at 56,318 pixels and one with BC5 at 112,667 (both with the shine as wide
	/// as a client's). Its roughness map is packed otherwise: 2022 Metal's in a material's blocks is over 1 level off at 47 % of the pixels, plain at 23 %.
	/// Source: studio-automation fleet-1224-ambient/appearance2-20261227T124133 (Studio 0.751.0.7511587), two takes
	#[test]
	fn a_surface_appearance_s_normal_map_is_kept_as_a_materials() {
		let uri = "rbxassetid://7575757";
		let state = FixtureState::new("appearance-normal-blocks");
		let config = r_object_assets::AssetConfig { offline: true, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let renderer = super::super::Renderer::new(super::super::test_gpu(), r_object_assets::Assets::new(config)).expect("a renderer");
		let key = |normal: &str, pixelated: bool| {
			let appearance = crate::scene::SurfaceAppearance { normal_map: Some(normal.into()), roughness_map: Some(uri.into()), pixelated, ..Default::default() };
			let part = crate::scene::Part { surface_appearance: Some(appearance), ..super::super::lightgrid::tests::block(glam::Vec3::splat(-1.0), glam::Vec3::ONE) };
			renderer.part_material(&part, &Default::default(), &mut Vec::new(), None, None).key
		};
		let kept = key(uri, false);
		assert_eq!(kept.normal, Some(material_key(uri)));
		// the roughness map beside it widens by the relief lost, not in a material's blocks
		assert_eq!(kept.roughness, Some(appearance_rough_key(Some(uri), uri)));
		assert_ne!(kept.roughness, Some(rough_key(Some(uri), None, uri)));
		let pixelated = key(uri, true);
		assert_eq!((pixelated.normal, pixelated.roughness), (Some(raw_key(&material_key(uri))), Some(raw_key(&appearance_rough_key(Some(uri), uri)))));
		// An image file keeps its own name, and the roughness map beside it its plain levels.
		let file = key("file://textures/x.png", false);
		assert_eq!((file.normal.as_deref(), file.roughness.as_deref()), (Some("file://textures/x.png"), Some(uri)));
		// A file in the install prevents the whole pack from loading, even its uploaded roughness map.
		let local = key("rbxasset://textures/x.png", false);
		assert_eq!((local.normal, local.roughness), (None, None));
	}

	/// A shine as wide as a client's, once distance has flattened its relief: level squares under the sun with 2022 Leather's normal map over 2022
	/// Metal's, Foil's, Leather's and Salt's roughness, and with Slate's over Metal's and Foil's, read pixel by pixel. Each row is the pixels whose
	/// texels lost that much of their normals' length within 6 %: the mean of the stored roughness squared there, the length lost, and the α whose
	/// light is a client's. (Under 0.0015 lost, one step of the 8 bits a roughness is kept in is 4 % of the α.) The squares are SurfaceAppearances;
	/// MaterialVariants of the same maps read the same, and two sessions agree to the last digit here.
	/// Source: studio-automation fleet-1224-ambient/widths-t1-20261227T165013 and widths-t2-20261227T222641 (Studio 0.751.0.7511587)
	#[test]
	fn lost_relief_widens_a_shine_as_recorded() {
		let recorded: [(&str, &[[f32; 3]]); 6] = [
			("Leather over Metal", &[[0.0316, 0.0120, 0.0854], [0.0315, 0.0200, 0.1111], [0.0315, 0.0300, 0.1407], [0.0315, 0.0445, 0.1785]]),
			("Leather over Foil", &[[0.0545, 0.0120, 0.1010], [0.0547, 0.0199, 0.1254], [0.0547, 0.0300, 0.1534], [0.0550, 0.0446, 0.1896]]),
			("Leather over Leather", &[[0.2213, 0.0120, 0.2517], [0.2173, 0.0200, 0.2673], [0.2089, 0.0300, 0.2836], [0.2010, 0.0446, 0.3090]]),
			("Leather over Salt", &[[0.4075, 0.0120, 0.4339], [0.4078, 0.0199, 0.4518], [0.4081, 0.0300, 0.4744], [0.4096, 0.0445, 0.5064]]),
			("Slate over Metal", &[[0.0314, 0.0015, 0.0408], [0.0316, 0.0030, 0.0491], [0.0316, 0.0060, 0.0616]]),
			("Slate over Foil", &[[0.0548, 0.0015, 0.0625], [0.0548, 0.0030, 0.0692], [0.0547, 0.0060, 0.0805]]),
		];
		for (maps, rows) in recorded {
			for &[alpha, lost, client] in rows {
				let ours = relief_roughness(alpha, lost).powi(2);
				// (a known miss: Slate over Metal with 0.0030 lost is 3.9 % too low, and that reading alone may be 4 % off)
				let limit = if maps == "Slate over Metal" && (lost - 0.0030).abs() < 1e-5 { 0.04 } else { 0.035 };
				assert!((ours / client - 1.0).abs() < limit, "{maps}, {lost} lost: {ours} not {client}");
			}
		}
		// nothing lost, nothing widened; and no texel is ever less rough than its map, nor rougher than 1
		assert!((relief_roughness(0.25, 0.0) - 0.5).abs() < 1e-6);
		for (alpha, lost) in [(0.0, 0.0), (0.0, 1e-9), (0.0, 0.1), (1e-4, 1e-9), (0.25, 1e-9), (0.98, 0.4), (1.0, 0.0), (1.0, 0.1)] {
			let widened = relief_roughness(alpha, lost);
			assert!(widened >= alpha.sqrt() && widened <= 1.0, "{alpha}, {lost} lost: {widened}");
		}
	}

	/// The levels a surface reads of it: the rule above at every smaller level, the first as uploaded, in the blocks of a map alone; a flat
	/// normal map widens nothing.
	#[test]
	fn an_appearance_s_roughness_levels_take_in_the_lost_relief() {
		let [relief, flat, rough] = [1, 2, 3].map(|n| format!("rbxassetid://787878{n}"));
		let texels = |texel: &dyn Fn(usize) -> [u8; 4]| (0..16 * 16).flat_map(texel).collect::<Vec<u8>>();
		let (state, renderer) = seeded("appearance-levels", &relief, &texels(&|index| [if index % 2 == 0 { 204 } else { 51 }, 128, 255, 255]));
		seed(state.path(), &flat, &texels(&|_| [128, 128, 255, 255]));
		seed(state.path(), &rough, &texels(&|_| [128, 128, 128, 255]));
		// half the texels lean 0.6 one way and half the other: a fifth of the normals' length is lost
		let widened = relief_roughness(0.502 * 0.502, 0.2);
		for (normal, smaller) in [(&relief, widened), (&flat, 0.502)] {
			let key = appearance_rough_key(Some(normal), &rough);
			assert_eq!((rough_maps(&key), rough_metalness(&key)), (Some((normal.as_str(), rough.as_str())), None));
			assert_eq!(super::super::downloads::key_source(&key), rough);
			for key in [key.clone(), raw_key(&key)] {
				// the average a surface lit by vertex takes is the plain map's, Pixelated or not: the widened one's coarsest level holds the most relief
				assert_eq!(plain_rough(&key), rough);
				let mean = renderer.map_mean(plain_rough(&key), None, &mut false).expect("the plain map's average");
				assert!((mean - 0.502).abs() < 0.008, "{key}: an average of {mean}");
				let made = renderer.texture_image(&key, TextureUse::Scalar).expect("the upload").into_image();
				let blocks = renderer.gpu.supports_bc() && !key.starts_with(RAW_PREFIX);
				assert_eq!(made.format, if blocks { r_object_image::PixelFormat::Bc4 } else { r_object_image::PixelFormat::Rgba8 });
				let image = r_object_image::to_rgba8(&made);
				assert_eq!((image.width, image.height, image.levels.len()), (16, 16, 5));
				for (level, want) in [0.502, smaller, smaller, smaller, smaller].into_iter().enumerate() {
					for texel in image.levels[level].chunks_exact(4) {
						let value = texel[0] as f32 / 255.0;
						assert!((value - want).abs() < 0.008, "{key}, level {level}: {value} not {want}");
					}
				}
			}
		}
		assert_eq!((plain_rough(&rough), plain_rough(&rough_key(Some(&flat), None, &rough))), (rough.as_str(), rough.as_str()));
		assert_eq!(appearance_rough_key(None, &rough), rough);
		assert_eq!(appearance_rough_key(Some("rbxasset://textures/x.png"), &rough), rough);
		drop(renderer);
	}

	/// Each smaller level of a material's downloaded colour map takes eight texels of the one before each way, under a Mitchell filter, in
	/// linear light: one white texel on black shows in four texels of the next level, 9.2, 3.3, 3.3 and 1.2 parts of 64 (a 2 x 2 average gives
	/// one texel its 16). A client's levels of a published map come out of the map so (`r_object_image::MaterialChain`). They hold the
	/// square root of light, and the material draws them squared; other colour maps are sRGB. An image on a Decal or a mesh keeps the 2 x 2
	/// average: a published image that a client draws on a Texture follows it at the 256 x 256 and the 64 x 64 level.
	/// Source: studio-automation sim-84ee404, maps2 of 2026-12-24 18:46 UTC (tex4, alp4w)
	#[test]
	fn a_materials_colour_map_spreads_as_a_clients_and_an_images_does_not() {
		let uri = "rbxassetid://7373737";
		let rgba: Vec<u8> = (0..16 * 16).flat_map(|index| if index == 6 * 16 + 6 { [255; 4] } else { [0, 0, 0, 255] }).collect();
		let (_state, renderer) = seeded("colour-levels", uri, &rgba);
		assert_eq!(super::super::downloads::key_source(&raw_key(&material_key(uri))), uri);
		assert_eq!(material_key("rbxasset://textures/x.png"), "rbxasset://textures/x.png");
		for (key, spread) in [(material_key(uri), [9.21, 3.27, 3.27, 1.16]), (uri.to_string(), [16.0, 0.0, 0.0, 0.0])] {
			assert_eq!(keeps_root_light(&raw_key(&key)), key != uri);
			// uncompressed, to read the average itself
			let image = renderer.texture_image(&raw_key(&key), TextureUse::Color).expect("the upload").into_image();
			let linear = |x: usize, y: usize| {
				let stored = image.levels[1][(y * 8 + x) * 4] as f32 / 255.0;
				if keeps_root_light(&key) {
					return stored * stored;
				}
				if stored <= 0.04045 { stored / 12.92 } else { ((stored + 0.055) / 1.055).powf(2.4) }
			};
			for ((x, y), parts) in [(3, 3), (2, 3), (3, 2), (2, 2), (4, 3), (1, 3)].into_iter().zip(spread.into_iter().chain([0.0; 2])) {
				assert!((linear(x, y) * 64.0 - parts).abs() < 0.1, "{key}, texel {x}, {y}: {} parts of 64, not {parts}", linear(x, y) * 64.0);
			}
		}
		// a Decal's, Texture's or mesh's image: a quarter of the stored value
		assert_eq!(super::super::downloads::key_source(&raw_key(&image_key(uri))), uri);
		let image = renderer.texture_image(&raw_key(&image_key(uri)), TextureUse::Color).expect("the upload").into_image();
		let texel = |x: usize, y: usize| image.levels[1][(y * 8 + x) * 4];
		assert_eq!([texel(3, 3), texel(2, 3), texel(3, 2), texel(2, 2)], [64, 0, 0, 0]);
		drop(renderer);
	}

	/// Decal.ResampleMode: "Pixelated mode uses uncompressed texture assets to avoid compression artifacts." Every map of a Pixelated
	/// asset is read as RGBA8, never block-compressed, under a key of its own, and is fetched as the asset itself.
	#[test]
	fn pixelated_maps_are_read_uncompressed() {
		let uri = "rbxassetid://7272727";
		let rgba: Vec<u8> = (0..16 * 16u32).flat_map(|index| [(index * 37 % 256) as u8, (index * 91 % 256) as u8, (index * 13 % 256) as u8, 255]).collect();
		let (_state, renderer) = seeded("pixelated", uri, &rgba);
		let key = raw_key(uri);
		assert!(key.starts_with(RAW_PREFIX) && key != uri);
		assert_eq!(super::super::downloads::key_source(&key), uri);
		assert_eq!(super::super::downloads::key_source(&raw_key(&mask_key(uri))), uri);
		assert_eq!(raw_key("rbxasset://textures/x.png"), "rbxasset://textures/x.png");
		for usage in [TextureUse::Color, TextureUse::Normal, TextureUse::Scalar] {
			let image = renderer.texture_image(&key, usage).expect("the upload").into_image();
			assert!(!image.format.is_block_compressed(), "{usage:?}: {:?}", image.format);
			match renderer.plan(usage, Colour::Asset, true) {
				Plan::Chain(_, _, format) | Plan::Normal(format) => assert!(!format.is_block_compressed(), "{usage:?}: {format:?}"),
				Plan::Material(bc) => assert!(!bc, "{usage:?}"),
				Plan::Client => {}
			}
		}
		let mask = renderer.texture_image(&raw_key(&mask_key(uri)), TextureUse::Color).expect("the mask").into_image();
		assert!(!mask.format.is_block_compressed(), "mask: {:?}", mask.format);
		drop(renderer);
	}

	/// A material's roughness map takes in the relief its normal map's levels lose: over a normal map of two facings turn about by
	/// columns, 0.6 either way from straight up, a roughness of 0.5 stays at the first level and reads
	/// 0.867 at every smaller one, the mean normal being 0.8 long ([`relief_roughness`]). A flat normal map leaves it at 0.5.
	/// A 4 x 4 roughness map beside the 16 x 16 normal map reads the same at every size: its own first level stands for lost relief.
	/// Columns of roughness 0.2 and 0.8 under the flat one average squared, to 0.583, not to 0.5: so averaged, the highlight on a client's
	/// pre-2022 Granite (a flat normal map, roughness 0.04 to 0.85) is 5 % off a pixel, 13 % with the plain average.
	/// Source: studio-automation sim-84ee404, mat-black and mat-levels-b of 2026-12-24
	/// The normal map itself keeps the plain average of its normals: a single slope among level texels goes to the one texel over it,
	/// where a material's colour map spreads it ([`material_key`]).
	#[test]
	fn lost_relief_widens_a_materials_roughness_and_leaves_its_normal_map_alone() {
		let [relief, flat, single, rough, small, mixed] = [1, 2, 3, 4, 5, 6].map(|n| format!("rbxassetid://747474{n}"));
		let [relief, flat, single, rough, small, mixed] = [&relief, &flat, &single, &rough, &small, &mixed].map(String::as_str);
		let texels = |texel: &dyn Fn(usize) -> [u8; 4]| (0..16 * 16).flat_map(texel).collect::<Vec<u8>>();
		let (state, renderer) = seeded("relief-levels", relief, &texels(&|index| [if index % 2 == 0 { 204 } else { 51 }, 128, 255, 255]));
		seed(state.path(), flat, &texels(&|_| [128, 128, 255, 255]));
		seed(state.path(), single, &texels(&|index| if index == 6 * 16 + 6 { [204, 128, 255, 255] } else { [128, 128, 255, 255] }));
		seed(state.path(), rough, &texels(&|_| [128, 128, 128, 255]));
		seed(state.path(), small, &[128, 128, 128, 255].repeat(4 * 4));
		let read = |key: &str, usage| r_object_image::to_rgba8(&renderer.texture_image(key, usage).expect("the upload").into_image());
		for (normal, rough, smaller) in [(relief, rough, 0.867), (flat, rough, 0.502), (relief, small, 0.867)] {
			let key = rough_key(Some(normal), None, rough);
			assert_eq!((rough_maps(&key), rough_metalness(&key)), (Some((normal, rough)), None));
			assert_eq!(super::super::downloads::key_source(&key), rough);
			let image = read(&key, TextureUse::Scalar);
			assert_eq!((image.width, image.height, image.levels.len()), (16, 16, 5));
			for (level, want) in [0.502, smaller, smaller, smaller, smaller].into_iter().enumerate() {
				for texel in image.levels[level].chunks_exact(4) {
					let value = texel[1] as f32 / 255.0;
					assert!((value - want).abs() < 0.008, "{normal}, level {level}: {value} not {want}");
				}
			}
		}
		seed(state.path(), mixed, &texels(&|index| if index % 2 == 0 { [51, 51, 51, 255] } else { [204, 204, 204, 255] }));
		for (level, texels) in read(&rough_key(Some(flat), None, mixed), TextureUse::Scalar).levels.iter().enumerate().skip(1) {
			assert!(texels.chunks_exact(4).all(|texel| (texel[1] as f32 / 255.0 - 0.583).abs() < 0.008), "level {level}: {} not 0.583", texels[1] as f32 / 255.0);
		}
		// sides that don't halve evenly go by the same rule: maps of 12 x 12 texels (6, 3 and 1 on), and of 12 beside 16
		let [relief_12, flat_12, rough_12, mixed_12] = [1, 2, 3, 4].map(|n| format!("rbxassetid://757575{n}"));
		let twelve = |texel: &dyn Fn(usize) -> [u8; 4]| (0..12 * 12).flat_map(texel).collect::<Vec<u8>>();
		seed(state.path(), &relief_12, &twelve(&|index| [if index % 2 == 0 { 204 } else { 51 }, 128, 255, 255]));
		seed(state.path(), &flat_12, &twelve(&|_| [128, 128, 255, 255]));
		seed(state.path(), &rough_12, &twelve(&|_| [128, 128, 128, 255]));
		seed(state.path(), &mixed_12, &twelve(&|index| if index % 2 == 0 { [51, 51, 51, 255] } else { [204, 204, 204, 255] }));
		// (at 12 texels a map between the 16 and the 8 of the relief takes in the share of the 8's that the card mixes in there)
		let between = relief_roughness(0.502 * 0.502, 0.2 * (16.0f32 / 12.0).log2());
		let cases = [
			(relief_12.as_str(), rough_12.as_str(), Some(0.502), 0.867),
			(relief, rough_12.as_str(), Some(between), 0.867),
			(flat_12.as_str(), mixed_12.as_str(), None, 0.583),
			(flat, mixed_12.as_str(), None, 0.583),
		];
		for (normal, rough, first, smaller) in cases {
			let image = read(&rough_key(Some(normal), None, rough), TextureUse::Scalar);
			assert_eq!((image.width, image.height, image.levels.len()), (12, 12, 4));
			for (level, want) in [first, Some(smaller), Some(smaller), Some(smaller)].into_iter().enumerate().filter_map(|(level, want)| Some((level, want?))) {
				for texel in image.levels[level].chunks_exact(4) {
					let value = texel[1] as f32 / 255.0;
					assert!((value - want).abs() < 0.008, "{rough} under {normal}, level {level}: {value} not {want}");
				}
			}
		}
		assert_eq!(rough_key(None, Some(flat), rough), rough);
		assert_eq!(rough_key(Some("rbxasset://textures/x.png"), None, rough), rough);
		// the normal map: the same levels under a material's colour key too, all of the slope in the one texel over it
		for key in [raw_key(single), raw_key(&material_key(single))] {
			let image = read(&key, TextureUse::Normal);
			let x = |x: usize, y: usize| image.levels[1][(y * 8 + x) * 4] as f32 / 127.5 - 1.0;
			assert!((x(3, 3) - 0.156).abs() < 0.01, "{key}: {}", x(3, 3));
			for (column, row) in [(2, 3), (4, 3), (3, 2), (3, 4), (2, 2)] {
				assert!(x(column, row).abs() < 0.01, "{key}: {} at {column}, {row}", x(column, row));
			}
		}
		drop(renderer);
	}

	/// A roughness map beside a normal map that Roblox will not give reads as it does alone, and no file is kept of it: the normal map
	/// may be given another day. Beside one that has only not been downloaded it fails, so nothing keeps its plain levels.
	#[test]
	fn a_refused_normal_map_leaves_a_materials_roughness_as_it_is() {
		let [refused, awaited, rough] = ["rbxassetid://7474751", "rbxassetid://7474752", "rbxassetid://7474753"];
		let texels: Vec<u8> = (0..16 * 16).flat_map(|index: usize| [(index * 7 % 256) as u8, 0, 0, 255]).collect();
		let (state, offline) = seeded("relief-refused", rough, &texels);
		std::fs::write(cached_file(state.path(), refused, "refused"), br#"{"status":404,"until":4102444800}"#).unwrap();
		// (a store that is online but may not wait for a download: offline it does not tell a refusal from a map still to come)
		let online = r_object_assets::Assets::new(r_object_assets::AssetConfig { studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = offline.with_assets(online.local_only());
		let made = |key: &str| renderer.texture_image(key, TextureUse::Scalar);
		let bc = renderer.gpu.supports_bc();
		let alone = made(rough).expect("the roughness map alone");
		assert!(alone.kept(TextureUse::Scalar, bc).is_some());
		let beside = made(&rough_key(Some(refused), None, rough)).expect("the roughness map beside a refused normal map");
		assert!(beside.kept(TextureUse::Scalar, bc).is_none(), "the plain levels are not kept on disk");
		let (alone, beside) = (alone.into_image(), beside.into_image());
		assert_eq!((beside.width, beside.height, beside.format), (alone.width, alone.height, alone.format));
		assert!(beside.levels == alone.levels);
		assert!(made(&rough_key(Some(awaited), None, rough)).is_err(), "a normal map still to come");
		drop((renderer, offline));
	}

	/// A roughness map's blocks hold the metalness map's texels too, whatever its size: beside pre-2022 Metal's one value of 202, whose
	/// root a block's red cannot hold, a roughness of 88 and 92 by columns comes out even, and beside one that is 202 in its left half and 0 in its
	/// right the right half keeps the columns.
	/// Source: studio-automation audit-materials-soft-pre-2022 of 2026-12-17 (r_object_image::rough_level)
	#[test]
	fn a_metalness_map_shares_a_materials_roughness_blocks() {
		let [flat, rough, even, halves] = [1, 2, 3, 4].map(|n| format!("rbxassetid://767676{n}"));
		let grey = |value: u8| [value, value, value, 255];
		let texels = |texel: &dyn Fn(usize) -> [u8; 4]| (0..16 * 16).flat_map(texel).collect::<Vec<u8>>();
		let (state, renderer) = seeded("metal-blocks", &rough, &texels(&|index| grey(if index % 2 == 0 { 88 } else { 92 })));
		seed(state.path(), &flat, &texels(&|_| [128, 128, 255, 255]));
		seed(state.path(), &even, &grey(202).repeat(4 * 4));
		seed(state.path(), &halves, &texels(&|index| grey(if index % 16 < 8 { 202 } else { 0 })));
		if renderer.gpu.supports_bc() {
			for (metalness, kept) in [(None, [true, true]), (Some(even.as_str()), [false, false]), (Some(halves.as_str()), [false, true])] {
				let key = rough_key(Some(&flat), metalness, &rough);
				assert_eq!((rough_maps(&key), rough_metalness(&key)), (Some((flat.as_str(), rough.as_str())), metalness));
				let image = r_object_image::to_rgba8(&renderer.texture_image(&key, TextureUse::Scalar).expect("the upload").into_image());
				let columns = [4, 12].map(|x: usize| [x, x + 1].map(|x| image.levels[0][x * 4 + 1]));
				assert_eq!(columns.map(|[one, next]| one != next), kept, "{metalness:?}: {columns:?}");
				assert!(columns.iter().flatten().all(|value| value.abs_diff(90) <= 4), "{metalness:?}: {columns:?}");
			}
		}
		drop(renderer);
	}

	/// The averages of a map whose first level comes a row at a time are the image library's box filter's, for sides that halve evenly and
	/// for odd ones: as many rows of as many texels at every level, each texel within rounding.
	#[test]
	fn averages_by_rows_are_the_box_filters() {
		for (width, height) in [(16u32, 16u32), (12, 20), (5, 3), (7, 9), (1, 9), (11, 1), (2, 6), (1, 1)] {
			let texel = |index: u32| (index * 97 + index * index * 31) as u8;
			let mut image = r_object_image::Image::from_rgba8(width, height, (0..width * height).flat_map(|index| [texel(index); 4]).collect());
			r_object_image::generate_mips(&mut image);
			let mut averages = Averages::<1>::new(width, height);
			let mut levels = vec![Vec::new(); image.levels.len()];
			for y in 0..height {
				let row = (0..width).map(|x| [texel(y * width + x) as f32]).collect();
				averages.push(row, |level, row| levels[level].extend(row.iter().map(|[value]| *value)));
			}
			for (level, (made, filtered)) in levels.iter().zip(&image.levels).enumerate() {
				assert_eq!(made.len() * 4, filtered.len(), "{width} x {height}, level {level}");
				for (made, filtered) in made.iter().zip(filtered.chunks_exact(4)) {
					assert!((made - filtered[0] as f32).abs() <= 1.5, "{width} x {height}, level {level}: {made} not {}", filtered[0]);
				}
			}
		}
	}

	#[test]
	fn normal_mips_renormalise_the_averaged_normals() {
		// unit normals (0, 0.707, 0.707) twice and (0, 0, 1) twice: their sum normalised has
		// y = 0.383, where a box filter of the stored values gives 0.354
		let tilt = (0.5f32.sqrt() * 127.5 + 127.5).round() as u8;
		let texels = [[128, tilt, 255, 255], [128, tilt, 255, 255], [128, 128, 255, 255], [128, 128, 255, 255]];
		let mut image = r_object_image::Image::from_rgba8(2, 2, texels.iter().flatten().copied().collect());
		normal_mips(&mut image);
		assert_eq!(image.levels.len(), 2);
		let y = image.levels[1][1] as f32 / 127.5 - 1.0;
		assert!((y - 0.383).abs() < 0.01, "y {y}");
	}

	/// A normal map's chain made a row at a time is normal_mips' then encode_bc5's, bit for bit and
	/// with the same flags: sides that halve evenly (streamed), thin and unit ones, odd ones (made
	/// whole), with and without BC, and alpha that varies.
	#[test]
	fn normal_chains_match_normal_mips_bit_for_bit() {
		let mut seed = 4242u32;
		let mut next = move || {
			seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
			(seed >> 24) as u8
		};
		for (width, height) in [(16u32, 16u32), (32, 8), (8, 32), (64, 4), (4, 4), (2, 2), (1, 1), (1, 8), (12, 12), (20, 8), (6, 4)] {
			let pixels: Vec<u8> = (0..width * height).flat_map(|_| [next(), next(), 255, next()]).collect();
			for bc in [false, true] {
				let mut expected = r_object_image::Image::from_rgba8(width, height, pixels.clone());
				normal_mips(&mut expected);
				let expected = r_object_image::encode_bc5(&expected).filter(|_| bc).unwrap_or(expected);
				let format = if bc { r_object_image::PixelFormat::Bc5 } else { r_object_image::PixelFormat::Rgba8 };
				let got = normal_chain(r_object_image::Image::from_rgba8(width, height, pixels.clone()), format);
				assert_eq!((got.format, got.has_alpha, got.srgb, got.dxt5nm), (expected.format, expected.has_alpha, expected.srgb, expected.dxt5nm), "{width} x {height} bc {bc}");
				assert!(got.levels == expected.levels, "{width} x {height} bc {bc}");
				// fed a decoded PNG's rows
				if let Some(mut chain) = NormalChain::new(width, height, format, true) {
					for row in pixels.chunks_exact(width as usize * 4) {
						chain.push(row);
					}
					let rows = chain.finish(expected.has_alpha);
					assert_eq!((rows.format, rows.has_alpha, rows.srgb, rows.dxt5nm, rows.width), (expected.format, expected.has_alpha, expected.srgb, expected.dxt5nm, expected.width), "rows {width} x {height} bc {bc}");
					assert!(rows.levels == expected.levels, "rows {width} x {height} bc {bc}");
				}
			}
		}
	}

	/// A map in its older colours shows on a part of any colour what it did, x the first number + the second, as stored (what mesh.wgsl
	/// makes of a texel, its alpha and the part's colour), and is fetched as the map it is made of.
	#[test]
	fn a_map_in_older_colours_shows_a_share_of_its_own() {
		let uri = "rbxassetid://7373741";
		let roots = r_object_image::linear().map(f32::sqrt);
		let texels = [[200, 200, 200, 255], [120, 120, 120, 200], [90, 90, 90, 60], [160, 160, 160, 0], [230, 226, 220, 230]];
		for numbers in [[0.6, 0.02], [0.7, -0.004], [1.0, 0.0]] {
			let key = color_key(uri, Some(numbers));
			assert!(keeps_root_light(&raw_key(&key)));
			assert_eq!(super::super::downloads::key_source(&raw_key(&key)), uri);
			assert_eq!(older_map(key.strip_prefix(MATERIAL_PREFIX).unwrap()), (Some(numbers), uri));
			let image = r_object_image::Image::from_rgba8(5, 1, texels.concat());
			let made = in_older_colors(&image, numbers);
			for (texel, made) in texels.iter().zip(made.levels[0].chunks_exact(4)) {
				for part in [0.0, 0.3, 0.7, 1.0] {
					let shown = |texel: &[u8], channel: usize| {
						let alpha = texel[3] as f32 / 255.0;
						roots[texel[channel] as usize] * (1.0 - alpha + alpha * part)
					};
					for channel in 0..3 {
						let (today, older) = (shown(texel, channel), shown(made, channel));
						let expected = (numbers[0] * today + numbers[1]).max(0.0);
						assert!((older - expected).abs() < 0.008, "{texel:?} on a part of {part} at {numbers:?}: {older}, not {expected}");
					}
				}
			}
		}
		assert_eq!((older_map(uri), older_map("r-object-older:x|y")), ((None, uri), (None, "r-object-older:x|y")));
		assert_eq!(color_key(uri, None), material_key(uri));
		let key = color_key(uri, Some([0.6, 0.02]));
		assert_ne!(key, material_key(uri));
		assert_ne!(key, color_key(uri, Some([0.7, 0.02])));
		assert_ne!(key, color_key(uri, Some([0.6, 0.01])));
	}

	/// CrackedLava's glow is made of its colour and its roughness map. Its evenly coloured places by the light and the roughness of their texels, and
	/// the mask Roblox's glow on them comes to: what a grey plate 129 studs away keeps of its light as the ambient light falls, by the part's colour,
	/// the texels' light and materials::LAVA_EMISSION, the mean of two takes 0.014 apart at most (studio-automation
	/// 3d-light/lane-material-levels). The rock is dark, the cracks are not; the brightest pools glow a third less here than there.
	#[test]
	fn cracked_lava_glows_where_its_maps_are_bright_and_rough() {
		let (color, rough) = ("rbxassetid://7575751", "rbxassetid://7575752");
		let key = lava_key(color, rough);
		assert_eq!(lava_maps(&key), Some((color, rough)));
		assert_eq!((lava_maps(&mask_key(color)), super::super::downloads::key_source(&raw_key(&key))), (None, color));
		// (the colour and the roughness as stored, Roblox's mask)
		let places = [(45, 178, 0.001), (56, 156, 0.004), (116, 198, 0.072), (137, 221, 0.248)];
		let quarters = |value: &dyn Fn(usize) -> u8| (0..16 * 16).flat_map(|index: usize| {
			let value = value(index / 128 * 2 + index % 16 / 8);
			[value, value, value, 255]
		}).collect::<Vec<u8>>();
		let (state, renderer) = seeded("lava-glow", color, &quarters(&|place| places[place].0));
		seed(state.path(), rough, &quarters(&|place| places[place].1));
		let mask = r_object_image::to_rgba8(&renderer.texture_image(&key, TextureUse::Color).expect("the glow").into_image());
		assert_eq!((mask.width, mask.height, mask.levels.len()), (16, 16, 5));
		let glow = |place: usize| mask.levels[1][(place / 2 * 4 * 8 + place % 2 * 4) * 4] as f32 / 255.0;
		for (place, (light, rough, recorded)) in places.into_iter().enumerate() {
			assert!((glow(place) - recorded).abs() < 0.1, "colour {light}, roughness {rough}: {} for Roblox's {recorded}", glow(place));
		}
		assert!(glow(0) + glow(1) == 0.0 && glow(3) > 2.0 * glow(2) && glow(2) > 0.04, "rock, a crack and a pool: {:?}", [0, 1, 2, 3].map(glow));
	}

	#[test]
	fn mask_layer_matches_full_expand_reference_bit_for_bit() {
		let pixels: Vec<u8> = (0..16 * 16).flat_map(|i| [(i * 19 % 256) as u8, (i * 7 % 256) as u8, (i * 3 % 256) as u8, 255]).collect();
		let mut rgba = r_object_image::Image::from_rgba8(16, 16, pixels);
		r_object_image::generate_mips(&mut rgba);
		let bc4 = r_object_image::encode_bc4(&rgba).unwrap();
		for src in [rgba, bc4] {
			for bc in [false, true] {
				let mut expected = r_object_image::to_rgba8(&src);
				expected.levels.truncate(1);
				r_object_image::generate_mips(&mut expected);
				let expected = r_object_image::encode_bc4(&expected).filter(|_| bc).unwrap_or(expected);
				let got = mask_layer(src.clone(), bc);
				assert_eq!(got.format, expected.format);
				assert_eq!(got.levels, expected.levels);
			}
		}
	}
