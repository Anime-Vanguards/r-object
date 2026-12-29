// parity-page: measured-rules group="ParticleEmitters at one place"
//! Which of two ParticleEmitters at one place draws on top, against an unmodified Studio, recorded through its documented scripting API
//! and screen captures (studio-public-api emitter-order: properties.luau, slanted.luau, steps.luau and moved.luau, takes in Edit mode from
//! separate sessions and one of a play test's client, Studio 0.751.0.7511605), graphics quality level 21. The recordings' emitters each
//! send out one square, which stays where it came out. In the first three they get their properties afterwards, so that the order follows
//! from the properties alone; in moved.luau their Attachments go elsewhere afterwards, so that only the squares' places tell them apart.
//! Each scene draws 32 emitters: one more see-through part in view, and Studio drew three of slanted1's 16 pairs the other way round.

use super::fixture_state::file_uri;
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::{constant, numbers};
use super::*;
use crate::render::particles::{precompute_emitter, simulate};
use crate::scene::ParticleEmitter;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::particles::from_box;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, NumberRange, Vector2, Vector3};

/// An emitter whose particles stay where they come out for 20 seconds.
fn still(size: f32) -> InstanceBuilder {
	InstanceBuilder::new("ParticleEmitter")
		.with_property("Size", constant(size))
		.with_property("Speed", NumberRange::new(0.0, 0.0))
		.with_property("Lifetime", NumberRange::new(20.0, 20.0))
		.with_property("SpreadAngle", Vector2::new(0.0, 0.0))
}

/// The scene's emitter, on an Attachment turned this many degrees round Y.
fn on_an_attachment(emitter: InstanceBuilder, turn: f32) -> ParticleEmitter {
	let mut model = ModelBuilder::new("Order");
	let holder = model.part(&PartSpec::default());
	let point = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_rotation_y(turn.to_radians()))));
	model.child(point, emitter);
	crate::scene::extract::extract(&model.into_document()).particles.remove(0)
}

/// Where the eye is from the place of a pair of steps.luau and moved.luau: four in a row, 60 studs in front of the middle.
fn eye_from(pair: usize) -> Vec3 {
	Vec3::new(0.0, 0.0, 60.0) - Vec3::new(((pair % 4) as f32 - 1.5) * 8.4, (1.5 - (pair / 4) as f32) * 4.9, 0.0)
}

