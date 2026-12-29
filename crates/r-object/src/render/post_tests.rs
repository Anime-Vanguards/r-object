//! BlurEffect and SunRaysEffect (notes/render.md "Post effects") against recordings maintainers made with our own automation
//! tool (studio-automation) of Roblox Studio 0.751 at graphics quality level 21, 1644 x 1116. The blur, on a line and a square
//! under a flat Ambient alone (automation/rules/post: 2026-12-18-mxtk53nq, 2026-12-19-mxu3w2tm, 2026-12-19-mxu3yymh): a 4 px
//! line keeps 0.605 of its shown light at Size 24, and 3 px past a white square's edge Size 4 shows 10.8 of 255. The rays of a
//! sun 40 degrees up over a black sky, from views on and off its axis (automation/rules/rays: 2026-12-19-mxu3w2tm,
//! 2026-12-19-mxu3yymh) and past the view's edge (3d-light/lane-rays-low-*).

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::Environment;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::PostEffect;

struct Post {
	renderer: Renderer,
	state: FixtureState,
}

impl Post {
	fn new() -> Self {
		let state = FixtureState::new("post");
		Self { renderer: state.renderer(), state }
	}

	/// `scene` from `camera` at the fixture's 1644 x 1116, the red channel of every pixel (0-255).
	fn draw(&self, scene: &Scene, camera: CameraSpec) -> (Vec<f32>, camera::Camera) {
		let view = ViewRequest { width: 1644, height: 1116, camera, background: Background::Sky, ..Default::default() };
		let (images, _) = self.renderer.render(scene, std::slice::from_ref(&view)).expect("a render");
		let placed = view.camera.place(None, view.width, view.height);
		(images[0].rgba.iter().step_by(4).map(|&red| red as f32).collect(), placed)
	}
}

const WIDTH: usize = 1644;
const HEIGHT: usize = 1116;

/// Where a world point lands on the view, in pixels.
fn pixel(camera: &camera::Camera, point: Vec3) -> (usize, usize) {
	let clip = camera.view_projection(WIDTH as f32 / HEIGHT as f32) * point.extend(1.0);
	((((clip.x / clip.w) * 0.5 + 0.5) * WIDTH as f32) as usize, ((0.5 - (clip.y / clip.w) * 0.5) * HEIGHT as f32) as usize)
}

/// The fixture's flat light: Ambient alone, no sun, sky light or shadows.
fn flat(ambient: f32) -> Environment {
	Environment { brightness: 0.0, ambient: Vec3::splat(ambient), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Environment::default() }
}

fn sum(image: &[f32], rows: std::ops::Range<usize>, columns: std::ops::Range<usize>) -> f32 {
	rows.flat_map(|y| columns.clone().map(move |x| (y, x))).map(|(y, x)| image[y * WIDTH + x]).sum()
}

/// BlurEffect's width, reach (both in texels of a quarter of the view) and share by Size, in the two views they were read off
/// (post::BLUR_WHOLE_VIEW); the largest of two Sizes counts, and Size 0 is no blur.
#[test]
fn a_blur_is_as_wide_as_its_size_and_the_view_s_area_say() {
	let blur = |sizes: &[f32], view: (u32, u32)| super::post::blur(&sizes.iter().map(|&size| PostEffect::Blur { size }).collect::<Vec<_>>(), view, 21);
	let near = |view: (u32, u32), size: f32, sigma: f32, reach: f32, share: f32| {
		let drawn = blur(&[size], view).expect("a blur");
		assert!((drawn.sigma - sigma).abs() < 0.021 && drawn.reach == reach && (drawn.share - share).abs() < 1e-3, "Size {size} at {view:?}: {drawn:?}");
		assert_eq!(drawn.level, (view.0 / 4, view.1 / 4));
	};
	let small = (1063, 1189);
	near(small, 1.0, 0.78, 6.0, 1.0 / 12.0);
	near(small, 4.0, 0.78, 6.0, 1.0 / 3.0);
	near(small, 8.0, 0.78, 6.0, 2.0 / 3.0);
	near(small, 12.0, 1.16, 6.0, 1.0);
	near(small, 24.0, 2.34, 6.0, 1.0);
	near(small, 30.0, 2.92, 6.0, 1.0);
	near(small, 31.0, 3.03, 10.0, 1.0);
	near(small, 40.0, 3.9, 10.0, 1.0);
	near(small, 51.0, 4.99, 10.0, 1.0);
	near(small, 52.0, 5.08, 14.0, 1.0);
	near(small, 56.0, 5.46, 14.0, 1.0);
	// (0.75 pixels a Size, nothing past about 60 pixels)
	let large = (2880, 1620);
	near(large, 12.0, 2.25, 6.0, 1.0);
	near(large, 24.0, 4.5, 10.0, 1.0);
	near(large, 56.0, 10.5, 14.0, 1.0);
	// the smallest Sizes blur as wide as Size 8, less of it showing
	let [one, eight] = [1.0, 8.0].map(|size| blur(&[size], small).expect("a blur"));
	assert_eq!(one, super::post::Blur { share: 1.0 / 12.0, ..eight });
	assert_eq!(blur(&[8.0, 24.0], small), blur(&[24.0], small));
	assert_eq!(blur(&[0.0], small), None);
}

