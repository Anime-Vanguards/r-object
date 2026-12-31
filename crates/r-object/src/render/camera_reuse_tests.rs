	use super::*;
	use crate::render::fixture_state::{FixtureState, file_uri};
	use crate::scene::build::{ModelBuilder, PartSpec};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Content, Vector3};

	/// A renderer reading Roblox's built-in content from an empty folder, as on a machine without Studio or
	/// the Player (CI's): what a Roblox install would hold cannot load wherever the tests run.
	fn renderer(state: &std::path::Path) -> Renderer {
		renderer_on(crate::render::test_gpu(), state)
	}

	fn renderer_on(gpu: Arc<Gpu>, state: &std::path::Path) -> Renderer {
		let no_install = state.join("no-roblox-install");
		std::fs::create_dir_all(&no_install).unwrap();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(no_install), ..r_object_assets::AssetConfig::new(state) });
		Renderer::new(gpu, assets).expect("a renderer")
	}

	fn view(eye: [f32; 3]) -> ViewRequest {
		ViewRequest { width: 160, height: 96, camera: CameraSpec::LookAt { eye, target: [0.0, 1.0, 0.0], fov: 70.0 }, ..Default::default() }
	}

	/// A floor, a row of blocks, a mesh that cannot load (offline) and a decal whose image cannot load.
	fn scene() -> Scene {
		let mut model = ModelBuilder::new("Yard");
		let part = |name: &str, at: Vec3, size: Vec3| PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, ..Default::default() };
		model.part(&part("Floor", Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0)));
		for index in 0..6 {
			model.part(&part(&format!("Block{index}"), Vec3::new(index as f32 * 4.0 - 10.0, 1.0, 2.0), Vec3::new(2.0, 2.0, 2.0)));
		}
		let broken = model.part(&PartSpec { class: "MeshPart", ..part("Broken", Vec3::new(4.0, 1.5, -4.0), Vec3::splat(3.0)) });
		model.set(broken, "MeshContent", Content::from_uri("rbxassetid://4040404"));
		model.set(broken, "InitialSize", Vector3::new(3.0, 3.0, 3.0));
		let signed = model.part(&part("Sign", Vec3::new(-4.0, 1.5, -4.0), Vec3::new(3.0, 3.0, 0.4)));
		model.child(signed, InstanceBuilder::new("Decal").with_property("TextureContent", Content::from_uri("rbxassetid://5050505")));
		crate::scene::extract::extract(&model.into_document())
	}

	/// A renderer that has drawn a plain floor: a process's first render does work once for every renderer
	/// after it (4 s on a desktop's software adapter).
	fn warmed(state: &std::path::Path) -> Renderer {
		warmed_on(crate::render::test_gpu(), state)
	}

	fn warmed_on(gpu: Arc<Gpu>, state: &std::path::Path) -> Renderer {
		let renderer = renderer_on(gpu, state);
		let mut model = ModelBuilder::new("Warm");
		model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(40.0, 1.0, 40.0), ..Default::default() });
		renderer.render(&crate::scene::extract::extract(&model.into_document()), &[view([14.0, 9.0, -16.0])]).unwrap();
		renderer
	}

	/// The uploads that may be on their way where nothing can wait for the GPU (gpu::MAX_IN_FLIGHT_UPLOAD_BYTES).
	const BUDGET: u64 = 256 << 20;

	// The trusses alone hold three quarters of a GiB. Keep other private devices out
	// of that upload, but let their tests run together and the shared device draw.
	static UPLOADS: std::sync::RwLock<()> = std::sync::RwLock::new(());

	fn browser_gpu() -> (std::sync::RwLockReadGuard<'static, ()>, Gpu) {
		let guard = UPLOADS.read().unwrap_or_else(std::sync::PoisonError::into_inner);
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		gpu.never_wait_for_tests();
		(guard, gpu)
	}

	/// [`renderer_on`] whose assets the test supplies.
	fn supplied_renderer(gpu: Arc<Gpu>, state: &std::path::Path) -> Renderer {
		let no_install = state.join("no-roblox-install");
		std::fs::create_dir_all(&no_install).unwrap();
		let config = r_object_assets::AssetConfig { offline: true, studio_content: Some(no_install), ..r_object_assets::AssetConfig::new(state) };
		Renderer::new(gpu, r_object_assets::Assets::with_provided(config)).expect("a renderer")
	}

	/// A block with a decal, and its image of 1024 x 1024 texels of noise supplied to `renderer`.
	fn card(renderer: &Renderer) -> Scene {
		let mut model = ModelBuilder::new("Card");
		let card = model.part(&PartSpec { name: "Card".into(), size: Vec3::splat(4.0), ..Default::default() });
		model.child(card, rbx_dom_weak::InstanceBuilder::new("Decal").with_property("TextureContent", Content::from_uri("rbxassetid://7")));
		let texels: Vec<u8> = (0..1024 * 1024 * 4u32).map(|byte| (byte.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
		renderer.assets.provide("rbxassetid://7", crate::output::encode_png(1024, 1024, &texels, true).unwrap()).unwrap();
		crate::scene::extract::extract(&model.into_document())
	}

	/// A plain part of `size` drawn as `geometry`.
	fn shaped(size: Vec3, geometry: Geometry) -> Part {
		let mut model = ModelBuilder::new("Part");
		model.part(&PartSpec { name: "Part".into(), ..Default::default() });
		let plain = crate::scene::extract::extract(&model.into_document()).parts.remove(0);
		Part { size, geometry, ..Arc::unwrap_or_clone(plain) }
	}

	/// A native caller's prefetch gives nothing back and leaves all it loaded to the caches, which may let go of it at once;
	/// the viewer's holds it until it is dropped.
	#[test]
	fn only_the_prefetch_that_says_so_holds_what_it_loaded() {
		let state = FixtureState::new("prefetch-holds");
		let renderer = supplied_renderer(crate::render::test_gpu(), state.path());
		let scene = card(&renderer);
		let native: fn(&Renderer, &Scene) = Renderer::prefetch;
		native(&renderer, &scene);
		let loaded = renderer.textures.bytes();
		assert!(loaded >= 1 << 20, "{loaded} bytes of textures");
		assert_eq!(renderer.textures.idle_bytes(), loaded, "held after the call");
		let held = renderer.prefetch_held(&scene);
		assert!(held.whole);
		assert_eq!((renderer.textures.idle_bytes(), renderer.textures.bytes()), (0, loaded));
		drop(held);
		assert_eq!(renderer.textures.idle_bytes(), loaded);
	}

	/// What a scene has made for it, and not only what it loads, waits for room as well: a truss of a new length, a solid's
	/// collision shape, the sky's images and its maps, and the detail maps. Nothing of it is written past the budget, and
	/// nothing is remembered as failed.
	#[test]
	fn what_the_renderer_makes_itself_waits_for_room_too() {
		let state = FixtureState::new("upload-made");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		let face = crate::output::encode_png(64, 64, &[90, 120, 200, 255].repeat(64 * 64), true).unwrap();
		let mut scene = Scene::default();
		let mut sky = crate::scene::environment::Sky::default();
		for (index, uri) in sky.skybox.iter_mut().enumerate() {
			*uri = format!("rbxassetid://{}", 50 + index);
		}
		scene.environment.sky = Some(sky);
		let truss = shaped(Vec3::new(2.0, 14.0, 2.0), Geometry::Truss { style: 0 });
		let cube = geometry::block();
		let shape = crate::scene::collision::Triangles { positions: cube.vertices.iter().map(|vertex| vertex.position).collect(), normals: vec![[0.0, 1.0, 0.0]; cube.vertices.len()], colors: Vec::new(), indices: cube.indices.clone(), hulls: 1, ..Default::default() };
		let collision = shaped(Vec3::ONE, Geometry::Collision { mesh: Arc::new(shape), key: 9, initial_size: Vec3::ONE });
		for uri in scene.environment.sky.as_ref().unwrap().skybox.iter() {
			renderer.assets.provide(uri, face.clone()).unwrap();
		}
		gpu.untold_for_tests(true);
		gpu.uploaded(BUDGET - gpu.outstanding_uploads() - 64);
		let full = gpu.outstanding_uploads();
		let refused = |what: &str| {
			assert!(gpu.take_held_back(), "{what} was not held back");
			assert_eq!(gpu.outstanding_uploads(), full, "{what} was written");
		};
		for part in [&truss, &collision] {
			assert!(renderer.part_mesh(part).is_err());
			refused("a mesh");
		}
		let sky_of = |scene: &Scene| {
			let mut missing = Vec::new();
			(renderer.environment(scene, &mut missing, &mut 0), missing)
		};
		assert!(sky_of(&scene).0.images.is_none(), "the gradient meanwhile");
		refused("the sky");
		assert!(renderer.draw_detail_maps(&mut Vec::new()).is_none());
		refused("the detail maps");
		// room for the sky's images, 131 KB, and not for its maps, 786 KB
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		assert_eq!(gpu.outstanding_uploads(), 0);
		gpu.untold_for_tests(true);
		gpu.uploaded(BUDGET - (512 << 10));
		assert!(sky_of(&scene).0.images.is_none());
		assert!(gpu.take_held_back(), "the sky's maps were not held back");
		assert!((BUDGET - (512 << 10) + 1..=BUDGET).contains(&gpu.outstanding_uploads()), "its images alone: {}", gpu.outstanding_uploads());
		// and room for all of it
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		for part in [&truss, &collision] {
			renderer.part_mesh(part).unwrap();
		}
		let (maps, missing) = sky_of(&scene);
		assert!(maps.images.is_some() && missing.is_empty(), "{missing:?}");
		assert!(renderer.draw_detail_maps(&mut Vec::new()).is_some());
		assert!(!gpu.take_held_back());
	}

	/// A GPU without block compression is given a compressed image's texels, eight times its bytes: they are what has to have
	/// room, not the blocks.
	#[test]
	fn an_image_the_gpu_takes_as_texels_counts_as_them() {
		let state = FixtureState::new("upload-no-bc");
		let (_guard, mut gpu) = browser_gpu();
		gpu.features.remove(wgpu::Features::TEXTURE_COMPRESSION_BC);
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		let scene = card(&renderer);
		renderer.assets.forget_provided();
		// BC1, 1024 x 1024 with its levels: 0.7 MB, and 5.6 MB as RGBA8
		let mut dds = vec![0u8; 128];
		for (at, value) in [(0, u32::from_le_bytes(*b"DDS ")), (4, 124), (8, 0x0002_1007), (12, 1024), (16, 1024), (28, 11), (76, 32), (80, 4), (84, u32::from_le_bytes(*b"DXT1")), (108, 0x0040_1008)] {
			dds[at..at + 4].copy_from_slice(&value.to_le_bytes());
		}
		dds.extend((0..11).flat_map(|level| [0x5a, 0xc3, 0x21, 0x08, 0x1b, 0x1b, 0x1b, 0x1b].repeat(((1024usize >> level).div_ceil(4)).pow(2))));
		renderer.assets.provide("rbxassetid://7", dds).unwrap();
		gpu.untold_for_tests(true);
		gpu.uploaded(BUDGET - gpu.outstanding_uploads() - (2 << 20));
		assert!(!renderer.prefetch_held(&scene).whole);
		assert!(gpu.outstanding_uploads() <= BUDGET, "{} bytes outstanding", gpu.outstanding_uploads());
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		let held = renderer.prefetch_held(&scene);
		assert!(held.whole);
		assert_eq!(held.textures.iter().map(|texture| texture.bytes()).sum::<u64>(), (0..11).map(|level| (1024u64 >> level).pow(2) * 4).sum::<u64>());
	}

	/// A scene whose images are more than the cache keeps of what nothing draws gets to its first frame all the same, wherever they
	/// are drawn: those of one turn are held for the next, and the frame has nothing left to load.
	#[test]
	fn images_past_the_idle_cache_are_all_there_after_some_turns() {
		const IMAGES: usize = 8;
		type Named = Vec<(&'static str, String)>;
		let state = FixtureState::new("upload-past-the-cache");
		let (_guard, mut gpu) = browser_gpu();
		gpu.features.remove(wgpu::Features::TEXTURE_COMPRESSION_BC);
		let gpu = Arc::new(gpu);
		let uri = |index: usize| format!("rbxassetid://{}", 100 + index);
		let scene_of = |class: &str, properties: &dyn Fn(usize) -> Named, resample: u32| {
			let mut model = ModelBuilder::new("Images");
			let part = model.part(&PartSpec { name: "Part".into(), size: Vec3::splat(4.0), ..Default::default() });
			let ends = [-4.0f32, 4.0].map(|x| model.child(part, rbx_dom_weak::InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::new(x, 3.0, 0.0))))));
			for index in 0..IMAGES {
				let drawn = model.child(part, rbx_dom_weak::InstanceBuilder::new(class).with_name(format!("{index}")));
				for (name, uri) in properties(index) {
					model.set(drawn, name, Content::from_uri(uri));
				}
				if class == "Decal" {
					model.set(drawn, "ResampleMode", rbx_dom_weak::types::Enum::from_u32(resample));
				} else {
					model.set(drawn, "Attachment0", ends[0]);
					model.set(drawn, "Attachment1", ends[1]);
				}
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			// (no sun and moon, whose images only a frame loads and a cache this small lets go of)
			scene.environment.sky = Some(crate::scene::environment::Sky { celestial_bodies_shown: false, ..Default::default() });
			scene
		};
		let texture = |index: usize| vec![("TextureContent", uri(index))];
		let maps = |index: usize| ["TextureContent", "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent", "EmissiveMaskContent"].into_iter().enumerate().map(|(map, name)| (name, uri(index + map * IMAGES))).collect::<Named>();
		let packed = |index: usize| vec![("TexturePackContent", format!("rbxassetid://{}", 10 + index))];
		let scenes = [
			("beams", scene_of("Beam", &texture, 0), 1),
			("trails", scene_of("Trail", &texture, 0), 1),
			("decals", scene_of("Decal", &maps, 0), 5),
			("pixelated decals", scene_of("Decal", &maps, 1), 5),
			("packed decals", scene_of("Decal", &packed, 0), 5),
		];
		let noise = |index: usize| {
			let texels: Vec<u8> = (0..512 * 512 * 4u32).map(|byte| (byte.wrapping_mul(2_654_435_761).wrapping_add(index as u32) >> 24) as u8).collect();
			crate::output::encode_png(512, 512, &texels, true).unwrap()
		};
		let images: Vec<Vec<u8>> = (0..IMAGES * 5).map(noise).collect();
		// (on one thread, as in a browser: several would each find the same room)
		let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
		let done = || {
			gpu.untold_for_tests(false);
			gpu.wait_for(gpu.submit([])).unwrap();
			assert_eq!(gpu.outstanding_uploads(), 0);
		};
		let leave = |room: u64| {
			gpu.untold_for_tests(true);
			gpu.uploaded(BUDGET - room);
		};
		for (what, scene, each) in &scenes {
			let mut renderer = supplied_renderer(gpu.clone(), state.path());
			Arc::get_mut(&mut renderer.inner).expect("no other user of it").textures = crate::render::resources::Cache::new(1 << 20);
			for (index, image) in images.iter().enumerate() {
				renderer.assets.provide(&uri(index), image.clone()).unwrap();
			}
			for index in 0..IMAGES {
				let map = |name: &str, map: usize| format!("<{name}>{}</{name}>", 100 + index + map * IMAGES);
				let pack = format!("<texturepack_version>2</texturepack_version>{}{}{}{}{}", map("color", 0), map("normal", 1), map("metalness", 2), map("roughness", 3), map("emissive", 4));
				renderer.assets.provide(&format!("rbxassetid://{}", 10 + index), pack.into_bytes()).unwrap();
			}
			// what any frame has: the sky and its maps, the block and the detail maps
			let mut bare = scene.clone();
			(bare.beams, bare.trails) = Default::default();
			Arc::make_mut(&mut bare.parts[0]).decals.clear();
			let views = [view([7.0, 6.0, -14.0])];
			one.install(|| renderer.render_kept(&bare, &views, &ClipKept::new())).unwrap();
			assert!(!gpu.take_held_back());
			let (mut held, mut turns) = (Prefetched::default(), 0);
			while !held.whole {
				assert!(turns <= IMAGES * each / 2, "{what}: no first frame after {turns} turns, with {} images held", held.textures.len());
				done();
				// (room for two of them more than the turn before)
				leave(3 << 20);
				held = one.install(|| renderer.prefetch_held(scene));
				turns += 1;
			}
			let loaded: std::collections::HashSet<*const GpuTexture> = held.textures.iter().map(Arc::as_ptr).collect();
			assert!(turns > 2 && loaded.len() >= IMAGES * each, "{what}: {} images in {turns} turns", loaded.len());
			done();
			// (none for another image)
			leave(64 << 10);
			let (_, stats) = one.install(|| renderer.render_kept(scene, &views, &ClipKept::new())).unwrap();
			assert!(!gpu.take_held_back(), "{what}: the frame had more to load");
			assert!(!stats.missing.iter().any(|reason| reason.contains("rbxassetid://")), "{what}: {:?}", stats.missing);
			done();
		}
	}

	/// A Pixelated decal is drawn with its image and maps, or its pack's, as they are stored; any other with them as textures are.
	#[test]
	fn a_pixelated_decal_has_its_maps_as_they_are_stored() {
		let mut model = ModelBuilder::new("Decals");
		let part = model.part(&PartSpec { name: "Part".into(), ..Default::default() });
		let maps = ["TextureContent", "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent", "EmissiveMaskContent"];
		for resample in [0, 1] {
			let decal = model.child(part, rbx_dom_weak::InstanceBuilder::new("Decal").with_property("ResampleMode", rbx_dom_weak::types::Enum::from_u32(resample)));
			for (map, id) in maps.into_iter().zip(1..) {
				model.set(decal, map, Content::from_uri(format!("rbxassetid://{id}")));
			}
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let pack = texture_pack::parse(b"<texturepack_version>2</texturepack_version><color>1</color><normal>2</normal><metalness>3</metalness><roughness>4</roughness><emissive>5</emissive>").unwrap();
		for (decal, stored) in scene.parts[0].decals.iter().zip([false, true]) {
			for pack in [None, Some(&pack)] {
				let key = crate::render::decal_key(decal, pack);
				let keys: Vec<&str> = key.textures().map(|(key, _)| key).collect();
				assert_eq!(keys.iter().map(|key| downloads::key_source(key)).collect::<Vec<_>>(), [1, 2, 3, 4, 5].map(|id| format!("rbxassetid://{id}")));
				assert!(keys.iter().all(|key| key.starts_with(texels::RAW_PREFIX) == stored), "{keys:?}");
			}
		}
	}

	/// Trusses of 2, 4 … 512 studs in one turn: a mesh each, all of them within the budget.
	#[test]
	fn a_truss_of_every_length_stays_within_the_budget() {
		let state = FixtureState::new("upload-trusses");
		let _alone = UPLOADS.write().unwrap_or_else(std::sync::PoisonError::into_inner);
		let gpu = Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		gpu.never_wait_for_tests();
		let renderer = supplied_renderer(gpu.clone(), state.path());
		let truss = |segments: u32| shaped(Vec3::new(2.0, segments as f32 * 2.0, 2.0), Geometry::Truss { style: 0 });
		let scene = Scene { parts: (1..=256).map(|segments| Arc::new(truss(segments))).collect(), ..Default::default() };
		gpu.untold_for_tests(true);
		gpu.uploaded(BUDGET - gpu.outstanding_uploads() - (8 << 20));
		// (on one thread, as in a browser: several would each find the same room)
		let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
		let mut held = one.install(|| renderer.prefetch_held(&scene));
		assert!(!held.whole && held.meshes.len() > 1 && held.meshes.len() < 256, "{} meshes in the first turn", held.meshes.len());
		assert!(gpu.outstanding_uploads() <= BUDGET);
		gpu.untold_for_tests(false);
		for turn in 0.. {
			assert!(turn < 100, "it never gets to the end");
			gpu.wait_for(gpu.submit([])).unwrap();
			held = one.install(|| renderer.prefetch_held(&scene));
			assert!(gpu.outstanding_uploads() <= BUDGET);
			if held.whole {
				break;
			}
		}
		assert_eq!(held.meshes.len(), 256);
	}

	/// Work done as a browser does it, on one thread: several would each find the same room.
	fn on_one_thread<T: Send>(work: impl FnOnce() -> T + Send) -> T {
		rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap().install(work)
	}

	/// `count` parts of `class`, each made its own by `set`.
	fn copies(class: &'static str, count: usize, set: impl Fn(&mut ModelBuilder, rbx_dom_weak::types::Ref, usize)) -> Scene {
		let mut model = ModelBuilder::new("Copies");
		for copy in 0..count {
			let part = model.part(&PartSpec { class, name: format!("{copy}"), cframe: Affine3A::from_translation(Vec3::X * copy as f32), size: Vec3::splat(2.0), ..Default::default() });
			set(&mut model, part, copy);
		}
		crate::scene::extract::extract(&model.into_document())
	}

	/// Trusses of a style and a length of their own, from `first` on.
	fn unlike_trusses(count: usize, first: usize) -> Scene {
		copies("TrussPart", count, |model, part, copy| {
			model.set(part, "Style", rbx_dom_weak::types::Enum::from_u32((first + copy) as u32));
			model.set(part, "Size", rbx_dom_weak::types::Vector3::new(2.0, (first + copy + 100) as f32 * 2.0, 2.0));
		})
	}

	/// Unions of one mesh, a bumpy sheet, each with a SmoothingAngle of its own.
	fn unlike_unions(count: usize) -> Scene {
		const SIDE: u32 = 24;
		let corners = || (0..SIDE * SIDE).map(|corner| (corner % SIDE, corner / SIDE));
		let floats = |values: [f32; 3]| values.into_iter().flat_map(f32::to_le_bytes);
		let mut data = b"RENGMESH".to_vec();
		data.extend([1, SIDE * SIDE, (SIDE - 1) * (SIDE - 1) * 2].into_iter().flat_map(u32::to_le_bytes));
		data.extend(corners().flat_map(|(x, y)| floats([x as f32 / SIDE as f32, y as f32 / SIDE as f32, (x * y % 3) as f32 * 0.1])));
		data.extend(corners().flat_map(|_| floats([0.0, 0.0, 1.0])));
		data.extend([200, 200, 200, 255].repeat((SIDE * SIDE) as usize));
		data.extend(vec![0; (SIDE * SIDE) as usize]);
		data.extend(corners().filter(|(x, y)| x + 1 < SIDE && y + 1 < SIDE).flat_map(|(x, y)| [0, 1, SIDE + 1, 0, SIDE + 1, SIDE].map(|step| y * SIDE + x + step)).flat_map(u32::to_le_bytes));
		copies("UnionOperation", count, |model, part, copy| {
			model.set(part, "MeshData", rbx_dom_weak::types::BinaryString::from(data.clone()));
			model.set(part, "InitialSize", rbx_dom_weak::types::Vector3::new(1.0, 1.0, 1.0));
			model.set(part, "SmoothingAngle", (copy + 1) as f32);
		})
	}

	/// MeshParts of the skinned mesh `rbxassetid://42` ([`skinned_quad`]), each with its bone turned by an angle of its own.
	fn unlike_poses(count: usize) -> Scene {
		poses_of(count, |_| "rbxassetid://42".into())
	}

	/// [`unlike_poses`], each of the mesh `mesh` names for it.
	fn poses_of(count: usize, mesh: impl Fn(usize) -> String) -> Scene {
		copies("MeshPart", count, |model, part, copy| {
			model.set(part, "MeshContent", Content::from_uri(mesh(copy)));
			model.set(part, "InitialSize", rbx_dom_weak::types::Vector3::new(2.0, 2.0, 2.0));
			model.set(part, "HasSkinnedMesh", true);
			let bone = |name: &str, frame: Affine3A| rbx_dom_weak::InstanceBuilder::new("Bone").with_name(name).with_property("CFrame", crate::scene::build::cframe(frame));
			let root = model.child(part, bone("Root", Affine3A::IDENTITY));
			model.child(root, bone("Child", Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_z((copy + 1) as f32 * 0.1)));
		})
	}

	/// A mesh of a quad with two bones, Root and Child, that follows Child.
	fn skinned_quad() -> Vec<u8> {
		let floats = |values: &[f32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let words = |values: &[u32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let shorts = |values: &[u16]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let names = b"Root\0Child\0";
		let mut mesh = b"version 4.01\n".to_vec();
		// the header: its bytes, what made it; vertices, faces; levels, bones; the names' bytes; subsets, and the levels of full detail
		mesh.extend([shorts(&[24, 3]), words(&[4, 4]), shorts(&[0, 2]), words(&[names.len() as u32]), shorts(&[1]), vec![1, 0]].concat());
		for corner in [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]] {
			mesh.extend(floats(&[corner[0], corner[1], 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
			mesh.extend([254, 127, 127, 254, 255, 255, 255, 255]);
		}
		mesh.extend([0, 0, 0, 0, 255, 0, 0, 0].repeat(4));
		mesh.extend(words(&[0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0]));
		for (name, parent, up) in [(0, u16::MAX, 0.0), (5, 0, 1.0)] {
			mesh.extend([words(&[name]), shorts(&[parent, u16::MAX]), floats(&[2.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, up, 0.0])].concat());
		}
		mesh.extend(names);
		mesh.extend(words(&[0, 4, 0, 4, 2]));
		mesh.extend(shorts(&[&[1, 0][..], &[u16::MAX; 24]].concat()));
		mesh
	}

	/// A small file can have meshes made for it without end: a truss of every kind, a union smoothed at every angle, a skinned
	/// mesh in every pose. Those there is no memory for on the GPU are left out of the frame, which says so, and all of it is
	/// free again for the next scene.
	#[test]
	fn meshes_made_without_end_stop_at_what_the_gpu_may_hold() {
		const COPIES: usize = 12;
		let state = FixtureState::new("held-meshes");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		renderer.assets.provide("rbxassetid://42", skinned_quad()).unwrap();
		let views = [view([7.0, 6.0, -14.0])];
		let frame = |scene: &Scene| on_one_thread(|| renderer.render_kept(scene, &views, &ClipKept::new())).unwrap();
		let let_go = || {
			renderer.forget_failures();
			renderer.release_assets();
		};
		// (what every frame has is there before and stays: the sky, its sun and moon, and what all of them are made of)
		let plain = copies("Part", 1, |_, _, _| {});
		let _sky = renderer.environment(&plain, &mut Vec::new(), &mut 0);
		let _bodies = ["sun", "moon"].map(|body| renderer.load_whole(&format!("rbxasset://sky/{body}.jpg"), TextureUse::Color).unwrap());
		let _plastic = on_one_thread(|| renderer.prefetch_held(&plain));
		let (_, stats) = frame(&plain);
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		let_go();
		let base = gpu.held_bytes();
		for what in ["trusses", "unions", "poses"] {
			let unlike = |count: usize| match what {
				"trusses" => unlike_trusses(count, 0),
				"unions" => unlike_unions(count),
				_ => unlike_poses(count),
			};
			let scene = unlike(COPIES);
			let all = on_one_thread(|| renderer.prefetch_held(&scene));
			let takes = gpu.held_bytes() - base;
			let sizes: std::collections::HashMap<*const GpuMesh, u64> = all.meshes.iter().map(|mesh| (Arc::as_ptr(mesh), mesh.bytes)).collect();
			// (the poses' own mesh is held beside them)
			let made_from = usize::from(what == "poses");
			assert!(all.whole && sizes.len() == COPIES + made_from, "{what}: {} meshes", sizes.len());
			assert!(takes >= sizes.values().sum::<u64>(), "{what}: {takes} bytes counted");
			// (a pose draws with its mesh's indices, which nobody else holds)
			renderer.release_assets();
			assert_eq!(gpu.held_bytes() - base, takes, "{what}: freed while they are held");
			let (whole, stats) = frame(&scene);
			assert!(stats.missing.is_empty(), "{what}: {:?}", stats.missing);
			drop(all);
			let_go();
			assert_eq!(gpu.held_bytes(), base, "{what}: held by nothing");

			let most = base + takes / 3;
			gpu.hold_at_most_for_tests(most);
			let held = on_one_thread(|| renderer.prefetch_held(&scene));
			assert!(held.whole && gpu.held_bytes() > base && gpu.held_bytes() <= most, "{what}: {} of {most} bytes held", gpu.held_bytes());
			let tried = || renderer.meshes.misses.load(std::sync::atomic::Ordering::Relaxed);
			let before = tried();
			let (some, stats) = frame(&scene);
			assert!(gpu.held_bytes() <= most, "{what}: the frame took more");
			assert_eq!(tried(), before, "{what}: made again only to be refused");
			let left_out = stats.missing.iter().filter(|reason| reason.contains("at most in a browser")).count();
			assert!((COPIES / 2..COPIES).contains(&left_out) && left_out == stats.missing.len(), "{what}: {:?}", stats.missing);
			assert!(some[0].rgba.len() == whole[0].rgba.len() && some[0].rgba != whole[0].rgba, "{what}: the same with and without them");
			drop(held);
			let_go();
			assert_eq!(gpu.held_bytes(), base, "{what}: held by nothing");
			let (again, stats) = frame(&unlike(1));
			assert!(stats.missing.is_empty() && !again.is_empty(), "after the {what}: {:?}", stats.missing);
			let_go();
			gpu.hold_at_most_for_tests(u64::MAX);
		}
	}

	/// A scene of posed skinned meshes that take more turns than one, with a cache that keeps no mesh nothing draws, gets to its
	/// first frame all the same: the mesh a pose is made from is held beside it, not uploaded again every turn.
	#[test]
	fn posed_meshes_past_the_idle_cache_are_all_there_after_some_turns() {
		const MESHES: usize = 12;
		let state = FixtureState::new("upload-poses");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let uri = |index: usize| format!("rbxassetid://{}", 200 + index);
		let small_cache = || {
			let mut renderer = supplied_renderer(gpu.clone(), state.path());
			Arc::get_mut(&mut renderer.inner).expect("no other user of it").meshes = crate::render::resources::Cache::new(1);
			for index in 0..MESHES {
				renderer.assets.provide(&uri(index), skinned_quad()).unwrap();
			}
			// what any frame has: the parts' material
			drop(on_one_thread(|| renderer.prefetch_held(&copies("Part", 1, |_, _, _| {}))));
			renderer
		};
		let scene = poses_of(MESHES, uri);
		let done = || {
			gpu.untold_for_tests(false);
			gpu.wait_for(gpu.submit([])).unwrap();
			assert_eq!(gpu.outstanding_uploads(), 0);
		};
		let leave = |room: u64| {
			gpu.untold_for_tests(true);
			gpu.uploaded(BUDGET - room);
		};
		// (what all of it takes, in one turn)
		let takes = {
			let renderer = small_cache();
			done();
			gpu.untold_for_tests(true);
			let held = on_one_thread(|| renderer.prefetch_held(&scene));
			assert!(held.whole && held.meshes.len() == 2 * MESHES, "{} meshes", held.meshes.len());
			gpu.outstanding_uploads()
		};
		assert!(takes > 0);
		let renderer = small_cache();
		let (mut held, mut turns) = (Prefetched::default(), 0);
		while !held.whole {
			assert!(turns < MESHES, "no first frame after {turns} turns, with {} meshes held", held.meshes.len());
			done();
			leave(takes / 4);
			held = on_one_thread(|| renderer.prefetch_held(&scene));
			turns += 1;
		}
		assert!(turns > 2, "{turns} turns");
		done();
		let tried = || renderer.meshes.misses.load(std::sync::atomic::Ordering::Relaxed);
		let before = tried();
		let (_, stats) = on_one_thread(|| renderer.render_kept(&scene, &[view([7.0, 6.0, -14.0])], &ClipKept::new())).unwrap();
		assert!(!gpu.take_held_back() && !stats.missing.iter().any(|reason| reason.contains("rbxassetid://")), "{:?}", stats.missing);
		assert_eq!(tried(), before, "a mesh loaded again for the frame");
	}

	/// What the caches keep of a scene no longer drawn makes room for the one that is.
	#[test]
	fn what_nothing_draws_with_gives_way_on_a_full_gpu() {
		let state = FixtureState::new("held-idle");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		drop(on_one_thread(|| renderer.prefetch_held(&unlike_trusses(6, 0))));
		let most = gpu.held_bytes() + (64 << 10);
		gpu.hold_at_most_for_tests(most);
		let other = unlike_trusses(5, 6);
		let held = on_one_thread(|| renderer.prefetch_held(&other));
		assert!(held.whole && held.meshes.len() == 5, "{} meshes", held.meshes.len());
		assert!(gpu.held_bytes() <= most);
		// and what is drawn does not: it is there still, and not made again
		let first: Vec<*const GpuMesh> = held.meshes.iter().map(Arc::as_ptr).collect();
		let more = on_one_thread(|| renderer.prefetch_held(&unlike_trusses(11, 0)));
		assert!(more.whole && more.meshes.len() < 11 && gpu.held_bytes() <= most);
		let again = on_one_thread(|| renderer.prefetch_held(&other));
		assert_eq!(again.meshes.iter().map(Arc::as_ptr).collect::<Vec<_>>(), first);
	}

	/// All that goes up to the GPU for a scene is counted as held there, and nothing of it once the scene is gone.
	#[test]
	fn what_goes_up_to_the_gpu_is_held_there() {
		let state = FixtureState::new("held-all");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		renderer.assets.provide("rbxassetid://42", skinned_quad()).unwrap();
		let mut scene = card(&renderer);
		for other in [unlike_trusses(1, 0), unlike_unions(1), unlike_poses(1)] {
			scene.parts.extend(other.parts);
		}
		scene.parts.push(Arc::new(shaped(Vec3::ONE, Geometry::Collision { mesh: Arc::new(crate::scene::collision::Triangles { positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], normals: vec![[0.0, 0.0, 1.0]; 3], colors: Vec::new(), indices: vec![0, 1, 2], hulls: 1, ..Default::default() }), key: 9, initial_size: Vec3::ONE })));
		gpu.untold_for_tests(true);
		let (before, sent) = (gpu.held_bytes(), gpu.outstanding_uploads());
		let loaded = on_one_thread(|| renderer.prefetch_held(&scene));
		let maps = renderer.environment(&scene, &mut Vec::new(), &mut 0);
		let detail = renderer.draw_detail_maps(&mut Vec::new());
		assert!(loaded.whole && maps.images.is_some() && detail.is_some());
		assert_eq!(gpu.held_bytes() - before, gpu.outstanding_uploads() - sent);
		let (held, sent) = (gpu.held_bytes(), gpu.outstanding_uploads());
		let clouds = clouds::load(&gpu, &renderer.assets).unwrap();
		assert!(gpu.held_bytes() - held >= gpu.outstanding_uploads() - sent && gpu.held_bytes() > held);
		drop((loaded, maps, detail, clouds));
		renderer.assets.forget_provided();
		renderer.forget_failures();
		renderer.release_assets();
		assert!((1 << 20..2 << 20).contains(&(gpu.held_bytes() - before)), "the detail maps alone are kept: {} bytes", gpu.held_bytes() - before);
		// an image refused is said like any other that is missing
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		let scene = card(&renderer);
		gpu.hold_at_most_for_tests(gpu.held_bytes() + (1 << 20));
		let (_, stats) = on_one_thread(|| renderer.render_kept(&scene, &[view([7.0, 6.0, -14.0])], &ClipKept::new())).unwrap();
		assert!(stats.missing.iter().any(|reason| reason.contains("rbxassetid://7") && reason.contains("at most in a browser")), "{:?}", stats.missing);
	}

	/// A GPU with room for nothing more still has a frame drawn, which says what it lacks of what r-object makes itself.
	#[test]
	fn a_frame_on_a_full_gpu_says_what_it_lacks() {
		let state = FixtureState::new("held-full");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		let mut scene = copies("Part", 1, |model, part, _| model.set(part, "Material", rbx_dom_weak::types::Enum::from_u32(256)));
		scene.materials.use_2022 = false;
		scene.environment.clouds = Some(crate::scene::environment::Clouds { cover: 0.5, density: 0.7, color: Vec3::ONE });
		let views = [view([7.0, 6.0, -14.0])];
		let frame = || on_one_thread(|| renderer.render_kept(&scene, &views, &ClipKept::new())).unwrap();
		gpu.hold_at_most_for_tests(gpu.held_bytes());
		let (images, stats) = frame();
		assert_eq!(images.len(), 1);
		for (start, end) in [("rbxasset://", "at most in a browser"), ("detail normal maps: ", "at most in a browser"), ("Terrain Clouds: ", "at most in a browser"), ("", "at most in a browser (using a gradient sky)")] {
			assert!(stats.missing.iter().any(|reason| reason.starts_with(start) && reason.ends_with(end)), "{start}: {:?}", stats.missing);
		}
		gpu.hold_at_most_for_tests(u64::MAX);
		renderer.forget_failures();
		assert_eq!(frame().1.missing, Vec::<String>::new());
	}

	/// Six small images can be six vast ones once stretched to one size: 8192 x 1 and 1 x 8192 to 4096 x 4096 each. A browser
	/// draws the default sky then, and every frame says so; elsewhere the sky is the scene's as ever.
	#[test]
	fn a_sky_too_large_for_a_browser_gives_way_to_the_default_one() {
		let sizes = [(8192, 1), (1, 8192), (1, 1), (1, 1), (1, 1), (1, 1)];
		assert_eq!(crate::render::in_light::shared_sky_size(&sizes), (4096, 4096));
		assert_eq!(crate::render::in_light::sky_stretch_bytes(&sizes, 4096, 4096), 8 * 4096 * 4096 * 4);
		assert_eq!(crate::render::in_light::sky_stretch_bytes(&[(4096, 4096); 6], 4096, 4096), 2 * 4096 * 4096 * 4, "images of one size are not stretched");
		let state = FixtureState::new("sky-vast");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu, state.path());
		let mut sky = crate::scene::environment::Sky::default();
		let mut give = |sizes: &[(u32, u32)], from: usize| {
			for (index, (width, height)) in sizes.iter().enumerate() {
				sky.skybox[index] = format!("rbxassetid://{}", from + index);
				let image = crate::output::encode_png(*width, *height, &[250, 20, 20, 255].repeat((width * height) as usize), true).unwrap();
				renderer.assets.provide(&sky.skybox[index], image).unwrap();
			}
			let mut scene = Scene::default();
			scene.environment.sky = Some(sky.clone());
			scene
		};
		let sky_of = |scene: &Scene| {
			let mut missing = Vec::new();
			let maps = renderer.environment(scene, &mut missing, &mut 0);
			(maps.cube, maps.images.is_some(), missing)
		};
		let (default, ..) = sky_of(&Scene::default());
		let vast = give(&sizes, 60);
		for frame in 0..2 {
			let (cube, images, missing) = sky_of(&vast);
			assert!(images && cube == default, "frame {frame}: not the default sky: {images} {cube:?} {default:?} {missing:?}");
			assert!(matches!(&missing[..], [reason] if reason.contains("512 MB") && reason.contains("using the default sky")), "frame {frame}: {missing:?}");
		}
		let (cube, images, missing) = sky_of(&give(&[(64, 1), (1, 64), (1, 1), (1, 1), (1, 1), (1, 1)], 80));
		assert!(images && missing.is_empty() && cube != default, "{missing:?}");
	}

	/// Where nothing can wait for the GPU, as in a browser, a texture that would take the uploads it has yet to do past the
	/// budget is not written, and is not remembered as one that failed: once the GPU has done some, the same call loads it.
	#[test]
	fn a_scene_past_the_upload_budget_is_loaded_in_turns() {
		let state = FixtureState::new("upload-turns");
		let (_guard, gpu) = browser_gpu();
		let gpu = Arc::new(gpu);
		let renderer = supplied_renderer(gpu.clone(), state.path());
		let scene = card(&renderer);
		gpu.untold_for_tests(true);
		// (all of the budget but 128 KB, which the block's mesh fits in and no 1024 x 1024 texture)
		gpu.uploaded(BUDGET - gpu.outstanding_uploads() - (128 << 10));
		for turn in ["first", "second"] {
			assert!(!renderer.prefetch_held(&scene).whole, "the {turn} turn wrote past what the GPU has yet to do");
			assert!(gpu.outstanding_uploads() <= BUDGET, "{} bytes outstanding", gpu.outstanding_uploads());
		}
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		let rest = renderer.prefetch_held(&scene);
		assert!(rest.whole, "the rest goes up once there is room");
		let (_, stats) = renderer.render_kept(&scene, &[view([7.0, 6.0, -14.0])], &ClipKept::new()).unwrap();
		assert!(!stats.missing.iter().any(|reason| reason.contains("rbxassetid://7")), "{:?}", stats.missing);
	}

	/// A live view's frame the GPU has no room for (past R_OBJECT_GPU_ROOM_PERCENT of its budget) draws what fits, as a
	/// Roblox client goes on drawing: the mesh it could not load is left out, said among the frame's missing assets and
	/// counted, and the frames after it draw too. A render of the same scene, a batch's, still fails (the guard against
	/// a job taking the machine's memory), and so does a live frame under `R_OBJECT_LIVE_GPU_ROOM=fail`.
	#[test]
	fn a_live_frame_the_gpu_has_no_room_for_draws_what_fits() {
		let state = FixtureState::new("live-room");
		let renderer = warmed(state.path());
		let mesh = state.path().join("quad.mesh");
		std::fs::write(&mesh, super::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
		let uri = file_uri(&mesh);
		let scene = |with_mesh: bool| {
			let mut model = ModelBuilder::new("Yard");
			let part = |name: &str, at: Vec3, size: Vec3| PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, ..Default::default() };
			model.part(&part("Floor", Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0)));
			model.part(&part("Block", Vec3::new(-4.0, 1.0, 2.0), Vec3::new(2.0, 2.0, 2.0)));
			if with_mesh {
				let card = model.part(&PartSpec { class: "MeshPart", ..part("Card", Vec3::new(4.0, 2.0, 0.0), Vec3::new(4.0, 4.0, 0.2)) });
				model.set(card, "MeshContent", Content::from_uri(&uri));
				model.set(card, "InitialSize", Vector3::new(4.0, 4.0, 0.2));
			}
			crate::scene::extract::extract(&model.into_document())
		};
		let views = [view([0.0, 6.0, -14.0])];
		let kept = ClipKept::live();
		let (_, stats) = renderer.render_kept(&scene(false), &views, &kept).expect("a live frame with room");
		assert_eq!(stats.room_refused, 0);
		renderer.refuse_room_for_tests(true);
		let full = |reasons: &[String]| reasons.iter().any(|reason| reason.contains(GPU_FULL));
		let (images, stats) = renderer.render_kept(&scene(true), &views, &kept).expect("a live frame the GPU has no room for, drawn without what it refused");
		assert!(full(&stats.missing), "the refusal is said: {:?}", stats.missing);
		assert!(stats.room_refused > 0);
		assert!(images[0].texture.is_some() || !images[0].rgba.is_empty(), "the frame is drawn");
		renderer.render_kept(&scene(true), &views, &kept).expect("the frames after it draw too");
		let Err(error) = renderer.render(&scene(true), &views) else { panic!("a render the GPU has no room for fails") };
		assert!(format!("{error:#}").contains(GPU_FULL), "{error:#}");
		let failing = ClipKept::live().room_degrading(false);
		let Err(error) = renderer.render_kept(&scene(true), &views, &failing) else { panic!("R_OBJECT_LIVE_GPU_ROOM=fail: a live frame fails as before") };
		assert!(format!("{error:#}").contains(GPU_FULL), "{error:#}");
		renderer.refuse_room_for_tests(false);
	}

	fn assert_fresh(state: &std::path::Path, scene: &Scene, views: &[ViewRequest], (images, missing): (&[ViewImage], &[String]), label: &str) {
		let (fresh, stats) = renderer(state).render(scene, views).unwrap();
		assert!(images.iter().zip(&fresh).all(|(image, fresh)| image.rgba == fresh.rgba), "{label}: other pixels than a fresh renderer's");
		assert_eq!(missing, stats.missing, "{label}: other failures than a fresh renderer reports");
	}

	/// A scene drawn again from another camera takes its preparation from the render before, also when
	/// some of its loads failed (reported again, as a fresh preparation reports them; until they are
	/// retried: prepared::retry_tests), and an edited one from its second preparation on; every render
	/// draws and reports what a fresh renderer does.
	///
	/// The renders follow each other and are compared with fresh renderers' after: the preparation stands
	/// for a fresh one only until the failed loads are retried, 30 s after the first render met them, and a
	/// renderer takes longer than that to start on CI's software adapter (its pipelines are compiled on the
	/// CPU), so one started between two renders had the second prepare the scene again.
	#[test]
	fn a_scene_drawn_from_a_moving_camera_reuses_its_preparation_through_failed_loads() {
		let state = FixtureState::new("camera-reuse");
		let renderer = warmed(state.path());
		let scene = scene();
		let mut edited = scene.clone();
		Arc::make_mut(&mut edited.parts[2]).cframe.translation.y += 1.5;
		let mut drawn = Vec::new();
		let started = std::time::Instant::now();
		let first_views = vec![view([14.0, 9.0, -16.0])];
		let (first, first_stats) = renderer.render(&scene, &first_views).unwrap();
		assert!(!first_stats.geometry_reused);
		assert!(first_stats.missing.iter().any(|reason| reason.contains("4040404")) && first_stats.missing.iter().any(|reason| reason.contains("5050505")), "the failed loads: {:?}", first_stats.missing);
		drawn.push((&scene, first_views, (first, first_stats.missing.clone()), "the first render".to_string()));
		for (index, eye) in [[-12.0, 7.0, -18.0], [0.0, 14.0, -20.0], [18.0, 5.0, 6.0]].into_iter().enumerate() {
			let views = vec![view(eye), view([eye[2], eye[1], eye[0]])];
			let (images, stats) = renderer.render(&scene, &views).unwrap();
			assert!(stats.geometry_reused, "camera {index}: the preparation kept from the render before ({:.1} s after the first)", started.elapsed().as_secs_f32());
			assert_eq!(stats.missing, first_stats.missing, "camera {index}: the same failures reported");
			drawn.push((&scene, views, (images, stats.missing), format!("camera {index}")));
		}
		// an edited scene is prepared again, then kept once it is drawn again unchanged (its failed parts
		// are prepared anew each time it is prepared, which made it a moving scene for good)
		let mut reused = Vec::new();
		for (index, eye) in [[10.0, 9.0, -14.0], [-9.0, 9.0, -14.0], [0.0, 12.0, -18.0], [6.0, 6.0, -12.0]].into_iter().enumerate() {
			let views = vec![view(eye)];
			let (images, stats) = renderer.render(&edited, &views).unwrap();
			assert_eq!(stats.missing, first_stats.missing);
			reused.push(stats.geometry_reused);
			drawn.push((&edited, views, (images, stats.missing), format!("the edited scene, render {index}")));
		}
		assert_eq!(reused, [false, false, true, true], "the edited scene kept from its second preparation ({:.1} s after the first render)", started.elapsed().as_secs_f32());
		for (scene, views, (images, missing), label) in &drawn {
			assert_fresh(state.path(), scene, views, (images, missing), label);
		}
	}

	/// A render reports each failed load once, however many views it draws. Each view loads the sun's
	/// texture for itself.
	#[test]
	fn a_render_reports_each_failure_once_however_many_views_it_draws() {
		let state = FixtureState::new("failures-once");
		let renderer = renderer(state.path());
		let mut scene = scene();
		scene.environment.sky = Some(crate::scene::environment::Sky { sun_texture: "rbxasset://sky/no-such-sun.jpg".into(), ..Default::default() });
		let views = [[14.0, 9.0, -16.0], [-12.0, 7.0, -18.0], [0.0, 14.0, -20.0]].map(view);
		let (_, three) = renderer.render(&scene, &views).unwrap();
		let sun = three.missing.iter().filter(|reason| reason.contains("sky/no-such-sun.jpg")).count();
		assert_eq!(sun, 1, "the sun's texture reported missing once: {:?}", three.missing);
		let (_, one) = renderer.render(&scene, &views[..1]).unwrap();
		assert_eq!(three.missing, one.missing, "three views report what one does");
	}

	/// Shadowed local lights' maps take their layers in the scene's order, so cameras that reach the
	/// same lights draw with the same maps whichever is nearest; they draw what a fresh renderer draws.
	///
	/// The renders follow each other and are compared with fresh renderers' after: maps are kept once seen
	/// twice within 30 s, which a renderer started between the two renders outlasted on CI.
	///
	/// A PointLight's shadow is blurred by its size on the picture ([`point_shadow_spread`]), so two cameras share its maps
	/// only where they see it at the same step: the lamps reach 30 studs, which both cameras see between half and 1.5 times
	/// the half height of their view (0.60, 0.78 and 1.08). At 16 each saw its nearest lamp past a half and the other two
	/// under it, so the two outer lamps took other steps from each camera and each camera's maps were its own.
	#[test]
	fn cameras_reaching_the_same_lights_share_their_shadow_maps() {
		let state = FixtureState::new("camera-shadows");
		let renderer = warmed(state.path());
		let mut model = ModelBuilder::new("Hall");
		let part = |name: &str, at: Vec3, size: Vec3| PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, ..Default::default() };
		model.part(&part("Floor", Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 30.0)));
		for (index, x) in [-20.0f32, 0.0, 20.0].into_iter().enumerate() {
			model.part(&part(&format!("Pillar{index}"), Vec3::new(x + 3.0, 2.0, 2.0), Vec3::new(1.0, 4.0, 1.0)));
			let lamp = model.part(&PartSpec { cast_shadow: false, ..part(&format!("Lamp{index}"), Vec3::new(x, 6.0, 0.0), Vec3::splat(0.5)) });
			model.child(lamp, InstanceBuilder::new("PointLight").with_property("Shadows", true).with_property("Range", 30.0f32).with_property("Brightness", 3.0f32));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		// no sun: its cascades follow the camera
		scene.environment.global_shadows = false;
		scene.environment.clock_time = 0.0;
		let (left, right) = (view([-45.0, 14.0, -30.0]), view([45.0, 14.0, -30.0]));
		let mut drawn = Vec::new();
		for (round, request) in [&left, &right, &left, &right].into_iter().enumerate() {
			let (images, stats) = renderer.render(&scene, std::slice::from_ref(request)).unwrap();
			if round == 1 {
				assert_eq!(renderer.shadows.stats().0, 1, "the second camera's maps are the first's, kept once seen twice");
			}
			drawn.push((request, (images, stats.missing)));
		}
		for (round, (request, (images, missing))) in drawn.iter().enumerate() {
			assert_fresh(state.path(), &scene, std::slice::from_ref(*request), (images, missing), &format!("render {round}"));
		}
	}

	/// Direct renderer wiring: `load_mesh` on an offline view must isolate its failure from the shared online cache.
	#[test]
	fn offline_load_mesh_does_not_poison_online_failure_cache() {
		let state = FixtureState::new("offline-mesh-wiring");
		let gpu = crate::render::test_gpu();
		let config = r_object_assets::AssetConfig { offline: false, store: None, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let online_assets = r_object_assets::Assets::new(config);
		let online = Renderer::new(gpu, online_assets.clone()).expect("a renderer");
		let offline = online.with_assets(online_assets.with_offline(true));
		assert!(offline.load_mesh("rbxassetid://8080808").is_err());
		assert_eq!(online.meshes.failures_for(false), (None, 0), "offline load_mesh miss poisoned online failure cache");
		assert!(online.meshes.failures_for(true).0.is_some(), "offline load_mesh miss should be remembered for offline callers");
	}

	/// An offline fallback (a `SurfaceAppearance.TexturePack` that isn't cached, reported in `stats.missing`) must neither publish shared `PreparedPart`s nor cache a
	/// non-`offline_only` `PreparedGeometry`, while still letting repeat offline views reuse it.
	#[test]
	fn silent_offline_pack_fallback_does_not_poison_online_preparations() {
		let state = FixtureState::new("silent-pack-fallback");
		let gpu = crate::render::test_gpu();
		let config = r_object_assets::AssetConfig { offline: false, store: None, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let online_assets = r_object_assets::Assets::new(config);
		let online = Renderer::new(gpu, online_assets.clone()).expect("a renderer");
		let offline = online.with_assets(online_assets.with_offline(true));
		let mut model = ModelBuilder::new("SilentPack");
		model.part(&PartSpec { name: "Block".into(), size: Vec3::splat(4.0), ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		Arc::make_mut(&mut scene.parts[0]).surface_appearance = Some(crate::scene::SurfaceAppearance { texture_pack: Some("rbxassetid://9090909".into()), emissive_strength: 0.0, ..Default::default() });
		let request = view([8.0, 6.0, -10.0]);
		let (_, first) = offline.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(first.missing.iter().any(|m| m.contains("9090909")), "the pack reported: {:?}", first.missing);
		let key = super::scene_key(&scene).unwrap();
		assert!(online.preparations.get(&key, online.dropped_failures(false), false).is_none(), "silent offline pack fallback poisoned online Preparations");
		assert_eq!(online.preparations.part_stats().0, 0, "silent offline pack fallback published shared PreparedParts");
		let (_, second) = offline.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(second.geometry_reused, "offline view should still reuse its isolated offline_only preparation");
	}

	/// A clip frame prepared on an offline view that hit a fallback (an uncached `TexturePack`, reported) must NOT mark its parts reusable in `ClipKept`, so
	/// subsequent frames re-prepare instead of carrying the fallback forward.
	#[test]
	fn silent_offline_pack_fallback_is_not_reusable_across_clip_frames() {
		let state = FixtureState::new("silent-pack-clip-reusable");
		let gpu = crate::render::test_gpu();
		let config = r_object_assets::AssetConfig { offline: false, store: None, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let online_assets = r_object_assets::Assets::new(config);
		let online = Renderer::new(gpu, online_assets.clone()).expect("a renderer");
		let offline = online.with_assets(online_assets.with_offline(true));
		let build_scene = |mover_x: f32| {
			let mut model = ModelBuilder::new("SilentPackClip");
			model.part(&PartSpec { name: "Block".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 2.0, 0.0)), size: Vec3::splat(4.0), ..Default::default() });
			model.part(&PartSpec { name: "Mover".into(), cframe: Affine3A::from_translation(Vec3::new(mover_x, 2.0, 0.0)), size: Vec3::splat(2.0), ..Default::default() });
			let mut scene = crate::scene::extract::extract(&model.into_document());
			Arc::make_mut(&mut scene.parts[0]).surface_appearance = Some(crate::scene::SurfaceAppearance { texture_pack: Some("rbxassetid://9090910".into()), emissive_strength: 0.0, ..Default::default() });
			scene
		};
		let request = view([8.0, 6.0, -14.0]);
		let kept = super::ClipKept::new();
		let scene0 = build_scene(0.0);
		let sky0 = offline.prepare_environment(&scene0);
		let (mut views0, mut stats0) = offline.submit_frame(&scene0, std::slice::from_ref(&request), sky0, None, Default::default(), None, Some((&kept, false))).unwrap();
		views0.pop().unwrap().finish(&mut stats0).unwrap();
		assert!(stats0.missing.iter().any(|m| m.contains("9090910")), "the pack reported: {:?}", stats0.missing);
		let key0 = super::scene_key(&scene0).unwrap();
		let flags = vec![0u8; scene0.parts.len()];
		assert!(
			!kept.geometry.last.lock().as_ref().expect("clip keeps last frame").same_part(0, &key0, &flags, true),
			"silent offline fallback part must not be marked reusable in ClipKept"
		);
		// Frame 1 moves part 1 while part 0 stays identical: because part 0 was not marked reusable,
		// all parts are prepared anew (`moving == false`), not patched from frame 0's fallback.
		let scene1 = build_scene(5.0);
		let sky1 = offline.prepare_environment(&scene1);
		let (mut views1, mut stats1) = offline.submit_frame(&scene1, std::slice::from_ref(&request), sky1, None, Default::default(), None, Some((&kept, false))).unwrap();
		views1.pop().unwrap().finish(&mut stats1).unwrap();
		assert!(
			!kept.geometry.last.lock().as_ref().expect("clip keeps last frame").moving,
			"frame 1 reused silent-fallback part 0 from ClipKept instead of re-preparing it"
		);
	}

	/// Many parts sharing an unavailable offline SurfaceAppearance texture check that texture once per
	/// prepare batch rather than once per part, while reporting every part's flat-grey fallback in order.
	#[test]
	fn offline_playable_deduplicates_failed_surface_appearance_checks() {
		let state = FixtureState::new("offline-playable-dedup");
		let config = r_object_assets::AssetConfig { offline: false, store: None, studio_content: Some(state.path().join("no-studio")), ..r_object_assets::AssetConfig::new(state.path()) };
		let online_assets = r_object_assets::Assets::new(config);
		let online = Renderer::new(crate::render::test_gpu(), online_assets.clone()).expect("a renderer");
		let renderer = online.with_assets(online_assets.with_offline(true));
		let make_scene = |count: usize| {
			let mut model = ModelBuilder::new("Grass");
			for i in 0..count {
				model.part(&PartSpec { name: format!("Card{i}"), cframe: Affine3A::from_translation(Vec3::new(i as f32 * 0.5, 1.0, 0.0)), size: Vec3::splat(1.0), ..Default::default() });
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.play = true;
			for part in &mut scene.parts {
				let p = Arc::make_mut(part);
				p.surfaces = [0; 6];
				p.surface_appearance = Some(crate::scene::SurfaceAppearance {
					color_map: Some("rbxassetid://86255662727309".into()),
					metalness_map: Some("rbxassetid://86255662727310".into()),
					color: Vec3::new(0.4, 0.8, 0.3),
					emissive_strength: 0.0,
					..Default::default()
				});
			}
			scene
		};
		let request = view([10.0, 6.0, -14.0]);
		// Warm sky/default textures once, then measure an empty render's baseline hits/misses
		let _ = renderer.render(&make_scene(0), std::slice::from_ref(&request)).unwrap();
		let empty_hits_0 = renderer.textures.hits.load(std::sync::atomic::Ordering::Relaxed);
		let _ = renderer.render(&make_scene(0), std::slice::from_ref(&request)).unwrap();
		let empty_hits = renderer.textures.hits.load(std::sync::atomic::Ordering::Relaxed) - empty_hits_0;

		let misses_before = renderer.textures.misses.load(std::sync::atomic::Ordering::Relaxed);
		let hits_before = renderer.textures.hits.load(std::sync::atomic::Ordering::Relaxed);
		let (_img40, stats40) = renderer.render(&make_scene(40), std::slice::from_ref(&request)).unwrap();
		let misses_40 = renderer.textures.misses.load(std::sync::atomic::Ordering::Relaxed) - misses_before;
		let hits_40 = renderer.textures.hits.load(std::sync::atomic::Ordering::Relaxed) - hits_before - empty_hits;
		assert_eq!(misses_40, 1, "40 cards sharing a missing appearance must probe the first failed texture once (got {misses_40} misses)");
		assert_eq!(hits_40, 0, "40 cards sharing a missing appearance must not repeat texture cache lookups per card (got {hits_40} hits)");
		let fallback_msgs: Vec<&String> = stats40.missing.iter().filter(|m| m.contains("SurfaceAppearance cannot be generated")).collect();
		assert_eq!(fallback_msgs.len(), 40, "every card must still report its fallback");
		assert!(fallback_msgs[0].contains("Card0") && fallback_msgs[39].contains("Card39"));
	}

	/// `fit_vram_with` relieves idle caches whenever measured adapter-wide free VRAM falls below
	/// `GPU_HEADROOM_PERCENT` (even when this process's Vulkan budget still looks ample or is absent),
	/// keeps caches under healthy headroom, and never changes rendered pixels or blocks a solo draw.
	#[test]
	fn fit_vram_relieves_idle_caches_on_adapter_free_headroom_and_preserves_pixels() {
		const GIB: u64 = 1 << 30;
		let state = FixtureState::new("fit-vram-headroom");
		// (a device of its own: it counts the targets kept, which the renderers on one device share)
		let renderer = warmed_on(Arc::new(Gpu::new().expect("a GPU (or the software adapter)")), state.path());
		let scene = scene();
		let request = view([14.0, 9.0, -16.0]);
		let gate = crate::budget::GpuGate::default();
		let (before, _) = renderer.render_gated(&scene, std::slice::from_ref(&request), Some(&gate)).unwrap();
		let prep_before = renderer.preparations.stats().0;
		let reuse_before = renderer.reuse.stats().0;
		assert!(prep_before > 0 && reuse_before > 0, "render must populate idle caches (prep={prep_before}, reuse={reuse_before})");

		let ample_vram = Some(super::gpu::Vram { usage: GIB, budget: 16 * GIB, ..Default::default() });
		let healthy_free = Some(crate::budget::GpuFree { free: 10 * GIB, total: 16 * GIB });
		let low_free = Some(crate::budget::GpuFree { free: 512 << 20, total: 16 * GIB });

		// Healthy adapter headroom and ample budget keep idle caches warm.
		assert_eq!(renderer.fit_vram_with(ample_vram, healthy_free), ample_vram);
		assert_eq!(renderer.preparations.stats().0, prep_before, "healthy headroom must not evict preparations");
		assert_eq!(renderer.reuse.stats().0, reuse_before, "healthy headroom must not evict reused targets");

		// Low adapter-wide free VRAM (< 10% headroom) relieves idle caches even while process budget usage is low.
		assert_eq!(renderer.fit_vram_with(ample_vram, low_free), ample_vram);
		assert_eq!(renderer.preparations.stats().0, 0, "low adapter free VRAM must relieve idle preparations");
		assert_eq!(renderer.reuse.stats().0, 0, "low adapter free VRAM must relieve unheld targets");

		// Next gated render draws byte-identical pixels without waiting and repopulates caches.
		let (after, _) = renderer.render_gated(&scene, std::slice::from_ref(&request), Some(&gate)).unwrap();
		assert_eq!(before[0].rgba, after[0].rgba, "cache relief must not change rendered pixels");
		assert_eq!(gate.status()["waited"], 0, "solo draw must never wait after cache relief");
		assert!(renderer.preparations.stats().0 > 0 && renderer.reuse.stats().0 > 0);

		// Works even without VK_EXT_memory_budget (`vram == None`) when adapter counter shows low free VRAM.
		assert_eq!(renderer.fit_vram_with(None, low_free), None);
		assert_eq!(renderer.preparations.stats().0, 0, "adapter free relief must still run when vram budget is None");
		assert_eq!(renderer.reuse.stats().0, 0);

		// Process VRAM budget threshold (> 85% usage) still relieves when adapter counter is absent.
		let _ = renderer.render_gated(&scene, std::slice::from_ref(&request), Some(&gate)).unwrap();
		assert!(renderer.preparations.stats().0 > 0);
		let high_vram = Some(super::gpu::Vram { usage: 15 * GIB, budget: 16 * GIB, ..Default::default() });
		assert_eq!(renderer.fit_vram_with(high_vram, None), high_vram);
		assert_eq!(renderer.preparations.stats().0, 0, "process budget over 85% must still relieve idle caches");

	}

	/// Deterministic A -> B -> A race tests (zero sleeps):
	/// 1. File moves A -> B between `load_texture`'s snapshot and `std::fs::read`, then returns to A.
	/// 2. File moves A -> B between `SceneKey` (`prepare_environment`) and `load_texture` (`render_with`),
	///    then returns to A.
	///
	/// In both cases, what is kept under A's key must never be B, so the final render on A draws A.
	#[test]
	fn a_to_b_to_a_during_render_never_caches_b_under_a() {
		let state = FixtureState::new("race-render");
		let tex = state.path().join("tex.png");
		let red_png = {
			let p = state.path().join("red.png");
			crate::output::write_png(&p, 8, 8, &[235, 30, 30, 255].repeat(64), true).unwrap();
			std::fs::read(&p).unwrap()
		};
		let blue_png = {
			let p = state.path().join("blue.png");
			crate::output::write_png(&p, 8, 8, &[30, 60, 235, 255].repeat(64), true).unwrap();
			std::fs::read(&p).unwrap()
		};
		std::fs::write(&tex, &red_png).unwrap();
		let tex_uri = file_uri(&tex);
		let mut model = ModelBuilder::new("RacePanel");
		model.part(&PartSpec { name: "Panel".into(), size: Vec3::new(6.0, 6.0, 1.0), color: [255, 255, 255], ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		Arc::make_mut(&mut scene.parts[0]).surface_appearance = Some(crate::scene::SurfaceAppearance { color_map: Some(tex_uri), emissive_strength: 0.0, ..Default::default() });
		let request = ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -8.0], target: [0.0; 3], fov: 50.0 }, ..Default::default() };

		// Capture clean reference renders for A (red) and B (blue).
		let ref_renderer = renderer(&state.path().join("ref"));
		let (want_red, _) = ref_renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		std::fs::write(&tex, &blue_png).unwrap();
		let (want_blue, _) = ref_renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert_ne!(want_red[0].rgba, want_blue[0].rgba, "red and blue reference renders must differ");
		drop(ref_renderer);

		// Case 1: A -> B right after `load_texture`'s snapshot and before `std::fs::read`, then back to A.
		let r1 = renderer(&state.path().join("case1"));
		std::fs::write(&tex, &red_png).unwrap();
		let hook_tex = tex.clone();
		let hook_blue = blue_png.clone();
		super::set_test_read_hook(tex.clone(), move || {
			std::fs::write(&hook_tex, &hook_blue).unwrap();
		});
		let (during1, _) = r1.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert_eq!(during1[0].rgba, want_blue[0].rgba, "case 1: hook should have swapped file to B before read");
		std::fs::write(&tex, &red_png).unwrap();
		let (after1, stats1) = r1.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(!stats1.geometry_reused, "case 1: moving render must not have been kept in Preparations");
		assert_eq!(after1[0].rgba, want_red[0].rgba, "case 1: returning to A must draw A, not cached B");
		drop(r1);

		// Case 2: A -> B between `SceneKey` (`prepare_environment`) and `load_texture` (`render_with`),
		// then back to A (even though `load_texture` cleanly read B with a valid stamp for B!).
		let r2 = renderer(&state.path().join("case2"));
		std::fs::write(&tex, &red_png).unwrap();
		let sky_keyed_at_a = r2.prepare_environment(&scene);
		std::fs::write(&tex, &blue_png).unwrap();
		let (during2, _) = r2.render_with(&scene, std::slice::from_ref(&request), sky_keyed_at_a).unwrap();
		assert_eq!(during2[0].rgba, want_blue[0].rgba, "case 2: render saw B during load_texture");
		std::fs::write(&tex, &red_png).unwrap();
		let (after2, stats2) = r2.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(!stats2.geometry_reused, "case 2: mismatched SceneKey(A) + texture(B) must not be kept in Preparations");
		assert_eq!(after2[0].rgba, want_red[0].rgba, "case 2: returning to A must draw A, not cached B");
	}

	/// Deterministic A -> B -> A race test on `load_mesh` (zero sleeps): a local mesh that moves
	/// between snapshot and read is never kept in `Renderer::meshes` under A's key.
	#[test]
	fn a_to_b_to_a_on_local_mesh_never_caches_b_under_a() {
		let state = FixtureState::new("race-mesh");
		let mesh_bytes = |extent: f32| -> Vec<u8> {
			format!("version 1.01\n1\n[0,0,0][0,0,1][0,0,0][{extent},0,0][0,0,1][1,0,0][0,{extent},0][0,0,1][0,1,0]\n").into_bytes()
		};
		let mesh_a = mesh_bytes(1.0);
		let mesh_b = mesh_bytes(5.0);
		let path = state.path().join("shape.mesh");
		std::fs::write(&path, &mesh_a).unwrap();
		let uri = file_uri(&path);

		let r = renderer(&state.path().join("state"));
		let hook_path = path.clone();
		let hook_b = mesh_b.clone();
		super::set_test_read_hook(path.clone(), move || {
			std::fs::write(&hook_path, &hook_b).unwrap();
		});
		let during = r.load_mesh(&uri).unwrap();
		assert!((during.bounds.1.x - 5.0).abs() < 1e-3, "hook should have swapped mesh to B (bounds.x=5)");
		assert_eq!(during.proof, super::resources::StampProof::Moved, "moving mesh must be marked Moved");
		std::fs::write(&path, &mesh_a).unwrap();
		let after = r.load_mesh(&uri).unwrap();
		assert!((after.bounds.1.x - 1.0).abs() < 1e-3, "returning to A must load A (bounds.x=1), not cached B");
		assert!(matches!(after.proof, super::resources::StampProof::Proven(_)), "settled load of A must be Proven");
	}

	/// Guards stamping the local asset URI in `Renderer::load_union`: rewriting a local CSGMDL union
	/// under the same path must reload it instead of serving the cached earlier union geometry.
	#[test]
	fn rewriting_local_union_reloads_union_mesh() {
		let csgmdl_v2 = |extent_x: f32| super::documented_tests::one_face_union([Vec3::ZERO, Vec3::new(extent_x, 0.0, 0.0), Vec3::new(extent_x, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0)], Vec3::Z);
		let state = FixtureState::new("union-stamp");
		let path = state.path().join("part.csg");
		let uri = file_uri(&path);
		let r = renderer(&state.path().join("state"));

		std::fs::write(&path, csgmdl_v2(1.0)).unwrap();
		let first = r.load_union(Some(&uri), None, 0.0).unwrap();
		assert!((first.bounds.1.x - 1.0).abs() < 1e-3, "first union bounds {:?}", first.bounds);

		std::fs::write(&path, csgmdl_v2(5.0)).unwrap();
		let second = r.load_union(Some(&uri), None, 0.0).unwrap();
		assert!((second.bounds.1.x - 5.0).abs() < 1e-3, "rewriting local union must reload geometry, got {:?}", second.bounds);
	}

	/// Guards stamping the local URI in `Renderer::texture_pack`: rewriting a local texture-pack XML
	/// under the same path must reload its map references instead of returning the cached pack.
	#[test]
	fn rewriting_local_texture_pack_reloads_pack() {
		let state = FixtureState::new("pack-stamp");
		let path = state.path().join("pack.xml");
		let uri = file_uri(&path);
		let r = renderer(&state.path().join("state"));

		std::fs::write(&path, b"<roblox><texturepack_version>2</texturepack_version><color>111111</color></roblox>").unwrap();
		let first = r.texture_pack(&uri).unwrap();
		assert_eq!(first.color.as_deref(), Some("rbxassetid://111111"));

		std::fs::write(&path, b"<roblox><texturepack_version>2</texturepack_version><color>222222</color></roblox>").unwrap();
		let second = r.texture_pack(&uri).unwrap();
		assert_eq!(second.color.as_deref(), Some("rbxassetid://222222"), "rewriting local texture pack must reload it");
	}

	/// Guards stamping local skybox face URIs in `Renderer::environment`: rewriting a local skybox face
	/// PNG must invalidate `self.skies` and `self.environments` and render the new sky colour.
	#[test]
	fn rewriting_local_skybox_face_reloads_sky_environment() {
		let state = FixtureState::new("sky-stamp");
		let make_png = |name: &str, rgba: [u8; 4]| -> Vec<u8> {
			let p = state.path().join(name);
			crate::output::write_png(&p, 8, 8, &rgba.repeat(64), true).unwrap();
			std::fs::read(&p).unwrap()
		};
		let red = make_png("red.png", [235, 30, 30, 255]);
		let blue = make_png("blue.png", [30, 50, 235, 255]);
		let faces: [std::path::PathBuf; 6] = std::array::from_fn(|i| state.path().join(format!("face_{i}.png")));
		for p in &faces {
			std::fs::write(p, &red).unwrap();
		}
		let skybox: [String; 6] = std::array::from_fn(|i| file_uri(&faces[i]));
		let mut scene = crate::scene::Scene::default();
		scene.environment.sky = Some(crate::scene::environment::Sky { skybox, celestial_bodies_shown: false, ..Default::default() });
		let request = ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -5.0], target: [0.0; 3], fov: 60.0 }, background: Background::Sky, bloom: false, ..Default::default() };

		let r = renderer(&state.path().join("state"));
		let (first, _) = r.render(&scene, std::slice::from_ref(&request)).unwrap();
		let mid = |rgba: &[u8]| {
			let i = ((16 * 32 + 16) * 4) as usize;
			(rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32)
		};
		let (r1, _, b1) = mid(&first[0].rgba);
		assert!(r1 > b1 + 40, "initial skybox should be red, got {r1},{b1}");

		for p in &faces {
			std::fs::write(p, &blue).unwrap();
		}
		let (second, _) = r.render(&scene, std::slice::from_ref(&request)).unwrap();
		let (r2, _, b2) = mid(&second[0].rgba);
		assert!(b2 > r2 + 40, "rewritten local skybox faces must redraw blue, got {r2},{b2}");
	}
