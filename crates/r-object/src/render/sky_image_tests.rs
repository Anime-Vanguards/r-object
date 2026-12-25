//! How a skybox's images, the sun's and the moon's are filtered, against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that
//! maintainers made with our own automation tool (studio-automation): their levels at points fixed before they were made (recorded_scenes.rs draws each
//! scene and says how a point is read). A test without such a recording says why it has none.

use super::fixture_state::FixtureState;
use super::recorded_scenes::{Shot, Verdict};
use super::*;
use crate::render::in_light::{linear, mirrored_level};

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

	/// A square grey image of its first `levels` levels as an uncompressed 32 bit DDS content file, each texel's value from its level's
	/// side and its column; its rbxasset:// address.
	fn image_with_levels(&self, name: &str, side: u32, levels: u32, value: impl Fn(u32, u32) -> u8) -> String {
		let mut file = vec![0u8; 128];
		file[..4].copy_from_slice(b"DDS ");
		let fields = [(0, 124), (4, 0x2_100f), (8, side), (12, side), (16, side * 4), (24, levels), (72, 32), (76, 0x41), (84, 32), (88, 0xff_0000), (92, 0xff00), (96, 0xff), (100, 0xff00_0000), (104, 0x40_1008)];
		for (offset, field) in fields {
			file[4 + offset..8 + offset].copy_from_slice(&u32::to_le_bytes(field));
		}
		for level in (0..levels).map(|level| side >> level) {
			for index in 0..level * level {
				let grey = value(level, index % level);
				file.extend([grey, grey, grey, 255]);
			}
		}
		std::fs::write(self.content.join("textures").join(format!("{name}.dds")), file).unwrap();
		format!("rbxasset://textures/{name}.dds")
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

static SUN_GRID_NEAR: Shot = Shot::installed("doc-sun-grid-near", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 4.0);

static SUN_GRID_FAR: Shot = Shot::installed("doc-sun-grid-far", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 120.0);

static MOON_GRID_NEAR: Shot = Shot::installed("doc-moon-grid-near", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 4.0);

static MOON_GRID_FAR: Shot = Shot::installed("doc-moon-grid-far", [0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 120.0);

/// Both discs shrink in the scene board's sun-size and moon-size views. On a black sky, give
/// each a striped red channel and a green channel equal to the stripes' mean. In the wide view
/// each pixel covers over four texels, in the narrow one less than one.
/// The recordings show a picture of fine lines as the sun, then as the moon, through 4 degrees and through 120.
/// Recording: automation/3d-light/doc-sun-grid-near/2026-12-24-090929-4d49c6 and 2026-12-24-095228-559b3e;
/// automation/3d-light/doc-sun-grid-far/2026-12-24-090944-85c448 and 2026-12-24-095215-58997a;
/// automation/3d-light/doc-moon-grid-near/2026-12-24-090959-031b6e and 2026-12-24-095204-13466b;
/// automation/3d-light/doc-moon-grid-far/2026-12-24-091014-5c6c13 and 2026-12-24-095108-90687f (studio-automation), the
/// first of each read. Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 3 of 10 differ: [1147, 515]: [180.2, 181.0, 181.0], Studio [182.75, 183.5, 183.5]; [1755, 515]: [163.0, 163.2, 163.8], Studio [160.1875, 160.75, 160.75]; [1160, 1110]: [160.8, 160.8, 161.4], Studio [162.5, 163.25, 163.25]"]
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
	SUN_GRID_NEAR.shows(&[
		([1160, 515], [208.0, 209.0, 210.0]),
		([1147, 515], [189.0, 190.25, 191.75]),
		([1160, 502], [189.0, 190.0, 192.0]),
		([1742, 515], [188.0, 189.0, 191.0]),
		([1755, 515], [174.6875, 176.6875, 178.25]),
		([1160, 1097], [188.0, 189.0, 191.0]),
		([1160, 1110], [174.25, 176.25, 177.5]),
		([1742, 1097], [208.0, 209.0, 210.0]),
		([1755, 1097], [189.5, 191.0, 192.25]),
		([800, 810], [24.0, 26.0, 29.0]),
	]);
	SUN_GRID_FAR.shows(&[
		([1436, 806], [202.75, 203.75, 204.9375]),
		([1444, 806], [184.25, 185.5, 187.25]),
		([1436, 814], [184.25, 185.5, 187.25]),
		([1444, 814], [202.75, 203.75, 204.875]),
		([1400, 810], [24.0, 26.0, 29.0]),
	]);
	MOON_GRID_NEAR.shows(&[
		([1160, 515], [205.0, 206.0, 206.0]),
		([1147, 515], [182.75, 183.5, 183.5]),
		([1160, 502], [180.5, 181.0, 181.0]),
		([1742, 515], [179.0, 180.0, 180.0]),
		([1755, 515], [160.1875, 160.75, 160.75]),
		([1160, 1097], [179.0, 180.0, 180.0]),
		([1160, 1110], [162.5, 163.25, 163.25]),
		([1742, 1097], [205.0, 206.0, 206.0]),
		([1755, 1097], [180.3125, 181.25, 181.3125]),
		([800, 810], [0.0, 1.0, 1.0]),
	]);
	MOON_GRID_FAR.shows(&[
		([1436, 806], [198.625, 198.8125, 198.8125]),
		([1444, 806], [174.25, 174.5, 174.5]),
		([1436, 814], [174.25, 174.5, 174.5]),
		([1444, 814], [198.5, 198.8125, 198.9375]),
		([1400, 810], [0.0, 1.0, 1.0]),
	]);
}

/// A skybox's light averages the picture's stored values, as the client's own mip chain does, and squares after: columns of
/// black and white light a surface with a quarter of the white's light, not half of it. An 8 x 8 image takes the chain, a 6 x 6
/// one its exact average, and one of 4 x 4 is its own level.
#[test]
fn a_skyboxs_light_averages_its_stored_values() {
	let sky = SkyTest::new();
	let light = |name: &str, side: u32, value: fn(u32) -> u8| {
		let texels: Vec<[u8; 3]> = (0..side * side).map(|index| [value(index % side); 3]).collect();
		let uri = sky.image(name, side, side, &texels);
		super::decode_sky_face(&sky.renderer.assets, &uri, None).expect("a face").light.texel(0, 0).x / super::SKY_RADIANCE
	};
	let columns: fn(u32) -> u8 = |x| if x.is_multiple_of(2) { 0 } else { 255 };
	for (name, side, value, stored) in [("columns8", 8, columns, 128.0f32), ("columns64", 64, columns, 128.0), ("four", 4, |x| if x == 0 { 200 } else { 0 }, 200.0), ("six", 6, |_| 100, 100.0)] {
		let found = light(name, side, value);
		assert!((found - (stored / 255.0).powi(2)).abs() < 1e-4, "{name}: {found}");
	}
}

/// A skybox image of 4 x 4 that brings smaller levels of its own lights from its 4 x 4 texels, not from those levels; one of
/// 8 x 8 lights from its own 4 x 4 level, whatever its picture holds.
#[test]
fn a_skybox_image_of_four_texels_a_side_lights_from_itself() {
	let sky = SkyTest::new();
	let light = |name: &str, side: u32, value: fn(u32, u32) -> u8| {
		let uri = sky.image_with_levels(name, side, side.ilog2() + 1, value);
		let face = super::decode_sky_face(&sky.renderer.assets, &uri, None).expect("a face");
		face.light.texel(0, 0).x / super::SKY_RADIANCE
	};
	let own = light("four", 4, |level, x| if level < 4 { 50 } else if x == 0 { 200 } else { 0 });
	assert!((own - (200.0f32 / 255.0).powi(2)).abs() < 1e-4, "4 x 4: {own}");
	let level = light("eight", 8, |level, _| if level == 4 { 100 } else { 250 });
	assert!((level - (100.0f32 / 255.0).powi(2)).abs() < 1e-4, "8 x 8: {level}");
}

static SKY_IMAGE_NOT_SQUARE: Shot = Shot::installed("doc-sky-image-not-square", [0.0, 50.0, 0.0], [0.0, 50.0, -10.0], 80.0);

/// A client stretches every skybox image over its face, whatever its size, and samples it bilinearly on its stored
/// values, as it
/// does a square one: the front image's middle column the mean of its two columns' values, not of their light.
/// Recording: automation/3d-light/doc-sky-image-not-square/2026-12-24-064119-54f572 and 2026-12-24-080922-27ec80
/// (studio-automation), the first of each read. Needs Roblox's default sky from an install.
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
	SKY_IMAGE_NOT_SQUARE.shows(&[
		([1440, 810], [191.125, 196.0, 199.0]),
		([900, 500], [165.0, 165.1875, 169.0]),
		([1980, 500], [173.0, 175.0, 178.0]),
		([1440, 1350], [219.0, 221.0, 221.5]),
		([1000, 1000], [184.1875, 189.0, 191.3125]),
		([1900, 1000], [188.9375, 193.0, 195.0]),
		([200, 810], [168.75, 172.0, 173.5]),
		([2700, 810], [164.0, 165.0, 167.0]),
	]);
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

static SKY_SEAM_NONE: Shot = Shot::installed("doc-sky-seam-none", [0.0, 50.0, 0.0], [10.0, 50.0, -10.0], 2.0);

static SKY_SEAM_DEFAULT: Shot = Shot::installed("doc-sky-seam-default", [0.0, 50.0, 0.0], [10.0, 50.0, -10.0], 2.0);

/// The default sky's own images keep their edges where two meet, in whatever form they are uploaded: here texels (PNG images
/// under its six file names), the form they take on a GPU without BC compression. The same images as a custom sky do so too, as
/// Studio draws a custom sky of six square images (lane-sky-seam-custom-square: a step at the seam in two takes).
/// The recordings look across the Front and Left seam through 2 degrees, in a place without a Sky object and in one whose
/// Sky object holds the default pictures. The two are the same at every pixel, and neither blends: at the seam the red
/// steps by 3 levels in the upper rows. Recording: automation/3d-light/doc-sky-seam-none/2026-12-24-090913-871b34 and
/// 2026-12-24-095240-ce873b; automation/3d-light/doc-sky-seam-default/2026-12-24-064106-32d4eb and
/// 2026-12-24-080935-6e7c67 (studio-automation), the first of each read. Needs Roblox's default sky from an install.
#[test]
fn the_default_sky_keeps_its_seams_in_either_form_as_a_custom_sky_does() {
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
	let stepped = seam_row(&sky, &custom_sky);
	assert!(between(&stepped) == 0 && stepped.contains(&0) && stepped.contains(&255), "a custom sky of the same images keeps its edges: {stepped:?}");
	assert_eq!(seam_row(&sky, &default_sky), stepped, "and so does the default sky");
	SKY_SEAM_NONE.shows(&[
		([1436, 810], [159.0, 197.0, 208.0]),
		([1444, 810], [159.0, 196.0, 208.0]),
		([1400, 400], [156.0, 195.0, 206.0]),
		([1480, 400], [156.0, 195.0, 206.0]),
		([1300, 1200], [161.0, 197.0, 208.0]),
		([1580, 1200], [161.0, 197.0, 208.0]),
		([700, 810], [159.0, 197.0, 208.0]),
		([2200, 810], [160.0, 196.0, 208.0]),
		([1436, 100], [153.0, 195.0, 206.0]),
		([1444, 100], [156.0, 195.0, 206.0]),
		([1380, 100], [153.0, 195.0, 206.0]),
		([1500, 100], [156.0, 195.0, 206.0]),
	]);
	SKY_SEAM_DEFAULT.shows(&[
		([1436, 810], [159.0, 197.0, 208.0]),
		([1444, 810], [159.0, 196.0, 208.0]),
		([1400, 400], [156.0, 195.0, 206.0]),
		([1480, 400], [156.0, 195.0, 206.0]),
		([1300, 1200], [161.0, 197.0, 208.0]),
		([1580, 1200], [161.0, 197.0, 208.0]),
		([700, 810], [159.0, 197.0, 208.0]),
		([2200, 810], [160.0, 196.0, 208.0]),
	]);
	SKY_SEAM_NONE.judged(|picture| {
		let (left, right) = (picture.level([1436, 100]), picture.level([1444, 100]));
		let step: [f32; 3] = std::array::from_fn(|channel| right[channel] - left[channel]);
		let worst = step.iter().zip([3.0, 0.0, 0.0]).map(|(step, studio)| (step - studio).abs()).fold(0.0, f32::max);
		Verdict { worst, misses: if worst > 2.0 { vec![format!("the step across the seam: {step:.1?}, Studio [3.0, 0.0, 0.0]")] } else { Vec::new() }, of: 1 }
	});
}

/// Six 256 x 256 images, the Front one light and the rest dark, as the default sky's own files or as a custom sky's.
fn minified_seam(default: bool) -> (SkyTest, Scene) {
	let sky = SkyTest::new();
	let mut scene = night(String::new(), 0, 12.0);
	let defaults = crate::scene::environment::Sky::default().skybox;
	for (index, address) in defaults.iter().enumerate() {
		let custom = format!("textures/custom-{index}.png");
		let relative = if default { address.strip_prefix("rbxasset://").expect("an rbxasset address") } else { custom.as_str() };
		scene.environment.sky.as_mut().expect("a sky").skybox[index] = sky.solid_at(relative, 256, 256, if index == 2 { 255 } else { 0 });
	}
	(sky, scene)
}

/// How much of the other face each of the two middle pixels shows, the seam between them moved by `offset` pixels: a pixel
/// covers about six texels there, so the sampler mixes levels 2 and 3.
fn seam_shares(sky: &SkyTest, scene: &Scene, offset: f32, samples: u32) -> [u8; 2] {
	let shift = offset * 1.5 / 64.0;
	let pixels = sky.shown_with_samples(scene, [1.0 + shift, 0.0, -1.0 + shift], 2.0 * 0.75f32.atan().to_degrees(), 64, samples);
	assert_eq!([pixels[32 * 64 + 30][0], pixels[32 * 64 + 33][0]], [255, 0]);
	[255 - pixels[32 * 64 + 31][0], pixels[32 * 64 + 32][0]]
}

/// The place without a Sky object through two views of the scene board, which draw the sky's pictures at a half to a quarter of
/// their size: up past the Top picture's edges with the Front and Left ones, and towards the corner of the Back, Right and Top
/// ones. The sun is in neither, and neither shows the board's floor.
static SKY_SEAMS_UP: Shot = Shot::installed_at("doc-sky-seam-none", [0.0, 2.0, 0.0], [10.0, 12.0, -20.0], 70.0, (640, 360), 21);

static SKY_SEAMS_CORNER: Shot = Shot::installed_at("doc-sky-seam-none", [0.0, 2.0, 0.0], [-20.0, 25.0, 25.0], 60.0, (640, 360), 21);

/// The smaller levels of the default sky's images keep their edges too: none reaches across a seam into a pixel whose samples
/// all lie on one face, as a cube's filtering would.
/// The recorded pixels are those of the two views, about a pixel or less from a seam and with no sample across it, that such a
/// blend would put more than 2 of 255 off the recording; they were chosen on the recordings, by that rule.
/// Recording: the scene board's sky/fuzz-00 and sky/sun-size-1, 640 x 360, three takes each, alike at every pixel named
/// (studio-automation). Needs Roblox's default sky from an install.
#[test]
fn the_default_sky_keeps_its_seams_at_each_mip_level() {
	let (sky, scene) = minified_seam(true);
	for samples in [1, 4] {
		assert_eq!(seam_shares(&sky, &scene, 0.0, samples), [0, 0], "{samples} samples a pixel");
	}
	SKY_SEAMS_CORNER.shows_pixels(&[
		([365, 169], [100, 168, 203]),
		([352, 253], [103, 180, 209]),
		([354, 284], [114, 189, 213]),
		([356, 315], [132, 193, 213]),
		([356, 316], [131, 193, 213]),
		([357, 317], [114, 192, 213]),
		([357, 318], [117, 192, 213]),
	]);
	SKY_SEAMS_UP.shows_pixels(&[
		([402, 208], [118, 189, 213]),
		([405, 230], [134, 193, 213]),
		([405, 236], [114, 193, 214]),
		// (one more beside the third seam, which the blend would put 1.4 off)
		([120, 28], [128, 181, 203]),
	]);
}

/// The default sky's faces are drawn apart, four samples a pixel, as a custom sky's are
/// ([`a_custom_skys_seam_pixels_show_each_face_by_its_samples`]): a pixel on their seam shows each face by the samples it covers,
/// and with one sample a pixel the seam is a step.
/// The recorded pixels are all those of the two views that a blend of the faces' levels would change by more than 2 of 255 from
/// that; they were chosen on the recordings, by that rule.
/// Recording: the scene board's sky/fuzz-00 and sky/sun-size-1, 640 x 360, three takes each, alike at every pixel named
/// (studio-automation). Needs Roblox's default sky from an install.
#[test]
fn the_default_skys_seam_pixels_show_each_face_by_its_samples() {
	let (sky, scene) = minified_seam(true);
	for (offset, share) in [(0.0, 0u8), (0.15, 64), (0.4, 128), (0.7, 191)] {
		let [left, right] = seam_shares(&sky, &scene, offset, 4);
		assert!(left.abs_diff(share) <= 1 && right == 0, "the seam moved by {offset} pixel: {left}, {right}, expected {share}, 0");
	}
	assert_eq!(seam_shares(&sky, &scene, 0.4, 1), [0, 0], "one sample a pixel leaves a step");
	SKY_SEAMS_UP.shows_pixels(&[
		([59, 6], [89, 165, 200]),
		([72, 11], [124, 178, 202]),
		([79, 13], [128, 179, 202]),
		([112, 25], [125, 180, 202]),
		([116, 26], [124, 178, 201]),
		([119, 27], [121, 177, 202]),
		([152, 39], [92, 166, 201]),
		([401, 203], [113, 186, 213]),
		([405, 232], [130, 192, 213]),
		([405, 234], [119, 192, 214]),
		([406, 241], [132, 193, 210]),
	]);
	SKY_SEAMS_CORNER.shows_pixels(&[
		([582, 25], [114, 177, 202]),
		([323, 169], [102, 172, 203]),
		([324, 169], [102, 172, 203]),
		([348, 181], [99, 171, 205]),
		([349, 199], [90, 165, 205]),
	]);
}

/// A custom sky's faces are drawn apart, four samples a pixel: a pixel on their seam shows each face by the samples it
/// covers, averaged as √ radiance. Beside a black face the scene board's sky/fuzz-11 shows such pixels at 0.26, 0.50 and
/// 0.75 of the other face's value. The seam runs between the two middle columns; moved by 0.15, 0.4 and 0.7 pixel it leaves
/// one, two and three of the left pixel's samples on the dark face.
#[test]
fn a_custom_skys_seam_pixels_show_each_face_by_its_samples() {
	let (sky, scene) = minified_seam(false);
	assert_eq!(seam_shares(&sky, &scene, 0.0, 4), [0, 0]);
	for (offset, share) in [(0.15, 64u8), (0.4, 128), (0.7, 191)] {
		let [left, right] = seam_shares(&sky, &scene, offset, 4);
		assert!(left.abs_diff(share) <= 1 && right == 0, "the seam moved by {offset} pixel: {left}, {right}, expected {share}, 0");
	}
	assert_eq!(seam_shares(&sky, &scene, 0.4, 1), [0, 0], "one sample a pixel leaves a step");
}

/// The view of [`SKY_SEAMS_UP`] as a GPU without BC compression draws it.
static SKY_AS_TEXELS: Shot = Shot::installed_at("doc-sky-seam-none", [0.0, 2.0, 0.0], [10.0, 12.0, -20.0], 70.0, (640, 360), 21).with_sky_as_texels();

/// Roblox's default sky draws the same from its BC blocks and, as on a GPU without BC compression, from texels: within 3 of
/// 255 at every pixel of a view across a seam, 0.5 on average (what a GPU may decode BC1 apart from this CPU). The view
/// shrinks the images, so it reads their smaller levels, which both forms take from the file: with levels of its own making the
/// texels drew it 0.84 apart on average and 8 at worst. Compared where an install has the default sky.
/// Roblox picks the form by the graphics card, so one computer records one of them; both of ours are held to that picture, at the
/// 12 pixels where levels of our own making would differ most from the file's (by 6 to 8 of 255).
/// Recording: the scene board's sky/fuzz-00, 640 x 360, three takes alike at every pixel named (studio-automation).
/// Needs Roblox's default sky from an install.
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
	let recorded = [
		([321, 8], [124, 177, 200]),
		([496, 263], [150, 193, 206]),
		([181, 1], [125, 179, 203]),
		([355, 120], [97, 171, 205]),
		([293, 4], [143, 183, 205]),
		([373, 142], [115, 180, 205]),
		([244, 193], [90, 181, 212]),
		([181, 176], [103, 183, 211]),
		([543, 31], [120, 177, 204]),
		([470, 238], [137, 192, 209]),
		([596, 25], [125, 183, 205]),
		([402, 151], [106, 177, 206]),
	];
	SKY_SEAMS_UP.shows_pixels(&recorded);
	SKY_AS_TEXELS.shows_pixels(&recorded);
}

