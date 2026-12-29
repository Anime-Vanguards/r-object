// parity-page: measured-rules group="Sky, sun and moon images with alpha"
//! What the alpha of a Sky's own images does, against an unmodified Studio, recorded through its documented scripting API and screen
//! captures (studio-public-api sky-image-alpha: icons.luau, faces.luau, gray.luau, ramp.luau, mostly-clear.luau, disc-atmosphere.luau,
//! sun.luau and moon.luau, two takes each in Edit mode from separate sessions, and all but gray.luau and disc-atmosphere.luau on a play
//! test's client; mostly-clear-far.luau, one in Edit mode; Studio 0.751.0.7511605), and against recordings of Studio 0.751.0.7511587 made
//! with our own automation tool where a test says studio-automation; graphics quality level 21.

use super::fixture_state::{FixtureState, file_uri};
use super::recorded_scenes::Shot;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::{Atmosphere, Sky};

pub(super) struct SkyAlphaTest {
	pub(super) renderer: Renderer,
	state: FixtureState,
}

impl SkyAlphaTest {
	pub(super) fn new() -> Self {
		let state = FixtureState::new("sky-alpha");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), state }
	}

	/// A square image of `side` pixels, `texel` its RGBA at a column.
	pub(super) fn image(&self, name: &str, side: u32, texel: impl Fn(u32) -> [u8; 4]) -> String {
		let path = self.state.path().join(format!("{name}.png"));
		let rgba: Vec<u8> = (0..side * side).flat_map(|index| texel(index % side)).collect();
		crate::output::write_png(&path, side, side, &rgba, true).unwrap();
		file_uri(&path)
	}

	/// The scene from the origin along -Z.
	fn draw(&self, scene: &Scene, view: ViewRequest) -> Vec<[u8; 3]> {
		Self::draw_with(&self.renderer, scene, view)
	}

	fn draw_with(renderer: &Renderer, scene: &Scene, view: ViewRequest) -> Vec<[u8; 3]> {
		let (images, stats) = renderer.render(scene, &[view]).unwrap();
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		images[0].rgba.chunks_exact(4).map(|px| [px[0], px[1], px[2]]).collect()
	}

	/// A square picture of the sky, 90 degrees across, as √(radiance / SKY_RADIANCE) · 255: a skybox texel's own value.
	fn stored(&self, scene: &Scene, side: u32) -> Vec<[u8; 3]> {
		let camera = CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 90.0 };
		self.draw(scene, ViewRequest { width: side, height: side, camera, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() })
	}
}

/// `scene` at noon with `image` on every side of its sky, and no other light.
pub(super) fn under(mut scene: Scene, image: &str) -> Scene {
	let environment = &mut scene.environment;
	environment.sky = Some(Sky { skybox: std::array::from_fn(|_| image.to_owned()), celestial_bodies_shown: false, star_count: 0, ..Default::default() });
	(environment.clock_time, environment.brightness) = (12.0, 0.0);
	(environment.ambient, environment.outdoor_ambient) = (Vec3::ZERO, Vec3::ZERO);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (1.0, 1.0);
	scene
}

/// The recorded scenes' SmoothPlastic balls, one at Reflectance 1 and one at 0.
fn balls() -> Scene {
	let mut model = ModelBuilder::new("Balls");
	for (x, reflectance) in [(-4.5, 1.0), (4.5, 0.0)] {
		model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(x, 0.0, -30.0)), size: Vec3::splat(7.0), color: [200; 3], shape: Some(0), reflectance, ..Default::default() });
	}
	crate::scene::extract::extract(&model.into_document())
}

/// The recorded scenes' view at half their size.
fn recorded_view() -> ViewRequest {
	let camera = CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -30.0], fov: 60.0 };
	ViewRequest { width: 1367, height: 618, camera, background: Background::Sky, ..Default::default() }
}

fn close(shown: [u8; 3], studio: [u8; 3], most: u8) -> bool {
	(0..3).all(|k| shown[k].abs_diff(studio[k]) <= most)
}

