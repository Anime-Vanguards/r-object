// parity-page: measured-rules group="Reflections in a ViewportFrame"
//! What parts reflect in a ViewportFrame's world, against an unmodified Studio, recorded through its documented scripting API and screen
//! captures (studio-public-api viewport-reflections: light-and-sky.luau, turned.luau, turned-behind.luau, sides.luau, two takes each in Edit mode from
//! separate sessions and one on a play test's client; Studio 0.751.0.7511605), graphics quality level 21. Each number is the middle of a
//! panel in the first take, of 255. r-object's lowest light in a frame is 6 where these show 8.

use super::docs_meshes_tests::{mesh_file, square};
use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::{Sky, ViewportLighting};
use rbx_dom_weak::types::{ContentId, Vector3};

const SMOOTH: u32 = 272;
const GLASS: u32 = 1568;
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [255; 3];
const TAN: [u8; 3] = [200, 120, 60];

struct Look {
	ambient: u8,
	light: u8,
	/// LightDirection
	travels: Vec3,
	/// The skybox's sides, in Sky's order (Bk, Dn, Ft, Lf, Rt, Up)
	sky: Option<[u8; 6]>,
	background: [u8; 3],
	/// The panels turn about X instead of about Y
	tipped: bool,
	/// They are sheets seen from both sides (a DoubleSided MeshPart), facing the camera at 0 degrees, in a row
	sheets: bool,
}

const LOOK: Look = Look { ambient: 0, light: 0, travels: Vec3::NEG_Z, sky: None, background: BLACK, tipped: false, sheets: false };

/// Draws panels, each a material, a colour, a Transparency, a Reflectance and its turn in degrees, as the recordings' camera sees them
/// (100 studs off, FieldOfView 5, 240 pixels a frame), and gives the middle of each: flat ones in a row, turned ones where the recordings
/// have them, 7 by 7 and 1.6 degrees more each.
struct Frames {
	// (dropped before the folder its assets are in)
	renderer: Renderer,
	state: FixtureState,
}

impl Frames {
	fn new(name: &str) -> Self {
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), state }
	}

	fn draw(&self, look: &Look, panels: &[(u32, [u8; 3], f32, f32, f32)]) -> Vec<[u8; 3]> {
		let mut model = ModelBuilder::new("Panels");
		let flat = look.sheets || panels.iter().all(|panel| panel.4 == 0.0);
		let sheet = self.state.path().join("sheet.mesh");
		if look.sheets {
			std::fs::write(&sheet, mesh_file(&[vec![square([255; 4])]], false)).unwrap();
		}
		let place = |i: usize| {
			let step = (panels[i].4 / 1.6).round() as usize;
			if flat { Vec3::new(i as f32 - (panels.len() - 1) as f32 / 2.0, 0.0, 0.0) * 1.24 } else { Vec3::new((step % 7) as f32 - 3.0, 3.0 - (step / 7) as f32, 0.0) * 1.24 }
		};
		for (i, &(material, color, transparency, reflectance, turn)) in panels.iter().enumerate() {
			let turned = if look.tipped { glam::Quat::from_rotation_x(-turn.to_radians()) } else { glam::Quat::from_rotation_y(turn.to_radians()) };
			// (the sheet's own normal is -Z)
			let turned = if look.sheets { turned * glam::Quat::from_rotation_y(std::f32::consts::PI) } else { turned };
			let cframe = Affine3A::from_rotation_translation(turned, place(i));
			let class = if look.sheets { "MeshPart" } else { "Part" };
			let panel = model.part(&PartSpec { name: "Panel".into(), class, cframe, size: Vec3::new(1.1, 1.1, 0.05), color, material, transparency, reflectance, ..Default::default() });
			if look.sheets {
				model.set(panel, "MeshId", ContentId::from(file_uri(&sheet).as_str()));
				model.set(panel, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
				model.set(panel, "DoubleSided", true);
			}
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let sky = look.sky.map(|sides| Sky {
			skybox: sides.map(|side| {
				let path = self.state.path().join(format!("side-{side}.png"));
				crate::output::write_png(&path, 8, 8, &[side, side, side, 255].repeat(64), false).unwrap();
				file_uri(&path)
			}),
			celestial_bodies_shown: false,
			..Default::default()
		});
		let grey = |value: u8| Vec3::splat(value as f32 / 255.0);
		scene.in_viewport_frame(ViewportLighting { ambient: grey(look.ambient), light_color: grey(look.light), light_direction: look.travels, sky });
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 100.0], target: [0.0; 3], fov: 5.0 };
		let background = Background::Frame { color: look.background.map(|value| value as f32 / 255.0), alpha: 1.0, under: false };
		let view = ViewRequest { width: 240, height: 240, camera, background, bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(&scene, &[view]).unwrap();
		let studs = 240.0 / (2.0 * 100.0 * 2.5f32.to_radians().tan());
		let middle = |at: Vec3| ((120.0 - at.y * studs) as usize * 240 + (120.0 + at.x * studs) as usize) * 4;
		(0..panels.len()).map(|i| images[0].rgba[middle(place(i))..][..3].try_into().unwrap()).collect()
	}

	fn shows(&self, name: &str, look: &Look, panels: &[(u32, [u8; 3], f32, f32, f32)], studio: &[[u8; 3]]) {
		let drawn = self.draw(look, panels);
		let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).any(|k| a[k].abs_diff(b[k]) > 4);
		assert!(drawn.len() == studio.len() && !drawn.iter().zip(studio).any(|(a, b)| far(a, b)), "{name}\nr-object {drawn:?}\nStudio   {studio:?}");
	}
}

