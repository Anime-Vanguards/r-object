	use super::*;
	use crate::render::fixture_state::FixtureState;
	use crate::render::camera::CameraSpec;
	use crate::render::lightgrid;

	fn block(min: [f32; 3], max: [f32; 3]) -> Arc<Part> {
		Arc::new(lightgrid::tests::block(min.into(), max.into()))
	}

	fn camera(eye: [f32; 3], target: [f32; 3], fov: f32) -> Camera {
		CameraSpec::LookAt { eye, target, fov }.place(None, 1024, 1024)
	}

	fn middle(parts: Vec<Arc<Part>>, camera: &Camera, last: Option<LightBox>) -> LightBox {
		LightBox { focus: Vec3::ZERO, ..LightBox::ahead(&Scene { parts, ..Default::default() }, camera, 1.0, last) }
	}

	const NONE: Option<LightBox> = None;
	const fn at(x: f32, y: f32, z: f32) -> LightBox {
		LightBox::at(Vec3::new(x, y, z), Vec3::ZERO)
	}

	/// A board case in a Roblox client (0.747): the sky closes a pillar's face from 128 studs up, the box's bottom.
	#[test]
	fn a_tall_pillars_box_starts_at_its_third_chunk() {
		let pillar = vec![block([-50.0, 0.0, -5050.0], [50.0, 400.0, -4950.0]), block([-1000.0, -1.0, -6000.0], [1000.0, 0.0, -4000.0])];
		let view = CameraSpec::LookAt { eye: [0.0, 300.0, -4400.0], target: [0.0, 200.0, -5000.0], fov: 50.0 }.place(None, 640, 360);
		let found = LightBox::ahead(&Scene { parts: pillar, ..Default::default() }, &view, 640.0 / 360.0, NONE);
		assert_eq!(found.corners().0.y, 128.0);
	}

	/// Views taken in Studio and a Roblox client (0.750): where the closed square under a plate 4,096 studs
	/// across lay.
	#[test]
	fn the_box_lies_ahead_at_the_nearest_thing_in_the_picture() {
		let plate = || vec![block([-2048.0, -4.0, -2048.0], [2048.0, 0.0, 2048.0])];
		let tilted = |degrees: f32| {
			let (sin, cos) = degrees.to_radians().sin_cos();
			camera([0.0, -1100.0, 0.0], [0.0, -1100.0 + 1000.0 * cos, -1000.0 * sin], 86.0)
		};
		assert_eq!(middle(plate(), &tilted(20.0), NONE), at(0.0, -64.0, -384.0));
		// (a part 20 studs ahead takes it to the camera; the same part behind the camera does not)
		let marker = |along: f32| {
			let (sin, cos) = 20f32.to_radians().sin_cos();
			let (y, z) = (-1100.0 + along * cos, -along * sin);
			let mut parts = plate();
			parts.push(block([7.0, y - 1.0, z - 1.0], [9.0, y + 1.0, z + 1.0]));
			parts
		};
		assert_eq!(middle(marker(20.0), &tilted(20.0), NONE), at(0.0, -1088.0, 0.0));
		assert_eq!(middle(marker(-20.0), &tilted(20.0), NONE), at(0.0, -64.0, -384.0));
		// (one part by its nearest point, not its middle)
		assert_eq!(middle(vec![block([0.0, -4.0, -2048.0], [2048.0, 0.0, 0.0])], &tilted(20.0), NONE), at(0.0, -64.0, -384.0));
		// (a plate the picture shows any of counts by its nearest point, over the camera here; one it shows nothing of does not)
		let wide = camera([0.0, -300.0, 0.0], [0.0, 0.0, -700.0], 60.0);
		let corners = || (-8..8).flat_map(|x| (-8..8).map(move |z| [x as f32 * 256.0, z as f32 * 256.0]));
		let tiles = || corners().map(|[x, z]| block([x, -4.0, z], [x + 256.0, 0.0, z + 256.0])).collect::<Vec<_>>();
		assert_eq!(middle(tiles(), &wide, NONE).middle.y, -192.0);
		let far = |fov: f32| middle(tiles(), &camera([0.0, -300.0, 0.0], [0.0, 0.0, -1536.0], fov), NONE).middle.z;
		assert_eq!([18.0, 12.0, 10.0, 5.0, 4.0].map(far), [-896.0, -896.0, -1152.0, -1152.0, -1152.0]);
		let row = [64.0, 192.0, 320.0, 448.0, 704.0, 1024.0].map(|far| block([-52.0, -4.0, -far - 24.0], [-4.0, 0.0, -far + 24.0]));
		assert_eq!(middle(row.to_vec(), &wide, NONE), at(0.0, -128.0, -384.0));
		// (64 studs past the 56 to the plate)
		assert_eq!(middle(plate(), &camera([0.0, -60.0, 0.0], [0.0, -50.0, -100.0], 70.0), NONE), at(0.0, -64.0, -128.0));
	}

	#[test]
	fn the_box_holds_until_its_point_is_a_chunk_off() {
		let mut last = NONE;
		for (x, expected) in [(0.0, 0.0), (72.0, 0.0), (120.0, 0.0), (136.0, 128.0), (200.0, 128.0), (56.0, 128.0), (0.0, 128.0), (-56.0, 0.0), (-72.0, 0.0)] {
			last = Some(LightBox::following(Vec3::new(x, -4.0, 0.0), Vec3::Y, last));
			assert_eq!(last.map(|last| last.middle), Some(Vec3::new(expected, 0.0, 0.0)), "at x {x}");
		}
		// (a chunk over the middle along Z moves it along X too; a chunk under it, as above, does not)
		assert_eq!(LightBox::following(Vec3::new(56.0, -54.0, 0.0), Vec3::X, Some(at(0.0, -64.0, -128.0))), at(128.0, -64.0, 0.0));
	}

	/// A ladder of roofs a chunk apart in a Roblox client (0.750): the box's middle as a level camera goes up and comes down.
	#[test]
	fn the_box_goes_up_and_down_a_chunk_behind() {
		let mut last = NONE;
		let up = [(0.0, 0.0), (24.0, 0.0), (40.0, 0.0), (56.0, 0.0), (72.0, 64.0), (104.0, 64.0), (120.0, 64.0), (136.0, 128.0), (168.0, 128.0), (184.0, 128.0), (200.0, 192.0)];
		let down = [(184.0, 192.0), (136.0, 192.0), (120.0, 128.0), (72.0, 128.0), (56.0, 64.0), (24.0, 64.0), (0.0, 64.0)];
		for (y, middle) in up.into_iter().chain(down) {
			let light_box = LightBox::following(Vec3::new(0.0, y, -19.0), Vec3::NEG_Z, last);
			assert_eq!(light_box.middle.y, middle, "at y {y}");
			last = Some(light_box);
		}
	}

	/// The second slant capture: a clip's box goes on from its last frame's, view by view; a still's starts anew. Asked again
	/// for the same frame it is the same.
	#[test]
	fn a_clip_keeps_its_box_and_a_still_does_not() {
		if !enabled() {
			return;
		}
		let frame = |z: f32| {
			let scene = Scene { parts: vec![block([-1.0, -96.0, z - 1.0], [1.0, -94.0, z])], ..Default::default() };
			let view = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, -95.0, z + 20.0], target: [0.0, -95.0, z - 80.0], fov: 100.0 }, ..Default::default() };
			(scene, [view.clone(), view])
		};
		let kept = Mutex::default();
		let middles = |z: f32, kept: Option<&Mutex<KeptBoxes>>| {
			let (scene, views) = frame(z);
			of_views(&scene, &views, None, kept).into_iter().map(|light_box| light_box.unwrap().middle.z).collect::<Vec<_>>()
		};
		for (z, expected) in [(0.0, 0.0), (-40.0, 0.0), (-80.0, -128.0), (-180.0, -128.0), (-220.0, -256.0), (-100.0, -256.0), (60.0, 0.0), (140.0, 0.0)] {
			assert_eq!(middles(z, Some(&kept)), [expected; 2], "at z {z}");
			assert_eq!(middles(z, Some(&kept)), [expected; 2], "again at z {z}");
		}
		assert_eq!(middles(-40.0, None), [-128.0; 2]);
		// (a live scene's frame asks twice and looks once: again only for its next state, or another camera)
		let kept = Mutex::default();
		let live = |z: f32, generation: u64, at: f32| {
			let (mut scene, _) = frame(z);
			scene.live_edits.0 = Some(crate::scene::LiveSceneEdits { walk_id: 1, generation, ..Default::default() });
			of_views(&scene, &frame(at).1, None, Some(&kept))[0].unwrap().middle.z
		};
		assert_eq!([live(0.0, 1, 0.0), live(0.0, 1, 0.0)], [0.0; 2]);
		assert_eq!(live(-300.0, 1, 0.0), 0.0, "the same state is not looked at again");
		assert_eq!(live(-300.0, 2, 0.0), live(-300.0, 2, 0.0));
		assert_ne!(live(-300.0, 2, 0.0), 0.0, "its next state is");
		// (past the block, where its box is another one)
		let past = live(-300.0, 2, -600.0);
		assert_ne!(past, live(-300.0, 2, 0.0), "so is another camera's");
		assert_eq!([past, live(-300.0, 3, -600.0)], [-640.0; 2]);
	}

	/// Two roofed floors 2,304 studs apart, each seen from under its roof: both dark, as a Roblox client draws them, drawn in
	/// one render, each in its own, and each from the preparation the other's render kept.
	#[test]
	fn each_view_reads_its_own_box() {
		if !enabled() {
			return;
		}
		let state = FixtureState::new("light-box");
		let renderer = || {
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
			crate::render::Renderer::new(crate::render::test_gpu(), assets).expect("a renderer")
		};
		let slab = |y: f32, z: f32| block([-48.0, y - 2.0, z - 48.0], [48.0, y + 2.0, z + 48.0]);
		let mut scene = Scene { parts: vec![slab(-2.0, 0.0), slab(26.0, 0.0), slab(-2.0, -2304.0), slab(26.0, -2304.0)], ..Default::default() };
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient) = (Vec3::ZERO, Vec3::splat(0.7));
		(environment.brightness, environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0, 0.0);
		let view = |z: f32| ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 12.0, z - 0.05], target: [0.0, 0.0, z], fov: 50.0 }, bloom: false, ..Default::default() };
		let views = [view(0.0), view(-2304.0)];
		let draw = |renderer: &crate::render::Renderer, views: &[ViewRequest]| renderer.render(&scene, views).unwrap().0.into_iter().map(|image| image.rgba).collect::<Vec<_>>();
		let both = draw(&renderer(), &views);
		for (index, rgba) in both.iter().enumerate() {
			let brightest = rgba.chunks(4).flat_map(|pixel| &pixel[..3]).max();
			assert!(brightest <= Some(&4), "view {index}: {brightest:?} under its roof");
		}
		let kept = renderer();
		for index in [0, 1, 0] {
			assert!(draw(&kept, &views[index..=index])[0] == both[index], "view {index} alone");
		}
	}

	/// What lies outside the box blocks nothing within it and adds no voxel, wherever it is.
	#[test]
	fn parts_far_off_leave_the_grid_as_it_is() {
		let sun = lightgrid::grid_sun(&Scene::default());
		let floor = [block([-48.0, -4.0, -48.0], [48.0, 0.0, 48.0]), block([-48.0, 24.0, -48.0], [48.0, 28.0, 48.0])];
		let near = Scene { parts: floor.to_vec(), ..Default::default() };
		let mut parts = floor.to_vec();
		parts.push(block([-48.0, 34.0, -2352.0], [48.0, 38.0, -2256.0]));
		let far = Scene { parts, ..Default::default() };
		let read = |scene: &Scene, light_box| lightgrid::build_in(scene, None, false, sun, light_box).map(|grid| {
			let voxel = ((Vec3::new(2.0, 6.0, 2.0) - grid.origin) / lightgrid::VOXEL).floor();
			grid.values[voxel.x as usize + grid.dims[0] * (voxel.y as usize + grid.dims[1] * voxel.z as usize)]
		});
		let here = Some(at(0.0, 0.0, 0.0));
		assert_eq!(read(&near, here), Some(0));
		assert_eq!(read(&far, here), Some(0));
		let grid = lightgrid::build_in(&far, None, false, sun, here).unwrap();
		let alone = lightgrid::build_in(&near, None, false, sun, here).unwrap();
		assert!((grid.origin, grid.dims) == (alone.origin, alone.dims) && grid.values == alone.values && grid.sun == alone.sun, "{:?}", grid.dims);
		let there = Vec3::new(0.0, 0.0, -2304.0);
		let there = Some(LightBox::at(there, there));
		assert!(lightgrid::build_in(&near, None, false, sun, there).is_none());
		assert_ne!(lightgrid::key(&far, sun, here), lightgrid::key(&far, sun, there));
	}

	/// A part over the box's top blocks none of the sky within it, whether the sun's chunks take the grid that high or not.
	#[test]
	fn the_sky_starts_at_the_boxs_top() {
		let sun = lightgrid::grid_sun(&Scene::default());
		let scene = Scene { parts: vec![block([-96.0, 60.0, -96.0], [96.0, 64.0, 96.0]), block([-96.0, 16.0, 200.0], [96.0, 20.0, 296.0])], ..Default::default() };
		let under = |light_box: LightBox, sun, point: Vec3| {
			let grid = lightgrid::build_in(&scene, None, true, sun, Some(light_box)).unwrap();
			grid.check(&scene, sun, Some(light_box));
			assert_eq!(Some(grid.place()), lightgrid::place_in(&scene, Some(light_box), sun));
			let voxel = ((point - grid.origin) / lightgrid::VOXEL).floor();
			(grid.values[voxel.x as usize + grid.dims[0] * (voxel.y as usize + grid.dims[1] * voxel.z as usize)], grid.dims[1])
		};
		let (high, low) = (Vec3::new(2.0, 50.0, 2.0), Vec3::new(2.0, 10.0, 250.0));
		let below = LightBox::at(Vec3::new(0.0, -128.0, 0.0), Vec3::ZERO);
		assert_eq!(under(at(0.0, 0.0, 0.0), sun, high).0, 0);
		assert_eq!(under(at(0.0, 0.0, 0.0), sun, low).0, 0);
		assert_eq!(under(below, sun, high).0, 255, "over the box's top");
		let middle = LightBox::at(Vec3::new(0.0, -64.0, 0.0), Vec3::new(0.0, 64.0, 0.0));
		assert_eq!(under(middle, sun, high).0, 0);
		let scene = |min, max| Scene { parts: vec![block(min, max)], ..Default::default() };
		let lone = lightgrid::place_in(&scene([-96.0, 16.0, -96.0], [96.0, 200.0, 96.0]), Some(below), sun).unwrap();
		assert_eq!((lone.sky_layers, lone.sun_apart), (0, false));
		let apart = lightgrid::place_in(&scene([-2000.0; 3], [2000.0; 3]), Some(LightBox::at(Vec3::ZERO, Vec3::new(1024.0, 0.0, 0.0))), sun).unwrap();
		assert!(apart.sun_apart && apart.dims == [256, 64, 256], "{apart:?}");
	}

	/// A grid that carries the sun goes on to what reads it. A plate whose top is 2 studs under the lowest chunk reads 6 studs up, within
	/// it; a lit GUI reads it on a part that isn't drawn too, and a BillboardGui wherever it stands.
	#[test]
	fn the_suns_grid_goes_on_to_plates_just_past_the_chunks_and_to_lit_guis() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{UDim, UDim2, Vector3};
		let sun = Some(Vec3::new(0.26, 0.96, 0.0).normalize());
		let roof = [[-32.0, 100.0, -32.0], [32.0, 104.0, 32.0]];
		let bottom = |scene: &Scene| lightgrid::place_in(scene, Some(at(0.0, 0.0, 0.0)), sun).unwrap().origin.y;
		let alone = bottom(&Scene { parts: vec![block(roof[0], roof[1])], ..Default::default() });
		assert_eq!(alone, 92.0);
		let mut plate = lightgrid::tests::block(Vec3::new(-8.0, -132.0, -8.0), Vec3::new(8.0, -130.0, 8.0));
		plate.cast_shadow = false;
		assert_eq!(bottom(&Scene { parts: vec![block(roof[0], roof[1]), Arc::new(plate)], ..Default::default() }), -128.0);

		let held = |gui: Option<InstanceBuilder>| {
			let mut model = ModelBuilder::new("Scene");
			model.part(&PartSpec { cframe: glam::Affine3A::from_translation(Vec3::new(0.0, 102.0, 0.0)), size: Vec3::new(64.0, 4.0, 64.0), ..Default::default() });
			let holder = model.part(&PartSpec { cframe: glam::Affine3A::from_translation(Vec3::ZERO), size: Vec3::splat(4.0), transparency: 1.0, ..Default::default() });
			if let Some(gui) = gui {
				model.child(holder, gui.with_property("LightInfluence", 1.0f32).with_child(InstanceBuilder::new("Frame")));
			}
			bottom(&crate::scene::extract::extract(&model.into_document()))
		};
		let billboard = || InstanceBuilder::new("BillboardGui").with_property("Size", UDim2::new(UDim::new(4.0, 0), UDim::new(4.0, 0)));
		assert_eq!(held(None), 92.0);
		assert_eq!(held(Some(InstanceBuilder::new("SurfaceGui"))), -32.0);
		assert_eq!(held(Some(billboard())), -32.0);
		assert_eq!(held(Some(billboard().with_property("StudsOffsetWorldSpace", Vector3::new(0.0, 60.0, 0.0)))), 32.0);
	}

	/// The grid grows away from the sun along every axis, in steps of 32 studs, and not towards it: a plate 150 studs to each side of the
	/// roof and 40 under it.
	#[test]
	fn the_suns_grid_grows_away_from_the_sun_along_every_axis() {
		let bounds = |sun: Vec3, side: Vec3| {
			let mut plate = lightgrid::tests::block(side * 150.0 + Vec3::new(-2.0, 58.0, -2.0), side * 150.0 + Vec3::new(2.0, 62.0, 2.0));
			plate.cast_shadow = false;
			let scene = Scene { parts: vec![block([-32.0, 100.0, -32.0], [32.0, 104.0, 32.0]), Arc::new(plate)], ..Default::default() };
			let place = lightgrid::place_in(&scene, Some(at(0.0, 0.0, 0.0)), Some(sun.normalize())).unwrap();
			(place.origin, place.origin + Vec3::from(place.dims.map(|voxels| voxels as f32)) * lightgrid::VOXEL)
		};
		for (x, z) in [(1.0f32, 1.0f32), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
			let sun = Vec3::new(0.5 * x, 0.6, 0.6 * z);
			let away = Vec3::new(-x, 0.0, -z);
			// (towards the sun it keeps the roof's edge and the open voxels beside it)
			assert_eq!(bounds(sun, -away), (Vec3::new(-48.0, 32.0, -48.0), Vec3::new(48.0, 108.0, 48.0)), "the plate on the side of the sun {sun}");
			let reach = |away: f32| if away > 0.0 { (-48.0, 160.0) } else { (-160.0, 48.0) };
			let ((low_x, high_x), (low_z, high_z)) = (reach(away.x), reach(away.z));
			assert_eq!(bounds(sun, away), (Vec3::new(low_x, 32.0, low_z), Vec3::new(high_x, 108.0, high_z)), "the plate away from the sun {sun}");
		}
	}

	/// Emitters, beams and trails the world lights take the sun's shade through the grid as GUIs do, so it goes on to them; ones it doesn't
	/// light, and a LightInfluence that is no number, leave it where it is.
	#[test]
	fn the_suns_grid_goes_on_to_lit_emitters_beams_and_trails() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use crate::scene::trails::TrailPoint;
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::NumberRange;
		let sun = Some(Vec3::new(0.26, 0.96, 0.0).normalize());
		let scene = |class: &str, light: f32| {
			let mut model = ModelBuilder::new("Scene");
			model.part(&PartSpec { cframe: glam::Affine3A::from_translation(Vec3::new(0.0, 102.0, 0.0)), size: Vec3::new(64.0, 4.0, 64.0), ..Default::default() });
			let holder = model.part(&PartSpec { cframe: glam::Affine3A::from_translation(Vec3::new(0.0, 14.5, 0.0)), size: Vec3::splat(2.0), transparency: 1.0, ..Default::default() });
			let ends = [(); 2].map(|()| model.child(holder, InstanceBuilder::new("Attachment")));
			let effect = InstanceBuilder::new(class).with_property("LightInfluence", light);
			let effect = if class == "ParticleEmitter" { effect.with_property("Speed", NumberRange::new(0.0, 0.0)) } else { effect };
			let effect = model.child(holder, if class == "SurfaceGui" { effect.with_child(InstanceBuilder::new("Frame")) } else { effect });
			if class == "Beam" || class == "Trail" {
				model.set(effect, "Attachment0", ends[0]);
				model.set(effect, "Attachment1", ends[1]);
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			for trail in &mut scene.trails {
				let point = |time: f32, y: f32| TrailPoint { time, position0: Vec3::new(0.0, y, 0.0), position1: Vec3::new(0.0, y + 2.0, 0.0), starts_strip: false };
				trail.points = vec![point(0.0, 14.0), point(0.1, 12.0)];
			}
			scene
		};
		let bottom = |scene: &Scene| lightgrid::place_in(scene, Some(at(0.0, 0.0, 0.0)), sun).unwrap().origin.y;
		for class in ["ParticleEmitter", "Beam", "Trail"] {
			let lit = scene(class, 1.0);
			assert_eq!(lit.particles.len() + lit.beams.len() + lit.trails.len(), 1, "{class}");
			assert_eq!(bottom(&lit), 0.0, "a lit {class}");
			assert_eq!(bottom(&scene(class, 0.0)), 92.0, "an unlit {class}");
		}

		// a particle counts where it was sent out from, not only where its emitter is now
		let mut moved = scene("ParticleEmitter", 1.0);
		let emitter = &mut moved.particles[0];
		let birth = crate::scene::playback::Birth { at: 0.0, born: 0.0, spawned: 0.0, cframe: emitter.cframe, velocity: Vec3::ZERO, spin: Vec3::ZERO, stream: 0, index: 0, size: emitter.size, follow: None };
		emitter.births = Some(Arc::new([birth].into()));
		emitter.cframe.translation.y = 90.0;
		assert_eq!(bottom(&moved), 0.0);
		moved.particles[0].births = None;
		assert_eq!(bottom(&moved), 64.0);

		let mut gui = scene("SurfaceGui", 1.0);
		assert_eq!(bottom(&gui), 0.0);
		assert!(lightgrid::any_lit_gui(&gui));
		gui.guis[0].light_influence = f32::NAN;
		assert_eq!(bottom(&gui), 92.0);
		assert!(!lightgrid::any_lit_gui(&gui));

		// one that bobs within a voxel asks for the same grid, one that goes on for another
		let mut bobs = scene("ParticleEmitter", 1.0);
		let made_for = |scene: &Scene| lightgrid::MadeFor::new(scene, Some(at(0.0, 0.0, 0.0)), sun);
		let before = made_for(&bobs);
		bobs.particles[0].cframe.translation += glam::Vec3A::splat(0.05);
		assert_eq!(made_for(&bobs), before);
		bobs.particles[0].cframe.translation.y += 40.0;
		assert_ne!(made_for(&bobs), before);
	}