/// Under a sky of one gray, 204 at alpha 51, Studio draws the sky as if its images were 204 · 0.2. A mirror shows it brighter than
/// that, as the light of 204 times the alpha once, and a matte surface takes nearly the light a solid image of that gray gives:
/// without the alpha the three are 199, 169 and 170.
#[test]
fn a_see_through_sky_darkens_in_the_sky_and_in_mirrors_but_lights_as_a_solid_one() {
	let sky = SkyAlphaTest::new();
	let pixels = sky.draw(&under(balls(), &sky.image("gray", 17, |_| [204, 204, 204, 51])), recorded_view());
	for (what, (x, y), studio) in [("the sky", (500, 50), [21; 3]), ("the mirror", (603, 309), [59, 59, 58]), ("the matte ball", (764, 309), [165; 3])] {
		let shown = pixels[y * 1367 + x];
		assert!(close(shown, studio, 3), "{what}: {shown:?}, Studio {studio:?}");
	}
}

/// Behind an Atmosphere the haze is dimmed with the image: where it is clear Studio's sky stays black, above the horizon and below it.
#[test]
fn a_clear_part_of_the_sky_is_black_behind_an_atmosphere_too() {
	let sky = SkyAlphaTest::new();
	let mut scene = under(balls(), &sky.image("half", 16, |x| if x < 8 { [255; 4] } else { [255, 255, 255, 0] }));
	scene.environment.atmosphere = Some(Atmosphere { density: 0.3, offset: 0.0, color: Vec3::new(200.0, 170.0, 120.0) / 255.0, decay: Vec3::new(90.0, 60.0, 60.0) / 255.0, glare: 0.0, haze: 2.0 });
	let pixels = sky.draw(&scene, recorded_view());
	for (what, (x, y), studio) in [("solid, above", (500, 50), [222, 221, 220]), ("solid, below", (500, 500), [197, 175, 122]), ("clear, above", (900, 50), [0; 3]), ("clear, below", (900, 500), [0; 3])] {
		let shown = pixels[y * 1367 + x];
		assert!(close(shown, studio, 3), "{what}: {shown:?}, Studio {studio:?}");
	}
}

/// Between two texels an image's colour and its alpha are each mixed, then multiplied: a clear texel's colour still shows in the
/// texels beside it. On Studio's pictures of small images with alpha that is within 0.3 of 255 on average, where mixing the
/// products is 5.9 off.
#[test]
fn a_sky_images_colour_and_alpha_are_mixed_apart() {
	let sky = SkyAlphaTest::new();
	let side = 70;
	let pixels = sky.stored(&under(Scene::default(), &sky.image("pair", 2, |x| if x == 0 { [200, 0, 0, 255] } else { [0, 200, 0, 0] })), side);
	for x in [5, 20, 28, 35, 42, 50, 65] {
		let clear = ((x as f32 + 0.5) / side as f32 * 2.0 - 0.5).clamp(0.0, 1.0);
		let expected = [200.0 * (1.0 - clear) * (1.0 - clear), 200.0 * clear * (1.0 - clear)];
		let shown = pixels[(35 * side + x) as usize];
		assert!((0..2).all(|k| (shown[k] as f32 - expected[k]).abs() <= 2.0), "column {x}: {shown:?}, expected {expected:?}");
	}
}

