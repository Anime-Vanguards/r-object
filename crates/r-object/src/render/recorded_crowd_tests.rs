// parity-page: measured-rules group="More particles than one view draws"
//! Which ParticleEmitters are left out of a view that has more than 16,000 particles in it, against a Roblox client (studio-automation
//! ro-issues limit and limit2, graphics quality level 21, two takes each). The scenes and what the client drew of them are in
//! recorded_crowd.txt.

use super::fixture_state::file_uri;
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::constant;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::playback::Birth;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, NumberRange, Vector2};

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

fn recorded() -> Vec<View> {
	let mut views: Vec<View> = Vec::new();
	let across = HEIGHT as f32 * 0.5 / 10f32.to_radians().tan();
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
		// (seen along +Z the picture's right is -X)
		let place = if beside { Vec3::new(x, y, ahead) } else { Vec3::new((WIDTH as f32 * 0.5 - x) * ahead / across, (HEIGHT as f32 * 0.5 - y) * ahead / across, ahead) };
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
			let birth = |index: u64| Birth {
				at: 0.0,
				born: 0.0,
				spawned: 0.0,
				cframe: Affine3A::from_translation(EYE + row.place),
				velocity: Vec3::ZERO,
				spin: Vec3::ZERO,
				stream: (1 << 40) + index,
				index,
				size: Vec3::ZERO,
				follow: None,
			};
			emitter.births = Some(Arc::new((0..row.count).map(birth).collect()));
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
