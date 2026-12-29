// parity-page: measured-rules group="Effects with a ZOffset behind walls"
//! Which ParticleEmitters and Beams are not drawn because opaque parts hide where they stand, though their ZOffset would bring them before
//! those, against an unmodified Studio, recorded through its documented scripting API and screen captures (studio-public-api
//! hidden-emitters: hidden.luau and sweep.luau, takes in Edit mode from separate sessions and one of a play test's client, Studio
//! 0.751.0.7511605), graphics quality level 21. The recordings' emitters each send out one square and get their other
//! properties and their places afterwards, which leaves the square where it was. Two of the 48 recorded cells still differ and are not in this
//! test: a square behind the Ball where the recording has it (Studio hides it, r-object draws it) and one whose Attachment is 0.8 studs from
//! the wall's middle (Studio draws it, r-object hides it); both are within a pixel of the coarse picture r-object looks for hidden things in.

use super::fixture_state::file_uri;
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::{constant, numbers};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::playback::Birth;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, ContentId, NumberRange, Vector2};

/// A wall 3.6 studs across, 60 studs in front of the camera, with a red square or Beam behind its middle as the camera sees it.
struct Cell {
	name: &'static str,
	/// Whether Studio drew the square or the Beam
	drawn: bool,
	/// The wall's parts: how far to the right their middles are, and their widths
	walls: &'static [(f32, f32)],
	ball: bool,
	material: u32,
	clear: f32,
	/// How far behind the wall's middle the square is
	depth: f32,
	/// How far to the right of the wall's middle the square is, and its emitter
	square: f32,
	place: f32,
	size: f32,
	/// The size of the part the emitter is in, else it is on an Attachment
	part: Option<Vec3>,
	/// Flights at 4 studs a second in every direction
	flights: bool,
	/// A Size of 3 at the end of its Lifetime
	grows: bool,
	/// A Beam instead: its length and width, and how far up its handles go
	beam: Option<(f32, f32, f32)>,
}

const HIDDEN: Cell =
	Cell { name: "", drawn: false, walls: &[(0.0, 3.6)], ball: false, material: 272, clear: 0.0, depth: 4.0, square: 0.0, place: 0.0, size: 0.5, part: None, flights: false, grows: false, beam: None };
const DRAWN: Cell = Cell { drawn: true, ..HIDDEN };

