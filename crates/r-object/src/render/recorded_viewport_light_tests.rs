// parity-page: measured-rules group="Light in a ViewportFrame"
//! What a flat face shows in a ViewportFrame of 16 pixels, against a Roblox client at graphics quality level 21 and 1.5 pixels to a pixel
//! (studio-automation ui-draw/vp-ambient, vp-lightcolor, vp-angle, vp-neon, vp-far and vp-far-fog, two takes each).
//! Each value is a face's mean over its picture, of 255. The picture holds even levels alone, and a noise decides between two of them, so
//! a mean says where between the two the light lies.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::{Environment, ViewportLighting};

const SMOOTH: u32 = 272;
const NEON: u32 = 288;
const BLACK: [u8; 3] = [0; 3];

struct Face {
	color: [u8; 3],
	material: u32,
	ambient: [u8; 3],
	light: [u8; 3],
	/// LightDirection
	travels: Vec3,
	/// The camera's distance and its FieldOfView
	view: (f32, f32),
}

const FACE: Face = Face { color: [255; 3], material: SMOOTH, ambient: BLACK, light: BLACK, travels: Vec3::NEG_Z, view: (4.5, 50.0) };

struct Faces {
	// (dropped before the folder its assets are in)
	renderer: Renderer,
	_state: super::fixture_state::FixtureState,
}

impl Faces {
	fn new(name: &str) -> Self {
		let state = super::fixture_state::FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer").with_scene_steps(true), _state: state }
	}

