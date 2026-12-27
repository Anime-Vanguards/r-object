// parity-page: measured-rules group="A ViewportFrame in a CanvasGroup"
//! How a CanvasGroup shades the world of a ViewportFrame in it, against an unmodified Studio, recorded through its documented scripting
//! API and screen captures (studio-public-api viewport-group: groups.luau, nests.luau and global.luau, two takes of each in Edit mode from
//! separate sessions and one on a play test's client, equal at every point used here; Studio 0.751.0.7511605). Each number is a point of a
//! frame in the first take, of 255.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, UDim, UDim2};

/// A CanvasGroup's GroupColor3 and GroupTransparency.
type Group = ([u8; 3], f32);

struct Frames {
	_state: FixtureState,
	renderer: Renderer,
}

impl Frames {
	fn new(name: &str) -> Self {
		super::plain_frames::draw();
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), _state: state }
	}

	/// A turned box in a ViewportFrame in `groups`, the outermost first, before `under`; with `over` a green Frame lies over a corner of it.
	/// The pixels of the box at `AT`, of the frame's background and of what the green Frame covers.
	fn draw(&self, groups: &[Group], sibling: bool, under: [u8; 3], clear: f32, over: bool) -> [[u8; 3]; 5] {
		self.render(groups, sibling, under, clear, over, None).0
	}

	fn render(&self, groups: &[Group], sibling: bool, under: [u8; 3], clear: f32, over: bool, decal: Option<&str>) -> ([[u8; 3]; 5], RenderStats) {
		let rgb = |[r, g, b]: [u8; 3]| Color3::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
		let whole = UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0));
		let mut model = ModelBuilder::new("View");
		let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
		let gui = InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)).with_property("ZIndexBehavior", Enum::from_u32(u32::from(sibling)));
		let mut holder = model.child(player, gui);
		// (what is under the frame is on the screen: a view's own background goes through the tone curve)
		model.child(holder, InstanceBuilder::new("Frame").with_property("Size", whole).with_property("BorderSizePixel", 0i32).with_property("BackgroundColor3", rgb(under)));
		for &(color, fade) in groups {
			let group = InstanceBuilder::new("CanvasGroup").with_property("Size", whole).with_property("BackgroundTransparency", 1.0f32);
			holder = model.child(holder, group.with_property("GroupColor3", rgb(color)).with_property("GroupTransparency", fade));
		}
		let stand = Affine3A::look_at_rh(Vec3::new(0.0, 3.0, 14.0), Vec3::ZERO, Vec3::Y).inverse();
		let frame = model.child(
			holder,
			InstanceBuilder::new("ViewportFrame")
				.with_property("Size", whole)
				.with_property("BorderSizePixel", 0i32)
				.with_property("BackgroundColor3", rgb([60, 70, 90]))
				.with_property("BackgroundTransparency", clear)
				.with_property("Ambient", rgb([200; 3]))
				.with_property("LightColor", rgb([140; 3]))
				.with_property("CameraCFrame", cframe(stand))
				.with_property("CameraFieldOfView", 40.0f32),
		);
		if over {
			let [position, size] = [UDim2::new(UDim::new(0.5, 0), UDim::new(0.5, 0)), UDim2::new(UDim::new(0.5, 0), UDim::new(0.5, 0))];
			let green = InstanceBuilder::new("Frame").with_property("Position", position).with_property("Size", size).with_property("BorderSizePixel", 0i32);
			model.child(holder, green.with_property("BackgroundColor3", rgb([0, 160, 80])));
		}
		let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.6, 0.0), Vec3::new(-2.0, 0.6, 0.0));
		let part = model.part(&PartSpec { cframe: turned, size: Vec3::splat(4.0), color: [200, 140, 90], ..Default::default() });
		if let Some(image) = decal {
			model.child(part, InstanceBuilder::new("Decal").with_property("TextureContent", rbx_dom_weak::types::Content::from_uri(image)));
		}
		model.dom.transfer_within(part, frame);
		let scene = crate::scene::extract::extract(&model.into_document());
		let view = ViewRequest { width: 160, height: 160, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, bloom: false, gui_scale: Some(1.0), ..Default::default() };
		let (images, stats) = self.renderer.render(&scene, &[view]).unwrap();
		(AT.map(|[x, y]| images[0].rgba[(y * 160 + x) * 4..][..3].try_into().unwrap()), stats)
	}
}

/// Points of the box in the frame, one of its background, and one of the parts under the green Frame.
const AT: [[usize; 2]; 5] = [[67, 77], [50, 75], [52, 104], [8, 8], [84, 84]];