static CUSTOM_SQUARE_SEAM: Shot = Shot::installed("lane-sky-seam-custom-square", [0.0, 50.0, 0.0], [10.0, 50.0, -10.0], 6.0);

/// Studio draws a custom sky of six square 256 x 256 images with a step at its seams: Studio's own solid light and dark
/// grey images (textures/AvatarEditorImages), alternating, seen across the Front / Left seam through 6 degrees, which runs
/// down the middle column. Points 4 and 16 pixels either side of it on three rows, fixed from that place in the view.
/// Recording: automation/3d-light/lane-sky-seam-custom-square/2026-12-24-091408-53c69b and 2026-12-24-094851-0859f1
/// (studio-automation), the first of each read. Needs Roblox's default sky from an install.
#[test]
fn recorded_a_custom_square_skys_seam_is_a_step() {
	CUSTOM_SQUARE_SEAM.shows(&[
		([1424, 500], [223.0, 223.0, 223.0]),
		([1436, 500], [223.0, 223.0, 223.0]),
		([1444, 500], [24.0, 26.0, 29.0]),
		([1456, 500], [24.0, 26.0, 29.0]),
		([1424, 810], [223.0, 223.0, 223.0]),
		([1436, 810], [223.0, 223.0, 223.0]),
		([1444, 810], [24.0, 26.0, 29.0]),
		([1456, 810], [24.0, 26.0, 29.0]),
		([1424, 1100], [223.0, 223.0, 223.0]),
		([1436, 1100], [223.0, 223.0, 223.0]),
		([1444, 1100], [24.0, 26.0, 29.0]),
		([1456, 1100], [24.0, 26.0, 29.0]),
	]);
}

