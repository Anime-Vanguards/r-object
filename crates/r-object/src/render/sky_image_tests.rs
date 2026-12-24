//! Skybox images that are not square, against a Roblox 0.747 client's frames (fixtures/sky-images.luau; notes/render.md
//! "Sky"): a 2 x 7 image stretched over its faces.

use super::fixture_state::FixtureState;
use super::*;

struct SkyTest {
	renderer: Renderer,
	_state: FixtureState,
	content: std::path::PathBuf,
}

impl SkyTest {
	fn new() -> Self {
		let state = FixtureState::new("sky-image");
		let content = state.path().join("content");
		std::fs::create_dir_all(content.join("textures")).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(content.clone()), ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), _state: state, content }
	}

	/// An RGB image of `width` x `height` as a content file, its rbxasset:// address.
	fn image(&self, name: &str, width: u32, height: u32, rgb: &[[u8; 3]]) -> String {
		let rgba: Vec<u8> = rgb.iter().flat_map(|texel| [texel[0], texel[1], texel[2], 255]).collect();
		crate::output::write_png(&self.content.join("textures").join(format!("{name}.png")), width, height, &rgba, true).unwrap();
		format!("rbxasset://textures/{name}.png")
	}

	/// A solid `width` x `height` PNG of `value` grey at `relative` within the content folder (any name: the image is read
	/// by its bytes, so a .tex name serves), its rbxasset:// address.
	fn solid_at(&self, relative: &str, width: u32, height: u32, value: u8) -> String {
		let path = self.content.join(relative);
		std::fs::create_dir_all(path.parent().expect("a folder")).unwrap();
		let rgba: Vec<u8> = (0..width * height).flat_map(|_| [value, value, value, 255]).collect();
		crate::output::write_png(&path, width, height, &rgba, true).unwrap();
		format!("rbxasset://{relative}")
	}

	/// The scene's sky seen from the origin, as √(radiance / SKY_RADIANCE) · 255 (a skybox texel's own value; no
	/// tone curve or bloom), the RGB of each pixel.
	fn shown(&self, scene: &Scene, target: [f32; 3], fov: f32, size: u32) -> Vec<[u8; 3]> {
		self.shown_with_samples(scene, target, fov, size, 4)
	}

	fn shown_with_samples(&self, scene: &Scene, target: [f32; 3], fov: f32, size: u32, msaa: u32) -> Vec<[u8; 3]> {
		let view = ViewRequest { width: size, height: size, msaa, camera: CameraSpec::LookAt { eye: [0.0; 3], target, fov }, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() };
		let (images, stats) = self.renderer.render(scene, std::slice::from_ref(&view)).unwrap();
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		images[0].rgba.chunks_exact(4).map(|px| [px[0], px[1], px[2]]).collect()
	}
}

fn night(skybox: String, star_count: i32, clock_time: f32) -> Scene {
	let mut scene = Scene::default();
	scene.environment.clock_time = clock_time;
	scene.environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| skybox.clone()), celestial_bodies_shown: star_count > 0, sun_angular_size: 0.0, moon_angular_size: 0.0, star_count, ..Default::default() });
	scene
}

/// Both discs shrink in the scene board's sun-size and moon-size views. On a black sky, give
/// each a striped red channel and a green channel equal to the stripes' mean. In the wide view
/// each pixel covers over four texels, in the narrow one less than one.
#[test]
fn the_sun_and_moon_filter_their_images_at_the_projected_size() {
	let sky = SkyTest::new();
	let black = sky.solid_at("textures/black.png", 8, 8, 0);
	let texels: Vec<_> = (0..128 * 128).map(|i| [if i % 2 == 0 { 0 } else { 200 }, 100, 0]).collect();
	let stripes = sky.image("stripes", 128, 128, &texels);
	for moon in [false, true] {
		let mut scene = night(black.clone(), 0, if moon { 0.0 } else { 12.0 });
		// At this latitude both bodies face -Z. Show one at a time.
		scene.environment.geographic_latitude = -66.5;
		let bodies = scene.environment.sky.as_mut().expect("a sky");
		bodies.celestial_bodies_shown = true;
		if moon {
			bodies.moon_texture = stripes.clone();
			bodies.moon_angular_size = 20.0;
		} else {
			bodies.sun_texture = stripes.clone();
			bodies.sun_angular_size = 20.0;
		}
		let draw = |fov| sky.shown(&scene, [0.0, 0.0, -1.0], fov, 64);
		let wide = draw(40.0);
		let narrow = draw(5.0);
		let middle = 32 * 64 + 28..32 * 64 + 36;
		for &[red, green, _] in &wide[middle.clone()] {
			assert!(green > 0 && red.abs_diff(green) <= 1, "moon {moon}, wide: {red} vs {green}");
		}
		assert!(narrow[middle].iter().any(|&[red, green, _]| red.abs_diff(green) > 20), "moon {moon}: missing stripes up close");
	}
}

