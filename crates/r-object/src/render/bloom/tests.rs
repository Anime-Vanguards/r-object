	use super::*;

	/// The picture the chain's fits per run were made at
	const SIZE: (u32, u32) = (1644, 1116);

	fn bloom_of(effects: Vec<PostEffect>) -> Bloom {
		bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::top(), SIZE.0, SIZE.1)
	}

	/// A cutscene lights its impact with a Size-60 Intensity-8 BloomEffect in the Camera over
	/// the cutscene's own Intensity-1 bloom in the Lighting: Studio draws the two as one of Intensity
	/// 9 at Size 60, in either order (bloom-combine).
	#[test]
	fn several_blooms_act_as_one() {
		let bloom = |intensity, size, threshold| PostEffect::Bloom { intensity, size, threshold };
		let one = bloom_of(vec![bloom(9.0, 60.0, 1.0)]);
		for pair in [vec![bloom(1.0, 24.0, 2.0), bloom(8.0, 60.0, 1.0)], vec![bloom(8.0, 60.0, 1.0), bloom(1.0, 24.0, 2.0)]] {
			assert_eq!(bloom_of(pair), one);
		}
		assert_eq!(bloom_of(vec![bloom(0.0, 24.0, 2.0)]).level_count(), 0, "Intensity 0 removes every halo");
		assert_eq!(bloom_of(Vec::new()).level_count(), 4, "the built-in bloom keeps 3.69 levels at 1644 x 1116");
	}

	/// Studio's built-in glow is a BloomEffect at its defaults: a scene with a BloomEffect of Intensity 1, Size 24 and
	/// Threshold 2 is drawn as the same scene without one (the recordings [`BUILT_IN_GLOW`] names).
	#[test]
	fn the_built_in_glow_is_a_bloom_effect_at_its_defaults() {
		let built_in = bloom_of(Vec::new());
		let effect = bloom_of(vec![PostEffect::Bloom { intensity: 1.0, size: 24.0, threshold: 2.0 }]);
		assert_eq!(effect, built_in);
	}

	/// The levels follow Size times √(width x height): a view twice as wide keeps what one twice as tall does, and a Size twice
	/// as large in a picture half as wide and tall the same levels (the recordings [`bloom_levels`] names). The last level's shares are worked out from
	/// [`BLOOM_SIZE_SCALE`], not read off a recording: a new scale needs them worked out again.
	#[test]
	fn a_larger_picture_keeps_more_levels() {
		let at = |size: f32, width: u32, height: u32| bloom_parameters(&Environment { effects: vec![PostEffect::Bloom { intensity: 1.0, size, threshold: 2.0 }], ..Default::default() }, &Quality::top(), width, height);
		let built_in = |width: u32, height: u32| bloom_parameters(&Environment::default(), &Quality::top(), width, height);
		for (width, height, levels, last) in [(644, 404, 3, 0.280), (1288, 404, 3, 0.780), (1924, 1124, 4, 0.808), (2880, 1620, 5, 0.363)] {
			let bloom = built_in(width, height);
			assert_eq!(bloom.level_count(), levels, "{width} x {height}");
			assert!((bloom.levels[levels - 1] - last).abs() < 0.005, "{width} x {height}: the last level at {}", bloom.levels[levels - 1]);
			assert_eq!(bloom.levels, at(24.0, width, height).levels);
		}
		assert_eq!(at(24.0, 1288, 404).levels, at(24.0, 644, 808).levels);
		assert_eq!(at(48.0, 640, 360).levels, at(24.0, 1280, 720).levels);
	}

	/// The most light Roblox's scene target holds is one number wherever light is limited: the glow's cap, a surface's (common.wgsl), a
	/// particle's, and the top of the target's 1023 steps of √light.
	#[test]
	fn what_the_scene_target_holds_is_one_number() {
		assert!(include_str!("../../../shaders/common.wgsl").contains(&format!("const EXPOSED_CAP: f32 = {BLOOM_CAP:?};")), "common.wgsl's EXPOSED_CAP isn't {BLOOM_CAP}");
		assert_eq!(crate::scene::particles::EMISSION_CAP, BLOOM_CAP);
		assert!(((super::super::SCENE_STEP * 1023.0).powi(2) - BLOOM_CAP).abs() < 0.002);
	}

	/// A BloomEffect of Size 0 glows as one of Size 7: the levels a bar's recorded glow needs at Size 0 in three pictures, and at Size 4 in
	/// a fourth.
	/// Source: studio-automation, a white bar 48 pixels wide under a BloomEffect of Threshold 1 at display scale 1
	#[test]
	fn a_bloom_has_a_least_size() {
		let count = |size: f32, width: f32, height: f32| bloom_levels(size, (width * height).sqrt()).iter().sum::<f32>();
		for (size, width, height, recorded) in [(0.0, 966.0, 606.0, 1.09), (0.0, 1288.0, 808.0, 1.50), (4.0, 1608.0, 1238.0, 1.97), (0.0, 1924.0, 1124.0, 2.03)] {
			let kept = count(size, width, height);
			assert!((kept - recorded).abs() < 0.015, "Size {size} in {width} x {height}: {kept} levels, {recorded} recorded");
			assert_eq!(kept, count(7.0, width, height));
			assert!(count(8.0, width, height) > kept + 0.1, "Size 8 glows more");
		}
	}

	/// How many levels a bloom keeps, as read off a bar's recorded glow in a 644 x 404 picture (the recordings [`bloom_levels`]
	/// names): one more for twice the Size, from one to five.
	#[test]
	fn a_blooms_size_is_how_many_levels_it_keeps() {
		let kept = |size: f32| bloom_levels(size, (644.0f32 * 404.0).sqrt());
		for (size, recorded) in [(12.0, 1.29), (16.0, 1.70), (24.0, 2.29), (32.0, 2.70), (40.0, 3.02), (56.0, 3.51), (80.0, 4.02)] {
			let levels = kept(size);
			let count: f32 = levels.iter().sum();
			assert!((count - recorded).abs() < 0.02, "Size {size}: {count} levels against {recorded}");
			assert!(levels.windows(2).all(|pair| pair[0] == 1.0 || pair[1] == 0.0), "only the last level has a fraction: {levels:?}");
		}
		for size in [0.0, 1.0, 4.0, 8.0] {
			assert_eq!(kept(size), [1.0, 0.0, 0.0, 0.0, 0.0], "Size {size}");
		}
		for size in [200.0, 400.0, 1000.0] {
			assert_eq!(kept(size), [1.0; 5], "Size {size}");
		}
	}

	/// The second level sees 5.75 in all channels inside a capped white source at Threshold 1.
	/// Repeat one texel at all nine samples and read the actual shader result.
	#[test]
	fn downsampling_keeps_a_uniform_bloom_level() {
		use crate::render::{BloomUniform, DevicePipelines, HDR_FORMAT, Key, test_gpu};
		use wgpu::util::DeviceExt;

		let gpu = test_gpu();
		let pipelines = DevicePipelines::take(&gpu).0;
		let device = &gpu.device;
		let bloom = bloom_of(vec![PostEffect::Bloom { intensity: 0.4, size: 24.0, threshold: 1.0 }]);
		let params = BloomUniform { source: [1.0, bloom.threshold, bloom.cap, 0.0], footprint: [1.0, 1.0, 0.0, 0.0], chain: [1.0, 1.0, 0.0, 0.0], background: [0.0; 4] };
		let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM });
		let texture = |usage| wgpu::TextureDescriptor {
			label: None,
			size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: HDR_FORMAT,
			usage,
			view_formats: &[],
		};
		// Half floats for [5.75, 5.75, 5.75, 1].
		let pixel = [0x45c0u16, 0x45c0, 0x45c0, 0x3c00];
		let input = gpu.create_texture_with_data(&texture(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST), wgpu::util::TextureDataOrder::LayerMajor, bytemuck::bytes_of(&pixel));
		let output = device.create_texture(&texture(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC));
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
		let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: None,
			layout: &pipelines.bloom_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&input.create_view(&Default::default())) },
				wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&input.create_view(&Default::default())) },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
			],
		});
		let mut encoder = device.create_command_encoder(&Default::default());
		{
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("uniform bloom"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &output.create_view(&Default::default()),
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipelines.get(Key::BloomDown));
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 8, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
		encoder.copy_texture_to_buffer(output.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &read, layout: Default::default() }, output.size());
		let submitted = gpu.submit([encoder.finish()]);
		let (sender, mapped) = std::sync::mpsc::channel();
		read.slice(..).map_async(wgpu::MapMode::Read, move |result| {
			let _ = sender.send(result);
		});
		gpu.wait_mapped(submitted, &mapped).unwrap().unwrap();
		assert_eq!(&*read.slice(..).get_mapped_range(), bytemuck::bytes_of(&pixel));
	}

	/// Nothing glows at graphics quality levels 1 to 5, 6 to 11 make the glow from smaller pictures with the Intensity before
	/// their cap, and 12 and up draw as without a level, a BloomEffect's glow and the built-in one alike.
	/// Source: studio-automation, the recordings [`Bloom::low`] names
	#[test]
	fn a_quality_level_picks_its_glow() {
		let bloom = |intensity, size, threshold| vec![PostEffect::Bloom { intensity, size, threshold }];
		let at = |level: u32, effects: Vec<PostEffect>, (width, height): (u32, u32)| bloom_parameters(&Environment { effects, ..Default::default() }, &Quality::new(level, false, true), width, height);
		for effects in [Vec::new(), bloom(4.0, 56.0, 0.5)] {
			for level in [1, 3, 5] {
				assert_eq!(at(level, effects.clone(), SIZE).level_count(), 0, "level {level}");
			}
			for level in [12, 21] {
				assert_eq!(at(level, effects.clone(), SIZE), bloom_of(effects.clone()), "level {level}");
			}
			for level in [6, 8, 11] {
				assert_eq!(at(level, effects.clone(), SIZE), at(8, effects.clone(), SIZE), "level {level}");
			}
		}
		let small = (644, 404);
		let built_in = at(8, Vec::new(), small);
		assert!(built_in.low && built_in.levels[..2] == [1.0, 0.0], "{built_in:?}");
		assert_eq!(at(8, bloom(1.0, 24.0, 2.0), small), built_in, "the built-in glow is that BloomEffect here too");
		assert_eq!(at(8, bloom(0.0, 24.0, 2.0), small).level_count(), 0, "Intensity 0 removes every halo");
		for (effects, size, second) in [(bloom(4.0, 56.0, 0.5), small, 0.505), (Vec::new(), (1280, 720), 0.195)] {
			let bloom = at(8, effects, size);
			assert!(bloom.levels[0] == 1.0 && (bloom.levels[1] - second).abs() < 0.02, "{size:?}: {:?} against {second} recorded", bloom.levels);
		}
		let strong = at(8, bloom(4.0, 56.0, 0.5), small);
		assert_eq!((strong.intensity, strong.threshold), (4.0, 0.5 * LIGHT_UNIT));
	}
