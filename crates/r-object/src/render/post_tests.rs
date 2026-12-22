//! BlurEffect and SunRaysEffect (notes/render.md "Post effects") against recordings maintainers made with our own automation
//! tool (studio-automation) of Roblox Studio 0.751 at graphics quality level 21, 1644 x 1116. The blur, on a line and a square
//! under a flat Ambient alone (automation/rules/post: 2026-12-18-mxtk53nq, 2026-12-19-mxu3w2tm, 2026-12-19-mxu3yymh): a 4 px
//! line keeps 0.605 of its shown light at Size 24, and 3 px past a white square's edge Size 4 shows 10.8 of 255. The rays of a
//! sun 40 degrees up over a black sky, from views on and off its axis (automation/rules/rays: 2026-12-19-mxu3w2tm,
//! 2026-12-19-mxu3yymh) and past the view's edge (3d-light/lane-rays-low-*).

use super::*;
use crate::scene::Environment;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::PostEffect;

struct Post {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Post {
	fn new() -> Self {
		static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
		let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		let state = std::env::temp_dir().join(format!("r-object-post-test-{}-{id}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	/// `scene` from `camera` at the fixture's 1644 x 1116, the red channel of every pixel (0-255).
	fn draw(&self, scene: &Scene, camera: CameraSpec) -> (Vec<f32>, camera::Camera) {
		let view = ViewRequest { width: 1644, height: 1116, camera, background: Background::Sky, ..Default::default() };
		let (images, _) = self.renderer.render(scene, std::slice::from_ref(&view)).expect("a render");
		let placed = view.camera.place(None, view.width, view.height);
		(images[0].rgba.iter().step_by(4).map(|&red| red as f32).collect(), placed)
	}
}

impl Drop for Post {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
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

/// BlurEffect's width, reach and share by Size in the view they were recorded in (post::BLUR_HEIGHT); the largest of two
/// Sizes counts, and Size 0 is no blur.
#[test]
fn a_blur_is_as_wide_as_its_size_says() {
	let blur = |sizes: &[f32]| super::post::blur(&sizes.iter().map(|&size| PostEffect::Blur { size }).collect::<Vec<_>>(), 1620);
	let near = |size: f32, sigma: f32, share: f32| {
		let drawn = blur(&[size]).expect("a blur");
		assert!((drawn.sigma - sigma).abs() < 0.01 && (drawn.share - share).abs() < 1e-3 && drawn.reach == 60.0, "Size {size}: {drawn:?}");
	};
	near(1.0, 6.4, 1.0 / 12.0);
	near(4.0, 6.4, 1.0 / 3.0);
	near(8.0, 6.4, 2.0 / 3.0);
	near(12.0, 9.0, 1.0);
	near(24.0, 18.0, 1.0);
	near(56.0, 42.0, 1.0);
	assert_eq!(blur(&[8.0, 24.0]), blur(&[24.0]));
	assert_eq!(blur(&[0.0]), None);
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
			let uniform = super::post::sun_rays_uniform((0.05, 1.0), sun, placed.view_projection(aspect), placed.ray_unprojection(aspect), 1116).expect("rays");
			bytemuck::cast_slice::<u8, f32>(bytemuck::bytes_of(&uniform))[25]
		};
		let fade = green(&placed) / green(&ahead);
		assert!((fade - 0.869).abs() < 0.005, "the sun 30 degrees off a {fov} degree view's axis: fade {fade}, Studio 0.866-0.872");
	}
}

/// The rays of a sun past the view's edge, as Studio shows them. Recorded with our own automation tool (studio-automation) of
/// Roblox Studio 0.751 (3d-light/lane-rays-low-*, two takes each): SunRaysEffect at Intensity 0.1 over a black sky, the sun 40
/// degrees up, 2880 x 1620, the green level of 13 x 13 pixels. Every point lies within 1 of Studio's. r-object had drawn
/// nothing from 52 degrees past the edge and half of Studio's rays at 38.
#[test]
fn the_rays_of_a_sun_past_the_view_s_edge_are_as_strong_as_studio_s() {
	let post = Post::new();
	let image = post.state.join("black.png");
	crate::output::write_png(&image, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
	let face = format!("file:///{}", image.display().to_string().replace('\\', "/"));
	let sky = crate::scene::environment::Sky { skybox: std::array::from_fn(|_| face.clone()), celestial_bodies_shown: false, star_count: 0, ..Default::default() };
	// the sun 40 degrees up at noon
	let black = Environment { clock_time: 12.0, geographic_latitude: -26.5, sky: Some(sky), ..flat(0.0) };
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

/// How far the light of what lies beside a Neon plate glows into it: a red 4 x 0.2 x 4 Neon plate on a green floor under the sun
/// alone (ClockTime 14.5, Brightness 3), from 14 studs up in a 1004 x 624 view. The green levels down the picture's middle column,
/// from the plate's far edge in and up to its near edge, read from Studio 0.751.0.7511598 in Edit mode at quality level 21 through
/// its public API. With every channel weighed by a texel's brightest one (bloom.wgsl `weights`) they were 2 to 5 levels higher.
#[test]
fn what_lies_beside_neon_glows_into_it_as_the_clients() {
	let post = Post::new();
	let mut model = ModelBuilder::new("Glow");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(64.0, 1.0, 64.0), color: [0, 255, 0], material: 272, ..Default::default() });
	model.part(&PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(Vec3::Y * 0.1), size: Vec3::new(4.0, 0.2, 4.0), color: [255, 0, 0], material: 288, cast_shadow: false, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = Environment { clock_time: 14.5, geographic_latitude: 38.0, brightness: 3.0, shadow_softness: 0.2, global_shadows: true, ..flat(0.0) };
	let camera = CameraSpec::LookAt { eye: [0.0, 14.0, 3.0], target: [0.0; 3], fov: 55.2483 };
	let view = ViewRequest { width: 1004, height: 624, camera, background: Background::Color([0.0; 3]), ..Default::default() };
	let (images, _) = post.renderer.render(&scene, std::slice::from_ref(&view)).expect("a render");
	let green = |rows: [usize; 6]| rows.map(|row| images[0].rgba[(row * 1004 + 502) * 4 + 1]);
	let (far, near) = (green([230, 231, 232, 233, 234, 235]), green([390, 391, 392, 393, 394, 395]));
	let off = |shown: [u8; 6], client: [u8; 6]| shown.iter().zip(client).map(|(shown, client)| shown.abs_diff(client)).max().unwrap();
	assert!(off(far, [63, 64, 36, 19, 18, 17]) <= 2 && off(near, [9, 12, 14, 33, 63, 64]) <= 2, "far edge {far:?}, near edge {near:?}");
}
