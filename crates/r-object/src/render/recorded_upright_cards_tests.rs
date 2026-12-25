// parity-page: measured-rules group="VelocityPerpendicular particles straight up or down"
//! How the image of a flat particle (Orientation VelocityPerpendicular) that goes straight up or down is turned, against an unmodified
//! Studio, recorded through its documented scripting API and screen captures (studio-public-api upright-cards: cards.luau, 931 cards seen
//! from above, takes in Edit mode from separate sessions and one of a play test's client, Studio 0.751.0.7511605), graphics quality level 21.

use super::fixture_state::file_uri;
use super::particles::{quads, simulate};
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::constant;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, NumberRange, Vector3};

/// `Enum.NormalId`
#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
	Right,
	Top,
	Back,
	Left,
	Bottom,
	Front,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
	/// 0.015 studs a second along the face
	Still,
	/// The same with a negative Speed
	Back,
	/// With LockedToPart, its emitter standing still
	Locked,
	/// Pulled back by its Acceleration, for long enough to go the other way
	Falling,
	/// Under Drag
	Drag,
}

/// A particle two seconds after its emitter sent it out.
#[derive(Clone, Copy, Debug)]
struct Card {
	way: Way,
	/// The EmissionDirection
	face: Face,
	/// The emitter's world rotation, as CFrame:GetComponents gives it
	rotation: [f32; 9],
	/// How far the image is turned in Studio seen from above, in degrees clockwise from the world's -Z; None if it is not there
	turn: Option<f32>,
}