/// The sun's and the moon's images add their colour times their alpha to the sky: one of 200 at alpha 128 looks as a solid one of
/// 100, and a clear one adds nothing.
#[test]
fn the_sun_and_the_moon_add_their_images_times_the_alpha() {
	let sky = SkyAlphaTest::new();
	let night = sky.image("night", 8, |_| [20, 20, 20, 255]);
	let images = [("half", [200, 200, 200, 128]), ("solid", [100, 100, 100, 255]), ("clear", [255, 255, 255, 0])].map(|(name, texel)| sky.image(name, 8, |_| texel));
	for moon in [false, true] {
		let [half, solid, clear, none] = [Some(&images[0]), Some(&images[1]), Some(&images[2]), None].map(|image| {
			let mut scene = under(Scene::default(), &night);
			// at this latitude both stand along -Z, one at noon and one at midnight
			(scene.environment.geographic_latitude, scene.environment.clock_time) = (-66.5, if moon { 0.0 } else { 12.0 });
			let bodies = scene.environment.sky.as_mut().expect("a sky");
			bodies.celestial_bodies_shown = image.is_some();
			if let Some(image) = image {
				(bodies.sun_texture, bodies.moon_texture) = (image.clone(), image.clone());
			}
			(bodies.sun_angular_size, bodies.moon_angular_size) = if moon { (0.0, 20.0) } else { (20.0, 0.0) };
			// the body's middle
			sky.stored(&scene, 65)[32 * 65 + 32]
		});
		let (hour, light) = (if moon { 0.0 } else { 12.0 }, 1.0);
		let night_sky = environment::sky_tint(hour, light).map_or(Vec3::ONE, |tint| environment::tint_at(tint, Vec3::NEG_Z)).x.sqrt() * 20.0;
		assert!((f32::from(none[0]) - night_sky).abs() <= 1.0, "moon {moon}: the sky behind it shows: {none:?}, its image at that hour {night_sky}");
		assert!(solid[0] > none[0] + 20, "moon {moon}: the body shows: {solid:?}, without it {none:?}");
		assert!(close(half, solid, 1), "moon {moon}: {half:?}, solid {solid:?}");
		assert!(close(clear, none, 1), "moon {moon}: a clear image adds nothing: {clear:?}, without it {none:?}");
	}
}

/// A 4 x 4 KTX2 image of one BC1 block without alpha (VK_FORMAT_BC1_RGB_UNORM_BLOCK) that has three colours: its left half is
/// `BC1_GRAY`, its right half the fourth index, which is black there and clear in BC1 with alpha.
fn bc1_without_alpha() -> Vec<u8> {
	let mut file = vec![0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, b'\r', b'\n', 0x1A, b'\n'];
	// vkFormat, typeSize, width, height, depth, layers, faces, levels, supercompression; then no DFD, no key values
	for value in [131u32, 1, 4, 4, 0, 0, 1, 1, 0, 0, 0, 0, 0] {
		file.extend_from_slice(&value.to_le_bytes());
	}
	// no supercompression data; the level's offset, length and length uncompressed
	for value in [0u64, 0, 104, 8, 8] {
		file.extend_from_slice(&value.to_le_bytes());
	}
	// the first colour under the second: three colours, and index 3 the fourth
	file.extend_from_slice(&[0x10, 0x84, 0xFF, 0xFF, 0xF0, 0xF0, 0xF0, 0xF0]);
	file
}

const BC1_GRAY: [u8; 3] = [132, 130, 132];

