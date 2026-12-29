	use crate::render::fixture_state::FixtureState;
	use glam::{Affine3A, Vec3};

	use super::*;
	use crate::render::camera::CameraSpec;
	use crate::render::gpu::{Gpu, GpuAdapter};
	use crate::render::{ClipKept, Renderer, ViewRequest};

	#[test]
	fn cpu_prewarm_produces_pixel_identical_render() {
		let state = FixtureState::new("cpu-prewarm");
		let mut model = crate::scene::build::ModelBuilder::new("PrewarmScene");
		model.part(&crate::scene::build::PartSpec {
			name: "Floor".into(),
			cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
			size: Vec3::new(40.0, 1.0, 40.0),
			color: [166, 173, 184],
			..Default::default()
		});
		model.part(&crate::scene::build::PartSpec {
			name: "Pillar".into(),
			cframe: Affine3A::from_translation(Vec3::new(-3.0, 3.0, 2.0)),
			size: Vec3::new(2.0, 6.0, 2.0),
			color: [217, 89, 64],
			..Default::default()
		});
		model.part(&crate::scene::build::PartSpec {
			name: "Arch".into(),
			cframe: Affine3A::from_translation(Vec3::new(2.5, 2.0, 1.0)),
			size: Vec3::new(4.0, 4.0, 4.0),
			color: [64, 140, 217],
			..Default::default()
		});
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment.global_shadows = true;
		let request = ViewRequest {
			width: 256,
			height: 144,
			camera: CameraSpec::LookAt { eye: [0.0, 6.0, -14.0], target: [0.0, 2.0, 1.0], fov: 70.0 },
			..Default::default()
		};
		let views = std::slice::from_ref(&request);
		let make_assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let gpu = crate::render::test_gpu();

		let cold = Renderer::new(gpu.clone(), make_assets()).expect("cold renderer");
		let kept_cold = ClipKept::live();
		let (cold_images, _) = cold.render_kept(&scene, views, &kept_cold).expect("cold render");

		let prewarm = CpuPrewarm::build(&scene, views, &make_assets(), gpu.supports_bc());
		assert!(prewarm.stats().has_light_grid, "GlobalShadows scene must prewarm light grid");
		let warm = Renderer::new_with_prewarm(gpu.clone(), make_assets(), Some(prewarm)).expect("warm renderer");
		warm.prewarm_live_pipelines(request.msaa);
		let kept_warm = ClipKept::live();
		let (warm_images, _) = warm.render_kept(&scene, views, &kept_warm).expect("warm render");

		assert!(warm.prewarm.light_grid.lock().is_none(), "resident_grid must consume prewarmed LightGrid on frame 0");
		assert_eq!(cold_images[0].rgba, warm_images[0].rgba, "frame 0: prewarmed + parallel-PSO render must match cold render pixel-for-pixel");

		// Frame 1: unchanged fillers (hits detail-less LiveGrid key cache with zero rebuild)
		let (cold_f1, _) = cold.render_kept(&scene, views, &kept_cold).expect("cold render f1");
		let (warm_f1, _) = warm.render_kept(&scene, views, &kept_warm).expect("warm render f1");
		assert_eq!(cold_f1[0].rgba, warm_f1[0].rgba, "frame 1: detail-less prewarmed light grid key hit must match cold render pixel-for-pixel");

		// Frame 2: move a light-grid filler so LiveGrid lazily rebuilds full incremental Detail
		let mut moved = scene.clone();
		let mut pillar = (*moved.parts[1]).clone();
		pillar.cframe = Affine3A::from_translation(Vec3::new(1.0, 3.0, 2.0));
		moved.parts[1] = Arc::new(pillar);
		let (cold_f2, _) = cold.render_kept(&moved, views, &kept_cold).expect("cold render f2");
		let (warm_f2, _) = warm.render_kept(&moved, views, &kept_warm).expect("warm render f2");
		assert_eq!(cold_f2[0].rgba, warm_f2[0].rgba, "frame 2: lazy Detail rebuild on filler move must match cold render pixel-for-pixel");

		// Frame 3: move the filler again to verify incremental Detail updates work after lazy rebuild
		let mut moved2 = moved.clone();
		let mut pillar2 = (*moved2.parts[1]).clone();
		pillar2.cframe = Affine3A::from_translation(Vec3::new(2.0, 3.0, 2.0));
		moved2.parts[1] = Arc::new(pillar2);
		let (cold_f3, _) = cold.render_kept(&moved2, views, &kept_cold).expect("cold render f3");
		let (warm_f3, _) = warm.render_kept(&moved2, views, &kept_warm).expect("warm render f3");
		assert_eq!(cold_f3[0].rgba, warm_f3[0].rgba, "frame 3: incremental update after lazy Detail rebuild must match cold render pixel-for-pixel");
	}

	/// A dusk sky's maps prewarmed draw what they draw made cold: the sky mirrored, which is dimmer than the one drawn
	/// ([`environment::CubeImage::mirrored`]), and the one distant surfaces fade into through an Atmosphere.
	/// An EmissiveMask the program supplies is drawn, prewarmed or not, where the disk has the texture of an older one.
	#[test]
	fn a_supplied_mask_is_not_prewarmed_from_the_disk() {
		let state = FixtureState::new("prewarm-supplied-mask");
		let gpu = crate::render::test_gpu();
		let mesh = state.path().join("quad.mesh");
		std::fs::write(&mesh, crate::render::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
		let mut model = crate::scene::build::ModelBuilder::new("Mask");
		let card = model.part(&crate::scene::build::PartSpec { name: "Card".into(), class: "MeshPart", size: Vec3::new(4.0, 4.0, 0.2), ..Default::default() });
		model.set(card, "MeshContent", rbx_dom_weak::types::Content::from_uri(crate::render::fixture_state::file_uri(&mesh)));
		model.set(card, "InitialSize", rbx_dom_weak::types::Vector3::new(4.0, 4.0, 0.2));
		let maps = [("ColorMapContent", 6), ("EmissiveMaskContent", 7)].into_iter().fold(rbx_dom_weak::InstanceBuilder::new("SurfaceAppearance"), |maps, (map, id)| {
			maps.with_property(map, rbx_dom_weak::types::Content::from_uri(format!("rbxassetid://{id}")))
		});
		model.child(card, maps.with_property("EmissiveStrength", 3.0f32));
		let scene = crate::scene::extract::extract(&model.into_document());
		let views = [ViewRequest { width: 160, height: 120, camera: CameraSpec::LookAt { eye: [0.0, 1.0, -7.0], target: [0.0, 0.0, 0.0], fov: 50.0 }, ..Default::default() }];
		let image = |value: u8| crate::output::encode_png(16, 16, &[value, value, value, 255].repeat(16 * 16), true).unwrap();
		let assets = |mask: u8| {
			let assets = r_object_assets::Assets::with_provided(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
			assets.provide("rbxassetid://6", image(120)).unwrap();
			assets.provide("rbxassetid://7", image(mask)).unwrap();
			assets
		};
		let draw = |mask: u8, prewarm: Option<CpuPrewarm>| {
			let renderer = Renderer::new_with_prewarm(gpu.clone(), assets(mask), prewarm).expect("a renderer");
			renderer.render_kept(&scene, &views, &ClipKept::live()).expect("a picture").0.remove(0).rgba
		};
		let (dark, lit) = (draw(0, None), draw(255, None));
		assert!(dark != lit, "the mask is drawn");
		// the older one, dark, as a download of it leaves it
		use crate::render::texture_files::{self, TextureUse};
		let folder = texture_files::directory_for(state.path());
		std::fs::create_dir_all(&folder).unwrap();
		let mut older = r_object_image::Image::from_rgba8(16, 16, [0, 0, 0, 255].repeat(16 * 16));
		r_object_image::generate_mips(&mut older);
		let key = crate::render::texels::mask_key("rbxassetid://7");
		assert!(texture_files::write(&folder.join(texture_files::name(&key, TextureUse::Color, gpu.supports_bc())), &older, TextureUse::Color));
		assert!(draw(255, None) == lit, "a cold render");
		assert!(draw(255, Some(CpuPrewarm::build(&scene, &views, &assets(255), gpu.supports_bc()))) == lit, "a prewarmed render");
	}

	/// What is made ready takes a loaded mesh's box as the renderer places it (the light grid is made around the parts' boxes): a head's,
	/// and that of a union holding r-engine's own mesh, which is not centred on its bounds.
	#[test]
	fn a_prewarmed_meshs_box_lies_where_the_renderer_places_it() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{BinaryString, Enum, Vector3};
		let state = FixtureState::new("cpu-prewarm-boxes");
		let mut model = crate::scene::build::ModelBuilder::new("Boxes");
		let head = model.part(&crate::scene::build::PartSpec { name: "Head".into(), size: Vec3::new(4.0, 2.0, 2.0), ..Default::default() });
		model.child(head, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(crate::scene::extract::mesh_type::HEAD)));
		// a triangle from 0 to 6 across
		let mut data = b"RENGMESH".to_vec();
		let floats = |values: &[f32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		data.extend([1u32, 3, 1].into_iter().flat_map(u32::to_le_bytes));
		data.extend(floats(&[0.0, 0.0, 0.0, 6.0, 0.0, 1.0, 0.0, 6.0, 2.0]));
		data.extend(floats(&[0.0, 0.0, 1.0].repeat(3)));
		data.extend([200, 200, 200, 255].repeat(3));
		data.extend([0; 3]);
		data.extend([0u32, 1, 2].into_iter().flat_map(u32::to_le_bytes));
		let union = InstanceBuilder::new("UnionOperation").with_property("Size", Vector3::new(8.0, 4.0, 4.0)).with_property("InitialSize", Vector3::new(4.0, 4.0, 4.0));
		model.child(model.model, union.with_property("MeshData", BinaryString::from(data)));
		let scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(scene.parts.len(), 2);
		let assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let gpu = crate::render::test_gpu();
		let prewarm = CpuPrewarm::build(&scene, &[], &assets(), gpu.supports_bc());
		let renderer = Renderer::new(gpu, assets()).expect("a renderer");
		for part in &scene.parts {
			let (mesh, local, _) = renderer.part_mesh(part).expect("its mesh");
			assert_eq!(part_drawn_bounds(part, &prewarm.meshes.lock()), Some(r_object_draw::render::in_draw::transformed_bounds(&local, mesh.drawn)), "{}", part.path);
		}
	}

	#[test]
	fn a_prewarmed_dusk_sky_is_mirrored_as_a_cold_one() {
		assert_prewarmed_sky_draws_as_a_cold_one("cpu-prewarm-dusk", 18.0, |_| 255, Vec3::ZERO);
	}

	/// So does a sky of see-through images, turned by SkyboxOrientation: distant surfaces fade into the unturned one.
	#[test]
	fn a_prewarmed_see_through_sky_draws_as_a_cold_one() {
		for (name, orientation) in [("cpu-prewarm-alpha", Vec3::ZERO), ("cpu-prewarm-alpha-turned", Vec3::new(10.0, 70.0, 30.0))] {
			assert_prewarmed_sky_draws_as_a_cold_one(name, 12.0, |texel| (texel * 4) as u8, orientation);
		}
	}

	fn assert_prewarmed_sky_draws_as_a_cold_one(name: &str, clock_time: f32, alpha: impl Fn(u32) -> u8, skybox_orientation: Vec3) {
		let state = FixtureState::new(name);
		let content = state.path().join("content");
		std::fs::create_dir_all(content.join("textures")).unwrap();
		let texels: Vec<u8> = (0..64u32).flat_map(|texel| [90 + texel as u8, 140, 230 - texel as u8, alpha(texel)]).collect();
		crate::output::write_png(&content.join("textures/dusk.png"), 8, 8, &texels, true).unwrap();
		let mut model = crate::scene::build::ModelBuilder::new("DuskScene");
		// (SmoothPlastic, which needs no texture; the near one black, so that what it shows is the sky it mirrors)
		for (name, at, color) in [("Near", Vec3::new(-3.0, 2.0, 0.0), [0; 3]), ("Far", Vec3::new(60.0, 10.0, 400.0), [255; 3])] {
			model.part(&crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size: Vec3::splat(at.z / 20.0 + 4.0), color, material: 272, ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment.clock_time = clock_time;
		scene.environment.environment_specular_scale = 1.0;
		scene.environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| "rbxasset://textures/dusk.png".into()), skybox_orientation, celestial_bodies_shown: false, star_count: 0, ..Default::default() });
		scene.environment.atmosphere = Some(crate::scene::environment::Atmosphere { density: 0.4, offset: 0.0, color: Vec3::new(0.8, 0.7, 0.6), decay: Vec3::splat(0.4), glare: 0.0, haze: 1.0 });
		let request = ViewRequest { width: 256, height: 144, camera: CameraSpec::LookAt { eye: [0.0, 4.0, -14.0], target: [0.0, 3.0, 1.0], fov: 70.0 }, ..Default::default() };
		let views = std::slice::from_ref(&request);
		let make_assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(content.clone()), ..r_object_assets::AssetConfig::new(state.path()) });
		let gpu = crate::render::test_gpu();
		let cold = Renderer::new(gpu.clone(), make_assets()).expect("cold renderer");
		let (cold_images, stats) = cold.render_kept(&scene, views, &ClipKept::live()).expect("cold render");
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		let prewarm = CpuPrewarm::build(&scene, views, &make_assets(), gpu.supports_bc());
		assert!(prewarm.stats().has_environment, "{name}: the sky is prewarmed");
		let warm = Renderer::new_with_prewarm(gpu.clone(), make_assets(), Some(prewarm)).expect("warm renderer");
		let (warm_images, _) = warm.render_kept(&scene, views, &ClipKept::live()).expect("warm render");
		assert_eq!(cold_images[0].rgba, warm_images[0].rgba, "{name}: a prewarmed sky must draw as a cold one, pixel for pixel");
	}

	#[test]
	fn adapter_read_pipeline_cache_and_on_adapter_with_cache() {
		let found = GpuAdapter::find().expect("adapter");
		let _supports_bc = found.supports_bc();
		let cached = Gpu::read_pipeline_cache(&found);
		let gpu = Gpu::on_adapter_with_cache(&found, cached.as_deref()).expect("device with preloaded cache");
		assert_eq!(gpu.supports_bc(), found.supports_bc());
	}
