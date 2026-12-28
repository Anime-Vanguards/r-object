	use super::*;
	use crate::render::fixture_state::{FixtureState, file_uri};
	use std::time::{Duration, SystemTime};

	#[test]
	fn only_downloaded_assets_are_kept() {
		assert!(cacheable("rbxassetid://123"));
		assert!(cacheable("http://www.roblox.com/asset/?id=12224218"));
		assert!(cacheable(&super::super::texels::mask_key("rbxassetid://5")));
		assert!(!cacheable("rbxasset://textures/face.png"));
		assert!(!cacheable("C:/models/skin.png"));
		assert!(!cacheable("rbxassetid://123#lod=1"));
	}

	#[test]
	fn only_folders_of_textures_are_cleared() {
		let state = FixtureState::new("other codes");
		let folder = |name: &str, files: &[&str]| {
			let folder = state.path().join(name);
			std::fs::create_dir(&folder).unwrap();
			for file in files {
				std::fs::write(folder.join(file), b"x").unwrap();
			}
			folder
		};
		let kept = name("rbxassetid://1", TextureUse::Color, true);
		let own = folder("own", &[&kept, ".used"]);
		let mut old = vec![folder("old code", &[&kept, ".used"]), folder("old code, only read", &[".used"]), folder("a write cut short", &[&format!(".{kept}.1234.0.5.tmp")])];
		folder("another program's", &["output.log"]);
		folder("another program's, with a texture", &[&kept, "output.log"]);
		folder("a document's", &["thesis.tex"]);
		std::fs::create_dir(folder("another program's, deeper", &[]).join("runs")).unwrap();
		folder("empty", &[]);
		let (now, later) = (SystemTime::now(), SystemTime::now() + OLD_CODES + Duration::from_secs(60));
		let cleared = |now: SystemTime| {
			let mut folders = other_codes(&own, |time| now.duration_since(time).ok());
			folders.sort();
			folders
		};
		old.sort();
		assert_eq!(cleared(later), old, "only what this code's older versions kept");
		assert!(cleared(now).is_empty(), "none that was used in the last day");
	}

	#[test]
	fn an_editable_images_normal_map_keeps_its_blue() {
		// (200, 128, 64): x 0.57 over z 2 · 64 / 255 - 1 = -0.5, a normal a client lights as it is (fixtures/sky-reflections.luau
		// "normal-z"); a BC5 map would keep x and y alone and the shader rebuild z = 0.82 from them
		let bytes = crate::output::encode_png(8, 8, &[200u8, 128, 64, 255].repeat(64), true).unwrap();
		let editable = "file:///C:/state/editable-images/a/normal.png";
		let image = local_image(editable, &bytes, TextureUse::Normal, true).unwrap();
		assert_eq!(image.format, r_object_image::PixelFormat::Rgba8);
		assert_eq!(image.levels.len(), 1, "an EditableImage has no smaller levels");
		assert_eq!(&image.levels[0][..4], &[200, 128, 64, 255], "the stored texel");
		// neither DXT5nm nor BC5 (TEX_NORMAL_RG): the shader reads z from blue
		assert!(!image.dxt5nm);
		// any other local file stays a BC5 normal map, and the two are kept under different names
		let other = "file:///C:/models/normal.png";
		assert_eq!(local_image(other, &bytes, TextureUse::Normal, true).unwrap().format, r_object_image::PixelFormat::Bc5);
		assert_ne!(local_name(editable, &bytes, TextureUse::Normal, true), local_name(other, &bytes, TextureUse::Normal, true));
		// (as a colour map too, where one has mips and the other none)
		assert_ne!(local_name(editable, &bytes, TextureUse::Color, true), local_name(other, &bytes, TextureUse::Color, true));
	}

	/// The copy CreateDataModelContentAsync makes of an EditableImage has mips, and its normal map keeps the blue in each.
	#[test]
	fn a_copy_of_an_editable_image_has_smaller_levels() {
		let texel = [200u8, 128, 64, 255];
		let bytes = crate::output::encode_png(8, 8, &texel.repeat(64), true).unwrap();
		let [image, copy, file] = ["editable-images", "editable-images/copies", "models"].map(|folder| format!("file:///C:/state/{folder}/1-0.png"));
		for usage in [TextureUse::Color, TextureUse::Normal, TextureUse::Data] {
			let made = local_image(&copy, &bytes, usage, true).unwrap();
			assert_eq!((made.format, made.levels.len()), (r_object_image::PixelFormat::Rgba8, 4), "{usage:?}");
			for level in &made.levels {
				assert!(level[..4].iter().zip(texel).all(|(made, stored)| made.abs_diff(stored) <= 1), "{usage:?}: {:?}, not the stored texel", &level[..4]);
			}
			let names = [&image, &copy, &file].map(|uri| local_name(uri, &bytes, usage, true));
			assert!(names[0] != names[1] && names[1] != names[2], "{usage:?}: each is kept under a name of its own");
		}
		let is_copy = crate::scene::is_image_copy_uri;
		assert!(is_copy(&copy) && is_copy(r"file://C:\state\editable-images\copies\1-0.png") && !is_copy(&image) && !is_copy(&file));
	}

	/// The decoded local image, without its [`super::super::texels::Made`].
	fn local_image(uri: &str, bytes: &[u8], usage: TextureUse, bc: bool) -> Result<r_object_image::Image> {
		super::super::texels::local_texture(uri, bytes, usage, bc).map(|made| made.into_image())
	}

	#[test]
	fn a_kept_texture_reads_back_as_written() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let fixture = FixtureState::new("texture-files");
		let directory = fixture.path();
		let path = directory.join("a.tex");
		let rgba: Vec<u8> = (0..37 * 21 * 4).map(|index| (index * 7 % 251) as u8).collect();
		let mut image = r_object_image::Image::from_rgba8(37, 21, rgba);
		r_object_image::generate_mips(&mut image);
		let texture = GpuTexture::upload(&gpu, "test", &image, TextureUse::Data).unwrap();
		assert!(write(&path, &image, TextureUse::Data));
		let bytes = std::fs::read(&path).unwrap();
		let read = header(bytes[..HEADER].try_into().unwrap()).unwrap();
		assert_eq!((read.width, read.height, read.levels as usize, read.bytes), (37, 21, image.levels.len(), texture.bytes()));
		let (levels, _) = layout(read.format, read.width, read.height, read.levels);
		for (level, data) in levels.iter().zip(&image.levels) {
			for row in 0..level.rows {
				let at = HEADER + (level.offset + row * level.padded) as usize;
				assert_eq!(&bytes[at..at + level.row as usize], &data[(row * level.row) as usize..((row + 1) * level.row) as usize]);
			}
		}
		let loaded = open(&path, "test").unwrap();
		// nothing on the GPU until asked for; 37 x 21 halves evenly nowhere
		assert!(loaded.held().is_none());
		assert_eq!((loaded.width, loaded.height, loaded.full_bytes, loaded.has_alpha, loaded.max_base()), (37, 21, texture.bytes(), texture.has_alpha, 0));
		let held = loaded.levels_from(&gpu, 3, &|_| Ok(())).unwrap();
		assert_eq!((held.base, held.bytes, held.texture.mip_level_count()), (0, texture.bytes(), image.levels.len() as u32));
	}

	/// Windows' software renderer gets a kept normal map's BC3 as texels (render::texels `drawn_format`): the ones its blocks decode to, from the level asked for
	/// on, a flat map's 127 among them.
	#[test]
	fn a_kept_normal_maps_blocks_are_read_as_texels() {
		use super::super::texels::texels_of;
		use r_object_image::PixelFormat::{Bc3, Rgba8};
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let fixture = FixtureState::new("texture-relief");
		let path = fixture.path().join("n.tex");
		// flat on the left, slopes on the right
		let rgba: Vec<u8> = (0..32 * 64).flat_map(|at| if at % 64 < 32 { [127, 127, 255, 255] } else { [(at * 7 % 200) as u8, (at * 13 % 220) as u8, 200, 255] }).collect();
		let image = super::super::texels::normal_chain(r_object_image::Image::from_rgba8(64, 32, rgba), Bc3);
		assert_eq!((image.format, image.dxt5nm), (Bc3, true));
		assert!(write(&path, &image, TextureUse::Normal));
		let loaded = open(&path, "test").unwrap();
		let source = loaded.source().unwrap();
		let texels = texels_of(&image);
		assert_eq!((texels.levels[0][1], texels.levels[0][3]), (127, 127), "a flat texel's y in green and x in alpha");
		// a block whose texels take the alphas 130 and 127 and the six between them, 129.57 to 127.43: each the nearest byte
		let block = [130, 127, 0x88, 0xc6, 0xfa, 0x88, 0xc6, 0xfa, 0, 0, 0, 0, 0, 0, 0, 0];
		let steps = texels_of(&r_object_image::Image { format: Bc3, width: 4, height: 4, levels: vec![block.to_vec()], dxt5nm: true, ..image.clone() });
		assert_eq!(steps.levels[0].iter().skip(3).step_by(4).take(8).copied().collect::<Vec<u8>>(), [130, 127, 130, 129, 129, 128, 128, 127]);
		for base in [0, 1] {
			let levels = &layout(Rgba8, 64, 32, image.levels.len() as u32).0[base..];
			let mut staging = vec![0; levels.iter().map(|level| level.padded * level.rows).sum::<u64>() as usize];
			source.read_into(Rgba8, &mut source.lock(), base as u32, &mut staging).unwrap();
			for (level, texels) in levels.iter().zip(&texels.levels[base..]) {
				let at = (level.offset - levels[0].offset) as usize;
				let rows: Vec<u8> = staging[at..].chunks(level.padded as usize).take(level.rows as usize).flat_map(|row| &row[..level.row as usize]).copied().collect();
				assert!(rows == *texels, "level of {} x {} from level {base} on", level.extent.width, level.extent.height);
			}
		}
		// and so it goes up, kept or not
		let held = [loaded.levels_from(&gpu, 0, &|_| Ok(())).unwrap(), GpuTexture::upload(&gpu, "test", &image, TextureUse::Normal).unwrap().held().unwrap()];
		let (format, held_as) = if gpu.is_software() { (wgpu::TextureFormat::Rgba8Unorm, &texels) } else { (wgpu::TextureFormat::Bc3RgbaUnorm, &image) };
		for held in held {
			assert_eq!((held.texture.format(), held.bytes), (format, held_as.levels.iter().map(|level| level.len() as u64).sum::<u64>()));
		}
	}

	#[test]
	fn a_kept_texture_goes_up_from_the_level_asked_for() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let fixture = FixtureState::new("texture-levels");
		let directory = fixture.path();
		let path = directory.join("b.tex");
		// 96 x 64 halves evenly 5 times (3 x 2), its RGBA8 levels down to 1 x 1
		let rgba: Vec<u8> = (0..96 * 64 * 4).map(|index| (index * 13 % 253) as u8).collect();
		let mut image = r_object_image::Image::from_rgba8(96, 64, rgba);
		r_object_image::generate_mips(&mut image);
		assert!(write(&path, &image, TextureUse::Data));
		let loaded = open(&path, "test").unwrap();
		assert_eq!(loaded.max_base(), 5);
		let level_bytes = |level: usize| image.levels[level].len() as u64;
		let held = loaded.levels_from(&gpu, 2, &|_| Ok(())).unwrap();
		assert_eq!((held.base, held.texture.width(), held.texture.height(), held.texture.mip_level_count()), (2, 24, 16, image.levels.len() as u32 - 2));
		assert_eq!(held.bytes, (2..image.levels.len()).map(level_bytes).sum::<u64>());
		// what it holds serves any coarser level; a finer one is read
		assert_eq!(loaded.levels_from(&gpu, 4, &|_| Ok(())).unwrap().base, 2);
		assert_eq!(loaded.levels_from(&gpu, 1, &|_| Ok(())).unwrap().base, 1);
		assert_eq!(loaded.bytes(), (1..image.levels.len()).map(level_bytes).sum::<u64>());
		// past its coarsest allowed level, from that one
		let again = open(&path, "test").unwrap();
		assert_eq!(again.levels_from(&gpu, 9, &|_| Ok(())).unwrap().base, 5);
		// block-compressed: whole 4 x 4 blocks at the base
		assert_eq!(max_base(r_object_image::PixelFormat::Bc1, 1024, 512, 11), 7);
		assert_eq!(max_base(r_object_image::PixelFormat::Bc1, 1000, 512, 10), 1);
		assert_eq!(max_base(r_object_image::PixelFormat::Rgba8, 1024, 1024, 1), 0);
	}

	/// A clip's effects load their textures together on rayon's threads, each waiting for its file while
	/// another clip's maps are read: that read must not need one of those threads.
	#[test]
	fn a_batch_is_read_while_every_worker_waits_for_a_file() {
		let gpu = crate::render::test_gpu();
		let fixture = FixtureState::new("texture-batch");
		let mut image = r_object_image::Image::from_rgba8(16, 8, vec![90; 16 * 8 * 4]);
		r_object_image::generate_mips(&mut image);
		let kept = |name: &str| {
			let path = fixture.path().join(name);
			assert!(write(&path, &image, TextureUse::Data));
			std::sync::Arc::new(open(&path, "test").unwrap())
		};
		let (awaited, maps) = (kept("awaited.tex"), [kept("a.tex"), kept("b.tex"), kept("c.tex")]);
		let file = awaited.source().unwrap().lock();
		let waiting = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
		rayon::spawn_broadcast({
			let (awaited, waiting) = (awaited.clone(), waiting.clone());
			move |_| {
				waiting.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
				drop(awaited.source().unwrap().lock());
			}
		});
		let started = std::time::Instant::now();
		while waiting.load(std::sync::atomic::Ordering::SeqCst) < rayon::current_num_threads() {
			assert!(started.elapsed().as_secs() < 60, "a worker is still busy with another test");
			std::thread::sleep(std::time::Duration::from_millis(1));
		}
		std::thread::scope(|scope| {
			let (sender, receiver) = std::sync::mpsc::channel();
			let (gpu, maps) = (&gpu, &maps);
			scope.spawn(move || sender.send(Staging::new().read(gpu, &maps.each_ref().map(|map| (map, 0)), &|_| Ok(()))));
			let read = receiver.recv_timeout(std::time::Duration::from_secs(120));
			// the workers go on, whatever came of it
			drop(file);
			read.expect("the batch waited for a worker").unwrap();
		});
		assert!(maps.iter().all(|map| map.held().is_some_and(|held| held.base == 0)));
	}

	/// A program may draw on a rayon worker of its own. While that worker reads a batch it holds the batch's
	/// files, so it must not take on queued work that asks for one of them: it would wait for itself.
	#[test]
	fn a_worker_that_reads_a_batch_takes_on_no_other_work_meanwhile() {
		let gpu = crate::render::test_gpu();
		let fixture = FixtureState::new("texture-batch-worker");
		let mut image = r_object_image::Image::from_rgba8(16, 8, vec![90; 16 * 8 * 4]);
		r_object_image::generate_mips(&mut image);
		let paths = ["a.tex", "b.tex", "c.tex"].map(|name| fixture.path().join(name));
		for path in &paths {
			assert!(write(path, &image, TextureUse::Data));
		}
		let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
		let (sender, receiver) = std::sync::mpsc::channel();
		// several rounds: a read that ends before the worker looks for work shows nothing
		let rounds = 10;
		// not joined, so that a hang ends as a failure here
		std::thread::spawn(move || {
			for _ in 0..rounds {
				let maps = paths.each_ref().map(|path| std::sync::Arc::new(open(path, "test").unwrap()));
				let read = pool.install(|| {
					let first = maps[0].clone();
					rayon::spawn(move || drop(first.source().unwrap().lock()));
					Staging::new().read(&gpu, &maps.each_ref().map(|map| (map, 0)), &|_| Ok(()))
				});
				let _ = sender.send(read.map(|()| maps.iter().all(|map| map.held().is_some_and(|held| held.base == 0))));
			}
		});
		for round in 0..rounds {
			let read = receiver.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or_else(|error| panic!("round {round}: {error}, the worker waited for a file it holds"));
			assert!(read.unwrap(), "round {round}: every map read whole");
		}
	}

	/// A texture of a size the device doesn't take is refused whether it goes up from a picture or from a kept file.
	#[test]
	fn a_kept_texture_has_the_size_limit_of_an_upload() {
		let fixture = FixtureState::new("texture-size");
		let renderer = fixture.renderer();
		let wide = |width: u32| r_object_image::Image::from_rgba8(width, 1, vec![90; width as usize * 4]);
		let most = renderer.gpu.device.limits().max_texture_dimension_2d;
		assert!(GpuTexture::upload(&renderer.gpu, "test", &wide(most + 1), TextureUse::Data).is_err());
		let state = renderer.assets.config().state_dir.clone();
		for (width, taken) in [(most, true), (most + 1, false)] {
			// a small picture whose kept file holds a texture `width` wide
			let picture = fixture.path().join(format!("{width}.png"));
			crate::output::write_png(&picture, 1, 1, &[(width % 251) as u8, 0, 0, 255], false).unwrap();
			let uri = file_uri(&picture);
			let name = local_name(&uri, &std::fs::read(&picture).unwrap(), TextureUse::Data, renderer.gpu.supports_bc());
			let kept = directory_for(&state).join(name);
			std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
			assert!(write(&kept, &wide(width), TextureUse::Data));
			let loaded = renderer.load_whole(&uri, TextureUse::Data);
			assert_eq!(loaded.as_ref().map(|texture| texture.width).ok(), taken.then_some(width));
			assert!(loaded.err().is_none_or(|error| format!("{error:#}").contains(&format!("{width}x1 unsupported"))));
		}
	}

	/// A roughness or metalness map's average is the same whether it went up whole or is kept on disk, block-compressed or not.
	#[test]
	fn a_maps_average_is_read_off_its_coarsest_level() {
		let gpu = Gpu::new().expect("a GPU (or the software adapter)");
		let fixture = FixtureState::new("texture-mean");
		let path = fixture.path().join("c.tex");
		// a quarter of it 250, the rest 10: 70 on average
		let rgba: Vec<u8> = (0..64 * 64).flat_map(|texel| [if texel % 64 < 32 && texel < 64 * 32 { 250 } else { 10 }, 9, 9, 255]).collect();
		let mut plain = r_object_image::Image::from_rgba8(64, 64, rgba);
		r_object_image::generate_mips(&mut plain);
		let compressed = r_object_image::encode_bc4(&plain).unwrap();
		for image in [&plain, &compressed] {
			assert!(write(&path, image, TextureUse::Scalar));
			let uploaded = GpuTexture::upload(&gpu, "test", image, TextureUse::Scalar).unwrap();
			for mean in [uploaded.mean(), open(&path, "test").unwrap().mean()] {
				assert!((mean.unwrap() * 255.0 - 70.0).abs() < 0.6, "{mean:?} of {:?}", image.format);
			}
		}
		assert_eq!(GpuTexture::upload(&gpu, "test", &plain, TextureUse::Color).unwrap().mean(), None);
	}

	#[test]
	fn a_texture_kept_elsewhere_is_taken_whole_or_not_at_all() {
		let fixture = FixtureState::new("texture-take");
		let directory = fixture.path();
		let (store, other, own) = (directory.join("store"), directory.join("other"), directory.join("own"));
		for dir in [&store, &other, &own] {
			std::fs::create_dir_all(dir).unwrap();
		}
		let rgba: Vec<u8> = (0..16 * 8 * 4).map(|index| (index * 5 % 251) as u8).collect();
		let mut image = r_object_image::Image::from_rgba8(16, 8, rgba);
		r_object_image::generate_mips(&mut image);
		assert!(write(&other.join("a.tex"), &image, TextureUse::Data));
		// a store file cut short is not taken, and goes; another state dir's whole one is
		let bytes = std::fs::read(other.join("a.tex")).unwrap();
		std::fs::write(store.join("a.tex"), &bytes[..bytes.len() - 1]).unwrap();
		let candidates = || vec![(store.join("a.tex"), true), (other.join("a.tex"), false)].into_iter();
		let taken = take_from(candidates(), &own.join("a.tex"), "test", None).expect("the other state dir's");
		assert_eq!((taken.width, taken.height), (16, 8));
		assert!(!store.join("a.tex").exists());
		assert_eq!(std::fs::read(own.join("a.tex")).unwrap(), bytes, "a name of the same file");
		assert!(take_from(vec![(store.join("b.tex"), true)].into_iter(), &own.join("b.tex"), "test", None).is_none());
	}

	#[test]
	fn local_files_are_cached_by_content_and_streamed_from_disk() {
		let state = FixtureState::new("local-tex-cache");
		let gpu = std::sync::Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = super::super::Renderer::new(gpu, assets).expect("a renderer");
		let png_a = state.path().join("a.png");
		let png_b = state.path().join("b.png");
		let red = [240u8, 30, 20, 255].repeat(32 * 32);
		crate::output::write_png(&png_a, 32, 32, &red, true).unwrap();
		std::fs::copy(&png_a, &png_b).unwrap();
		// First load writes a content-addressed .tex file and returns an on-disk GpuTexture for residency
		let tex_a = renderer.make_texture(&file_uri(&png_a), TextureUse::Color).unwrap();
		assert!(tex_a.held().is_none(), "kept on disk until residency or load_whole asks for levels");
		assert!(tex_a.max_base() > 0, "32x32 halves evenly for mip streaming");
		let tex_dir = directory_for(state.path());
		let tex_count = || std::fs::read_dir(&tex_dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|ext| ext == "tex")).count();
		assert_eq!(tex_count(), 1, "one .tex written for png_a");
		// Identical bytes at another path reuse the exact same .tex file
		let tex_b = renderer.make_texture(&file_uri(&png_b), TextureUse::Color).unwrap();
		assert!(tex_b.held().is_none());
		assert_eq!(tex_count(), 1, "identical bytes at png_b share the same .tex");
		// Rewriting png_a in place with different pixels (same 32x32 size) writes a new .tex
		let green = [20u8, 220, 40, 255].repeat(32 * 32);
		crate::output::write_png(&png_a, 32, 32, &green, true).unwrap();
		let tex_a2 = renderer.make_texture(&file_uri(&png_a), TextureUse::Color).unwrap();
		assert!(tex_a2.held().is_none());
		assert_eq!(tex_count(), 2, "rewritten local file gets a new content-addressed .tex");
		// A truncated/corrupted .tex (simulated dying writer) is rejected by open() and recreated cleanly
		let raw_green = std::fs::read(&png_a).unwrap();
		let green_tex = tex_dir.join(local_name(&file_uri(&png_a), &raw_green, TextureUse::Color, renderer.gpu.supports_bc()));
		let whole = std::fs::read(&green_tex).unwrap();
		std::fs::write(&green_tex, &whole[..HEADER - 4]).unwrap();
		assert!(open(&green_tex, "corrupt").is_none(), "truncated header rejected");
		std::fs::write(&green_tex, &whole[..whole.len() - 1]).unwrap();
		assert!(open(&green_tex, "truncated").is_none(), "truncated payload rejected");
		let mut wrong_magic = whole.clone();
		wrong_magic[..8].copy_from_slice(b"RORTEX0\0");
		std::fs::write(&green_tex, &wrong_magic).unwrap();
		assert!(open(&green_tex, "old-version").is_none(), "older layout magic rejected");
		let healed = renderer.make_texture(&file_uri(&png_a), TextureUse::Color).unwrap();
		assert!(healed.held().is_none());
		assert_eq!(std::fs::read(&green_tex).unwrap(), whole, "corrupt .tex replaced cleanly on next load");
		drop((tex_a, tex_b, tex_a2, healed, renderer));
	}

	/// What the program supplies for an asset is not the asset's download: it neither draws the texture kept of that nor leaves
	/// one of its own in its place.
	#[test]
	fn a_supplied_texture_and_a_downloaded_one_do_not_share_a_file() {
		let state = FixtureState::new("supplied-texture");
		let gpu = std::sync::Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let config = r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) };
		let renderer = super::super::Renderer::new(gpu.clone(), r_object_assets::Assets::with_provided(config)).expect("a renderer");
		let folder = directory_for(state.path());
		std::fs::create_dir_all(&folder).unwrap();
		let names = || {
			let mut names: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name()).filter(|name| name.to_string_lossy().ends_with(".tex")).collect();
			names.sort();
			names
		};
		// the texture of asset 7's download, 32 x 32
		let mut image = r_object_image::Image::from_rgba8(32, 32, [240, 30, 20, 255].repeat(32 * 32));
		r_object_image::generate_mips(&mut image);
		let downloaded = folder.join(name("rbxassetid://7", TextureUse::Color, gpu.supports_bc()));
		assert!(write(&downloaded, &image, TextureUse::Color));
		let (kept, bytes) = (names(), std::fs::read(&downloaded).unwrap());
		for uri in ["rbxassetid://7", "rbxassetid://8"] {
			renderer.assets.provide(uri, crate::output::encode_png(16, 16, &[20, 30, 240, 255].repeat(16 * 16), true).unwrap()).unwrap();
			let supplied = renderer.make_texture(uri, TextureUse::Color).unwrap();
			assert_eq!((supplied.width, supplied.held().is_some()), (16, true), "{uri}");
		}
		// a roughness map takes in what its normal map has lost, so a supplied one of either is enough
		let rough = |normal, roughness| super::super::texels::rough_key(Some(normal), None, roughness);
		let supplied = |key: String| super::super::downloads::is_supplied(&renderer.assets, &key);
		assert!(supplied(rough("rbxassetid://7", "rbxassetid://9")) && supplied(rough("rbxassetid://9", "rbxassetid://8")));
		assert!(!supplied(rough("rbxassetid://9", "rbxassetid://10")));
		// and so is a supplied metalness map, which lies in the same blocks
		let beside = |metalness| super::super::texels::rough_key(Some("rbxassetid://9"), Some(metalness), "rbxassetid://10");
		assert!(supplied(beside("rbxassetid://8")) && !supplied(beside("rbxassetid://11")));
		assert_eq!((names(), std::fs::read(&downloaded).unwrap()), (kept, bytes));
		renderer.assets.forget_provided();
		assert_eq!(renderer.make_texture("rbxassetid://7", TextureUse::Color).unwrap().width, 32, "the download's own again");
	}

	#[test]
	fn concurrent_writers_of_one_texture_file_succeed_cleanly() {
		let fixture = FixtureState::new("texture-race");
		let directory = fixture.path();
		let path = directory.join("shared.tex");
		let rgba: Vec<u8> = (0..32 * 32 * 4).map(|index| (index * 11 % 251) as u8).collect();
		let mut image = r_object_image::Image::from_rgba8(32, 32, rgba);
		r_object_image::generate_mips(&mut image);
		let expected = super::super::texels::Kept::of(&image, TextureUse::Color).unwrap().bytes().to_vec();
		std::thread::scope(|scope| {
			let handles: Vec<_> = (0..6)
				.map(|_| {
					let path = &path;
					let image = &image;
					scope.spawn(move || {
						for _ in 0..8 {
							assert!(write(path, image, TextureUse::Color));
						}
					})
				})
				.collect();
			for handle in handles {
				handle.join().unwrap();
			}
		});
		assert_eq!(std::fs::read(&path).unwrap(), expected);
		assert!(open(&path, "shared").is_some());
	}