/// A flat particle's image has the world's up on top as far as its motion leaves any. Straight up or down only a lean of about 4e-8 is left,
/// from the rounding in its emitter's rotation and in what Studio takes for the faces' directions, and Studio turns the image by that.
/// r-object 0.34.0 took anything within 2.5e-7 of the vertical for the vertical, turned it by the emitter's axes, and left out what an
/// emitter turned by quarters sends along its look vector.
#[test]
fn a_flat_particle_going_straight_up_is_turned_by_the_last_bits_of_its_lean() {
	let cards = [
		Card { way: Way::Still, face: Face::Back, rotation: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0], turn: Some(90.0) },
		Card { way: Way::Still, face: Face::Bottom, rotation: [1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0], turn: Some(180.0) },
		Card { way: Way::Still, face: Face::Top, rotation: [1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0], turn: Some(0.0) },
		Card { way: Way::Still, face: Face::Right, rotation: [0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0], turn: Some(270.0) },
		Card { way: Way::Still, face: Face::Front, rotation: [0.0, -1.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0], turn: None },
		Card { way: Way::Still, face: Face::Front, rotation: [1.0, 0.0, 0.0, 0.0, 1.1924881e-8, 1.0, 0.0, -1.0, 1.1924881e-8], turn: Some(0.0) },
		Card { way: Way::Still, face: Face::Right, rotation: [-5.2125306e-16, -4.371139e-8, 1.0, 1.0, -9.934766e-8, -3.821371e-15, 9.934766e-8, 1.0, 4.371139e-8], turn: Some(336.0) },
		Card { way: Way::Still, face: Face::Back, rotation: [-1.1924881e-8, -1.0, -8.742278e-8, -1.192488e-8, 8.742278e-8, -1.0, 1.0, -1.192488e-8, -1.1924881e-8], turn: Some(318.0) },
		Card { way: Way::Still, face: Face::Top, rotation: [-1.0, 8.742278e-8, 0.0, 8.742278e-8, 1.0, 8.742278e-8, 7.642742e-15, 8.742278e-8, -1.0], turn: Some(296.0) },
		Card { way: Way::Still, face: Face::Left, rotation: [1.9106855e-15, 4.371139e-8, 1.0, 1.0, -4.371139e-8, 0.0, 4.371139e-8, 1.0, -4.371139e-8], turn: Some(45.0) },
		Card { way: Way::Still, face: Face::Bottom, rotation: [-5.2125306e-16, -1.1924881e-8, -1.0, -3.1786506e-8, -1.0, 1.1924881e-8, -1.0, 3.1786506e-8, 1.4220278e-16], turn: Some(135.0) },
		Card { way: Way::Still, face: Face::Top, rotation: [-5.2125306e-16, -4.371139e-8, 1.0, -2.3849761e-8, -1.0, -4.371139e-8, 1.0, -2.3849761e-8, -5.2125306e-16], turn: Some(0.0) },
		Card { way: Way::Still, face: Face::Left, rotation: [1.4220278e-16, 1.1924881e-8, -1.0, 1.0, 7.5497894e-8, 1.0425061e-15, 7.5497894e-8, -1.0, -1.1924881e-8], turn: Some(330.0) },
		Card { way: Way::Still, face: Face::Back, rotation: [7.5497894e-8, 1.0, 4.371139e-8, 3.821371e-15, 4.371139e-8, -1.0, -1.0, 7.5497894e-8, -5.2125306e-16], turn: Some(153.0) },
		Card { way: Way::Still, face: Face::Right, rotation: [4.371139e-8, 1.0, -8.742278e-8, 1.0, -4.371139e-8, 0.0, -3.821371e-15, -8.742278e-8, -1.0], turn: Some(225.0) },
		Card { way: Way::Still, face: Face::Bottom, rotation: [-5.2125306e-16, -4.371139e-8, 1.0, 5.563627e-8, 1.0, 4.371139e-8, -1.0, 5.563627e-8, 1.9106855e-15], turn: Some(57.0) },
		Card { way: Way::Still, face: Face::Front, rotation: [-4.371139e-8, -1.0, 1.1924881e-8, 0.0, 1.1924881e-8, 1.0, -1.0, 4.371139e-8, -5.2125306e-16], turn: Some(270.0) },
		Card { way: Way::Back, face: Face::Right, rotation: [1.9106855e-15, 4.371139e-8, 1.0, 1.0, -4.371139e-8, 0.0, 4.371139e-8, 1.0, -4.371139e-8], turn: Some(315.0) },
		Card { way: Way::Back, face: Face::Top, rotation: [-1.1924881e-8, 1.0425061e-15, -1.0, -8.742278e-8, -1.0, 0.0, -1.0, 8.742278e-8, 1.1924881e-8], turn: Some(206.0) },
		Card { way: Way::Back, face: Face::Back, rotation: [-1.0, 8.742278e-8, 0.0, 3.821371e-15, 4.371139e-8, -1.0, -8.742278e-8, -1.0, -4.371139e-8], turn: Some(63.0) },
		Card { way: Way::Locked, face: Face::Left, rotation: [-1.1924881e-8, 1.0425061e-15, -1.0, 1.0, -4.371139e-8, -1.1924881e-8, -4.371139e-8, -1.0, -5.2125306e-16], turn: Some(216.0) },
		Card { way: Way::Locked, face: Face::Back, rotation: [4.371139e-8, 1.0, -8.742278e-8, -4.3711385e-8, 8.742278e-8, 1.0, 1.0, -4.3711385e-8, 4.371139e-8], turn: Some(116.0) },
		Card { way: Way::Locked, face: Face::Front, rotation: [1.1924881e-8, 1.0, 0.0, 4.371139e-8, -5.2125306e-16, -1.0, -1.0, 1.1924881e-8, -4.371139e-8], turn: Some(0.0) },
		Card { way: Way::Falling, face: Face::Left, rotation: [-1.1924881e-8, 1.0425061e-15, -1.0, 1.0, -4.371139e-8, -1.1924881e-8, -4.371139e-8, -1.0, -5.2125306e-16], turn: Some(36.0) },
		Card { way: Way::Falling, face: Face::Front, rotation: [1.0, -5.563627e-8, 1.1924881e-8, -1.1924881e-8, 1.4220278e-16, 1.0, -5.563627e-8, -1.0, -5.2125306e-16], turn: Some(90.0) },
		Card { way: Way::Falling, face: Face::Bottom, rotation: [4.371139e-8, -3.821371e-15, 1.0, -8.742278e-8, -1.0, 0.0, 1.0, -8.742278e-8, -4.371139e-8], turn: Some(153.0) },
		Card { way: Way::Drag, face: Face::Right, rotation: [4.371139e-8, -3.821371e-15, 1.0, 1.0, -9.934766e-8, -4.371139e-8, 9.934766e-8, 1.0, -5.2125306e-16], turn: Some(319.0) },
		Card { way: Way::Drag, face: Face::Back, rotation: [-1.0, 0.0, -8.742278e-8, -8.742278e-8, -4.371139e-8, 1.0, -3.821371e-15, 1.0, 4.371139e-8], turn: Some(0.0) },
		Card { way: Way::Still, face: Face::Front, rotation: [1.0, 0.0, 1e-19, 1e-19, 0.0, -1.0, 0.0, 1.0, 0.0], turn: None },
		Card { way: Way::Still, face: Face::Front, rotation: [1.0, -1.00000005e-20, 1e-10, 1e-10, 1e-10, -1.0, 0.0, 1.0, 1e-10], turn: Some(135.0) },
		Card { way: Way::Still, face: Face::Front, rotation: [1.0, 0.0, 0.0, 0.0, 1e-18, -1.0, 0.0, 1.0, 1e-18], turn: Some(180.0) },
		Card { way: Way::Still, face: Face::Front, rotation: [1.0, -1e-38, 1e-19, 1e-19, 1e-19, -1.0, 0.0, 1.0, 1e-19], turn: None },
	];
	let kit = Kit::new("upright-cards");
	// (white at the middle of the image's top, nothing elsewhere)
	let mark = kit.state.path().join("mark.png");
	let pixels: Vec<u8> = (0..32 * 32).flat_map(|at| if at / 32 < 12 && (10..22).contains(&(at % 32)) { [255; 4] } else { [255, 255, 255, 0] }).collect();
	crate::output::write_png(&mark, 32, 32, &pixels, false).unwrap();
	const COLUMNS: usize = 8;
	let middle = |index: usize| Vec3::new(((index % COLUMNS) as f32 - 3.5) * 2.0, 0.0, ((index / COLUMNS) as f32 - 1.5) * 2.0);
	let mut model = ModelBuilder::new("Cards");
	for (index, card) in cards.iter().enumerate() {
		let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(middle(index)), size: Vec3::splat(0.05), transparency: 1.0, ..Default::default() });
		let rotation = Affine3A::from_mat3(glam::Mat3::from_cols_array(&card.rotation).transpose());
		let attachment = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(rotation)));
		let sign = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
		let (axis, side) = [(0, 1.0), (1, 1.0), (2, 1.0), (0, -1.0), (1, -1.0), (2, -1.0)][card.face as usize];
		let up = sign(card.rotation[3 + axis] * side);
		let (speed, pull, drag) = match card.way {
			Way::Still | Way::Locked => (0.015f32, 0.0f32, 0.0f32),
			Way::Back => (-0.015, 0.0, 0.0),
			Way::Falling => (0.05, -0.2 * up, 0.0),
			Way::Drag => (0.1, 0.0, 2.0),
		};
		let emitter = InstanceBuilder::new("ParticleEmitter")
			.with_property("Texture", ContentId::from(file_uri(&mark)))
			.with_property("Orientation", Enum::from_u32(3))
			.with_property("EmissionDirection", Enum::from_u32(card.face as u32))
			.with_property("Speed", NumberRange::new(speed, speed))
			.with_property("Acceleration", Vector3::new(0.0, pull, 0.0))
			.with_property("Drag", drag)
			.with_property("LockedToPart", card.way == Way::Locked)
			.with_property("Lifetime", NumberRange::new(1000.0, 1000.0))
			.with_property("Size", constant(1.0))
			.with_property("Transparency", constant(0.0))
			.with_property("LightInfluence", 0.0f32)
			.with_property("Rate", 0.0f32);
		model.child(attachment, emitter);
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	assert_eq!(scene.particles.len(), cards.len());
	for emitter in &mut scene.particles {
		(emitter.bursts, emitter.enabled) = (vec![(2.0, 1)], false);
	}
	let (width, height) = (1000, 500);
	let camera = CameraSpec::LookAt { eye: [0.0, 20.0, 0.01], target: [0.0; 3], fov: 25.0 };
	let view = camera.clone().place(None, width, height);
	let project = view.view_projection(width as f32 / height as f32);
	let on_picture = |at: Vec3| {
		let clip = project * at.extend(1.0);
		glam::Vec2::new((clip.x / clip.w * 0.5 + 0.5) * width as f32, (0.5 - clip.y / clip.w * 0.5) * height as f32)
	};
	let picture = kit.render(&scene, &ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() });
	let mut wrong = Vec::new();
	for (index, (card, emitter)) in cards.iter().zip(&scene.particles).enumerate() {
		// where the mark is on the picture, from its particle's middle
		let particles = simulate(emitter);
		let (at, reach) = (on_picture(particles[0].position), (on_picture(Vec3::X) - on_picture(Vec3::ZERO)).x * 0.8);
		let (mut sum, mut light) = (glam::Vec2::ZERO, 0.0);
		for y in (at.y - reach) as u32..(at.y + reach) as u32 {
			for x in (at.x - reach) as u32..(at.x + reach) as u32 {
				let from = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at;
				let value = if from.length() < reach { picture[((y * width + x) * 3) as usize] } else { 0.0 };
				sum += from * value;
				light += value;
			}
		}
		let drawn = (light > 2000.0).then(|| (sum.x / light).atan2(-sum.y / light).to_degrees());
		// and what the inspection callers get of the same particle
		let mut vertices = Vec::new();
		quads(emitter, &particles, &view, 1.0, None, &mut vertices);
		let quad = vertices.first().map(|_| {
			let up = Vec3::from(vertices[0].position) - Vec3::from(vertices[1].position);
			up.x.atan2(-up.z).to_degrees()
		});
		let off = |turn: Option<f32>| match (turn, card.turn) {
			(Some(turn), Some(studio)) if turn.is_finite() => (turn - studio + 540.0).rem_euclid(360.0) - 180.0,
			(None, None) => 0.0,
			_ => f32::INFINITY,
		};
		if off(drawn).abs() > 4.0 || off(quad).abs() > 2.0 {
			wrong.push(format!("{index}: drawn at {drawn:?}, quad at {quad:?}, {card:?}"));
		}
	}
	assert!(wrong.is_empty(), "{} not as in Studio:\n{}", wrong.len(), wrong.join("\n"));
}
