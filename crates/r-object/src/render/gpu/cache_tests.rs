	use super::*;
	use crate::render::fixture_state::FixtureState;

	/// The pipelines made count as saved once their cache is written, never before: a write that
	/// fails is tried again once its retry is due, a driver without data is asked again, and a second
	/// ask after a successful write asks the driver nothing.
	#[test]
	fn a_pipeline_cache_counts_as_saved_only_once_written() {
		let saves = CacheSaves::new(0);
		let asked = std::cell::Cell::new(0);
		let data = |bytes: usize| {
			asked.set(asked.get() + 1);
			Some(vec![7u8; bytes])
		};
		// nothing made: nothing asked of the driver
		assert!(!saves.save(0, Duration::ZERO, || data(4096), |_| panic!("nothing to write"), || panic!("not oversized")));
		assert_eq!(asked.get(), 0);
		// a pipeline made, and its write fails: not saved
		assert!(saves.save(1, Duration::ZERO, || data(4096), |_| false, || panic!("not oversized")));
		assert_eq!(asked.get(), 1);
		// within the retry the driver is left alone, and the pipeline still counts as unsaved
		assert!(saves.save(1, Duration::from_secs(3600), || data(4096), |_| panic!("not yet due"), || panic!("not oversized")));
		assert_eq!(asked.get(), 1);
		// once due it is written, with what the driver holds now
		let written = std::cell::Cell::new(0);
		assert!(saves.save(
			1,
			Duration::ZERO,
			|| data(4096),
			|bytes| {
				written.set(bytes.len());
				true
			},
			|| panic!("not oversized"),
		));
		assert_eq!((asked.get(), written.get()), (2, 4096));
		// saved: the same pipelines ask nothing more
		assert!(!saves.save(1, Duration::ZERO, || data(4096), |_| panic!("already written"), || panic!("not oversized")));
		assert_eq!(asked.get(), 2);
		// a driver that gives no data for a new pipeline is asked again
		assert!(saves.save(2, Duration::ZERO, || None, |_| panic!("no data"), || panic!("not oversized")));
		assert!(saves.save(2, Duration::ZERO, || data(4096 + 512), |_| panic!("no more than the file holds"), || panic!("not oversized")), "a cache that grew by under 1 KB is left as written");
		assert!(!saves.save(2, Duration::ZERO, || data(1 << 20), |_| panic!("counted as saved"), || panic!("not oversized")));
		// one that grew is written
		assert!(saves.save(
			3,
			Duration::ZERO,
			|| data(1 << 16),
			|bytes| {
				written.set(bytes.len());
				true
			},
			|| panic!("not oversized"),
		));
		assert_eq!(written.get(), 1 << 16);
		// a device without a cache: whether a pipeline was made since the last ask
		let none = CacheSaves::new(0);
		assert!(none.nothing_to_write(1) && !none.nothing_to_write(1) && none.nothing_to_write(2));
	}

	/// A cache that grows past `MAX_PIPELINE_CACHE` deletes its overgrown file so the next run
	/// builds a fresh compact cache instead of freezing at 64 MiB forever; a driver-rejected cache
	/// (`< written / 2`) overwrites the stale file.
	#[test]
	fn overgrown_pipeline_cache_resets_file_for_fresh_start() {
		let fixture = FixtureState::new("pipeline-cache-reset");
		let folder = fixture.path();
		let file = folder.join("pipelines").join("adapter.bin");
		assert!(write_cache_file(&file, &vec![3u8; 8192]));
		assert!(file.is_file());

		let saves = CacheSaves::new(MAX_PIPELINE_CACHE - 4096);
		let reset_called = std::cell::Cell::new(false);
		assert!(saves.save(
			1,
			Duration::ZERO,
			|| Some(vec![9u8; MAX_PIPELINE_CACHE + 1]),
			|_| panic!("oversized cache must reset, not write"),
			|| {
				reset_called.set(true);
				remove_cache_file(&file)
			},
		));
		assert!(reset_called.get(), "oversized cache triggered reset");
		assert!(!file.exists(), "overgrown cache file removed");

		// Driver rejection (< written / 2) overwrites stale file with fresh compact cache
		let rejected = CacheSaves::new(1 << 20);
		let written = std::cell::Cell::new(0);
		assert!(rejected.save(
			1,
			Duration::ZERO,
			|| Some(vec![5u8; 16 * 1024]),
			|bytes| {
				written.set(bytes.len());
				true
			},
			|| panic!("compact fresh cache must not reset"),
		));
		assert_eq!(written.get(), 16 * 1024);
	}

	/// Uploads past [`Gpu::upload_cap`] wait for the oldest batch, and no more than that is ever in flight.
	#[test]
	fn uploads_past_the_cap_wait_for_the_oldest_batch() {
		let gpu = crate::render::test_gpu();
		gpu.hold_uploads_to([UPLOAD_FLUSH_BYTES, MAX_IN_FLIGHT_UPLOAD_BYTES]);
		for _ in 0..6 {
			gpu.uploaded(UPLOAD_FLUSH_BYTES);
		}
		let (in_flight, cap) = (gpu.upload_ring.lock().in_flight_bytes, gpu.upload_cap());
		gpu.hold_uploads_to(SMALL_UPLOAD_BYTES);
		assert!(in_flight <= cap);
	}

	/// A run with `R_OBJECT_SHADER_DIR` keeps its pipelines in a file of its own, named by what the folder holds: the
	/// shared `pipelines/<key>` keeps its bytes and its time through a variant's read, save, reset and pruning; a copy of
	/// the folder uses the same file, other contents (the folder edited included) another.
	#[test]
	fn a_shader_dir_run_never_touches_the_shared_cache_file() {
		let fixture = FixtureState::new("shader-dir-cache");
		let root = fixture.path();
		let state = root.join("state");
		let key = "wgpu_pipeline_cache_vulkan_4318_9989";
		let shared = CacheFile::locate(&state, key, CacheShaders::Any);
		assert_eq!(shared.file, state.join("pipelines").join(key));
		assert!(write_cache_file(&shared.file, &[1u8; 4096]));
		let shared_time = std::fs::metadata(&shared.file).unwrap().modified().unwrap();
		let folder = |name: &str, mesh: &str| {
			let dir = root.join(name);
			std::fs::create_dir_all(&dir).unwrap();
			std::fs::write(dir.join("common.wgsl"), "const A: f32 = 1.0;").unwrap();
			std::fs::write(dir.join("mesh.wgsl"), mesh).unwrap();
			dir
		};
		let stock = folder("stock", "const SOFT_OCCLUSION: f32 = 0.874;");
		let copy = folder("copy", "const SOFT_OCCLUSION: f32 = 0.874;");
		std::fs::write(copy.join("notes.txt"), "not a shader").unwrap();
		let variant = folder("variant", "const SOFT_OCCLUSION: f32 = 0.870;");
		let (a, b, c) = (CacheFile::locate(&state, key, CacheShaders::Folder(&stock)), CacheFile::locate(&state, key, CacheShaders::Folder(&copy)), CacheFile::locate(&state, key, CacheShaders::Folder(&variant)));
		assert_eq!(a.file, b.file, "a copy of a folder uses its file");
		assert_ne!(a.file, c.file, "other shaders keep another file");
		for located in [&a, &c] {
			assert!(located.shared.is_none());
			assert_ne!(located.file, shared.file);
			assert!(located.file.starts_with(&state), "in the state dir, never the content store");
			assert!(is_shader_dir_cache(located.file.file_name().unwrap().to_str().unwrap()));
		}
		std::fs::write(stock.join("mesh.wgsl"), "const SOFT_OCCLUSION: f32 = 0.875;").unwrap();
		assert_ne!(CacheFile::locate(&state, key, CacheShaders::Folder(&stock)).file, a.file, "an edited folder keeps another file");
		// a variant's whole life: nothing to read, saved, read back, an overgrown one reset, the rest pruned
		assert_eq!(a.read(&state), None);
		assert!(write_cache_file(&a.file, &[2u8; 8192]));
		assert_eq!(a.read(&state).as_deref(), Some(&[2u8; 8192][..]));
		assert!(write_cache_file(&c.file, &[3u8; 8192]));
		assert!(remove_cache_file(&c.file));
		assert!(!c.file.exists());
		assert!(write_cache_file(&c.file, &[3u8; 8192]));
		prune_shader_dir_caches(&a.file, 0);
		assert!(a.file.is_file() && !c.file.exists(), "the file in use is kept, the other pruned");
		assert_eq!(std::fs::read(&shared.file).unwrap(), vec![1u8; 4096], "the shared file keeps its bytes");
		assert_eq!(std::fs::metadata(&shared.file).unwrap().modified().unwrap(), shared_time, "and is never written");
	}

	/// A build's file is named by the shaders it holds, as a folder of the same shaders would be, and never is the one all
	/// builds shared; a build whose file isn't there yet starts from the newest small file of the same adapter and driver.
	#[test]
	fn a_build_keeps_the_pipelines_of_its_own_shaders() {
		let fixture = FixtureState::new("built-shaders-cache");
		let root = fixture.path();
		let state = root.join("state");
		let key = "wgpu_pipeline_cache_vulkan_4318_9989";
		let name = |located: &CacheFile| located.file.file_name().unwrap().to_str().unwrap().to_owned();
		let built = CacheFile::locate(&state, key, CacheShaders::Built);
		assert!(is_shader_dir_cache(&name(&built)) && built.shared.is_some());
		assert_ne!(name(&built), key);
		let folder = root.join("shaders");
		std::fs::create_dir_all(&folder).unwrap();
		for (file, text) in crate::render::shader_dir::SHADERS {
			std::fs::write(folder.join(file), text).unwrap();
		}
		assert_eq!(name(&CacheFile::locate(&state, key, CacheShaders::Folder(&folder))), name(&built), "the same shaders, the same name");

		let dir = state.join("pipelines");
		std::fs::create_dir_all(&dir).unwrap();
		let own = CacheFile { file: dir.join(format!("{key}-shaders-0000000000000001")), shared: Some("unread".to_owned()) };
		assert_eq!(own.seed(1000), None, "nothing to start from");
		for (file, fill, len, age) in [
			(key.to_owned(), 1u8, 10usize, 1u64),
			(format!("{key}-shaders-0000000000000002"), 2, 100, 300),
			(format!("{key}-shaders-0000000000000003"), 3, 100, 200),
			(format!("{key}-shaders-0000000000000004"), 4, 5000, 100),
			(format!("{key}-shaders-0000000000000005.tmp7-0"), 5, 100, 50),
			("wgpu_pipeline_cache_vulkan_4318_1-shaders-0000000000000006".to_owned(), 6, 100, 50),
		] {
			std::fs::write(dir.join(&file), vec![fill; len]).unwrap();
			let file = std::fs::File::options().write(true).open(dir.join(&file)).unwrap();
			file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age)).unwrap();
		}
		assert_eq!(own.seed(1000).as_deref(), Some(&[3u8; 100][..]), "the newest small one of this adapter and driver");
		assert_eq!(CacheFile { shared: None, ..own }.seed(1000), None, "a shader folder's starts empty");
	}

	/// Shader folders' cache files past their budget lose the least recently used first; the one in use counts as just
	/// used and stays, and the shared file and a write's temporary are never counted or deleted.
	#[test]
	fn shader_dir_caches_past_their_budget_lose_the_least_recently_used() {
		let fixture = FixtureState::new("shader-dir-prune");
		let dir = fixture.path().join("pipelines");
		std::fs::create_dir_all(&dir).unwrap();
		let key = "wgpu_pipeline_cache_vulkan_1_2";
		let cache = |tag: &str| dir.join(format!("{key}-shaders-{tag}"));
		let (shared, temporary) = (dir.join(key), dir.join(format!("{key}-shaders-000000000000000f.tmp7-0")));
		let (used, old, recent) = (cache("000000000000000a"), cache("000000000000000b"), cache("000000000000000c"));
		for (path, age) in [(&shared, 400), (&temporary, 300), (&used, 200), (&old, 100), (&recent, 50)] {
			std::fs::write(path, [0u8; 1000]).unwrap();
			let file = std::fs::File::options().write(true).open(path).unwrap();
			file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age)).unwrap();
		}
		prune_shader_dir_caches(&used, 2000);
		assert!(used.is_file() && recent.is_file() && !old.exists(), "the least recently used other file went, down to the budget");
		prune_shader_dir_caches(&used, 0);
		assert!(used.is_file() && !recent.exists());
		assert!(shared.is_file() && temporary.is_file(), "never the shared file or a temporary");
		assert!(!is_shader_dir_cache(key) && !is_shader_dir_cache("-shaders-000000000000000a") && !is_shader_dir_cache(&format!("{key}-shaders-00000000000000zz")));
	}

	/// In one task of a page, whose callbacks have had no turn, four batches of 64 MB go out and a fifth is held back; it goes
	/// out once the GPU's word on the first is in. What a frame's own submission carried counts as well.
	#[test]
	fn a_browsers_fifth_upload_batch_waits_for_room() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		gpu.never_wait_for_tests();
		gpu.untold_for_tests(true);
		for batch in 1..=4 {
			gpu.upload_room(UPLOAD_FLUSH_BYTES).unwrap_or_else(|error| panic!("batch {batch}: {error}"));
			if batch == 2 {
				// (not a batch's worth yet when a frame is submitted)
				gpu.uploaded(UPLOAD_FLUSH_BYTES - 1);
				gpu.submit([]);
				gpu.uploaded(1);
			} else {
				gpu.uploaded(UPLOAD_FLUSH_BYTES);
			}
			assert_eq!(gpu.outstanding_uploads(), batch * UPLOAD_FLUSH_BYTES);
		}
		assert!(!gpu.held_back());
		assert!(gpu.upload_room(UPLOAD_FLUSH_BYTES).is_err() && gpu.upload_room(1).is_err());
		assert_eq!(gpu.outstanding_uploads(), MAX_IN_FLIGHT_UPLOAD_BYTES, "a refused batch is not counted");
		assert!(gpu.take_held_back() && !gpu.take_held_back());
		// the browser's turn: its callbacks say what the GPU has done
		gpu.untold_for_tests(false);
		gpu.wait_for(gpu.submit([])).unwrap();
		gpu.upload_room(UPLOAD_FLUSH_BYTES).expect("room once the first are done");
		assert_eq!(gpu.outstanding_uploads(), 0);
		// one past the budget by itself never has room, and is no reason to come back
		assert!(gpu.upload_room(MAX_IN_FLIGHT_UPLOAD_BYTES + 1).is_err() && !gpu.take_held_back());
	}

	/// What is counted as held is so until the last who counts it lets go, and the GPU's until it is freed: a browser frees a buffer
	/// or texture nobody has any more when it likes.
	#[test]
	fn what_is_let_go_of_is_counted_until_it_is_freed() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let size = wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
		let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4, usage: wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
		let texture = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::COPY_DST, view_formats: &[] });
		let count = || gpu.count_held(MAX_HELD_BYTES - 1, [Owned::Buffer(buffer.clone()), Owned::Texture(texture.clone())]);
		let writes = || {
			let writes: [&dyn Fn(); 2] = [&|| gpu.queue.write_buffer(&buffer, 0, &[0; 4]), &|| gpu.queue.write_texture(texture.as_image_copy(), &[0; 4], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, size)];
			writes.map(|write| {
				gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
				write();
				pollster::block_on(gpu.device.pop_error_scope()).is_none()
			})
		};
		assert!(count().is_none() && gpu.held_bytes() == 0, "counted where the system does");
		gpu.never_wait_for_tests();
		let first = count().unwrap();
		let second = first.clone();
		gpu.upload_room(1).expect("room for the last byte");
		let full = gpu.upload_room(2).unwrap_err();
		assert_eq!(full, NoRoom::Full { bytes: 2, held: MAX_HELD_BYTES - 1, most: MAX_HELD_BYTES });
		assert_eq!(full.to_string(), "no room for 1 KB more: the GPU holds 1535 MB, of 1536 at most in a browser");
		assert!(!gpu.take_held_back(), "a later call finds no more room");
		assert!(gpu.take_full() && !gpu.take_full());
		drop(first);
		gpu.free_let_go();
		assert_eq!((gpu.held_bytes(), writes()), (MAX_HELD_BYTES - 1, [true; 2]), "somebody has it still");
		drop(second);
		assert_eq!((gpu.held_bytes(), writes()), (MAX_HELD_BYTES - 1, [true; 2]), "a frame may still draw with it");
		gpu.free_let_go();
		assert_eq!((gpu.held_bytes(), writes()), (0, [false; 2]));
		gpu.upload_room(2).unwrap();
	}