	fn mean(&self, face: &Face, place: Option<&Environment>) -> [f32; 3] {
		let (far, fov) = face.view;
		let side = if fov < 10.0 { (0.1 * far + 1.0).min(2048.0) } else { 8.0 };
		let mut model = ModelBuilder::new("Face");
		model.part(&PartSpec { name: "Face".into(), cframe: Affine3A::from_translation(Vec3::Z * -0.5), size: Vec3::new(side, side, 1.0), color: face.color, material: face.material, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		if let Some(place) = place {
			scene.environment = place.clone();
		}
		let of = |color: [u8; 3]| Vec3::from(color.map(|value| value as f32 / 255.0));
		scene.in_viewport_frame(ViewportLighting { ambient: of(face.ambient), light_color: of(face.light), light_direction: face.travels, sky: None });
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, far], target: [0.0; 3], fov };
		let view = ViewRequest { width: 16, height: 16, camera, background: Background::Frame { color: [0.0, 0.0, 1.0], alpha: 1.0, under: false }, bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(&scene, &[view]).unwrap();
		let shown = |k: usize| images[0].rgba.chunks(4).map(move |pixel| pixel[k]);
		assert!((0..3).flat_map(shown).all(|value| value % 2 == 0 || value == 255), "a level between the picture's own: {:?}", &images[0].rgba[..16]);
		std::array::from_fn(|k| shown(k).map(f32::from).sum::<f32>() / 256.0)
	}

	fn show(&self, faces: impl IntoIterator<Item = (Face, [f32; 3])>, within: f32) {
		let mut wrong = Vec::new();
		for (face, client) in faces {
			let drawn = self.mean(&face, None);
			if drawn.iter().zip(client).any(|(a, b)| (a - b).abs() > within) {
				wrong.push(format!("{:?} in {:?} and {:?} along {}, {} studs away: {drawn:?}, Roblox {client:?}", face.color, face.ambient, face.light, face.travels, face.view.0));
			}
		}
		assert!(wrong.is_empty(), "{}", wrong.join("\n"));
	}
}

/// Ambient alone: √(1.0237 a² c²), the same for a white, a grey and a dark face.
#[test]
fn an_ambient_lights_a_frames_faces() {
	let faces = [
		(255, [0, 255, 0], [2.0, 255.0, 2.0]),
		(255, [37, 218, 3], [38.0, 220.0, 4.0]),
		(255, [90, 165, 118], [91.2, 166.38, 120.0]),
		(255, [157, 98, 75], [158.38, 99.2, 76.0]),
		(255, [222, 33, 18], [224.0, 34.0, 18.0]),
		(163, [0, 255, 0], [2.0, 164.27, 2.0]),
		(163, [37, 218, 3], [24.0, 140.68, 2.0]),
		(163, [90, 165, 118], [58.0, 106.0, 76.0]),
		(163, [157, 98, 75], [102.0, 64.0, 48.0]),
		(163, [222, 33, 18], [144.0, 22.0, 12.0]),
		(40, [0, 255, 0], [2.0, 40.0, 2.0]),
		(40, [37, 218, 3], [6.0, 34.0, 2.0]),
		(40, [90, 165, 118], [14.0, 26.0, 18.02]),
		(40, [157, 98, 75], [24.8, 16.0, 12.0]),
		(40, [222, 33, 18], [35.66, 6.0, 4.0]),
	];
	Faces::new("viewport-ambient").show(faces.map(|(grey, ambient, shows)| (Face { color: [grey; 3], ambient, ..FACE }, shows)), 0.3);
}

/// LightColor alone at 60 degrees, and one light turned from straight on to past the face's edge: the same share as the Ambient's, by the
/// cosine, with the world's own highlight.
#[test]
fn a_light_color_lights_a_frames_faces_by_its_angle() {
	let along = |degrees: f32| Vec3::new(-degrees.to_radians().sin(), 0.0, -degrees.to_radians().cos());
	let coloured = [
		(255, [0, 255, 0], [2.0, 183.12, 2.0]),
		(255, [90, 165, 118], [64.2, 118.34, 84.44]),
		(255, [157, 98, 75], [112.5, 70.12, 54.0]),
		(163, [37, 218, 3], [17.48, 100.68, 2.0]),
		(163, [90, 165, 118], [42.01, 76.31, 54.34]),
		(163, [222, 33, 18], [102.61, 15.91, 8.0]),
		(40, [37, 218, 3], [4.86, 28.69, 2.0]),
		(40, [157, 98, 75], [20.62, 12.92, 10.09]),
		(40, [222, 33, 18], [29.16, 4.34, 2.49]),
	];
	let turned = [
		(0, 0.0, [84.81, 46.54, 19.92]),
		(0, 15.5, [74.38, 40.81, 17.55]),
		(0, 30.0, [50.82, 27.84, 12.05]),
		(0, 70.0, [11.55, 6.34, 2.97]),
		(0, 92.5, [2.0, 2.0, 2.0]),
		(40, 0.0, [94.41, 51.79, 22.24]),
		(40, 48.5, [42.57, 23.48, 10.01]),
		(163, 0.0, [186.24, 102.14, 43.8]),
		(163, 30.0, [163.45, 89.77, 38.22]),
		(163, 70.0, [96.85, 53.77, 22.62]),
		(163, 85.5, [46.01, 26.0, 10.96]),
		(255, 0.0, [255.0, 149.48, 64.0]),
		(255, 30.0, [245.92, 135.25, 57.99]),
		(255, 48.5, [211.69, 116.41, 50.05]),
		(255, 92.5, [2.0, 2.0, 2.0]),
	];
	let faces = coloured.map(|(grey, light, shows)| (Face { color: [grey; 3], light, travels: along(60.0), ..FACE }, shows));
	let turned = turned.map(|(grey, turn, shows)| (Face { color: [grey; 3], light: [255, 140, 60], travels: along(turn), ..FACE }, shows));
	Faces::new("viewport-light-color").show(faces.into_iter().chain(turned), 0.6);
}

/// Neon gives off 13.29 c⁴ whatever the light, about half of what it does in the world.
#[test]
fn neon_in_a_frame_gives_off_about_half() {
	let faces = [
		([37, 218, 3], [20.0, 255.0, 2.0]),
		([73, 182, 255], [76.0, 255.0, 255.0]),
		([90, 165, 118], [116.0, 255.0, 198.73]),
		([120, 135, 72], [206.0, 255.0, 74.0]),
		([157, 98, 75], [255.0, 137.8, 80.0]),
		([222, 33, 18], [255.0, 16.0, 4.45]),
	];
	Faces::new("viewport-neon").show(faces.map(|(color, shows)| (Face { color, material: NEON, ..FACE }, shows)), 0.3);
}

/// The default fog lies in every frame, and Lighting's own doesn't: a face 4 to 12,000 studs from the camera goes towards a light of
/// 0.75, and a red fog in the place that ends at 1,000 studs changes nothing.
#[test]
fn the_default_fog_lies_in_every_frame() {
	let far = |k: i32| (4.0 * 2f32.powf(k as f32 / 11.0), 5.0);
	let black = [(0, 2.0), (24, 4.0), (48, 8.0), (64, 12.0), (80, 20.0), (96, 34.0), (112, 56.0), (127, 88.0)];
	let orange = [(0, [202.0, 129.94, 32.0]), (64, [202.0, 130.0, 34.0]), (80, [202.0, 130.0, 38.0]), (96, [202.0, 132.0, 46.0]), (112, [204.0, 136.42, 64.0]), (127, [206.0, 148.0, 92.05])];
	let neon = [(0, [142.4, 36.0, 2.0]), (48, [142.93, 36.0, 8.0]), (80, [144.0, 40.69, 20.0]), (96, [145.78, 48.12, 34.0]), (112, [149.24, 66.0, 56.0]), (127, [158.0, 94.0, 88.0])];
	let faces = Faces::new("viewport-fog");
	let black = black.map(|(k, shows)| (Face { color: BLACK, view: far(k), ..FACE }, [shows; 3]));
	let orange = orange.map(|(k, shows)| (Face { color: [255, 163, 40], ambient: [200; 3], view: far(k), ..FACE }, shows));
	let neon = neon.map(|(k, shows)| (Face { color: [100, 50, 0], material: NEON, view: far(k), ..FACE }, shows));
	faces.show(black.into_iter().chain(orange).chain(neon), 0.3);
	let red = Environment { fog_color: Vec3::X, fog_start: 10.0, fog_end: 1000.0, ..Default::default() };
	let face = Face { color: BLACK, view: far(96), ..FACE };
	assert_eq!(faces.mean(&face, Some(&red)), faces.mean(&face, None), "in a place with a red fog");
}