/// Under graphics quality level 12 a blur reaches as far as from there on, but no further than Size 24 does in the same view
/// (post::BLUR_OWN_REACH_FROM_LEVEL). The Gaussian is as wide at every level, and as much of it shows. (view, Size, reach below 12, from 12)
#[test]
fn a_blur_reaches_no_further_than_size_24_under_quality_level_12() {
	let blur = |size: f32, view: (u32, u32), quality: u32| super::post::blur(&[PostEffect::Blur { size }], view, quality).expect("a blur");
	for (view, size, low, reach) in [
		((1608, 1238), 4.0, 6.0, 6.0),
		((1608, 1238), 24.0, 6.0, 6.0),
		((1608, 1238), 40.0, 6.0, 10.0),
		((1608, 1238), 56.0, 6.0, 14.0),
		((2234, 1238), 20.0, 6.0, 6.0),
		((2234, 1238), 24.0, 10.0, 10.0),
		((2234, 1238), 56.0, 10.0, 14.0),
		((2880, 1620), 4.0, 6.0, 6.0),
		((2880, 1620), 24.0, 10.0, 10.0),
		((2880, 1620), 56.0, 10.0, 14.0),
	] {
		let whole = blur(size, view, 21);
		assert_eq!(whole.reach, reach, "Size {size} at {view:?}");
		assert_eq!(blur(size, view, 12), whole, "Size {size} at {view:?}");
		for quality in [1, 6, 11] {
			assert_eq!(blur(size, view, quality), super::post::Blur { reach: low, ..whole }, "Size {size} at {view:?}, level {quality}");
		}
	}
}

/// In those recordings a white line 4 px wide keeps 0.605 of its shown light at Size 24 (view blur-24), and 3 px past a
/// white square's edge pixel Size 4 shows 10.8 of 255 (view blur-4: 44, 27.4, 16.9, 10.8, 6 and 2 at 0-5 px past it).
#[test]
fn the_blur_keeps_the_light_of_thin_lines_and_haloes_small_sizes_as_the_client_does() {
	let post = Post::new();
	let pixel_stud = 1.0 / 25.55;
	let mut model = ModelBuilder::new("Blur");
	model.part(&PartSpec { name: "Backdrop".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 6.0)), size: Vec3::new(200.0, 120.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
	model.part(&PartSpec { name: "Line".into(), cframe: Affine3A::from_translation(Vec3::new(-10.0, 0.0, 0.0)), size: Vec3::new(4.0 * pixel_stud, 6.0, 0.2), color: [255; 3], material: 272, cast_shadow: false, ..Default::default() });
	model.part(&PartSpec { name: "Square".into(), cframe: Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0)), size: Vec3::new(6.0, 6.0, 0.2), color: [255; 3], material: 272, cast_shadow: false, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, -60.0], target: [0.0, 0.0, 0.0], fov: 40.0 };
	let mut draw = |size: Option<f32>| {
		scene.environment = Environment { effects: size.map(|size| vec![PostEffect::Blur { size }]).unwrap_or_default(), ..flat(1.0) };
		post.draw(&scene, camera.clone())
	};
	let (sharp, placed) = draw(None);
	let (line_x, middle) = pixel(&placed, Vec3::new(-10.0, 0.0, -0.1));
	let around = |image: &[f32]| sum(image, middle - 40..middle + 40, line_x - 90..line_x + 90);
	let (blurred, _) = draw(Some(24.0));
	let kept = around(&blurred) / around(&sharp);
	assert!((0.5..0.75).contains(&kept), "a 4 px line at Size 24 keeps {kept} of its shown light, the client 0.605");
	// the square's edge facing the line (the view's +X lies on its left)
	let (square_x, _) = pixel(&placed, Vec3::new(10.0, 0.0, -0.1));
	let edge = (square_x..WIDTH).find(|&x| sharp[middle * WIDTH + x] < 100.0).expect("the square's edge");
	let (small, _) = draw(Some(4.0));
	let halo = (middle - 20..middle + 20).map(|y| small[y * WIDTH + edge + 3]).sum::<f32>() / 40.0;
	assert!((4.0..20.0).contains(&halo), "3 px past a white square's edge at Size 4: {halo}, the client 10.8");
}