/// Of two emitters on one Attachment the one whose box is nearest to the camera draws first, under the other, whichever was made first:
/// the box a flight of its Lifetime, Speed, Drag, Acceleration and SpreadAngle could fill by its largest Size, though its particle has
/// not left yet. Two whose boxes are as near, as those of still emitters of Sizes below 1 are, keep the order they were made in. r-object 0.34.0
/// went by how far the particles alive had moved, on average, and then by Size.
#[test]
fn of_emitters_at_one_place_the_one_that_can_come_nearest_draws_first() {
	let kit = Kit::new("emitter-order");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let range = |least: f32, most: f32| NumberRange::new(least, most);
	// (NormalId Back 2, towards the camera; Front 5, away from it; Right 0)
	let flying = |size: f32, speed: (f32, f32), life: (f32, f32), direction: u32| {
		still(size).with_property("Speed", range(speed.0, speed.1)).with_property("Lifetime", range(life.0, life.1)).with_property("EmissionDirection", Enum::from_u32(direction))
	};
	let once = |size: f32, speed: f32, life: f32, direction: u32| flying(size, (speed, speed), (life, life), direction);
	// (red's emitter, blue's, the recorded colours on top with red's made first and with blue's)
	let rows = || [
		("Size 2 and 1.5", still(2.0), still(1.5), ["blue"; 2]),
		("Size 0.9 and 0.4", still(0.9), still(0.4), ["blue", "red"]),
		("still and flying every way", still(1.5), once(0.8, 4.0, 1.0, 1).with_property("SpreadAngle", Vector2::new(180.0, 180.0)), ["red"; 2]),
		("still and flying away", still(1.5), once(1.5, 3.0, 1.0, 5), ["blue"; 2]),
		("still and flying towards the camera", still(1.5), once(1.0, 3.0, 1.0, 2), ["red"; 2]),
		("flying for 1 and 2 seconds", once(1.5, 2.0, 1.0, 2), once(1.0, 2.0, 2.0, 2), ["red"; 2]),
		("Speed 4 to a Drag of 4, and 2", once(1.0, 4.0, 1.0, 2).with_property("Drag", 4.0f32), once(1.0, 2.0, 1.0, 2), ["red"; 2]),
		("flying sideways, spread to the camera, and Size 2.2", once(0.6, 2.5, 1.0, 0).with_property("SpreadAngle", Vector2::new(0.0, 60.0)), still(2.2), ["blue"; 2]),
		("pulled towards the camera, and Size 2", once(1.0, 0.0, 1.0, 1).with_property("Acceleration", Vector3::new(0.0, 0.0, 4.0)), still(2.0), ["blue"; 2]),
		("Speed 1 to 4, and 2.5", flying(1.0, (1.0, 4.0), (1.0, 1.0), 2), once(1.0, 2.5, 1.0, 2), ["blue"; 2]),
		("Lifetime 0.5 to 2, and 1", flying(1.0, (2.0, 2.0), (0.5, 2.0), 2), once(1.0, 3.0, 1.0, 2), ["blue"; 2]),
		("Size 1 to 2.2 to 1, and 1.5", still(1.0).with_property("Size", numbers(&[(0.0, 1.0), (0.5, 2.2), (1.0, 1.0)])), still(1.5), ["blue"; 2]),
	];
	let place = |row: usize, column: usize| Vec3::new(((row % 3 * 2 + column) as f32 - 2.5) * 5.2, (1.5 - (row / 3) as f32) * 4.8, 0.0);
	let mut model = ModelBuilder::new("Order");
	let holder = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
	for column in 0..2 {
		for (index, (_, red, blue, _)) in rows().into_iter().enumerate() {
			let at = place(index, column);
			let point = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(at))));
			let (red, blue) = (red.with_name("Red"), blue.with_name("Blue"));
			for emitter in if column == 0 { [red, blue] } else { [blue, red] } {
				model.child(point, emitter.with_property("Texture", ContentId::from(file_uri(&white))).with_property("Transparency", constant(0.5)).with_property("Rate", 0.0f32));
			}
		}
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	for emitter in &mut scene.particles {
		// (one square, just born: still where it came out)
		emitter.bursts = vec![(0.0, 1)];
		(emitter.light_influence, emitter.light_emission) = (0.0, 0.0);
		emitter.color = vec![(0.0, if emitter.path.contains("Red") { Vec3::X } else { Vec3::Z })];
	}
	let (width, height) = (720, 480);
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 60.0], target: [0.0; 3], fov: 20.0 };
	let project = camera.place(None, width, height).view_projection(width as f32 / height as f32);
	let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let pixels = kit.render(&scene, &request);
	for (index, (name, _, _, recorded)) in rows().into_iter().enumerate() {
		let drawn = [0, 1].map(|column| {
			let clip = project * place(index, column).extend(1.0);
			let (x, y) = (((clip.x / clip.w * 0.5 + 0.5) * width as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * height as f32) as usize);
			let pixel = &pixels[(y * width as usize + x) * 3..][..3];
			assert!(pixel[0].min(pixel[2]) > 20.0 && (pixel[0] - pixel[2]).abs() > 10.0, "{name}, column {column}: one shows through the other: {pixel:?}");
			if pixel[0] > pixel[2] { "red" } else { "blue" }
		});
		assert_eq!(drawn, recorded, "{name}: on top, with red's emitter made first and then blue's");
	}
}

/// SpreadAngle widens the box to all sides of the way the particles go, whichever face they leave: the faces' directions lean by a hair
/// ([`crate::render::particles::NORMALS`]), the boxes don't, so opposite faces' boxes mirror each other exactly.
#[test]
fn a_spread_widens_an_emitters_box_alike_on_every_face() {
	let boxes: Vec<[f32; 6]> = (0..6)
		.map(|direction| {
			let spread = still(0.1).with_property("Speed", NumberRange::new(10.0, 10.0)).with_property("Lifetime", NumberRange::new(1.0, 1.0)).with_property("SpreadAngle", Vector2::new(30.0, 30.0));
			let (low, high) = on_an_attachment(spread.with_property("EmissionDirection", Enum::from_u32(direction)), 0.0).reach([]);
			// (how far it goes along the particles' way and back, and to the four sides)
			let axis = direction as usize % 3;
			let (ahead, behind) = if direction < 3 { (high[axis], low[axis]) } else { (-low[axis], -high[axis]) };
			let (one, other) = ((axis + 1) % 3, (axis + 2) % 3);
			[ahead, behind, high[one], -low[one], high[other], -low[other]]
		})
		.collect();
	assert!(boxes[0][2] > 4.0, "a spread of 30 degrees reaches {} studs to a side after 10", boxes[0][2]);
	for (direction, sides) in boxes.iter().enumerate() {
		assert!(sides.iter().zip(&boxes[0]).all(|(side, first)| (side - first).abs() < 1e-3), "EmissionDirection {direction}: {sides:?}, and {:?} for Right", boxes[0]);
	}
	for face in 0..3 {
		assert_eq!(boxes[face], boxes[face + 3], "EmissionDirection {face} and the one opposite");
	}
}

