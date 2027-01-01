	use super::*;
	use std::collections::{BTreeSet, HashMap};
	use crate::render::camera::Camera;
	use crate::scene::Scene;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use glam::{Affine3A, Vec3};
	use r_object_image::PixelFormat;
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{ContentId, Enum, Vector3};

	/// Views in which a picture a stud wide stands this large on these parts, by index.
	fn parts(parts: impl IntoIterator<Item = (usize, f32)>) -> Seen {
		let sight = |(index, pixels)| (index, Sight { pixels, size: Vec3::ONE, spans: Some(1.0) });
		Seen { parts: parts.into_iter().map(sight).collect(), ..Default::default() }
	}

	/// A view that shows all of `scene`'s effects, from as near as can be.
	fn effects(scene: &Scene) -> Seen {
		Seen { effects: scene.particles.iter().map(|emitter| (emitter.path.clone(), f32::INFINITY)).collect(), ..Default::default() }
	}

	#[test]
	fn same_named_ribbons_only_promote_the_images_they_show() {
		use crate::scene::trails::TrailPoint;

		let dir = std::env::temp_dir().join(format!("r-object-memory-ribbons-{}", std::process::id()));
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir) });
		let options = crate::cost::CostOptions::default();
		let eye = Vec3::Z * 10.0;
		let camera = Camera::perspective(eye, Affine3A::from_translation(eye), 70.0, 0.1);
		for classes in [["Beam", "Beam"], ["Trail", "Trail"], ["Beam", "Trail"]] {
			let mut model = ModelBuilder::new("Mem");
			let host = model.part(&PartSpec::default());
			let a = model.child(host, InstanceBuilder::new("Attachment"));
			let b = model.child(host, InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::X))));
			for (class, uri) in classes.into_iter().zip(["rbxassetid://1", "rbxassetid://2"]) {
				model.child(host, InstanceBuilder::new(class).with_name("Ribbon").with_property("Attachment0", a).with_property("Attachment1", b).with_property("Texture", ContentId::from(uri)));
			}
			let document = model.into_document();
			let mut scene = crate::scene::extract::extract(&document);
			for trail in &mut scene.trails {
				for i in 0..2 {
					let at = Vec3::X * i as f32;
					trail.points.push(TrailPoint { time: i as f32 / 60.0, position0: at, position1: at + Vec3::Y, starts_strip: i == 0 });
				}
			}
			let analysis = crate::cost::Analysis::new(&scene, &document, &assets, &options);
			let ids: Vec<_> = analysis.items.iter().enumerate().filter(|(_, item)| item.path.ends_with(".Ribbon")).map(|(i, _)| i as u32).collect();
			assert_eq!(ids.len(), 2);
			assert_eq!(analysis.items[ids[0] as usize].path, analysis.items[ids[1] as usize].path);
			let mut view = analysis.view("test", &camera, 16.0 / 9.0, &options);
			let collect = |view: &crate::cost::ViewCost| {
				let mut memory = MemoryCollector::default();
				memory.add_seen(0.0, &scene, &seen(&scene, &analysis, [(&camera, (1280, 720), view)]));
				let images = ["rbxassetid://1", "rbxassetid://2"].map(crate::cost::meshes::canonical);
				memory.sets.into_iter().filter(|(set, _)| set.maps[0].as_ref().is_some_and(|key| images.contains(key))).collect::<Vec<_>>()
			};
			view.drawn = vec![(ids[0], 0, 2)];
			view.hidden.clear();
			let first = collect(&view);
			assert_eq!(first.len(), 1);
			assert!(first[0].1 > 0.0);
			view.hidden.push(ids[1]);
			let mixed = collect(&view);
			assert_eq!(mixed.len(), 2);
			for (set, pixels) in mixed {
				assert_eq!(pixels > 0.0, set.maps[0] == first[0].0.maps[0]);
			}
			view.drawn = vec![(ids[1], 0, 2)];
			view.hidden.clear();
			let second = collect(&view);
			assert_eq!(second.len(), 1);
			assert_ne!(first[0].0.maps[0], second[0].0.maps[0]);
		}
	}

	/// The bytes a client has of one image of 1,024 x 1,024 on a part, seen as `seen` says.
	fn image_bytes(scene: &Scene, has_alpha: bool, seen: &Seen) -> u64 {
		let mut memory = MemoryCollector::default();
		memory.add_seen(0.0, scene, seen);
		let key = memory.sets[0].0.maps[0].clone().unwrap();
		let info = TextureInfo { source: TextureSource::Upload, width: 1024, height: 1024, layers: 1, depth: 1, format: PixelFormat::Rgba8, has_alpha, file_bytes: 0 };
		client_textures(&memory.sets, 1_398_128, &TextureInfos::from([(key, Some(info))])).seen_bytes
	}

	/// A part of 4 x 1 x 2 studs with one image as a Decal on it, or tiled.
	fn pictured(class: &str) -> Scene {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { name: "Host".into(), ..Default::default() });
		model.child(host, InstanceBuilder::new(class).with_property("Texture", ContentId::from("rbxassetid://1")));
		crate::scene::extract::extract(&model.into_document())
	}

	fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: bool) -> u64 {
		let file = std::fs::File::create(path).unwrap();
		let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
		encoder.set_color(if rgba { png::ColorType::Rgba } else { png::ColorType::Rgb });
		encoder.set_depth(png::BitDepth::Eight);
		let mut writer = encoder.write_header().unwrap();
		let pixel: &[u8] = if rgba { &[180, 90, 220, 128] } else { &[180, 90, 220] };
		let mut data = Vec::with_capacity(width as usize * height as usize * pixel.len());
		for _ in 0..(width * height) {
			data.extend_from_slice(pixel);
		}
		writer.write_image_data(&data).unwrap();
		drop(writer);
		std::fs::metadata(path).unwrap().len()
	}

	/// A PNG with alpha is measured by its rows as it is by its whole image, and one that ends early is no image either way.
	#[test]
	fn a_png_is_measured_by_its_rows() {
		let path = std::env::temp_dir().join(format!("r-object-png-size-{}.png", std::process::id()));
		write_png(&path, 96, 40, true);
		let bytes = std::fs::read(&path).unwrap();
		std::fs::remove_file(&path).unwrap();
		let origin = r_object_image::Origin::File;
		let whole = origin.decode(&bytes).unwrap();
		assert_eq!(super::png_size(origin, &bytes), Some((whole.width, whole.height, whole.has_alpha)));
		let short = &bytes[..bytes.len() / 2];
		assert!(super::png_size(origin, short).is_none() && origin.decode(short).is_err());
	}

	fn write_dds_dxt1(path: &std::path::Path, width: u32, height: u32) -> u64 {
		let mut header = vec![0u8; 128];
		header[0..4].copy_from_slice(b"DDS ");
		let put = |buf: &mut [u8], off: usize, v: u32| buf[4 + off..8 + off].copy_from_slice(&v.to_le_bytes());
		put(&mut header, 0, 124);
		put(&mut header, 4, 0x000A_1007);
		put(&mut header, 8, height);
		put(&mut header, 12, width);
		let blocks = width.div_ceil(4) * height.div_ceil(4);
		put(&mut header, 16, blocks * 8);
		put(&mut header, 24, 1);
		put(&mut header, 72, 32);
		put(&mut header, 76, 0x4);
		header[4 + 80..4 + 84].copy_from_slice(b"DXT1");
		put(&mut header, 104, 0x1000);
		header.extend(std::iter::repeat_n(0u8, (blocks * 8) as usize));
		std::fs::write(path, &header).unwrap();
		header.len() as u64
	}

	#[test]
	fn deduplicates_meshes_and_textures_and_matches_closed_form_bytes() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();

		let mesh_path = dir.join("quad4.mesh");
		let mesh_text = concat!(
			"version 1.01\n4\n",
			"[-1,0,-1][0,1,0][0,0,0][1,0,-1][0,1,0][1,0,0][1,0,1][0,1,0][0,1,0]",
			"[-1,0,-1][0,1,0][0,0,0][1,0,1][0,1,0][1,0,0][-1,0,1][0,1,0][0,1,0]",
			"[-1,1,-1][0,1,0][0,0,0][1,1,-1][0,1,0][1,0,0][1,1,1][0,1,0][0,1,0]",
			"[-1,1,-1][0,1,0][0,0,0][1,1,1][0,1,0][1,0,0][-1,1,1][0,1,0][0,1,0]\n"
		);
		std::fs::write(&mesh_path, mesh_text).unwrap();
		let mesh_file_bytes = mesh_text.len() as u64;

		let tex_rgb = dir.join("rgb64.png");
		let tex_rgba = dir.join("rgba128x64.png");
		let tex_dds = dir.join("dxt32.dds");
		let rgb_bytes = write_png(&tex_rgb, 64, 64, false);
		let rgba_bytes = write_png(&tex_rgba, 128, 64, true);
		let dds_bytes = write_dds_dxt1(&tex_dds, 32, 32);

		let uri = |p: &std::path::Path| format!("file://{}", p.to_string_lossy().replace('\\', "/"));
		let mut model = ModelBuilder::new("Mem");
		let mp1 = model.child(
			model.model,
			InstanceBuilder::new("MeshPart")
				.with_name("A")
				.with_property("Size", Vector3::new(2.0, 2.0, 2.0))
				.with_property("InitialSize", Vector3::new(2.0, 1.0, 2.0))
				.with_property("MeshId", ContentId::from(uri(&mesh_path)))
				.with_property("TextureID", ContentId::from(uri(&tex_rgb)))
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::IDENTITY)),
		);
		let mp2 = model.child(
			model.model,
			InstanceBuilder::new("MeshPart")
				.with_name("B")
				.with_property("Size", Vector3::new(2.0, 2.0, 2.0))
				.with_property("InitialSize", Vector3::new(2.0, 1.0, 2.0))
				.with_property("MeshId", ContentId::from(uri(&mesh_path)))
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::X * 4.0))),
		);
		model.child(mp2, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(uri(&tex_rgb))).with_property("Face", Enum::from_u32(1)));
		model.child(mp1, InstanceBuilder::new("Texture").with_property("Texture", ContentId::from(uri(&tex_dds))).with_property("Face", Enum::from_u32(5)));
		let host = model.part(&PartSpec { name: "Host".into(), transparency: 1.0, ..Default::default() });
		model.child(host, InstanceBuilder::new("ParticleEmitter").with_property("Texture", ContentId::from(uri(&tex_rgba))).with_property("Rate", 10.0f32));

		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let meshes = Meshes::load(&scene.parts, &assets);
		let report = measure(&scene, &meshes, &assets);

		assert_eq!(report.basis.texture_mobile_astc_bytes.basis, "unrecorded");
		assert!(report.basis.texture_mobile_astc_bytes.settle_with.is_some());

		assert_eq!(report.meshes.unique, 1);
		assert_eq!(report.meshes.instances, 2);
		assert_eq!(report.meshes.file_bytes, mesh_file_bytes);
		// (12 vertices and 12 indices)
		assert_eq!((report.meshes.gpu_bytes, report.meshes.spare_bytes), (2_464, 528));

		assert_eq!(report.textures.unique, 3);
		assert_eq!(report.textures.references, 4);
		assert_eq!(report.textures.file_bytes, rgb_bytes + rgba_bytes + dds_bytes);
		assert_eq!(report.textures.rgba8_base_bytes, 64 * 64 * 4 + 128 * 64 * 4 + 32 * 32 * 4);
		assert_eq!(report.textures.rgba8_mip_bytes, 21_844 + 43_692 + 5_460);
		assert_eq!(report.textures.desktop_bc_mip_bytes, 2_744 + 10_960 + 696);
		assert_eq!(report.textures.mobile_etc2_mip_bytes, 2_744 + 10_960 + 696);
		assert_eq!(report.total_gpu_bytes.rgba8, 2_464 + 528 + 21_844 + 43_692 + 5_460);
		assert_eq!(report.total_gpu_bytes.desktop_bc, 2_464 + 528 + 2_744 + 10_960 + 696);
		assert_eq!(report.total_gpu_bytes.mobile_etc2, 2_464 + 528 + 2_744 + 10_960 + 696);
		assert!(report.textures.top.iter().all(|e| e.desktop_bc_format != "bc7"));
		assert!(report.textures.top.iter().any(|e| e.has_alpha && e.desktop_bc_format == "bc3"));

		let json = serde_json::to_value(&report).unwrap();
		assert_eq!(json["kind"], "upper-bound-estimate");
		assert_eq!(json["textures"]["mobileEtc2MipBytes"], 2_744 + 10_960 + 696);
		assert_eq!(json["totalGpuBytes"]["mobileEtc2"], 2_464 + 528 + 2_744 + 10_960 + 696);
		assert!(json["textures"].get("mobileAstc4x4MipBytes").is_none());
		assert!(json["textures"].get("mobileAstc6x6MipBytes").is_none());
		assert!(json["totalGpuBytes"].get("mobileAstc4x4").is_none());
		assert!(json["totalGpuBytes"].get("mobileAstc6x6").is_none());

		assert!(!report.partial);
		assert_eq!(report.missing.assets, 0);
		assert_eq!(report.missing.uncounted_bytes, None);
		assert_eq!(report.meshes.loaded, 1);
		assert_eq!(report.textures.loaded, 3);
		assert_eq!(report.textures.sources.local.count, 3);
		assert_eq!(report.textures.sources.local.desktop_bc_mip_bytes, report.textures.desktop_bc_mip_bytes);
		assert!(!report.textures.file_bytes_partial);
		let phone_line = summary_line(&report, true);
		let desktop_line = summary_line(&report, false);
		assert!(phone_line.contains("upper-bound estimate") && !phone_line.contains("PARTIAL") && phone_line.contains("0 missing") && phone_line.contains("ETC2") && phone_line.contains("no ASTC") && !phone_line.contains("ASTC4x4"));
		assert!(desktop_line.contains("upper-bound estimate") && !desktop_line.contains("PARTIAL") && desktop_line.contains("0 missing") && desktop_line.contains("BC1/BC3") && !desktop_line.contains("ASTC") && !desktop_line.to_ascii_lowercase().contains("phone"));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn a_particles_detail_and_warp_textures_count_beside_its_texture() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-layers-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let (texture, detail, warp) = (dir.join("texture.png"), dir.join("detail.png"), dir.join("warp.png"));
		let bytes = write_png(&texture, 64, 64, true) + write_png(&detail, 32, 32, true) + write_png(&warp, 16, 16, false);

		let uri = |p: &std::path::Path| format!("file://{}", p.to_string_lossy().replace('\\', "/"));
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { name: "Host".into(), transparency: 1.0, ..Default::default() });
		model.child(
			host,
			InstanceBuilder::new("ParticleEmitter")
				.with_property("Texture", ContentId::from(uri(&texture)))
				.with_property("DetailEnabled", true)
				.with_property("DetailContent", ContentId::from(uri(&detail)))
				.with_property("WarpEnabled", true)
				.with_property("WarpContent", ContentId::from(uri(&warp))),
		);
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		scene.particles[0].enabled = false;
		let report = measure_seen(&scene, &Meshes::load(&scene.parts, &assets), &assets, &effects(&scene));

		assert!(report.client.is_none(), "no texture needed by the idle emitter");
		assert_eq!(report.textures.unique, 3, "the texture, its detail and its warp: {:?}", report.textures.top);
		assert_eq!(report.textures.file_bytes, bytes);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn missing_assets_and_upload_provenance_are_reported_explicitly() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-missing-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let cache_dir = dir.join("cache");
		std::fs::create_dir_all(&cache_dir).unwrap();

		// Asset 1001: a cached upload
		let upload_png = dir.join("u1001.png");
		write_png(&upload_png, 32, 32, false);
		std::fs::write(crate::render::fixture_state::cached_file(&cache_dir, "rbxassetid://1001", "bin"), std::fs::read(&upload_png).unwrap()).unwrap();

		let mut model = ModelBuilder::new("Partial");
		// Missing mesh + missing texture 9999
		model.child(
			model.model,
			InstanceBuilder::new("MeshPart")
				.with_name("Broken")
				.with_property("Size", Vector3::new(2.0, 2.0, 2.0))
				.with_property("InitialSize", Vector3::new(2.0, 2.0, 2.0))
				.with_property("MeshId", ContentId::from("rbxassetid://8888"))
				.with_property("TextureID", ContentId::from("rbxassetid://9999"))
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::IDENTITY)),
		);
		let p = model.part(&PartSpec { name: "Holder".into(), ..Default::default() });
		model.child(p, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from("rbxassetid://1001")).with_property("Face", Enum::from_u32(1)));

		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&cache_dir) });
		let meshes = Meshes::load(&scene.parts, &assets);
		let report = measure(&scene, &meshes, &assets);

		assert!(report.partial);
		assert!(report.total_gpu_bytes.partial);
		assert_eq!(report.total_gpu_bytes.uncounted_assets, 2);
		assert_eq!(report.meshes.missing, 1);
		assert_eq!(report.meshes.loaded, 0);
		assert_eq!(report.meshes.missing_instances, 1);
		assert_eq!(report.missing.mesh_ids, vec!["rbxassetid://8888"]);
		assert_eq!(report.textures.unique, 2);
		assert_eq!(report.textures.loaded, 1);
		assert_eq!(report.textures.missing, 1);
		assert_eq!(report.textures.missing_references, 1);
		assert!(report.textures.file_bytes_partial);
		assert_eq!(report.missing.texture_ids, vec!["rbxassetid://9999"]);
		assert!(report.missing.uncounted_bytes.as_deref().is_some_and(|s| s.contains("1 missing meshes") && s.contains("1 missing textures")));
		assert_eq!(report.textures.sources.upload.count, 1);
		let line = summary_line(&report, false);
		assert!(line.contains("PARTIAL upper-bound estimate"), "{line}");
		assert!(line.contains("1 missing — bytes uncounted"), "{line}");
		assert!(line.contains("1 uploads"), "{line}");
		assert!(line.contains("PARTIAL total est GPU upper bound"), "{line}");
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn normal_map_upload_is_priced_as_bc3_not_bc1() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-normal-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();

		let color_png = dir.join("color64.png");
		let normal_png = dir.join("normal64.png");
		write_png(&color_png, 64, 64, false);
		write_png(&normal_png, 64, 64, false);
		let uri = |p: &std::path::Path| format!("file://{}", p.to_string_lossy().replace('\\', "/"));

		let mut model = ModelBuilder::new("Norm");
		let part = model.part(&PartSpec { name: "Block".into(), ..Default::default() });
		model.child(
			part,
			InstanceBuilder::new("SurfaceAppearance")
				.with_property("ColorMap", ContentId::from(uri(&color_png)))
				.with_property("NormalMap", ContentId::from(uri(&normal_png))),
		);
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let meshes = Meshes::load(&scene.parts, &assets);
		let report = measure(&scene, &meshes, &assets);

		assert_eq!(report.textures.unique, 2);
		assert_eq!(report.textures.missing, 0);
		let color = report.textures.top.iter().find(|e| e.id.contains("color64.png")).expect("color entry");
		let normal = report.textures.top.iter().find(|e| e.id.contains("normal64.png")).expect("normal entry");
		assert_eq!(color.desktop_bc_format, "bc1");
		assert_eq!(color.desktop_bc_mip_bytes, 2_744);
		assert_eq!(normal.desktop_bc_format, "bc3");
		assert_eq!(normal.desktop_bc_mip_bytes, 5_488);
		assert_eq!(report.textures.desktop_bc_mip_bytes, 2_744 + 5_488);
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// Decal.ResampleMode: "Pixelated mode uses uncompressed texture assets to avoid compression artifacts. At the same resolution, these
	/// textures can use more memory than compressed textures in the default mode." A Pixelated decal's image and its PBR maps are priced
	/// as RGBA8; the same image on a Default decal as BC1.
	#[test]
	fn pixelated_decal_maps_are_priced_uncompressed() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-pixelated-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let uri = |name: &str| {
			let path = dir.join(name);
			write_png(&path, 64, 64, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		};
		let (sharp, smooth, roughness) = (uri("sharp.png"), uri("smooth.png"), uri("roughness.png"));
		let mut model = ModelBuilder::new("Pixels");
		let part = model.part(&PartSpec { name: "Block".into(), ..Default::default() });
		model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(sharp.as_str())).with_property("RoughnessMap", ContentId::from(roughness.as_str())).with_property("ResampleMode", Enum::from_u32(1)));
		model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(smooth.as_str())).with_property("Face", Enum::from_u32(1)));
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let report = measure(&scene, &Meshes::load(&scene.parts, &assets), &assets);
		let entry = |name: &str| report.textures.top.iter().find(|e| e.id.contains(name)).unwrap_or_else(|| panic!("{name}: {:?}", report.textures.top.iter().map(|e| &e.id).collect::<Vec<_>>()));
		for name in ["sharp.png", "roughness.png"] {
			assert_eq!((entry(name).desktop_bc_format, entry(name).mobile_etc2_format), ("rgba8", "rgba8"), "{name}");
			assert_eq!(entry(name).desktop_bc_mip_bytes, entry(name).rgba8_mip_bytes, "{name}");
		}
		assert_eq!(entry("smooth.png").desktop_bc_format, "bc1");
		assert_eq!(entry("smooth.png").desktop_bc_mip_bytes, 2_744);
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// The maps of a texture pack count for a Decal that has nothing else, and uncompressed for a Pixelated Decal or SurfaceAppearance.
	#[test]
	fn a_packs_maps_are_priced_as_what_draws_them_reads_them() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-pack-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let uri = |path: &std::path::Path| format!("file://{}", path.to_string_lossy().replace('\\', "/"));
		let pack = |name: &str| {
			let (map, pack) = (dir.join(format!("{name}.png")), dir.join(format!("{name}.xml")));
			write_png(&map, 64, 64, false);
			std::fs::write(&pack, format!("<roblox><texturepack_version>1</texturepack_version><color>{}</color></roblox>", uri(&map))).unwrap();
			uri(&pack)
		};
		let mut model = ModelBuilder::new("Packs");
		let part = model.part(&PartSpec { name: "Block".into(), class: "MeshPart", ..Default::default() });
		for (class, name, pixelated) in [("Decal", "decal", 0), ("Decal", "sharp-decal", 1), ("SurfaceAppearance", "sharp-appearance", 1)] {
			model.child(part, InstanceBuilder::new(class).with_property("TexturePack", ContentId::from(pack(name).as_str())).with_property("ResampleMode", Enum::from_u32(pixelated)));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let report = measure(&scene, &Meshes::load(&scene.parts, &assets), &assets);
		let mut priced: Vec<(&str, &str)> = report.textures.top.iter().map(|entry| (entry.id.rsplit(['/', '\\']).next().unwrap(), entry.desktop_bc_format)).collect();
		priced.sort_unstable();
		assert_eq!(priced, [("decal.png", "bc1"), ("sharp-appearance.png", "rgba8"), ("sharp-decal.png", "rgba8")]);
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// Of many missing textures the first are named in warnings, and the list the last warning points to holds every one.
	#[test]
	fn every_missing_texture_is_in_the_report() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-many-missing-test-{}", std::process::id()));
		let mut model = ModelBuilder::new("Missing");
		for id in 0..TOP_LIST + 3 {
			let part = model.part(&PartSpec { name: format!("Block{id}"), ..Default::default() });
			model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(format!("rbxassetid://{}", 77_770_000 + id))));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let report = measure(&scene, &Meshes::load(&scene.parts, &assets), &assets);
		assert_eq!((report.missing.textures, report.missing.texture_ids.len()), (TOP_LIST as u64 + 3, TOP_LIST + 3));
		let warnings = missing_texture_warnings(&report);
		assert_eq!(warnings.len(), TOP_LIST + 1);
		assert!(warnings[TOP_LIST].contains("+3 more"), "{warnings:?}");
		let excluded = BTreeSet::from(["77770000".into(), "77770022".into()]);
		let mut collector = MemoryCollector::default().excluding(&excluded);
		collector.add_scene(&scene, &assets);
		collector.add_seen(0.0, &scene, &Seen::default());
		let filtered = collector.finish(&HashMap::new(), &assets);
		assert_eq!(filtered.missing.texture_ids, report.missing.texture_ids);
		let warnings = missing_texture_warnings(&filtered);
		assert_eq!(warnings.len(), TOP_LIST + 1);
		assert!(warnings[0].ends_with("77770001") && warnings[TOP_LIST - 1].ends_with("77770020"));
		assert!(warnings[TOP_LIST].contains("+1 more"), "{warnings:?}");
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// A thumbnail that is not on disk is one to download, as an asset is; a file or a Studio texture is not.
	#[test]
	fn thumbnails_are_downloaded_as_assets_are() {
		for (uri, downloaded) in [("rbxassetid://7", true), ("rbxthumb://type=Asset&id=7&w=420&h=420", true), ("rbxasset://textures/face.png", false), ("file:///none.png", false)] {
			assert_eq!(is_downloaded(uri), downloaded, "{uri}");
		}
	}

	/// An image a GUI shows takes its uncompressed mips twice, apart from the same image on a part; one that is not shown none.
	#[test]
	fn gui_images_are_priced_as_roblox_keeps_them() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-gui-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let uri = |name: &str| {
			let path = dir.join(name);
			write_png(&path, 64, 64, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		};
		let (shown, hidden) = (uri("shown.png"), uri("hidden.png"));
		let mut model = ModelBuilder::new("Images");
		let part = model.part(&PartSpec { name: "Block".into(), ..Default::default() });
		model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(shown.as_str())));
		let player_gui = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		let gui = model.child(player_gui, InstanceBuilder::new("ScreenGui"));
		let size = rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(0.0, 60), rbx_dom_weak::types::UDim::new(0.0, 60));
		for (image, visible) in [(&shown, true), (&shown, true), (&hidden, false)] {
			model.child(gui, InstanceBuilder::new("ImageLabel").with_property("Size", size).with_property("Visible", visible).with_property("Image", ContentId::from(image.as_str())));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let report = measure(&scene, &Meshes::load(&scene.parts, &assets), &assets);
		let mut taken: Vec<(bool, u64, u64)> = report.textures.top.iter().map(|entry| (entry.id.ends_with("(GUI)"), entry.references, entry.desktop_bc_mip_bytes)).collect();
		taken.sort();
		assert_eq!(taken, [(false, 1, 2_744), (true, 2, 2 * 21_844)]);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn an_idle_emitter_first_loads_its_texture_on_emit_and_keeps_it_until_it_leaves() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { name: "Host".into(), ..Default::default() });
		model.child(host, InstanceBuilder::new("ParticleEmitter").with_property("Enabled", false).with_property("Texture", ContentId::from("rbxassetid://1")));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let mut memory = MemoryCollector::default();
		let seen = effects(&scene);
		memory.add_seen(0.0, &scene, &seen);
		assert!(memory.sets.is_empty());
		scene.particles[0].bursts.push((1.0, 2));
		memory.add_seen(0.5, &scene, &Seen::default());
		assert!(memory.sets.is_empty(), "out of view");
		memory.add_seen(1.0, &scene, &seen);
		assert!(memory.moments.shows(0));
		scene.particles[0].bursts.clear();
		memory.add_seen(2.0, &scene, &Seen::default());
		assert!(memory.moments.shows(0));
		let particles = std::mem::take(&mut scene.particles);
		memory.add_seen(3.0, &scene, &seen);
		scene.particles = particles;
		memory.add_seen(4.0, &scene, &seen);
		assert!(!memory.moments.shows(0), "back idle");
		scene.particles[0].enabled = true;
		memory.add_seen(5.0, &scene, &seen);
		assert!(memory.moments.shows(0));
	}

	#[test]
	fn a_packed_emissive_mask_changes_which_roughness_image_is_shared() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-mask-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let [a, b, c, rough, glow] = ["a", "b", "c", "rough", "glow"].map(|name| {
			let path = dir.join(format!("{name}.png"));
			write_png(&path, 128, 128, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		});
		let mut model = ModelBuilder::new("Mem");
		for (name, color, mask) in [("A", a, glow.as_str()), ("B", b, glow.as_str()), ("C", c, "")] {
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			model.child(part, InstanceBuilder::new("SurfaceAppearance")
				.with_property("TexturePack", ContentId::from("rbxassetid://2"))
				.with_property("ColorMap", ContentId::from(color.as_str()))
				.with_property("RoughnessMap", ContentId::from(rough.as_str()))
				.with_property("EmissiveMask", ContentId::from(mask)));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let mut collector = MemoryCollector::default();
		collector.add_scene(&scene, &assets);
		collector.add_seen(0.0, &scene, &parts([(0, 100.0), (1, 100.0), (2, 0.0)]));
		let (report, loading) = collector.finish_timeline(&HashMap::new(), &assets);
		let client = report.client.unwrap();
		// Two visible colours share one mask. The unlit look has its own colour and mask tails.
		assert_eq!(client.world_bytes, 5 * 10_936);
		assert_eq!(client.seen_bytes, 3 * 10_936 + 2 * 2_744);
		assert_eq!(loading.held.last().unwrap().bytes, client.seen_bytes);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn a_tiny_roughness_does_not_merge_the_masks_of_different_normals() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-normal-mask-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let [color, a, b, c, rough] = ["color", "a", "b", "c", "rough"].map(|name| {
			let path = dir.join(format!("{name}.png"));
			let side = if name == "rough" { 32 } else { 128 };
			write_png(&path, side, side, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		});
		let mut model = ModelBuilder::new("Mem");
		for (name, normal, mask) in [("A", a, rough.as_str()), ("B", b, rough.as_str()), ("C", c, "")] {
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			model.child(part, InstanceBuilder::new("SurfaceAppearance")
				.with_property("TexturePack", ContentId::from("rbxassetid://2"))
				.with_property("ColorMap", ContentId::from(color.as_str()))
				.with_property("NormalMap", ContentId::from(normal.as_str()))
				.with_property("RoughnessMap", ContentId::from(mask)));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let mut collector = MemoryCollector::default();
		collector.add_scene(&scene, &assets);
		collector.add_seen(0.0, &scene, &parts([(0, 100.0), (1, 100.0), (2, 0.0)]));
		let (report, loading) = collector.finish_timeline(&HashMap::new(), &assets);
		let client = report.client.unwrap();
		// One colour, three normals, three opaque masks. The third normal and mask stay at their tails.
		assert_eq!(client.world_bytes, 4 * 10_936 + 3 * 21_872);
		assert_eq!(client.seen_bytes, 3 * 10_936 + 2 * 21_872 + 1_392 + 2_744);
		assert_eq!(loading.held.last().unwrap().bytes, client.seen_bytes);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn packed_colours_use_the_power_of_two_below_the_upload() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { class: "MeshPart", ..Default::default() });
		model.child(host, InstanceBuilder::new("SurfaceAppearance")
			.with_property("TexturePack", ContentId::from("rbxassetid://2"))
			.with_property("ColorMap", ContentId::from("rbxassetid://1")));
		let scene = crate::scene::extract::extract(&model.into_document());
		let mut collector = MemoryCollector::default();
		collector.add_seen(0.0, &scene, &parts([(0, 1000.0)]));
		let key = collector.sets[0].0.maps[0].clone().unwrap();
		for (width, height, bytes) in [(360, 360, 87_408), (257, 256, 87_408), (800, 800, 349_552)] {
			let info = TextureInfo { source: TextureSource::Upload, width, height, layers: 1, depth: 1, format: PixelFormat::Rgba8, has_alpha: true, file_bytes: 0 };
			assert_eq!(client_textures(&collector.sets, 0, &TextureInfos::from([(key.clone(), Some(info))])).seen_bytes, bytes);
		}
	}

	fn direct_bytes(scene: &Scene, width: u32, height: u32, pixels: f32) -> u64 {
		let mut memory = MemoryCollector::default();
		memory.add_seen(0.0, scene, &parts([(0, pixels)]));
		let key = memory.sets[0].0.maps[0].clone().unwrap();
		let info = TextureInfo { source: TextureSource::Upload, width, height, layers: 1, depth: 1, format: PixelFormat::Rgba8, has_alpha: true, file_bytes: 0 };
		client_textures(&memory.sets, 0, &TextureInfos::from([(key, Some(info))])).seen_bytes
	}

	#[test]
	fn direct_uploads_stream_the_processed_mips_at_their_own_thresholds() {
		let scene = pictured("Decal");
		for (side, processed) in [(400, 384), (800, 768), (1000, 896), (1024, 1024)] {
			let bytes = |pixels| direct_bytes(&scene, side, side, pixels);
			let threshold = processed as f32 / (2.0 * 1.535);
			let full = bytes(1000.0);
			assert_eq!(full - bytes(threshold * 0.99), processed * processed);
			assert_eq!(bytes(threshold * 1.01), full);
		}
	}

	#[test]
	fn direct_mips_align_both_axes_at_the_resident_tail() {
		let scene = pictured("Decal");
		// Bytes added by successive promotions on client 0.751, smallest first.
		for (width, height, first, count) in [
			(360, 360, 7_744, 3), (420, 420, 10_816, 3), (406, 406, 9_216, 3),
			(210, 420, 4_992, 3), (280, 420, 6_656, 3), (512, 256, 8_192, 3),
			(521, 1018, 7_680, 4), (750, 512, 5_632, 4), (1000, 1000, 3_136, 5),
			(800, 800, 9_216, 4), (400, 400, 9_216, 3), (128, 128, 4_096, 2),
		] {
			let bytes = |pixels| direct_bytes(&scene, width, height, pixels);
			let mut previous = bytes(0.0);
			for i in 0..count {
				let next = bytes(width.max(height) as f32 / (1u32 << (count - i)) as f32);
				assert_eq!(next - previous, first * 4u64.pow(i), "{width} x {height}, promotion {i}");
				previous = next;
			}
			assert_eq!(previous, bytes(f32::INFINITY));
		}
	}

	#[test]
	fn shared_normal_and_roughness_load_once_at_the_largest_demand() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-shared-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let [a, b, normal, rough] = ["a", "b", "normal", "rough"].map(|name| {
			let path = dir.join(format!("{name}.png"));
			write_png(&path, 128, 128, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		});
		let mut model = ModelBuilder::new("Mem");
		for (name, color) in [("A", a), ("B", b)] {
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			model.child(part, InstanceBuilder::new("SurfaceAppearance")
				.with_property("ColorMap", ContentId::from(color.as_str()))
				.with_property("NormalMap", ContentId::from(normal.as_str()))
				.with_property("RoughnessMap", ContentId::from(rough.as_str())));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let mut collector = MemoryCollector::default();
		collector.add_scene(&scene, &assets);
		collector.add_seen(0.0, &scene, &parts([(0, 100.0), (1, 0.0)]));
		std::sync::Arc::make_mut(&mut scene.parts[0]).transparency = 1.0;
		collector.add_seen(1.0, &scene, &parts([(1, 0.0)]));
		let (report, loading) = collector.finish_timeline(&HashMap::new(), &assets);
		let client = report.client.unwrap();
		assert_eq!((client.sets, client.seen_sets), (2, 1));
		assert_eq!(client.world_bytes, 3 * 10_936 + 21_872);
		assert_eq!(client.seen_bytes, 2 * 10_936 + 21_872 + 2_744);
		assert_eq!(loading.held.last().unwrap().bytes, client.seen_bytes);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn same_named_emitters_only_promote_the_images_they_show() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec::default());
		for uri in ["rbxassetid://1", "rbxassetid://2"] {
			model.child(host, InstanceBuilder::new("ParticleEmitter").with_property("Texture", ContentId::from(uri)).with_property("Rate", 50.0f32));
		}
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		assert_eq!(scene.particles[0].path, scene.particles[1].path);
		let dir = std::env::temp_dir().join(format!("r-object-memory-siblings-{}", std::process::id()));
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&dir) });
		let options = crate::cost::CostOptions::default();
		let analysis = crate::cost::Analysis::new(&scene, &document, &assets, &options);
		let eye = Vec3::Z * 10.0;
		let camera = Camera::perspective(eye, Affine3A::from_translation(eye), 70.0, 0.1);
		let mut view = analysis.view("test", &camera, 16.0 / 9.0, &options);
		let ids: Vec<_> = analysis.items.iter().enumerate().filter(|(_, item)| item.path == scene.particles[0].path).map(|(index, _)| index as u32).collect();
		assert_eq!(ids.len(), 2);
		let collect = |view: &crate::cost::ViewCost| {
			let mut memory = MemoryCollector::default();
			memory.add_seen(0.0, &scene, &seen(&scene, &analysis, [(&camera, (1280, 720), view)]));
			memory.sets
		};
		view.drawn = vec![(ids[0], 0, 1)];
		view.hidden.clear();
		let visible = collect(&view);
		assert_eq!(visible.len(), 1);
		assert!(visible[0].1 > 0.0);
		view.hidden.push(ids[1]);
		let mixed = collect(&view);
		assert_eq!(mixed.len(), 2);
		for (set, pixels) in mixed {
			assert_eq!(pixels > 0.0, set.maps[0] == visible[0].0.maps[0]);
		}
		view.drawn = vec![(ids[1], 0, 1)];
		view.hidden.clear();
		let other = collect(&view);
		assert_eq!(other.len(), 1);
		assert_ne!(visible[0].0.maps[0], other[0].0.maps[0]);
	}

	#[test]
	fn flipbook_mip_demand_uses_the_measured_sheet_and_flight_range() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec::default());
		model.child(host, InstanceBuilder::new("ParticleEmitter").with_property("Texture", ContentId::from("rbxassetid://1")));
		let document = model.into_document();
		let mut scene = crate::scene::extract::extract(&document);
		let dir = std::env::temp_dir().join(format!("r-object-memory-flight-{}", std::process::id()));
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&dir) });
		let options = crate::cost::CostOptions::default();
		let mut bytes = |layout, size, host_size, speed, z: f32| {
			let emitter = &mut scene.particles[0];
			emitter.cframe = Affine3A::IDENTITY;
			emitter.size = host_size;
			emitter.size_keys = vec![(0.0, size, 0.0), (1.0, size, 0.0)];
			emitter.lifetime = (0.5, 0.8);
			emitter.emission_direction = 2;
			emitter.speed = speed;
			emitter.flipbook_layout = layout;
			emitter.enabled = true;
			emitter.rate = 50.0;
			let analysis = crate::cost::Analysis::new(&scene, &document, &assets, &options);
			let eye = Vec3::Z * z;
			let camera = Camera::perspective(eye, Affine3A::from_translation(eye), 70.0, 0.1);
			let mut view = analysis.view("test", &camera, 16.0 / 9.0, &options);
			let id = analysis.items.iter().position(|item| item.path == scene.particles[0].path).unwrap();
			view.drawn = vec![(id as u32, 0, 1)];
			image_bytes(&scene, true, &seen(&scene, &analysis, [(&camera, (1280, 720), &view)]))
		};
		let host_size = Vec3::new(2.18, 2.08, 0.64);
		assert_eq!(bytes(3, 3.5546, host_size, (7.11, 12.44), 36.66), 349_552);
		assert_eq!(bytes(3, 3.5546, host_size, (7.11, 12.44), 35.0), 1_398_128);
		assert_eq!(bytes(2, 8.15, Vec3::ZERO, (0.0, 0.0), 30.96), 1_398_128);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn a_moving_particle_can_promote_a_distant_flipbook() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec::default());
		model.child(host, InstanceBuilder::new("ParticleEmitter"));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let emitter = &mut scene.particles[0];
		emitter.size = Vec3::splat(0.1);
		emitter.lifetime = (1.0, 1.0);
		emitter.emission_direction = 2;
		emitter.speed = (0.0, 0.0);
		let eye = Vec3::Z * 26.0;
		let distance = |(min, max)| eye.distance(eye.clamp(min, max));
		assert!((distance(emitter.flight_centers()) - 25.95).abs() < 0.001);
		emitter.speed = (25.0, 25.0);
		assert!((distance(emitter.flight_centers()) - 0.95).abs() < 0.001);
	}

	#[test]
	fn delivery_gates_a_pack_before_its_maps_are_shared_with_another_look() {
		let mut model = ModelBuilder::new("Mem");
		for id in ["10", "20"] {
			let host = model.part(&PartSpec { name: id.into(), class: "MeshPart", ..Default::default() });
			model.child(host, InstanceBuilder::new("SurfaceAppearance")
				.with_property("TexturePack", ContentId::from(format!("rbxassetid://{id}")))
				.with_property("ColorMap", ContentId::from("rbxassetid://1")));
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let near = scene.parts.iter().position(|part| part.path.ends_with(".10")).unwrap();
		let mut collector = MemoryCollector::default().excluding(&BTreeSet::from(["10".into(), "1".into()]));
		collector.add_seen(0.0, &scene, &parts([(near, 600.0), (1 - near, 50.0)]));
		assert_eq!(collector.sets.len(), 1);
		assert_eq!(collector.sets[0].1, 50.0, "the denied pack cannot promote the delivered one");
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..Default::default() });
		let client = collector.finish(&HashMap::new(), &assets).client.unwrap();
		assert_eq!(client.requested_asset_ids, BTreeSet::from(["10".into(), "20".into()]));
		assert_eq!(client.surface_packs["10"].maps, client.surface_packs["20"].maps);
	}

	#[test]
	fn excluded_gui_and_world_images_still_leave_the_source_partial() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-excluded-{}", std::process::id()));
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { name: "Host".into(), ..Default::default() });
		model.child(host, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from("rbxassetid://1")));
		let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		let gui = model.child(player, InstanceBuilder::new("ScreenGui"));
		model.child(gui, InstanceBuilder::new("ImageLabel").with_property("Image", ContentId::from("rbxassetid://1")));
		let scene = crate::scene::extract::extract(&model.into_document());
		let mut collector = MemoryCollector::default().excluding(&BTreeSet::from(["1".into()]));
		collector.add_scene(&scene, &assets);
		collector.add_seen(0.0, &scene, &Seen::default());
		let report = collector.finish(&HashMap::new(), &assets);
		assert!(report.partial && report.total_gpu_bytes.partial && report.textures.file_bytes_partial);
		assert_eq!(report.missing.texture_ids, ["rbxassetid://1", "rbxassetid://1 (GUI)"]);
		assert_eq!(report.missing.excluded_texture_ids, BTreeSet::from(["rbxassetid://1".into(), "rbxassetid://1 (GUI)".into()]));
		assert_eq!((report.missing.assets, report.missing.texture_references), (2, 2));
		assert!(report.missing.uncounted_bytes.is_some());
		assert_eq!(report.client.as_ref().unwrap().seen_bytes, 0);
		assert!(missing_texture_warnings(&report).is_empty());

		// A delivered pack can need the same image even if direct delivery was refused.
		let mut model = ModelBuilder::new("Packed");
		let host = model.part(&PartSpec { name: "Mesh".into(), class: "MeshPart", ..Default::default() });
		model.child(host, InstanceBuilder::new("SurfaceAppearance")
			.with_property("TexturePack", ContentId::from("rbxassetid://10"))
			.with_property("ColorMap", ContentId::from("rbxassetid://1")));
		let packed = crate::scene::extract::extract(&model.into_document());
		let mut collector = MemoryCollector::default().excluding(&BTreeSet::from(["1".into()]));
		for (time, frame) in [(0.0, &scene), (1.0, &packed)] {
			collector.add_scene(frame, &assets);
			collector.add_seen(time, frame, &Seen::default());
		}
		let (report, _) = collector.finish_timeline(&HashMap::new(), &assets);
		assert_eq!(report.missing.excluded_texture_ids, BTreeSet::from(["rbxassetid://1 (GUI)".into()]));
		assert_eq!(missing_texture_warnings(&report), ["texture not loaded (bytes uncounted): rbxassetid://1"]);
	}

	#[test]
	fn excluded_images_stay_in_the_authored_inventory_and_do_not_load_again() {
		let scene = pictured("Decal");
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..Default::default() });
		let mut collector = MemoryCollector::default().excluding(&BTreeSet::from(["1".into()]));
		collector.add_scene(&scene, &assets);
		for time in [0.0, 1.0] {
			collector.add_seen(time, &scene, &parts([(0, 1000.0)]));
		}
		assert!(collector.sets.is_empty());
		let report = collector.finish(&HashMap::new(), &assets);
		assert_eq!(report.textures.unique, 1);
		let client = report.client.unwrap();
		assert_eq!((client.seen_bytes, client.world_bytes), (0, 0));
		assert_eq!(client.excluded_asset_ids, BTreeSet::from(["1".into()]));
	}

	#[test]
	fn built_in_materials_share_one_tile_chain_at_the_largest_projection() {
		let mut model = ModelBuilder::new("Mem");
		for name in ["Near", "Far"] {
			model.part(&PartSpec { material: 528, name: name.into(), ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.materials.use_2022 = false;
		let mut memory = MemoryCollector::default();
		memory.add_seen(0.0, &scene, &parts([(0, 26.625), (1, 5.0)]));
		assert_eq!(memory.sets.len(), 1);
		let (set, pixels) = &memory.sets[0];
		assert_eq!(*pixels, 213.0);
		let mut infos = TextureInfos::new();
		for (channel, key) in set.maps.iter().enumerate() {
			if let Some(key) = key {
				let side = if channel == 2 { 4 } else { 1024 };
				infos.insert(key.clone(), Some(TextureInfo { source: TextureSource::Upload, width: side, height: side, layers: 1, depth: 1, format: PixelFormat::Rgba8, has_alpha: channel == 0, file_bytes: 0 }));
			}
		}
		let far = client_textures(&[(set.clone(), 0.0)], 0, &infos);
		assert_eq!(client_textures(&memory.sets, 0, &infos).seen_bytes - far.seen_bytes, 868_352);
	}

	#[test]
	fn same_named_parts_arrive_individually() {
		let mut memory = MemoryCollector::default();
		for (picture, count, came) in [(1, 2, 2), (2, 5, 3), (3, 1, 0), (4, 1, 0)] {
			let mut model = ModelBuilder::new("Mem");
			for _ in 0..count {
				let part = model.part(&PartSpec { name: "Tile".into(), ..Default::default() });
				model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(format!("rbxassetid://{picture}"))));
			}
			let scene = crate::scene::extract::extract(&model.into_document());
			memory.add_seen(picture as f64, &scene, &Seen::default());
			assert_eq!(memory.moments.came(), came, "at {picture}");
		}
	}

	/// Two battles' maps swapped in one moment: the second one's parts have come, though the world has no more of them than before.
	#[test]
	fn a_map_that_takes_anothers_place_has_come() {
		let map = |name: &str, picture: u32| {
			let mut model = ModelBuilder::new("Mem");
			for at in 0..3 {
				let part = model.part(&PartSpec { name: format!("{name}{at}"), ..Default::default() });
				model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(format!("rbxassetid://{picture}"))));
			}
			crate::scene::extract::extract(&model.into_document())
		};
		let mut memory = MemoryCollector::default();
		for (time, scene, came) in [(0.0, map("Town", 1), 3), (1.0, map("Arena", 2), 3), (2.0, map("Arena", 3), 0)] {
			memory.add_seen(time, &scene, &Seen::default());
			assert_eq!(memory.moments.came(), came, "at {time}");
		}
	}

	/// Six 1024 square Decals with alpha, client 0.751. The 200 px view added 2,088,960 bytes
	/// (six chains from 512 down, less the six tails from 32), the 600 px view another 6,291,456.
	#[test]
	fn a_picture_loads_in_the_smallest_version_half_as_large_again_as_it_stands() {
		let scene = pictured("Decal");
		let bytes = |pixels: f32| image_bytes(&scene, true, &parts([(0, pixels)]));
		assert_eq!(bytes(0.0), 1_392, "what no view draws, and never less");
		assert_eq!(6 * (bytes(200.0) - 1_392), 2_088_960);
		assert_eq!(6 * (bytes(600.0) - bytes(200.0)), 6_291_456);
		// Two on plates of 10 studs in the middle of a 720 px view at 70 degrees, brought nearer by a sixth of an octave at a time: versions of 256 pixels
		// up to 32 studs, of 512 from 28.5 to 16 and the whole picture from 14.3 on.
		let camera = Camera::perspective(Vec3::ZERO, Affine3A::IDENTITY, 70.0, 0.1);
		let at = |studs: f32| bytes(10.0 * reach(&camera, (1280, 720)) / studs);
		assert_eq!([50.8, 32.0, 28.5, 16.0, 14.3].map(at), [87_408, 87_408, 349_552, 349_552, 1_398_128]);
	}

	/// From where client 0.751 loaded an opaque image of 1,024 pixels whole that spans 16 studs, and the versions half and a quarter as large: 24.7,
	/// 49.4 and 98.8 studs in a window of 1280 x 720. A larger window asks for more by its area, a zoom for less than it enlarges.
	#[test]
	fn a_picture_loads_by_the_windows_area_and_the_field_of_view() {
		let scene = pictured("Decal");
		let from = |fov: f32, size: (u32, u32), studs: f32| {
			let reach = reach(&Camera::perspective(Vec3::ZERO, Affine3A::IDENTITY, fov, 0.1), size);
			image_bytes(&scene, false, &parts([(0, 16.0 * reach / studs)]))
		};
		// (BC1 chains down from 1,024, 512, 256 and 128 pixels)
		let chains = [699_064, 174_776, 43_704, 10_936];
		for (window, studs) in [((1280, 720), 24.7), ((1688, 780), 29.5), ((1920, 1080), 37.0)] {
			for (at, chain) in chains.windows(2).enumerate() {
				let studs = studs * (1 << at) as f32;
				assert_eq!([from(70.0, window, studs * 0.99), from(70.0, window, studs * 1.01)], chain, "{window:?} {studs}");
			}
		}
		// at 24 degrees the picture stands 3.3 times as large, and came whole from 2.05 to 2.17 times as far
		assert_eq!([from(24.0, (1280, 720), 24.7 * 2.05), from(24.0, (1280, 720), 24.7 * 2.17)], chains[..2]);
	}

	/// Each reference to one image is a set of its own, as large as one picture of it stands: a Texture's tile 2 studs wide by default, a Decal's as
	/// wide as the part's face. What the game preloads in the world counts whole, whether a view shows it or not.
	#[test]
	fn tiles_pixelated_images_and_multi_map_decals_keep_their_own_size() {
		let mut model = ModelBuilder::new("Mem");
		let host = model.part(&PartSpec { name: "Host".into(), ..Default::default() });
		let image = || ContentId::from("rbxassetid://1");
		model.child(host, InstanceBuilder::new("Texture").with_property("Texture", image()));
		model.child(host, InstanceBuilder::new("Decal").with_property("Texture", image()).with_property("ResampleMode", Enum::from_u32(1)));
		model.child(host, InstanceBuilder::new("Decal").with_property("Texture", image()).with_property("RoughnessMap", ContentId::from("rbxassetid://2")));
		let scene = crate::scene::extract::extract(&model.into_document());
		let sizes = |mut memory: MemoryCollector, seen: &Seen| {
			memory.add_seen(0.0, &scene, seen);
			let mut sizes: Vec<f32> = memory.sets.iter().map(|(_, pixels)| *pixels).collect();
			sizes.sort_by(f32::total_cmp);
			sizes
		};
		assert_eq!(sizes(MemoryCollector::default(), &parts([(0, 110.0)])), [110.0, 110.0, 220.0]);
		for (path, pixels) in [("Mem", f32::INFINITY), ("Mem.Host", f32::INFINITY), ("Mem.Ho", 0.0)] {
			assert_eq!(sizes(MemoryCollector::preloading(&[path.to_string()]), &Seen::default()), [pixels; 3], "{path}");
		}
	}

	/// A look's maps are one set: BC1 colour, BC3 normal, and metalness and roughness in one BC1 texture, where the upper bound counts both. Two
	/// parts that wear it take it once, by the larger of the two on the screen; a clear part takes none.
	#[test]
	fn a_client_loads_a_looks_maps_as_one_set_at_the_level_its_size_asks_for() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-sets-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let maps = ["color", "normal", "metalness", "roughness", "clear"].map(|name| {
			let path = dir.join(format!("{name}.png"));
			write_png(&path, 64, 64, false);
			format!("file://{}", path.to_string_lossy().replace('\\', "/"))
		});
		let mut model = ModelBuilder::new("Looks");
		for name in ["Near", "Far"] {
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			let mut look = InstanceBuilder::new("SurfaceAppearance");
			for (property, map) in ["ColorMap", "NormalMap", "MetalnessMap", "RoughnessMap"].into_iter().zip(&maps) {
				look = look.with_property(property, ContentId::from(map.as_str()));
			}
			model.child(part, look);
		}
		let clear = model.part(&PartSpec { name: "Clear".into(), transparency: 1.0, ..Default::default() });
		model.child(clear, InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", ContentId::from(maps[4].as_str())));
		let scene = crate::scene::extract::extract(&model.into_document());
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let meshes = Meshes::load(&scene.parts, &assets);
		let index = |name: &str| scene.parts.iter().position(|part| part.path.ends_with(name)).unwrap();
		let client = |near: f32, far: f32| measure_seen(&scene, &meshes, &assets, &parts([(index("Near"), near), (index("Far"), far)])).client.unwrap();

		let whole = client(64.0, 4.0);
		assert_eq!((whole.sets, whole.seen_sets), (1, 1));
		assert_eq!((whole.seen_bytes, whole.world_bytes), (2_744 + 5_488 + 2_744, 2_744 + 5_488 + 2_744));
		assert_eq!(client(4.0, 21.0).seen_bytes, whole.seen_bytes, "32 pixels are not one and a half times as many");
		// of each map no less than what fits in 4 KB, all of a BC1 one here: a client's first step to a look of four such maps was these 6,880 bytes
		for (near, far) in [(20.8, 4.0), (4.0, 0.0), (0.0, 0.0)] {
			assert_eq!(client(near, far).seen_bytes, 2_744 + 1_392 + 2_744, "{near} and {far} px");
		}
		assert_eq!(client(20.8, 4.0).world_bytes, whole.world_bytes);
		let unseen = measure(&scene, &meshes, &assets);
		assert!(unseen.client.is_none(), "no views, no figure for them");
		assert!(unseen.textures.desktop_bc_mip_bytes >= 2_744 + 5_488 + 2 * 2_744, "the upper bound counts metalness and roughness each");
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn sky_excludes_default_roblox_textures_and_counts_custom_sky_textures() {
		let dir = std::env::temp_dir().join(format!("r-object-memory-sky-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();

		let custom_face = dir.join("custom_sky.png");
		let custom_bytes = write_png(&custom_face, 32, 32, false);
		let custom_uri = format!("file://{}", custom_face.to_string_lossy().replace('\\', "/"));

		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let lighting = dom.insert(root, InstanceBuilder::new("Lighting"));
		dom.insert(
			lighting,
			InstanceBuilder::new("Sky")
				.with_property("SkyboxBk", ContentId::from(custom_uri.as_str()))
				.with_property("SkyboxDn", ContentId::from("rbxasset://textures/sky/sky512_dn.tex"))
				.with_property("SkyboxFt", ContentId::from("rbxasset://textures/sky/sky512_ft.tex"))
				.with_property("SkyboxLf", ContentId::from("rbxasset://textures/sky/sky512_lf.tex"))
				.with_property("SkyboxRt", ContentId::from("rbxasset://textures/sky/sky512_rt.tex"))
				.with_property("SkyboxUp", ContentId::from("rbxasset://textures/sky/sky512_up.tex"))
				.with_property("SunTextureId", ContentId::from("rbxasset://sky/sun.jpg"))
				.with_property("MoonTextureId", ContentId::from("rbxasset://sky/moon.jpg")),
		);
		let document = crate::scene::load::Document::new(dom);
		let scene = crate::scene::extract::extract(&document);
		let assets = Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(dir.join("cache")) });
		let meshes = Meshes::load(&scene.parts, &assets);
		let report = measure(&scene, &meshes, &assets);

		assert_eq!(report.textures.unique, 1, "only custom sky face should be counted: {:?}", report.textures.top);
		assert_eq!(report.textures.loaded, 1);
		assert_eq!(report.textures.missing, 0);
		assert_eq!(report.textures.file_bytes, custom_bytes);
		assert!(report.textures.top[0].id.contains("custom_sky.png"));
		let _ = std::fs::remove_dir_all(&dir);
	}