/// Beside a sun off the view's axis the rays are the cosine of its angle from it times an on-axis sun's, whatever the field of
/// view. Recorded with our own automation tool (studio-automation) of Roblox Studio 0.751 at graphics quality level 21,
/// 1644 x 1116: SunRaysEffect at Spread 1 over a black sky, the sun 40 degrees up, read as the Intensity at which a sun on the
/// view's axis shows the same level the same angle away: 0.866-0.872 beside a sun 30 degrees off the axis through 50 and 90
/// degree views alike (automation/rules/rays, OBJ-RULES; r-object's earlier exp(-0.09 r²) of the sun's distance in half
/// heights gave 0.871 and 0.970).
#[test]
fn sun_rays_fade_by_the_sun_s_angle_from_the_view_s_axis() {
	// a sun 40 degrees up (its rays' daytime colour) and a view turned from it by 30 degrees sideways
	let sun = Vec3::new(0.0, 40f32.to_radians().sin(), -40f32.to_radians().cos());
	for fov in [50.0f32, 90.0] {
		let across = sun.cross(Vec3::X).normalize();
		let target = glam::Quat::from_axis_angle(across, 30f32.to_radians()) * sun * 10.0;
		let placed = CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: target.into(), fov }.place(None, 1644, 1116);
		let aspect = 1644.0 / 1116.0;
		let ahead = CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: (sun * 10.0).into(), fov }.place(None, 1644, 1116);
		// the colour's green, after the 16 floats of the rays, the 4 of the sun and the 4 of its place
		let green = |placed: &crate::render::camera::Camera| {
			let uniform = super::post::sun_rays_uniform((0.05, 1.0), sun, placed.view_projection(aspect), placed.ray_unprojection(aspect), 1116, 1).expect("rays");
			bytemuck::cast_slice::<u8, f32>(bytemuck::bytes_of(&uniform))[25]
		};
		let fade = green(&placed) / green(&ahead);
		assert!((fade - 0.869).abs() < 0.005, "the sun 30 degrees off a {fov} degree view's axis: fade {fade}, Studio 0.866-0.872");
	}
}

fn black_sky(post: &Post) -> Environment {
	let image = post.state.path().join("black.png");
	crate::output::write_png(&image, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
	let face = file_uri(&image);
	let sky = crate::scene::environment::Sky { skybox: std::array::from_fn(|_| face.clone()), celestial_bodies_shown: false, star_count: 0, ..Default::default() };
	// the sun 40 degrees up at noon
	Environment { clock_time: 12.0, geographic_latitude: -26.5, sky: Some(sky), ..flat(0.0) }
}

// The right half of the sky is blocked all the way to the sun. At 2x and above, sampling only
// the upper left of the depth buffer used to leave both sides equally bright.
#[test]
fn sun_rays_of_a_spread_that_is_no_number_draw_as_the_narrowest() {
	use crate::scene::environment::PostEffect;
	let rays = |spread: f32| super::post::sun_rays(&[PostEffect::SunRays { intensity: 0.25, spread }]);
	assert_eq!(rays(f32::NAN), rays(0.0));
	assert_eq!(rays(7.0), Some((0.25, 1.0)));
}

#[test]
fn supersampling_keeps_the_wall_in_the_way_of_sun_rays() {
	let post = Post::new();
	let mut model = ModelBuilder::new("Rays");
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(50.0, 0.0, -10.0)), size: Vec3::new(100.0, 100.0, 0.2), color: [0; 3], material: 272, cast_shadow: false, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = Environment { effects: vec![PostEffect::SunRays { intensity: 0.1, spread: 1.0 }], ..black_sky(&post) };
	let target = super::environment::sun_direction(scene.environment.clock_time, scene.environment.geographic_latitude).to_array();
	let green = |width, height, supersample| {
		let camera = CameraSpec::LookAt { eye: [0.0; 3], target, fov: 60.0 };
		let view = ViewRequest { width, height, supersample, camera, background: Background::Sky, bloom: false, ..Default::default() };
		let image = post.renderer.render(&scene, &[view]).expect("a render").0.remove(0).rgba;
		[width / 4, 3 * width / 4].map(|x| image[((height / 2 * width + x) * 4 + 1) as usize])
	};
	// The odd view at 2x and 4x can reuse the 190 x 110 view's depth at 1x and 2x.
	// Its split column shares a mask texel with a fully open column.
	for (width, height) in [(192, 108), (190, 110), (95, 55)] {
		let [sky, wall] = green(width, height, 1);
		assert!(sky.saturating_sub(wall) > 50, "{width}x{height}: sky {sky}, wall {wall}");
		for scale in 2..=4 {
			let [open, blocked] = green(width, height, scale);
			assert!(open.abs_diff(sky) <= 2 && blocked.abs_diff(wall) <= 2, "{width}x{height} at {scale}x: {open}, {blocked} vs {sky}, {wall}");
		}
	}
}

