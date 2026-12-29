	use crate::render::fixture_state::FixtureState;
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, NumberSequence, NumberSequenceKeypoint, Variant};

	use super::super::camera::CameraSpec;
	use super::super::{Renderer, ViewRequest};
	use crate::scene::build::{ModelBuilder, PartSpec};
	use crate::scene::environment::PostEffect;

	/// Six steps in the scene board's views, twelve in the recorded ones 1116 and 1620 tall (where in between: not yet measured)
	#[test]
	fn sun_rays_take_fewer_steps_in_a_small_view() {
		assert_eq!([360, 404, 606, 1116, 1620].map(super::sun_rays_steps), [6, 6, 6, 12, 12]);
	}

	#[test]
	fn a_field_of_any_floats_reaches_the_shaders_as_numbers() {
		let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, f32::MIN, -1.0, 0.0, 12.0];
		for focus_distance in odd {
			for in_focus_radius in odd {
				for intensity in odd {
					let effect = PostEffect::DepthOfField { far_intensity: intensity, focus_distance, in_focus_radius, near_intensity: intensity };
					let focus = super::depth_of_field(&[effect]).unwrap();
					assert!(focus.iter().all(|value| value.is_finite()) && (focus[0] + focus[1]).is_finite(), "{focus:?}");
					for distance in [0.0, 1.0, 1e9] {
						assert!((0.0..=1.0).contains(&super::far_blur_share(focus, distance, 1116)), "{focus:?} at {distance}");
					}
				}
			}
		}
		let plain = PostEffect::DepthOfField { far_intensity: 0.75, focus_distance: 0.05, in_focus_radius: 10.0, near_intensity: 0.25 };
		assert_eq!(super::depth_of_field(&[plain]), Some([0.05, 10.0, 0.75, 0.25]));
	}

	#[test]
	fn far_blur_share_follows_the_field() {
		let cutscene = [85.0, 30.0, 0.79, 0.0];
		assert_eq!(super::far_blur_share(cutscene, 100.0, 1116), 0.0, "in focus");
		assert!(super::far_blur_share(cutscene, 160.0, 1116) < 0.25, "just past the field's far edge");
		let default = [0.05, 10.0, 0.75, 0.75];
		assert!(super::far_blur_share([0.0, 0.0, 1.0, 0.75], 1e6, 1116) > 0.999, "the largest, where the field starts at the camera");
		// post.wgsl has the same figures
		let source = include_str!("../../../shaders/post.wgsl");
		for (name, value) in [("DOF_FAR_START", super::DOF_FAR_START), ("DOF_FAR_SLOPE", super::DOF_FAR_SLOPE), ("DOF_FAR_LAST", super::DOF_FAR_LAST)] {
			assert!(source.contains(&format!("const {name}: f32 = {value:?};")), "post.wgsl's {name} differs");
		}
		assert!(super::far_blur_share(default, 50.0, 1116) > super::far_blur_share(default, 20.0, 1116));
		assert_eq!(super::far_blur_share(cutscene, 5000.0, 1116), super::far_blur_share(cutscene, 500.0, 1116), "no farther than 500 studs");
	}

	/// A white Beam 60 studs out before a black backdrop 600 out: Roblox's default field blurs it by its own
	/// depth, a near-only field leaves it sharp (the backdrop behind it is far) (post-depth-blended).
	#[test]
	fn what_blends_takes_the_far_blur_of_its_own_depth() {
		let state = FixtureState::new("dof-blended");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let mut model = ModelBuilder::new("BlendedField");
		model.part(&PartSpec { name: "Backdrop".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 600.0)), size: Vec3::new(2000.0, 2000.0, 1.0), color: [0, 0, 0], material: 288, ..Default::default() });
		let anchor = model.part(&PartSpec { name: "Anchor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 60.0)), size: Vec3::splat(0.2), transparency: 1.0, ..Default::default() });
		let half = Vec3::new(0.0, 2.0, 0.0);
		let a0 = model.child(anchor, InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(-half))));
		let a1 = model.child(anchor, InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(half))));
		let white = Color3::new(1.0, 1.0, 1.0);
		model.child(
			anchor,
			InstanceBuilder::new("Beam")
				.with_property("Attachment0", Variant::Ref(a0))
				.with_property("Attachment1", Variant::Ref(a1))
				.with_property("Color", ColorSequence { keypoints: vec![ColorSequenceKeypoint::new(0.0, white), ColorSequenceKeypoint::new(1.0, white)] })
				.with_property("Transparency", NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, 0.0, 0.0), NumberSequenceKeypoint::new(1.0, 0.0, 0.0)] })
				.with_property("Width0", 4.0f32)
				.with_property("Width1", 4.0f32)
				.with_property("FaceCamera", true)
				.with_property("LightInfluence", 0.0f32)
				.with_property("TextureSpeed", 0.0f32),
		);
		let document = model.into_document();
		let (width, height) = (600usize, 1116usize);
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: [0.0, 0.0, 10.0], fov: 20.0 }, ..Default::default() };
		let draw = |effects: Vec<PostEffect>| {
			let mut scene = crate::scene::extract::extract(&document);
			scene.environment.effects = effects;
			renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.pop().unwrap().rgba
		};
		// the pixels of the middle row on the beam's edges, between dark and the beam's own light
		let spill = |rgba: &[u8]| {
			let row = height / 2 * width * 4;
			(0..width).map(|x| rgba[row + x * 4]).filter(|value| (16..200).contains(value)).count()
		};
		let field = |far: f32, focus: f32, radius: f32, near: f32| vec![PostEffect::DepthOfField { far_intensity: far, focus_distance: focus, in_focus_radius: radius, near_intensity: near }];
		let sharp = spill(&draw(Vec::new()));
		let default = spill(&draw(field(0.75, 0.05, 10.0, 0.75)));
		let near = spill(&draw(field(0.0, 300.0, 10.0, 1.0)));
		assert!(default >= sharp + 12, "the default field blurs the beam's edges: {default} ramp pixels against {sharp}");
		assert!(near.abs_diff(sharp) <= 1, "a near-only field leaves it sharp before the far backdrop: {near} ramp pixels against {sharp}");
	}

	/// On a machine with Roblox installed, check the same Studio measurements under the stand-in sky too.
	#[test]
	fn the_near_blur_under_the_stand_in_sky() {
		let state = FixtureState::new("dof-near-no-install");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(state.path().join("no-install")), ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		near_board_outline(&renderer);
		near_board_width(&renderer);
	}

	/// Grey boards before a wall in focus 40 studs off, InFocusRadius 5: the light across their top edge as Studio 0.752 shows it (the
	/// same scene in a view 1063 x 1189: 1275 pixels a unit of tangent, the edge 0.37 of the way down the second row of four).
	#[test]
	fn a_near_board_reaches_past_its_outline_by_how_near_it_is() {
		let state = FixtureState::new("dof-near");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		near_board_outline(&renderer);
	}

	fn near_board_outline(renderer: &Renderer) {
		// (as wide as recorded: how the near layer reads the picture goes by the view's shape; the board is looked at in its middle column)
		let (width, height, pixels, middle) = (1063usize, 1189usize, 1275.0f32, 160usize);
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: [0.0, 0.0, 10.0], fov: 2.0 * (height as f32 / 2.0 / pixels).atan().to_degrees() }, ..Default::default() };
		// the share of the board's light in the rows from the edge up (and the first two within), with a board along the bottom border or none
		let across = |distance: f32, near_intensity: f32, border: bool| {
			let mut model = ModelBuilder::new("Near");
			let mut board = |name: &str, z: f32, [left, right, top, bottom]: [f32; 4], grey: u8| {
				let at = |pixel: f32, size: usize| (pixel - size as f32 / 2.0) / pixels * z;
				// (the camera looks along +Z: its right is -X)
				let (x, y) = ([-at(right, width), -at(left, width)], [-at(top, height), -at(bottom, height)]);
				model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, z + 0.025)), size: Vec3::new(x[1] - x[0], y[0] - y[1], 0.05), color: [grey; 3], cast_shadow: false, ..Default::default() });
			};
			board("Wall", 40.0, [-200.0, 1263.0, -200.0, 1400.0], 38);
			board("Board", distance, [100.0, 220.0, 565.37, 690.0], 178);
			if border {
				board("Border", 8.0, [-100.0, 1163.0, 1174.0, 1300.0], 178);
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity: 0.0, focus_distance: 40.0, in_focus_radius: 5.0, near_intensity }];
			let rgba = renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.pop().unwrap().rgba;
			let light = |row: usize| (rgba[(row * width + middle) * 4 + 1] as f32).powi(2);
			let share = |row: usize| (light(row) - light(500)) / (light(630) - light(500));
			([1, 2, 3, 4].map(|out| share(565 - out)), [1, 2].map(|within| share(565 + within)), share(565 - 11))
		};
		let close = |what: &str, ours: &[f32], studio: &[f32]| assert!(ours.iter().zip(studio).all(|(a, b)| (a - b).abs() < 0.05), "{what}: {ours:.3?}, Studio {studio:?}");
		let (out, within, _) = across(8.0, 1.0, false);
		close("8 studs off, past the edge", &out, &[0.317, 0.167, 0.074, 0.036]);
		close("8 studs off, within it", &within, &[0.690, 0.746]);
		// (as blurred within, and half as much of it past the edge)
		let (out, within, _) = across(20.0, 1.0, false);
		close("20 studs off, past the edge", &out, &[0.162, 0.085, 0.037, 0.019]);
		close("20 studs off, within it", &within, &[0.694, 0.744]);
		let (out, _, _) = across(8.0, 0.1, false);
		close("NearIntensity 0.1 stays within the outline", &out, &[0.0; 4]);
		// a near board along the bottom border widens the blur of every other one
		let [bare, bordered] = [false, true].map(|border| across(8.0, 1.0, border).2);
		assert!(bare < 0.02 && (0.4..0.62).contains(&bordered), "11 rows out {bare} of the board's light, {bordered} with a board along the border (Studio: 0 and 0.51)");
	}

	/// Before an orthographic camera the field goes by the way from the view's axis and not by the depth of what is opaque, as in Studio
	/// ([`super::FieldView`]); what blends before nothing goes by its own distance. A board of two greys whose edge runs across the view.
	#[test]
	fn an_orthographic_view_blurs_by_the_way_from_its_axis() {
		use crate::scene::camera::{CameraInstance, FieldOfViewMode, OrthographicMode, ProjectionType};
		let state = FixtureState::new("dof-orthographic");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let size = 600usize;
		let camera = CameraSpec::Instance(CameraInstance { components: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], field_of_view: 70.0, field_of_view_mode: FieldOfViewMode::Vertical, projection_type: ProjectionType::Orthographic, orthographic_mode: OrthographicMode::Vertical, orthographic_size: 20.0, focus: None });
		// the rows the edge is blurred over 1.33, 4 and 6.67 studs right of the axis
		let blurred = |distance: f32, transparency: f32, [focus_distance, in_focus_radius, near_intensity, far_intensity]: [f32; 4]| {
			let mut model = ModelBuilder::new("Halves");
			for (name, y, grey) in [("Light", 200.01, 178), ("Dark", -199.99, 51)] {
				model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(0.0, y, -distance - 0.025)), size: Vec3::new(400.0, 400.0, 0.05), color: [grey; 3], transparency, material: 288, cast_shadow: false, ..Default::default() });
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity, focus_distance, in_focus_radius, near_intensity }];
			let request = ViewRequest { width: size as u32, height: size as u32, camera: camera.clone(), background: crate::render::Background::Color([0.0; 3]), bloom: false, ..Default::default() };
			let rgba = renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.pop().unwrap().rgba;
			[4.0f32 / 3.0, 4.0, 20.0 / 3.0].map(|across| {
				let light = |row: usize| (rgba[(row * size + size / 2 + (across * size as f32 / 20.0) as usize) * 4 + 1] as f32).powi(2);
				let [above, below] = [size / 2 - 31, size / 2 + 31].map(light);
				assert!(above > below + 1000.0, "{distance} studs off, Transparency {transparency}: {above} above the edge, {below} below");
				(size / 2 - 30..size / 2 + 30).filter(|&row| (0.03..0.97).contains(&((light(row) - below) / (above - below)))).count()
			})
		};
		for distance in [4.0, 30.0, 400.0] {
			let far = blurred(distance, 0.0, [1.0, 0.0, 0.0, 1.0]);
			assert!(far[0] <= 1 && far[1] > 6 && far[2] > far[1], "{distance} studs off, FocusDistance 1: {far:?} rows, Studio [1, 16, 21] in a view 1189 tall");
			let near = blurred(distance, 0.0, [5.0, 2.0, 1.0, 0.0]);
			assert!(near[0] > 12 && near[1] <= 1 && near[2] <= 1, "{distance} studs off, before a band from 3: {near:?} rows, Studio [21, 1, 1]");
			let none = blurred(distance, 0.0, [12.0, 2.0, 0.0, 1.0]);
			assert!(none.iter().all(|&rows| rows <= 1), "{distance} studs off, a band to 14: {none:?} rows, Studio [1, 1, 1]");
		}
		for (distance, blurs) in [(4.0, false), (13.0, false), (60.0, true), (400.0, true)] {
			let rows = blurred(distance, 0.5, [12.0, 2.0, 0.0, 1.0]);
			assert!(rows.iter().all(|&rows| (rows > 1) == blurs), "see-through, {distance} studs off, a band to 14: {rows:?} rows");
		}
	}

	/// The near blur's spread grows with the view's height, and past [`super::DOF_NEAR_SMALL_VIEW`] its level gets coarser: two boards side
	/// by side 8 studs off before a field from 35, at NearIntensity 0.2, where that spread is the only blur, and at 0.5. The share of the light one has over the other in the columns across their edge, as Studio
	/// 0.752 shows it in a view 1063 x 1189 and in ones 1037 wide.
	#[test]
	fn the_near_blur_spreads_wider_in_a_taller_view() {
		let state = FixtureState::new("dof-near-height");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		near_board_width(&renderer);
	}

	fn near_board_width(renderer: &Renderer) {
		// (NearIntensity, the view's height, its first column and the step to the next)
		let studio: [(f32, usize, [usize; 2], &[f32]); 4] = [
			(0.2, 1189, [31, 1], &[0.98, 0.91, 0.86, 0.73, 0.63, 0.53, 0.40, 0.26, 0.16, 0.05, 0.0]),
			(0.2, 580, [31, 1], &[0.99, 0.90, 0.70, 0.48, 0.22, 0.04, 0.0]),
			(0.5, 540, [20, 2], &[1.00, 1.00, 1.00, 0.98, 0.94, 0.87, 0.73, 0.56, 0.37, 0.20, 0.09, 0.03, 0.01, 0.00, 0.00]),
			(0.5, 550, [20, 2], &[0.97, 0.93, 0.90, 0.84, 0.79, 0.72, 0.64, 0.56, 0.47, 0.38, 0.29, 0.22, 0.14, 0.10, 0.05]),
		];
		for (near_intensity, height, [first, step], shares) in studio {
			let width = 65usize;
			let mut model = ModelBuilder::new("Near halves");
			// (the camera looks along +Z: its right is -X)
			for (name, x, grey) in [("Light", 4.0 - 0.003 * 8.0, 178), ("Dark", -4.0 - 0.003 * 8.0, 51)] {
				model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 8.025)), size: Vec3::new(8.0, 9.0, 0.05), color: [grey; 3], cast_shadow: false, ..Default::default() });
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity: 0.0, focus_distance: 40.0, in_focus_radius: 5.0, near_intensity }];
			let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 10.0], fov: 50.0 }, ..Default::default() };
			let rgba = renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.pop().unwrap().rgba;
			let light = |x: usize| (rgba[(height / 2 * width + x) * 4 + 1] as f32).powi(2);
			let drawn: Vec<f32> = (0..shares.len()).map(|place| (light(first + place * step) - light(63)) / (light(1) - light(63))).collect();
			assert!(drawn.iter().zip(shares).all(|(drawn, studio)| (drawn - studio).abs() < 0.08), "NearIntensity {near_intensity}, {height} px tall: {drawn:.2?}, Studio {shares:?}");
		}
	}

	/// How far the plates of [`near_plates`] are from the camera: from out of the near blur's reach to twice as near as it begins
	const NEAR_PLATES: [f32; 8] = [36.0, 30.0 / 1.1, 25.0, 30.0 / 1.3, 20.0, 30.0 / 1.7, 30.0 / 1.9, 15.0];

	/// The pixel at the middle of a plate of [`near_plates`]
	fn near_plate(place: usize) -> [usize; 2] {
		[80 + 160 * (place % 4), 101 + 202 * (place / 4)]
	}

	/// The green of every pixel of a recorded view of 644 x 404 (parity-opus-1223/post/20261225T0000Z-near, Roblox Studio 0.751, quality level 21): light
	/// Neon plates of 144 x 184 pixels in two rows of four, [`NEAR_PLATES`] studs off, before a dark wall 40 studs off that is in focus as all from 30
	/// studs on. Each has a dark square of 48 x 60 pixels turned by 3 degrees near its middle.
	fn near_plates(renderer: &Renderer, near_intensity: f32) -> Vec<f32> {
		plates_in_rows(renderer, &NEAR_PLATES, 202, near_intensity, false)
	}

	/// [`near_plates`] at these `distances`, four to a row of `row` pixels, in a view as tall as the rows. A `strip` as light over the last 7 rows,
	/// 13.6 studs off, widens the spread of the whole view (post.wgsl dof_near_reach).
	fn plates_in_rows(renderer: &Renderer, distances: &[f32], row: usize, near_intensity: f32, strip: bool) -> Vec<f32> {
		let height = row * distances.len() / 4;
		let middle = height as f32 / 2.0;
		let stud = 10f32.to_radians().tan() / 202.0;
		let mut model = ModelBuilder::new("Plates");
		// (the camera looks along +Z: its right is -X)
		let mut board = |name: String, [x, y]: [f32; 2], [w, h]: [f32; 2], z: f32, grey: u8, turn: f32| {
			let place = Vec3::new((322.0 - x) * stud * z, (middle - y) * stud * z, z + 0.025);
			let turned = Affine3A::from_rotation_translation(glam::Quat::from_rotation_z(turn.to_radians()), place);
			model.part(&PartSpec { name, cframe: turned, size: Vec3::new(w * stud * z, h * stud * z, 0.05), color: [grey; 3], material: 288, cast_shadow: false, ..Default::default() });
		};
		board("Wall".into(), [322.0, middle], [700.0, height as f32 + 40.0], 40.0, 51, 0.0);
		for (place, &distance) in distances.iter().enumerate() {
			let [x, y] = [80 + 160 * (place % 4), row / 2 + row * (place / 4)].map(|at| at as f32);
			let z = distance / (1.0 + ((x - 322.0) * stud).powi(2) + ((y - middle) * stud).powi(2)).sqrt();
			board(format!("Plate {place}"), [x, y], [144.0, 184.0], z, 114, 0.0);
			board(format!("Square {place}"), [x - 0.3, y - 0.2], [48.0, 60.0], z - 0.01, 25, 3.0);
		}
		if strip {
			board("Strip".into(), [322.0, height as f32 + 23.0], [684.0, 60.0], 30.0 / 2.2, 114, 0.0);
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity: 0.0, focus_distance: 40.0, in_focus_radius: 10.0, near_intensity }];
		let camera = CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 10.0], fov: 2.0 * (stud * middle).atan().to_degrees() };
		let request = ViewRequest { width: 644, height: height as u32, bloom: false, camera, ..Default::default() };
		let sky = renderer.prepare_environment(&scene);
		let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
		let rgba = views.pop().unwrap().finish(&mut stats).unwrap().rgba;
		rgba.iter().skip(1).step_by(4).map(|&green| f32::from(green)).collect()
	}

	/// The near layer drawn on the picture's own pixels (NearIntensity up to 0.2) leaves the picture where it is, blurs it by the square of how
	/// near it is and shows by that square: plates at five distances before a sharp band from 30 studs, each with a dark square of 48 x 60 pixels
	/// turned by 3 degrees, whose middle and width (the variance across) are told from the same view without the effect. Drawn on two pixels a
	/// texel (0.22 and up) the picture lies half a pixel to the right and up. What Studio shows: simulator recording
	/// parity-opus-1223/post/20261225T0000Z-near (Roblox Studio 0.751), views near-n0_12, near-n0_2 and near-n0_35.
	#[test]
	fn a_near_blur_on_the_picture_s_own_pixels_leaves_it_where_it_is() {
		let state = FixtureState::new("dof-near-fine");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		// (the last five plates)
		const NEARNESS: [f32; 5] = [0.3, 0.5, 0.7, 0.9, 1.0];
		let squares = |near_intensity: f32| -> [[f32; 3]; 5] {
			let picture = near_plates(&renderer, near_intensity);
			std::array::from_fn(|place| {
				let [x, y] = near_plate(place + 3);
				let at = |column: usize, row: usize| light(picture[row * 644 + column]);
				let plate = at(x - 44, y - 50);
				let mut sums = [0.0f64; 4];
				for row in y - 50..y + 50 {
					for column in x - 44..x + 44 {
						let dark = (plate - at(column, row)) as f64;
						let [across, down] = [column as f64 - x as f64, row as f64 - y as f64];
						for (sum, by) in sums.iter_mut().zip([1.0, across, down, across * across]) {
							*sum += dark * by;
						}
					}
				}
				let [across, down, square] = [1, 2, 3].map(|by| sums[by] / sums[0]);
				[across as f32, down as f32, (square - across * across) as f32]
			})
		};
		let sharp = squares(0.0);
		let studio: [(f32, [[f32; 3]; 5]); 3] = [
			(0.12, [[0.0, 0.0, -0.03], [0.002, -0.001, -0.02], [0.0, 0.0, 0.09], [0.0, 0.0, 0.30], [0.0, -0.001, 0.46]]),
			(0.2, [[0.0, 0.0, -0.05], [0.001, -0.001, -0.02], [0.0, -0.001, 0.16], [0.0, -0.001, 0.56], [0.0, 0.0, 0.94]]),
			(0.35, [[0.225, -0.171, 9.71], [0.346, -0.340, 10.56], [0.504, -0.497, 15.43], [0.499, -0.495, 17.25], [0.492, -0.484, 17.79]]),
		];
		for (near_intensity, shown) in studio {
			let drawn = squares(near_intensity);
			let moved: [[f32; 3]; 5] = std::array::from_fn(|place| std::array::from_fn(|by| drawn[place][by] - sharp[place][by]));
			println!("NearIntensity {near_intensity}: {moved:.3?}, Studio {shown:?}");
			if near_intensity > 0.2 {
				assert!(moved[2..].iter().all(|by| (by[0] - 0.5).abs() < 0.03 && (by[1] + 0.5).abs() < 0.03), "NearIntensity {near_intensity}, right and down: {moved:.3?}, Studio {shown:?}");
				continue;
			}
			for ((moved, shown), near) in moved.iter().zip(shown).zip(NEARNESS) {
				assert!(moved[..2].iter().all(|by| by.abs() < 0.02), "NearIntensity {near_intensity}, {near} near, moved right and down: {moved:.3?}, Studio {shown:?}");
				assert!((moved[2] - shown[2]).abs() < 0.12, "NearIntensity {near_intensity}, {near} near, the variance across: {moved:.3?}, Studio {shown:?}");
			}
		}
	}
	/// Two pixels a texel (NearIntensity over 0.2 in a view this small): what a near plate shows past its edges, and the light just within them, as
	/// recorded ([`near_plates`]): two pixels within and six past the left, right, upper and lower edge of the plates 0.7 and 0.9 near.
	#[test]
	fn a_near_plate_shows_past_its_edges_as_in_studio() {
		let state = FixtureState::new("dof-near-edges");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let picture = near_plates(&renderer, 0.35);
		let studio: [(usize, [[u8; 8]; 4]); 2] = [
			(5, [[147, 134, 49, 31, 23, 20, 18, 17], [159, 148, 99, 69, 43, 28, 21, 18], [163, 153, 83, 52, 34, 23, 19, 18], [152, 138, 69, 44, 29, 21, 19, 18]]),
			(6, [[147, 133, 66, 41, 26, 20, 18, 18], [159, 148, 127, 90, 56, 34, 23, 19], [163, 152, 110, 70, 42, 27, 21, 18], [152, 138, 93, 58, 35, 24, 19, 18]]),
		];
		for (place, edges) in studio {
			let [x, y] = near_plate(place);
			// (the second pixel within each edge)
			let ways = [("left", [x - 71, y]), ("right", [x + 70, y]), ("upper", [x, y - 91]), ("lower", [x, y + 90])];
			for ((edge, [x, y]), levels) in ways.into_iter().zip(edges) {
				let drawn: [f32; 8] = std::array::from_fn(|out| {
					let [column, row] = match edge {
						"left" => [x - out, y],
						"right" => [x + out, y],
						"upper" => [x, y - out],
						_ => [x, y + out],
					};
					picture[row * 644 + column]
				});
				assert!(drawn.iter().zip(levels).all(|(drawn, level)| (drawn - f32::from(level)).abs() <= 6.0), "plate {place}, {edge} edge: {drawn:?}, Studio {levels:?}");
			}
		}
	}

	/// Four pixels a texel (NearIntensity over 0.35 in a view taller than 540 pixels, so the default in a full window): plates in a view of 644 x 720,
	/// the levels three pixels apart from the third pixel within the left, right, upper and lower edge of those 0.5, 0.6 and 0.9 near, as recorded
	/// (parity-opus-1223/post/20261225T0415Z-near-tall, view tall-n0_75, Roblox Studio 0.751).
	#[test]
	fn a_near_plate_in_a_tall_view_shows_past_its_edges_as_in_studio() {
		let state = FixtureState::new("dof-near-tall");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let distances = [36.0, 30.0 / 1.1, 25.0, 30.0 / 1.3, 30.0 / 1.4, 20.0, 30.0 / 1.6, 30.0 / 1.7, 30.0 / 1.8, 30.0 / 1.9, 15.0, 12.0];
		let picture = plates_in_rows(&renderer, &distances, 240, 0.75, false);
		let studio: [(usize, [[u8; 8]; 4]); 3] = [
			(5, [[168, 161, 99, 90, 87, 89, 95, 174], [171, 164, 112, 106, 108, 115, 127, 147], [179, 169, 25, 18, 17, 17, 17, 17], [172, 159, 22, 18, 17, 17, 17, 17]]),
			(6, [[156, 143, 122, 111, 106, 108, 115, 166], [165, 154, 133, 126, 122, 124, 132, 146], [174, 159, 29, 18, 17, 17, 17, 17], [164, 142, 25, 18, 18, 17, 17, 17]]),
			(9, [[153, 140, 128, 121, 122, 130, 141, 155], [162, 149, 135, 124, 119, 121, 130, 143], [174, 158, 118, 41, 20, 17, 17, 17], [159, 132, 32, 18, 17, 17, 18, 17]]),
		];
		for (place, edges) in studio {
			let [x, y] = [80 + 160 * (place % 4), 120 + 240 * (place / 4)];
			let pixels = |edge: usize, out: usize| [[x - 69 - out, y], [x + 68 + out, y], [x, y - 89 - out], [x, y + 88 + out]][edge];
			for (edge, levels) in edges.into_iter().enumerate() {
				let drawn: [f32; 8] = std::array::from_fn(|step| {
					let [column, row] = pixels(edge, 3 * step);
					picture[row * 644 + column]
				});
				let name = ["left", "right", "upper", "lower"][edge];
				assert!(drawn.iter().zip(levels).all(|(drawn, level)| (drawn - f32::from(level)).abs() <= 6.0), "plate {place}, {name} edge: {drawn:?}, Studio {levels:?}");
			}
		}
	}

	/// The near layer's texels are a whole number and span the view: on the level of 4, 721, 722 and 723 rows have 180, 180 and 181 of them and 647
	/// columns 162; on the level of 2, 1037 columns have 519.
	#[test]
	fn the_near_layer_has_the_nearest_whole_number_of_texels() {
		let rows = [404, 720, 721, 722, 723, 724, 1189, 1620].map(|pixels| super::near_size(pixels, 4));
		assert_eq!(rows, [101, 180, 180, 180, 181, 181, 297, 405]);
		assert_eq!(super::near_size(647, 4), 162);
		assert_eq!([1, 2, 404].map(|pixels| super::near_size(pixels, 1)), [1, 2, 404]);
		assert_eq!([super::near_size(1, 4), super::near_size(404, 2), super::near_size(1037, 2)], [1, 202, 519]);
	}

	/// Light plates of 100 x 90 pixels in views of four shapes, 647 x 722 no multiple of 4 either way: the levels two pixels apart from the third pixel
	/// within the upper and lower edge, and three apart from the third within the left and right, as recorded (parity-opus-1223/post/
	/// 20261225T1430Z-near-odd and 20261225T1530Z-near-wide, NearIntensity 0.75, Roblox Studio 0.751). With texels of exactly 4 pixels they are up to 89
	/// levels off in the first view, with one distance up and down for every shape up to 57 in the narrow one and 38 in the wide one.
	#[test]
	fn the_near_layer_reads_a_view_of_any_shape_as_in_studio() {
		let state = FixtureState::new("dof-near-shapes");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		type Plate = ([usize; 2], [[u8; 6]; 4]);
		let odd: &[Plate] = &[
			([256, 273], [[233, 226, 127, 48, 9, 2], [225, 212, 158, 70, 21, 3], [224, 212, 192, 155, 50, 7], [227, 217, 201, 149, 40, 5]]),
			([259, 432], [[235, 229, 208, 136, 52, 12], [227, 216, 146, 70, 16, 4], [221, 207, 184, 121, 25, 3], [230, 221, 207, 181, 72, 11]]),
			([258, 592], [[234, 227, 197, 117, 41, 7], [227, 216, 104, 38, 6, 2], [224, 212, 193, 167, 103, 21], [227, 217, 201, 177, 93, 18]]),
			([467, 593], [[236, 230, 219, 158, 66, 18], [229, 219, 187, 108, 35, 8], [223, 210, 190, 158, 112, 30], [229, 219, 205, 170, 60, 8]]),
		];
		let wide: &[Plate] = &[
			([578, 271], [[236, 230, 212, 143, 56, 14], [230, 219, 192, 115, 38, 9], [222, 210, 190, 163, 89, 16], [228, 219, 205, 183, 114, 25]]),
			([581, 430], [[233, 226, 185, 97, 32, 5], [225, 213, 124, 52, 11, 3], [221, 207, 187, 155, 61, 10], [227, 217, 201, 177, 125, 30]]),
			([49, 593], [[233, 227, 185, 106, 37, 6], [219, 203, 113, 37, 9, 2], [221, 207, 187, 155, 58, 9], [231, 224, 212, 193, 157, 50]]),
			([1111, 591], [[236, 230, 214, 147, 59, 14], [230, 219, 191, 113, 37, 9], [226, 216, 200, 176, 131, 35], [227, 217, 202, 177, 79, 14]]),
		];
		let narrow: &[Plate] = &[
			([51, 508], [[234, 226, 103, 35, 4, 2], [227, 216, 177, 92, 28, 5], [221, 207, 185, 113, 24, 2], [229, 220, 205, 183, 89, 16]]),
			([465, 507], [[235, 228, 201, 124, 45, 9], [225, 212, 89, 30, 4, 2], [223, 211, 191, 161, 66, 10], [227, 217, 201, 177, 123, 30]]),
			([50, 785], [[235, 230, 175, 95, 26, 6], [224, 210, 145, 57, 16, 2], [222, 210, 190, 163, 88, 16], [229, 220, 205, 184, 117, 26]]),
		];
		for ([width, height], plates) in [([647usize, 722usize], odd), ([1280, 720], wide), ([644, 1189], narrow)] {
			let [across, down] = [width, height].map(|side| side as f32 / 2.0);
			let stud = 10f32.to_radians().tan() / 202.0;
			let mut model = ModelBuilder::new("Shapes");
			// (the camera looks along +Z: its right is -X)
			let mut board = |name: String, [x, y]: [f32; 2], [w, h]: [f32; 2], z: f32, grey: u8| {
				let place = Vec3::new((across - x) * stud * z, (down - y) * stud * z, z + 0.025);
				model.part(&PartSpec { name, cframe: Affine3A::from_translation(place), size: Vec3::new(w * stud * z, h * stud * z, 0.05), color: [grey; 3], material: 288, cast_shadow: false, ..Default::default() });
			};
			board("Wall".into(), [across, down], [width as f32 + 60.0, height as f32 + 60.0], 40.0, 25);
			for (index, (plate, _)) in plates.iter().enumerate() {
				let [x, y] = [plate[0] as f32 + 50.0, plate[1] as f32 + 45.0];
				let z = 30.0 / 1.9 / (1.0 + ((x - across) * stud).powi(2) + ((y - down) * stud).powi(2)).sqrt();
				board(format!("Plate {index}"), [x, y], [100.0, 90.0], z, 153);
			}
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity: 0.0, focus_distance: 40.0, in_focus_radius: 10.0, near_intensity: 0.75 }];
			let camera = CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 10.0], fov: 2.0 * (stud * down).atan().to_degrees() };
			let request = ViewRequest { width: width as u32, height: height as u32, bloom: false, camera, ..Default::default() };
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			let rgba = views.pop().unwrap().finish(&mut stats).unwrap().rgba;
			for &([x, y], edges) in plates {
				let (column, row) = (x + 50, y + 45);
				for (edge, levels) in edges.into_iter().enumerate() {
					let drawn: [u8; 6] = std::array::from_fn(|step| {
						let [at, line] = [[column, y + 2 - 2 * step], [column, y + 87 + 2 * step], [x + 2 - 3 * step, row], [x + 97 + 3 * step, row]][edge];
						rgba[(line * width + at) * 4 + 1]
					});
					let name = ["upper", "lower", "left", "right"][edge];
					assert!(drawn.iter().zip(levels).all(|(drawn, level)| drawn.abs_diff(level) <= 9), "{width} x {height}, plate at {x}, {y}, {name} edge: {drawn:?}, Studio {levels:?}");
				}
			}
		}
	}

	/// Where the near blur spreads wide it does so before the level's own blur: the levels just within the side edges of the plates 0.7, 0.9 and
	/// 1 near, and in the middle of the gap between the last two, with a strip along the bottom border that is wholly near, as recorded
	/// (parity-opus-1223/post/20261225T0500Z-near-iso, view low1-n0_75, Roblox Studio 0.751). Spread after that blur the gap is 16 to 18 levels too dark.
	#[test]
	fn a_wide_near_blur_keeps_a_plate_s_edge_as_light_as_in_studio() {
		let state = FixtureState::new("dof-near-wide");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let picture = plates_in_rows(&renderer, &NEAR_PLATES, 202, 0.75, true);
		let studio: [(usize, f32); 13] = [(328, 158.0), (330, 170.0), (470, 158.0), (472, 142.0), (478, 45.0), (479, 42.0), (480, 43.0), (481, 51.0), (486, 141.0), (488, 157.0), (490, 169.0), (630, 158.0), (632, 142.0)];
		let drawn = studio.map(|(x, _)| picture[300 * 644 + x]);
		assert!(drawn.iter().zip(studio).all(|(drawn, (_, level))| (drawn - level).abs() <= 3.0), "{drawn:?}, Studio {studio:?}");
	}

	/// Just inside a near plate's edge the blur on the picture's own pixels takes in a little of the wall in focus beside it: the first pixel within
	/// the right edge of the plates 0.7, 0.9 and 1 near, and within the lower edge of those 0.5 to 1 near, as recorded ([`near_plates`]). Taps that count
	/// by the square of how near they are leave the nearest ones 3 to 4 levels too bright.
	#[test]
	fn a_near_plate_s_first_pixels_are_as_dark_as_in_studio() {
		let state = FixtureState::new("dof-near-rim");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let places: [[usize; 2]; 7] = [[311, 330], [471, 330], [631, 330], [80, 394], [240, 394], [400, 394], [560, 394]];
		let studio: [(f32, [u8; 7]); 3] = [(0.07, [184, 181, 179, 185, 184, 181, 179]), (0.12, [183, 179, 179, 185, 183, 180, 179]), (0.2, [182, 181, 180, 185, 183, 181, 181])];
		for (near_intensity, levels) in studio {
			let picture = near_plates(&renderer, near_intensity);
			let drawn = places.map(|[x, y]| picture[y * 644 + x]);
			assert!(drawn.iter().zip(levels).all(|(drawn, level)| (drawn - f32::from(level)).abs() <= 2.0), "NearIntensity {near_intensity}: {drawn:?}, Studio {levels:?}");
		}
	}


	/// The light (before the tone curve, resolve.wgsl) that shows as `level` of 255.
	fn light(level: f32) -> f32 {
		let shown = |x: f32| (x * x * (2.86323 - 0.12587 * x) / (x * (1.98625 * x + 2.2946) + 1.0)).sqrt() * 255.0;
		(0..16).fold([0.0f32, 2.0], |[low, high], _| if shown((low + high) * 0.5) < level { [(low + high) * 0.5, high] } else { [low, (low + high) * 0.5] })[0]
	}

	/// A Neon board in focus 9 studs off, turned by 0.05 radians, before a wall 1000 studs off: a pixel its edge crosses takes the far blur of the
	/// wall, however much of it the board covers (field_depth.wgsl). Of the board's light over the wall's, pixels 0.4 to 0.9 covered keep 0.065 where
	/// the board is the brighter and 0.075 where the wall is, as Studio draws them (simulator recordings, Roblox Studio 0.751: a window of
	/// 1608 x 1238, drawn 1438 x 1107 and enlarged; in the window the same pixels hold 0.42 and 0.37, their neighbours' light mixed in).
	/// Both were read from the recording fxprobe/20261224T1220Z-tall, its views tall-bright and tall-dim, sharp and f1, of engine version
	/// 0.751.0.7511587. Fails this after an update of Roblox, record those views again first.
	#[test]
	fn a_pixel_an_outline_crosses_blurs_as_what_lies_behind_it() {
		let state = FixtureState::new("dof-outline");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		// (enough columns for the edge to cross a few rows, and half of them an odd number as in the recorded view: the blur goes by the height and by pairs of columns)
		let (width, height) = (402usize, 1107usize);
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 10.0], fov: 20.0 }, bloom: false, ..Default::default() };
		for (wall, board, studio) in [(51, 115, 0.065), (115, 51, 0.075)] {
			let mut model = ModelBuilder::new("Outline");
			model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 1000.025)), size: Vec3::new(500.0, 400.0, 0.05), color: [wall; 3], material: 288, ..Default::default() });
			let aslant = Affine3A::from_translation(Vec3::new(0.0, -1.19213, 9.025)) * Affine3A::from_rotation_z(0.05);
			model.part(&PartSpec { name: "Board".into(), cframe: aslant, size: Vec3::new(3.5892, 0.35892, 0.05), color: [board; 3], material: 288, ..Default::default() });
			let document = model.into_document();
			let draw = |effects: Vec<PostEffect>| -> Vec<f32> {
				let mut scene = crate::scene::extract::extract(&document);
				scene.environment.effects = effects;
				let sky = renderer.prepare_environment(&scene);
				let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
				views.pop().unwrap().finish(&mut stats).unwrap().rgba.as_chunks::<4>().0.iter().map(|pixel| light(f32::from(pixel[1]))).collect()
			};
			let sharp = draw(Vec::new());
			let field = draw(vec![PostEffect::DepthOfField { far_intensity: 1.0, focus_distance: 5.0, in_focus_radius: 5.0, near_intensity: 0.0 }]);
			// (rows of the wall well above the board's upper edge and of the board well below it)
			let [far, near] = [820, 950].map(|row| sharp[row * width + width / 2]);
			let share = |picture: &[f32], pixel: usize| (picture[pixel] - far) / (near - far);
			for row in [820, 950] {
				let [before, after] = [&sharp, &field].map(|picture| share(picture, row * width + width / 2));
				assert!((after - before).abs() < 0.03, "row {row}, away from the edge: {before} without the field, {after} with it");
			}
			let kept: Vec<f32> = (850 * width..930 * width).filter(|pixel| (0.4..0.9).contains(&share(&sharp, *pixel))).map(|pixel| share(&field, pixel)).collect();
			assert!(kept.len() > 60, "{} pixels on the edge", kept.len());
			let mean = kept.iter().sum::<f32>() / kept.len() as f32;
			assert!((mean - studio).abs() < 0.02, "a wall of {wall}, a board of {board}: the edge's pixels keep {mean} of the board's light, Studio's {studio}");
		}
	}

	/// Studio's far blur of a wall 70 studs off (Roblox Studio 0.752, quality level 21, a view 1063 x 1189 turned by 0.05 radians, FocusDistance
	/// 12, InFocusRadius 2): a line 4 px wide on it, and a board in focus 12 studs off before it. The light per row, as shares of the line's
	/// light and of the board's, over the columns between 0.18 and 0.22 of the view's axis to the right.
	struct Aslant {
		width: usize,
		height: usize,
		/// (rows above the line's middle, rows above the board's upper edge) of each pixel of those columns, and its index
		pixels: Vec<([f32; 2], usize)>,
	}

	impl Aslant {
		const LINE: [f32; 2] = [0.36, 0.36314];
		const BOARD: [f32; 2] = [0.2, 0.27];

		fn new() -> Self {
			let (width, height) = (1063usize, 1189usize);
			let focal = height as f32 / 2.0 / 25f32.to_radians().tan();
			let (sin, cos) = 0.05f32.sin_cos();
			let mut pixels = Vec::new();
			for index in 0..width * height {
				let [x, y] = [(index % width) as f32 + 0.5 - width as f32 / 2.0, height as f32 / 2.0 - (index / width) as f32 - 0.5].map(|v| v / focal);
				let [across, up] = [x * cos + y * sin, y * cos - x * sin];
				if (0.18..0.22).contains(&across) {
					pixels.push(([(up - (Self::LINE[0] + Self::LINE[1]) * 0.5) * focal, (up - Self::BOARD[1]) * focal], index));
				}
			}
			Self { width, height, pixels }
		}

		/// The light (before the tone curve, resolve.wgsl) of the green channel with FarIntensity `far`, without the effect for None.
		fn draw(&self, renderer: &Renderer, far: Option<f32>) -> Vec<f32> {
			let mut model = ModelBuilder::new("Aslant");
			let mut flat = |name: &str, depth: f32, [low, high]: [f32; 2], grey: u8| {
				let turn = Affine3A::from_rotation_z(0.05) * Affine3A::from_translation(Vec3::new(0.0, (low + high) * 0.5 * depth, -depth - 0.005));
				model.part(&PartSpec { name: name.into(), cframe: turn, size: Vec3::new(4.0 * depth, (high - low) * depth, 0.01), color: [grey; 3], material: 288, ..Default::default() });
			};
			flat("Wall", 70.0, [-1.0, Self::LINE[0]], 20);
			flat("Line", 70.0, Self::LINE, 110);
			flat("Wall above", 70.0, [Self::LINE[1], 1.0], 20);
			flat("Board", 12.0, Self::BOARD, 110);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			scene.environment.effects = far.map(|far| PostEffect::DepthOfField { far_intensity: far, focus_distance: 12.0, in_focus_radius: 2.0, near_intensity: 0.0 }).into_iter().collect();
			let request = ViewRequest { width: self.width as u32, height: self.height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -10.0], fov: 50.0 }, bloom: false, ..Default::default() };
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			let rgba = views.pop().unwrap().finish(&mut stats).unwrap().rgba;
			let lights: Vec<f32> = (0..=255u8).map(|level| light(f32::from(level))).collect();
			rgba.as_chunks::<4>().0.iter().map(|pixel| lights[pixel[1] as usize]).collect()
		}

		/// The mean light by whole rows from `rows.start` above the line's middle (`from` 0) or the board's edge (1).
		fn rows(&self, light: &[f32], from: usize, rows: std::ops::Range<i32>, offset: f32) -> Vec<f32> {
			let mut sums = vec![[0.0f32; 2]; rows.len()];
			for (place, index) in &self.pixels {
				let row = (place[from] + offset).floor() as i32 - rows.start;
				if let Some(sum) = usize::try_from(row).ok().and_then(|row| sums.get_mut(row)) {
					*sum = [sum[0] + light[*index], sum[1] + 1.0];
				}
			}
			sums.iter().map(|[sum, count]| sum / count).collect()
		}
	}

	/// Far behind the field a line spreads over a disc whose radius grows with FarIntensity ([`super::DOF_FAR_REACH`]), not a bell: the
	/// thousandths of its light in each row from its middle out, as Studio shows them ([`Aslant`]).
	#[test]
	fn the_far_blur_spreads_light_over_a_disc_as_in_studio() {
		let state = FixtureState::new("dof-disc");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let view = Aslant::new();
		let line = |far: Option<f32>| {
			let rows = view.rows(&view.draw(&renderer, far), 0, -24..25, 0.5);
			let wall = (rows[..3].iter().sum::<f32>() + rows[46..].iter().sum::<f32>()) / 6.0;
			rows.iter().map(|row| row - wall).collect::<Vec<f32>>()
		};
		let whole: f32 = line(None).iter().sum();
		assert!(whole.is_finite() && whole > 0.1, "the line is drawn without the field: {whole} of light");
		let studio: [(f32, [f32; 21]); 4] = [
			(1.0, [50.0, 50.0, 50.0, 48.5, 47.0, 45.0, 42.5, 39.0, 35.0, 30.5, 25.0, 19.5, 14.5, 10.0, 6.0, 3.5, 2.0, 1.0, 0.0, 0.0, 0.0]),
			(0.5, [90.0, 88.0, 82.0, 73.0, 61.5, 49.5, 36.5, 25.5, 16.5, 9.5, 5.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
			(0.25, [118.0, 112.5, 99.5, 80.5, 59.5, 39.5, 23.5, 12.0, 5.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
			(0.1, [249.0, 223.5, 117.0, 29.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		];
		for (far, shares) in studio {
			let rows = line(Some(far));
			let drawn: Vec<f32> = (0..21).map(|row| (rows[24 - row] + rows[24 + row]) * 0.5 / whole * 1000.0).collect();
			// (f32::max passes over NaN)
			assert!(drawn.iter().all(|share| share.is_finite()), "FarIntensity {far}: {drawn:?}");
			let off = drawn.iter().zip(shares).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < if far < 0.2 { 12.0 } else { 4.0 }, "FarIntensity {far}: {off} thousandths off, drawn {drawn:.1?}");
		}
	}

	/// What is in focus gives little of its light to the blur behind it: the percent of the board's light in the rows past its edge, as
	/// Studio shows them ([`Aslant`]).
	#[test]
	fn what_is_in_focus_gives_the_far_blur_little_light() {
		let state = FixtureState::new("dof-in-focus");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let view = Aslant::new();
		for (far, studio) in [(1.0, [10.6, 7.7, 6.1, 5.2, 4.4, 4.0, 3.5, 3.1, 2.7, 2.1, 1.7, 1.2, 0.7, 0.4]), (0.25, [17.9, 12.7, 8.5, 5.1, 2.7, 1.2, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])] {
			let rows = view.rows(&view.draw(&renderer, Some(far)), 1, -12..40, 0.0);
			let (board, wall) = (rows[0], rows[46..].iter().sum::<f32>() / 6.0);
			assert!((board - wall).is_finite() && board - wall > 0.05, "FarIntensity {far}: the board's light {board}, the wall's {wall}");
			let drawn: Vec<f32> = rows[13..27].iter().map(|row| (row - wall) / (board - wall) * 100.0).collect();
			assert!(drawn.iter().all(|share| share.is_finite()), "FarIntensity {far}: {drawn:?}");
			let off = drawn.iter().zip(studio).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 3.5, "FarIntensity {far}: {off} percent off, drawn {drawn:.1?}");
		}
	}

	/// A board in focus before a wall far behind it stays as it is without the effect, to the bit, up to its edges ([`Aslant`]).
	#[test]
	fn what_is_in_focus_stays_the_same_before_a_far_blur() {
		let state = FixtureState::new("dof-sharp");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let view = Aslant::new();
		let sharp = view.draw(&renderer, None);
		let rows = (Aslant::BOARD[1] - Aslant::BOARD[0]) * view.height as f32 / 2.0 / 25f32.to_radians().tan();
		let board: Vec<usize> = view.pixels.iter().filter(|(place, _)| (1.0 - rows..-1.0).contains(&place[1])).map(|(_, index)| *index).collect();
		assert!(board.len() > 3000, "the board covers {} pixels", board.len());
		for far in [0.1, 0.25, 1.0] {
			let blurred = view.draw(&renderer, Some(far));
			let changed = board.iter().filter(|index| sharp[**index].to_bits() != blurred[**index].to_bits()).count();
			assert_eq!(changed, 0, "FarIntensity {far}: pixels of the board that changed, of {}", board.len());
			assert!(sharp.iter().zip(&blurred).any(|(sharp, blurred)| sharp != blurred), "FarIntensity {far}: nothing is blurred");
		}
	}

	/// Neon squares, `side` view pixels wide, before a wall 1000 studs off (`greys`: the wall's, theirs): the upper left pixel and the distance of each. The camera has 20
	/// degrees; `blur`: FocusDistance, InFocusRadius and FarIntensity. The green of every pixel.
	fn upright(renderer: &Renderer, [width, height]: [usize; 2], side: f32, squares: &[([f32; 2], f32)], greys: [u8; 2], blur: [f32; 3], exposure: f32) -> Vec<f32> {
		let pixel = 10f32.to_radians().tan() / (height as f32 / 2.0);
		let mut model = ModelBuilder::new("Upright");
		let mut flat = |name: &str, middle: Vec3, side: f32, grey: u8| {
			model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(middle - Vec3::Z * 0.025), size: Vec3::new(side, side, 0.05), color: [grey; 3], material: 288, ..Default::default() });
		};
		flat("Wall", Vec3::NEG_Z * 1000.0, 800.0, greys[0]);
		for ([x, y], distance) in squares {
			let [right, up] = [x + side * 0.5 - width as f32 * 0.5, height as f32 * 0.5 - y - side * 0.5].map(|away| away * pixel * distance);
			// (a hair smaller, so no pixel beside it is touched)
			flat("Square", Vec3::new(right, up, -distance), (side - 0.04) * pixel * distance, greys[1]);
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment.exposure_compensation = exposure;
		let [focus_distance, in_focus_radius, far_intensity] = blur;
		scene.environment.effects = vec![PostEffect::DepthOfField { far_intensity, focus_distance, in_focus_radius, near_intensity: 0.0 }];
		let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -10.0], fov: 20.0 }, bloom: false, ..Default::default() };
		let sky = renderer.prepare_environment(&scene);
		let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
		views.pop().unwrap().finish(&mut stats).unwrap().rgba.as_chunks::<4>().0.iter().map(|pixel| f32::from(pixel[1])).collect()
	}

	/// The far blur's disc is a texel and four rings of points, not an even one: the thousandths of a small light's own in rings two pixels wide from its
	/// middle out, as Studio shows them (simulator recordings, Roblox Studio 0.751: four dots of 4 pixels 990 studs off in a view drawn 2157 x 1660).
	#[test]
	fn the_far_blurs_disc_is_four_rings_of_points_as_in_studio() {
		let state = FixtureState::new("dof-rings");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let studio: [(f32, &[f32]); 2] = [
			(1.0, &[7.7, 21.9, 33.5, 43.9, 55.8, 69.1, 82.2, 94.9, 109.4, 125.4, 130.9, 112.5, 73.1, 32.2, 7.5]),
			(0.5, &[27.5, 81.4, 133.0, 179.3, 204.3, 186.8, 128.2, 59.5]),
		];
		// (the disc's reach goes by the view's height)
		let [width, height] = [160usize, 1660];
		let dots = [[78.0, 686.0], [79.0, 782.0], [78.0, 879.0], [79.0, 975.0]];
		for (far, shares) in studio {
			let picture = upright(&renderer, [width, height], 4.0, &dots.map(|place| (place, 990.0)), [0, 255], [5.0, 5.0, far], 2.0);
			let wall = light(picture[0]);
			let mut drawn = vec![0.0; shares.len()];
			for [x, y] in dots {
				let mut rings = vec![[0.0f32; 2]; shares.len()];
				for (index, level) in picture.iter().enumerate() {
					let away = ((index % width) as f32 - x - 1.5).hypot((index / width) as f32 - y - 1.5);
					if let Some(ring) = rings.get_mut((away / 2.0) as usize) {
						*ring = [ring[0] + light(*level) - wall, ring[1] + 1.0];
					}
				}
				let rings: Vec<f32> = rings.iter().enumerate().map(|(ring, [sum, count])| sum / count * (2 * ring + 1) as f32).collect();
				let whole: f32 = rings.iter().sum();
				assert!(whole.is_finite() && whole > 0.1, "FarIntensity {far}: a dot shows {whole} of light");
				drawn.iter_mut().zip(rings).for_each(|(drawn, ring)| *drawn += ring / whole * 250.0);
			}
			let off = drawn.iter().zip(shares).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 5.0, "FarIntensity {far}: {off} thousandths off, drawn {drawn:.1?}");
		}
	}

	/// The far blur is as wide 5000 studs off as 650, and by the same rule narrower 110 studs off: the levels across the left edge of a light board 200 pixels
	/// wide before a dark one at the same distance, in steps of 4 pixels from 28 before the edge to 24 behind it, as Studio shows them (simulator recordings,
	/// Roblox Studio 0.751, in a view drawn 2157 x 1660). The same with the sharp band ending 250 studs off, where a blur without a last distance would be 80
	/// levels off. There much of the sharp picture still shows, and the recorded edge ran 3 degrees aslant, so the two steps beside it are left out (NaN).
	/// A step is the mean of the light its pixels show (sRGB), and the recorded place had its fog moved behind everything.
	#[test]
	fn the_far_blur_grows_with_distance_up_to_500_studs_as_in_studio() {
		let state = FixtureState::new("dof-last");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let skip = f32::NAN;
		let (near_band, far_band) = ([10.0, 5.0], [200.0, 50.0]);
		let studio: [([f32; 2], f32, f32, [f32; 13]); 8] = [
			(near_band, 1.0, 110.0, [42.0, 42.9, 52.7, 78.6, 110.3, 138.3, 160.6, 177.9, 190.6, 199.9, 206.6, 210.3, 211.6]),
			(near_band, 1.0, 650.0, [43.4, 53.5, 75.8, 101.7, 125.5, 145.7, 162.5, 176.2, 187.3, 195.5, 202.1, 207.0, 210.1]),
			(near_band, 1.0, 5000.0, [43.6, 53.6, 75.9, 101.9, 125.6, 145.9, 162.6, 176.4, 187.4, 195.6, 202.2, 207.1, 210.3]),
			(near_band, 0.5, 110.0, [42.0, 42.0, 42.0, 42.9, 56.6, 99.9, 149.9, 183.4, 201.9, 209.7, 211.7, 212.0, 212.0]),
			(near_band, 0.5, 650.0, [42.0, 42.0, 42.1, 46.7, 71.5, 115.2, 154.2, 181.1, 198.0, 207.4, 210.9, 212.0, 212.0]),
			(near_band, 0.5, 5000.0, [42.0, 42.0, 42.1, 46.9, 71.6, 115.3, 154.3, 181.3, 198.2, 207.6, 211.1, 212.0, 212.0]),
			(far_band, 1.0, 5000.0, [42.0, 42.0, 42.0, 42.0, 44.4, 62.4, skip, skip, 208.3, 211.5, 212.0, 212.0, 212.0]),
			(far_band, 0.5, 5000.0, [42.0, 42.0, 42.0, 42.0, 42.3, 51.4, skip, skip, 210.1, 212.0, 212.0, 212.0, 212.0]),
		];
		// (the disc's reach goes by the view's height; the light board begins 60 pixels in from the left)
		let [width, height] = [320usize, 1660];
		let pixel = 10f32.to_radians().tan() / (height as f32 / 2.0);
		for ([focus_distance, in_focus_radius], far, distance, levels) in studio {
			let mut model = ModelBuilder::new("Boards");
			let mut board = |name: &str, side: f32, distance: f32, grey: u8| {
				let side = side * pixel * distance;
				model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::NEG_Z * (distance + 0.025)), size: Vec3::new(side, side, 0.05), color: [grey; 3], material: 272, ..Default::default() });
			};
			board("Dark", 1800.0, distance, 60);
			board("Light", 200.0, distance * 0.9999, 225);
			let mut scene = crate::scene::extract::extract(&model.into_document());
			let lighting = &mut scene.environment;
			(lighting.technology, lighting.ambient, lighting.outdoor_ambient, lighting.brightness) = (3, Vec3::ONE, Vec3::ONE, 0.0);
			(lighting.environment_diffuse_scale, lighting.environment_specular_scale) = (0.0, 0.0);
			(lighting.fog_start, lighting.fog_end) = (1_000_000.0, 10_000_000.0);
			lighting.effects = vec![PostEffect::DepthOfField { far_intensity: far, focus_distance, in_focus_radius, near_intensity: 0.0 }];
			let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -10.0], fov: 20.0 }, bloom: false, ..Default::default() };
			let sky = renderer.prepare_environment(&scene);
			let (mut views, mut stats) = renderer.submit_frame(&scene, std::slice::from_ref(&request), sky, None, Default::default(), None, None).unwrap();
			let picture = views.pop().unwrap().finish(&mut stats).unwrap().rgba;
			let light = |[x, y]: [usize; 2]| ((f32::from(picture[(y * width + x) * 4 + 1]) / 255.0 + 0.055) / 1.055).powf(2.4);
			let drawn: [f32; 13] = std::array::from_fn(|step| {
				let mean = (810..850).flat_map(|y| (0..4).map(move |x| [32 + step * 4 + x, y])).map(light).sum::<f32>() / 160.0;
				(mean.powf(1.0 / 2.4) * 1.055 - 0.055) * 255.0
			});
			let off = drawn.iter().zip(levels).filter(|(_, studio)| !studio.is_nan()).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 1.5, "FocusDistance {focus_distance}, FarIntensity {far}, {distance} studs off: {off} levels off, drawn {drawn:.1?}");
		}
	}

	/// A FarIntensity under [`super::DOF_FAR_FINE_BELOW`] blurs on the picture's own pixels: three pixels before and two into the left side of squares in
	/// focus and 0.1, 0.7 and 1.3 out of it (`s`), and the same three steps across their upper left corner, as recorded with our own automation tool (Roblox
	/// Studio 0.751, 644 x 404, quality level 21). 0.1 is what a DepthOfFieldEffect has where nothing sets it. The squares' Color3.new(0.45, 0.45, 0.45)
	/// is 114 of 255 there: the part shows 186, Neon's level for 114, where 115 gives 188 to 189.
	#[test]
	fn a_weak_far_blur_blurs_the_picture_s_own_pixels_as_in_studio() {
		let state = FixtureState::new("dof-weak-far");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let squares = [([42usize, 46usize], 8.7247), ([170, 174], 13.2835), ([42, 302], 23.1502), ([298, 302], 43.7304)];
		type Levels = ([u8; 5], [u8; 3]);
		let studio: [(f32, [Levels; 4]); 3] = [
			(0.06, [([23, 23, 52, 186, 186], [23, 26, 186]), ([23, 22, 54, 186, 186], [23, 26, 186]), ([23, 23, 57, 186, 186], [23, 31, 185]), ([23, 23, 58, 183, 186], [23, 27, 180])]),
			(0.1, [([23, 23, 59, 186, 186], [23, 32, 186]), ([23, 23, 64, 186, 186], [23, 32, 186]), ([23, 23, 72, 185, 186], [23, 39, 184]), ([23, 23, 76, 181, 186], [23, 34, 177])]),
			(0.2, [([23, 35, 52, 186, 186], [23, 36, 186]), ([23, 36, 72, 186, 186], [23, 41, 186]), ([23, 39, 93, 183, 186], [23, 53, 181]), ([23, 41, 101, 175, 186], [23, 52, 165])]),
		];
		for (far, levels) in studio {
			let picture = upright(&renderer, [644, 404], 45.0, &squares.map(|([x, y], distance)| ([x as f32, y as f32], distance)), [51, 114], [5.0, 5.0, far], 0.0);
			for (([x, y], distance), (row, corner)) in squares.into_iter().zip(levels) {
				let drawn_row: [f32; 5] = std::array::from_fn(|i| picture[(y + 22) * 644 + x - 3 + i]);
				let drawn_corner: [f32; 3] = std::array::from_fn(|i| picture[(y + i - 2) * 644 + x + i - 2]);
				let off = drawn_row.iter().zip(row).chain(drawn_corner.iter().zip(corner)).map(|(drawn, studio)| (drawn - f32::from(studio)).abs()).fold(0.0, f32::max);
				assert!(off <= 3.0, "FarIntensity {far}, {distance} studs off: {off} levels off, drawn {drawn_row:?} and {drawn_corner:?}, Studio {row:?} and {corner:?}");
			}
		}
	}

	/// The levels in the six pixels above, below, left and right of a square 20 pixels wide, from its edge out.
	fn round_a_square(renderer: &Renderer, distance: f32, far: f32) -> [[f32; 6]; 4] {
		let picture = upright(renderer, [100, 404], 20.0, &[([40.0, 192.0], distance)], [0, 255], [5.0, 5.0, far], 0.0);
		// (the mean of the middle eight pixels of a side)
		let side = |first: [i32; 2], along: [i32; 2], out: [i32; 2]| {
			std::array::from_fn(|step| (6..14).map(|i| [0, 1].map(|axis| (first[axis] + i * along[axis] + step as i32 * out[axis]) as usize)).map(|[x, y]| picture[y * 100 + x]).sum::<f32>() / 8.0)
		};
		[side([40, 191], [1, 0], [0, -1]), side([40, 212], [1, 0], [0, 1]), side([39, 192], [0, 1], [-1, 0]), side([60, 192], [0, 1], [1, 0])]
	}

	/// How much of a surface's light the points of a disc behind it take goes by how far out of focus it is: left and right of a square 79 studs off,
	/// before a wall 1000 studs off, as Studio shows it (the same recorder, a view of 644 x 404). A rule by the size there instead of by the past value
	/// is 4.6 levels off here.
	#[test]
	fn a_wide_disc_takes_the_light_of_what_is_nearly_as_far_out_of_focus() {
		let state = FixtureState::new("dof-count");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		let studio = [
			(1.0, [[233.5, 221.5, 204.4, 180.8, 150.4, 114.4], [237.9, 226.8, 208.4, 180.5, 146.3, 105.6]]),
			(0.5, [[238.9, 228.9, 210.9, 183.3, 142.5, 92.9], [239.0, 228.0, 208.9, 177.5, 135.9, 86.9]]),
		];
		for (far, levels) in studio {
			let [_, _, left, right] = round_a_square(&renderer, 79.085, far);
			let off = [left, right].as_flattened().iter().zip(levels.as_flattened()).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 2.5, "FarIntensity {far}: {off} levels off, drawn {left:.1?} {right:.1?}");
		}
	}

	/// With the sharp band's end near the camera what is far away lies at its own limit, where every point of the disc counts: the edge between two
	/// walls 990 and 1000 studs off is as wide at FarIntensity 1 as at 0.99, whose limit lies lower. It was 21 levels off where a point counted
	/// whole only from 0.005 over the limit.
	#[test]
	fn a_far_wall_takes_its_own_light_from_every_point_of_the_disc() {
		let state = FixtureState::new("dof-own-limit");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		for focus_distance in [0.05, 1.0] {
			let [whole, nearly] = [1.0, 0.99].map(|far| upright(&renderer, [100, 404], 60.0, &[([50.0, 172.0], 990.0)], [0, 255], [focus_distance, 0.0, far], 0.0));
			let off = whole.iter().zip(&nearly).map(|(whole, nearly)| (whole - nearly).abs()).fold(0.0, f32::max);
			assert!(off < 3.0, "FocusDistance {focus_distance}: {off} levels between FarIntensity 1 and 0.99");
		}
	}

	/// The half-size level reads its rows by .1 .4 .4 .1, which shows in what the wall 1000 studs off takes from a square 17 studs off: the levels above
	/// it as Studio shows them (simulator recordings, Roblox Studio 0.751, a view of 644 x 404).
	#[test]
	fn above_a_near_square_the_far_blur_falls_as_in_studio() {
		let state = FixtureState::new("dof-rows");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
		for (far, levels) in [(0.5, [242.9, 232.6, 212.8, 180.5, 138.0, 87.5]), (0.3, [244.0, 233.9, 212.8, 174.8, 122.8, 63.6])] {
			let [above, ..] = round_a_square(&renderer, 16.967, far);
			let off = above.iter().zip(levels).map(|(drawn, studio)| (drawn - studio).abs()).fold(0.0, f32::max);
			assert!(off < 5.0, "FarIntensity {far}: {off} levels off, drawn {above:.1?}");
		}
	}
