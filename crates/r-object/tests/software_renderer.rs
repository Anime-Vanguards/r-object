//! A scene on the system's software renderer (Windows' WARP), which is what a PC without a graphics card draws with. It compiles every shader on the processor,
//! and a line it can't take ends the program instead of giving an error, so only a run of the program shows it. The other tests draw on the graphics card where
//! there is one. Skips where the system has no software renderer.

use std::process::Command;

use glam::{Affine3A, Vec3};
use r_object::scene::build::{ModelBuilder, PartSpec};

const SIDE: usize = 160;

#[test]
fn a_ball_and_its_shadow_are_drawn_without_a_graphics_card() {
	let root = std::env::temp_dir().join(format!("r-object-software-renderer-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&root);
	std::fs::create_dir_all(&root).unwrap();

	let mut model = ModelBuilder::new("Ball");
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(60.0, 1.0, 60.0), color: [255; 3], ..PartSpec::default() });
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 5.0, 0.0)), size: Vec3::splat(6.0), color: [196, 0, 0], shape: Some(0), ..PartSpec::default() });
	let file = root.join("ball.rbxm");
	std::fs::write(&file, model.to_rbxm().unwrap()).unwrap();

	let out = root.join("out");
	let output = Command::new(env!("CARGO_BIN_EXE_r-object"))
		.env("R_OBJECT_BACKEND", "software")
		.env("R_OBJECT_STATE_DIR", root.join("state"))
		.env("R_OBJECT_STORE", "0")
		.arg("render")
		.arg(&file)
		.args(["--camera", r#"{"mode":"lookAt","eye":[0,40,0.01],"target":[0,0,0],"fov":50}"#, "--size", &format!("{SIDE}x{SIDE}"), "--no-service", "--offline", "--out"])
		.arg(&out)
		.output()
		.unwrap();
	let said = String::from_utf8_lossy(&output.stderr);
	if said.contains("no software GPU adapter is available") {
		eprintln!("skipped: this system has no software renderer");
		let _ = std::fs::remove_dir_all(&root);
		return;
	}
	assert!(output.status.success(), "{}: {said}", output.status);

	let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(out.join("render.png")).unwrap()));
	let mut reader = decoder.read_info().unwrap();
	let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
	let info = reader.next_frame(&mut pixels).unwrap();
	assert_eq!((info.width as usize, info.height as usize), (SIDE, SIDE));
	let bytes = info.line_size / SIDE;
	let at = |x: usize, y: usize| <[u8; 3]>::try_from(&pixels[y * info.line_size + x * bytes..][..3]).unwrap();
	let (ball, floor) = (at(SIDE / 2, SIDE / 2), at(5, 5));
	assert!(ball[0] > 100 && ball[1] < 100, "the ball in the middle: {ball:?}");
	assert!(floor[1] > 150, "the floor in the corner: {floor:?}");
	// (the sky alone lights the shadow, so it's blue: the ball has no green)
	let shaded = (0..SIDE * SIDE).map(|index| at(index % SIDE, index / SIDE)).filter(|pixel| pixel[1] > 120 && u32::from(pixel[0]) * 4 < u32::from(floor[0]) * 3).count();
	assert!(shaded > 100, "{shaded} pixels of the floor are in the ball's shadow");
	let _ = std::fs::remove_dir_all(&root);
}
