// parity-page: measured-rules group="Adornments in a ViewportFrame"
//! What a ViewportFrame's world shows of adornments, against an unmodified Studio, recorded through its documented scripting API and screen captures (studio-public-api
//! viewport-adornments/adornments.luau, two takes in Edit mode from separate sessions and one on a play test's client, equal at every point used here to 1 of 255;
//! Studio 0.751.0.7511605). Each number is a point of a 240-pixel frame in the first take, of 255.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, UDim, UDim2, Variant, Vector3};

/// BackgroundColor3 of the frames, here what is under a frame without one.
const GROUND: [u8; 3] = [60, 70, 90];

/// `frame` over a view of 240 x 240, with the parts, their adornments under them: the picture.
fn draw(renderer: &Renderer, frame: InstanceBuilder, eye: [f32; 3], parts: Vec<(PartSpec, Option<InstanceBuilder>)>) -> Vec<u8> {
	draw_filled(renderer, frame, eye, |model, frame| {
		for (part, adornment) in parts {
			let part = model.part(&part);
			if let Some(adornment) = adornment {
				model.child(part, adornment.with_property("Adornee", Variant::Ref(part)));
			}
			model.dom.transfer_within(part, frame);
		}
	})
}

/// [`draw`] with what `fill` puts into the frame.
fn draw_filled(renderer: &Renderer, frame: InstanceBuilder, eye: [f32; 3], fill: impl FnOnce(&mut ModelBuilder, rbx_dom_weak::types::Ref)) -> Vec<u8> {
	let rgb = |[r, g, b]: [u8; 3]| Color3::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
	let whole = UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0));
	let mut model = ModelBuilder::new("View");
	let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
	// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
	let gui = model.child(player, InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)));
	// (what is under the frame is on the screen: a view's own background goes through the tone curve)
	model.child(gui, InstanceBuilder::new("Frame").with_property("Size", whole).with_property("BorderSizePixel", 0i32).with_property("BackgroundColor3", rgb(GROUND)));
	let stand = Affine3A::look_at_rh(Vec3::from(eye), Vec3::ZERO, Vec3::Y).inverse();
	let frame = frame.with_property("Size", whole).with_property("BackgroundColor3", rgb(GROUND)).with_property("BackgroundTransparency", 1.0f32);
	let frame = model.child(gui, frame.with_property("CameraCFrame", cframe(stand)).with_property("CameraFieldOfView", 40.0f32));
	fill(&mut model, frame);
	let scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest { width: 240, height: 240, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, bloom: false, gui_scale: Some(1.0), ..Default::default() };
	renderer.render(&scene, &[view]).unwrap().0.remove(0).rgba
}

fn renderer(name: &str) -> (FixtureState, Renderer) {
	super::plain_frames::draw();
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

/// None of them draws, on the part or beside it, and a Visible attachment doesn't either.
#[test]
fn a_viewport_frames_world_draws_no_adornments() {
	let (_state, renderer) = renderer("viewport-adornments");
	let red = Color3::new(1.0, 0.0, 0.0);
	// the box's front, also where the attachment's sphere would be, and what is beside it
	let studio = [[125, 65], [65, 95], [170, 155]].map(|at| (at, GROUND)).into_iter().chain([[140, 125], [155, 140], [157, 147]].map(|at| (at, [202; 3]))).collect::<Vec<_>>();
	let new = |class: &str| InstanceBuilder::new(class).with_property("Color3", red);
	let handle = |class: &str| new(class).with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Z * 2.5)));
	for (name, adornment) in [
		("SelectionBox", new("SelectionBox").with_property("LineThickness", 0.2f32).with_property("SurfaceTransparency", 0.5f32)),
		("SelectionSphere", new("SelectionSphere").with_property("SurfaceTransparency", 0.5f32)),
		("SurfaceSelection", new("SurfaceSelection").with_property("TargetSurface", Enum::from_u32(2))),
		("BoxHandleAdornment", handle("BoxHandleAdornment").with_property("Size", Vector3::new(2.0, 2.0, 2.0))),
		("SphereHandleAdornment", handle("SphereHandleAdornment").with_property("Radius", 1.2f32)),
		("CylinderHandleAdornment", handle("CylinderHandleAdornment").with_property("Radius", 1.0f32).with_property("Height", 2.0f32)),
		("ConeHandleAdornment", handle("ConeHandleAdornment").with_property("Radius", 1.0f32).with_property("Height", 3.0f32)),
		("LineHandleAdornment", handle("LineHandleAdornment").with_property("Length", 4.0f32).with_property("Thickness", 20.0f32)),
		("Attachment", InstanceBuilder::new("Attachment").with_property("Visible", true).with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Z * 2.5)))),
	] {
		let frame = InstanceBuilder::new("ViewportFrame").with_property("Ambient", Color3::new(120.0 / 255.0, 120.0 / 255.0, 120.0 / 255.0)).with_property("LightColor", Color3::new(200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0));
		let turned = Affine3A::from_quat(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.6, 0.0));
		let part = PartSpec { cframe: turned, size: Vec3::splat(3.0), color: [255; 3], ..Default::default() };
		shows(name, &draw(&renderer, frame, [0.0, 3.0, 14.0], vec![(part, Some(adornment))]), &studio);
	}
}