/// The same with properties drawn at random, on parts and Attachments turned every way and seen at a slant: the pairs of the recording's
/// 96 whose boxes are nearly as near as each other. Studio drew the one with the nearer box under the other in all 96.
#[test]
// (one part is 3.14 studs high)
#[allow(clippy::approx_constant)]
fn an_emitters_box_is_its_flights_turned_with_it() {
	/// Size, the way its part or Attachment faces (3), Speed (2), Lifetime, Drag, Acceleration (3), SpreadAngle (2), and its part's size
	/// (3), none on an Attachment.
	fn emitter(numbers: &[f32]) -> ParticleEmitter {
		let vector = |first: usize| Vec3::from_slice(&numbers[first..first + 3]);
		let back = -vector(1).normalize();
		let right = Vec3::Y.cross(back).normalize();
		let on_part = numbers.len() > 13;
		let mut model = ModelBuilder::new("Order");
		let turned = Affine3A::from_mat3(glam::Mat3::from_cols(right, back.cross(right), back));
		let holder = model.part(&PartSpec { cframe: turned, size: if on_part { vector(13) } else { Vec3::ONE }, ..Default::default() });
		let parent = if on_part { holder } else { model.child(holder, InstanceBuilder::new("Attachment")) };
		let pull = vector(8);
		let emitter = InstanceBuilder::new("ParticleEmitter")
			.with_property("Size", constant(numbers[0]))
			.with_property("Speed", NumberRange::new(numbers[4], numbers[5]))
			.with_property("Lifetime", NumberRange::new(numbers[6], numbers[6]))
			.with_property("Drag", numbers[7])
			.with_property("Acceleration", Vector3::new(pull.x, pull.y, pull.z))
			.with_property("SpreadAngle", Vector2::new(numbers[11], numbers[12]));
		model.child(parent, emitter);
		crate::scene::extract::extract(&model.into_document()).particles.remove(0)
	}
	// (the pair's place among its scene's 16, the recorded colour on top, red's emitter, blue's)
	let pairs: &[(usize, &str, &[f32], &[f32])] = &[
		(5, "blue", &[1.0, 0.07, 0.27, 0.23, 0.0, 0.0, 2.01, 1.0, 0.0, 0.0, 0.0, 45.0, 45.0, 3.1, 2.14, 1.2], &[2.2, 0.48, -0.04, 0.38, 0.0, 0.0, 2.16, 0.0, 0.0, 0.0, 0.0, 15.0, 15.0]),
		(3, "red", &[1.7, 0.29, 0.3, 0.64, 15.0, 15.0, 2.84, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.16, 1.62, 2.0], &[1.3, -0.2, 0.25, -0.01, 2.0, 3.64, 2.63, 1.0, 5.8, 2.2, -1.4, 0.0, 0.0, 1.24, 1.38, 1.7]),
		(0, "blue", &[2.2, 0.9, -0.21, -0.9, 0.0, 0.0, 0.88, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[1.3, -0.82, -0.15, 0.65, 0.0, 0.0, 1.86, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.66, 5.2, 2.02]),
		(3, "red", &[0.8, 0.12, -0.08, 0.0, 0.0, 0.0, 0.91, 0.0, 0.0, 0.0, 0.0, 45.0, 45.0, 4.74, 5.34, 5.22], &[1.0, 0.87, -0.65, -0.27, 4.0, 4.0, 2.2, 4.0, 0.0, 0.0, 0.0, 45.0, 45.0]),
		(7, "blue", &[1.7, -0.29, -0.01, -0.33, 2.0, 3.31, 2.44, 1.0, 0.0, 0.0, 0.0, 0.0, 180.0], &[1.7, -0.74, 0.95, -0.82, 8.0, 12.36, 0.43, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		(14, "red", &[1.0, -0.19, -0.3, -0.89, 0.0, 0.0, 0.74, 0.0, 0.0, 0.0, 0.0, 180.0, 180.0, 1.76, 2.04, 2.98], &[1.0, -0.46, -0.3, -0.27, 2.0, 2.0, 2.91, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 2.54, 3.06]),
		(10, "blue", &[1.7, 0.85, 0.79, -0.59, 4.0, 4.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[1.7, 0.57, 0.79, -0.69, 1.0, 1.0, 0.67, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		(2, "red", &[0.6, 0.26, 0.58, 0.85, 0.5, 0.5, 0.84, 1.0, 0.0, 0.0, 0.0, 15.0, 15.0], &[1.3, 0.85, -0.8, -0.42, 0.0, 0.0, 2.94, 0.0, 0.0, 0.0, 0.0, 180.0, 180.0]),
		(1, "red", &[3.0, 0.65, -0.3, -0.51, 1.0, 1.0, 1.05, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.76, 1.12, 1.5], &[1.0, 0.11, -0.07, 0.59, 1.0, 1.38, 2.89, 0.0, 0.0, 0.0, 0.0, 45.0, 45.0, 3.22, 1.68, 2.94]),
		(2, "red", &[1.0, 0.88, 1.0, 0.19, 8.0, 8.0, 1.94, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[0.8, 0.09, -0.46, 0.54, 8.0, 8.0, 0.34, 0.0, 3.3, -3.2, -3.7, 0.0, 0.0]),
		(2, "blue", &[3.0, -0.83, 0.42, 0.38, 1.0, 1.61, 0.83, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[0.6, -0.2, 0.04, -0.23, 0.0, 0.0, 0.41, 0.0, 0.0, 0.0, 0.0, 0.0, 180.0, 4.76, 4.04, 2.12]),
		(9, "red", &[4.0, -0.65, 0.99, -0.48, 0.0, 0.0, 2.85, 1.0, 0.0, 0.0, 0.0, 180.0, 180.0], &[1.7, -0.41, 0.86, 0.79, 1.0, 1.0, 0.94, 0.0, 3.0, -2.1, 4.6, 15.0, 15.0, 3.76, 2.52, 5.18]),
		(1, "red", &[1.0, 0.08, 0.14, 0.12, 0.0, 0.0, 0.56, 0.0, 0.0, 0.0, 0.0, 180.0, 180.0], &[1.3, -0.01, 0.06, 0.55, 2.0, 2.0, 2.44, 0.0, 0.0, 0.0, 0.0, 15.0, 15.0]),
		(11, "red", &[0.8, 0.76, 0.51, 0.42, 0.0, 0.0, 0.39, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[1.3, -0.41, -0.33, -0.48, 0.5, 0.68, 1.17, 4.0, 1.4, -5.6, -1.0, 45.0, 45.0]),
		(3, "red", &[1.3, -0.15, 0.1, -0.11, 0.0, 0.0, 0.94, 4.0, 0.0, 0.0, 0.0, 15.0, 15.0], &[3.0, -0.27, 0.18, 0.01, 0.0, 0.0, 2.79, 1.0, 0.0, 0.0, 0.0, 45.0, 45.0]),
		(6, "blue", &[0.6, 0.9, 0.65, 0.12, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 15.0, 15.0, 2.7, 1.52, 2.14], &[1.0, 0.37, -0.03, -0.03, 0.0, 0.0, 2.03, 1.0, 0.0, 0.0, 0.0, 0.0, 180.0]),
		(0, "red", &[0.6, 0.8, 0.63, -0.39, 4.0, 4.27, 2.13, 0.0, 0.0, 0.0, 0.0, 45.0, 45.0], &[4.0, -0.96, 0.74, -0.83, 0.5, 0.65, 1.82, 0.0, 0.0, 0.0, 0.0, 45.0, 45.0, 2.28, 4.04, 5.78]),
		(14, "blue", &[0.8, -0.29, 0.3, 0.27, 0.5, 0.5, 2.16, 0.0, -1.2, -4.8, -5.8, 0.0, 0.0, 1.5, 3.18, 3.5], &[1.7, 0.74, 0.79, 0.03, 0.0, 0.0, 1.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.36, 3.32, 5.0]),
		(6, "blue", &[0.8, -0.36, -0.26, 0.62, 0.0, 0.0, 2.31, 0.0, 0.0, 0.0, 0.0, 15.0, 15.0, 4.62, 3.18, 3.62], &[2.2, -0.75, 0.01, 0.26, 0.0, 0.0, 0.97, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		(4, "blue", &[1.3, -0.98, 0.66, -0.64, 0.0, 0.0, 1.16, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.96, 5.28, 5.74], &[3.0, -0.2, -0.21, -0.04, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0, 0.0, 180.0, 180.0]),
		(6, "red", &[4.0, 0.05, 0.41, -0.79, 0.5, 0.5, 1.56, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0], &[3.0, 0.77, 0.08, -0.55, 4.0, 4.66, 2.53, 4.0, 1.2, 1.2, -5.6, 0.0, 0.0, 4.76, 2.3, 1.74]),
		(12, "blue", &[0.8, -0.31, 0.41, 0.08, 0.5, 0.64, 1.48, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.42, 3.14, 3.16], &[1.0, 0.93, 0.19, 0.91, 1.0, 1.0, 0.88, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		(5, "blue", &[0.8, -0.93, -0.36, 0.55, 4.0, 5.57, 2.32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.36, 5.72, 2.88], &[2.2, 0.38, 0.48, 0.66, 0.5, 0.6, 2.12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
		(14, "blue", &[2.2, 0.73, -0.26, -0.07, 0.5, 0.5, 1.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 5.94, 5.26, 3.12], &[1.3, -0.48, 0.56, -0.15, 8.0, 10.03, 0.4, 0.0, -1.5, -5.7, -5.6, 15.0, 15.0]),
	];
	let eye = Vec3::new(26.0, 16.0, 52.0);
	let right = Vec3::Y.cross(eye).normalize();
	let up = eye.normalize().cross(right);
	for (pair, &(place, recorded, red, blue)) in pairs.iter().enumerate() {
		let at = right * (((place % 4) as f32 - 1.5) * 7.5) + up * ((1.5 - (place / 4) as f32) * 6.4);
		let [red, blue] = [red, blue].map(|numbers| from_box(emitter(numbers).reach([]), eye - at));
		assert_eq!(if blue < red { "red" } else { "blue" }, recorded, "pair {pair}: red's box {red} studs from the eye, blue's {blue}");
	}
}

/// A flight that would turn back goes as far as the furthest of five even steps of its Lifetime, not as far as where it turns: a red
/// emitter's flight towards the camera, pulled back by its Acceleration, against a still blue one. By four or six steps 6 or more of
/// the recording's 16 pairs would tie the other way round, by 200 steps 14.
#[test]
fn a_flight_is_reckoned_in_five_even_steps() {
	// (red's Speed, its Acceleration towards the camera, Drag and Lifetime, blue's Size, the recorded colour on top)
	let pairs = [
		(7.5, -8.2, 3.0, 2.44, 2.67, "blue"),
		(8.1, -10.8, 2.0, 2.43, 2.88, "blue"),
		(8.0, -8.8, 2.0, 2.87, 3.29, "blue"),
		(6.6, -4.9, 3.0, 1.69, 2.5, "blue"),
		(7.8, -9.2, 0.0, 2.73, 3.31, "red"),
		(10.0, -10.5, 3.0, 1.35, 3.11, "blue"),
		(4.9, -11.2, 0.0, 3.0, 1.3, "blue"),
		(9.5, -10.9, 3.0, 2.38, 3.77, "red"),
		(6.2, -2.5, 3.0, 2.41, 3.3, "blue"),
		(7.1, -4.6, 3.0, 2.19, 3.42, "blue"),
		(9.2, -11.9, 0.0, 2.56, 3.81, "red"),
		(8.4, -12.3, 3.0, 1.96, 2.29, "blue"),
		(7.2, -7.9, 0.0, 2.95, 3.13, "red"),
		(8.6, -12.7, 0.0, 2.28, 3.06, "red"),
		(6.7, -6.7, 3.0, 2.98, 2.99, "blue"),
		(8.7, -6.7, 3.0, 1.25, 2.69, "blue"),
	];
	for (pair, (speed, pull, drag, life, size, recorded)) in pairs.into_iter().enumerate() {
		let flying = still(0.6)
			.with_property("EmissionDirection", Enum::from_u32(2))
			.with_property("Speed", NumberRange::new(speed, speed))
			.with_property("Acceleration", Vector3::new(0.0, 0.0, pull))
			.with_property("Drag", drag)
			.with_property("Lifetime", NumberRange::new(life, life));
		let [red, blue] = [flying, still(size)].map(|emitter| from_box(on_an_attachment(emitter, 0.0).reach([]), eye_from(pair)));
		assert_eq!(if blue < red { "red" } else { "blue" }, recorded, "pair {pair}: red's box {red} studs from the eye, blue's {blue}");
	}
}

/// The box holds the places of the particles alive too, whatever their Size, along the world's axes however the emitter is turned: a
/// square left behind by its Attachment counts by where it is. The recording's 64 pairs' closest ones.
#[test]
fn an_emitters_box_holds_the_places_of_its_particles() {
	// (the pair's place among its scene's 16, the recorded colour on top, red's Size, where its square is from the emitter and how that is
	// turned round Y, blue's Size and how far in front its square is)
	let pairs = [
		(13, "red", 0.9, [0.0, 0.0, 3.98], 0.0, 0.1, 4.0),
		(14, "blue", 0.9, [0.0, 0.0, 4.04], 0.0, 0.1, 4.0),
		(7, "red", 0.9, [0.0, 0.0, 3.372], 0.0, 3.0, 0.0),
		(8, "blue", 0.9, [0.0, 0.0, 3.412], 0.0, 3.0, 0.0),
		(3, "red", 0.52, [1.42, 1.05, 4.41], 0.0, 3.72, 0.0),
		(8, "red", 0.5, [-0.16, 0.27, 3.36], 0.0, 3.02, 0.0),
		(13, "red", 0.77, [-0.19, 0.07, 2.92], 0.0, 2.74, 0.0),
		(0, "red", 0.63, [-0.76, -1.08, 4.17], 0.0, 3.55, 0.0),
		(10, "blue", 0.64, [0.21, -1.42, 3.94], 0.0, 3.78, 0.0),
		(2, "blue", 0.84, [2.28, -1.34, 2.95], 0.0, 2.7, 0.0),
		(1, "blue", 0.46, [0.04, 1.27, 3.48], 0.0, 3.1, 0.0),
		(11, "blue", 0.56, [-0.22, -0.15, 2.37], 0.0, 2.03, 0.0),
		(4, "red", 0.73, [-0.19, -0.32, 3.37], 20.0, 3.09, 0.0),
		(5, "red", 0.47, [-1.13, -0.59, 3.21], 60.0, 3.22, 0.0),
		(12, "red", 0.87, [0.15, 1.0, 3.35], 45.0, 2.98, 0.0),
	];
	for (pair, recorded, size, place, turn, other, ahead) in pairs {
		let [red, blue] = [(size, Vec3::from(place), turn), (other, Vec3::Z * ahead, 0.0)].map(|(size, place, turn)| {
			let mut emitter = on_an_attachment(still(size), turn);
			emitter.bursts = vec![(0.0, 1)];
			let mut particles = simulate(&emitter);
			particles[0].position = Vec3::from(emitter.cframe.translation) + place;
			from_box(precompute_emitter(&emitter, &particles).1.reach, eye_from(pair))
		});
		assert_eq!(if blue < red { "red" } else { "blue" }, recorded, "pair {pair}, {size} at {place:?}: red's box {red} studs from the eye, blue's {blue}");
	}
}

/// A negative Drag speeds a flight up without end: its box stays a number, and only as wide as the flight.
#[test]
fn a_flight_that_speeds_up_has_a_box() {
	let away = still(1.0).with_property("Speed", NumberRange::new(1.0, 1.0)).with_property("Drag", -8.0f32).with_property("Acceleration", Vector3::new(0.0, 4.0, 0.0));
	let (low, high) = on_an_attachment(away, 0.0).reach([]);
	assert!(low.is_finite() && high.is_finite() && high.y > 1e6, "{low}, {high}");
	assert!((from_box((low, high), Vec3::X * 60.0) - 59.0).abs() < 1e-3, "{low}, {high}");
}