/// Near the sun a small Spread's rays level off. Simulator recordings (Roblox Studio 0.751, graphics quality level 21, 644 x 404,
/// views rays-0_1-0_1 and rays-0_5-0, the same view without rays taken off): the red level those rays alone show, pixels right of and below the sun.
/// Every point lies within 1.5 of Studio's; r-object had drawn 3 to 5 more.
#[test]
fn the_rays_of_a_small_spread_level_off_round_the_sun() {
	let post = Post::new();
	let mut scene = crate::scene::extract::extract(&ModelBuilder::new("Rays").into_document());
	let environment = Environment { clock_time: 14.5, geographic_latitude: 41.7333, ..black_sky(&post) };
	let views = [
		((0.1, 0.1), [(-35, 0, 251.3), (-50, 0, 248.4), (-80, 0, 223.0), (0, 40, 251.2), (60, 40, 234.7), (0, 150, 101.8)]),
		((0.5, 0.0), [(-35, 0, 251.3), (-50, 0, 250.3), (-80, 0, 230.3), (0, 40, 251.7), (60, 40, 240.1), (0, 150, 105.1)]),
	];
	let mut off = Vec::new();
	for ((intensity, spread), points) in views {
		scene.environment = Environment { effects: vec![PostEffect::SunRays { intensity, spread }], ..environment.clone() };
		let camera = CameraSpec::LookAt { eye: [0.0; 3], target: [-20.0, 22.0, 25.0], fov: 60.0 };
		let view = ViewRequest { width: 644, height: 404, camera, background: Background::Sky, bloom: false, ..Default::default() };
		let image = post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba;
		for (right, down, studio) in points {
			let level = image[((96 + down) * 644 + 418 + right) as usize * 4] as f32;
			if (level - studio).abs() > 1.5 {
				off.push(format!("Intensity {intensity}, Spread {spread}, {right} right and {down} down: {level}, Studio {studio}"));
			}
		}
	}
	assert!(off.is_empty(), "{off:#?}");
}

/// The rays of a sun past the view's edge, as Studio shows them. Recorded with our own automation tool (studio-automation) of
/// Roblox Studio 0.751 (3d-light/lane-rays-low-*, two takes each): SunRaysEffect at Intensity 0.1 over a black sky, the sun 40
/// degrees up, 2880 x 1620, the green level of 13 x 13 pixels. Every point lies within 1 of Studio's. r-object had drawn
/// nothing from 52 degrees past the edge and half of Studio's rays at 38.
#[test]
fn the_rays_of_a_sun_past_the_view_s_edge_are_as_strong_as_studio_s() {
	let post = Post::new();
	let black = black_sky(&post);
	let mut scene = crate::scene::extract::extract(&ModelBuilder::new("Rays").into_document());
	// (target, field of view, Spread, Studio's level across and down the view)
	type View = ([f32; 3], f32, f32, [(f32, f32, f32); 5]);
	let views: [View; 7] = [
		// spread-1-top-10
		([0.0, 0.0, -100.0], 60.0, 1.0, [(0.5, 0.05, 124.6), (0.5, 0.3, 93.5), (0.5, 0.95, 31.2), (0.1, 0.1, 54.0), (0.9, 0.5, 41.0)]),
		// spread-1-top-29
		([0.0, -32.5568, -94.5519], 60.0, 1.0, [(0.5, 0.05, 48.0), (0.5, 0.3, 32.0), (0.5, 0.95, 12.0), (0.1, 0.1, 25.0), (0.9, 0.5, 16.0)]),
		// spread-1-foot-10
		([0.0, 98.4808, -17.3648], 60.0, 1.0, [(0.5, 0.05, 31.3), (0.5, 0.3, 47.8), (0.5, 0.95, 124.7), (0.1, 0.1, 26.0), (0.9, 0.5, 41.0)]),
		// spread-1-side-21-fov-30
		([33.9857, 93.3305, -11.5926], 30.0, 1.0, [(0.5, 0.05, 42.0), (0.5, 0.3, 44.0), (0.5, 0.95, 42.0), (0.1, 0.1, 73.2), (0.9, 0.5, 25.0)]),
		// spread-0-4-top-38
		([0.0, -46.9472, -88.2948], 60.0, 0.4, [(0.5, 0.05, 13.0), (0.5, 0.3, 7.0), (0.5, 0.95, 4.0), (0.1, 0.1, 6.0), (0.9, 0.5, 4.0)]),
		// spread-0-25-top-21 and spread-0-1-top-21
		([0.0, -19.0809, -98.1627], 60.0, 0.25, [(0.5, 0.05, 58.0), (0.5, 0.3, 24.0), (0.5, 0.95, 5.0), (0.1, 0.1, 12.0), (0.9, 0.5, 7.0)]),
		([0.0, -19.0809, -98.1627], 60.0, 0.1, [(0.5, 0.05, 30.0), (0.5, 0.3, 11.0), (0.5, 0.95, 2.0), (0.1, 0.1, 5.4), (0.9, 0.5, 3.0)]),
	];
	let mut off = Vec::new();
	for (target, fov, spread, points) in views {
		scene.environment = Environment { effects: vec![PostEffect::SunRays { intensity: 0.1, spread }], ..black.clone() };
		let view = ViewRequest { width: 1440, height: 810, camera: CameraSpec::LookAt { eye: [0.0; 3], target, fov }, background: Background::Sky, bloom: false, ..Default::default() };
		let image = post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba;
		for (x, y, studio) in points {
			let level = image[((y * 810.0) as usize * 1440 + (x * 1440.0) as usize) * 4 + 1] as f32;
			if (level - studio).abs() > 1.0 {
				off.push(format!("Spread {spread}, {fov} degree view towards {target:?}, at ({x}, {y}): {level}, Studio {studio}"));
			}
		}
	}
	assert!(off.is_empty(), "{off:#?}");
}