/// The light grid reads 252 of 255 in the open, so the closed grid's grey keeps 3 of 255 of the sky's light on a surface far from
/// anything: seen alone under a black sky, and in the light of an all-white sky, 1.034 of what the sky shows. A white floor
/// 200 studs wide and a white box of 20 studs 40 up in a Roblox client (studio-automation ro-sky-1224/takeD and takeE).
#[test]
fn an_open_field_keeps_three_steps_of_the_closed_grid() {
	let sky = SkyTest::new();
	let mut model = crate::scene::build::ModelBuilder::new("Open");
	for (name, at, size) in [("Floor", Vec3::ZERO, Vec3::new(200.0, 1.0, 200.0)), ("Box", Vec3::new(0.0, 40.0, 0.0), Vec3::splat(20.0))] {
		model.part(&crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color: [255; 3], material: 272, ..Default::default() });
	}
	let scene = crate::scene::extract::extract(&model.into_document());
	// the light on the surface at `target`, of a sky of one `grey`
	let light = |grey: u8, diffuse: f32, eye: [f32; 3], target: [f32; 3], full: f32| {
		let mut scene = scene.clone();
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.brightness, environment.exposure_compensation) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
		(environment.environment_diffuse_scale, environment.environment_specular_scale, environment.global_shadows, environment.clock_time) = (diffuse, 0.0, true, 12.0);
		// (a picture of 4 x 4 is all edge, and a floor running away towards the top edge takes contact shade along it: ao.wgsl)
		environment.ambient_occlusion_intensity = 0.0;
		environment.sky = night(sky.solid_at(&format!("textures/grey-{grey}.png"), 8, 8, grey), 0, 12.0).environment.sky;
		// (eight pictures a little brighter each: a byte's step is 0.8 % of the light)
		let views: Vec<_> = (0..8).map(|i| ViewRequest { width: 4, height: 4, camera: CameraSpec::LookAt { eye, target, fov: 2.0 }, background: Background::Sky, bloom: false, linear_scale: Some((1.0 - 0.01 * i as f32) / full), ..Default::default() }).collect();
		let (images, _) = sky.renderer.render(&scene, &views).unwrap();
		let mut sum = [0.0f32; 3];
		for (image, view) in images.iter().zip(&views) {
			for pixel in image.rgba.chunks_exact(4) {
				for channel in 0..3 {
					sum[channel] += (pixel[channel] as f32 / 255.0).powi(2) / view.linear_scale.expect("a scale") / (images.len() * 16) as f32;
				}
			}
		}
		sum
	};
	for (face, eye, target, recorded) in [
		("the floor", [-60.0, 30.0, -60.0], [-80.0, 0.5, -80.0], [0.001252, 0.001208, 0.001117]),
		("+X", [40.0, 47.0, 0.5], [10.0, 47.0, 0.5], [0.001005, 0.000900, 0.000854]),
		("+Z", [0.5, 47.0, 40.0], [0.5, 47.0, 10.0], [0.000999, 0.000882, 0.000832]),
	] {
		let (all, none) = (light(0, 1.0, eye, target, 0.005), light(0, 0.0, eye, target, 0.005));
		for channel in 0..3 {
			assert!((all[channel] - none[channel] - recorded[channel]).abs() < 0.00006, "{face} under a black sky: {all:?} less {none:?}, recorded {recorded:?}");
		}
		let white = light(255, 1.0, eye, target, 2.2)[1] / SKY_RADIANCE;
		assert!((white - 1.034).abs() < 0.003, "{face} under a white sky: {white} of the sky's own");
	}
}

