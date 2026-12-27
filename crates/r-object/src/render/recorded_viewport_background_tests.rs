// parity-page: measured-rules group="A ViewportFrame's background"
//! How a ViewportFrame's background, its world and what lies under the frame mix, against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api viewport-background: fades.luau, glass.luau, vertex-alpha.luau and
//! turned-edges.luau, and viewport-clips: clips.luau; two takes each in Edit mode from separate sessions and one on a play test's client, equal at every point used here; Studio
//! 0.751.0.7511605). Each number is a point of a 240-pixel frame, or of a cell of clips.luau, in the first take, of 255.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Content, Enum, Ref, UDim, UDim2, Vector3};

const TAN: [u8; 3] = [200, 120, 60];

/// A ViewportFrame: its BackgroundColor3 and BackgroundTransparency, its ImageColor3 and ImageTransparency.
struct Look {
	background: [u8; 3],
	clear: f32,
	tint: [u8; 3],
	fade: f32,
	/// In a Frame turned once round: r-interface draws the background then, as for any turned one
	turned: bool,
	/// In a green Frame that cuts it at the left and the bottom, as in clips.luau
	cut: bool,
	/// Its own Rotation, as a square of 160 pixels in the middle
	rotation: Option<f32>,
	/// The vertex alpha of its parts, as flat white MeshParts
	sheet: Option<u8>,
	/// The Transparency of a Decal of (40, 80, 220) on each of its parts
	decal: Option<f32>,
	/// A UICorner's radius in pixels
	corner: Option<i32>,
	/// A UIGradient, white throughout
	gradient: bool,
	/// In a CanvasGroup of this GroupTransparency
	group: Option<f32>,
}

const LOOK: Look = Look { background: [60, 70, 90], clear: 0.0, tint: [255; 3], fade: 0.0, turned: false, cut: false, rotation: None, sheet: None, decal: None, corner: None, gradient: false, group: None };

struct Frames {
	state: FixtureState,
	renderer: Renderer,
}

