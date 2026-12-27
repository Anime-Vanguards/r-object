// parity-page: measured-rules group="A ViewportFrame's LightDirection"
//! Where a ViewportFrame's light comes from when its LightDirection has next to no length, against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api viewport-light-direction/direction.luau, two takes in Edit mode from
//! separate sessions and one on a play test's client, equal at every point used here to 1 of 255; Studio 0.751.0.7511605). Each number is a point of a 240-pixel frame in the first take, of 255.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, UDim, UDim2, Vector3};

/// BackgroundColor3 of the frames, here what is under a frame without one.
const GROUND: [u8; 3] = [60, 70, 90];

/// `frame` over a view of 240 x 240, with the part in its world: the picture.
fn draw(renderer: &Renderer, frame: InstanceBuilder, eye: [f32; 3], part: &PartSpec) -> Vec<u8> {
	let rgb = |[r, g, b]: [u8; 3]| Color3::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
	let whole = UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0));
	let mut model = ModelBuilder::new("View");
	let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
	// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
	let gui = model.child(player, InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)));
	let stand = Affine3A::look_at_rh(Vec3::from(eye), Vec3::ZERO, Vec3::Y).inverse();
	let frame = frame.with_property("Size", whole).with_property("BackgroundColor3", rgb(GROUND)).with_property("BackgroundTransparency", 1.0f32);
	let frame = model.child(gui, frame.with_property("CameraCFrame", cframe(stand)).with_property("CameraFieldOfView", 40.0f32));
	let part = model.part(part);
	model.dom.transfer_within(part, frame);
	let scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest { width: 240, height: 240, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, background: Background::Color(GROUND.map(|value| f32::from(value) / 255.0)), bloom: false, gui_scale: Some(1.0), ..Default::default() };
	renderer.render(&scene, &[view]).unwrap().0.remove(0).rgba
}

fn renderer(name: &str) -> (FixtureState, Renderer) {
	let state = FixtureState::new(name);
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	(state, renderer)
}

fn shows(name: &str, picture: &[u8], points: &[([usize; 2], [u8; 3])]) {
	let drawn: Vec<[u8; 3]> = points.iter().map(|([x, y], _)| picture[(y * 240 + x) * 4..][..3].try_into().unwrap()).collect();
	let near = |a: &[u8; 3], b: &[u8; 3]| (0..3).all(|k| a[k].abs_diff(b[k]) <= 4);
	assert!(drawn.iter().zip(points).all(|(drawn, (_, studio))| near(drawn, studio)), "{name}: r-object {drawn:?}, Studio {points:?}");
}

/// A LightDirection shorter than 0.00316 (its square 1e-5) lights as the default (-1, -1, -1) does, a longer one its own way whatever its
/// length: the left, the front and the top of a turned box.
#[test]
fn a_light_direction_without_a_length_is_the_default_one() {
	let (_state, renderer) = renderer("viewport-light-direction");
	let shade = [64, 44, 28];
	let default = [([95, 165], shade), ([135, 175], [174, 122, 78]), ([120, 140], [184, 128, 83])];
	let behind = default.map(|(at, _)| (at, shade));
	for (direction, studio) in [([0.0; 3], default), ([0.0, 0.0, 0.001], default), ([0.0, 0.0, 0.01], behind), ([0.0, 0.0, 1000.0], behind), ([-1.0; 3], default)] {
		let [x, y, z] = direction;
		let frame = InstanceBuilder::new("ViewportFrame").with_property("LightDirection", Vector3::new(x, y, z));
		let frame = frame.with_property("LightColor", Color3::new(1.0, 1.0, 1.0)).with_property("Ambient", Color3::new(80.0 / 255.0, 80.0 / 255.0, 80.0 / 255.0));
		let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.6, 0.0), Vec3::new(0.0, -1.9, 0.0));
		let part = PartSpec { cframe: turned, size: Vec3::splat(2.4), color: [200, 140, 90], ..Default::default() };
		shows(&format!("{direction:?}"), &draw(&renderer, frame, [0.0, 3.0, 17.0], &part), &studio);
	}
}
