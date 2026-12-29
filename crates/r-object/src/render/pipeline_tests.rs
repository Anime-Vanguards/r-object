	use super::*;
	use crate::render::fixture_state::FixtureState;

	/// A device's first renderer makes no pipeline, and its views those they draw with: a plate under the
	/// sky makes none of the double-sided parts', of the parts' that blend or of the effects', a second
	/// view of it none at all, and a part that blends its own.
	#[test]
	fn a_renderer_makes_the_pipelines_its_views_draw_with() {
		let state = FixtureState::new("pipelines");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu.clone(), assets).expect("a renderer");
		let made = || gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
		assert_eq!((made(), renderer.pipelines.made_keys()), (0, Vec::new()), "a renderer alone makes its layouts");
		assert!(!gpu.save_pipeline_cache(), "nothing made: nothing to ask the driver's cache for");
		let scene_of = |transparency: f32| {
			let mut model = crate::scene::build::ModelBuilder::new("Plate");
			model.part(&crate::scene::build::PartSpec { name: "Plate".into(), size: glam::Vec3::new(8.0, 1.0, 8.0), transparency, ..Default::default() });
			crate::scene::extract::extract(&model.into_document())
		};
		let views = [ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [12.0, 10.0, -12.0], target: [0.0; 3], fov: 70.0 }, ..Default::default() }];
		let samples = view_samples(&views[0], renderer.two_samples);
		let (first, _) = renderer.render(&scene_of(0.0), &views).unwrap();
		let keys = renderer.pipelines.made_keys();
		for key in [Key::Opaque(samples, false), Key::Sky(samples), Key::Resolve] {
			assert!(keys.contains(&key), "{key:?} is not among {keys:?}");
		}
		for key in [Key::Opaque(samples, true), Key::Transparent(samples, false), Key::Glass(samples, false), Key::Decal(samples, false), Key::SunDepth, Key::SceneDepth(false), Key::OpaqueShare(false)] {
			assert!(!keys.contains(&key), "{key:?} was made for a plate: {keys:?}");
		}
		assert!(keys.len() <= 20, "{} pipelines for a plate: {keys:?}", keys.len());
		assert!(!renderer.post.is_made() && !renderer.beams.is_made() && !renderer.particles.is_made() && !renderer.guis.is_made(), "an effect's pipelines for a plate");
		let count = made();
		assert!(count >= keys.len() as u64, "{count} counted, {} made", keys.len());
		assert!(!gpu.save_pipeline_cache(), "the views' end asked the driver's cache for them");
		// the same view again, and a renderer beside this one, find them made
		let (second, _) = renderer.render(&scene_of(0.0), &views).unwrap();
		let beside = Renderer::new(gpu.clone(), r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) })).expect("a renderer");
		let (other, _) = beside.render(&scene_of(0.0), &views).unwrap();
		assert_eq!(made(), count, "a second view of the same made a pipeline");
		assert!(first[0].rgba == second[0].rgba && first[0].rgba == other[0].rgba, "the same pixels with the pipelines made");
		// a part that blends makes what it draws with
		renderer.render(&scene_of(0.5), &views).unwrap();
		assert!(renderer.pipelines.is_made(Key::Transparent(samples, false)) || renderer.pipelines.is_made(Key::Transparent(samples, true)), "{:?}", renderer.pipelines.made_keys());
		assert!(made() > count);
	}
	/// The cut-out shadows of single-sided parts and of double-sided ones each have a pipeline that is made when first drawn with.
	#[test]
	fn a_cut_out_shadow_makes_the_pipeline_of_its_sides() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let pipelines = super::pipelines::Pipelines::new(&gpu.device, None, gpu.pipelines_made.clone(), 0, gpu.is_software());
		let made = || gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
		let single = pipelines.shadow_cutout(&gpu.device, false).clone();
		assert_eq!((made(), pipelines.shadow_cutout(&gpu.device, false) == &single), (1, true));
		assert!(pipelines.shadow_cutout(&gpu.device, true) != &single);
		assert_eq!(made(), 2);
	}

	/// Water draws with entries of its own: at a WaterTransparency of 0 with the opaque parts, unless it mirrors them, and past it with the
	/// copy of the opaque scene that Glass reads.
	#[test]
	fn water_draws_with_its_own_pipelines() {
		use crate::scene::terrain::{Cell, VOXELS, Voxels};
		use rbx_dom_weak::{InstanceBuilder, WeakDom, types::Variant};

		let state = FixtureState::new("water-pipelines");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let renderer = Renderer::new(gpu, r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) })).expect("a renderer");
		let mut voxels = Voxels::default();
		for (x, z) in (-4..4).flat_map(|x| (-4..4).map(move |z| (x, z))) {
			voxels.set(glam::IVec3::new(x, 0, z), Cell { slot: 0, solid: 0, liquid: 255 });
		}
		let views = [ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [0.0, 30.0, 12.0], target: [0.0; 3], fov: 70.0 }, ..Default::default() }];
		let samples = view_samples(&views[0], renderer.two_samples);
		let made = |transparency: f32, reflectance: f32, with_post: bool| {
			let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
			dom.insert(workspace, InstanceBuilder::new("Terrain").with_property(VOXELS, Variant::BinaryString(voxels.encode().into())).with_property("WaterTransparency", transparency).with_property("WaterReflectance", reflectance));
			if with_post {
				dom.insert(
					workspace,
					InstanceBuilder::new("Part")
						.with_property("Size", rbx_dom_weak::types::Vector3::new(4.0, 12.0, 4.0))
						.with_property("CFrame", rbx_dom_weak::types::CFrame::new(rbx_dom_weak::types::Vector3::new(0.0, 8.0, -8.0), rbx_dom_weak::types::Matrix3::identity())),
				);
			}
			renderer.render(&crate::scene::extract::extract(&crate::scene::load::Document::new(dom)), &views).unwrap();
			[Key::WaterOpaque(samples, false), Key::WaterOpaqueBack(samples), Key::Water(samples, false), Key::WaterBack(samples), Key::Opaque(samples, false), Key::Glass(samples, false)].map(|key| renderer.pipelines.is_made(key))
		};
		assert_eq!(made(0.0, 0.0, false), [true, true, false, false, false, false], "a WaterTransparency of 0");
		assert_eq!(made(0.0, 1.0, false), [true, true, false, false, false, false], "a WaterTransparency of 0 with reflections and nothing to mirror stays opaque");
		assert_eq!(made(0.0, 1.0, true), [true, true, true, true, true, false], "a WaterTransparency of 0 with reflections and a part to mirror");
		assert_eq!(made(0.5, 0.0, false), [true, true, true, true, true, false], "a WaterTransparency of 0.5");
	}

	/// Renderers on one device draw with the same pipelines, kept in the device as a value of any type: a second
	/// renderer makes none, and once the last one is gone the next makes them all again.
	#[test]
	fn a_devices_pipelines_go_with_its_last_renderer() {
		let state = FixtureState::new("device-pipelines");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let made = || gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
		let mut model = crate::scene::build::ModelBuilder::new("Plate");
		model.part(&crate::scene::build::PartSpec { name: "Plate".into(), size: glam::Vec3::new(8.0, 1.0, 8.0), ..Default::default() });
		let scene = crate::scene::extract::extract(&model.into_document());
		let views = [ViewRequest { width: 160, height: 90, camera: CameraSpec::LookAt { eye: [12.0, 10.0, -12.0], target: [0.0; 3], fov: 70.0 }, ..Default::default() }];
		let drawn = || {
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
			let renderer = Renderer::new(gpu.clone(), assets).expect("a renderer");
			let (mut images, _) = renderer.render(&scene, &views).unwrap();
			(renderer, images.remove(0).rgba)
		};
		let (first, picture) = drawn();
		let count = made();
		assert!(count > 0, "the first renderer's view made no pipeline");
		assert!(gpu.pipelines.lock().is::<DevicePipelines>(), "the device holds something else than the renderers' pipelines");
		let (second, same) = drawn();
		assert_eq!(made(), count, "a second renderer on the device made its own pipelines");
		assert!(Arc::ptr_eq(&first.pipelines, &second.pipelines) && picture == same);
		drop(first);
		let (third, _) = drawn();
		assert_eq!(made(), count, "the pipelines went although a renderer still held them");
		drop((second, third));
		let (_last, again) = drawn();
		assert_eq!(made(), 2 * count, "after the last renderer the next one makes them all again");
		assert!(picture == again, "the same pixels with the pipelines made again");
	}

	/// The pipelines made apart are those a live view of plain, Glass and see-through parts then draws with, and making them
	/// leaves the renderer's own and their count alone.
	#[test]
	fn pipelines_made_apart_are_those_a_live_view_draws_with() {
		let state = FixtureState::new("pipelines-apart");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu.clone(), assets).expect("a renderer");
		let mut model = crate::scene::build::ModelBuilder::new("Parts");
		for (index, (material, transparency)) in [(materials::PLASTIC, 0.0), (materials::GLASS, 0.5), (materials::PLASTIC, 0.5)].into_iter().enumerate() {
			model.part(&crate::scene::build::PartSpec { name: format!("Part{index}"), size: glam::Vec3::splat(3.0), cframe: glam::Affine3A::from_translation(glam::Vec3::X * 4.0 * index as f32), material, transparency, ..Default::default() });
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let view = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [12.0, 10.0, -12.0], target: [4.0, 0.0, 0.0], fov: 70.0 }, texture: true, ..Default::default() };
		// (what the two sets hold, not what they were asked for)
		let apart: Vec<Key> = [None, Some(&scene)].into_iter().flat_map(|scene| renderer.pipelines_apart(scene, &view).made_keys()).collect();
		assert_eq!((gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire), renderer.pipelines.made_keys()), (0, Vec::new()));
		let samples = view_samples(&view, renderer.two_samples);
		renderer.render_kept(&scene, &[view], &ClipKept::new()).unwrap();
		let drawn_with = renderer.pipelines.made_keys();
		assert!(drawn_with.len() > 10, "a live view's pipelines: {drawn_with:?}");
		let missed: Vec<Key> = drawn_with.into_iter().filter(|key| !apart.contains(key)).collect();
		assert!(missed.is_empty(), "drawn with and not made apart: {missed:?}");
		assert!(apart.contains(&Key::Glass(samples, false)) && apart.contains(&Key::Transparent(samples, false)), "{apart:?}");
	}

	/// A live view that has its pipelines made ahead finds those of the decals' shadows there, the sun's and the local lights'.
	#[test]
	fn the_shadows_of_decals_are_made_ahead_for_a_live_view() {
		let state = FixtureState::new("decal-shadow-pipelines");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let renderer = Renderer::new(gpu.clone(), r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) })).expect("a renderer");
		renderer.prewarm_live_pipelines(4);
		let made = || gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
		let ahead = made();
		for of in [super::pipelines::DecalShadowPass::Sun, super::pipelines::DecalShadowPass::Light] {
			renderer.pipelines.decal_shadow(&gpu.device, of);
		}
		assert_eq!(made(), ahead);
	}

	/// A clip's frames leave the pipelines they made to the clip's end: the driver's cache is asked for once,
	/// at [`Renderer::save_clip_pipelines`], not after each frame that made one.
	#[test]
	fn a_clips_frames_leave_the_pipeline_cache_to_its_end() {
		let state = FixtureState::new("clip-pipelines");
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu.clone(), assets).expect("a renderer");
		let made = || gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
		let mut model = crate::scene::build::ModelBuilder::new("Plate");
		model.part(&crate::scene::build::PartSpec { name: "Plate".into(), size: glam::Vec3::new(8.0, 1.0, 8.0), ..Default::default() });
		let scene = crate::scene::extract::extract(&model.into_document());
		let request = ViewRequest { width: 160, height: 90, camera: CameraSpec::LookAt { eye: [12.0, 10.0, -12.0], target: [0.0; 3], fov: 70.0 }, ..Default::default() };
		let clip = ClipKept::new();
		for _ in 0..2 {
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, Some((&clip, false))).unwrap();
			views.pop().unwrap().finish(&mut stats).unwrap();
		}
		assert!(made() > 0, "the frames made the pipelines they draw with");
		assert_eq!(clip.pipelines_seen.load(std::sync::atomic::Ordering::Acquire), made(), "the frames saw what was made");
		renderer.save_clip_pipelines();
		assert!(!gpu.save_pipeline_cache(), "the clip's end asked the driver's cache for its frames' pipelines");
	}

	/// Parallel Frame-1 live-scene decode (`count >= 16`) produces identical pixels to serial decode
	/// and keeps steady-state small updates (`count < 16`) serial.
	#[test]
	fn frame1_parallel_matches_serial_0px() {
		let state = FixtureState::new("frame1-parallel");
		let gpu = test_gpu();
		let mut model = crate::scene::build::ModelBuilder::new("Grid");
		for i in 0..24 {
			let x = (i % 6) as f32 * 3.0 - 7.5;
			let z = (i / 6) as f32 * 3.0 - 4.5;
			model.part(&crate::scene::build::PartSpec {
				name: format!("P{i}"),
				size: glam::Vec3::new(2.0, 2.0, 2.0),
				cframe: glam::Affine3A::from_translation(glam::Vec3::new(x, 1.0, z)),
				color: [((i * 37) % 255) as u8, ((i * 71) % 255) as u8, ((i * 113) % 255) as u8],
				..Default::default()
			});
		}
		let mut live_scene = crate::scene::extract::extract(&model.into_document());
		// (no contact shade: a live view's is one frame's, a still picture's 24 frames')
		live_scene.environment.ambient_occlusion_intensity = 0.0;
		live_scene.live = true;
		assert!(live_serial(&live_scene, FRAME1_PARALLEL_MIN - 1), "steady-state < 16 stays serial");
		assert!(!live_serial(&live_scene, FRAME1_PARALLEL_MIN), ">= 16 goes parallel");

		let mut serial_scene = live_scene.clone();
		serial_scene.live = false;
		let request = ViewRequest { width: 160, height: 90, camera: CameraSpec::LookAt { eye: [14.0, 14.0, -14.0], target: [0.0, 1.0, 0.0], fov: 60.0 }, ..Default::default() };
		let renderer_a = Renderer::new(gpu.clone(), r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) })).expect("renderer a");
		let renderer_b = Renderer::new(gpu.clone(), r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) })).expect("renderer b");
		let (img_live, _) = renderer_a.render(&live_scene, std::slice::from_ref(&request)).unwrap();
		let (img_nonlive, _) = renderer_b.render(&serial_scene, std::slice::from_ref(&request)).unwrap();
		assert_eq!(img_live[0].rgba, img_nonlive[0].rgba, "live Frame-1 parallel render must match 0 px diff");
	}