impl Frames {
	fn new(name: &str) -> Self {
		super::plain_frames::draw();
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), state }
	}

	/// A ViewportFrame over the whole of a ScreenGui before `under`, at the pixels `at`.
	fn draw(&self, look: &Look, under: [u8; 3], camera: ([f32; 3], f32), [ambient, light]: [u8; 2], parts: &[PartSpec], at: &[[usize; 2]]) -> Vec<[u8; 3]> {
		let rgb = |[r, g, b]: [u8; 3]| Color3::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
		let mut model = ModelBuilder::new("View");
		let player = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		// (IgnoreGuiInset: ScreenInsets DeviceSafeInsets)
		let gui = model.child(player, InstanceBuilder::new("ScreenGui").with_property("ScreenInsets", Enum::from_u32(1)).with_property("ZIndexBehavior", Enum::from_u32(u32::from(look.group.is_some()))));
		// (what is under the frame is on the screen: a view's own background goes through the tone curve)
		let whole = UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0));
		model.child(gui, InstanceBuilder::new("Frame").with_property("Size", whole).with_property("BorderSizePixel", 0i32).with_property("BackgroundColor3", rgb(under)));
		let square = |at: [i32; 2], side: i32| [("Position", at[0], at[1]), ("Size", side, side)].map(|(name, x, y)| (name, UDim2::new(UDim::new(0.0, x), UDim::new(0.0, y))));
		let frame = || InstanceBuilder::new("Frame").with_property("BorderSizePixel", 0i32);
		let holder = match look {
			Look { turned: true, .. } => model.child(gui, frame().with_property("Size", whole).with_property("BackgroundTransparency", 1.0f32).with_property("Rotation", 360.0f32)),
			Look { cut: true, .. } => model.child(gui, frame().with_properties(square([20, 20], 200)).with_property("BackgroundColor3", rgb([40, 120, 70])).with_property("ClipsDescendants", true)),
			Look { group: Some(fade), .. } => model.child(gui, InstanceBuilder::new("CanvasGroup").with_property("Size", whole).with_property("BackgroundTransparency", 1.0f32).with_property("GroupTransparency", *fade)),
			_ => gui,
		};
		let (eye, fov) = camera;
		let stand = Affine3A::look_at_rh(Vec3::from(eye), Vec3::ZERO, Vec3::Y).inverse();
		let frame = model.child(
			holder,
			InstanceBuilder::new("ViewportFrame")
				.with_property("Size", whole)
				.with_property("BorderSizePixel", 0i32)
				.with_property("BackgroundColor3", rgb(look.background))
				.with_property("BackgroundTransparency", look.clear)
				.with_property("ImageColor3", rgb(look.tint))
				.with_property("ImageTransparency", look.fade)
				.with_property("Ambient", rgb([ambient; 3]))
				.with_property("LightColor", rgb([light; 3]))
				.with_property("CameraCFrame", cframe(stand))
				.with_property("CameraFieldOfView", fov),
		);
		if look.cut {
			for (name, value) in square([-60, 50], 180) {
				model.set(frame, name, value);
			}
		}
		if let Some(rotation) = look.rotation {
			model.set(frame, "Rotation", rotation);
			for (name, value) in square([40, 40], 160) {
				model.set(frame, name, value);
			}
		}
		let sheet = look.sheet.map(|alpha| {
			let path = self.state.path().join(format!("sheet-{alpha}.mesh"));
			std::fs::write(&path, super::vertex_colour_tests::quad_mesh([255, 255, 255, alpha])).unwrap();
			file_uri(&path)
		});
		if let Some(radius) = look.corner {
			model.child(frame, InstanceBuilder::new("UICorner").with_property("CornerRadius", UDim::new(0.0, radius)));
		}
		if look.gradient {
			model.child(frame, InstanceBuilder::new("UIGradient"));
		}
		let flat = look.decal.map(|transparency| {
			let path = self.state.path().join("flat.png");
			std::fs::write(&path, crate::output::encode_png(8, 8, &[255; 8 * 8 * 4], true).unwrap()).unwrap();
			(file_uri(&path), transparency)
		});
		let parts: Vec<Ref> = parts.iter().map(|part| model.part(part)).collect();
		for part in parts {
			if let Some(sheet) = &sheet {
				model.set(part, "MeshContent", Content::from_uri(sheet.as_str()));
				model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
			}
			if let Some((flat, transparency)) = &flat {
				// (the sheet's normals face -Z, away from the camera, on both its sides)
				let decal = InstanceBuilder::new("Decal").with_property("TextureContent", Content::from_uri(flat.as_str())).with_property("Face", Enum::from_u32(5));
				model.child(part, decal.with_property("Color3", rgb([40, 80, 220])).with_property("Transparency", *transparency));
			}
			model.dom.transfer_within(part, frame);
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		let view = ViewRequest { width: 240, height: 240, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 40.0 }, bloom: false, gui_scale: Some(1.0), ..Default::default() };
		let (images, _) = self.renderer.render(&scene, &[view]).unwrap();
		at.iter().map(|[x, y]| images[0].rgba[(y * 240 + x) * 4..][..3].try_into().unwrap()).collect()
	}
}

fn shows(name: &str, drawn: &[[u8; 3]], studio: &[[u8; 3]]) {
	let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).any(|k| a[k].abs_diff(b[k]) > 4);
	assert!(drawn.len() == studio.len() && !drawn.iter().zip(studio).any(|(a, b)| far(a, b)), "{name}\nr-object {drawn:?}\nStudio   {studio:?}");
}

