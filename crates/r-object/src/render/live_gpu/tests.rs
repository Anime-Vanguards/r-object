	use super::*;
	use crate::render::fixture_state::FixtureState;
	use crate::render::lightgrid::tests::block;
	use crate::render::{light_box, lightgrid};
	use crate::scene::{Framing, Geometry, Part, Scene};

	/// A particle keeps the Speed it was emitted with, so a live view draws one sent into it from outside also once a script has set its
	/// emitter's Speed to 0: 60 studs left of the view, sent right at 60 studs/s, in its middle after a second.
	#[test]
	fn a_live_view_keeps_the_particles_sent_into_it_before_their_emitter_slowed() {
		use crate::render::CameraSpec;
		use crate::scene::build::{ModelBuilder, PartSpec};
		use crate::scene::playback::{Action, Emit, Playback};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::NumberRange;
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 20.0], target: [0.0; 3], fov: 40.0 }.place(None, 100, 100);
		let frustums = [Frustum::new(camera.view_projection(1.0))];
		let outside = |before: f32, after: f32| {
			let mut model = ModelBuilder::new("Fx");
			let to_the_right = Affine3A::from_rotation_translation(glam::Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2), Vec3::X * -60.0);
			let arm = model.part(&PartSpec { name: "Arm".into(), size: Vec3::splat(0.2), cframe: to_the_right, ..PartSpec::default() });
			model.child(
				arm,
				InstanceBuilder::new("ParticleEmitter")
					.with_name("Jet")
					.with_property("Rate", 0.0f32)
					.with_property("Lifetime", NumberRange::new(4.0, 4.0))
					.with_property("Speed", NumberRange::new(before, before)),
			);
			let mut document = model.into_document();
			let action = |at: f32| Action { at, target: "Fx.Arm.Jet".into(), ..Default::default() };
			let actions = vec![Action { emit: Some(Emit::Count(1)), ..action(0.0) }, Action { set: [("Speed".into(), serde_json::json!([after, after]))].into(), ..action(0.5) }];
			let playback = Playback { time: 1.0, actions, ..Default::default() };
			let resolved = playback.resolve(&document).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let mut scene = crate::scene::extract::extract(&document);
			resolved.apply_history(&document, &mut scene);
			undo.restore(&mut document);
			let particles = particles::simulate(&scene.particles[0]);
			assert!(particles.len() == 1 && (particles[0].position.x - (before - 60.0)).abs() < 0.2, "at {}", particles[0].position);
			emitter_strictly_outside_frustums(&scene.particles[0], &frustums)
		};
		assert!(!outside(60.0, 0.0), "it stands in the middle of the view");
		assert!(outside(0.0, 0.0), "one that never left is outside");
		// the velocity it takes over from the part it leaves (VelocityInheritance) carries it there as well
		let mut model = ModelBuilder::new("Fx");
		let arm = model.part(&PartSpec { name: "Arm".into(), cframe: Affine3A::from_translation(Vec3::X * -60.0), ..PartSpec::default() });
		let jet = InstanceBuilder::new("ParticleEmitter").with_property("Rate", 1.0f32).with_property("Lifetime", NumberRange::new(4.0, 4.0));
		model.child(arm, jet.with_property("Speed", NumberRange::new(0.0, 0.0)).with_property("VelocityInheritance", 1.0f32));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let emitter = &mut scene.particles[0];
		let (cframe, size) = (emitter.cframe, emitter.size);
		let birth = |velocity: Vec3| crate::scene::playback::Birth { at: 0.0, born: 0.0, spawned: 0.0, cframe, velocity, spin: Vec3::ZERO, stream: 0, index: 0, size, follow: None };
		let (still, thrown) = (birth(Vec3::ZERO), birth(Vec3::X * 60.0));
		emitter.clocks = (1.0, 1.0);
		for (birth, outside) in [(still, true), (thrown, false)] {
			emitter.births = Some(Arc::new([birth].into()));
			assert_eq!(emitter_strictly_outside_frustums(emitter, &frustums), outside);
		}
	}

	/// So does one pulled into it, once a script has taken its emitter's Acceleration away.
	#[test]
	fn a_live_view_keeps_the_particles_pulled_into_it_before_their_emitter_let_go() {
		use crate::render::CameraSpec;
		use crate::scene::build::{ModelBuilder, PartSpec};
		use crate::scene::playback::{Action, Emit, Playback};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{NumberRange, Vector3};
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 20.0], target: [0.0; 3], fov: 40.0 }.place(None, 100, 100);
		let frustums = [Frustum::new(camera.view_projection(1.0))];
		let mut model = ModelBuilder::new("Fx");
		let arm = model.part(&PartSpec { name: "Arm".into(), size: Vec3::splat(0.2), cframe: Affine3A::from_translation(Vec3::X * -60.0), ..PartSpec::default() });
		let jet = InstanceBuilder::new("ParticleEmitter").with_name("Jet").with_property("Rate", 0.0f32).with_property("Lifetime", NumberRange::new(4.0, 4.0));
		model.child(arm, jet.with_property("Speed", NumberRange::new(0.0, 0.0)).with_property("Acceleration", Vector3::new(160.0, 0.0, 0.0)));
		let mut document = model.into_document();
		let action = |at: f32| Action { at, target: "Fx.Arm.Jet".into(), ..Default::default() };
		// (80 studs a second after half a second and 20 studs, and 40 more in the next)
		let actions = vec![Action { emit: Some(Emit::Count(1)), ..action(0.0) }, Action { set: [("Acceleration".into(), serde_json::json!([0, 0, 0]))].into(), ..action(31.0 / 60.0) }];
		let playback = Playback { time: 1.0, actions, ..Default::default() };
		let resolved = playback.resolve(&document).unwrap();
		let undo = resolved.apply_state(&mut document).unwrap();
		let mut scene = crate::scene::extract::extract(&document);
		resolved.apply_history(&document, &mut scene);
		undo.restore(&mut document);
		let particles = particles::simulate(&scene.particles[0]);
		assert!(particles.len() == 1 && particles[0].position.x.abs() < 0.2, "at {}", particles[0].position);
		assert!(!emitter_strictly_outside_frustums(&scene.particles[0], &frustums));
	}

	#[test]
	fn bounds_cache_matches_framing_drawn_bit_for_bit() {
		let mut rng = 0xdead_beef_cafe_1234u64;
		fn next_u64(rng: &mut u64) -> u64 {
			*rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			*rng
		}
		fn rand_f32(rng: &mut u64, lo: f32, hi: f32) -> f32 {
			let u = ((next_u64(rng) >> 40) as f32) / ((1u32 << 24) as f32);
			lo + (hi - lo) * u
		}
		let make_part = |pos: Vec3, size: Vec3| {
			Arc::new(Part { path: "P".into(), cframe: Affine3A::from_translation(pos), size, seed: 1, ..block(Vec3::ZERO, Vec3::ONE) })
		};
		let n = 64usize;
		let mut scene = Scene::default();
		for _ in 0..n {
			scene.parts.push(make_part(
				Vec3::new(rand_f32(&mut rng, -100.0, 100.0), rand_f32(&mut rng, -50.0, 50.0), rand_f32(&mut rng, -100.0, 100.0)),
				Vec3::new(rand_f32(&mut rng, 1.0, 10.0), rand_f32(&mut rng, 1.0, 10.0), rand_f32(&mut rng, 1.0, 10.0)),
			));
		}
		// three draw what no part can be as large as (far past the outliers' distance, across it as they move, and within it),
		// or two draw grounds, which move too: one the camera leaves out, one it frames a part of
		let huge = [(3, Vec3::new(50_000.0, 1.0, 1.0)), (20, Vec3::new(1_050.0, 1.0, 1.0)), (41, Vec3::new(1_025.0, 1.0, 1.0))];
		let grounds = [(7, Vec3::new(1_020.0, 1.0, 1_020.0)), (50, Vec3::new(700.0, 1.0, 700.0))];
		for halves in [&huge[..], &grounds[..]] {
			let mut drawn = vec![None; n];
			for &(index, half) in halves {
				drawn[index] = Some((-half, half));
			}
			let mut cache = BoundsCache::from_scene(&scene, &drawn);
			let assert_eq_box = |got: Option<(Vec3, Vec3)>, want: Option<(Vec3, Vec3)>, step: usize| {
				let (g, w) = (got.unwrap(), want.unwrap());
				assert_eq!([g.0.x.to_bits(), g.0.y.to_bits(), g.0.z.to_bits()], [w.0.x.to_bits(), w.0.y.to_bits(), w.0.z.to_bits()], "step {step} min");
				assert_eq!([g.1.x.to_bits(), g.1.y.to_bits(), g.1.z.to_bits()], [w.1.x.to_bits(), w.1.y.to_bits(), w.1.z.to_bits()], "step {step} max");
			};
			let assert_eq_bounds = |got: Framing, want: Framing, step: usize| {
				assert_eq_box(got.all, want.all, step);
				assert_eq_box(got.camera, want.camera, step);
			};
			assert_eq_bounds(cache.framing, scene.framing_drawn(&drawn), 0);
			let mut left_out = 0;
			for step in 1..=200 {
				let count = 1 + (next_u64(&mut rng) as usize % 8);
				let mut dirty = Vec::new();
				for _ in 0..count {
					let idx = next_u64(&mut rng) as usize % n;
					if !dirty.contains(&idx) {
						dirty.push(idx);
					}
				}
				for &idx in &dirty {
					let p = Arc::make_mut(&mut scene.parts[idx]);
					p.cframe = Affine3A::from_translation(Vec3::new(rand_f32(&mut rng, -120.0, 120.0), rand_f32(&mut rng, -60.0, 60.0), rand_f32(&mut rng, -120.0, 120.0)));
				}
				let got = cache.update_dirty(&scene, &drawn, &dirty);
				let want = scene.framing_drawn(&drawn);
				assert_eq_bounds(got, want, step);
				left_out += usize::from(want.camera != want.all);
			}
			assert_eq!(left_out > 20, halves.len() == grounds.len(), "{left_out}");
		}
	}

	/// A damaged file's parts, with a position or a Size that is no number or a Size below 0, frame nothing, and the others are
	/// framed as without them, in a still and in a live scene, where a part can be mended or break.
	#[test]
	fn parts_without_a_proper_box_frame_nothing() {
		let part = |at: Vec3, size: Vec3| Arc::new(Part { path: "P".into(), cframe: Affine3A::from_translation(at), size, seed: 1, ..block(Vec3::ZERO, Vec3::ONE) });
		let row = |count: usize| (0..count).map(|index| part(Vec3::X * (index as f32 * 10.0), Vec3::splat(4.0))).collect::<Vec<_>>();
		let framing = |parts: &[Arc<Part>]| {
			let scene = Scene { parts: parts.to_vec(), ..Default::default() };
			let still = scene.framing_drawn(&[]);
			assert_eq!(BoundsCache::from_scene(&scene, &[]).framing, still);
			still
		};
		let nothing = Framing::default();
		let nowhere = part(Vec3::splat(f32::NAN), Vec3::ONE);
		for broken in [nowhere.clone(), part(Vec3::ZERO, Vec3::splat(-4.0)), part(Vec3::ZERO, Vec3::splat(f32::NAN)), part(Vec3::ZERO, Vec3::new(f32::INFINITY, 1.0, 300.0))] {
			assert_eq!(framing(std::slice::from_ref(&broken)), nothing);
			assert_eq!(framing(&vec![broken; 12]), nothing);
		}
		for count in [3, 12] {
			let whole = framing(&row(count));
			assert!(whole.camera.is_some() && whole.all == whole.camera);
			for broken in [nowhere.clone(), part(Vec3::X * 20.0, Vec3::splat(f32::NAN)), part(Vec3::X * 20.0, Vec3::new(f32::NAN, 1.0, 300.0))] {
				let mut parts = row(count);
				parts.push(broken);
				assert_eq!(framing(&parts), whole);
			}
		}

		// one that breaks and is mended, as a ground too, in a live scene
		for size in [Vec3::splat(4.0), Vec3::new(300.0, 1.0, 300.0)] {
			let mut scene = Scene { parts: row(12), ..Default::default() };
			Arc::make_mut(&mut scene.parts[5]).size = size;
			let mut cache = BoundsCache::from_scene(&scene, &[]);
			for size in [Vec3::new(f32::NAN, 1.0, 300.0), size, Vec3::splat(f32::NAN), size, Vec3::new(f32::INFINITY, 1.0, 300.0), size] {
				Arc::make_mut(&mut scene.parts[5]).size = size;
				assert_eq!(cache.update_dirty(&scene, &[], &[5]), scene.framing_drawn(&[]), "{size:?}");
				assert_eq!(cache.update_dirty(&scene, &[], &[]), scene.framing_drawn(&[]), "{size:?}");
			}
		}
	}

	/// A mesh larger than any part can be, past the outliers' distance, doesn't frame a map: in a still, and in a live scene as
	/// it goes on. One that a part could be as large as does, however small the rest.
	#[test]
	fn a_mesh_larger_than_any_part_leaves_the_map_in_the_frame() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Enum, Vector3};

		let state = FixtureState::new("huge-mesh-frame");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).unwrap();
		// twelve blocks along X, and a beam of light over them: a thin cylinder mesh along X, `length` studs long
		let scene = |length: Option<f32>| {
			let mut model = ModelBuilder::new("Map");
			for index in 0..12 {
				model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::X * (index as f32 * 10.0 - 55.0)), size: Vec3::splat(4.0), ..Default::default() });
			}
			let beam = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::Y * 10.0), size: Vec3::ONE, ..Default::default() });
			if let Some(length) = length {
				model.child(beam, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(crate::scene::extract::mesh_type::CYLINDER)).with_property("Scale", Vector3::new(length, 1.0, 1.0)));
			}
			crate::scene::extract::extract(&model.into_document())
		};
		let width = |scene: &Scene| renderer.framing_bounds(scene).map(|(low, high)| high.x - low.x).unwrap();
		let plain = width(&scene(None));
		assert!(plain < 130.0, "{plain}");
		assert_eq!(width(&scene(Some(1_000_000.0))), plain);
		assert!((width(&scene(Some(2_000.0))) - 2_000.0).abs() < 1.0);

		// a live scene: a block moves, then the beam itself
		let kept = ClipKept::live();
		let views = [ViewRequest { width: 32, height: 32, bloom: false, ..Default::default() }];
		let mut scene = scene(Some(1_000_000.0));
		scene.live = true;
		for (part, at) in [(5, Vec3::Z * 3.0), (12, Vec3::Y * 12.0), (0, Vec3::X * -70.0), (12, Vec3::Y * 8.0)] {
			Arc::make_mut(&mut scene.parts[part]).cframe = Affine3A::from_translation(at);
			renderer.render_kept(&scene, &views, &kept).unwrap();
			let bounds = kept.live_cache.lock().as_ref().unwrap().bounds_cache.framing.camera;
			assert_eq!(bounds, renderer.framing_bounds(&scene));
			assert!(width(&scene) < 130.0, "{bounds:?}");
		}
	}

	/// A large ground under much smaller things is drawn but not framed: by a still, by a clip and by a live scene, which
	/// frame the same box; the light still reaches all of it. A small floor is framed, and so is a ground alone.
	#[test]
	fn a_large_ground_stays_out_of_the_frame_of_what_stands_on_it() {
		use crate::scene::build::{ModelBuilder, PartSpec};

		let state = FixtureState::new("ground-out-of-frame");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).unwrap();
		// `blocks` blocks 10 studs apart on a ground `ground` studs wide whose top is at 0
		let scene = |blocks: usize, ground: f32| {
			let mut model = ModelBuilder::new("Map");
			model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::Y * -8.0), size: Vec3::new(ground, 16.0, ground), ..Default::default() });
			for index in 0..blocks {
				model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(index as f32 * 10.0, 2.0, 0.0)), size: Vec3::splat(4.0), ..Default::default() });
			}
			crate::scene::extract::extract(&model.into_document())
		};
		let views = [ViewRequest { width: 32, height: 32, bloom: false, ..Default::default() }];
		let low_ground = |ground: f32| (Vec3::new(-ground, -16.0, -ground), Vec3::new(ground, 4.0, ground));
		// (a handful of parts, and enough to look for outliers among)
		for blocks in [4, 12] {
			let mut scene = scene(blocks, 2_048.0);
			let stand = |blocks: usize| (Vec3::new(-2.0, 0.0, -2.0), Vec3::new(blocks as f32 * 10.0 - 8.0, 4.0, 2.0));
			let still = renderer.render(&scene, &views).unwrap();
			assert_eq!(still.1.framed, Some([stand(blocks).0.into(), stand(blocks).1.into()]));
			assert_eq!(renderer.framing_bounds(&scene), Some(stand(blocks)));
			assert_eq!(subject_box(&renderer, &scene), Some(stand(blocks)));
			assert_eq!(scene.framing_bounds(), Some(low_ground(1_024.0)));

			let kept = ClipKept::live();
			scene.live = true;
			for (part, at) in [(1, Vec3::new(0.0, 2.0, 3.0)), (0, Vec3::new(5.0, -8.0, 0.0)), (1, Vec3::new(0.0, 6.0, 0.0))] {
				Arc::make_mut(&mut scene.parts[part]).cframe = Affine3A::from_translation(at);
				renderer.render_kept(&scene, &views, &kept).unwrap();
				let live = kept.live_cache.lock().as_ref().unwrap().bounds_cache.framing;
				assert_eq!(live.camera, renderer.framing_bounds(&scene));
				assert_eq!(live.all, scene.framing_bounds());
				assert!(live.camera.unwrap().1.x < 200.0 && live.all.unwrap().1.x > 1_000.0, "{live:?}");
			}
			for part in 1..=blocks {
				Arc::make_mut(&mut scene.parts[part]).transparency = 1.0;
			}
			renderer.render_kept(&scene, &views, &kept).unwrap();
			let live = kept.live_cache.lock().as_ref().unwrap().bounds_cache.framing;
			assert_eq!(live.camera, live.all);
			assert_eq!(live.camera, renderer.framing_bounds(&scene));
		}
		assert_eq!(renderer.framing_bounds(&scene(1, 20.0)), Some(low_ground(10.0)));
		assert_eq!(renderer.framing_bounds(&scene(0, 2_048.0)), Some((Vec3::new(-1_024.0, -16.0, -1_024.0), Vec3::new(1_024.0, 0.0, 1_024.0))));
	}

	/// A clip's moment in which only the ground shows, before a thing comes or once it is gone or faded out, doesn't widen the
	/// box of the moments that show it; in a clip that never shows more the ground is framed whole, as in a still.
	#[test]
	fn a_moment_of_the_ground_alone_leaves_a_clips_frame() {
		let state = FixtureState::new("clip-ground-alone");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).unwrap();
		let part = |at: Vec3, size: Vec3| Arc::new(Part { path: "P".into(), cframe: Affine3A::from_translation(at), size, seed: 1, ..block(Vec3::ZERO, Vec3::ONE) });
		let scene = |parts: Vec<Arc<Part>>| Scene { parts, ..Default::default() };
		let ground = part(Vec3::Y * -8.0, Vec3::new(2_048.0, 16.0, 2_048.0));
		let house = part(Vec3::Y * 10.0, Vec3::splat(20.0));
		let mut faded = house.clone();
		Arc::make_mut(&mut faded).transparency = 1.0;
		let with = scene(vec![ground.clone(), house.clone()]);
		let without = [scene(vec![ground.clone()]), scene(vec![ground.clone(), faded])];
		let framed = |scenes: &[&Scene]| clip_box(scenes.iter().map(|scene| drawn(&renderer, scene)).collect());
		let house = Some((Vec3::new(-10.0, 0.0, -10.0), Vec3::new(10.0, 20.0, 10.0)));
		assert_eq!(framed(&[&with]), house);
		for bare in &without {
			assert_eq!(framed(&[bare, &with, bare]), house);
			assert_eq!(framed(&[bare, bare]), renderer.framing_bounds(bare));
			assert_eq!(subject_box(&renderer, bare), renderer.framing_bounds(bare));
			assert!(framed(&[bare]).unwrap().1.x > 1_000.0);
		}
		// (a moment without any part adds nothing either way)
		assert_eq!(framed(&[&scene(Vec::new()), &with]), house);
		// nor where the things stand so far from the ground's middle that their moment leaves the ground out as an outlier, which
		// takes more than eight parts
		let blocks = (0..12).map(|index| part(Vec3::new(300.0 + (index % 4) as f32 * 2.0, 1.0, (index / 4) as f32 * 2.0), Vec3::splat(2.0)));
		let far = scene(std::iter::once(ground.clone()).chain(blocks).collect());
		let blocks = Some((Vec3::new(299.0, 0.0, -1.0), Vec3::new(307.0, 2.0, 5.0)));
		assert_eq!(renderer.framing_bounds(&far), blocks);
		assert_eq!(framed(&[&without[0], &far, &without[0]]), blocks);
		// a damaged thing beside the ground has no box to frame instead
		let damaged = scene(std::iter::once(ground.clone()).chain((0..12).map(|_| part(Vec3::new(300.0, f32::NAN, 0.0), Vec3::ONE))).collect());
		assert!(framed(&[&without[0], &damaged]).is_some());
	}

	/// A disc or a ring that grows has the shape of a ground once it is large enough, but no moment that shows another part has
	/// it: the clip is framed for all of it.
	#[test]
	fn a_growing_disc_is_framed_at_its_largest() {
		let state = FixtureState::new("clip-growing-disc");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).unwrap();
		// (an exact quarter turn: the disc's top is as high at every size)
		let on_its_side = Affine3A::from_mat3(glam::Mat3::from_cols(Vec3::Y, Vec3::NEG_X, Vec3::Z));
		let part = |geometry: Geometry, cframe: Affine3A, size: Vec3| Arc::new(Part { path: "P".into(), geometry, cframe, size, seed: 1, ..block(Vec3::ZERO, Vec3::ONE) });
		let disc = |across: f32| part(Geometry::Cylinder, on_its_side, Vec3::new(1.0, across, across));
		let scene = |parts: Vec<Arc<Part>>| Scene { parts, ..Default::default() };
		let framed = |scenes: &[Scene]| clip_box(scenes.iter().map(|scene| drawn(&renderer, scene)).collect()).unwrap();
		let grown = [100.0, 200.0, 300.0, 400.0, 500.0].map(|across| scene(vec![disc(across)]));
		let (low, high) = framed(&grown);
		assert!((low + Vec3::new(250.0, 0.5, 250.0)).abs().max_element() < 0.01 && (high - Vec3::new(250.0, 0.5, 250.0)).abs().max_element() < 0.01, "{low} {high}");
		// a thing beside it at first doesn't make it a ground
		let thing = part(Geometry::Block, Affine3A::from_translation(Vec3::Y * 10.0), Vec3::splat(20.0));
		assert!(framed(&[scene(vec![disc(100.0), thing]), scene(vec![disc(500.0)])]).1.x > 249.9);
		// nor does a baseplate under it, which is a ground at every moment
		let baseplate = part(Geometry::Block, Affine3A::from_translation(Vec3::Y * -8.5), Vec3::new(2_048.0, 16.0, 2_048.0));
		let (low, high) = framed(&[100.0, 200.0, 300.0, 400.0, 500.0].map(|across| scene(vec![baseplate.clone(), disc(across)])));
		assert!(low.x < -249.9 && low.z < -249.9 && high.x > 249.9 && high.z > 249.9, "{low} {high}");
	}

	/// Which grounds the camera leaves out: every large, flat and level one under what stands on them; not one they lie under, nor
	/// a tilted one. Things that spread out over their ground widen the frame bit by bit until all of it is framed.
	#[test]
	fn the_frame_grows_onto_a_ground_without_a_jump() {
		let part = |at: Vec3, size: Vec3| Arc::new(Part { path: "P".into(), cframe: Affine3A::from_translation(at), size, seed: 1, ..block(Vec3::ZERO, Vec3::ONE) });
		let ground = |x: f32| part(Vec3::new(x, -8.0, 0.0), Vec3::new(2_048.0, 16.0, 2_048.0));
		let framing = |parts: Vec<Arc<Part>>| Scene { parts, ..Default::default() }.framing_drawn(&[]);
		let camera = |parts: Vec<Arc<Part>>| framing(parts).camera.unwrap();
		let wide = |(low, high): (Vec3, Vec3)| (high - low).max_element();
		let house = part(Vec3::Y * 10.0, Vec3::splat(20.0));

		assert_eq!(wide(camera(vec![ground(0.0), house.clone()])), 20.0);
		assert_eq!(wide(camera(vec![ground(0.0), ground(2_048.0), house.clone()])), 20.0);
		let tiles = (0..64).map(|tile| part(Vec3::new((tile % 8) as f32 * 256.0 - 896.0, -1.0, (tile / 8) as f32 * 256.0 - 896.0), Vec3::new(256.0, 2.0, 256.0)));
		assert_eq!(wide(camera(tiles.chain([part(Vec3::Y * 50.0, Vec3::splat(100.0))]).collect())), 100.0);
		// beside it
		assert_eq!(wide(camera(vec![ground(4_000.0), house.clone()])), 20.0);
		// under it
		assert_eq!(wide(camera(vec![ground(0.0), part(Vec3::Y * -40.0, Vec3::splat(20.0))])), 2_048.0);
		// nothing but grounds, or nothing else that shows
		assert_eq!(wide(camera(vec![ground(0.0), ground(2_048.0)])), 4_096.0);
		let mut spawn = house.clone();
		Arc::make_mut(&mut spawn).transparency = 1.0;
		assert_eq!(wide(camera(vec![ground(0.0), spawn])), 2_048.0);
		let mut slope = ground(0.0);
		Arc::make_mut(&mut slope).cframe = Affine3A::from_rotation_z(0.2);
		assert!(wide(camera(vec![slope, house.clone()])) > 2_000.0);
		// (the light's box keeps it)
		let whole = framing(vec![ground(0.0), house.clone()]);
		assert_eq!(whole.all.map(wide), Some(2_048.0));
		let lit = Scene { parts: vec![ground(0.0), house.clone()], ..Default::default() };
		let views = [ViewRequest::default()];
		assert!(grid_sun_for(&lit, &views, &whole).is_some());
		assert!(grid_sun_for(&lit, &views, &Framing { all: whole.camera, ..whole }).is_none());

		// a second house walks away, a stud at a time, then a house sinks through the ground
		let mut widths: Vec<f32> = (0..1_000).map(|x| wide(camera(vec![ground(0.0), house.clone(), part(Vec3::new(x as f32, 10.0, 0.0), Vec3::splat(20.0))]))).collect();
		assert_eq!((widths[0], widths[200], widths[999]), (20.0, 220.0, 2_048.0));
		for pair in widths.windows(2) {
			assert!((-0.01..20.0).contains(&(pair[1] - pair[0])), "{pair:?}");
		}
		widths = (0..400).map(|y| wide(camera(vec![ground(0.0), part(Vec3::Y * (10.0 - y as f32 * 0.1), Vec3::splat(20.0))]))).collect();
		assert_eq!((widths[0], widths[399]), (20.0, 2_048.0));
		for pair in widths.windows(2) {
			assert!((-0.01..30.0).contains(&(pair[1] - pair[0])), "{pair:?}");
		}
	}

	#[test]
	fn live_decal_runs_follow_the_projection_box() {
		use crate::scene::build::{ModelBuilder, PartSpec};

		let state = FixtureState::new("live-decal-runs");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).unwrap();
		let kept = ClipKept::live();
		let views = [ViewRequest { width: 32, height: 32, bloom: false, ..Default::default() }];
		let mut skew = Affine3A::IDENTITY;
		skew.matrix3.z_axis.x = -0.5;
		let mut slight = Affine3A::IDENTITY;
		slight.matrix3.z_axis.x = -0.00005;
		let mut model = ModelBuilder::new("Plate");
		model.part(&PartSpec { cframe: skew, size: Vec3::new(1.0, 1.0, 24.0), cast_shadow: false, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.live = true;
		assert_eq!(scene.parts[0].cframe, skew);
		Arc::make_mut(&mut scene.parts[0]).decals.push(crate::scene::Decal {
			face: 0,
			texture: String::new(),
			color: Vec3::ONE,
			transparency: 0.0,
			z_index: 0,
			tiling: None,
			uv_offset: [0.0; 2],
			uv_scale: [1.0; 2],
			surface: Default::default(),
		});
		// Right also reaches the block's Back under this shear. Check fresh preparation
		// and both transitions. Even the slight shear contributes 0.0012 towards
		// Right after the box inverse divides Z by 24.
		for (frame, filtered) in [(skew, false), (Affine3A::IDENTITY, true), (slight, false), (Affine3A::from_rotation_y(0.7), true)] {
			Arc::make_mut(&mut scene.parts[0]).cframe = frame;
			renderer.render_kept(&scene, &views, &kept).unwrap();
			let cache = kept.live_cache.lock();
			let geometry = &cache.as_ref().unwrap().geometry;
			for draws in [&geometry.parts[0].draws, &geometry.draws] {
				let decal = draws.iter().find(|draw| draw.decal).unwrap();
				assert_eq!(decal.runs.is_some(), filtered, "{frame:?}");
			}
		}
	}

	/// A moving see-through FileMesh, and a Decal drawn on one, sort by the middle of the mesh's box (DrawItem::blend_point) also when
	/// only their draws are patched: a card 40 studs before its part goes from behind a block to before it and back.
	#[test]
	fn a_live_file_mesh_sorts_by_its_meshs_middle_as_it_moves() {
		use crate::render::{Background, CameraSpec};
		use crate::render::fixture_state::file_uri;
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, ContentId, Enum};

		let state = FixtureState::new("live-mesh-sort");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let (mesh, white) = (state.path().join("card.mesh"), state.path().join("white.png"));
		std::fs::write(&mesh, crate::render::recorded_mesh_sort_tests::squares(&[(Vec3::Z * 40.0, 2.0)])).unwrap();
		crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 20.0], target: [0.0; 3], fov: 10.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() }];
		for decal in [false, true] {
			let mut model = ModelBuilder::new("Sort");
			let card = model.part(&PartSpec { name: "Card".into(), size: Vec3::ONE, color: [255, 0, 0], transparency: if decal { 1.0 } else { 0.3 }, cast_shadow: false, ..Default::default() });
			model.child(card, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(crate::scene::extract::mesh_type::FILE_MESH)).with_property("MeshId", ContentId::from(file_uri(&mesh))));
			if decal {
				model.child(card, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(file_uri(&white))).with_property("Color3", Color3::new(1.0, 0.0, 0.0)).with_property("Transparency", 0.3f32));
			}
			model.part(&PartSpec { name: "Block".into(), size: Vec3::new(4.0, 4.0, 0.05), color: [0, 0, 255], transparency: 0.3, cast_shadow: false, ..Default::default() });
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.live = true;
			let kept = ClipKept::live();
			for (frame, depth) in [-1.0f32, 1.0, -1.0].into_iter().enumerate() {
				Arc::make_mut(&mut scene.parts[0]).cframe = Affine3A::from_translation(Vec3::Z * (depth - 40.0));
				let (images, _) = renderer.render_kept(&scene, &views, &kept).unwrap();
				let rgb = &images[0].rgba[(16 * 32 + 16) * 4..][..3];
				assert!(rgb[0].min(rgb[2]) > 20, "decal {decal}, frame {frame}: each shows through the other: {rgb:?}");
				assert_eq!(rgb[0] > rgb[2], depth > 0.0, "decal {decal}, frame {frame}, {depth} studs before the block: {rgb:?}");
			}
		}
	}

	#[test]
	fn live_panels_crossing_a_draw_cell_match_fresh_offsets() {
		use crate::render::CameraSpec;
		use crate::scene::build::{ModelBuilder, PartSpec};
		use crate::scene::{LivePartEdit, LiveSceneEdits};

		let state = FixtureState::new("live-cell-order");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let views = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [128.0, 0.0, 12.0], target: [128.0, 0.0, 0.0], fov: 30.0 }, bloom: false, ..Default::default() }];
		let mut model = ModelBuilder::new("Panels");
		for (name, x, color) in [("Fixed", 129.0, [25, 75, 240]), ("Moving", 128.5, [230, 40, 25])] {
			model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, -0.2)), size: Vec3::new(4.0, 4.0, 0.4), color, cast_shadow: false, ..Default::default() });
		}
		let mut panels = crate::scene::extract::extract(&model.into_document());
		panels.live = true;
		panels.environment = crate::scene::Environment { brightness: 0.0, ambient: Vec3::splat(0.7), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
		for recorded in [false, true] {
			let mut scene = panels.clone();
			let mut fixed_id = None;
			let kept = ClipKept::live();
			let captures = ClipKept::live();
			let mut pending = Vec::new();
			if recorded {
				scene.live_edits.0 = Some(LiveSceneEdits { walk_id: 1, resized: true, part_uids: vec![1, 2], ..Default::default() });
			}
			// Transform across the edge, move within a cell, then force a full preparation on return.
			for (frame, x) in [128.5, 127.5, 127.0, 128.0].into_iter().enumerate() {
				if frame != 0 {
					let moving = Arc::make_mut(&mut scene.parts[1]);
					moving.cframe.translation.x = x;
					let full = frame == 3;
					if full {
						moving.color = Vec3::new(0.8, 0.1, 0.1);
					}
					if let Some(edits) = &mut scene.live_edits.0 {
						edits.generation += 1;
						edits.resized = false;
						edits.part_uids.clear();
						edits.parts = vec![(1, LivePartEdit { cframe: !full, full, new_uid: 2 + edits.generation, ..Default::default() })];
					}
				}
				let (images, _) = renderer.render_kept(&scene, &views, &kept).unwrap();
				if frame < 2 {
					let (read, _) = renderer.capture_kept(&scene, views[0].clone(), &captures).unwrap();
					pending.push((frame, read, images[0].rgba.clone()));
				}
				let cache = kept.live_cache.lock();
				let cache = cache.as_ref().expect("live layout");
				assert_eq!(cache.walk_id, recorded.then_some(1));
				if recorded {
					assert_eq!(cache.walk_generation, frame as u64);
					assert_eq!(cache.prev_part_uids, [1, 2 + frame as u64]);
				}
				let id = cache.geometry.parts[0].id;
				assert_eq!(*fixed_id.get_or_insert(id), id, "the fixed panel must stay prepared");
				assert!(cache.geometry.parts[1].transform_only_ok);
				let fresh = prepared::Layout::of(&cache.geometry.parts);
				laid_out_as(&cache.geometry, &cache.offsets, &cache.instances, &fresh);
				let rgb = &images[0].rgba[(32 * 64 + 32) * 4..][..3];
				let delta = i16::from(rgb[0]) - i16::from(rgb[2]);
				assert!(if x >= 128.0 { delta > 40 } else { delta < -40 }, "recorded {recorded}, x {x}: {rgb:?}");
			}
			// Read the blue frame first. The earlier capture must still show the red panel.
			for (frame, read, expected) in pending.into_iter().rev() {
				let captured = read().unwrap();
				assert!(captured.rgba == expected, "recorded {recorded}, frame {frame}: delayed capture differs");
			}
		}
	}

	/// What `kept` has of `scene`'s blockers of local lights is what a list made anew has, round each part. Says whether it had a list; if not,
	/// it has one now.
	fn blockers_as_anew(kept: &ClipKept, scene: &Scene, said: &str) -> bool {
		use super::super::lightgrid::{LocalFillers, VOXEL};
		let cache = kept.live_cache.lock();
		let held = &cache.as_ref().expect("a live cache").geometry.local_fillers;
		let lasted = held.get().is_some();
		let held = held.get_or_init(|| LocalFillers::new(scene));
		let anew = LocalFillers::new(scene);
		assert_eq!(held.fillers.len(), anew.fillers.len(), "{said}");
		for part in &scene.parts {
			let centre = Vec3::from(part.cframe.translation) + Vec3::new(3.0, 6.0, 2.0);
			let (min, dims) = (((centre - 14.0) / VOXEL).floor() * VOXEL, [8usize; 3]);
			let of = |fillers: &LocalFillers| {
				let candidates = fillers.query(min, dims);
				(fillers.light_key(&candidates, centre, 20.0), fillers.cover(&candidates, min, dims, centre, 20.0), candidates)
			};
			assert!(of(held) == of(&anew), "{said}: round {}", part.path);
		}
		lasted
	}

	/// A part whose CFrame is no number (a script's look-at along nothing) holds no light back, and does again once it has one: recorded by the
	/// walk of a live scene as it goes and comes, with another blocker that moves after each.
	#[test]
	fn a_blocker_whose_place_was_no_number_holds_light_back_again() {
		use super::super::CameraSpec;
		use crate::scene::build::{ModelBuilder, PartSpec, cframe};
		use crate::scene::extract::kept::KeptWalk;
		use crate::scene::playback::Changes;
		use rbx_dom_weak::{types::Variant, ustr};

		let state = FixtureState::new("blockers-no-number");
		let renderer = state.renderer();
		let mut model = ModelBuilder::new("Town");
		let at = |x: f32, y: f32| Affine3A::from_translation(Vec3::new(x, y, 0.0));
		let [_, lost, other] = [("Floor", at(0.0, 0.0), 60.0), ("Lost", at(f32::NAN, 8.0), 12.0), ("Other", at(16.0, 8.0), 12.0)].map(|(name, cframe, wide)| model.part(&PartSpec { name: name.into(), cframe, size: Vec3::new(wide, 2.0, wide), ..Default::default() }));
		let mut document = model.into_document();
		let mut walk = KeptWalk::new(&document, false);
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 60.0, 60.0], target: [0.0, 0.0, 0.0], fov: 60.0 }, bloom: false, ..Default::default() }];
		let kept = ClipKept::live();
		let moves = [None, Some((lost, at(-16.0, 8.0))), Some((other, at(16.0, 12.0))), Some((lost, at(-16.0, f32::NAN))), Some((other, at(20.0, 12.0))), Some((lost, at(-16.0, 12.0))), Some((other, at(20.0, 8.0)))];
		for (frame, moved) in moves.into_iter().enumerate() {
			// (the first frame is the walk's as it is made, which the view follows its edits from)
			if let Some((part, to)) = moved {
				document.dom.get_by_ref_mut(part).unwrap().properties.insert(ustr("CFrame"), Variant::CFrame(cframe(to)));
				walk.update_seen(&document, &Changes { props: vec![(part, ustr("CFrame"))], ..Default::default() }, None);
			}
			let scene = walk.scene_mut();
			(scene.live, scene.play, scene.environment.global_shadows) = (true, true, true);
			renderer.render_kept(scene, &views, &kept).unwrap();
			blockers_as_anew(&kept, scene, &format!("frame {frame}"));
			let cache = kept.live_cache.lock();
			let cache = cache.as_ref().expect("a live cache");
			let light_box = light_box::first(scene, &views, cache.geometry.framing.camera, Some(&kept.light_boxes));
			cache.grid.as_ref().expect("a live grid").state.check(scene, cache.last_grid_sun, light_box);
		}
	}

	/// A scene without recorded edits whose parts are other ones in a way the draws don't show: a blocker it has twice and then once, and a
	/// MeshPart that comes to collide as its box, which holds no light back, and ceases to. Or in their class alone: a shape that is terrain,
	/// which holds light back by its cells and has none here, and then a part. Each time with a blocker that moves after.
	#[test]
	fn a_live_views_blockers_go_by_what_the_draws_dont_show() {
		use super::super::CameraSpec;
		use super::super::docs_meshes_tests::{WHITE, mesh_file, square};
		use crate::render::fixture_state::file_uri;
		use crate::scene::collision::PartCollision;

		let state = FixtureState::new("blockers-unseen");
		let file = state.path().join("square.mesh");
		std::fs::write(&file, mesh_file(&[vec![square(WHITE)]], false)).unwrap();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 60.0, 60.0], target: [0.0, 0.0, 0.0], fov: 60.0 }, bloom: false, ..Default::default() }];
		let made = |name: &str, x: f32| Arc::new(Part { path: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 2.0, 0.0)), size: Vec3::new(4.0, 4.0, 4.0), cast_shadow: true, ..block(Vec3::ZERO, Vec3::ONE) });
		let moved = |part: &mut Arc<Part>| Arc::make_mut(part).cframe.translation.z += 5.0;
		let boxed = |part: &Part, box_fidelity: bool| Arc::new(Part { collision: Some(Arc::new(PartCollision { data: None, shape: None, can_collide: true, can_query: true, can_touch: true, box_fidelity, told_solid: false })), ..part.clone() });
		let mut mesh = (*made("Mesh", 12.0)).clone();
		mesh.class = "MeshPart".into();
		mesh.geometry = Geometry::MeshPart { mesh: file_uri(&file), initial_size: Vec3::splat(2.0), fidelity: 0 };
		let mut shape = (*made("Shape", 24.0)).clone();
		let corners = crate::scene::collision::Triangles { positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], normals: vec![[0.0, 0.0, 1.0]; 3], indices: vec![0, 1, 2], hulls: 1, ..Default::default() };
		shape.geometry = Geometry::Collision { mesh: Arc::new(corners), key: 9, initial_size: Vec3::ONE };
		let mut scene = Scene { live: true, parts: vec![made("A", -12.0), made("B", 0.0), boxed(&mesh, false), Arc::new(shape)], ..Default::default() };
		let kept = ClipKept::live();
		for frame in 0..14usize {
			match frame {
				1 => scene.parts.insert(1, scene.parts[0].clone()),
				2 => moved(&mut scene.parts[2]),
				3 => drop(scene.parts.remove(0)),
				4 | 9 | 11 | 13 => moved(&mut scene.parts[1]),
				5 | 7 => {
					let now = boxed(&scene.parts[2], frame == 5);
					scene.parts[2] = now;
				}
				10 | 12 => {
					let class = if frame == 10 { "Terrain" } else { "Part" };
					scene.parts[3] = Arc::new(Part { class: class.into(), ..(*scene.parts[3]).clone() });
				}
				_ => {}
			}
			renderer.render_kept(&scene, &views, &kept).unwrap();
			blockers_as_anew(&kept, &scene, &format!("frame {frame}"));
		}
	}

	/// What blocks local lights, as a live view keeps it, is what a list made anew has, whatever happens to the scene's parts: one that blocks
	/// nothing goes from before those that do, comes, gives way to another and changes places, two blockers change places and one goes,
	/// each time with a blocker that moves in the frame after.
	#[test]
	fn a_live_views_blockers_follow_their_parts() {
		use super::super::CameraSpec;
		use crate::scene::{LivePartEdit, LiveSceneEdits};

		let state = FixtureState::new("blockers-follow");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 60.0, 60.0], target: [0.0, 0.0, 0.0], fov: 60.0 }, bloom: false, ..Default::default() }];
		for recorded in [false, true] {
			let uids = std::cell::Cell::new(0u64);
			let uid = || uids.replace(uids.get() + 1) + 1;
			let made = |name: &str, x: f32, casts: bool| {
				(uid(), Arc::new(Part { path: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 2.0, 0.0)), size: Vec3::new(4.0, 4.0, 4.0), cast_shadow: casts, ..block(Vec3::ZERO, Vec3::ONE) }))
			};
			let mut parts = vec![made("Glow", -30.0, false), made("A", -12.0, true), made("B", 0.0, true), made("C", 12.0, true)];
			let mut scene = Scene { live: true, ..Default::default() };
			let kept = ClipKept::live();
			let mut lasted = Vec::new();
			for frame in 0..14usize {
				let mut moved = None;
				let mut gone = false;
				let at = |parts: &[(u64, Arc<Part>)], name: &str| parts.iter().position(|(_, part)| part.path == name).unwrap();
				match frame {
					1 => drop(parts.remove(0)),
					2 | 4 | 12 => moved = Some("C"),
					3 => parts.insert(0, made("Late", -24.0, false)),
					5 => parts[0] = made("Later", 24.0, false),
					6 | 10 => moved = Some("B"),
					7 => parts.rotate_left(1),
					8 => moved = Some("A"),
					9 => parts.swap(0, 1),
					11 => {
						let at = at(&parts, "A");
						parts.remove(at);
						gone = true;
					}
					_ => {}
				}
				let resized = matches!(frame, 0 | 1 | 3 | 5 | 7 | 9 | 11);
				let mut edits = Vec::new();
				if let Some(name) = moved {
					let at = at(&parts, name);
					let mut part = (*parts[at].1).clone();
					part.cframe.translation.z += 5.0;
					parts[at] = (uid(), Arc::new(part));
					edits.push((at, LivePartEdit { cframe: true, lightgrid_dirty: true, local_filler_dirty: true, new_uid: parts[at].0, ..Default::default() }));
				}
				scene.parts = parts.iter().map(|(_, part)| part.clone()).collect();
				let part_uids = if resized { parts.iter().map(|&(uid, _)| uid).collect() } else { Vec::new() };
				scene.live_edits.0 = recorded.then_some(LiveSceneEdits { walk_id: 1, generation: frame as u64, resized, removed_filler: gone, removed_local_filler: gone, parts: edits, part_uids });
				renderer.render_kept(&scene, &views, &kept).unwrap();
				if blockers_as_anew(&kept, &scene, &format!("recorded {recorded}, frame {frame}")) {
					lasted.push(frame);
				}
			}
			// (made anew where one goes and where two change places. A scene without edits is matched by place while it has as many parts:
			// there it is the part that blocks nothing and takes a blocker's place)
			let anew = [if recorded { 9 } else { 7 }, 11];
			assert_eq!(lasted, (1..14).filter(|frame| !anew.contains(frame)).collect::<Vec<_>>(), "recorded {recorded}");
		}
	}

	/// The draws are in the order a layout made anew has them in, each of the same instance's look: a part that came to another place
	/// takes its draws there and leaves its instances where they were.
	fn laid_out_as(geometry: &prepared::PreparedGeometry, offsets: &[(u32, u32)], instances: &[crate::render::in_draw::InstanceData], fresh: &prepared::Layout) {
		assert_eq!(geometry.draw_parts, fresh.draw_parts);
		assert_eq!(offsets.iter().map(|at| at.1).collect::<Vec<_>>(), fresh.offsets.iter().map(|at| at.1).collect::<Vec<_>>());
		for (index, (part, &(instance, draw))) in geometry.parts.iter().zip(offsets).enumerate() {
			assert_eq!(geometry.part_draws[index], part.main.map(|(main, at)| (instance + main, draw as usize + at)), "part {index}");
		}
		for (index, (draw, laid)) in geometry.draws.iter().zip(&fresh.draws).enumerate() {
			assert_eq!(draw.decal_order, laid.decal_order, "draw {index}");
			assert_eq!(instances[draw.instance as usize].model, fresh.instances[laid.instance as usize].model, "draw {index}");
		}
		for (part, &(first, _)) in geometry.parts.iter().zip(offsets) {
			for (at, instance) in part.instances.iter().enumerate() {
				assert_eq!(instances[first as usize + at].model, instance.model);
			}
		}
	}

	/// A renderer that has the picture of [`crowd_part`]'s decals, and 400 of those parts, every ninth a MeshPart of three levels of detail.
	fn crowd(state: &FixtureState) -> (crate::render::Renderer, Scene) {
		use super::super::docs_meshes_tests::{WHITE, mesh_file, square};
		use crate::render::fixture_state::file_uri;
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = crate::render::Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut picture = r_object_image::Image::from_rgba8(8, 8, [200u8, 40, 40, 255].repeat(64));
		r_object_image::generate_mips_with(&mut picture, r_object_image::MipFilter::Triangle, true);
		let (path, key) = (state.path().join("sticker.tex"), crate::render::texels::image_key(STICKER));
		assert!(super::super::texture_files::write(&path, &picture, TextureUse::Color));
		renderer.textures.get_or_load(&(super::super::content_key(&key), TextureUse::Color), || super::super::texture_files::open(&path, &key).ok_or_else(|| anyhow!("a picture"))).unwrap();
		let mesh = state.path().join("steps.mesh");
		std::fs::write(&mesh, mesh_file(&[vec![square(WHITE); 4], vec![square(WHITE); 2], vec![square(WHITE)]], false)).unwrap();
		let mut parts: Vec<Arc<Part>> = (0..400).map(crowd_part).collect();
		for part in parts.iter_mut().step_by(9) {
			let part = Arc::make_mut(part);
			part.class = "MeshPart".into();
			part.geometry = Geometry::MeshPart { mesh: file_uri(&mesh), initial_size: Vec3::splat(4.0), fidelity: crate::lod::AUTOMATIC };
		}
		(renderer, Scene { live: true, play: true, parts, ..Default::default() })
	}

	const STICKER: &str = "rbxassetid://990044";

	/// A block with none, one or two decals, whose order goes by their draws' places.
	fn crowd_part(index: usize) -> Arc<Part> {
		let at = Vec3::new((index * 37 % 900) as f32 - 450.0, (index % 7) as f32, -((index * 53 % 1_400) as f32));
		let sticker = |z_index| crate::scene::Decal { surface: Default::default(), face: 1, texture: STICKER.into(), color: Vec3::ONE, transparency: 0.0, z_index, tiling: None, uv_offset: [0.0; 2], uv_scale: [1.0; 2] };
		let decals = (0..index % 3).map(|at| sticker(at as i32)).collect();
		Arc::new(Part { path: format!("Workspace.P{index}"), cframe: Affine3A::from_translation(at), size: Vec3::splat(0.3 + (index % 11) as f32), material: if index.is_multiple_of(4) { 1568 } else { 256 }, seed: 7, decals, ..block(Vec3::ZERO, Vec3::ONE) })
	}

	/// What changes of the [`crowd`] before frame `frame`: a few parts move a little, to another cell of the draw order near or far and back,
	/// fade and grow, and some come and go.
	fn stir(scene: &mut Scene, frame: usize) {
		for step in 0..12 {
			let place = (frame * 31 + step * 17) % scene.parts.len();
			let part = Arc::make_mut(&mut scene.parts[place]);
			// (a part that fades or grows has them all laid out again at times: every third frame has some)
			match if frame.is_multiple_of(3) { step % 4 } else { step % 2 } {
				0 => part.cframe.translation.x += 0.5,
				1 => part.cframe.translation.x += [130.0, -400.0, 60.0, 300.0][frame % 4],
				2 => part.transparency = if part.transparency > 0.0 { 0.0 } else { 0.4 },
				_ => part.size *= if part.size.x > 3.0 { 0.2 } else { 3.0 },
			}
		}
		match frame {
			9 => scene.parts.extend((400..420).map(crowd_part)),
			15 => drop(scene.parts.drain(40..90)),
			_ => {}
		}
	}

	/// Parts that fade, grow, come, go and move to another cell of the draw order, a few in each frame, near and far and back: the draws
	/// are in a new layout's order all along, and mostly get there without one.
	#[test]
	fn a_live_views_draws_go_to_their_places_in_the_order() {
		use super::super::{CameraSpec, ClipKept, ViewRequest};

		let state = FixtureState::new("draws-in-place");
		let (renderer, mut scene) = crowd(&state);
		let kept = ClipKept::live();
		let mut in_place = 0;
		for frame in 0..24usize {
			stir(&mut scene, frame);
			let view = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, 12.0, 40.0], target: [0.0, 0.0, -400.0], fov: 60.0 }, width: 64, height: 36, ..Default::default() };
			renderer.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			let cache = kept.live_cache.lock();
			let cache = cache.as_ref().expect("a live cache");
			let fresh = prepared::Layout::of(&cache.geometry.parts);
			laid_out_as(&cache.geometry, &cache.offsets, &cache.instances, &fresh);
			// (a new layout numbers the instances in the order of the draws)
			in_place += usize::from(cache.offsets != fresh.offsets);
		}
		assert!(in_place > 12, "{in_place} of 24 frames");
	}

	/// Parts that changed places in the draw order show as in a frame drawn from nothing, whatever lays all the draws out again after it and
	/// numbers their instances anew: another material, a part that goes, one that comes. So does the Highlight of one that changed places.
	#[test]
	fn parts_that_changed_places_show_as_drawn_anew() {
		use super::super::CameraSpec;

		let state = FixtureState::new("changed-places");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let views = [ViewRequest { width: 96, height: 64, camera: CameraSpec::LookAt { eye: [2.0, 4.0, 40.0], target: [2.0, 0.0, 0.0], fov: 45.0 }, bloom: false, ..Default::default() }];
		let colors = [Vec3::new(0.9, 0.1, 0.1), Vec3::new(0.1, 0.2, 0.9), Vec3::new(0.2, 0.8, 0.2)];
		const NEON: u32 = 288;
		// (each of its own size, so that one drawn with another's instance shows. The last is Neon, which goes down after the plastic ones: with the
		// first Neon too everything is laid out again, in the same order)
		let made = |index: usize, x: f32| Arc::new(Part { path: format!("P{index}"), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), size: Vec3::new(2.0 + index as f32, 7.0 - 2.0 * index as f32, 3.0), color: colors[index], material: if index == 2 { NEON } else { 256 }, ..block(Vec3::ZERO, Vec3::ONE) });
		for then in ["another material", "one goes", "one comes", "nothing"] {
			for lit in [None, Some(0), Some(1)] {
				let mut scene = Scene { live: true, parts: vec![made(0, 4.0), made(1, 12.0), made(2, 18.0)], ..Default::default() };
				scene.highlights.extend(lit.map(|part| Highlight { parts: vec![part], fill_color: Vec3::new(1.0, 1.0, 0.0), fill_transparency: 0.5, outline_color: Vec3::ONE, outline_transparency: 0.0, depth_mode: 0 }));
				let kept = ClipKept::live();
				for frame in 0..6usize {
					match (frame, then) {
						// (to the cell before: first in the order now, its instance still the second; and back again at the end)
						(1, _) => Arc::make_mut(&mut scene.parts[1]).cframe.translation.x = -6.0,
						(2, "another material") => Arc::make_mut(&mut scene.parts[0]).material = NEON,
						(2, "one goes") => drop(scene.parts.pop()),
						(2, "one comes") => scene.parts.push(made(2, -14.0)),
						(4, _) => Arc::make_mut(&mut scene.parts[1]).cframe.translation.x = 10.0,
						_ => {}
					}
					let (live, _) = renderer.render_kept(&scene, &views, &kept).unwrap();
					let (anew, _) = renderer.render_kept(&scene, &views, &ClipKept::new()).unwrap();
					let other = live[0].rgba.iter().zip(&anew[0].rgba).filter(|(a, b)| a.abs_diff(**b) > 8).count();
					assert_eq!(other, 0, "{then}, highlighted {lit:?}, frame {frame}: channels that differ");
				}
			}
		}
	}

	/// Whether two views draw alike at their levels of detail: each draw's triangles, instance, place in the blending, boxes, mesh and material.
	fn drawn_alike(a: &Option<prepared::PreparedGeometry>, b: &Option<prepared::PreparedGeometry>) -> bool {
		let of = |draw: &crate::render::in_draw::DrawItem| ((draw.indices.clone(), draw.instance, draw.transparent, draw.center, draw.bound), draw.drawn_bounds, [Arc::as_ptr(&draw.mesh) as usize, Arc::as_ptr(&draw.material) as usize]);
		match (a, b) {
			(Some(a), Some(b)) => a.draws.len() == b.draws.len() && a.draws.iter().zip(&b.draws).all(|(a, b)| of(a) == of(b)),
			(a, b) => a.is_none() && b.is_none(),
		}
	}

	/// The draws a live view keeps from frame to frame are the ones a view made anew has, as parts move, fade, grow, come and go and
	/// the camera and its graphics quality change: what is left out, the levels, the order, the instances and the boxes.
	#[test]
	fn a_live_views_kept_draws_are_a_new_views() {
		use super::super::levels::{self, KeptView};
		use super::super::{CameraSpec, ClipKept, ViewRequest};
		use crate::lod::Lod;

		let state = FixtureState::new("kept-view-draws");
		let (renderer, mut scene) = crowd(&state);
		let kept = ClipKept::live();
		let mut own = KeptView::default();
		let (mut out, mut moved, mut went_on, mut stepped, mut last) = (Vec::new(), 0, 0, 0, [0; 5]);
		for frame in 0..24usize {
			stir(&mut scene, frame);
			// (still at times, as a player's camera is, and never moved in a frame that lays everything out anew: [`stir`])
			let along = (frame.div_ceil(3)) as f32 * 40.0;
			let camera = CameraSpec::LookAt { eye: [along, 12.0, 40.0 - along], target: [along * 0.5, 0.0, -400.0], fov: 60.0 };
			let quality = if frame < 18 { 10 } else { 4 };
			let view = ViewRequest { camera: camera.clone(), width: 64, height: 36, quality: Some(quality), ..Default::default() };
			renderer.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			let geometry = {
				let cache = kept.live_cache.lock();
				let cache = cache.as_ref().expect("a live cache");
				laid_out_as(&cache.geometry, &cache.offsets, &cache.instances, &prepared::Layout::of(&cache.geometry.parts));
				cache.geometry.clone()
			};
			moved += geometry.since.moves.len();
			let camera = camera.place(None, 64, 36);
			let lod = Lod { quality, cull: true };
			let mirrors = frame % 8 < 6;
			let (anew, report) = levels::for_view(&scene, &geometry, &camera, lod, true, mirrors);
			let (goes_on, kept_report) = own.view(&scene, &geometry, &camera, lod, true, mirrors);
			assert_eq!((report.culled, report.levels, report.unchained), (kept_report.culled, kept_report.levels, kept_report.unchained), "frame {frame}");
			out.push(report.culled);
			assert!(drawn_alike(&goes_on, &anew), "frame {frame}");
			let goes_on = goes_on.expect("some parts are left out, others are at lower levels");
			// (made from the last frame's draws, not anew)
			let kept = goes_on.since.from != 0;
			went_on += usize::from(kept);
			stepped += usize::from(kept && report.levels != last);
			last = report.levels;
			own.give_back(goes_on);
		}
		assert!(out.iter().any(|&culled| culled != out[0]), "the views don't always leave the same parts out: {out:?}");
		assert!(went_on > 10, "{went_on} of 24 frames go on from the last one's draws");
		assert!(stepped > 5 && last.iter().filter(|&&meshes| meshes > 0).count() == 3, "{stepped} of those with meshes at other levels, at last {last:?}");
		assert!(moved > 20, "parts go to other places in the order without laying them all out again: {moved}");
		// (and a clip that goes on otherwise holds none of them: a frame at full detail, one of two views, another scene)
		let view = |quality| ViewRequest { width: 64, height: 36, quality, ..Default::default() };
		let at_levels = || {
			renderer.render_kept(&scene, &[view(Some(4))], &kept).unwrap();
			kept.view_draws.lock().held()
		};
		assert!(at_levels() > 300);
		renderer.render_kept(&scene, &[view(None)], &kept).unwrap();
		assert_eq!(kept.view_draws.lock().held(), 0, "a frame at full detail");
		assert!(at_levels() > 300);
		renderer.render_kept(&scene, &[view(Some(4)), view(Some(10))], &kept).unwrap();
		assert_eq!(kept.view_draws.lock().held(), 0, "two views");
		assert!(at_levels() > 300);
		renderer.render_kept(&Scene { live: true, ..Default::default() }, &[view(Some(4))], &kept).unwrap();
		assert_eq!(kept.view_draws.lock().held(), 0, "a scene of nothing");
	}

	/// Draws given back late are not taken for another view's: of two drawn at a time the later one's stay, in whatever order they come back,
	/// and none come back to a clip that has forgotten them.
	#[test]
	fn draws_given_back_late_are_not_taken_for_another_views() {
		use super::super::levels::{self, KeptView};
		use super::super::{CameraSpec, ClipKept, ViewRequest};
		use crate::lod::Lod;

		let state = FixtureState::new("draws-given-back");
		let (renderer, scene) = crowd(&state);
		let kept = ClipKept::live();
		for _ in 0..2 {
			renderer.render_kept(&scene, &[ViewRequest { width: 64, height: 36, ..Default::default() }], &kept).unwrap();
		}
		let geometry = kept.live_cache.lock().as_ref().expect("a live cache").geometry.clone();
		let seen = |z: f32, quality: u32| (CameraSpec::LookAt { eye: [0.0, 12.0, z], target: [0.0, 0.0, z - 400.0], fov: 60.0 }.place(None, 64, 36), Lod { quality, cull: true });
		let [near, far] = [seen(40.0, 4), seen(-600.0, 10)];
		for late_first in [true, false] {
			let mut own = KeptView::default();
			let view = |own: &mut KeptView, (camera, lod): &(crate::render::camera::Camera, Lod)| own.view(&scene, &geometry, camera, *lod, true, true).0.expect("parts left out");
			let (first, second) = (view(&mut own, &near), view(&mut own, &far));
			assert!(!drawn_alike(&Some(geometry.with_draws(first.draws.clone())), &Some(geometry.with_draws(second.draws.clone()))), "the two draw otherwise");
			let [a, b] = if late_first { [second, first] } else { [first, second] };
			own.give_back(a);
			own.give_back(b);
			let (next, _) = own.view(&scene, &geometry, &far.0, far.1, true, true);
			assert!(next.as_ref().is_some_and(|next| next.since.from != 0), "it goes on from the later view's");
			assert!(drawn_alike(&next, &levels::for_view(&scene, &geometry, &far.0, far.1, true, true).0), "late first: {late_first}");
			own.forget();
			own.give_back(next.unwrap());
			assert_eq!(own.held(), 0, "forgotten meanwhile");
		}
	}

	/// A live view at a graphics quality, which uploads the draws that changed since its last frame alone, shows what one drawn from
	/// nothing does, as parts move, change places in the order, fade, grow, come and go, the levels of detail change with the camera and
	/// nothing changes at all.
	#[test]
	fn what_a_live_view_uploads_shows_as_one_drawn_anew() {
		use super::super::resources::levels_version;
		use super::super::{CameraSpec, ClipKept, ViewRequest};

		let state = FixtureState::new("kept-view-uploads");
		let (renderer, mut scene) = crowd(&state);
		// (a software adapter, or R_OBJECT_GPU_DRIVEN=0, draws on the legacy path, which uploads none)
		if !renderer.draws_gpu_driven() {
			eprintln!("skipped: this device draws on the legacy path ({})", renderer.gpu.adapter_info.name);
			return;
		}
		let kept = ClipKept::live();
		let mut shown = std::collections::HashSet::new();
		let (mut told, mut frames) = (0, 0);
		let mut version = levels_version();
		for frame in 0..40usize {
			if frame < 34 {
				stir(&mut scene, frame);
			}
			// (still at times, as a player's camera is, and never moved in a frame that lays everything out anew: [`stir`])
			let along = frame.min(34).div_ceil(3) as f32 * 40.0;
			let camera = CameraSpec::LookAt { eye: [along, 60.0, 80.0 - along], target: [along * 0.5, 0.0, -400.0], fov: 60.0 };
			let view = ViewRequest { camera, width: 960, height: 540, quality: Some(if frame < 20 { 10 } else { 4 }), ..Default::default() };
			let before = kept.indirect.inner.lock().told;
			let (live, _) = renderer.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			let now = kept.indirect.inner.lock().told;
			// (a map that comes to other levels, another test's beside this one too, has all the draws compared)
			if levels_version() == version {
				frames += 1;
				told += now - before;
				assert!(frame < 35 || now > before, "frame {frame}: nothing changed, and the draws were compared");
			}
			let (anew, _) = renderer.render_kept(&scene, std::slice::from_ref(&view), &ClipKept::new()).unwrap();
			version = levels_version();
			// (a live view's light grid may lie elsewhere than a new one, which is worth up to 5 levels in a few pixels)
			let other = live[0].rgba.iter().zip(&anew[0].rgba).filter(|(a, b)| a.abs_diff(**b) > 8).count();
			assert_eq!(other, 0, "frame {frame}: channels that differ");
			shown.insert(live[0].rgba.clone());
		}
		assert!(shown.len() > 30, "{} pictures of 40", shown.len());
		// (all but those laid out anew)
		assert!(told * 3 > frames * 2, "{told} of {frames} frames went by what they were told");
	}

	/// Draws that change places in the order in the very frame in which a view begins or ceases to draw by coverage (MSAA), which has all of
	/// them made again, are where that frame has them.
	#[test]
	fn draws_that_move_as_a_view_comes_to_coverage_show_as_drawn_anew() {
		use super::super::{CameraSpec, ClipKept, ViewRequest};

		let state = FixtureState::new("moves-and-coverage");
		let (renderer, mut scene) = crowd(&state);
		let kept = ClipKept::live();
		for frame in 0..24usize {
			// (only moves: [`stir`]'s other frames have everything laid out anew)
			if !frame.is_multiple_of(3) {
				stir(&mut scene, frame);
			}
			let view = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, 60.0, 80.0], target: [0.0, 0.0, -400.0], fov: 60.0 }, width: 960, height: 540, quality: Some(18), msaa: if frame % 4 < 2 { 1 } else { 4 }, ..Default::default() };
			let (live, _) = renderer.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			let (anew, _) = renderer.render_kept(&scene, std::slice::from_ref(&view), &ClipKept::new()).unwrap();
			let other = live[0].rgba.iter().zip(&anew[0].rgba).filter(|(a, b)| a.abs_diff(**b) > 8).count();
			assert_eq!(other, 0, "frame {frame}: channels that differ");
		}
	}

	/// Multi-frame live GPU parity: `ClipKept::live()` (`LiveGpuCache` + `GpuScene` + fast effect
	/// bindings + conservative particle frustum filter) must match fresh `ClipKept::new()` pixel-for-pixel
	/// (0 differing bytes) across transform-only motion, material/transparency swaps, highlight changes,
	/// part spawn/despawn, local lights, both visible and off-frustum particle emitters, and a detail
	/// turned on under an emitter's unchanged texture, beside another emitter of that texture without one;
	/// and reports a detail or a particle texture that cannot be loaded as a fresh render does, once and under the
	/// emitter it names, however many emitters and groups share it, as they change and join.
	#[test]
	fn live_gpu_fast_path_matches_fresh_render_zero_pixel_diff() {
		use super::super::{CameraSpec, ClipKept, Renderer, ViewRequest, content_key, texture_files};
		use crate::scene::{Decal, Highlight, Light, LightKind, Tiling, particles::ParticleEmitter, playback::Birth};

		let state = FixtureState::new("live-gpu-parity");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");

		// Pre-populate two remote-keyed textures for tiled-Texture scrolling and effect-URI reuse.
		let make_tex = |name: &str, uri: &str, hi: [u8; 4], lo: [u8; 4]| {
			let side = 32u32;
			let rgba: Vec<u8> = (0..side * side)
				.flat_map(|i| if ((i % side) / 8 + (i / side) / 8).is_multiple_of(2) { hi } else { lo })
				.collect();
			let mut img = r_object_image::Image::from_rgba8(side, side, rgba);
			r_object_image::generate_mips_with(&mut img, r_object_image::MipFilter::Triangle, true);
			let path = state.path().join(name);
			assert!(texture_files::write(&path, &img, TextureUse::Color));
			let key = uri.to_string();
			let _ = renderer
				.textures
				.get_or_load(&(content_key(&key), TextureUse::Color), || texture_files::open(&path, &key).ok_or_else(|| anyhow!("tex")));
		};
		let tile_uri = "rbxassetid://990011";
		let fx_uri_a = "rbxassetid://990022";
		let fx_uri_b = "rbxassetid://990033";
		make_tex("tile.tex", &crate::render::texels::image_key(tile_uri), [240, 200, 40, 255], [30, 50, 180, 255]);
		make_tex("fx_a.tex", fx_uri_a, [255, 120, 80, 255], [255, 255, 255, 200]);
		make_tex("fx_b.tex", fx_uri_b, [80, 220, 255, 255], [200, 255, 255, 200]);

		let make_part = |name: &str, pos: Vec3, size: Vec3, color: Vec3, transparency: f32, material: u32| {
			Arc::new(Part { path: format!("Workspace.{name}"), cframe: Affine3A::from_translation(pos), size, color, material, transparency, seed: 7, ..block(Vec3::ZERO, Vec3::ONE) })
		};

		for scene_live in [false, true] {
			let mut scene = Scene { live: scene_live, play: true, ..Default::default() };
			scene.parts.push(make_part("Floor", Vec3::new(0.0, -1.0, 0.0), Vec3::new(40.0, 2.0, 40.0), Vec3::new(0.45, 0.48, 0.52), 0.0, 256));
			scene.parts.push(make_part("MoverA", Vec3::new(-4.0, 2.0, 0.0), Vec3::new(3.0, 3.0, 3.0), Vec3::new(0.85, 0.25, 0.2), 0.0, 256));
			scene.parts.push(make_part("MoverB", Vec3::new(4.0, 2.5, -1.0), Vec3::new(2.5, 4.0, 2.5), Vec3::new(0.2, 0.7, 0.9), 0.35, 1568));
			scene.parts.push(make_part("Swapper", Vec3::new(0.0, 1.5, 4.0), Vec3::new(3.0, 2.0, 3.0), Vec3::new(0.25, 0.85, 0.35), 0.0, 1088));
			// Attach a tiled Texture decal on Floor top face (tests fast decal-tiling patch!).
			Arc::make_mut(&mut scene.parts[0]).decals.push(Decal {
				surface: Default::default(),
				face: 1,
				texture: tile_uri.into(),
				color: Vec3::ONE,
				transparency: 0.0,
				z_index: 1,
				tiling: Some(Tiling { studs_per_tile_u: 4.0, studs_per_tile_v: 4.0, offset_studs_u: 0.0, offset_studs_v: 0.0 }),
				uv_offset: [0.0; 2],
				uv_scale: [1.0; 2],
			});
			scene.lights.push(Light {
				path: "Workspace.Lamp".into(),
				kind: LightKind::Point,
				cframe: Affine3A::from_translation(Vec3::new(0.0, 8.0, 0.0)),
				part_size: Vec3::ZERO,
				color: Vec3::new(1.0, 0.92, 0.8),
				brightness: 2.0,
				range: 24.0,
				angle: 90.0,
				face: 0,
				shadows: true,
				placed: false,
			});

			let make_emitter = |path: &str, pos: Vec3, tex: Option<&str>| ParticleEmitter {
				path: path.into(),
				cframe: Affine3A::from_translation(pos),
				size: Vec3::splat(2.0),
				attachment: false,
				rate: 20.0,
				lifetime: (1.0, 1.0),
				speed: (2.0, 3.0),
				spread_angle: glam::Vec2::new(10.0, 10.0),
				transparency: vec![(0.0, 0.0, 0.0), (1.0, 1.0, 0.0)],
				color: vec![(0.0, Vec3::ONE), (1.0, Vec3::ONE)],
				light_influence: 1.0,
				texture: tex.map(str::to_string),
				flipbook_blend_frames: false,
				births: Some(std::sync::Arc::new(std::collections::VecDeque::from([Birth {
					at: 0.0,
					born: 0.0,
					spawned: 0.0,
					cframe: Affine3A::from_translation(pos),
					velocity: Vec3::ZERO,
					spin: Vec3::ZERO,
					size: Vec3::splat(2.0),
					follow: None,
					stream: 1,
					index: 0,
				}]))),
				clocks: (0.25, 0.25),
				seed: 42,
				..particles::tests::emitter()
			};
			// One visible textured emitter, one far behind the camera, and one visible Beam whose texture cycles.
			scene.particles.push(make_emitter("Workspace.VisibleFx", Vec3::new(0.0, 3.0, 0.0), Some(fx_uri_a)));
			scene.particles.push(make_emitter("Workspace.BehindFx", Vec3::new(0.0, 3.0, -500.0), Some(fx_uri_b)));
			scene.beams.push(crate::scene::beams::Beam {
				path: "Workspace.Ribbon".into(),
				referent: rbx_dom_weak::types::Ref::none(),
				attachment0: Affine3A::from_translation(Vec3::new(-3.0, 4.0, 0.0)),
				attachment1: Affine3A::from_translation(Vec3::new(3.0, 4.0, 0.0)),
				color: vec![(0.0, Vec3::ONE), (1.0, Vec3::ONE)],
				transparency: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)],
				brightness: 1.0,
				light_emission: 0.0,
				light_influence: 0.0,
				texture: Some(fx_uri_a.to_string()),
				texture_length: 1.0,
				texture_mode: 0,
				texture_speed: 0.0,
				texture_offset: 0.0,
				width0: 1.5,
				width1: 1.5,
				curve_size0: 0.0,
				curve_size1: 0.0,
				segments: 4,
				face_camera: true,
				z_offset: 0.0,
			});

			// (the plain clip's contact shade takes a still picture's 24 frames)
			let kept = ClipKept { one_frame_shade: false, ..ClipKept::live() };
			let views = [ViewRequest {
				width: 160,
				height: 90,
				camera: CameraSpec::LookAt { eye: [14.0, 11.0, -14.0], target: [0.0, 1.5, 0.0], fov: 65.0 },
				..Default::default()
			}];

			let detail_of = |uri: &str| {
				let constant = |value: f32| vec![(0.0, value, 0.0), (1.0, value, 0.0)];
				Some(Box::new(crate::scene::particles::Layers {
					detail: Some(crate::scene::particles::Layer {
						texture: uri.to_string(),
						size: constant(0.5),
						squash: constant(0.0),
						scroll_x: constant(0.0),
						scroll_y: constant(0.0),
						rotation: (0.0, 0.0),
						rot_speed: (0.0, 0.0),
					}),
					warp: None,
					base_warp: constant(1.0),
					detail_warp: constant(1.0),
					erosion: constant(0.0),
				}))
			};
			let absent = "rbxassetid://990044";
			let (absent_x, absent_y, absent_z) = ("rbxassetid://990045", "rbxassetid://990046", "rbxassetid://990047");
			for frame in 0..27usize {
				match frame {
					0 => {}
					1..=3 => {
						let t = frame as f32;
						let a = Arc::make_mut(&mut scene.parts[1]);
						a.cframe = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(t * 0.4), Vec3::new(-4.0 + t * 1.2, 2.0 + t * 0.3, t * 0.5));
						let b = Arc::make_mut(&mut scene.parts[2]);
						b.cframe = Affine3A::from_translation(Vec3::new(4.0 - t * 0.6, 2.5, -1.0 + t * 0.7));
						// Pulse in-bucket transparency on MoverB (exercises fast transparency patch!).
						b.transparency = 0.2 + t * 0.15;
						// Scroll tiled texture without moving Floor (exercises tiling-only fast patch).
						if let Some(tiling) = &mut Arc::make_mut(&mut scene.parts[0]).decals[0].tiling {
							tiling.offset_studs_u = t * 0.75;
							tiling.offset_studs_v = -t * 0.5;
						}
					}
					4 => {}
					5 => {
						let a = Arc::make_mut(&mut scene.parts[1]);
						a.cframe = Affine3A::from_translation(Vec3::new(-1.0, 3.0, 1.5));
						let s = Arc::make_mut(&mut scene.parts[3]);
						s.color = Vec3::new(0.95, 0.8, 0.15);
						s.transparency = 0.4;
						s.material = 288;
					}
					6 => {
						scene.highlights.push(Highlight {
							parts: vec![1],
							fill_color: Vec3::new(1.0, 0.1, 0.1),
							fill_transparency: 0.5,
							outline_color: Vec3::ONE,
							outline_transparency: 0.0,
							depth_mode: 0,
						});
					}
					7 => {
						scene.highlights.clear();
						let a = Arc::make_mut(&mut scene.parts[1]);
						a.cframe = Affine3A::from_translation(Vec3::new(1.5, 2.2, -2.0));
					}
					8 => {
						scene.parts.push(make_part("Spawned", Vec3::new(-3.0, 2.0, -3.0), Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.9, 0.3, 0.8), 0.0, 256));
					}
					9 => {
						let spawned = Arc::make_mut(&mut scene.parts[4]);
						spawned.cframe = Affine3A::from_translation(Vec3::new(-2.0, 3.0, -2.0));
					}
					10 => {
						// Despawn part (exercises incremental !same_len removal) + swap emitter & beam URIs to cached fx_uri_b.
						scene.parts.pop();
						scene.particles[0].texture = Some(fx_uri_b.to_string());
						scene.beams[0].texture = Some(fx_uri_b.to_string());
					}
					11 => {
						// Swap emitter & beam URIs back to cached fx_uri_a (exercises FastEffectBindings in-place Arc::make_mut reuse).
						scene.particles[0].texture = Some(fx_uri_a.to_string());
						scene.beams[0].texture = Some(fx_uri_a.to_string());
					}
					12 => {
						// Remove off-frustum emitter + move + scroll simultaneously.
						scene.particles.pop();
						if let Some(tiling) = &mut Arc::make_mut(&mut scene.parts[0]).decals[0].tiling {
							tiling.offset_studs_u = 3.25;
						}
					}
					13 => {
						// A detail turned on under the same texture (in place: its bind group binds the detail)
						scene.particles[0].layers = detail_of(fx_uri_b);
					}
					14 => {
						// A second emitter of the same texture without a detail (assembled: one group each)
						scene.particles.push(make_emitter("Workspace.PlainFx", Vec3::new(2.0, 3.0, 2.0), Some(fx_uri_a)));
					}
					15 => {
						// The two trade the detail (in place, both from the cache)
						scene.particles[0].layers = None;
						scene.particles[1].layers = detail_of(fx_uri_b);
					}
					16 => {
						// Both emitters of the texture under a detail that cannot be loaded (one group, two emitters)
						scene.particles[0].layers = detail_of(absent);
						scene.particles[1].layers = detail_of(absent);
					}
					17 => {
						// The first drops its detail: the second's failed one is still reported, from the entry they shared
						scene.particles[0].layers = None;
					}
					18 => {
						// The first takes it back, the second on another texture (two groups that share the failed detail)
						scene.particles[0].layers = detail_of(absent);
						scene.particles[1].texture = Some(fx_uri_b.to_string());
					}
					19 => {
						// A third joins without a layer (assembled from the cache: two groups share the failed detail)
						scene.particles.push(make_emitter("Workspace.ThirdFx", Vec3::new(-2.0, 3.0, 2.0), Some(fx_uri_a)));
					}
					20 => {
						// A texture that cannot be loaded under two groups: the second emitter's (with the failed detail) and the third's
						scene.particles[1].texture = Some(absent_x.to_string());
						scene.particles[2].texture = Some(absent_x.to_string());
					}
					21 => {
						// A fourth joins (assembled: the two groups share the failed texture)
						scene.particles.push(make_emitter("Workspace.FourthFx", Vec3::new(2.0, 3.0, -2.0), Some(fx_uri_a)));
					}
					22 => {
						// Another texture that cannot be loaded, the fourth's and a fifth's (one group of two emitters)
						scene.particles[3].texture = Some(absent_y.to_string());
						scene.particles.push(make_emitter("Workspace.FifthFx", Vec3::new(-2.0, 3.0, -2.0), Some(absent_y)));
					}
					23 => {
						// A sixth joins (assembled: two failed textures, each shared by two emitters)
						scene.particles.push(make_emitter("Workspace.SixthFx", Vec3::new(0.0, 3.0, 3.0), Some(fx_uri_b)));
					}
					24 => {
						// A beam whose texture cannot be loaded, drawn as a plain ribbon
						scene.beams[0].texture = Some(absent_z.to_string());
					}
					25 => {
						// A second beam joins (assembled: the first's failed texture is still reported)
						scene.beams.push(crate::scene::beams::Beam { path: "Workspace.SecondBeam".into(), texture: Some(fx_uri_b.to_string()), ..scene.beams[0].clone() });
					}
					26 => {
						// The first takes one that loads: nothing of it is missing any more
						scene.beams[0].texture = Some(fx_uri_a.to_string());
					}
					_ => unreachable!(),
				}
				let (fast_imgs, fast_stats) = renderer.render_kept(&scene, &views, &kept).expect("fast render");
				let fresh = ClipKept::new();
				let (ref_imgs, ref_stats) = renderer.render_kept(&scene, &views, &fresh).expect("fresh render");
				if frame >= 16 {
					let reported = |missing: &[String]| missing.iter().filter(|line| line.contains(absent) && line.ends_with("(its layer is not drawn)")).cloned().collect::<Vec<_>>();
					assert_eq!(reported(&ref_stats.missing).len(), 1, "live={scene_live} frame {frame}: a fresh render reports the failed detail once: {:?}", ref_stats.missing);
					assert_eq!(reported(&fast_stats.missing), reported(&ref_stats.missing), "live={scene_live} frame {frame}: the fast path reports the failed detail as a fresh render does");
				}
				let not_drawn = |missing: &[String]| missing.iter().filter(|line| line.ends_with("(its layer is not drawn)") || line.ends_with("(its particles are not drawn)") || line.ends_with("(drawn without its texture)")).cloned().collect::<Vec<_>>();
				assert_eq!(not_drawn(&fast_stats.missing), not_drawn(&ref_stats.missing), "live={scene_live} frame {frame}: the fast path reports what is not drawn as a fresh render does");
				if frame >= 22 {
					assert!(ref_stats.missing.iter().any(|line| line.contains(absent_y)), "live={scene_live} frame {frame}: {:?}", ref_stats.missing);
				}
				if frame >= 24 {
					assert_eq!(fast_stats.missing.iter().any(|line| line.contains(absent_z)), frame < 26, "live={scene_live} frame {frame}: {:?}", fast_stats.missing);
				}
				assert!(kept.live_cache.lock().is_some(), "live={scene_live} frame {frame}: live_cache must stay seeded");
				let diff_pixels = fast_imgs[0]
					.rgba
					.chunks_exact(4)
					.zip(ref_imgs[0].rgba.chunks_exact(4))
					.filter(|(a, b)| a != b)
					.count();
				assert_eq!(diff_pixels, 0, "live={scene_live} frame {frame}: LiveGpuCache diverged by {diff_pixels} pixels vs fresh render");
			}
		}
	}

	/// Two panels in one place, both SmoothPlastic, in a kept live view: whichever of the two takes another material (prepared::draw_order),
	/// turns see-through or goes back, the frame is the one a fresh render draws, though no draw or instance is added or removed.
	#[test]
	fn a_live_part_that_takes_another_material_takes_its_place_in_the_draw_order() {
		use super::super::{Background, CameraSpec, ClipKept, Renderer, ViewRequest};
		let state = FixtureState::new("live-gpu-order");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut model = crate::scene::build::ModelBuilder::new("Panels");
		for (name, color) in [("A", [230, 40, 25]), ("B", [25, 75, 240])] {
			model.part(&crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.2)), size: Vec3::new(4.0, 4.0, 0.4), color, material: 272, cast_shadow: false, ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		(scene.live, scene.play) = (true, true);
		let views = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 30.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() }];
		let kept = ClipKept::live();
		// (the part changed, its material and Transparency, and whether A, the red one, then shows)
		let steps = [(0, 272, 0.0, false), (0, 288, 0.0, true), (0, 272, 0.0, false), (0, 1088, 0.0, true), (1, 288, 0.0, false), (1, 272, 0.0, true), (0, 272, 0.0, false), (1, 272, 0.5, false), (1, 272, 0.0, false)];
		for (step, (part, material, transparency, red)) in steps.into_iter().enumerate() {
			let changed = Arc::make_mut(&mut scene.parts[part]);
			(changed.material, changed.transparency) = (material, transparency);
			let (live, _) = renderer.render_kept(&scene, &views, &kept).expect("a live frame");
			let (fresh, _) = renderer.render_kept(&scene, &views, &ClipKept::new()).expect("a fresh frame");
			let pixel = |image: &[u8]| -> [u8; 3] { image[(32 * 64 + 32) * 4..][..3].try_into().unwrap() };
			assert_eq!(live[0].rgba, fresh[0].rgba, "step {step}: the middle {:?} live, {:?} fresh", pixel(&live[0].rgba), pixel(&fresh[0].rgba));
			if transparency == 0.0 {
				let shown = pixel(&live[0].rgba);
				assert_eq!(shown[0] > shown[2], red, "step {step}: {shown:?}");
			}
		}
		assert!(kept.live_cache.lock().is_some(), "the live cache stays seeded");
	}

	/// Once an image that failed has loaded, a live view holds nothing for missing, and compares only what changed again.
	#[test]
	fn a_live_view_forgets_a_failure_once_it_has_loaded() {
		use super::super::{CameraSpec, ClipKept, Renderer, ViewRequest};
		use rbx_dom_weak::InstanceBuilder;
		let state = FixtureState::new("live-gpu-retry");
		let assets = r_object_assets::Assets::with_provided(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let mut model = crate::scene::build::ModelBuilder::new("Sign");
		let part = model.part(&crate::scene::build::PartSpec { size: Vec3::splat(4.0), ..Default::default() });
		model.child(part, InstanceBuilder::new("Decal").with_property("Texture", "rbxassetid://7"));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		(scene.live, scene.play) = (true, true);
		let renderer = Renderer::new(crate::render::test_gpu(), assets.clone()).expect("a renderer");
		let views = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -12.0], target: [0.0; 3], fov: 40.0 }, ..Default::default() }];
		let kept = ClipKept::live();
		let frame = || {
			let missing = renderer.render_kept(&scene, &views, &kept).expect("a frame").1.missing;
			(missing, kept.live_cache.lock().as_ref().expect("a live cache").any_missing)
		};
		let (missing, held) = frame();
		assert!(held && missing.iter().any(|line| line.contains("rbxassetid://7")), "{missing:?}");
		assets.provide("rbxassetid://7", crate::output::encode_png(8, 8, &[200, 40, 40, 255].repeat(64), true).unwrap()).unwrap();
		renderer.forget_failures();
		let (missing, held) = frame();
		assert!(!held && missing.is_empty(), "the image is there: {missing:?}");
	}

	/// A see-through R6 Torso of Plastic whose Transparency changes in a kept live view is as solid as a fresh render draws it, whatever it reflects:
	/// the Transparency alone doesn't say how solid it is there (InstanceData's color in render/mod.rs).
	#[test]
	fn a_live_torso_that_fades_stays_as_solid_as_its_reflectance_makes_it() {
		use super::super::{Background, CameraSpec, ClipKept, Renderer, ViewRequest};
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::Enum;
		let state = FixtureState::new("live-gpu-solid");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let views = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 12.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() }];
		for reflectance in [0.0, 0.5, 1.0] {
			let mut model = crate::scene::build::ModelBuilder::new("Rig");
			let root = model.model;
			model.part(&crate::scene::build::PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -6.0)), size: Vec3::new(40.0, 40.0, 1.0), color: [255; 3], cast_shadow: false, ..Default::default() });
			model.part(&crate::scene::build::PartSpec { name: "Torso".into(), size: Vec3::new(2.0, 2.0, 1.0), color: [40, 60, 160], material: 256, transparency: 0.3, reflectance, cast_shadow: false, ..Default::default() });
			model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(0)));
			let mut scene = crate::scene::extract::extract(&model.into_document());
			(scene.live, scene.play) = (true, true);
			let torso = scene.parts.iter().position(|part| part.path.ends_with("Torso")).expect("the Torso");
			let kept = ClipKept::live();
			for (step, transparency) in [0.3, 0.4, 0.5, 0.45, 0.6].into_iter().enumerate() {
				Arc::make_mut(&mut scene.parts[torso]).transparency = transparency;
				let (live, _) = renderer.render_kept(&scene, &views, &kept).expect("a live frame");
				let (fresh, _) = renderer.render_kept(&scene, &views, &ClipKept::new()).expect("a fresh frame");
				let middle = |image: &[u8]| -> [u8; 3] { image[(32 * 64 + 32) * 4..][..3].try_into().unwrap() };
				assert_eq!(live[0].rgba, fresh[0].rgba, "Reflectance {reflectance}, step {step}: the middle {:?} live, {:?} fresh", middle(&live[0].rgba), middle(&fresh[0].rgba));
			}
			assert!(kept.live_cache.lock().is_some(), "Reflectance {reflectance}: the live cache stays seeded");
		}
	}

	/// A kept view whose parts move every frame keeps its GPU-driven draws' caches at what the scene draws: a part prepared
	/// again (a new id each frame it moves) forgets its old id's draw records and occluder, which
	/// would grow by every moving part's draws a frame.
	#[test]
	fn moving_parts_leave_the_draw_caches_at_the_scenes_size() {
		use super::super::{CameraSpec, ClipKept, Renderer, ViewRequest};
		let state = FixtureState::new("live-gpu-caches");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		// (the caches are the GPU-driven path's: a software adapter such as a CI runner's WARP, or R_OBJECT_GPU_DRIVEN=0, draws
		// on the legacy path, which keeps none)
		if !renderer.draws_gpu_driven() {
			eprintln!("skipped: this device draws on the legacy path ({}), which keeps no indirect draw caches", renderer.gpu.adapter_info.name);
			return;
		}
		let part = |name: String, pos: Vec3| {
			Arc::new(Part { path: format!("Workspace.{name}"), cframe: Affine3A::from_translation(pos), size: Vec3::splat(2.0), color: Vec3::new(0.8, 0.3, 0.2), seed: 7, ..block(Vec3::ZERO, Vec3::ONE) })
		};
		let views = [ViewRequest { width: 64, height: 36, camera: CameraSpec::LookAt { eye: [14.0, 11.0, -14.0], target: [0.0, 1.5, 0.0], fov: 65.0 }, ..Default::default() }];
		let movers = 8;
		let mut scene = Scene { live: true, play: true, ..Default::default() };
		scene.parts.push(Arc::new(Part { size: Vec3::new(40.0, 2.0, 40.0), ..(*part("Floor".into(), Vec3::new(0.0, -1.0, 0.0))).clone() }));
		for i in 0..movers {
			scene.parts.push(part(format!("Mover{i}"), Vec3::new(i as f32 * 2.0 - 8.0, 2.0, 0.0)));
		}
		let kept = ClipKept::live();
		// (the most it held: a texture's residency changing, as other tests' loads do, clears the cache at any frame)
		let mut most = 0;
		for frame in 0..90 {
			for (i, mover) in scene.parts.iter_mut().enumerate().skip(1) {
				// Exercise both unchanged ranges and swaps across the floor's cell boundary.
				let shift = if frame % 4 < 2 { 0.0 } else { 8.0 };
				Arc::make_mut(mover).cframe = Affine3A::from_translation(Vec3::new(i as f32 * 2.0 - 8.0 + shift, 2.0 + frame as f32 * 0.05, 0.0));
			}
			renderer.render_kept(&scene, &views, &kept).expect("a frame");
			most = most.max(kept.indirect.cache_lens().0);
		}
		assert!(most <= (movers + 1) * 4, "the cache holds the scene's draws, not every frame's ({most} records)");
	}

	/// The light grid of a live view, whose list of what fills it goes on from frame to frame, is one built anew, whatever becomes of the
	/// parts: one that fills nothing goes from before the others, a part is there twice, two change places, a MeshPart ceases to collide and
	/// does again, one's CFrame is no number for a while, a MeshPart is a NegateOperation for a while, each with another part that moves in
	/// the two frames after. The list is made anew once for each of these, but for two that change places, and for no move.
	#[test]
	fn a_live_views_grid_follows_its_parts() {
		use super::super::CameraSpec;
		use super::super::docs_meshes_tests::{WHITE, mesh_file, square};
		use crate::render::fixture_state::file_uri;
		use crate::scene::collision::PartCollision;

		let state = FixtureState::new("grid-follows");
		let file = state.path().join("square.mesh");
		std::fs::write(&file, mesh_file(&[vec![square(WHITE)]], false)).unwrap();
		let renderer = state.renderer();
		let mut scene = crate::scene::extract::extract(&crate::scene::build::ModelBuilder::new("Grid").into_document());
		(scene.live, scene.play, scene.environment.global_shadows) = (true, true, true);
		let made = |name: &str, x: f32, casts: bool| Part { path: name.into(), cast_shadow: casts, ..block(Vec3::new(x - 7.0, 8.0, -7.0), Vec3::new(x + 7.0, 10.0, 7.0)) };
		// (solid: it fills its box, drawn or not)
		let solid = |part: &Part, told_solid: bool| Arc::new(Part { collision: Some(Arc::new(PartCollision { data: None, shape: None, can_collide: true, can_query: true, can_touch: true, box_fidelity: !told_solid, told_solid })), ..part.clone() });
		let mut mesh = made("Mesh", 32.0, true);
		mesh.class = "MeshPart".into();
		mesh.geometry = Geometry::MeshPart { mesh: file_uri(&file), initial_size: Vec3::splat(4.0), fidelity: 0 };
		scene.parts = vec![Arc::new(made("Glow", -50.0, false)), Arc::new(made("A", -32.0, true)), Arc::new(made("B", -10.0, true)), Arc::new(made("C", 11.0, true)), solid(&mesh, true)];
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 40.0, 60.0], target: [0.0, 0.0, 0.0], fov: 60.0 }, bloom: false, ..Default::default() }];
		let kept = ClipKept::live();
		let at = |scene: &Scene, name: &str| scene.parts.iter().position(|part| part.path == name).unwrap();
		// The grid of `scene` is a new one's. Says how many parts fill it, and how many times they were all looked for so far
		let draw = |scene: &Scene| {
			renderer.render_kept(scene, &views, &kept).unwrap();
			let cache = kept.live_cache.lock();
			let cache = cache.as_ref().expect("a live cache");
			let light_box = light_box::first(scene, &views, cache.geometry.framing.camera, Some(&kept.light_boxes));
			let grid = &cache.grid.as_ref().expect("a live grid").state;
			grid.check(scene, cache.last_grid_sun, light_box);
			(grid.fillers, cache.grid_fillers.found)
		};
		let lift = |scene: &mut Scene, by: f32| {
			let b = at(scene, "B");
			Arc::make_mut(&mut scene.parts[b]).cframe.translation.y += by;
		};
		// (the first frame is prepared whole, the next one makes the list)
		draw(&scene);
		lift(&mut scene, 4.0);
		let (mut filled, mut found) = draw(&scene);
		assert_eq!((filled, found), (4, 1));
		type Change = fn(&mut Scene, usize, &dyn Fn(&Part, bool) -> Arc<Part>);
		// (what becomes of the parts, whose it is, how many more fill the grid then, and how often they are all looked for)
		let changes: [(&str, &str, i32, usize, Change); 9] = [
			("one that fills nothing goes from before the others", "Glow", 0, 1, |scene, at, _| drop(scene.parts.remove(at))),
			("a part is there twice", "A", 1, 1, |scene, at, _| scene.parts.insert(at, scene.parts[at].clone())),
			("two change places", "A", 0, 0, |scene, at, _| scene.parts.swap(at, at + 3)),
			("a mesh ceases to be solid", "Mesh", -1, 1, |scene, at, solid| scene.parts[at] = solid(&scene.parts[at], false)),
			("the mesh is solid again", "Mesh", 1, 1, |scene, at, solid| scene.parts[at] = solid(&scene.parts[at], true)),
			("a CFrame is no number", "C", -1, 1, |scene, at, _| Arc::make_mut(&mut scene.parts[at]).cframe.translation.y = f32::NAN),
			("the CFrame is one again", "C", 1, 1, |scene, at, _| Arc::make_mut(&mut scene.parts[at]).cframe.translation.y = 20.0),
			("the mesh is a NegateOperation", "Mesh", -1, 1, |scene, at, _| Arc::make_mut(&mut scene.parts[at]).class = "NegateOperation".into()),
			("the mesh is a MeshPart again", "Mesh", 1, 1, |scene, at, _| Arc::make_mut(&mut scene.parts[at]).class = "MeshPart".into()),
		];
		for (said, whose, more, looks, change) in changes {
			let place = at(&scene, whose);
			change(&mut scene, place, &solid);
			let (now, _) = draw(&scene);
			assert_eq!(now as i32, filled as i32 + more, "{said}: what fills the grid");
			// (a grid nothing of which changed isn't built, nor the list made before the next one is)
			lift(&mut scene, 4.0);
			let (_, then) = draw(&scene);
			assert_eq!(then - found, looks, "{said}: how often all the parts are looked through");
			lift(&mut scene, -4.0);
			assert_eq!(draw(&scene), (now, then), "{said}: a part that moves has none of them looked for");
			(filled, found) = (now, then);
		}
	}

	/// A live view keeps where its grid's casters stand and what reads it, and looks only at what changed: after every move, removal and
	/// change of what shows it knows what a look at the whole scene finds, and its grid reaches as far as one placed anew once the next
	/// one is built, though it moves less often.
	#[test]
	fn a_live_views_grid_reaches_as_far_as_one_placed_anew() {
		use super::super::{Background, CameraSpec, ClipKept, Renderer, ViewRequest};
		use crate::render::lightgrid::tests::random_shares;
		let state = FixtureState::new("live-gpu-grid-place");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut model = crate::scene::build::ModelBuilder::new("Lit");
		let holder = model.part(&crate::scene::build::PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 80.0, 0.0)), size: Vec3::ONE, transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(holder, rbx_dom_weak::InstanceBuilder::new("ParticleEmitter").with_property("LightInfluence", 1.0f32).with_property("Rate", 0.0f32));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(scene.particles.len(), 1);
		(scene.live, scene.play, scene.environment.global_shadows) = (true, true, true);
		let mut random = random_shares(4711);
		let place = |random: &mut dyn FnMut() -> f32| Vec3::new(random() * 300.0 - 150.0, random() * 170.0 - 70.0, random() * 300.0 - 150.0);
		for index in 0..16 {
			let (at, casts) = (place(&mut random), index % 4 == 0);
			let half = if casts { Vec3::new(12.0, 2.0, 12.0) } else { Vec3::splat(1.0) };
			let at = if casts { at.with_y(100.0 + at.y * 0.1) } else { at };
			scene.parts.push(Arc::new(Part { path: format!("P{index}"), cast_shadow: casts, ..block(at - half, at + half) }));
		}
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 90.0, 60.0], target: [0.0, 90.0, 0.0], fov: 60.0 }, background: Background::Color([0.0; 3]), bloom: false, quality: Some(1), ..Default::default() }];
		let kept = ClipKept::live();
		let (mut places, mut anews) = (Vec::new(), Vec::new());
		for step in 0..60 {
			let any = 1 + (random() * (scene.parts.len() - 2) as f32) as usize;
			match step % 10 {
				// (nothing but the emitter)
				4 => scene.particles[0].cframe.translation = place(&mut random).into(),
				7 => drop(scene.parts.remove(any)),
				8 => {
					let part = Arc::make_mut(&mut scene.parts[any]);
					part.transparency = 1.0 - part.transparency;
				}
				9 => {}
				_ => {
					let part = Arc::make_mut(&mut scene.parts[any]);
					let to = place(&mut random);
					part.cframe.translation = if part.cast_shadow { to.with_y(100.0 + to.y * 0.1) } else { to }.into();
				}
			}
			renderer.render_kept(&scene, &views, &kept).expect("a frame");
			if let Some(next) = &mut kept.live_cache.lock().as_mut().expect("the live cache stays seeded").grid_next {
				next.wait();
			}
			renderer.render_kept(&scene, &views, &kept).expect("the next frame");
			let mut cache = kept.live_cache.lock();
			let cache = cache.as_mut().expect("the live cache stays seeded");
			let light_box = light_box::first(&scene, &views, cache.geometry.framing.camera, Some(&kept.light_boxes)).unwrap();
			let sun = lightgrid::grid_sun(&scene);
			let anew = lightgrid::place_in(&scene, Some(light_box), sun).unwrap();
			let lies = cache.geometry.grid_place.unwrap();
			assert!(lies.reaches(&anew), "step {step}: {lies:?} for {anew:?}");
			if let Some(grid) = cache.grid.as_ref().filter(|grid| grid.state.kept()) {
				assert_eq!(grid.state.place(), lies, "step {step}");
				grid.state.check(&scene, sun, Some(light_box));
			}
			let [reads, reads_anew] = cache.grid_lies.readers_and_anew(&scene, light_box.sun_corners());
			assert!(reads.is_none() || reads == reads_anew, "step {step}: {reads:?} for {reads_anew:?}");
			for (places, place) in [(&mut places, lies), (&mut anews, anew)] {
				if places.last() != Some(&place) {
					places.push(place);
				}
			}
		}
		assert!(anews.len() > 8 && places.len() < anews.len(), "the grid moved {} times, one placed anew {}", places.len(), anews.len());
	}

	/// No frame of a live view builds its light grid anew for a part that falls out of it, however far: the grid that goes on to the part
	/// is built beside the frames, and the frame that takes it brings it up to date where a caster has moved meanwhile. Counted in voxels.
	#[test]
	fn a_part_that_falls_out_of_a_live_views_grid_costs_no_frame_a_grid() {
		use super::super::{Background, CameraSpec, ClipKept, Renderer, ViewRequest};
		let state = FixtureState::new("live-gpu-grid-falling");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut scene = crate::scene::extract::extract(&crate::scene::build::ModelBuilder::new("Falling").into_document());
		assert!(scene.parts.is_empty());
		(scene.live, scene.play, scene.environment.global_shadows) = (true, true, true);
		let mut part = |low: Vec3, size: Vec3, casts: bool| {
			let path = format!("P{}", scene.parts.len());
			scene.parts.push(Arc::new(Part { path, cast_shadow: casts, ..block(low, low + size) }));
		};
		part(Vec3::new(-20.0, 80.0, -20.0), Vec3::splat(2.0), false);
		part(Vec3::new(-20.0, 92.0, -20.0), Vec3::splat(2.0), true);
		part(Vec3::new(-100.0, 100.0, -100.0), Vec3::new(200.0, 4.0, 200.0), true);
		for index in 0..2000 {
			part(Vec3::new((index % 50) as f32 * 4.0 - 100.0, 88.0, (index / 50) as f32 * 5.0 - 100.0), Vec3::splat(2.0), true);
		}
		let views = [ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 90.0, 60.0], target: [0.0, 90.0, 0.0], fov: 60.0 }, background: Background::Color([0.0; 3]), bloom: false, quality: Some(1), ..Default::default() }];
		let kept = ClipKept::live();
		let mut frame = |fall: f32, slide: f32, wait: bool| {
			Arc::make_mut(&mut scene.parts[0]).cframe.translation.y = 81.0 - fall;
			Arc::make_mut(&mut scene.parts[1]).cframe.translation.x = -19.0 + slide;
			if wait && let Some(next) = kept.live_cache.lock().as_mut().and_then(|cache| cache.grid_next.as_mut()) {
				next.wait();
			}
			lightgrid::work();
			renderer.render_kept(&scene, &views, &kept).expect("a frame");
			let work = lightgrid::work();
			let cache = kept.live_cache.lock();
			let cache = cache.as_ref().expect("the live cache stays seeded");
			let light_box = light_box::first(&scene, &views, cache.geometry.framing.camera, Some(&kept.light_boxes));
			let sun = lightgrid::grid_sun(&scene);
			let grid = cache.grid.as_ref().expect("a live grid");
			// (builds one of its size to compare)
			grid.state.check(&scene, sun, light_box);
			let rebuilt = lightgrid::work();
			let (lies, building) = (grid.state.place(), cache.grid_next.is_some());
			(work, rebuilt, building, lies.reaches(&lightgrid::place_in(&scene, light_box, sun).unwrap()))
		};
		assert!(frame(0.0, 0.0, false).3, "the first grid reaches the part");
		let (mut built_beside, mut outgrown) = (false, false);
		for step in 1..=24 {
			let (work, rebuilt, building, reaches) = frame(step as f32 * 8.0, step as f32 * 0.5, false);
			built_beside |= building;
			outgrown |= !reaches;
			assert!(work * 4 < rebuilt, "frame {step} worked on {work} voxels, a grid takes {rebuilt}");
		}
		assert!(built_beside && outgrown, "the part never left the grid");
		let (work, rebuilt, building, reaches) = frame(200.0, 20.0, true);
		assert!(work * 4 < rebuilt, "the frame that takes the next grid worked on {work} voxels, a grid takes {rebuilt}");
		assert!(reaches && !building);
		assert_eq!(frame(200.0, 20.0, true).0, 0, "a frame in which nothing moves");
	}

	/// The list that orders see-through parts at one distance is kept while only the camera moves,
	/// updated incrementally in place when a part moves (matching a fresh render byte-for-byte),
	/// and isolated if an external holder keeps a clone of an earlier frame's list.
	#[test]
	fn a_live_view_keeps_and_updates_its_list_of_see_through_parts() {
		use crate::render::CameraSpec;
		use crate::scene::build::{ModelBuilder, PartSpec};

		let state = FixtureState::new("live-listed");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let mut model = ModelBuilder::new("Pair");
		for size in [2.0, 1.0] {
			model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::X), size: Vec3::splat(size), transparency: 0.4, cast_shadow: false, ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.live = true;
		let kept = ClipKept::live();

		let view_at = |eye: f32| [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [eye, 3.0, -9.0], target: [1.0, 0.0, 0.0], fov: 50.0 }, bloom: false, ..Default::default() }];

		// Frame 0: builds `Listed` once.
		let (img0, _) = renderer.render_kept(&scene, &view_at(4.0), &kept).unwrap();
		let (ptr0, gens0) = {
			let guard = kept.live_cache.lock();
			let arc = &guard.as_ref().expect("live layout").geometry.listed;
			(Arc::as_ptr(arc) as usize, arc.get().expect("list built").lock().generations())
		};

		// Frame 1: camera moves only -> same Arc, same generations.
		let (img1, _) = renderer.render_kept(&scene, &view_at(-4.0), &kept).unwrap();
		let (ptr1, gens1) = {
			let guard = kept.live_cache.lock();
			let arc = &guard.as_ref().expect("live layout").geometry.listed;
			(Arc::as_ptr(arc) as usize, arc.get().expect("list kept").lock().generations())
		};
		assert_eq!(ptr0, ptr1, "nothing changed but the camera");
		assert_eq!(gens0, gens1, "camera move must not mutate the list");
		let (fresh1, _) = renderer.render_kept(&scene, &view_at(-4.0), &ClipKept::new()).unwrap();
		assert_eq!(img1[0].rgba, fresh1[0].rgba);

		// Frame 2: both parts move while no external clone is held -> reused in place (same Arc), generations advance, byte-identical to fresh.
		for part in &mut scene.parts {
			Arc::make_mut(part).cframe.translation.x = 1.5;
		}
		let (img2, _) = renderer.render_kept(&scene, &view_at(-4.0), &kept).unwrap();
		let (ptr2, gens2, held_clone) = {
			let guard = kept.live_cache.lock();
			let arc = &guard.as_ref().expect("live layout").geometry.listed;
			(Arc::as_ptr(arc) as usize, arc.get().expect("list updated").lock().generations(), arc.clone())
		};
		assert_eq!(ptr1, ptr2, "unshared list updates incrementally in place");
		assert!(gens2.2 > gens1.2, "thing generation must advance on part move: {gens1:?} -> {gens2:?}");
		let (fresh2, _) = renderer.render_kept(&scene, &view_at(-4.0), &ClipKept::new()).unwrap();
		assert_eq!(img2[0].rgba, fresh2[0].rgba);

		// Frame 3: external clone `held_clone` is alive -> mutation allocates a fresh Arc so `held_clone` stays untouched.
		for part in &mut scene.parts {
			Arc::make_mut(part).cframe.translation.x = 2.0;
		}
		let (img3, _) = renderer.render_kept(&scene, &view_at(-4.0), &kept).unwrap();
		let ptr3 = {
			let guard = kept.live_cache.lock();
			let arc = &guard.as_ref().expect("live layout").geometry.listed;
			assert!(arc.get().is_some());
			Arc::as_ptr(arc) as usize
		};
		assert_ne!(ptr2, ptr3, "shared list must not mutate through a live clone");
		assert_eq!(held_clone.get().unwrap().lock().generations(), gens2, "held clone stays unchanged");
		let (fresh3, _) = renderer.render_kept(&scene, &view_at(-4.0), &ClipKept::new()).unwrap();
		assert_eq!(img3[0].rgba, fresh3[0].rgba);
		let _ = img0;
	}