/// The black of a BC1 image without alpha is solid, though the GPU reads those texels as clear: on the skybox, whose blocks it takes
/// as they are, and in the sun and the moon, such an image looks as a PNG of the same colours does.
#[test]
fn the_black_of_a_bc1_image_without_alpha_is_solid() {
	let sky = SkyAlphaTest::new();
	let path = sky.state.path().join("bc1.ktx2");
	std::fs::write(&path, bc1_without_alpha()).unwrap();
	let blocks = file_uri(&path);
	let [r, g, b] = BC1_GRAY;
	let png = sky.image("same", 4, |x| if x < 2 { [r, g, b, 255] } else { [0, 0, 0, 255] });
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(sky.state.path()) });
	let texels = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer").without_sky_blocks();
	let hazed = |image: &str| {
		let mut scene = under(balls(), image);
		scene.environment.atmosphere = Some(Atmosphere { density: 0.3, offset: 0.0, color: Vec3::new(200.0, 170.0, 120.0) / 255.0, decay: Vec3::new(90.0, 60.0, 60.0) / 255.0, glare: 0.0, haze: 2.0 });
		scene
	};
	let pictures = [sky.draw(&hazed(&blocks), recorded_view()), SkyAlphaTest::draw_with(&texels, &hazed(&blocks), recorded_view()), sky.draw(&hazed(&png), recorded_view())];
	// the gray, the black half through the haze, and the mirror ball
	for (what, (x, y)) in [("gray", (500, 50)), ("black", (900, 250)), ("black, below", (900, 500)), ("the mirror", (603, 309))] {
		let [as_blocks, as_texels, as_png] = [0, 1, 2].map(|picture| pictures[picture][y * 1367 + x]);
		assert!(as_png[0] > 10, "{what}: something shows: {as_png:?}");
		assert!(close(as_blocks, as_png, 2) && close(as_texels, as_png, 2), "{what}: blocks {as_blocks:?}, texels {as_texels:?}, the PNG {as_png:?}");
	}
	let night = sky.image("night", 8, |_| [20, 20, 20, 255]);
	for moon in [false, true] {
		// a row across the body, the two halves blended in its middle
		let [as_blocks, as_png] = [&blocks, &png].map(|image| {
			let mut scene = under(Scene::default(), &night);
			(scene.environment.geographic_latitude, scene.environment.clock_time) = (-66.5, if moon { 0.0 } else { 12.0 });
			let bodies = scene.environment.sky.as_mut().expect("a sky");
			bodies.celestial_bodies_shown = true;
			(bodies.sun_texture, bodies.moon_texture) = (image.clone(), image.clone());
			(bodies.sun_angular_size, bodies.moon_angular_size) = if moon { (0.0, 20.0) } else { (20.0, 0.0) };
			sky.stored(&scene, 65)[32 * 65 + 27..32 * 65 + 38].to_vec()
		});
		let (least, most) = as_png.iter().fold((255, 0), |(least, most), texel| (texel[0].min(least), texel[0].max(most)));
		assert!(most > least + 20 && as_png.iter().any(|texel| texel[0] > least + 3 && texel[0] < most - 3), "moon {moon}: the halves show and blend: {as_png:?}");
		assert!(as_blocks.iter().zip(&as_png).all(|(blocks, png)| close(*blocks, *png, 2)), "moon {moon}: blocks {as_blocks:?}, the PNG {as_png:?}");
	}
}

/// Under an Atmosphere the haze over the sky takes the alpha squared as the skybox does, and what is far away fades into the sky's light
/// times the alpha once (studio-automation parity-inbox-135 haze.luau, two takes: an even sky and black walls, here the one 2,500 studs
/// away, without haze and with Haze 3).
#[test]
fn haze_takes_the_alpha_squared_and_distant_surfaces_take_it_once() {
	let sky = SkyAlphaTest::new();
	let images = [sky.image("white", 8, |_| [255; 4]), sky.image("gray", 17, |_| [204, 204, 204, 51])];
	let mut model = ModelBuilder::new("Haze");
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(750.0, 500.0, -2500.0)), size: Vec3::new(400.0, 750.0, 1.0), color: [0; 3], material: 272, ..Default::default() });
	let walls = crate::scene::extract::extract(&model.into_document());
	for (image, haze, shown) in [(0, 0.0, [223, 223]), (0, 3.0, [200, 200]), (1, 0.0, [21, 82]), (1, 3.0, [14, 58])] {
		let mut scene = under(walls.clone(), &images[image]);
		(scene.environment.environment_diffuse_scale, scene.environment.environment_specular_scale) = (0.0, 0.0);
		scene.environment.atmosphere = Some(Atmosphere { density: 0.4, offset: 0.0, color: Vec3::splat(0.8), decay: Vec3::splat(0.8), glare: 0.0, haze });
		let camera = CameraSpec::LookAt { eye: [0.0, 500.0, 0.0], target: [0.0, 500.0, -10.0], fov: 60.0 };
		let picture = sky.draw(&scene, ViewRequest { width: 200, height: 150, camera, background: Background::Sky, ..Default::default() });
		let drawn = [picture[20 * 200 + 5][1], picture[75 * 200 + 139][1]];
		assert!(drawn.iter().zip(shown).all(|(drawn, shown): (&u8, u8)| drawn.abs_diff(shown) <= 2), "image {image}, Haze {haze}: sky and wall {drawn:?}, recorded {shown:?}");
	}
}