/// ViewportFrame.ImageTransparency and ImageColor3 are the picture's, and the frame's background is in the picture: they fade and tint
/// both as one layer. A half-clear part mixes with BackgroundColor3 whatever the BackgroundTransparency, and lets what is under the frame
/// through by half. Where r-interface draws the background it mixes with that colour once.
#[test]
fn a_viewport_frames_background_and_world_are_one_layer() {
	let frames = Frames::new("viewport-background");
	let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.6, 0.0), Vec3::new(-2.0, 0.6, 0.0));
	let parts = [
		PartSpec { cframe: turned, size: Vec3::splat(4.0), color: [200, 140, 90], ..Default::default() },
		PartSpec { cframe: Affine3A::from_translation(Vec3::new(2.2, -0.6, 2.0)), size: Vec3::new(4.0, 4.0, 1.0), color: [80, 160, 255], transparency: 0.5, ..Default::default() },
	];
	// the background, the turned box and the half-clear one before the background
	let at = [[8, 8], [100, 125], [165, 130]];
	let orange = [255, 120, 60];
	for (name, look, studio) in [
		("no background", Look { clear: 1.0, ..LOOK }, [[46, 46, 46], [182, 128, 82], [56, 77, 103]]),
		("half a background", Look { clear: 0.5, ..LOOK }, [[53, 58, 68], [182, 128, 82], [61, 92, 131]]),
		("half faded", Look { fade: 0.5, ..LOOK }, [[53, 58, 68], [114, 87, 64], [56, 77, 103]]),
		("half faded, no background", Look { fade: 0.5, clear: 1.0, ..LOOK }, [[46, 46, 46], [114, 87, 64], [51, 62, 75]]),
		("faded out", Look { fade: 1.0, ..LOOK }, [[46, 46, 46]; 3]),
		("tinted", Look { tint: orange, ..LOOK }, [[60, 33, 21], [182, 60, 19], [66, 51, 38]]),
		("tinted, half a background", Look { tint: orange, clear: 0.5, ..LOOK }, [[53, 40, 34], [182, 60, 19], [61, 50, 40]]),
		("black", Look { tint: [0; 3], ..LOOK }, [[0; 3]; 3]),
		("no background, but white", Look { background: [255; 3], clear: 1.0, ..LOOK }, [[46, 46, 46], [182, 128, 82], [104, 122, 144]]),
	] {
		shows(name, &frames.draw(&look, [46; 3], ([0.0, 3.0, 14.0], 40.0), [200, 140], &parts, &at), &studio);
	}
	shows("over r-interface's background", &frames.draw(&Look { turned: true, ..LOOK }, [46; 3], ([0.0, 3.0, 14.0], 40.0), [200, 140], &parts, &at), &[[60, 70, 90], [182, 128, 82], [66, 108, 160]]);
	// the background, the turned box and the half-clear one, what is cut at the left and the bottom, and the holder beside the frame
	let at = |look: &Look| frames.draw(look, [46; 3], ([0.0, 3.0, 14.0], 40.0), [200, 140], &parts, &[[40, 100], [40, 150], [100, 190], [10, 150], [100, 230], [60, 30]]);
	let cut = Look { cut: true, ..LOOK };
	for (name, look, [background, solid, clear]) in [
		("cut, half faded", Look { fade: 0.5, ..cut }, [[50, 95, 80], [111, 124, 76], [53, 114, 115]]),
		("cut, no background", Look { clear: 1.0, ..cut }, [[40, 120, 70], [182, 128, 82], [53, 114, 115]]),
		("cut, half of each", Look { fade: 0.5, clear: 0.5, ..cut }, [[45, 107, 75], [111, 124, 76], [50, 115, 104]]),
	] {
		shows(name, &at(&look), &[background, solid, clear, [46; 3], [46; 3], [40, 120, 70]]);
	}
}

/// Glass covers what is under its frame at every Transparency below 1, also with no background: it shows BackgroundColor3 through it.
#[test]
fn glass_in_a_frame_without_a_background_covers_what_is_under_it() {
	let frames = Frames::new("viewport-background-glass");
	let panel = |color: [u8; 3], transparency: f32, material: u32| [PartSpec { size: Vec3::new(1.1, 1.1, 0.05), color, transparency, material, ..Default::default() }];
	let look = Look { background: [200, 100, 50], clear: 1.0, ..LOOK };
	let turned = Look { clear: 0.0, turned: true, ..look };
	shows("black Glass at 0.75 over r-interface's background", &frames.draw(&turned, [40, 200, 80], ([0.0, 0.0, 100.0], 5.0), [200, 0], &panel([0; 3], 0.75, 1568), &[[120, 120]]), &[[108, 58, 32]]);
	for (name, part, studio) in [
		("black Glass at 0.5", panel([0; 3], 0.5, 1568), [8, 8, 8]),
		("black Glass at 0.75", panel([0; 3], 0.75, 1568), [108, 58, 32]),
		("black Glass at 0.9", panel([0; 3], 0.9, 1568), [168, 88, 48]),
		("white Glass at 0.5", panel([255; 3], 0.5, 1568), [214, 114, 64]),
		("tan SmoothPlastic at 0.5", panel(TAN, 0.5, 272), [109, 149, 64]),
	] {
		shows(name, &frames.draw(&look, [40, 200, 80], ([0.0, 0.0, 100.0], 5.0), [200, 0], &part, &[[120, 120]]), &[studio]);
	}
}