/// A client stretches every skybox image over its face, whatever its size, and samples it bilinearly on its stored
/// values (fixtures/sky-images.luau "faces": a 2 x 7 image within 0.14 of 255 of that in its scene target), as it
/// does a square one: the front image's middle column the mean of its two columns' values, not of their light.
#[test]
fn a_skybox_image_that_is_not_square_is_stretched_over_its_face() {
	let sky = SkyTest::new();
	let texels: Vec<[u8; 3]> = (0..14).map(|index| {
		let (x, y) = (index % 2, index / 2);
		[if x == 0 { 0 } else { 255 }, (20 + 35 * y) as u8, 120]
	}).collect();
	let image = sky.image("tall", 2, 7, &texels);
	let size = 70u32;
	let pixels = sky.shown(&night(image, 0, 12.0), [0.0, 0.0, -1.0], 90.0, size);
	// looking along -Z through 90 degrees the front image fills the view: pixel (x, y) samples it at
	// ((x + 0.5) / size, (y + 0.5) / size)
	for (x, y) in [(5u32, 5u32), (35, 35), (20, 50), (60, 12), (34, 64)] {
		let (u, v) = ((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
		let column = (u * 2.0 - 0.5).clamp(0.0, 1.0);
		let row = (v * 7.0 - 0.5).clamp(0.0, 6.0);
		let expected = [column * 255.0, 20.0 + 35.0 * row];
		let shown = pixels[(y * size + x) as usize];
		assert!((shown[0] as f32 - expected[0]).abs() <= 2.0 && (shown[1] as f32 - expected[1]).abs() <= 2.0, "pixel ({x}, {y}): {shown:?}, expected {expected:?}");
	}
}

/// Looking along (1, 0, -1) through 20 degrees: the middle row crosses the seam between the Front and Left images, half a
/// texel of an 8 texel face (3.8 degrees) to either side; the red of each of its 64 pixels.
fn seam_row(sky: &SkyTest, scene: &Scene) -> Vec<u8> {
	let size = 64u32;
	let pixels = sky.shown(scene, [1.0, 0.0, -1.0], 20.0, size);
	(0..size).map(|x| pixels[(size / 2 * size + x) as usize][0]).collect()
}

fn between(row: &[u8]) -> usize {
	row.iter().filter(|&&value| value > 20 && value < 235).count()
}

/// The default sky's own images blend where two meet, as a cube's seamless filtering does, in whatever form they are
/// uploaded: here texels (PNG images under its six file names), the form they take on a GPU without BC compression, where
/// 16ecf936's blend first applied to BC blocks alone. The same images as a custom sky keep their edges, as Studio draws a
/// custom sky of six square images (lane-sky-seam-custom-square: a step at the seam in two takes).
#[test]
fn the_default_sky_blends_its_seams_in_either_form_and_a_custom_sky_does_not() {
	let sky = SkyTest::new();
	let defaults = crate::scene::environment::Sky::default().skybox;
	let value = |index: usize| match index {
		2 => 255,
		3 => 0,
		_ => 128,
	};
	let mut default_sky = night(String::new(), 0, 12.0);
	let mut custom_sky = night(String::new(), 0, 12.0);
	for (index, address) in defaults.iter().enumerate() {
		let relative = address.strip_prefix("rbxasset://").expect("an rbxasset address");
		default_sky.environment.sky.as_mut().expect("a sky").skybox[index] = sky.solid_at(relative, 8, 8, value(index));
		custom_sky.environment.sky.as_mut().expect("a sky").skybox[index] = sky.solid_at(&format!("textures/custom-{index}.png"), 8, 8, value(index));
	}
	assert_eq!(default_sky.environment.sky.as_ref().expect("a sky").skybox, defaults);
	let blended = seam_row(&sky, &default_sky);
	assert!(between(&blended) >= 4, "the default sky's images as texels blend across the seam: {blended:?}");
	let stepped = seam_row(&sky, &custom_sky);
	assert_eq!(between(&stepped), 0, "a custom sky of the same images keeps its edges: {stepped:?}");
}

fn minified_seam() -> (SkyTest, Scene) {
	let sky = SkyTest::new();
	let mut scene = night(String::new(), 0, 12.0);
	let defaults = crate::scene::environment::Sky::default().skybox;
	for (index, address) in defaults.iter().enumerate() {
		let relative = address.strip_prefix("rbxasset://").expect("an rbxasset address");
		scene.environment.sky.as_mut().expect("a sky").skybox[index] = sky.solid_at(relative, 256, 256, if index == 2 { 255 } else { 0 });
	}
	(sky, scene)
}

/// The same seam minified without MSAA. A pixel covers about six texels at the seam,
/// so the sampler mixes levels 2 and 3. The middle two pixels are three texels either side:
/// only level 3 reaches across, with weight (1/2 - 3/8) times the fractional part of log2(6).
#[test]
fn the_default_sky_blends_across_a_seam_at_each_mip_level() {
	let (sky, scene) = minified_seam();
	let fov = 2.0 * 0.75f32.atan().to_degrees();
	let pixels = sky.shown_with_samples(&scene, [1.0, 0.0, -1.0], fov, 64, 1);
	let red = |x: usize| pixels[32 * 64 + x][0];
	// About 19 of 255 from the other face, allowing for the perspective across a pixel.
	for share in [255 - red(31), red(32)] {
		assert!((14..=24).contains(&share), "the coarser level's share across the seam: {share}");
	}
	assert_eq!([red(30), red(33)], [255, 0]);
}

/// A coarse tap reaches the neighbour in both middle columns, but the four samples stop
/// 3/8 pixel from each centre. Move the seam 0.15 pixel to put just one sample across it.
#[test]
fn the_default_sky_extends_the_blend_only_where_a_sample_crosses() {
	let (sky, scene) = minified_seam();
	let middle = |offset: f32| {
		let shift = offset * 1.5 / 64.0;
		let pixels = sky.shown_with_samples(&scene, [1.0 + shift, 0.0, -1.0 + shift], 2.0 * 0.75f32.atan().to_degrees(), 64, 4);
		[255 - pixels[32 * 64 + 31][0], pixels[32 * 64 + 32][0]]
	};
	assert_eq!(middle(0.0), [0, 0]);
	// At 2.08 texels from the seam only level 3 reaches across, contributing about 36/255.
	let [left, right] = middle(0.15);
	assert!((31..=41).contains(&left) && right == 0, "shares across the seam: {left}, {right}");
}

/// A custom sky's faces are drawn apart, four samples a pixel: a pixel on their seam shows each face by the samples it
/// covers, averaged as √ radiance. Beside a black face the scene board's sky/fuzz-11 shows such pixels at 0.26, 0.50 and
/// 0.75 of the other face's value. The seam runs between the two middle columns; moved by 0.15, 0.4 and 0.7 pixel it leaves
/// one, two and three of the left pixel's samples on the dark face.
#[test]
fn a_custom_skys_seam_pixels_show_each_face_by_its_samples() {
	let sky = SkyTest::new();
	let mut scene = night(String::new(), 0, 12.0);
	for index in 0..6 {
		scene.environment.sky.as_mut().expect("a sky").skybox[index] = sky.solid_at(&format!("textures/custom-{index}.png"), 256, 256, if index == 2 { 255 } else { 0 });
	}
	let middle = |offset: f32, msaa: u32| {
		let shift = offset * 1.5 / 64.0;
		let pixels = sky.shown_with_samples(&scene, [1.0 + shift, 0.0, -1.0 + shift], 2.0 * 0.75f32.atan().to_degrees(), 64, msaa);
		[255 - pixels[32 * 64 + 31][0], pixels[32 * 64 + 32][0]]
	};
	assert_eq!(middle(0.0, 4), [0, 0]);
	for (offset, share) in [(0.15, 64u8), (0.4, 128), (0.7, 191)] {
		let [left, right] = middle(offset, 4);
		assert!(left.abs_diff(share) <= 1 && right == 0, "the seam moved by {offset} pixel: {left}, {right}, expected {share}, 0");
	}
	assert_eq!(middle(0.4, 1), [0, 0], "one sample a pixel leaves a step");
}

/// Roblox's default sky draws the same from its BC blocks and, as on a GPU without BC compression, from texels: within 3 of
/// 255 at every pixel of a view across a seam, 0.5 on average (what a GPU may decode BC1 apart from this CPU). The view
/// shrinks the images, so it reads their smaller levels, which both forms take from the file: with levels of its own making the
/// texels drew it 0.84 apart on average and 8 at worst. Compared where an install has the default sky.
#[test]
fn the_default_sky_draws_alike_from_blocks_and_texels() {
	let state = FixtureState::new("sky-forms");
	let assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	if assets().studio_file("textures/sky/sky512_up.tex").is_none() {
		assert!(std::env::var_os("R_OBJECT_REQUIRE_INSTALL").is_none_or(|value| value != "1"), "the default sky's two forms need an install, and none here has it");
		eprintln!("not compared: the default sky's two forms need an install, and this machine has none");
		return;
	}
	let blocks = Renderer::new(crate::render::test_gpu(), assets()).expect("a renderer");
	let texels = Renderer::new(crate::render::test_gpu(), assets()).expect("a renderer").without_sky_blocks();
	let mut scene = Scene::default();
	scene.environment.clock_time = 12.0;
	scene.environment.sky = Some(crate::scene::environment::Sky { celestial_bodies_shown: false, star_count: 0, ..Default::default() });
	let size = 96u32;
	let view = ViewRequest { width: size, height: size, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [1.0, 0.0, -1.0], fov: 20.0 }, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() };
	let draw = |renderer: &Renderer| renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba;
	let (a, b) = (draw(&blocks), draw(&texels));
	let differences: Vec<f32> = a.chunks_exact(4).zip(b.chunks_exact(4)).flat_map(|(a, b)| (0..3).map(move |channel| (a[channel] as f32 - b[channel] as f32).abs())).collect();
	let worst = differences.iter().copied().fold(0.0f32, f32::max);
	let mean = differences.iter().sum::<f32>() / differences.len() as f32;
	assert!(worst <= 3.0 && mean <= 0.5, "the default sky from blocks and from texels: worst {worst}, mean {mean}");
}

/// Studio draws a custom sky of six square 256 x 256 images with a step at its seams: Studio's own solid light and dark
/// grey images (textures/AvatarEditorImages), alternating, seen across the Front / Left seam through 6 degrees, which runs
/// down the middle column. Points 4 and 16 pixels either side of it on three rows, fixed from that place in the view.
/// Recording: automation/3d-light/lane-sky-seam-custom-square, two takes each alone in its session (2026-12-19-121430-552d21,
/// 2026-12-19-143951-21bfa7), alike at every point (studio-automation).
static CUSTOM_SQUARE_SEAM: super::recorded_scenes::Shot = super::recorded_scenes::Shot::installed("lane-sky-seam-custom-square", [0.0, 50.0, 0.0], [10.0, 50.0, -10.0], 6.0);

#[test]
fn recorded_a_custom_square_skys_seam_is_a_step() {
	let (light, dark) = ([223.0, 223.0, 223.0], [24.0, 26.0, 29.0]);
	CUSTOM_SQUARE_SEAM.shows(&[
		([1424, 500], light),
		([1436, 500], light),
		([1444, 500], dark),
		([1456, 500], dark),
		([1424, 810], light),
		([1436, 810], light),
		([1444, 810], dark),
		([1456, 810], dark),
		([1424, 1100], light),
		([1436, 1100], light),
		([1444, 1100], dark),
		([1456, 1100], dark),
	]);
}
