// parity-page: measured-rules group="More particles than one view draws"
//! Which ParticleEmitters are left out of a view that has more than 16,000 particles in it, against a Roblox client (studio-automation
//! ro-issues limit and limit2, graphics quality level 21, two takes each). The scenes and what the client drew of them are in
//! recorded_crowd.txt. And how much of that room a Fire, Smoke, Sparkles, ForceField or Explosion takes (limit3 to limit5, recorded_effect_room.txt).

use super::camera::Camera;
use super::fixture_state::file_uri;
use super::particles::{PreparedParticles, coverage_at, crowded_out, precompute_emitter, simulate};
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
	let particles: Vec<_> = emitters.iter().map(simulate).collect();
	let summaries = emitters.iter().zip(&particles).map(|(emitter, particles)| precompute_emitter(emitter, particles).1).collect();
	let prepared = PreparedParticles { particles, pre: Vec::new(), groups: Vec::new(), summaries, drawn_count: 0 };
	let aspect = WIDTH as f32 / HEIGHT as f32;
	let (out, unseen) = crowded_out(emitters, &prepared, camera, aspect, 1.0);
	// (those the view's count passes over: squares of up to a millionth of it each)
	for index in unseen {
		let particles = &prepared.particles[index];
		assert!(emitters[index].orientation == 1 && !out[index], "{index}");
		assert!(coverage_at(&emitters[index], particles, camera, aspect, 1.0, Vec3::ZERO) <= 1e-6 * particles.len() as f32, "{index}");
	}
	if out.is_empty() { vec![false; emitters.len()] } else { out }
}

/// The quads of a FacingCameraWorldUp emitter that lean reach further than the box it goes by. Of five emitters of 4,000 squares that fill
/// the view from beside it, each one's box off it, four show, and nothing is left for one of 16,000 farther off. Where the squares show
/// nothing they take no room: turned by 45 degrees they miss the view, others lean past its corner, a camera rolled by 90 degrees sees them
/// edge-on, and a ZOffset can bring them behind the eye.
#[test]
fn leaning_squares_from_beside_the_view_take_their_room() {
	// (a view of 2 degrees along -Z)
	let leaning = glam::Mat3::from_cols(Vec3::new(0.28, 0.96, 0.0), Vec3::new(-0.96, 0.28, 0.0), Vec3::Z);
	let of = |axes: glam::Mat3, beside: Vec3, rotation: f32, z_offset: f32| {
		let camera = Camera::perspective(EYE, Affine3A::from_mat3_translation(axes, EYE), 2.0, 0.1);
		let mut emitters = crate::scene::extract::extract(&stacks(&[[(beside, 5.0); 5].as_slice(), &[(Vec3::NEG_Z * 40.0, 1.0)]].concat()).into_document()).particles;
		for emitter in &mut emitters[..5] {
			(emitter.orientation, emitter.rotation, emitter.z_offset) = (1, (rotation, rotation), z_offset);
			send(emitter, beside, 4000);
		}
		send(&mut emitters[5], Vec3::NEG_Z * 40.0, 16_000);
		left_out(&emitters, &camera)
	};
	let beside = Vec3::new(1.228, 8.496, -6.0);
	assert_eq!(of(leaning, beside, 0.0, 0.0), [false, false, false, false, true, true]);
	assert_eq!(of(leaning, beside, 0.0, 5.0), [false, false, false, false, true, true]);
	assert_eq!(of(leaning, beside, 45.0, 0.0), [false; 6]);
	assert_eq!(of(leaning, Vec3::new(3.38, 7.58, -6.0), 0.0, 0.0), [false; 6]);
	assert_eq!(of(glam::Mat3::from_cols(Vec3::Y, Vec3::NEG_X, Vec3::Z), Vec3::new(0.0, 8.0, -6.0), 0.0, 0.0), [false; 6]);
	assert_eq!(of(leaning, beside, 0.0, 10.0), [false; 6]);
}