/// No visible constraint draws in a frame, in a WorldModel there either (parity-inbox-154 "frames", an unmodified client through our own
/// automation tool, two sessions with the same pixels; the frames there are 144 pixels, so their points are scaled). The small blocks at its
/// ends show.
#[test]
fn a_viewport_frames_world_draws_no_constraints() {
	let (_state, renderer) = renderer("viewport-constraints");
	let number = |name: &'static str, value: f32| (name, value);
	let classes = [
		("RopeConstraint", vec![number("Length", 4.0), number("Thickness", 0.4)]),
		("RodConstraint", vec![number("Thickness", 0.5)]),
		("SpringConstraint", vec![number("Radius", 0.6), number("Coils", 4.0), number("Thickness", 0.2)]),
		("HingeConstraint", vec![number("Radius", 0.35)]),
		("BallSocketConstraint", vec![number("Radius", 0.6)]),
		("PrismaticConstraint", vec![number("Size", 0.2)]),
		("CylindricalConstraint", vec![number("Size", 0.4)]),
		("RigidConstraint", vec![]),
	];
	for (class, values) in classes {
		for in_world_model in [false, true] {
			let frame = InstanceBuilder::new("ViewportFrame").with_property("Ambient", Color3::new(1.0, 1.0, 1.0)).with_property("LightColor", Color3::new(0.0, 0.0, 0.0));
			let picture = draw_filled(&renderer, frame, [0.0, 0.0, 8.0], |model, frame| {
				let held = if in_world_model { model.child(frame, InstanceBuilder::new("WorldModel")) } else { frame };
				let ends = [-1.5f32, 1.5].map(|x| {
					let block = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(x, 0.9, 0.0)), size: Vec3::splat(0.5), color: [200; 3], ..Default::default() });
					let end = model.child(block, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Y * -0.9))));
					model.dom.transfer_within(block, held);
					end
				});
				let mut constraint = InstanceBuilder::new(class).with_property("Visible", true).with_property("Attachment0", Variant::Ref(ends[0])).with_property("Attachment1", Variant::Ref(ends[1]));
				for &(name, value) in &values {
					constraint = constraint.with_property(name, value);
				}
				model.child(held, constraint);
			});
			// the blocks, then where the pieces would be: at the attachments, between them, down the rope
			let blocks = [[57, 82], [182, 82]].map(|at| (at, [202; 3]));
			let bare = [[57, 120], [182, 120], [120, 120], [90, 120], [120, 165], [75, 105]].map(|at| (at, GROUND));
			shows(class, &picture, &blocks.into_iter().chain(bare).collect::<Vec<_>>());
		}
	}
}

/// A scene that was given a ViewportFrame's lighting by hand is drawn without them too.
#[test]
fn a_scene_lit_as_a_viewport_frame_draws_no_adornments() {
	use crate::scene::environment::{Environment, ViewportLighting};
	let (_state, renderer) = renderer("viewport-adornments-by-hand");
	let picture = |adorned: bool| {
		let mut model = ModelBuilder::new("Adorned");
		let part = model.part(&PartSpec { size: Vec3::splat(3.0), color: [255; 3], ..Default::default() });
		if adorned {
			model.child(part, InstanceBuilder::new("SelectionBox").with_property("LineThickness", 0.2f32).with_property("Adornee", Variant::Ref(part)));
			model.child(part, InstanceBuilder::new("Attachment").with_property("Visible", true).with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Y * 2.5))));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment = Environment::viewport_frame(ViewportLighting { ambient: Vec3::ONE, light_color: Vec3::ONE, light_direction: Vec3::NEG_Y, sky: None });
		assert_eq!((scene.parts.len() > 1, scene.has_more_than_parts()), (adorned, adorned));
		let view = ViewRequest { width: 120, height: 120, camera: CameraSpec::LookAt { eye: [0.0, 3.0, -14.0], target: [0.0; 3], fov: 40.0 }, bloom: false, ..Default::default() };
		renderer.render(&scene, &[view]).unwrap().0.remove(0).rgba
	};
	assert!(picture(true) == picture(false), "adornments drawn");
}
