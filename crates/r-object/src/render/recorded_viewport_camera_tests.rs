// parity-page: measured-rules group="The view a ViewportFrame keeps"
//! The view a ViewportFrame draws through without its CurrentCamera, as a file leaves it, against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api viewport-camera/make-saved.luau, in Edit mode and on a play test's client
//! in another session, the same in both; Studio 0.751.0.7511605). The frames have here what Studio saved of them.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, UDim, UDim2};

/// Where a turned block of 4 studs shows in a frame of 200 pixels: the first and last pixel across and down that aren't background.
fn block(renderer: &Renderer, at: Vec3, camera: Option<f32>, fov: Option<f32>) -> [usize; 4] {
	let mut model = ModelBuilder::new("View");
	let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
	// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
	let gui = model.child(player, InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)));
	let mut frame = InstanceBuilder::new("ViewportFrame").with_property("Size", UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0))).with_property("BorderSizePixel", 0i32).with_property("BackgroundTransparency", 1.0f32);
	if let Some(back) = camera {
		frame = frame.with_property("CameraCFrame", cframe(Affine3A::from_translation(Vec3::Z * back)));
	}
	if let Some(fov) = fov {
		frame = frame.with_property("CameraFieldOfView", fov);
	}
	let frame = model.child(gui, frame.with_property("BackgroundColor3", Color3::new(0.0, 0.0, 1.0)));
	let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.4, 0.6, 0.0), at);
	let part = model.part(&PartSpec { cframe: turned, size: Vec3::splat(4.0), color: [255, 150, 40], material: 272, ..Default::default() });
	model.dom.transfer_within(part, frame);
	let scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest { width: 200, height: 200, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, gui_scale: Some(1.0), ..Default::default() };
	let picture = renderer.render(&scene, &[view]).unwrap().0.remove(0).rgba;
	let shown: Vec<[usize; 2]> = (0..200 * 200).filter(|&pixel| picture[pixel * 4] > 50).map(|pixel| [pixel % 200, pixel / 200]).collect();
	assert!(!shown.is_empty(), "no block");
	let ends = |axis: usize| [shown.iter().map(|pixel| pixel[axis]).min().unwrap(), shown.iter().map(|pixel| pixel[axis]).max().unwrap()];
	let ([left, right], [top, bottom]) = (ends(0), ends(1));
	[left, right, top, bottom]
}

/// CameraFieldOfView is in radians in a file: 40, 70 and 100 degrees, and what a frame that never had a camera saves, a view from the origin
/// along -Z of 70 degrees. One that keeps nothing, or the 0 of an r-engine recording whatever CFrame it keeps, has that view too, and a
/// recording's degrees stay degrees.
#[test]
fn a_viewport_frame_keeps_its_field_of_view_in_radians() {
	let state = FixtureState::new("viewport-camera");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let ahead = Vec3::Z * -12.0;
	let (narrow, plain, wide) = ([34, 170, 41, 177], [66, 137, 69, 140], [80, 121, 82, 123]);
	for (name, at, camera, fov, studio) in [
		("40 degrees", Vec3::ZERO, Some(12.0), Some(0.6981317), narrow),
		("70 degrees", Vec3::ZERO, Some(12.0), Some(1.2217306), plain),
		("100 degrees", Vec3::ZERO, Some(12.0), Some(1.7453293), wide),
		("no camera", ahead, Some(0.0), Some(1.2217306), plain),
		("nothing kept", ahead, None, None, plain),
		("a recording without a camera", ahead, Some(12.0), Some(0.0), plain),
		("a recording of 40 degrees", Vec3::ZERO, Some(12.0), Some(40.0), narrow),
	] {
		let shown = block(&renderer, at, camera, fov);
		assert!(shown.iter().zip(studio).all(|(shown, studio)| shown.abs_diff(studio) <= 2), "{name}: the block at {shown:?}, Studio {studio:?}");
	}
}