/// A flat background's colour shows as asked for wherever nothing covers it, whatever the exposure and the post effects make of
/// light: a red block, a green one half see-through and a Neon one in the middle, the corners bare.
#[test]
fn a_flat_background_shows_the_colour_asked_for() {
	let post = Post::new();
	let mut model = ModelBuilder::new("Flat");
	let part = |name: &str, x: f32, color: [u8; 3], material: u32, transparency: f32| PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), size: Vec3::new(3.0, 3.0, 1.0), color, material, transparency, ..Default::default() };
	model.part(&part("Red", -4.0, [200, 40, 40], 272, 0.0));
	model.part(&part("Neon", 0.0, [255; 3], 288, 0.0));
	// (dark enough that its light is under a half too: a pixel hides at least as much as its brightest channel shows, resolve.wgsl fs_background_share.
	// At 200 it hid 0.514, and whether the halves below came out within 2 was up to the last bit of a renderer)
	model.part(&part("Green", 4.0, [40, 150, 40], 272, 0.5));
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let mut draw = |effects: &[PostEffect], exposure: f32, background: Background, supersample: u32, msaa: u32| {
		scene.environment = Environment { effects: effects.to_vec(), exposure_compensation: exposure, ..flat(1.0) };
		let view = ViewRequest { width: 160, height: 96, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -24.0], target: [0.0; 3], fov: 40.0 }, background, supersample, msaa, ..Default::default() };
		post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba
	};
	let field = |far_intensity: f32, near_intensity: f32| PostEffect::DepthOfField { far_intensity, near_intensity, focus_distance: 24.0, in_focus_radius: 2.0 };
	let correction = PostEffect::ColorCorrection { brightness: 0.1, contrast: 0.4, saturation: -0.5, tint: Vec3::new(1.0, 0.8, 0.9) };
	let corners = [0, 159, 95 * 160, 95 * 160 + 159];
	for (effects, exposure) in [
		(vec![], 0.0),
		(vec![], 1.5),
		(vec![], -2.0),
		(vec![correction.clone()], 0.7),
		(vec![PostEffect::Blur { size: 24.0 }], 1.0),
		(vec![PostEffect::Blur { size: 6.0 }, correction.clone()], 0.0),
		(vec![field(0.0, 0.0)], 0.0),
		(vec![field(0.75, 0.0)], 0.0),
		(vec![field(0.4, 1.0), PostEffect::Blur { size: 12.0 }, correction.clone()], 0.5),
	] {
		for color in [[255u8; 3], [128; 3], [51, 102, 204], [2, 0, 1]] {
			for (supersample, msaa) in [(1, 4), (1, 1), (2, 4)] {
				let image = draw(&effects, exposure, Background::Color(color.map(|channel| channel as f32 / 255.0)), supersample, msaa);
				for corner in corners {
					assert_eq!(image[corner * 4..corner * 4 + 4], [color[0], color[1], color[2], 255], "{effects:?}, exposure {exposure}, x{supersample}, {msaa} samples");
				}
			}
		}
	}
	// what covers a pixel whole draws as it does over the same light, and what covers half of it adds half the difference
	let correction = [correction];
	for effects in [&[][..], &correction] {
		let color = [51.0 / 255.0, 102.0 / 255.0, 204.0 / 255.0];
		let shown = draw(effects, 0.7, Background::Color(color), 1, 4);
		let light = draw(effects, 0.7, Background::Light(color), 1, 4);
		let at = |image: &[u8], x: usize| [0, 1, 2].map(|channel| image[(48 * 160 + x) * 4 + channel] as i32);
		// (the view's +X lies on its left)
		let (red, neon, green) = (102, 80, 58);
		assert_eq!(at(&shown, red), at(&light, red));
		assert_eq!(at(&shown, neon), at(&light, neon));
		for channel in 0..3 {
			let bare = at(&shown, 2)[channel] - at(&light, 2)[channel];
			let half = at(&shown, green)[channel] - at(&light, green)[channel];
			assert!((half * 2 - bare).abs() <= 2, "channel {channel}: {half} under the half see-through block, {bare} beside it");
		}
	}
	// black is what it was
	for effects in [&[][..], &correction] {
		assert!(draw(effects, 0.7, Background::Color([0.0; 3]), 1, 4) == draw(effects, 0.7, Background::Light([0.0; 3]), 1, 4));
	}
}

