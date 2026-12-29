// parity-page: measured-rules group="More particles than one view draws"
//! Which ParticleEmitters are left out of a view that has more than 16,000 particles in it, against a Roblox client (studio-automation
//! ro-issues limit and limit2, graphics quality level 21, two takes each). The scenes and what the client drew of them are in
//! recorded_crowd.txt. And how much of that room a Fire, Smoke, Sparkles, ForceField or Explosion takes (limit3 to limit5, recorded_effect_room.txt).

use super::camera::Camera;
use super::fixture_state::file_uri;
use super::particles::{crowded_out, precompute_emitter, simulate};
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::{constant, play};
use super::*;
use crate::scene::ParticleEmitter;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::follow::Follow;
use crate::scene::playback::{Birth, Playback};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, NumberRange, Vector2, Vector3};

const EYE: Vec3 = Vec3::new(3000.0, 500.0, 0.0);
const WIDTH: u32 = 644;
const HEIGHT: u32 = 404;
const NEON: u32 = 288;

struct View {
	name: &'static str,
	/// Its middle from the eye, its width and height
	wall: Option<[f32; 5]>,
	rows: Vec<Row>,
}

struct Row {
	drawn: bool,
	/// Its middle on the picture, unless it is beside it
	pixel: Option<(f32, f32)>,
	/// From the eye
	place: Vec3,
	size: f32,
	count: u64,
	/// NormalId and Speed
	sent: Option<(u32, f32)>,
}

/// The place `ahead` studs along the view that shows at x, y on the picture, from the eye.
fn behind(x: f32, y: f32, ahead: f32) -> Vec3 {
	let across = HEIGHT as f32 * 0.5 / 10f32.to_radians().tan();
	// (seen along +Z the picture's right is -X)
	Vec3::new((WIDTH as f32 * 0.5 - x) * ahead / across, (HEIGHT as f32 * 0.5 - y) * ahead / across, ahead)
}

/// Has the emitter, `place` from the eye, send out `count` still particles at once.
fn send(emitter: &mut ParticleEmitter, place: Vec3, count: u64) {
	let birth = |index: u64| Birth {
		at: 0.0,
		born: 0.0,
		spawned: 0.0,
		cframe: Affine3A::from_translation(EYE + place),
		velocity: Vec3::ZERO,
		spin: Vec3::ZERO,
		stream: (1 << 40) + index,
		index,
		size: Vec3::ZERO,
		follow: None,
	};
	emitter.births = Some(Arc::new((0..count).map(birth).collect()));
}

fn recorded() -> Vec<View> {
	let mut views: Vec<View> = Vec::new();
	for line in include_str!("recorded_crowd.txt").lines().filter(|line| !line.starts_with('#')) {
		if let Some(view) = line.strip_prefix("view ") {
			let (name, wall) = view.split_once(' ').unwrap_or((view, ""));
			let wall: Vec<f32> = wall.split_whitespace().map(|word| word.parse().unwrap()).collect();
			views.push(View { name, wall: wall.try_into().ok(), rows: Vec::new() });
			continue;
		}
		let words: Vec<&str> = line.split(' ').collect();
		let beside = words[1] == "-";
		let numbers: Vec<f32> = words[1 + usize::from(beside)..].iter().filter_map(|word| word.parse().ok()).collect();
		let [x, y, ahead, size, count] = numbers[..5] else { panic!("{line}") };
		let place = if beside { Vec3::new(x, y, ahead) } else { behind(x, y, ahead) };
		let sent = numbers.get(5).map(|&speed| (if words.contains(&"t") { 5 } else { 1 }, speed));
		views.last_mut().expect("a view's name goes first").rows.push(Row { drawn: words[0] == "1", pixel: (!beside).then_some((x, y)), place, size, count: count as u64, sent });
	}
	views
}

