// parity-page: measured-rules group="Where a ViewportFrame draws"
//! Which SurfaceGuis draw their ViewportFrames, against an unmodified Studio, recorded through its documented scripting API and screen
//! captures (studio-public-api viewport-place: kids.luau, two takes in Edit mode from separate sessions and one on a play test's client,
//! equal at every point used here; Studio 0.751.0.7511605). Each number is a point of the first take, of 255. The points are places on a
//! canvas of 300 x 300 pixels. The GUIs' Frames are filled by plain_frames.rs.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::cframe;
use crate::scene::load::Document;
use rbx_dom_weak::types::{Color3, Color3uint8, Enum, Matrix3, Ref, UDim, UDim2, Variant, Vector2, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

const GREEN: [u8; 3] = [62, 202, 90];
const YELLOW: [u8; 3] = [223, 223, 62];
const BLUE: [u8; 3] = [41, 80, 202];
const ORANGE: [u8; 3] = [233, 133, 36];

/// A GUI's canvas in a corner of its ViewportFrame, in the middle and beside the frame; `None`: the part shows.
type Points = [Option<[u8; 3]>; 3];

/// A ViewportFrame that holds a green Frame, and one that lies in a yellow Frame.
const DRAWN: [Points; 2] = [[Some(BLUE), Some(GREEN), None], [Some(BLUE), Some(ORANGE), Some(YELLOW)]];
/// Left empty: the green Frame stays.
const EMPTY: [Points; 2] = [[None, Some(GREEN), None], [Some(YELLOW), Some(YELLOW), Some(YELLOW)]];

fn frame(class: &str, at: i32, size: i32, color: [u8; 3]) -> InstanceBuilder {
	let place = |offset: i32| UDim2::new(UDim::new(0.0, offset), UDim::new(0.0, offset));
	InstanceBuilder::new(class)
		.with_property("Size", place(size))
		.with_property("Position", place(at))
		.with_property("BackgroundColor3", Color3::from(Color3uint8::new(color[0], color[1], color[2])))
		.with_property("BorderSizePixel", 0i32)
}

/// kids.luau's first and last GUI.
fn gui(last: bool) -> InstanceBuilder {
	let eye = Affine3A::from_translation(Vec3::Z * 12.0);
	let camera = InstanceBuilder::new("Camera").with_property("CFrame", cframe(eye)).with_property("FieldOfView", 40.0f32);
	let block = InstanceBuilder::new("Part")
		.with_property("Size", Vector3::new(4.0, 4.0, 4.0))
		.with_property("CFrame", cframe(Affine3A::from_mat3(glam::Mat3::from_euler(glam::EulerRot::XYZ, 0.4, 0.6, 0.0))))
		.with_property("Color", Color3uint8::new(255, 150, 40))
		.with_property("Material", Enum::from_u32(272));
	let view = frame("ViewportFrame", 40, 200, [40, 80, 200]).with_property("CurrentCamera", Variant::Ref(camera.referent())).with_child(camera).with_child(block);
	let shown = if last { frame("Frame", 10, 280, [220, 220, 60]).with_child(view) } else { view.with_child(frame("Frame", 50, 100, [60, 200, 90])) };
	InstanceBuilder::new("SurfaceGui")
		.with_property("Face", Enum::from_u32(5))
		.with_property("CanvasSize", Vector2::new(300.0, 300.0))
		.with_property("SizingMode", Enum::from_u32(0))
		.with_property("LightInfluence", 0.0f32)
		.with_child(shown)
}

/// The two GUIs, each on a board whose front faces +Z.
fn boards(world: Ref, dom: &mut WeakDom, mut hang: impl FnMut(&mut WeakDom, Ref, InstanceBuilder)) {
	let turned = Matrix3::new(Vector3::new(-1.0, 0.0, 0.0), Vector3::new(0.0, 1.0, 0.0), Vector3::new(0.0, 0.0, -1.0));
	for (last, x) in [(false, -5.0), (true, 5.0)] {
		let board = InstanceBuilder::new("Part")
			.with_property("Anchored", true)
			.with_property("Size", Vector3::new(9.0, 9.0, 1.0))
			.with_property("CFrame", rbx_dom_weak::types::CFrame::new(Vector3::new(x, 0.0, 0.0), turned))
			.with_property("Color", Color3uint8::new(70, 70, 70))
			.with_property("Material", Enum::from_u32(272));
		let board = dom.insert(world, board);
		hang(dom, board, gui(last));
	}
}

/// The scene's warnings, and that its boards show what Studio's do.
fn shows(name: &str, document: &Document, studio: &[Points; 2]) -> Vec<String> {
	super::plain_frames::draw();
	let state = FixtureState::new(&format!("viewport-place-{}", name.replace(' ', "-")));
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let mut scene = crate::scene::extract::extract(document);
	// (Studio adds it to the recorded place's Lighting, which saves no Technology; under its curve a GUI's colours stay nearly as they are)
	scene.environment.effects.push(crate::scene::environment::PostEffect::ColorGrading { tonemapper: 1 });
	let view = ViewRequest { width: 480, height: 240, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 30.5], target: [0.0; 3], fov: 24.0 }, bloom: false, gui_scale: Some(1.0), ..Default::default() };
	let (images, _) = renderer.render(&scene, &[view]).unwrap();
	let pixels = 120.0 / (30.0 * 12f32.to_radians().tan());
	let drawn = [-5.0f32, 5.0].map(|x| {
		[[65.0, 235.0], [140.0, 150.0], [270.0, 150.0], [292.0, 292.0]].map(|[u, v]: [f32; 2]| {
			let (column, row) = (240.0 + (x + (u / 300.0 - 0.5) * 9.0) * pixels, 120.0 + (v / 300.0 - 0.5) * 9.0 * pixels);
			let at = (row as usize * 480 + column as usize) * 4;
			<[u8; 3]>::try_from(&images[0].rgba[at..at + 3]).unwrap()
		})
	});
	for (drawn, studio) in drawn.iter().zip(studio) {
		// (the last is the bare part, whose light the test leaves alone)
		let near = |a: [u8; 3], b: [u8; 3]| (0..3).all(|k| a[k].abs_diff(b[k]) <= 4);
		assert!(drawn.iter().zip(studio).all(|(&drawn_at, at)| near(drawn_at, at.unwrap_or(drawn[3]))), "{name}\nr-object {drawn:?}\nStudio   {studio:?}");
	}
	scene.warnings
}

