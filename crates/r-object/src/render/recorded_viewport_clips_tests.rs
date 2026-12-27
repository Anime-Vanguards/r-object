// parity-page: measured-rules group="What cuts a ViewportFrame"
//! What of a ViewportFrame's world shows where the objects that hold it cut it, against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api viewport-clips: clips.luau, bars.luau and global.luau, two takes each in Edit
//! mode from separate sessions and one on a play test's client, equal at every point used here; Studio 0.751.0.7511605). Each number is a
//! point of a cell in the first take, of 255.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, Ref, UDim, UDim2};

/// The holders and the frames here have no background (r-interface draws and cuts those), so this shows where nothing else does.
const UNDER: [u8; 3] = [46; 3];
/// Two sides of the box in the frame, and the ball.
const TOP: [u8; 3] = [182, 128, 82];
const SIDE: [u8; 3] = [158, 111, 72];
const BALL: [u8; 3] = [238; 3];

fn pixels(x: i32, y: i32) -> UDim2 {
	UDim2::new(UDim::new(0.0, x), UDim::new(0.0, y))
}

/// An object at `place` (x, y, width, height), without a background.
fn object(class: &str, [x, y, width, height]: [i32; 4]) -> InstanceBuilder {
	InstanceBuilder::new(class).with_property("Position", pixels(x, y)).with_property("Size", pixels(width, height)).with_property("BackgroundTransparency", 1.0f32).with_property("BorderSizePixel", 0i32)
}

/// What cuts a ViewportFrame: Frames and buttons with ClipsDescendants, one within another, a ScrollingFrame to what its bars leave, a
/// CanvasGroup but not under ZIndexBehavior Global.
#[test]
fn what_holds_a_viewport_frame_cuts_its_world() {
	super::plain_frames::draw();
	let state = FixtureState::new("viewport-clips");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	// (a point of a cell, from the cell's corner, is `CELL` further in here)
	const CELL: i32 = 60;
	let draw = |holders: Vec<InstanceBuilder>, place: [i32; 4], global: bool, at: &[[i32; 2]]| -> Vec<[u8; 3]> {
		let rgb = |level: [u8; 3]| Color3::new(f32::from(level[0]) / 255.0, f32::from(level[1]) / 255.0, f32::from(level[2]) / 255.0);
		let mut model = ModelBuilder::new("View");
		let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
		let gui = model.child(player, InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)).with_property("ZIndexBehavior", Enum::from_u32(u32::from(!global))));
		model.child(gui, object("Frame", [0, 0, 320, 400]).with_property("BackgroundTransparency", 0.0f32).with_property("BackgroundColor3", rgb(UNDER)));
		let cell = model.child(gui, object("Frame", [CELL, CELL, 240, 240]));
		let holder = holders.into_iter().fold(cell, |parent, holder| model.child(parent, holder));
		let stand = Affine3A::look_at_rh(Vec3::new(0.0, 3.0, 14.0), Vec3::ZERO, Vec3::Y).inverse();
		let frame = object("ViewportFrame", place).with_property("Ambient", rgb([200; 3])).with_property("LightColor", rgb([140; 3])).with_property("CameraCFrame", cframe(stand)).with_property("CameraFieldOfView", 40.0f32.to_radians());
		let frame = model.child(holder, frame);
		let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.6, 0.0), Vec3::new(-2.0, 0.6, 0.0));
		let parts: Vec<Ref> = [
			PartSpec { cframe: turned, size: Vec3::splat(4.0), color: [200, 140, 90], ..Default::default() },
			PartSpec { cframe: Affine3A::from_translation(Vec3::new(-3.0, -3.4, 1.0)), size: Vec3::splat(2.0), color: [255; 3], shape: Some(0), ..Default::default() },
		]
		.iter()
		.map(|part| model.part(part))
		.collect();
		for part in parts {
			model.dom.transfer_within(part, frame);
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let view = ViewRequest { width: 320, height: 400, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, bloom: false, gui_scale: Some(1.0), ..Default::default() };
		let (images, _) = renderer.render(&scene, &[view]).unwrap();
		at.iter().map(|[x, y]| images[0].rgba[((y + CELL) * 320 + x + CELL) as usize * 4..][..3].try_into().unwrap()).collect()
	};
	let clips = |class: &str, place: [i32; 4]| object(class, place).with_property("ClipsDescendants", true);
	// (r-interface scrolls the canvas: here the frame lies where CanvasPosition leaves it)
	let scroll = |canvas: [i32; 2], bars: i32| object("ScrollingFrame", [20, 20, 200, 200]).with_property("CanvasSize", pixels(canvas[0], canvas[1])).with_property("ScrollBarThickness", bars);
	let whole = [20, 20, 200, 200];
	for (name, holders, place, global, points) in [
		("a clipping Frame", vec![clips("Frame", whole)], [-60, 50, 180, 180], false, vec![([40, 150], TOP), ([10, 150], UNDER)]),
		("a clipping TextButton", vec![clips("TextButton", whole)], [-60, 50, 180, 180], false, vec![([40, 150], TOP), ([10, 150], UNDER)]),
		("one in another", vec![clips("Frame", whole), clips("Frame", [60, 60, 200, 200])], [-60, 50, 180, 180], false, vec![([100, 190], TOP), ([70, 190], UNDER)]),
		("a ScrollingFrame", vec![scroll([200, 500], 0)], [20, -40, 180, 180], false, vec![([90, 60], TOP), ([75, 120], BALL), ([90, 8], UNDER)]),
		("a ScrollingFrame with bars", vec![scroll([500, 500], 12)], [100, 40, 240, 240], false, vec![([150, 150], SIDE), ([190, 190], TOP), ([204, 150], TOP), ([214, 150], UNDER), ([150, 206], SIDE), ([150, 214], UNDER)]),
		("a ScrollingFrame that doesn't clip", vec![scroll([200, 500], 0).with_property("ClipsDescendants", false)], [20, -40, 180, 180], false, vec![([90, 60], TOP), ([75, 120], BALL), ([105, 15], TOP)]),
		("a CanvasGroup", vec![object("CanvasGroup", whole)], [-60, 50, 180, 180], false, vec![([40, 150], TOP), ([10, 150], UNDER)]),
		("a CanvasGroup under Global", vec![object("CanvasGroup", [0, 0, 240, 240])], [-60, 50, 200, 200], true, vec![([20, 150], TOP), ([-10, 150], TOP)]),
	] {
		let at: Vec<[i32; 2]> = points.iter().map(|point| point.0).collect();
		let drawn = draw(holders, place, global, &at);
		let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).any(|k| a[k].abs_diff(b[k]) > 4);
		assert!(!drawn.iter().zip(&points).any(|(drawn, (_, studio))| far(drawn, studio)), "{name}\nr-object {drawn:?}\nStudio   {points:?}");
	}
}