/// A flat background glows nowhere itself, and the glow of what stands before it lies on it as light: white Neon in the middle, the
/// background's own light under the Threshold.
#[test]
fn a_glow_stays_on_a_flat_background() {
	const ACROSS: usize = 320;
	const SCALE: f32 = 1.0098;
	const A: f32 = 2.86323;
	const C: f32 = 1.98625;
	const D: f32 = 2.29460;
	const E: f32 = -0.12587;
	const SHOULDER_X: f32 = 2.1313;
	let post = Post::new();
	let draw = |neon: bool, effects: &[PostEffect], background: Background, supersample: u32| {
		let mut model = ModelBuilder::new("Halo");
		// (without the Neon a part behind the camera, so that nothing is in view)
		let at = if neon { Vec3::ZERO } else { Vec3::Z * -100.0 };
		model.part(&PartSpec { name: "Neon".into(), cframe: Affine3A::from_translation(at), size: Vec3::new(3.0, 3.0, 1.0), color: [255; 3], material: 288, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment = Environment { effects: effects.to_vec(), ..flat(1.0) };
		let view = ViewRequest { width: ACROSS as u32, height: 192, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -24.0], target: [0.0; 3], fov: 40.0 }, background, supersample, ..Default::default() };
		post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba
	};
	// the row through the middle, from past the Neon's edge (16.5 px from the middle) to the view's
	let row = |image: &[u8]| (ACROSS / 2 + 20..ACROSS).map(|x| image[(96 * ACROSS + x) * 4 + 1] as f32).collect::<Vec<_>>();
	let grey = |level: f32| [level / 255.0; 3];
	// with nothing in view the colour is exact, however strong the bloom
	let all = PostEffect::Bloom { intensity: 4.0, size: 56.0, threshold: 0.0 };
	for color in [[255u8; 3], [128; 3], [51, 102, 204], [2, 0, 1]] {
		for supersample in [1, 2] {
			let image = draw(false, std::slice::from_ref(&all), Background::Color(color.map(|channel| channel as f32 / 255.0)), supersample);
			assert!(image.chunks_exact(4).all(|pixel| pixel == [color[0], color[1], color[2], 255]), "{color:?}, x{supersample}");
		}
	}
	// the default tone curve under its shoulder (resolve.wgsl `tonemap`) as a level of 255, and the light that shows as one
	let display = |light: f32| {
		let x = light * SCALE;
		255.0 * (x * x * (A + E * x) / (x * (C * x + D) + 1.0)).sqrt()
	};
	let lit = |level: f32| {
		let (mut low, mut high) = (0.0f32, SHOULDER_X);
		for _ in 0..30 {
			let middle = (low + high) / 2.0;
			if display(middle) < level { low = middle } else { high = middle }
		}
		low
	};
	let bloom = PostEffect::Bloom { intensity: 1.0, size: 56.0, threshold: 0.5 };
	for supersample in [1, 2] {
		let over = |background| row(&draw(true, std::slice::from_ref(&bloom), background, supersample));
		let (black, shown) = (over(Background::Color([0.0; 3])), over(Background::Color(grey(51.0))));
		assert!(black[0] > 60.0, "the Neon glows beside itself: {black:?}");
		// the same glow on the colour's light, and the rest of the colour by the share the glow leaves of it
		let light = 0.2 * 0.2;
		for (x, (glow, shown)) in black.iter().zip(&shown).enumerate() {
			let expected = display(light + lit(*glow)) + (1.0 - glow / 255.0) * (51.0 - display(light));
			assert!((shown - expected).abs() <= 2.0, "x{supersample}, {x} px on: {shown} against {expected}, the glow {glow} over black");
		}
		assert!(shown[0] >= 81.0, "the halo shows on the colour: {shown:?}");
		assert!(shown.windows(2).all(|pair| pair[1] <= pair[0] + 1.0), "it only falls off: {shown:?}");
	}
	// a BlurEffect takes the glow with it and leaves no dark ring
	let blurred = row(&draw(true, &[bloom, PostEffect::Blur { size: 12.0 }], Background::Color(grey(51.0)), 1));
	assert!(blurred[0] >= 81.0 && blurred.iter().all(|&level| level >= 50.0), "{blurred:?}");
}