fn grey<const N: usize>(values: [u8; N]) -> [[u8; 3]; N] {
	values.map(|value| [value; 3])
}

/// Without a Sky a frame's parts mirror plain white, lit as their own colour is, Glass as SmoothPlastic; not nothing, nor Roblox's default
/// sky. "By default, ViewportFrame does not include any reflections" is about the sky's; Reflectance still shows.
#[test]
fn reflectance_without_a_sky_mirrors_white() {
	let frames = Frames::new("viewport-reflectance");
	let steps = [0.0, 0.02, 0.1, 0.25, 0.5, 0.75, 1.0];
	let row = |material: u32, color: [u8; 3]| steps.map(|reflectance| (material, color, 0.0, reflectance, 0.0));
	let ambient = Look { ambient: 200, ..LOOK };
	frames.shows("black", &ambient, &row(SMOOTH, BLACK), &grey([8, 29, 63, 100, 142, 173, 200]));
	frames.shows("tan", &ambient, &row(SMOOTH, TAN), &[[158, 96, 48], [160, 98, 56], [164, 110, 78], [170, 130, 108], [180, 156, 146], [190, 180, 174], [200, 200, 200]]);
	frames.shows("black Glass", &ambient, &row(GLASS, BLACK), &grey([8, 30, 64, 100, 142, 174, 200]));
	frames.shows("tan Glass", &ambient, &row(GLASS, TAN), &[[156, 94, 48], [158, 98, 54], [162, 110, 78], [168, 128, 108], [180, 156, 146], [190, 180, 174], [200, 200, 200]]);
	// less than 0 shows as 0 and more than 1 as 1
	let past = |material: u32| [-1.0, -0.1, 1.5, 2.0].map(|reflectance| (material, BLACK, 0.0, reflectance, 0.0));
	frames.shows("past its range", &ambient, &past(SMOOTH), &grey([8, 8, 200, 200]));
	frames.shows("Glass past its range", &ambient, &past(GLASS), &grey([8, 8, 200, 200]));
	frames.shows("no light", &LOOK, &row(SMOOTH, BLACK), &grey([8; 7]));
}

/// Glass reflects white at its rims without a Sky, by the light on it, and a highlight of its own, at every Transparency below 1; what is behind it
/// loses what it reflects.
#[test]
fn glass_without_a_sky_has_white_rims_and_a_highlight() {
	let frames = Frames::new("viewport-glass");
	let turns = [0.0, 48.0, 57.6, 67.2, 76.8];
	let row = |color: [u8; 3], transparency: f32| turns.map(|turn| (GLASS, color, transparency, 0.0, turn));
	let ambient = Look { ambient: 200, ..LOOK };
	for (color, transparency, studio) in [(BLACK, 0.0, [8, 8, 64, 94, 110]), (WHITE, 0.0, [200; 5]), (BLACK, 0.25, [8, 8, 64, 94, 110]), (BLACK, 0.5, [8, 8, 64, 94, 110]), (BLACK, 0.75, [8, 8, 46, 68, 78]), (BLACK, 0.9, [8, 8, 30, 44, 50])] {
		frames.shows(&format!("{color:?} at {transparency}"), &ambient, &row(color, transparency), &grey(studio));
	}
	let before = Look { background: [200, 100, 50], ..ambient };
	frames.shows("white at 0.5 before orange", &before, &row(WHITE, 0.5), &[[214, 114, 64], [214, 114, 64], [242, 154, 108], [250, 174, 134], [250, 180, 144]]);
	frames.shows("tan at 0.75 before orange", &before, &row(TAN, 0.75), &[[186, 82, 38], [186, 82, 38], [214, 116, 74], [226, 134, 94], [228, 140, 104]]);
	let bright = Look { ambient: 255, light: 255, ..LOOK };
	let bright_row = |color: [u8; 3]| [20.8, 32.0, 43.2, 76.8].map(|turn| (GLASS, color, 0.25, 0.0, turn));
	frames.shows("white at 0.25 in more light than white shows", &bright, &bright_row(WHITE), &grey([252, 246, 238, 228]));
	frames.shows("tan at 0.25 in more light than white shows", &bright, &bright_row(TAN), &[[198, 120, 62], [194, 116, 58], [187, 112, 56], [203, 174, 160]]);
	let lit = Look { light: 100, ..LOOK };
	let turns = [0.0, 9.6, 14.4, 19.2, 28.8, 67.2];
	for transparency in [0.0, 0.5, 0.9] {
		let studio = if transparency > 0.5 { [118, 50, 32, 12, 8, 16] } else { [118, 50, 32, 12, 8, 30] };
		frames.shows(&format!("a highlight at {transparency}"), &lit, &turns.map(|turn| (GLASS, BLACK, transparency, 0.0, turn)), &grey(studio));
	}
}