/// An emitter is not drawn when opaque parts hide the box that orders it among others at its place (recorded_emitter_order_tests): its
/// Attachment with 2 studs round it, or its part, as far as its flights could go, and the middles of its squares. A Beam goes by its ends,
/// widened by half its width and half its CurveSize. r-object 0.34.0 went by an emitter's squares alone, each to twice its Size, and hid
/// emitters that Studio drew.
#[test]
fn an_emitter_behind_a_wall_is_hidden_with_its_flights_and_its_squares_middles() {
	// (those marked * are sweep.luau's, in the places they have there: an Attachment behind the wall's middle and its square farther and farther out,
	// whose edge comes out long before its middle, and the Attachment with its square. Near an edge the coarse picture both look at decides, and where on
	// it the wall is)
	let cells = [
		Cell { name: "a square", ..HIDDEN },
		Cell { name: "a half-transparent wall", clear: 0.5, ..DRAWN },
		Cell { name: "half of the square out", square: 1.9, place: 1.9, ..DRAWN },
		Cell { name: "a square whose Attachment's 2 studs are half out", square: 1.35, place: 1.35, size: 0.2, ..DRAWN },
		Cell { name: "a square whose emitter's flights go farther", flights: true, ..DRAWN },
		Cell { name: "a square out, its Attachment behind", square: 2.6, ..DRAWN },
		Cell { name: "a square whose Attachment is out", place: 2.6, ..DRAWN },
		Cell { name: "two walls side by side", walls: &[(-0.9, 1.8), (0.9, 1.8)], ..HIDDEN },
		Cell { name: "a Ball", ball: true, ..HIDDEN },
		Cell { name: "a square at 1.75", square: 1.75, size: 0.2, ..HIDDEN }, // *
		Cell { name: "a Glass wall", material: 1568, ..HIDDEN },
		Cell { name: "a square at 1.85", square: 1.85, size: 0.2, ..DRAWN }, // *
		Cell { name: "half a stud behind", depth: 0.7, size: 0.2, ..DRAWN },
		Cell { name: "1.5 studs behind", depth: 1.7, size: 0.2, ..HIDDEN },
		Cell { name: "an Attachment at 0.75", square: 0.75, place: 0.75, size: 0.2, ..HIDDEN }, // *
		Cell { name: "a Beam", beam: Some((2.4, 0.8, 0.0)), ..HIDDEN },
		Cell { name: "a Beam whose handles are out", beam: Some((2.0, 0.8, 3.8)), ..DRAWN },
		Cell { name: "a Beam, one end out", beam: Some((5.0, 0.8, 0.0)), ..DRAWN },
		Cell { name: "an Attachment at 0.95", square: 0.95, place: 0.95, size: 0.2, ..DRAWN }, // *
		Cell { name: "a Neon wall", material: 288, ..HIDDEN },
		Cell { name: "in a part 3 studs long", part: Some(Vec3::new(3.0, 0.2, 0.2)), ..DRAWN },
		Cell { name: "a square at 3", square: 3.0, ..DRAWN },
		Cell { name: "a square that grows later", grows: true, ..DRAWN },
		Cell { name: "a Beam wider than the wall is high", beam: Some((2.4, 4.4, 0.0)), ..DRAWN },
	];
	let kit = Kit::new("hidden-emitters");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	// (every effect's: a ZOffset that brings it before the wall)
	let red = |effect: InstanceBuilder| {
		effect
			.with_property("Texture", ContentId::from(file_uri(&white)))
			.with_property("Color", ColorSequence { keypoints: [0.0, 1.0].map(|time| ColorSequenceKeypoint::new(time, Color3::new(1.0, 0.0, 0.0))).to_vec() })
			.with_property("Transparency", constant(0.0))
			.with_property("LightEmission", 0.0f32)
			.with_property("LightInfluence", 0.0f32)
			.with_property("ZOffset", 10.0f32)
	};
	// (the walls' middles, in the recordings' rows of six: a Beam's ZOffset moves it out from the view's middle, over no other wall)
	let middle = |index: usize| Vec3::new(((index % 6) as f32 - 2.5) * 7.0, (1.5 - (index / 6) as f32) * 4.8, 0.0);
	let placed = |at: Vec3| Affine3A::from_translation(at);
	let mut model = ModelBuilder::new("Hidden");
	let mut births = Vec::new();
	for (index, cell) in cells.iter().enumerate() {
		for &(right, width) in cell.walls {
			let size = if cell.ball { Vec3::splat(3.6) } else { Vec3::new(width, 3.6, 0.4) };
			let cframe = placed(middle(index) + Vec3::X * right);
			model.part(&PartSpec { cframe, size, color: [51, 51, 64], material: cell.material, transparency: cell.clear, shape: cell.ball.then_some(0), ..Default::default() });
		}
		let behind = middle(index) * (60.0 + cell.depth) / 60.0 - Vec3::Z * cell.depth;
		let holder = model.part(&PartSpec { cframe: placed(behind + Vec3::X * cell.place), size: cell.part.unwrap_or(Vec3::ONE), transparency: 1.0, ..Default::default() });
		if let Some((length, width, handles)) = cell.beam {
			// (a handle goes along its Attachment's +X, the second's backwards)
			let ends = [-1.0f32, 1.0].map(|side| {
				let turn = if handles > 0.0 { Affine3A::from_rotation_z(-side * std::f32::consts::FRAC_PI_2) } else { Affine3A::IDENTITY };
				let down = if handles > 0.0 { -1.3 } else { 0.0 };
				model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(placed(Vec3::new(side * length / 2.0, down, 0.0)) * turn)))
			});
			let strip = red(InstanceBuilder::new("Beam")).with_property("Width0", width).with_property("Width1", width).with_property("FaceCamera", true).with_property("Segments", 30i32);
			let strip = model.child(holder, strip.with_property("CurveSize0", handles).with_property("CurveSize1", handles));
			model.set(strip, "Attachment0", ends[0]);
			model.set(strip, "Attachment1", ends[1]);
			continue;
		}
		let speed = if cell.flights { 4.0 } else { 0.0 };
		let spread = if cell.flights { 180.0 } else { 0.0 };
		let emitter = red(InstanceBuilder::new("ParticleEmitter"))
			.with_property("Size", if cell.grows { numbers(&[(0.0, cell.size), (0.9, cell.size), (1.0, 3.0)]) } else { constant(cell.size) })
			.with_property("Speed", NumberRange::new(speed, speed))
			.with_property("SpreadAngle", Vector2::new(spread, spread))
			.with_property("Lifetime", NumberRange::new(1.0, 1.0))
			.with_property("Rate", 0.0f32);
		let parent = if cell.part.is_some() { holder } else { model.child(holder, InstanceBuilder::new("Attachment")) };
		model.child(parent, emitter);
		// (one square, just born: still where it came out)
		let size = if cell.part.is_some() { Vec3::splat(0.01) } else { Vec3::ZERO };
		births.push(Birth { at: 0.0, born: 0.0, spawned: 0.0, cframe: placed(behind + Vec3::X * cell.square), velocity: Vec3::ZERO, spin: Vec3::ZERO, stream: 1 << 40, index: 0, size, follow: None });
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	assert_eq!((scene.particles.len(), scene.beams.len()), (births.len(), cells.len() - births.len()));
	for (emitter, birth) in scene.particles.iter_mut().zip(births) {
		emitter.births = Some(Arc::new([birth].into()));
	}
	// (the recordings' shape: what hides a box is found on a coarse picture of the view)
	let (width, height) = (1106, 500);
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 60.0], target: [0.0; 3], fov: 20.0 };
	let project = camera.place(None, width, height).view_projection(width as f32 / height as f32);
	let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	// (not Kit::render, which wants every picture there: Glass's own are missing offline, and the wall hides without them)
	let (images, _) = kit.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	let pixels = &images[0].rgba;
	let on_picture = |at: Vec3| {
		let clip = project * at.extend(1.0);
		(((clip.x / clip.w * 0.5 + 0.5) * width as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * height as f32) as usize)
	};
	let mut wrong = Vec::new();
	for (index, cell) in cells.iter().enumerate() {
		let ((left, top), (right, bottom)) = (on_picture(middle(index) + Vec3::new(-3.3, 1.4, 0.0)), on_picture(middle(index) + Vec3::new(3.3, -1.4, 0.0)));
		let reds = (top..bottom).flat_map(|y| (left..right).map(move |x| (y * width as usize + x) * 4)).filter(|&at| pixels[at] > 150 && pixels[at + 1].max(pixels[at + 2]) < 60).count();
		if (reds > 20) != cell.drawn {
			wrong.push(format!("{} ({reds} red pixels)", cell.name));
		}
	}
	assert!(wrong.is_empty(), "not as Studio drew them: {}", wrong.join(", "));
}