/// A mesh at Transparency 0 is the picture where it covers the frame, at its vertex alpha: at 0 a hole down to what is under the frame,
/// also through an opaque background, and at a half its own colour and that by halves, whatever the BackgroundTransparency
/// (vertex-alpha.luau, cells 1 to 6, 16 to 18 and 38). Where r-interface draws the background the mesh lies on that.
#[test]
fn a_meshs_vertex_alpha_lets_through_what_is_under_the_frame() {
	let frames = Frames::new("viewport-background-vertex-alpha");
	let sheet = |color: [u8; 3]| [PartSpec { class: "MeshPart", size: Vec3::new(6.0, 6.0, 0.1), color, material: 272, ..Default::default() }];
	let green = [0, 170, 0];
	let draw = |look: Look, color: [u8; 3]| frames.draw(&Look { background: [200, 100, 50], ..look }, green, ([0.0, 0.0, 100.0], 5.0), [255, 0], &sheet(color), &[[120, 120]]);
	for (alpha, studio, faded) in [(0, green, green), (128, [128, 213, 128], [64, 191, 64]), (255, [255; 3], [128, 213, 128])] {
		for clear in [0.0, 1.0] {
			shows(&format!("vertex alpha {alpha}, BackgroundTransparency {clear}"), &draw(Look { clear, sheet: Some(alpha), ..LOOK }, [255; 3]), &[studio]);
		}
		shows(&format!("vertex alpha {alpha}, half faded"), &draw(Look { fade: 0.5, sheet: Some(alpha), ..LOOK }, [255; 3]), &[faded]);
	}
	shows("a darker mesh at 128", &draw(Look { sheet: Some(128), ..LOOK }, [120, 60, 200]), &[[61, 116, 101]]);
	for (alpha, over) in [(0, [200, 100, 50]), (128, [228, 178, 153]), (255, [255; 3])] {
		shows(&format!("vertex alpha {alpha} over r-interface's background"), &draw(Look { turned: true, sheet: Some(alpha), ..LOOK }, [255; 3]), &[over]);
	}
}

/// A see-through Decal before a mesh mixes with the mesh's own colour in the picture, and covers what is under the frame by its opacity
/// where the mesh's vertex alpha leaves that open: at opacity a over a mesh of vertex alpha 0, a·(a·Decal + (1 − a)·mesh) + (1 − a)·under,
/// whatever the background (Studio 0.751.0.7511605, two takes from separate sessions, recorded with our own automation; the middle of
/// each frame).
#[test]
fn a_decal_on_a_see_through_mesh_mixes_with_the_meshs_colour() {
	let frames = Frames::new("viewport-background-decals");
	let draw = |look: Look, color: [u8; 3]| {
		let sheet = [PartSpec { class: "MeshPart", size: Vec3::new(6.0, 6.0, 0.1), color, material: 272, ..Default::default() }];
		frames.draw(&Look { background: [200, 100, 50], ..look }, [0, 170, 0], ([0.0, 0.0, 100.0], 5.0), [255, 0], &sheet, &[[120, 120]])
	};
	let white = [255; 3];
	for clear in [0.0, 1.0] {
		for (decal, studio) in [(0.0, [40, 80, 220]), (0.5, [74, 169, 119]), (0.8, [43, 180, 50])] {
			shows(&format!("a Decal of {decal}, BackgroundTransparency {clear}"), &draw(Look { clear, sheet: Some(0), decal: Some(decal), ..LOOK }, white), &[studio]);
		}
	}
	for (alpha, decal, studio) in [(128, 0.0, [40, 80, 220]), (128, 0.5, [111, 168, 179]), (128, 0.8, [128, 201, 150]), (255, 0.5, [148, 168, 238]), (255, 0.8, [214, 222, 250])] {
		shows(&format!("a Decal of {decal} at vertex alpha {alpha}"), &draw(Look { sheet: Some(alpha), decal: Some(decal), ..LOOK }, white), &[studio]);
	}
	shows("half faded", &draw(Look { fade: 0.5, sheet: Some(0), decal: Some(0.5), ..LOOK }, white), &[[37, 169, 60]]);
	shows("before a half clear background", &draw(Look { clear: 0.5, sheet: Some(0), decal: Some(0.5), ..LOOK }, white), &[[74, 169, 119]]);
	shows("on a darker mesh", &draw(Look { sheet: Some(0), decal: Some(0.5), ..LOOK }, [120, 60, 200]), &[[40, 121, 106]]);
}