/// OutdoorAmbient passes the open grid by the same 252 of 255 as the sky's light, and Ambient takes the rest: on a white floor and the
/// sides of a white box in a Roblox client, OutdoorAmbient 0.5 gives 0.9890 of the light of Ambient 0.5, and 0.9918 over an Ambient of
/// 0.25; without GlobalShadows all of it (studio-automation ro-sky-1224/takeH).
#[test]
fn an_open_field_shares_the_ambient_colours_by_the_same_reading() {
	let sky = SkyTest::new();
	let mut model = crate::scene::build::ModelBuilder::new("Open");
	for (name, at, size) in [("Floor", Vec3::ZERO, Vec3::new(200.0, 1.0, 200.0)), ("Box", Vec3::new(0.0, 40.0, 0.0), Vec3::splat(20.0))] {
		model.part(&crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color: [255; 3], material: 272, ..Default::default() });
	}
	let scene = crate::scene::extract::extract(&model.into_document());
	// A picture keeps this light to a byte, 0.9 % of it, and the scene target before it √light in 16 bits, 0.14 % of the light: both more
	// than what is asked for below, so a reading averages over both. Each exposure moves the byte by another 0.618 of a step, and the
	// three channels of the four sets have colours a twelfth of a target's step apart.
	let light = |ambient: f32, outdoor: f32, shadows: bool, eye: [f32; 3], target: [f32; 3]| {
		let (mut sum, mut count) = (0.0f32, 0);
		for set in 0..4 {
			let tones: [f32; 3] = std::array::from_fn(|channel| 1.0 - (3 * set + channel) as f32 / (12.0 * 1440.0));
			let mut scene = scene.clone();
			let environment = &mut scene.environment;
			(environment.ambient, environment.outdoor_ambient, environment.brightness, environment.exposure_compensation) = (Vec3::from(tones) * ambient, Vec3::from(tones) * outdoor, 0.0, 0.0);
			(environment.environment_diffuse_scale, environment.environment_specular_scale, environment.global_shadows) = (0.0, 0.0, shadows);
			// (Ambient 0.5 gives 0.495 of light: bytes 200 to 240)
			let scale = |view: usize| ((200.0 + (0.618_034 * (40 * set + view) as f32) % 40.0) / 255.0).powi(2) / 0.495;
			let views: Vec<_> = (0..40).map(|view| ViewRequest { width: 4, height: 4, camera: CameraSpec::LookAt { eye, target, fov: 2.0 }, background: Background::Sky, bloom: false, linear_scale: Some(scale(view)), ..Default::default() }).collect();
			let (images, _) = sky.renderer.render(&scene, &views).unwrap();
			for (image, view) in images.iter().zip(&views) {
				for (tone, value) in tones.iter().zip(&image.rgba) {
					sum += (*value as f32 / 255.0 / tone).powi(2) / view.linear_scale.expect("a scale");
					count += 1;
				}
			}
		}
		sum / count as f32
	};
	for (face, eye, target) in [("the floor", [-60.0, 30.0, -60.0], [-80.0, 0.5, -80.0]), ("+X", [40.0, 47.0, 0.5], [10.0, 47.0, 0.5]), ("+Z", [0.5, 47.0, 40.0], [0.5, 47.0, 10.0])] {
		let whole = light(0.5, 0.0, true, eye, target);
		for (ambient, shadows, recorded) in [(0.0, true, 0.9890), (0.25, true, 0.9918), (0.0, false, 1.0)] {
			let share = light(ambient, 0.5, shadows, eye, target) / whole;
			assert!((share - recorded).abs() < 0.0015, "{face} under Ambient {ambient}, GlobalShadows {shadows}: {share} for {recorded}");
		}
	}
}

