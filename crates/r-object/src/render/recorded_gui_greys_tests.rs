// parity-page: doc-tests area=world-gui
//! How bright a GUI in the world is, against a Roblox 0.751 client recorded with our own automation tool (studio-automation: the scene
//! board's takes of GUIs and texts in the world, sim-53d9d2c, graphics quality level 21, two takes).

use glam::Vec3;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, UDim, UDim2};

use super::documented_tests::{SIDE, Studio, lit};
use crate::scene::build::{ModelBuilder, PartSpec};

/// Brightness, and the greys (of 255) of flat Frames with the level each shows, on boards 2 to 100 studs off in the default fog.
const ROWS: [(f32, &[(u8, i32)]); 4] = [
	(1.0, &[
		(40, 20), (43, 23), (46, 26), (48, 28), (51, 31), (53, 33), (58, 39), (61, 42), (64, 46), (69, 52), (74, 59), (76, 62),
		(81, 68), (87, 77), (97, 91), (99, 93), (107, 104), (110, 108), (117, 117), (128, 130), (138, 142), (145, 149), (148, 153),
		(151, 156), (156, 161), (158, 163), (166, 170), (168, 172), (176, 179), (192, 191), (194, 192), (199, 195), (202, 197),
		(204, 199), (209, 202), (215, 205), (217, 206), (220, 208), (222, 209), (225, 210), (230, 213), (232, 214), (240, 217),
		(243, 218), (253, 222), (255, 223),
	]),
	(2.0, &[(40, 38)]),
	(3.0, &[(40, 53)]),
	(5.0, &[(40, 80)]),
];

/// Frames side by side, and one above the other.
const ACROSS: usize = 8;
const DOWN: usize = 6;
/// A Frame's side, in studs.
const FRAME: f32 = 0.6;

/// A board with a Frame of each grey, in rows from the top left.
fn board(greys: &[(u8, i32)], brightness: f32) -> ModelBuilder {
	let mut gui = InstanceBuilder::new("SurfaceGui").with_property("Brightness", brightness).with_property("LightInfluence", 0.0f32);
	for (at, &(grey, _)) in greys.iter().enumerate() {
		let grey = f32::from(grey) / 255.0;
		let share = |count: usize, place: usize| UDim::new(place as f32 / count as f32, 0);
		gui = gui.with_child(
			InstanceBuilder::new("Frame")
				.with_property("Position", UDim2::new(share(ACROSS, at % ACROSS), share(DOWN, at / ACROSS)))
				.with_property("Size", UDim2::new(share(ACROSS, 1), share(DOWN, 1)))
				.with_property("BackgroundColor3", Color3::new(grey, grey, grey))
				.with_property("BorderSizePixel", 0i32),
		);
	}
	let mut model = ModelBuilder::new("Greys");
	let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(ACROSS as f32 * FRAME, DOWN as f32 * FRAME, 0.2), color: [0; 3], ..Default::default() });
	model.child(board, gui);
	model
}

/// An unlit GUI's white (common.wgsl `WHITE_RADIANCE`) on whole steps of the scene target (`target_steps`) gives the recorded levels: by
/// calculation 45 of these 49 exactly and the others next to them, with a white of 1.9375 41. (The card cuts what it stores to a half float
/// below it, and shows a finished colour as the next level only from about .53 of the way.)
#[test]
fn grey_frames_show_the_recorded_levels() {
	super::plain_frames::draw();
	let studio = Studio::without_an_install("gui-greys");
	// the camera looks along +Z from 10 studs off at 30 degrees; the board's front is 0.1 nearer
	let pixels = SIDE as f32 / (2.0 * 9.9 * 15f32.to_radians().tan());
	let (mut exact, mut off, mut far) = (0, Vec::new(), 0);
	for (brightness, greys) in ROWS {
		let picture = studio.picture(&lit(board(greys, brightness), |_| {}), 0.0);
		for (at, &(grey, level)) in greys.iter().enumerate() {
			let middle = |count: usize, place: usize| (SIDE as f32 * 0.5 + (place as f32 + 0.5 - count as f32 * 0.5) * FRAME * pixels) as usize;
			let ours = picture[(middle(DOWN, at / ACROSS) * SIDE + middle(ACROSS, at % ACROSS)) * 4 + 1] as i32;
			if ours == level {
				exact += 1;
			} else {
				far += usize::from((ours - level).abs() > 1);
				off.push(format!("Brightness {brightness}, grey {grey}: {ours}, recorded {level}"));
			}
		}
	}
	assert!(exact >= 43 && far == 0, "{exact} of 49 exact, {far} more than a level off:\n{}", off.join("\n"));
}