/// Light that covers nothing hides a flat background by its brightness, as over a transparent one: a white beam of LightEmission 1,
/// half before a part and half before the background, is one band, and a dim one lets the colour through beside the part.
#[test]
fn light_that_covers_nothing_hides_a_flat_background() {
	use crate::scene::beams::Beam;
	let post = Post::new();
	let mut model = ModelBuilder::new("Glow");
	model.part(&PartSpec { name: "Dark".into(), cframe: Affine3A::from_translation(Vec3::new(-4.0, 0.0, 2.0)), size: Vec3::new(8.0, 8.0, 1.0), color: [20; 3], material: 272, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let mut draw = |brightness: f32, effects: &[PostEffect], background: Background| {
		scene.environment = Environment { effects: effects.to_vec(), exposure_compensation: 1.0, ..flat(1.0) };
		scene.beams = vec![Beam {
			path: "Beam".into(),
			referent: rbx_dom_weak::types::Ref::none(),
			attachment0: Affine3A::from_translation(Vec3::X * -7.0),
			attachment1: Affine3A::from_translation(Vec3::X * 7.0),
			color: vec![(0.0, Vec3::ONE), (1.0, Vec3::ONE)],
			transparency: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)],
			brightness,
			light_emission: 1.0,
			light_influence: 0.0,
			texture: None,
			texture_length: 1.0,
			texture_mode: 0,
			texture_speed: 0.0,
			texture_offset: 0.0,
			width0: 4.0,
			width1: 4.0,
			curve_size0: 0.0,
			curve_size1: 0.0,
			segments: 1,
			face_camera: true,
			z_offset: 0.0,
		}];
		let view = ViewRequest { width: 160, height: 96, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -24.0], target: [0.0; 3], fov: 40.0 }, background, supersample: 1, ..Default::default() };
		let image = post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render").0.remove(0).rgba;
		// (the view's +X lies on its left: the beam before the part, beside it, and the bare background)
		[102, 58, 4].map(|x| [0, 1, 2].map(|channel| image[(48 * 160 + x) * 4 + channel] as i32))
	};
	let color = [230.0 / 255.0, 160.0 / 255.0, 224.0 / 255.0];
	let correction = PostEffect::ColorCorrection { brightness: -0.1, contrast: 0.2, saturation: 0.0, tint: Vec3::new(1.0, 0.8, 0.9) };
	for effects in [vec![correction.clone()], vec![correction.clone(), PostEffect::Blur { size: 6.0 }]] {
		let [before, beside, bare] = draw(20.0, &effects, Background::Color(color));
		assert_eq!(bare, [230, 160, 224]);
		for channel in 0..3 {
			assert!((before[channel] - beside[channel]).abs() <= 2, "{effects:?}: {before:?} before the part, {beside:?} beside it");
		}
	}
	let [_, dim, bare] = draw(0.02, &[], Background::Color(color));
	assert!((0..3).all(|channel| dim[channel] >= bare[channel] - 20), "{dim:?} in a dim beam, {bare:?} beside it");
}

/// White Neon plates before black, their corners on the view's pixels (x, y, width, height, degrees they are turned), 40 studs before a camera of 20
/// degrees, under one BloomEffect: the green of every pixel of a view of 644 x 404.
fn neon_plates(renderer: &Renderer, plates: &[[f32; 5]], size: f32, threshold: f32) -> Vec<f32> {
	let stud = 10f32.to_radians().tan() / 202.0 * 40.0;
	let mut model = ModelBuilder::new("Plates");
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::NEG_Z * 41.5), size: Vec3::new(60.0, 40.0, 1.0), color: [0; 3], material: 288, ..Default::default() });
	for &[x, y, width, height, turned] in plates {
		let middle = Vec3::new((x + width * 0.5 - 322.0) * stud, (202.0 - y - height * 0.5) * stud, -40.025);
		let cframe = Affine3A::from_rotation_translation(glam::Quat::from_rotation_z(turned.to_radians()), middle);
		model.part(&PartSpec { name: "Plate".into(), cframe, size: Vec3::new(width * stud, height * stud, 0.05), color: [255; 3], material: 288, ..Default::default() });
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = Environment { brightness: 0.0, ambient: Vec3::ZERO, outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Environment::default() };
	scene.environment.effects = vec![PostEffect::Bloom { intensity: 1.0, size, threshold }];
	let view = ViewRequest { width: 644, height: 404, camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -10.0], fov: 20.0 }, background: Background::Color([0.0; 3]), ..Default::default() };
	let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).expect("a render");
	images[0].rgba.iter().skip(1).step_by(4).map(|&green| f32::from(green)).collect()
}