static SKY_SEE_THROUGH_FRONT: Shot = Shot::installed("doc-sky-see-through-front", [0.0, 50.0, 0.0], [10.0, 50.0, -10.0], 60.0);

/// A gray image at alpha 51 in front among five solid ones: its own side of the sky is dark and the others are not, and a mirror ball
/// shows its part dimmed and the rest whole. Points: four of the see-through side, six of the solid ones, six of the ball and by it.
/// Recording: automation/3d-light/doc-sky-see-through-front/2026-12-28-025351-ff5bf6 and 2026-12-28-034518-c8ca6d (studio-automation), the first read.
/// Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of its 16 points differ: the mirror ball's lower part, 3.5 and 4 levels darker in red than Roblox's"]
fn a_see_through_image_in_front_darkens_its_side_and_its_part_of_a_mirror() {
	SKY_SEE_THROUGH_FRONT.shows(&[
		([300, 300], [21.0, 21.0, 21.0]),
		([300, 1300], [21.0, 21.0, 21.0]),
		([900, 700], [21.0, 21.0, 21.0]),
		([1300, 500], [21.0, 21.0, 21.0]),
		([1585, 460], [110.0, 191.0, 214.0]),
		([1570, 1310], [122.0, 196.0, 219.0]),
		([2015, 330], [108.0, 186.0, 213.0]),
		([2020, 995], [159.0, 209.4375, 220.0]),
		([2595, 290], [104.0, 191.0, 215.0]),
		([2600, 1330], [131.0, 203.0, 220.0]),
		([1175, 980], [79.5, 168.75, 212.9375]),
		([1300, 1000], [57.9375, 138.25, 200.5]),
		([1260, 1225], [69.4375, 172.4375, 216.0]),
		([1400, 1140], [125.0, 193.625, 218.875]),
		([1200, 1245], [72.75, 171.0, 215.0]),
		([975, 1080], [21.0, 21.0, 21.0]),
	]);
}

static SKY_SEE_THROUGH_UP: Shot = Shot::installed("doc-sky-see-through-up", [0.0, 50.0, 0.0], [10.0, 56.0, -10.0], 60.0);

/// The same with the see-through image above. Points: four of it, six of the solid sides, five of the ball.
/// Recording: automation/3d-light/doc-sky-see-through-up/2026-12-28-025416-c08b0b and 2026-12-28-034506-880100 (studio-automation), the first read.
/// Needs Roblox's default sky from an install.
#[test]
fn a_see_through_image_above_darkens_its_side_and_its_part_of_a_mirror() {
	SKY_SEE_THROUGH_UP.shows(&[
		([1420, 150], [21.0, 21.0, 21.0]),
		([1200, 60], [21.0, 21.0, 21.0]),
		([1700, 60], [21.0, 21.0, 21.0]),
		([1420, 330], [21.0, 21.0, 21.0]),
		([300, 910], [172.0, 172.0, 172.0]),
		([600, 700], [174.0, 174.0, 174.0]),
		([1100, 500], [197.0, 197.0, 197.0]),
		([1800, 500], [169.0, 169.0, 169.0]),
		([2300, 900], [186.0, 186.0, 186.0]),
		([2600, 1300], [186.0, 186.0, 186.0]),
		([1255, 960], [88.125, 88.8125, 88.375]),
		([1150, 1275], [205.75, 209.9375, 211.9375]),
		([1000, 1340], [207.0, 211.9375, 213.25]),
		([1400, 1270], [204.875, 209.0, 210.9375]),
		([1250, 1455], [176.0, 179.0, 178.875]),
	]);
}