/// 24,000 particles and more in 240 emitters: the client draws whole emitters, 16,000 particles of them at most, those nearest to the
/// eye by the nearest point of their box, as far as their Speed and Size take it, and of two as near the one made first. One that no longer
/// fits is left out and the next ones still get their turn; one that is not in the view takes no room, one behind a wall does. r-object
/// 0.34.0 drew them all.
#[test]
fn a_view_of_more_than_16000_particles_leaves_the_farthest_emitters_out() {
	let kit = Kit::new("crowd");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let mut wrong = Vec::new();
	for View { name, wall, rows } in recorded() {
		let mut model = ModelBuilder::new("Crowd");
		let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(EYE), size: Vec3::splat(0.05), transparency: 1.0, ..Default::default() });
		if let Some([x, y, ahead, width, height]) = wall {
			let place = Affine3A::from_translation(EYE + Vec3::new(x, y, ahead));
			model.part(&PartSpec { cframe: place, size: Vec3::new(width, height, 1.0), color: [0; 3], material: NEON, ..Default::default() });
		}
		for row in &rows {
			let point = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(row.place))));
			let (direction, speed) = row.sent.unwrap_or((1, 0.0));
			let emitter = InstanceBuilder::new("ParticleEmitter")
				.with_property("Texture", ContentId::from(file_uri(&white)))
				.with_property("Size", constant(row.size))
				.with_property("Transparency", constant(0.0))
				.with_property("LightEmission", 0.0f32)
				.with_property("LightInfluence", 0.0f32)
				.with_property("EmissionDirection", Enum::from_u32(direction))
				.with_property("Speed", NumberRange::new(speed, speed))
				.with_property("Drag", if row.sent.is_some() { 100.0f32 } else { 0.0 })
				.with_property("Lifetime", NumberRange::new(20.0, 20.0))
				.with_property("SpreadAngle", Vector2::new(0.0, 0.0))
				.with_property("Rate", 0.0f32);
			model.child(point, emitter);
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(scene.particles.len(), rows.len());
		for (emitter, row) in scene.particles.iter_mut().zip(&rows) {
			send(emitter, row.place, row.count);
		}
		let camera = CameraSpec::LookAt { eye: EYE.to_array(), target: (EYE + Vec3::Z * 10.0).to_array(), fov: 20.0 };
		let request = ViewRequest { width: WIDTH, height: HEIGHT, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = kit.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let other = rows.iter().filter(|row| row.pixel.is_some_and(|(x, y)| (images[0].rgba[(y as usize * WIDTH as usize + x as usize) * 4 + 1] > 100) != row.drawn)).count();
		if other > 0 {
			wrong.push(format!("{name}: {other} of {}", rows.len()));
		}
	}
	assert!(wrong.is_empty(), "emitters not as the client drew them: {}", wrong.join(", "));
}

/// An invisible part at the eye with an emitter of still squares for each of these places from it and Sizes.
fn stacks(squares: &[(Vec3, f32)]) -> ModelBuilder {
	let mut model = ModelBuilder::new("Room");
	let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(EYE), size: Vec3::splat(0.05), transparency: 1.0, ..Default::default() });
	for &(place, size) in squares {
		let point = model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(place))));
		let emitter = InstanceBuilder::new("ParticleEmitter")
			.with_property("Size", constant(size))
			.with_property("Speed", NumberRange::new(0.0, 0.0))
			.with_property("Lifetime", NumberRange::new(20.0, 20.0))
			.with_property("SpreadAngle", Vector2::new(0.0, 0.0))
			.with_property("Rate", 0.0f32);
		model.child(point, emitter);
	}
	model
}

/// Which of the emitters the view leaves out.
fn left_out(emitters: &[ParticleEmitter], camera: &Camera) -> Vec<bool> {
	let summaries: Vec<_> = emitters.iter().map(|emitter| precompute_emitter(emitter, &simulate(emitter)).1).collect();
	let out = crowded_out(emitters, &summaries, camera, WIDTH as f32 / HEIGHT as f32, 1.0);
	if out.is_empty() { vec![false; emitters.len()] } else { out }
}

/// The recordings' camera, looking along +Z.
fn standing() -> Affine3A {
	Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(std::f32::consts::PI), EYE)
}