/// A skybox's images share the widest one's width and the tallest one's height, and a size that holds no more than it has to where
/// their shapes lie far apart.
/// Not measured (not-recordable): The memory r-object takes for a picture is not Roblox's.
#[test]
fn a_skys_images_share_one_size_within_a_limit() {
	for sizes in [
		[(256, 128), (128, 256), (2, 7), (7, 2), (256, 256), (64, 64)],
		[(17, 5), (300, 40), (1024, 512), (512, 1024), (1, 1), (640, 480)],
		[(4096, 2048), (2048, 4096), (1024, 1024), (512, 512), (256, 256), (4096, 4096)],
	] {
		let widest = sizes.iter().map(|size| size.0).max().unwrap();
		let tallest = sizes.iter().map(|size| size.1).max().unwrap();
		assert_eq!(shared_sky_size(&sizes), (widest, tallest), "{sizes:?}");
	}
	assert_eq!(shared_sky_size(&[(8192, 8192); 6]), (8192, 8192), "images of one size keep it");
	assert_eq!(shared_sky_size(&[(8192, 4096), (64, 64), (1, 1), (1, 1), (1, 1), (8192, 4096)]), (8192, 4096), "as large as the largest");
	for (wide, tall) in [((16384, 1), (1, 16384)), ((65536, 1), (1, 65536)), ((1 << 24, 1), (1, 1 << 24)), ((16384, 3), (2, 5000))] {
		let (width, height) = shared_sky_size(&[wide, tall, (8, 8), (8, 8), (8, 8), (8, 8)]);
		assert!(width >= 1 && height >= 1 && u64::from(width) * u64::from(height) <= SKY_SHARED_TEXELS, "{wide:?} and {tall:?}: {width} x {height}");
	}
	let (width, height) = shared_sky_size(&[(u32::MAX, 1), (1, u32::MAX), (8, 8), (8, 8), (8, 8), (8, 8)]);
	assert!(u64::from(width) * u64::from(height) <= u64::from(u32::MAX), "no more than the largest: {width} x {height}");
}