/// Five emitters of 4,000 still squares `place` from a camera, set up by `set`, and one of 16,000 straight ahead of it at
/// `last`: which of them its view leaves out.
fn five_and_a_large_one(camera: &Camera, place: Vec3, last: f32, set: impl Fn(&mut ParticleEmitter)) -> Vec<bool> {
	let ahead = -Vec3::from(camera.world.matrix3.z_axis) * last;
	let mut emitters = crate::scene::extract::extract(&stacks(&[[(place, 1.0); 5].as_slice(), &[(ahead, 1.0)]].concat()).into_document()).particles;
	for emitter in &mut emitters[..5] {
		set(emitter);
		send(emitter, place, 4000);
	}
	send(&mut emitters[5], ahead, 16_000);
	left_out(&emitters, camera)
}

/// Squares before the near plane or past the far one that a ZOffset brings into the view take their room there, whichever way they face: of
/// five emitters of 4,000 the fifth sits out, and nothing is left for one of 16,000 farther off. Those it leaves out of the view take none.
#[test]
fn squares_a_zoffset_brings_into_the_view_take_their_room() {
	const FIFTH: [bool; 6] = [false, false, false, false, true, true];
	let level = |near: f32| Camera::perspective(EYE, Affine3A::from_translation(EYE), 70.0, near);
	for orientation in [0, 1] {
		let of = |camera: Camera, ahead: f32, size: f32, z_offset: f32| {
			five_and_a_large_one(&camera, Vec3::NEG_Z * ahead, 40.0, |emitter| {
				(emitter.orientation, emitter.z_offset) = (orientation, z_offset);
				emitter.size_keys = vec![(0.0, size, 0.0), (1.0, size, 0.0)];
			})
		};
		// 6 studs ahead of a camera whose near plane is at 10
		for (z_offset, out) in [(-6.0, FIFTH), (-4.5, FIFTH), (0.0, [false; 6]), (-1.0, [false; 6]), (6.0, [false; 6])] {
			assert_eq!(of(level(10.0), 6.0, 1.0, z_offset), out, "Orientation {orientation}, ZOffset {z_offset}");
		}
		// (behind the eye none shows, whatever its ZOffset)
		assert_eq!(of(level(10.0), -20.0, 1.0, -40.0), [false; 6], "Orientation {orientation}, behind the eye");
		// past the far plane at 100,000: the large one is nearer and leaves no room
		for (z_offset, out) in [(12_000.0, [true, true, true, true, true, false]), (0.0, [false; 6]), (3000.0, [false; 6])] {
			assert_eq!(of(level(0.1), 110_000.0, 2000.0, z_offset), out, "Orientation {orientation}, past the far plane, ZOffset {z_offset}");
		}
		// One in the view takes its room by its box, though its ZOffset brings it before the near plane.
		assert_eq!(of(level(10.0), 12.0, 1.0, 5.0), FIFTH, "Orientation {orientation}, moved out of the view");
	}
}

/// A tilted square can have corners less than the near plane ahead and others behind the eye, by its ZOffset or, with one away from the eye,
/// by where it stands: the strip that shows between them (recorded_world_up_tests
/// `a_zoffset_across_the_eye_leaves_a_strip_of_a_tilted_square`) takes its room too. A square facing the camera shows none there.
#[test]
fn a_strip_a_zoffset_leaves_across_the_eye_takes_its_room() {
	let down = glam::Mat3::from_rotation_x(-std::f32::consts::FRAC_PI_4);
	let by_offset = [(10.0, 4.0, 4.0, true), (10.0, 4.0, 3.5, true), (10.0, 4.0, 4.5, true), (9.0, 4.0, 4.0, true), (10.0, 4.0, -1.0, false), (10.0, 4.0, 12.0, false)];
	let by_place = [(10.0, 0.2, -3.0, true), (10.0, 0.2, -4.0, true), (10.0, 0.2, -6.0, true), (10.0, 0.2, 0.0, false), (10.0, 4.0, -4.0, false)];
	for (near, ahead, z_offset, strip) in by_offset.into_iter().chain(by_place) {
		let camera = Camera::perspective(EYE, Affine3A::from_mat3_translation(down, EYE), 70.0, near);
		for orientation in 0..4 {
			let shows = strip && orientation != 0;
			let out = five_and_a_large_one(&camera, down * Vec3::NEG_Z * ahead, 40.0, |emitter| (emitter.orientation, emitter.z_offset) = (orientation, z_offset));
			assert_eq!(out, [false, false, false, false, shows, shows], "near plane at {near}, {ahead} ahead, Orientation {orientation}, ZOffset {z_offset}");
		}
	}
}

