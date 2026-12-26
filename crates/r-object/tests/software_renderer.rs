//! A scene on the system's software renderer (Windows' WARP), which is what a PC without a graphics card draws with. It compiles every shader on the processor,
//! and a line it can't take ends the program instead of giving an error, so only a run of the program shows it. The other tests draw on the graphics card where
//! there is one. Skips where the system has no software renderer.

use std::path::{Path, PathBuf};
use std::process::Command;

use glam::{Affine3A, Vec3};
use r_object::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{CFrame, ContentId, Matrix3, NumberRange, NumberSequence, NumberSequenceKeypoint, Vector3};

const SIDE: usize = 160;

/// A folder of the test's own, gone with it
struct Folder(PathBuf);

impl Folder {
	fn new(name: &str) -> Self {
		let root = std::env::temp_dir().join(format!("r-object-software-renderer-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&root);
		std::fs::create_dir_all(&root).unwrap();
		Self(root)
	}
}

impl Drop for Folder {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

/// A model with a floor of `color`, 60 studs square, whose top is at height 0
fn on_a_floor(color: [u8; 3]) -> ModelBuilder {
	let mut model = ModelBuilder::new("Model");
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(60.0, 1.0, 60.0), color, ..PartSpec::default() });
	model
}

/// The picture from 40 studs straight above, [`SIDE`] pixels square, with -Z up. `None` where the system has no software renderer.
fn from_above(root: &Path, model: ModelBuilder) -> Option<Vec<[u8; 3]>> {
	let file = root.join("model.rbxm");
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
		return None;
	}
	assert!(output.status.success(), "{}: {said}", output.status);

	let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(out.join("render.png")).unwrap()));
	let mut reader = decoder.read_info().unwrap();
	let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
	let info = reader.next_frame(&mut pixels).unwrap();
	assert_eq!((info.width as usize, info.height as usize), (SIDE, SIDE));
	let bytes = info.line_size / SIDE;
	Some((0..SIDE * SIDE).map(|index| pixels[index / SIDE * info.line_size + index % SIDE * bytes..][..3].try_into().unwrap()).collect())
}

#[test]
fn a_ball_and_its_shadow_are_drawn_without_a_graphics_card() {
	let root = Folder::new("ball");
	let mut model = on_a_floor([255; 3]);
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 5.0, 0.0)), size: Vec3::splat(6.0), color: [196, 0, 0], shape: Some(0), ..PartSpec::default() });
	let Some(pixels) = from_above(&root.0, model) else { return };
	let (ball, floor) = (pixels[SIDE / 2 * SIDE + SIDE / 2], pixels[5 * SIDE + 5]);
	assert!(ball[0] > 100 && ball[1] < 100, "the ball in the middle: {ball:?}");
	assert!(floor[1] > 150, "the floor in the corner: {floor:?}");
	// (the sky alone lights the shadow, so it's blue: the ball has no green)
	let shaded = pixels.iter().filter(|pixel| pixel[1] > 120 && u32::from(pixel[0]) * 4 < u32::from(floor[0]) * 3).count();
	assert!(shaded > 100, "{shaded} pixels of the floor are in the ball's shadow");
}

/// A Beam and a particle that the world lights: their shaders take the sun's shade from the same code as the surfaces' (shadow.wgsl), which this renderer once
/// ran out of stack on.
#[test]
fn a_lit_beam_and_a_lit_particle_are_drawn_without_a_graphics_card() {
	let root = Folder::new("effects");
	let white = root.0.join("white.png");
	let mut image = png::Encoder::new(std::fs::File::create(&white).unwrap(), 4, 4);
	image.set_color(png::ColorType::Rgba);
	image.write_header().unwrap().write_image_data(&[255; 64]).unwrap();
	let white = ContentId::from(format!("file:///{}", white.display().to_string().replace('\\', "/").trim_start_matches('/')));
	let constant = |value: f32| NumberSequence { keypoints: [0.0, 1.0].map(|time| NumberSequenceKeypoint::new(time, value, 0.0)).to_vec() };

	let mut model = on_a_floor([20; 3]);
	let [below, above] = [8.0, -8.0].map(|z| model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 4.0, z)), size: Vec3::splat(0.1), transparency: 1.0, cast_shadow: false, ..PartSpec::default() }));
	let ends = [-12.0, 12.0].map(|x| model.child(below, InstanceBuilder::new("Attachment").with_property("CFrame", CFrame::new(Vector3::new(x, 0.0, 0.0), Matrix3::identity()))));
	let effect = |class: &str| InstanceBuilder::new(class).with_property("LightInfluence", 1.0f32).with_property("Texture", white.clone()).with_property("Transparency", constant(0.0));
	let beam = model.child(below, effect("Beam").with_property("Width0", 4.0f32).with_property("Width1", 4.0f32).with_property("FaceCamera", true));
	model.set(beam, "Attachment0", ends[0]);
	model.set(beam, "Attachment1", ends[1]);
	model.child(above, effect("ParticleEmitter").with_property("Size", constant(4.0)).with_property("Speed", NumberRange::new(0.0, 0.0)));

	let Some(pixels) = from_above(&root.0, model) else { return };
	// (4 studs up and 8 to the side are 38 pixels from the middle)
	let at = |y: usize| pixels[y * SIDE + SIDE / 2];
	for (what, pixel) in [("the beam", at(SIDE / 2 + 38)), ("the particle", at(SIDE / 2 - 38))] {
		assert!(pixel.iter().all(|&level| level > 150), "{what} in the sun: {pixel:?}");
	}
	assert!(at(SIDE / 2).iter().all(|&level| level < 100), "the floor between them: {:?}", at(SIDE / 2));
}