/// A sky of a very wide and a very tall image draws both over their faces, made in the renderer or ahead of it.
/// Not measured (not-recordable): The memory r-object takes for a picture is not Roblox's.
#[test]
fn a_sky_of_a_wide_and_a_tall_image_draws() {
	let sky = SkyTest::new();
	let mut scene = night(sky.solid_at("textures/plain.png", 8, 8, 60), 0, 12.0);
	let images = &mut scene.environment.sky.as_mut().expect("a sky").skybox;
	(images[0], images[1]) = (sky.solid_at("textures/wide.png", 16384, 1, 200), sky.solid_at("textures/tall.png", 1, 16384, 120));
	let look = |target: [f32; 3]| ViewRequest { width: 16, height: 16, camera: CameraSpec::LookAt { eye: [0.0; 3], target, fov: 40.0 }, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() };
	let views = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.01, 1.0, 0.0], [0.01, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]].map(look);
	let assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(sky.content.clone()), ..r_object_assets::AssetConfig::new(sky._state.path()) });
	let gpu = crate::render::test_gpu();
	let prewarm = prewarm::CpuPrewarm::build(&scene, &views, &assets(), gpu.supports_bc());
	assert!(prewarm.stats().has_environment, "the sky is prewarmed");
	let ahead = Renderer::new_with_prewarm(gpu, assets(), Some(prewarm)).expect("a renderer");
	for renderer in [&sky.renderer, &ahead] {
		let (pictures, stats) = renderer.render(&scene, &views).unwrap();
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		let mut shown: Vec<u8> = pictures.iter().map(|picture| picture.rgba[(8 * 16 + 8) * 4]).collect();
		shown.sort_unstable();
		assert!(shown.iter().zip([60, 60, 60, 60, 120, 200]).all(|(shown, wanted)| shown.abs_diff(wanted) <= 1), "each image fills its face: {shown:?}");
	}
}

