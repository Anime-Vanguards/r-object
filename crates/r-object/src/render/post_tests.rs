//! BlurEffect and SunRaysEffect (notes/render.md "Post effects") against recordings maintainers made with our own automation
//! tool (studio-automation) of Roblox Studio 0.751 at graphics quality level 21, 1644 x 1116. The blur, on a line and a square
//! under a flat Ambient alone (automation/rules/post: 2026-12-18-mxtk53nq, 2026-12-19-mxu3w2tm, 2026-12-19-mxu3yymh): a 4 px
//! line keeps 0.605 of its shown light at Size 24, and 3 px past a white square's edge Size 4 shows 10.8 of 255. The rays of a
//! sun 40 degrees up over a black sky, from views on and off its axis (automation/rules/rays: 2026-12-19-mxu3w2tm,
//! 2026-12-19-mxu3yymh) and past the view's edge (automation/obj-light/rays-off: take-1, take-2).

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

/// A sun off the view's axis gives rays of its angle's cosine beside it, whatever the field of view, and a sun past the
/// view's edge fades further by the angle from it to the nearest point of the view's border. Recorded with our own
/// automation tool (studio-automation) of Roblox Studio 0.751 at graphics quality level 21, 1644 x 1116: SunRaysEffect at
/// Spread 1 over a black sky, the sun 40 degrees up, read as the Intensity at which a sun on the view's axis shows the same
/// level the same angle away. Beside a sun 30 degrees off the axis 0.866-0.872 through 50 and 90 degree views alike
/// (automation/rules/rays, OBJ-RULES; r-object's earlier exp(-0.09 r²) of the sun's distance in half heights gave 0.871
/// and 0.970). At the view's edge nearest a sun 40 to 52 degrees off a 50 degree view's axis and 62 to 75 off a 90 degree
/// one (automation/obj-light/rays-off, two takes that agree to the pixel): the values below; 40 degrees off a 50 degree
/// view, 0.11 half heights past its edge, is the cosine itself (0.765, also OBJ-RULES's off40-fov50).
#[test]
fn sun_rays_fade_by_the_sun_s_angle_from_the_view_s_axis() {
	// a sun 40 degrees up (its rays' daytime colour) and a view turned from it by `degrees` sideways
	let sun = Vec3::new(0.0, 40f32.to_radians().sin(), -40f32.to_radians().cos());
	let fade = |degrees: f32, fov: f32| {
		let across = sun.cross(Vec3::X).normalize();
		let target = glam::Quat::from_axis_angle(across, degrees.to_radians()) * sun * 10.0;
		let placed = CameraSpec::LookAt { eye: [0.0, 0.0, 0.0], target: target.into(), fov }.place(None, 1644, 1116);
		let aspect = 1644.0 / 1116.0;
		let uniform = super::post::sun_rays_uniform((0.05, 1.0), sun, placed.view_projection(aspect), placed.ray_unprojection(aspect), aspect).expect("rays");
		// screen.z, after the 16 floats of the rays and the 4 of the sun
		let floats: &[f32] = bytemuck::cast_slice(bytemuck::bytes_of(&uniform));
		floats[22]
	};
	for fov in [50.0f32, 90.0] {
		let faded = fade(30.0, fov);
		assert!((faded - 0.869).abs() < 0.005, "the sun 30 degrees off a {fov} degree view's axis: fade {faded}, Studio 0.866-0.872");
	}
	// (degrees off the axis, field of view, Studio's fade at the view's edge nearest the sun)
	for (degrees, fov, studio) in [(40.0f32, 50.0f32, 0.765f32), (42.0, 50.0, 0.741), (45.0, 50.0, 0.696), (48.0, 50.0, 0.637), (52.0, 50.0, 0.558), (62.0, 90.0, 0.468), (66.0, 90.0, 0.398), (70.0, 90.0, 0.322), (75.0, 90.0, 0.225)] {
		let faded = fade(degrees, fov);
		assert!((faded - studio).abs() < 0.01, "the sun {degrees} degrees off a {fov} degree view's axis, past its edge: fade {faded}, Studio {studio}");
	}
}
