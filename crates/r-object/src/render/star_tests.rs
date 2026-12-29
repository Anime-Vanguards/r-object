	use super::*;
	use crate::render::fixture_state::FixtureState;

	/// Stars over a black skybox at midnight, seen straight up (notes/render.md "Stars"): drawn only
	/// with CelestialBodiesShown, about 0.6 · StarCount / 2π a steradian above the horizon, StarCount
	/// past 5,000 drawing 5,000's, none at noon. As many a steradian up and down as in Roblox (over a black skybox at StarCount 5,000
	/// from ten cameras: 310 steady ones and 163 that flicker above the horizon, 304 and none below; studio-automation
	/// ro-sky-1224/takeK).
	#[test]
	fn stars_are_drawn_at_night_with_the_celestial_bodies() {
		let state = FixtureState::new("star");
		let content = state.path().join("content");
		std::fs::create_dir_all(content.join("textures")).unwrap();
		crate::output::write_png(&content.join("textures").join("black.png"), 1, 1, &[0, 0, 0, 255], true).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(content), ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("a renderer");
		let mut model = crate::scene::build::ModelBuilder::new("Plate");
		model.part(&crate::scene::build::PartSpec { name: "Plate".into(), cframe: glam::Affine3A::from_translation(Vec3::new(0.0, -500.0, 0.0)), size: Vec3::new(1.0, 1.0, 1.0), ..Default::default() });
		let world = crate::scene::extract::extract(&model.into_document());
		let size = 256u32;
		let request = ViewRequest { width: size, height: size, camera: CameraSpec::LookAt { eye: [0.0, 10.0, 0.0], target: [0.0, 110.0, 0.01], fov: 90.0 }, background: Background::Sky, bloom: false, ..Default::default() };
		let seen = |request: &ViewRequest, clock_time: f32, shown: bool, star_count: i32| -> Vec<u8> {
			let mut scene = world.clone();
			scene.environment.clock_time = clock_time;
			scene.environment.sky = Some(crate::scene::environment::Sky {
				skybox: std::array::from_fn(|_| "rbxasset://textures/black.png".into()),
				celestial_bodies_shown: shown,
				sun_angular_size: 0.0,
				moon_angular_size: 0.0,
				star_count,
				..Default::default()
			});
			let (images, stats) = renderer.render(&scene, std::slice::from_ref(request)).unwrap();
			assert!(stats.missing.is_empty(), "{:?}", stats.missing);
			let rgba = &images[0].rgba;
			(0..rgba.len()).step_by(4).map(|index| rgba[index].max(rgba[index + 1]).max(rgba[index + 2])).collect()
		};
		let lit = |clock_time: f32, shown: bool, star_count: i32| seen(&request, clock_time, shown, star_count);
		let count = |pixels: &[u8]| pixels.iter().filter(|&&value| value > 2).count();
		let night = lit(0.0, true, 3000);
		// 0.6 · 3000 / 2π stars a steradian over the view's 2.09 sr, most of them 2-3 pixels, the
		// faintest under 3 of 255
		let shown = count(&night);
		assert!((600..2400).contains(&shown), "{shown} star pixels at midnight");
		assert_eq!(count(&lit(0.0, false, 3000)), 0, "no stars without the celestial bodies");
		assert_eq!(count(&lit(0.0, true, 0)), 0, "none at StarCount 0");
		assert_eq!(count(&lit(12.0, true, 3000)), 0, "none at noon");
		let most = lit(0.0, true, 5000);
		assert_eq!(lit(0.0, true, 10000), most, "StarCount past 5,000 draws 5,000's");
		assert!(count(&most) as f32 > 1.4 * shown as f32, "5,000 stars over 3,000: {} against {shown}", count(&most));
		// at dawn twilight's, fewer and dimmer: fewer pixels over 2 of 255
		let dawn = count(&lit(5.5, true, 3000));
		assert!(dawn > 0 && dawn < shown, "{dawn} star pixels at 5.5 against {shown}");
		// the stars themselves, groups of lit pixels in a view narrow enough to keep them apart
		let side = 512usize;
		for (up, recorded) in [(1.0f32, 310.0 + 163.0), (-1.0, 304.0)] {
			let camera = CameraSpec::LookAt { eye: [0.0, 600.0 * up, 0.0], target: [0.0, 700.0 * up, 0.01], fov: 40.0 };
			let pixels = seen(&ViewRequest { width: side as u32, height: side as u32, camera, ..request.clone() }, 0.0, true, 5000);
			let lit = |x: usize, y: usize| pixels[y * side + x] > 2;
			// (each group once: its first pixel, no other of it before it in its own row or the one above)
			let stars = (0..side * side).map(|index| (index % side, index / side)).filter(|&(x, y)| {
				let above = y > 0 && (x.saturating_sub(1)..=(x + 1).min(side - 1)).any(|x| lit(x, y - 1));
				lit(x, y) && !above && (x == 0 || !lit(x - 1, y))
			});
			let steradians = 4.0 * 20f32.to_radians().sin().powi(2).asin();
			let density = stars.count() as f32 / steradians;
			assert!((density / recorded - 1.0).abs() < 0.1, "{density} stars a steradian, Roblox {recorded}");
		}
		// a star covers the view's own samples: without anti-aliasing, at graphics quality levels up to 16, each is one whole pixel (every one
		// of the 73 to 109 stars in Roblox's recordings at levels 1 to 16, studio-automation quality/local-light-q1 to -q16; with four samples a
		// pixel a third of them spread over two or more), so the pixels are fewer and the brightest as bright
		let camera = CameraSpec::LookAt { eye: [0.0, 600.0, 0.0], target: [0.0, 700.0, 0.01], fov: 40.0 };
		let at = |level: u32| {
			let pixels = seen(&ViewRequest { width: side as u32, height: side as u32, camera: camera.clone(), quality: Some(level), ..request.clone() }, 0.0, true, 5000);
			let lit = |x: usize, y: usize| pixels[y * side + x] > 2;
			let beside = (0..side * (side - 1)).filter(|index| (index + 1) % side != 0 && lit(index % side, index / side) && (lit(index % side + 1, index / side) || lit(index % side, index / side + 1)));
			(beside.count(), count(&pixels), pixels.iter().copied().max().unwrap_or(0))
		};
		let ((whole, pixels, brightest), (spread, more, bright)) = (at(16), at(21));
		// (two stars side by side by chance: about 220 of them on 262,144 pixels)
		assert!(whole <= 2 && spread > 40, "{whole} pixels beside another at level 16, {spread} at 21");
		assert!(pixels < more && brightest >= bright, "{pixels} star pixels to {brightest} at level 16, {more} to {bright} at 21");
	}

	#[test]
	fn the_suns_height_says_which_stars_there_are() {
		use environment::{Stars, star_light, stars_at};
		// (over a black skybox with the sun at 43 heights: the last picture with each kind and the first with the next)
		let recorded = [
			(-0.22, Some(Stars::Night)),
			(-0.1999, Some(Stars::Twilight)),
			(0.0, Some(Stars::Twilight)),
			(0.09997, Some(Stars::Twilight)),
			(0.10003, Some(Stars::Day)),
			(0.26, Some(Stars::Day)),
			(0.30006, None),
		];
		for (sun, stars) in recorded {
			assert_eq!(stars_at(sun), stars, "the sun at {sun}");
		}
		// (the scene board's scenes with stars of the night and of twilight: latitude, ClockTime)
		let [night, twilight] = [Stars::Night, Stars::Twilight];
		for (latitude, clock, stars) in [(41.733, 0.0, night), (41.733, 5.04, night), (41.733, 19.0, night), (-24.3, 19.44, night), (41.733, 5.5, twilight), (41.733, 6.0, twilight), (41.733, 18.5, twilight), (-55.9, 19.68, twilight)] {
			assert_eq!(star_light(clock, latitude, 1.0), Some((1.0, stars)), "{clock} o'clock, latitude {latitude}");
		}
		assert_eq!(star_light(12.0, 41.733, 1.0), None);
		// (their light against EnvironmentDiffuseScale 1's, the square of an opacity in √light: 0.875, 0.917, 0.942 and 0.985 recorded)
		for (diffuse, recorded) in [(0.0, 0.875), (0.25, 0.917), (0.5, 0.942), (0.75, 0.985)] {
			let light = star_light(0.0, 41.733, diffuse).unwrap().0.powi(2);
			assert!((light - recorded).abs() < 0.016, "{light} at {diffuse}, recorded {recorded}");
		}
	}