/// A Fire, Smoke, Sparkles, ForceField or Explosion takes room among a view's 16,000 particles too: each of its systems by itself, in turn,
/// with as many particles as a client's has, and an Explosion's from as near as if they reached 150 studs. One ParticleEmitter leaves a
/// known room, then comes the effect, then a row of emitters whose numbers spell what is left. r-object 0.34.0 drew them all.
#[test]
fn an_effect_takes_a_clients_room() {
	let mut wrong = Vec::new();
	for line in include_str!("recorded_effect_room.txt").lines().filter(|line| !line.starts_with('#')) {
		let words: Vec<&str> = line.split(' ').collect();
		let [class, near, ahead, room, first, least, most] = words[..] else { panic!("{line}") };
		let (near, ahead, room): (f32, f32, u64) = (near.parse().unwrap(), ahead.parse().unwrap(), room.parse().unwrap());
		let steps = (0..11).map(|step| (behind(380.0 + 24.0 * step as f32, 60.0, 112.0 + 2.0 * step as f32), 1024 >> step));
		let squares: Vec<(Vec3, u64)> = std::iter::once((behind(30.0, 30.0, near), 16_000 - room)).chain(steps).collect();
		let mut model = stacks(&squares.iter().map(|&(place, _)| (place, 0.0079 * place.z)).collect::<Vec<_>>());
		let place = EYE + behind(170.0, 290.0, ahead);
		let size = Vec3::splat(if class == "ForceField" { 1.0 } else { 0.2 });
		let part = model.part(&PartSpec { name: "Torso".into(), cframe: Affine3A::from_translation(place), size, transparency: 1.0, ..Default::default() });
		let effect = InstanceBuilder::new(class);
		match class {
			"Explosion" => model.child(part, effect.with_property("Position", Vector3::new(place.x, place.y, place.z))),
			"ForceField" => model.child(model.model, effect),
			_ => model.child(part, effect),
		};
		let mut document = model.into_document();
		// (an Explosion 4 frames old, the others in full flow)
		let mut scene = if class == "Explosion" { play(&mut document, Playback { time: 0.067, ..Default::default() }) } else { crate::scene::extract::extract(&document) };
		for (emitter, &(place, count)) in scene.particles.iter_mut().zip(&squares) {
			send(emitter, place, count);
		}
		let out = left_out(&scene.particles, &Camera::perspective(EYE, standing(), 20.0, 0.1));
		assert!(out.len() > squares.len(), "{line}: no effect");
		let left: u64 = squares.iter().zip(&out).skip(1).filter(|&(_, &out)| !out).map(|((_, count), _)| count).sum();
		let as_drawn = match (first, out[0]) {
			("0", first_left_out) => first_left_out,
			(_, true) => false,
			_ => (least.parse().unwrap()..=most.parse().unwrap()).contains(&(room - left)),
		};
		if !as_drawn {
			wrong.push(format!("{line}: first {}, took {}", u8::from(!out[0]), room as i64 - left as i64));
		}
	}
	assert!(wrong.is_empty(), "not as the client drew them:\n{}", wrong.join("\n"));
}

/// A steady emitter on a part that follows the camera (`Follow`) takes its turn where it is drawn. An orthographic view's eye is set far behind
/// where the camera stands: reckoned from there it was out of the view, took no room and was never left out.
#[test]
fn an_emitter_that_follows_an_orthographic_camera_takes_its_turn_where_it_is_drawn() {
	// (Rate 5 and a Lifetime of 20 s: 100 out)
	let emitters = |count: u64| {
		let mut emitters = crate::scene::extract::extract(&stacks(&[(Vec3::Z * 20.0, 1.0), (Vec3::Z * 40.0, 1.0)]).into_document()).particles;
		send(&mut emitters[0], Vec3::Z * 20.0, count);
		(emitters[1].rate, emitters[1].follow) = (5.0, Some(Follow { origin: EYE + Vec3::Z * 40.0, ahead: 40.0, height: Some(0.0), radius: None, levels: 1 }));
		emitters
	};
	for camera in [Camera::perspective(EYE, standing(), 20.0, 0.1), Camera::orthographic(standing(), 30.0)] {
		assert_eq!(left_out(&emitters(16_000), &camera), [false, true], "no room left, the eye at {}", camera.eye);
		assert_eq!(left_out(&emitters(15_950), &camera), [false, true], "room for 50, the eye at {}", camera.eye);
		assert_eq!(left_out(&emitters(15_800), &camera), [false, false], "room for 200, the eye at {}", camera.eye);
	}
}