/// A frame in a faded CanvasGroup ends where it does outside one, turned or not: each pixel is the unfaded picture's, mixed with what is
/// under it by the group's opacity
#[test]
fn a_viewport_frame_keeps_its_edge_in_a_faded_group() {
	let frames = Frames::new("viewport-background-group-edges");
	let under = [40, 120, 70];
	let parts = [PartSpec { size: Vec3::splat(3.0), color: [200, 140, 90], material: 272, ..Default::default() }];
	let at: Vec<[usize; 2]> = (0..240).flat_map(|y| (0..240).map(move |x| [x, y])).collect();
	for rotation in [0.0f32, 7.0, 20.0, 90.0] {
		for clear in [0.0, 0.5, 1.0] {
			let look = Look { background: [230, 140, 60], clear, rotation: Some(rotation), ..LOOK };
			let draw = |group: Option<f32>| frames.draw(&Look { group, ..look }, under, ([0.0, 0.0, 14.0], 40.0), [200, 140], &parts, &at);
			let whole = draw(None);
			assert!(whole.iter().any(|pixel| *pixel != under), "the frame shows");
			for fade in [0.0f32, 0.3, 0.5, 0.8] {
				let mixed = |pixel: &[u8; 3]| -> [u8; 3] { std::array::from_fn(|k| (f32::from(pixel[k]) * (1.0 - fade) + f32::from(under[k]) * fade).round() as u8) };
				let off = |(drawn, whole): &(&[u8; 3], &[u8; 3])| (0..3).any(|k| drawn[k].abs_diff(mixed(whole)[k]) > 2);
				let far = draw(Some(fade)).iter().zip(&whole).filter(off).count();
				assert_eq!(far, 0, "turned {rotation}, BackgroundTransparency {clear}, GroupTransparency {fade}: pixels over 2 of 255 off");
			}
		}
	}
}

/// The picture of a turned frame fades out past its sides over one device pixel, its background and its world alike, and the one of a
/// frame turned a quarter ends on its side (turned-edges.luau, cells 1, 5, 11, 15 and 29).
#[test]
fn a_turned_viewport_frame_fades_out_over_a_pixel() {
	let frames = Frames::new("viewport-background-turned-edges");
	let (under, top) = ([40, 120, 70], [230, 140, 60]);
	// a wall that fills the frame, or a speck of the background's own colour before that
	let wall = [PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -4.0)), size: Vec3::new(60.0, 60.0, 1.0), color: top, material: 272, ..Default::default() }];
	let speck = [PartSpec { size: Vec3::splat(0.1), color: top, material: 272, ..Default::default() }];
	let at: Vec<[usize; 2]> = (0..240).flat_map(|y| (0..240).map(move |x| [x, y])).collect();
	// (a UICorner of radius 0 and a UIGradient leave the frame a hard edge: Studio 0.751, recorded with our own automation)
	let edges = [(20.0f32, None, false, true), (7.0, None, false, true), (90.0, None, false, false), (20.0, Some(0), false, false), (7.0, Some(0), false, false), (20.0, None, true, false), (7.0, None, true, false), (20.0, Some(0), true, false)];
	for (rotation, corner, gradient, strip) in edges {
		for (name, parts, clear, opacity) in [("the world", &wall, 1.0, 1.0), ("the background", &speck, 0.0, 1.0), ("half a background", &speck, 0.5, 0.5)] {
			let drawn = frames.draw(&Look { background: top, clear, rotation: Some(rotation), corner, gradient, ..LOOK }, under, ([0.0, 0.0, 14.0], 40.0), [255, 0], parts, &at);
			let (sin, cos) = rotation.to_radians().sin_cos();
			let (mut soft, mut worst) = (0, (0, [0; 2], [0; 3], [0; 3]));
			for (&[x, y], drawn) in at.iter().zip(&drawn) {
				let [x_out, y_out] = [x, y].map(|k| k as f32 + 0.5 - 120.0);
				let past = (cos * x_out + sin * y_out).abs().max((cos * y_out - sin * x_out).abs()) - 80.0;
				// (the middle of the speck aside, half of it over its half clear background)
				if x_out.abs().max(y_out.abs()) < 8.0 {
					continue;
				}
				let share = opacity * if strip { (1.0 - past).clamp(0.0, 1.0) } else { f32::from(u8::from(past < 0.0)) };
				soft += usize::from(share > 0.05 * opacity && share < 0.95 * opacity);
				let expected: [u8; 3] = std::array::from_fn(|k| (f32::from(under[k]) + (f32::from(top[k]) - f32::from(under[k])) * share).round() as u8);
				let off = (0..3).map(|k| drawn[k].abs_diff(expected[k])).max().unwrap();
				if off > worst.0 {
					worst = (off, [x, y], *drawn, expected);
				}
			}
			assert!(worst.0 <= 6 && (soft > 100) == strip, "{name} turned {rotation}, UICorner {corner:?}, UIGradient {gradient}: {soft} soft pixels, the furthest off {worst:?}");
		}
	}
}