/// The same with squares that lean over the view from beside it, each one's box off it: those that show take their room, those that miss the
/// view as they are turned, or are left before the near plane, take none.
#[test]
fn leaning_squares_a_zoffset_brings_past_the_near_plane_take_their_room() {
	let leaning = glam::Mat3::from_cols(Vec3::new(0.28, 0.96, 0.0), Vec3::new(-0.96, 0.28, 0.0), Vec3::Z);
	let camera = |near: f32| Camera::perspective(EYE, Affine3A::from_mat3_translation(leaning, EYE), 2.0, near);
	let of = |near: f32, rotation: f32, z_offset: f32| {
		five_and_a_large_one(&camera(near), Vec3::new(1.228, 8.496, -6.0), 60.0, |emitter| {
			(emitter.orientation, emitter.rotation, emitter.z_offset) = (1, (rotation, rotation), z_offset);
			emitter.size_keys = vec![(0.0, 5.0, 0.0), (1.0, 5.0, 0.0)];
		})
	};
	for (near, rotation, z_offset, shows) in [(40.0, 0.0, -36.0, true), (40.0, 90.0, -36.0, true), (40.0, 45.0, -36.0, false), (40.0, 0.0, 0.0, false), (40.0, 0.0, -30.0, false), (5.0, 0.0, 0.5, true), (5.0, 0.0, 1.5, false)] {
		let out = [false, false, false, false, shows, shows];
		assert_eq!(of(near, rotation, z_offset), out, "near plane at {near}, Rotation {rotation}, ZOffset {z_offset}");
	}
}

/// A square takes its room by its depth as the shader rounds it: here, 6 studs off with ZOffset -3.999998
/// and the near plane at 10, each corner's depth is 9.999998 in separate steps, before the plane, and 10.000006 in the shader's, past it.
#[test]
fn squares_within_rounding_of_the_near_plane_take_their_room() {
	let axes = glam::Mat3::from_cols(Vec3::new(0.8, 0.0, -0.6), Vec3::Y, Vec3::new(0.6, 0.0, 0.8));
	let eye = Vec3::new(58.0, 0.0, 50.75);
	let camera = Camera::perspective(eye, Affine3A::from_mat3_translation(axes, eye), 30.0, 10.0);
	let middle = Vec3::new(54.4, 0.0, 45.95);
	for (rotation, z_offset, shows) in [(0.0, -3.999998, true), (45.0, -3.999998, true), (0.0, -3.99, false), (0.0, -4.01, true)] {
		let mut emitters = crate::scene::extract::extract(&stacks(&[(Vec3::ZERO, 1.0); 6]).into_document()).particles;
		for emitter in &mut emitters {
			(emitter.orientation, emitter.rotation, emitter.z_offset) = (1, (rotation, rotation), z_offset);
			(emitter.cframe.translation, emitter.bursts) = (middle.into(), vec![(0.0, 4000)]);
		}
		(emitters[5].z_offset, emitters[5].bursts) = (0.0, vec![(0.0, 16_000)]);
		emitters[5].cframe.translation = (eye - axes.z_axis * 40.0).into();
		let out = [false, false, false, false, shows, shows];
		assert_eq!(left_out(&emitters, &camera), out, "Rotation {rotation}, ZOffset {z_offset}");
	}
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