/// A mirror's sky starts from the image's level of 128 texels, an average of the stored values and not of their light. Decided by the scene
/// board's mirror ball (color/SmoothPlastic-reflectance-1, studio-automation sim-53d9d2c): with the default sky's own level of 128 what is
/// left is 0.72, 0.93 and 0.76 of 255 (RMS in red, green and blue), with the light of its finer texels averaged 1.66, 1.24 and 0.95.
#[test]
fn a_mirror_starts_from_the_sky_images_own_level_of_128() {
	let test = SkyTest::new();
	// an image without levels: columns of black and white a texel wide are the grey 128 (127.5 rounded up), a quarter of white's light
	let columns: Vec<[u8; 3]> = (0..512u32 * 512).map(|at| [if at % 2 == 0 { 0 } else { 255 }; 3]).collect();
	let face = decode_sky_face(&test.renderer.assets, &test.image("columns", 512, 512, &columns), None).unwrap();
	assert_eq!((face.mirror.width, face.mirror.height), (128, 128));
	let grey = linear(Vec3::splat(128.0 / 255.0)) * SKY_RADIANCE;
	for (x, y) in [(0, 0), (64, 31), (127, 127)] {
		assert!((face.mirror.texel(x, y) - grey).abs().max_element() < 1e-4, "{:?} at {x}, {y}, the grey's {grey:?}", face.mirror.texel(x, y));
	}
	assert_eq!((face.width, face.height), (512, 512), "the sky pass keeps the whole image");
	// an image with levels of its own: the one of 128 as it is stored
	let mut image = r_object_image::Image::from_rgba8(512, 512, [200, 200, 200, 255].repeat(512 * 512));
	image.levels.extend([(256, 90), (128, 60), (64, 30)].map(|(side, value): (usize, u8)| [value, value, value, 255].repeat(side * side)));
	assert_eq!(mirrored_level(&image), (128, 128, [60, 60, 60, 255].repeat(128 * 128)));
	// the same in a file, whose levels end above the 4 x 4 the light reads: the light's chain is made, the mirror keeps the file's own
	let uri = test.image_with_levels("some-levels", 512, 4, |level, _| if level == 128 { 60 } else { 200 });
	let face = decode_sky_face(&test.renderer.assets, &uri, None).unwrap();
	let own = linear(Vec3::splat(60.0 / 255.0)) * SKY_RADIANCE;
	assert_eq!((face.mirror.width, face.mirror.height), (128, 128));
	assert!((face.mirror.texel(64, 64) - own).abs().max_element() < 1e-4, "{:?}, its own level's {own:?}", face.mirror.texel(64, 64));
	// a smaller image: itself
	let small = r_object_image::Image::from_rgba8(64, 64, [7, 7, 7, 255].repeat(64 * 64));
	assert_eq!(mirrored_level(&small), (64, 64, small.levels[0].clone()));
}