/// A double-sided sheet of Glass reflects and shines from behind as from the front, but doesn't tint what it lets through.
#[test]
fn glass_shows_the_same_light_from_behind() {
	let frames = Frames::new("viewport-glass-sides");
	let sheets = Look { ambient: 200, background: [200, 100, 50], sheets: true, ..LOOK };
	let row = |color: [u8; 3], transparency: f32, turns: [f32; 4]| turns.map(|turn| (GLASS, color, transparency, 0.0, turn));
	let (front, behind) = ([0.0, 20.0, 60.0, 75.0], [180.0, 200.0, 240.0, 255.0]);
	for (name, color, transparency, turns, studio) in [
		("black", BLACK, 0.0, front, grey([8, 8, 80, 110])),
		("black from behind", BLACK, 0.0, behind, grey([8, 8, 82, 110])),
		("black at 0.25", BLACK, 0.25, front, grey([8, 8, 80, 110])),
		("black at 0.25 from behind", BLACK, 0.25, behind, [[106, 58, 32], [106, 58, 32], [164, 124, 102], [180, 144, 128]]),
		("tan at 0.25", TAN, 0.25, front, [[190, 92, 40], [188, 90, 40], [194, 120, 90], [198, 140, 118]]),
		("tan at 0.25 from behind", TAN, 0.25, behind, [[210, 118, 58], [208, 116, 58], [212, 144, 106], [214, 158, 132]]),
		("tan at 0.5", TAN, 0.5, front, [[168, 58, 20], [168, 58, 20], [210, 120, 90], [218, 144, 118]]),
		("tan at 0.5 from behind", TAN, 0.5, behind, [[212, 110, 58], [212, 110, 58], [248, 166, 124], [250, 180, 144]]),
	] {
		frames.shows(name, &sheets, &row(color, transparency, turns), &studio);
	}
	let lit = Look { ambient: 0, light: 200, ..sheets };
	frames.shows("a highlight", &lit, &row(BLACK, 0.0, front), &grey([236, 18, 56, 56]));
	frames.shows("a highlight from behind", &lit, &row(BLACK, 0.0, behind), &grey([236, 18, 58, 56]));
}

/// A Sky lights a frame's world and reflects in it at half of what Lighting's does; Reflectance mirrors all of it. Glass takes the mean of
/// its six sides whichever way it faces.
#[test]
fn a_sky_in_a_frame_gives_half_its_light() {
	let frames = Frames::new("viewport-sky");
	let white = Look { sky: Some([255; 6]), ..LOOK };
	let one = |material: u32, color: [u8; 3], reflectance: f32| [(material, color, 0.0, reflectance, 0.0)];
	frames.shows("black SmoothPlastic", &white, &one(SMOOTH, BLACK, 0.0), &grey([48]));
	frames.shows("black SmoothPlastic beside an Ambient", &Look { ambient: 100, light: 50, ..white }, &one(SMOOTH, BLACK, 0.0), &grey([56]));
	// (an Ambient beside a white Sky adds nothing to Glass)
	let mirroring = [0.02, 0.1, 0.25, 0.5, 0.75].map(|reflectance| (GLASS, BLACK, 0.0, reflectance, 0.0));
	for ambient in [0, 200] {
		frames.shows(&format!("mirroring Glass, Ambient {ambient}"), &Look { ambient, ..white }, &mirroring, &grey([36, 80, 126, 180, 220]));
	}
	// white above, black round and below, the panels tipped up
	let above = Look { sky: Some([0, 0, 0, 0, 0, 255]), tipped: true, ..LOOK };
	let turns = [0.0, 28.8, 48.0, 57.6, 67.2];
	let row = |material: u32, color: [u8; 3], reflectance: f32| turns.map(|turn| (material, color, 0.0, reflectance, turn));
	frames.shows("white SmoothPlastic", &above, &row(SMOOTH, WHITE, 0.0), &grey([88, 126, 158, 172, 180]));
	frames.shows("white Glass", &above, &row(GLASS, WHITE, 0.0), &grey([104, 104, 104, 106, 106]));
	frames.shows("mirroring Glass", &above, &row(GLASS, BLACK, 1.0), &grey([8, 106, 106, 106, 106]));
}