/// In the world a ViewportFrame's picture ends as softly as the same GUI's Frame there: over the samples its rect covers, and round a
/// turned one over the strip a client draws. A frame that reaches the end of its canvas leaves no gap at it, whether its GUI clips or
/// not, and two that touch leave none between them.
#[test]
fn a_viewport_frame_on_a_board_ends_as_a_frame_does() {
	let frames = Frames::new("viewport-background-board");
	let color = Color3::new(230.0 / 255.0, 140.0 / 255.0, 60.0 / 255.0);
	let pixels = |x: i32, y: i32| UDim2::new(UDim::new(0.0, x), UDim::new(0.0, y));
	let tilt = Affine3A::from_quat(glam::Quat::from_euler(glam::EulerRot::YXZ, 0.6, 0.15, 0.07));
	let draw = |class: &'static str, rects: &[[i32; 4]], rotation: f32, clear: f32, clips: bool| -> Vec<u8> {
		let mut model = ModelBuilder::new("Board");
		let board = model.part(&PartSpec { cframe: tilt, size: Vec3::new(8.0, 4.0, 0.2), color: [40, 120, 70], material: 272, ..Default::default() });
		let gui = model.child(
			board,
			// (Face Back, SizingMode PixelsPerStud)
			InstanceBuilder::new("SurfaceGui").with_property("Face", Enum::from_u32(2)).with_property("SizingMode", Enum::from_u32(1)).with_property("PixelsPerStud", 50.0f32).with_property("LightInfluence", 0.0f32).with_property("ClipsDescendants", clips),
		);
		for &[x, y, width, height] in rects {
			let frame = model.child(
				gui,
				InstanceBuilder::new(class)
					.with_property("Position", pixels(x, y))
					.with_property("Size", pixels(width, height))
					.with_property("Rotation", rotation)
					.with_property("BorderSizePixel", 0i32)
					.with_property("BackgroundColor3", color)
					.with_property("BackgroundTransparency", clear),
			);
			if class == "ViewportFrame" {
				for (name, value) in [("Ambient", Color3::new(1.0, 1.0, 1.0)), ("LightColor", Color3::new(0.0, 0.0, 0.0))] {
					model.set(frame, name, value);
				}
				model.set(frame, "CameraCFrame", cframe(Affine3A::from_translation(Vec3::Z * 100.0)));
				let speck = model.part(&PartSpec { size: Vec3::splat(0.01), color: [230, 140, 60], material: 272, transparency: 0.9, ..Default::default() });
				model.dom.transfer_within(speck, frame);
			}
		}
		let scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(scene.guis[0].viewports.len(), if class == "ViewportFrame" || rotation != 0.0 { rects.len() } else { 0 }, "{class}: {:?}", scene.warnings);
		let view = ViewRequest { width: 240, height: 160, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 40.0 }, bloom: false, ..Default::default() };
		images(&frames.renderer, &scene, view)
	};
	// Whether one of a pixel's four samples lies within 1/256 of a pixel, the step a GPU places corners in, of the rect's edge: whether
	// the rect covers it goes by the last bit there, and the two classes' quads have other corners
	let at_an_edge = |[x, y, width, height]: [i32; 4], rotation: f32, pixel: [usize; 2]| -> bool {
		let half = glam::Vec2::new(width as f32, height as f32) / 2.0;
		let turn = glam::Vec2::from_angle(rotation.to_radians());
		let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|side| {
			let at = glam::Vec2::new(x as f32, y as f32) + half + turn.rotate(half * glam::Vec2::from(side));
			let place = tilt.transform_point3(Vec3::new(at.x / 50.0 - 4.0, 2.0 - at.y / 50.0, 0.1)).as_dvec3();
			let scale = 80.0 / 20f64.to_radians().tan() / (12.0 - place.z);
			glam::DVec2::new(120.0 + place.x * scale, 80.0 - place.y * scale)
		});
		[[-2.0, -6.0], [6.0, -2.0], [-6.0, 2.0], [2.0, 6.0]].into_iter().any(|sample| {
			let sample = glam::DVec2::new(pixel[0] as f64, pixel[1] as f64) + 0.5 + glam::DVec2::from(sample) / 16.0;
			(0..4).any(|i| {
				let (from, along) = (sample - corners[i], corners[(i + 1) % 4] - corners[i]);
				(from.perp_dot(along) / along.length()).abs() < 1.0 / 256.0 && (-0.01..1.01).contains(&(from.dot(along) / along.length_squared()))
			})
		})
	};
	for (rect, rotation) in [([90, 40, 200, 110], 0.0), ([0, 0, 260, 200], 0.0), ([110, 40, 180, 110], 20.0)] {
		for clear in [0.0, 0.5] {
			let [frame, viewport] = ["Frame", "ViewportFrame"].map(|class| draw(class, &[rect], rotation, clear, true));
			let far: Vec<_> = frame.chunks(4).zip(viewport.chunks(4)).enumerate().filter(|(_, (a, b))| (0..3).any(|k| a[k].abs_diff(b[k]) > 8)).map(|(at, (a, b))| ([at % 240, at / 240], a.to_vec(), b.to_vec())).filter(|(at, ..)| !at_an_edge(rect, rotation, *at)).collect();
			assert!(far.is_empty(), "{rect:?} turned {rotation}, BackgroundTransparency {clear}: {} pixels over 8 of 255 off: {:?}", far.len(), &far[..far.len().min(8)]);
		}
	}
	// (against one frame over both, and against a GUI that clips)
	for (name, rects, one, clips) in [
		("two that touch", &[[90, 40, 85, 110], [175, 40, 115, 110]][..], [90, 40, 200, 110], false),
		("two that touch, one over the other", &[[90, 40, 200, 47], [90, 87, 200, 63]], [90, 40, 200, 110], false),
		("one that ends where its board does", &[[0, 0, 400, 200]], [0, 0, 400, 200], true),
	] {
		for clear in [0.0, 0.5] {
			let [drawn, seamless] = [draw("ViewportFrame", rects, 0.0, clear, false), draw("ViewportFrame", &[one], 0.0, clear, clips)];
			let off = drawn.chunks(4).zip(seamless.chunks(4)).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 8)).count();
			assert_eq!(off, 0, "{name}, BackgroundTransparency {clear}: pixels over 8 of 255 off");
		}
	}
}

