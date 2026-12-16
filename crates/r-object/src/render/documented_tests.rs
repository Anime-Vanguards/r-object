//! What Roblox's documentation states about how surfaces and effects draw, one test per sentence it quotes.
//! The pages are those of create.roblox.com/docs, from github.com/Roblox/creator-docs at 922ac3d7.

use glam::{Affine3A, Quat, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{NumberRange, Vector3};

use super::camera::{Camera, CameraSpec};
use super::particles::{ParticleVertex, quads, simulate};
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::extract::extract;
use crate::scene::playback::{Action, Emit, Motion, MotionKey, Playback};
use crate::scene::{ParticleEmitter, Scene};

/// A camera at +Z looking along -Z: +X is right on the screen and +Y up.
fn front() -> Camera {
	CameraSpec::LookAt { eye: [0.0, 0.0, 20.0], target: [0.0; 3], fov: 70.0 }.place(None, 512, 512)
}

/// The emitter `builder` makes on an attachment of a part standing at `frame`, with one particle `age` seconds old.
fn one_particle(frame: Affine3A, age: f32, builder: InstanceBuilder) -> ParticleEmitter {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), cframe: frame, ..Default::default() });
	let attachment = model.child(holder, InstanceBuilder::new("Attachment"));
	model.child(attachment, builder.with_property("Rate", 0.0f32).with_property("Lifetime", NumberRange::new(4.0, 4.0)).with_property("Speed", NumberRange::new(0.0, 0.0)));
	let mut emitter = extract(&model.into_document()).particles.remove(0);
	emitter.bursts = vec![(age, 1)];
	emitter
}

/// How far the top edge of the one particle's picture is turned clockwise on the screen, in degrees.
fn turned_clockwise(emitter: &ParticleEmitter) -> f32 {
	let mut vertices: Vec<ParticleVertex> = Vec::new();
	quads(emitter, &simulate(emitter), &front(), 1.0, None, &mut vertices);
	let corner = |u: f32, v: f32| vertices.iter().find(|vertex| (vertex.uv[0] - u).abs() < 1e-5 && (vertex.uv[1] - v).abs() < 1e-5).map(|vertex| Vec3::from(vertex.position)).expect("a corner");
	let top = (corner(0.0, 0.0) + corner(1.0, 0.0)) * 0.5 - (corner(0.0, 1.0) + corner(1.0, 1.0)) * 0.5;
	top.x.atan2(top.y).to_degrees()
}

/// ParticleEmitter.Rotation: "determines the range of rotations in degrees for newly emitted particles, measured in degrees. Positive
/// values are in the clockwise direction."
#[test]
fn a_new_particle_is_turned_clockwise_by_its_rotation() {
	for (rotation, speed) in [(30.0f32, 0.0f32), (30.0, 45.0), (-60.0, 0.0)] {
		let emitter = one_particle(Affine3A::IDENTITY, 0.0, InstanceBuilder::new("ParticleEmitter").with_property("Rotation", NumberRange::new(rotation, rotation)).with_property("RotSpeed", NumberRange::new(speed, speed)));
		assert!((turned_clockwise(&emitter) - rotation).abs() < 0.1, "Rotation {rotation}, RotSpeed {speed}: {}", turned_clockwise(&emitter));
	}
}

/// ParticleEmitter.RotSpeed: "angular speeds for newly emitted particles, measured in degrees per second"; the guide: "Negative values
/// cause particles to rotate counter-clockwise."
#[test]
fn a_particle_turns_on_from_its_rotation() {
	for (speed, after) in [(40.0f32, 70.0f32), (-40.0, -10.0)] {
		let emitter = one_particle(Affine3A::IDENTITY, 1.0, InstanceBuilder::new("ParticleEmitter").with_property("Rotation", NumberRange::new(30.0, 30.0)).with_property("RotSpeed", NumberRange::new(speed, speed)));
		assert!((turned_clockwise(&emitter) - after).abs() < 0.1, "RotSpeed {speed}: {}", turned_clockwise(&emitter));
	}
}

/// ParticleEmitter.Acceleration: "It is defined using a Vector3 to determine the acceleration on the global X/Y/Z axes and is measured
/// in studs per second squared."
#[test]
fn acceleration_is_on_the_worlds_axes() {
	let turned = Affine3A::from_rotation_translation(Quat::from_rotation_z(1.2), Vec3::new(1.0, 2.0, 3.0));
	for locked in [false, true] {
		let emitter = one_particle(turned, 1.0, InstanceBuilder::new("ParticleEmitter").with_property("Acceleration", Vector3::new(0.0, -10.0, 0.0)).with_property("LockedToPart", locked));
		let at = simulate(&emitter)[0].position;
		assert!(at.distance(Vec3::new(1.0, -3.0, 3.0)) < 1e-3, "LockedToPart {locked}: {at}");
	}
}

/// A part moved 10 studs a second along X, by the physics or by its CFrame, with an emitter that emits one particle at 0.5 s: the
/// scene at 1.5 s.
fn shed(physics: bool, inheritance: f32) -> Scene {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), ..Default::default() });
	let attachment = model.child(holder, InstanceBuilder::new("Attachment"));
	model.child(
		attachment,
		InstanceBuilder::new("ParticleEmitter")
			.with_name("Shed")
			.with_property("Rate", 0.0f32)
			.with_property("Lifetime", NumberRange::new(4.0, 4.0))
			.with_property("Speed", NumberRange::new(0.0, 0.0))
			.with_property("VelocityInheritance", inheritance),
	);
	let mut document = model.into_document();
	let key = |at: f32| MotionKey { at, cframe: vec![at * 10.0, 0.0, 0.0], easing: Some("Linear".into()), ..Default::default() };
	let motion = vec![Motion { target: "Docs.Holder".into(), keys: vec![key(0.0), key(2.0)], physics_from: physics.then_some(0.0), ..Default::default() }];
	let actions = vec![Action { at: 0.5, target: "Docs.Holder.Attachment.Shed".into(), emit: Some(Emit::Count(1)), ..Default::default() }];
	let playback = Playback { time: 1.5, motion, actions, ..Default::default() };
	let resolved = playback.resolve(&document).expect("a playback");
	let undo = resolved.apply_state(&mut document).expect("its state");
	let mut scene = extract(&document);
	resolved.apply_history(&document, &mut scene);
	undo.restore(&mut document);
	scene
}

/// ParticleEmitter.VelocityInheritance: "A value of 0 means that no velocity is inherited, while a value of 1 means the particle will
/// have the exact same speed as the parent BasePart."
#[test]
fn particles_inherit_their_parts_velocity() {
	for (physics, inheritance, x) in [(true, 1.0f32, 15.0f32), (true, 0.5, 10.0), (true, 0.0, 5.0), (false, 1.0, 5.0)] {
		let scene = shed(physics, inheritance);
		let particles = simulate(&scene.particles[0]);
		assert_eq!(particles.len(), 1);
		assert!((particles[0].position.x - x).abs() < 0.2, "physics {physics}, VelocityInheritance {inheritance}: {}", particles[0].position);
	}
}