fn shows(name: &str, drawn: &[[u8; 3]], studio: &[[u8; 3]]) {
	let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).any(|k| a[k].abs_diff(b[k]) > 4);
	assert!(drawn.len() == studio.len() && !drawn.iter().zip(studio).any(|(a, b)| far(a, b)), "{name}\nr-object {drawn:?}\nStudio   {studio:?}");
}

/// GroupTransparency and GroupColor3 of every CanvasGroup above a ViewportFrame shade its world with the rest the group holds, and a
/// group that is faded out shows nothing of it. Under ZIndexBehavior Global a CanvasGroup shades its own background alone.
#[test]
fn a_canvas_group_fades_and_tints_the_world_of_a_viewport_frame_in_it() {
	let frames = Frames::new("viewport-group");
	const WHITE: [u8; 3] = [255; 3];
	const ORANGE: [u8; 3] = [255, 160, 80];
	const CYAN: [u8; 3] = [120, 255, 255];
	const GREY: [u8; 3] = [46; 3];
	for (name, groups, sibling, under, studio) in [
		("half faded", &[(WHITE, 0.5)][..], true, GREY, [114, 87, 64]),
		("half faded in a group that is not", &[(WHITE, 0.0), (WHITE, 0.5)], true, [120, 40, 120], [151, 84, 101]),
		("not faded in a half faded one", &[(WHITE, 0.5), (WHITE, 0.0)], true, GREY, [114, 87, 64]),
		("faded out", &[(WHITE, 1.0)], true, GREY, GREY),
		("tinted", &[(ORANGE, 0.0)], true, GREY, [182, 80, 26]),
		("faded out under Global", &[(WHITE, 1.0)], false, GREY, [182, 128, 82]),
		("tinted under Global", &[(ORANGE, 0.0)], false, GREY, [182, 128, 82]),
	] {
		shows(name, &frames.draw(groups, sibling, under, 1.0, false)[..3], &[studio; 3]);
	}
	// the box, and the background
	for (name, groups, sibling, [solid, background]) in [
		("half faded twice", &[(WHITE, 0.5), (WHITE, 0.5)][..], true, [[80, 66, 55], [50, 52, 57]]),
		("tinted twice", &[(CYAN, 0.0), (ORANGE, 0.0)], true, [[86, 80, 26], [28, 44, 28]]),
		("tinted in a half faded one", &[(WHITE, 0.5), (ORANGE, 0.0)], true, [[114, 63, 36], [53, 45, 37]]),
		("faded and tinted twice", &[(ORANGE, 0.3), (ORANGE, 0.3)], true, [[113, 48, 27], [53, 37, 28]]),
		("in three", &[(WHITE, 0.5), (ORANGE, 0.3), (CYAN, 0.0)], true, [[60, 58, 39], [40, 46, 40]]),
		("half faded twice under Global", &[(WHITE, 0.5), (WHITE, 0.5)], false, [[182, 128, 82], [60, 70, 90]]),
		("in three under Global", &[(WHITE, 0.5), (ORANGE, 0.3), (CYAN, 0.0)], false, [[182, 128, 82], [60, 70, 90]]),
	] {
		shows(name, &frames.draw(groups, sibling, GREY, 0.0, false)[..4], &[solid, solid, solid, background]);
		shows(&format!("{name}, no background"), &frames.draw(groups, sibling, GREY, 1.0, false)[..4], &[solid, solid, solid, GREY]);
	}
	// a group fades as one layer: what covers the frame in it covers it whole
	for clear in [0.0, 1.0] {
		shows("under a Frame of a half faded group", &frames.draw(&[(WHITE, 0.5)], true, GREY, clear, true), &[[114, 87, 64], [114, 87, 64], [114, 87, 64], if clear == 0.0 { [53, 58, 68] } else { GREY }, [23, 103, 63]]);
	}
}

/// A world in a group that is faded out isn't drawn, and nothing of it or of its background shows.
#[test]
fn a_world_in_a_faded_out_group_is_not_drawn() {
	let frames = Frames::new("viewport-group-out");
	for clear in [0.0, 1.0] {
		// (a world that is drawn asks for the image on its box, which isn't there)
		let draw = |fade: f32| frames.render(&[([255; 3], fade)], true, [46; 3], clear, false, Some("rbxassetid://1"));
		let (drawn, stats) = draw(1.0);
		assert_eq!((drawn, stats.missing.len()), ([[46; 3]; 5], 0), "BackgroundTransparency {clear}");
		let (drawn, stats) = draw(0.5);
		assert!(drawn != [[46; 3]; 5] && stats.missing.len() == 1, "BackgroundTransparency {clear}, half faded: {drawn:?} {:?}", stats.missing);
	}
}