/// The nine samples of a halving weigh alike, the four beside the middle one 1.5 texels from it and the four across the corners 2
/// (bloom.wgsl fs_down). Single lit pixels at Threshold 0 show each sample, a bar turned 45 degrees what they do together: the green of every
/// pixel from 3 beside the dots on, and of a row across the bar, as recorded with our own automation tool (Roblox Studio 0.751, 644 x 404, quality level
/// 21). With all eight 1.4375 off both ways, which bars along the rows and columns cannot tell from it, the dots are up to 8 levels off (rms
/// 2.5 to 3.5) and the bar 2.
#[test]
fn a_halving_s_nine_samples_lie_as_in_studio() {
	let post = Post::new();
	type Dot = ([usize; 2], usize, &'static [&'static [u8]]);
	let dots: [Dot; 3] = [
		([24, 24], 1, &[
			&[16, 43, 50, 40, 27, 12, 3],
			&[43, 102, 115, 96, 70, 34, 9],
			&[50, 115, 127, 105, 77, 38, 10],
			&[40, 96, 105, 254, 152, 25, 7],
			&[27, 70, 77, 152, 30, 14, 4],
			&[12, 34, 38, 25, 14, 6, 1],
			&[3, 9, 10, 7, 4, 2, 0],
		]),
		([97, 25], 1, &[
			&[0, 0, 0, 0, 0, 0, 0],
			&[0, 3, 7, 15, 25, 23, 8],
			&[0, 7, 21, 41, 65, 60, 23],
			&[0, 15, 41, 254, 171, 93, 38],
			&[0, 25, 65, 172, 131, 121, 54],
			&[0, 23, 60, 93, 121, 111, 48],
			&[0, 8, 23, 38, 54, 48, 18],
		]),
		([408, 24], 4, &[
			&[16, 43, 72, 102, 114, 114, 102, 73, 43, 16],
			&[43, 102, 150, 184, 196, 196, 184, 150, 102, 43],
			&[72, 150, 193, 218, 225, 225, 218, 193, 150, 72],
			&[102, 184, 218, 255, 255, 255, 255, 218, 184, 102],
			&[115, 196, 226, 255, 255, 255, 255, 226, 196, 115],
			&[116, 197, 227, 255, 255, 255, 255, 227, 197, 116],
			&[105, 187, 220, 255, 255, 255, 255, 220, 187, 105],
			&[76, 154, 196, 231, 235, 235, 231, 196, 153, 75],
			&[46, 107, 154, 187, 198, 198, 187, 153, 106, 45],
			&[17, 46, 76, 105, 117, 117, 105, 75, 45, 17],
		]),
	];
	let shown = neon_plates(&post.renderer, &dots.map(|([x, y], side, _)| [x as f32, y as f32, side as f32, side as f32, 0.0]), 8.0, 0.0);
	for ([x, y], _, studio) in dots {
		let off: Vec<f32> = studio.iter().enumerate().flat_map(|(row, levels)| levels.iter().enumerate().map(move |(column, &level)| (row, column, f32::from(level)))).map(|(row, column, level)| shown[(y - 3 + row) * 644 + x - 3 + column] - level).collect();
		let rms = (off.iter().map(|off| off * off).sum::<f32>() / off.len() as f32).sqrt();
		let most = off.iter().fold(0.0, |most: f32, off| most.max(off.abs()));
		println!("the dot at {x}, {y}: {most} levels off at most, rms {rms:.2}");
		assert!(most <= 4.0 && rms < 1.9, "the dot at {x}, {y}: {most} levels off at most, rms {rms:.2}: {off:?}");
	}
	let rows: [(f32, f32, usize, &[u8]); 2] = [
		(8.0, 1.0, 540, &[0, 0, 0, 0, 0, 0, 0, 0, 0, 141, 244, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 242, 141, 66, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
		(24.0, 2.0, 520, &[3, 4, 5, 6, 7, 9, 11, 13, 15, 18, 21, 24, 28, 33, 38, 43, 49, 58, 68, 79, 90, 105, 121, 137, 153, 168, 183, 195, 205, 220, 248, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 248, 220, 208, 195, 182, 169, 153, 137, 120, 104, 91, 78, 66, 57, 49, 43, 37, 32, 28, 24, 21, 18, 15, 13, 11, 9, 7, 6, 5, 4, 3, 3, 2, 2]),
	];
	for (size, threshold, from, studio) in rows {
		let shown = neon_plates(&post.renderer, &[[554.0, 82.0, 14.0, 240.0, -45.0]], size, threshold);
		let off: Vec<f32> = studio.iter().enumerate().map(|(column, &level)| shown[202 * 644 + from + column] - f32::from(level)).collect();
		println!("the bar at Size {size}, Threshold {threshold}: {off:?}");
		assert!(off.iter().all(|off| off.abs() <= 1.0), "the bar at Size {size}, Threshold {threshold}: {off:?}");
	}
}