fn emptied(warnings: &[String]) -> usize {
	warnings.iter().filter(|warning| warning.contains("Studio leaves them empty")).count()
}

/// A place that isn't playing, as Studio's Edit mode: a SurfaceGui in its part draws no world and no background, with that part as its Adornee
/// or without one; what its ViewportFrame holds stays. (Those in StarterGui, which Studio draws whole, r-object leaves out: scene/guis.rs has
/// the rule's test for them.)
#[test]
fn a_place_leaves_viewport_frames_in_a_part_empty() {
	for (name, names) in [("in the part", false), ("in its Adornee", true)] {
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let world = dom.insert(root, InstanceBuilder::new("Workspace"));
		boards(world, &mut dom, |dom, board, gui| {
			dom.insert(board, if names { gui.with_property("Adornee", Variant::Ref(board)) } else { gui });
		});
		assert_eq!(emptied(&shows(name, &Document::new(dom), &EMPTY)), 0);
	}
}

/// A recording of play, as a play test's client: r-engine keeps a GUI of the PlayerGui in the part its Adornee names. One without an Adornee,
/// or whose Adornee is not what it lies in, is the world's own.
#[test]
fn a_recording_draws_viewport_frames_of_the_player_gui_alone() {
	for (name, lies, names, studio) in [("the part's own", true, false, EMPTY), ("a Folder's", false, true, EMPTY), ("the PlayerGui's", true, true, DRAWN)] {
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		boards(root, &mut dom, |dom, board, gui| {
			let holder = if lies { board } else { dom.insert(root, InstanceBuilder::new("Folder")) };
			dom.insert(holder, if names { gui.with_property("Adornee", Variant::Ref(board)) } else { gui });
		});
		let mut document = Document::new(dom);
		document.play = true;
		assert_eq!(emptied(&shows(name, &document, &studio)), 0);
	}
}

/// A model has no PlayerGui to be in: its ViewportFrames draw, as they do once the GUI is there, and `warnings` says that Studio leaves
/// them empty in the part.
#[test]
fn a_model_draws_viewport_frames_and_says_studio_does_not() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	boards(root, &mut dom, |dom, board, gui| {
		dom.insert(board, gui);
	});
	assert_eq!(emptied(&shows("a model", &Document::new(dom), &DRAWN)), 2);
}