fn images(renderer: &Renderer, scene: &crate::scene::Scene, view: ViewRequest) -> Vec<u8> {
	renderer.render(scene, &[view]).unwrap().0.remove(0).rgba
}

/// Glass is opaque in the picture of a view that is drawn on its frame's background alone: a portal's window, and a picture asked for
/// without a background, lie over what is there already and stay clear where the Glass is.
#[test]
fn glass_stays_clear_in_a_view_without_a_background() {
	let frames = Frames::new("viewport-background-clear-glass");
	let mut model = ModelBuilder::new("Glass");
	model.part(&PartSpec { size: Vec3::new(4.0, 4.0, 0.2), color: [255; 3], transparency: 0.75, material: 1568, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.in_viewport_frame(crate::scene::environment::ViewportLighting { ambient: Vec3::ONE, light_color: Vec3::ZERO, light_direction: Vec3::NEG_Z, sky: None });
	let view = ViewRequest { width: 32, height: 32, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 20.0 }, background: Background::Transparent, bloom: false, ..Default::default() };
	let image = images(&frames.renderer, &scene, view);
	assert!(image[(16 * 32 + 16) * 4 + 3] < 8, "alpha at Transparency 0.75: {:?}", &image[(16 * 32 + 16) * 4..][..4]);
}
