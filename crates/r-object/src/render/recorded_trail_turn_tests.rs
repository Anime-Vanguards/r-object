// parity-page: measured-rules group="Trails with FaceCamera that turn corners"
//! Which way a Trail with FaceCamera lies as its middle turns a corner, turns back or comes towards the camera, and where only
//! its Attachments turn. Against an unmodified Studio, recorded through its documented scripting API and screen captures
//! (studio-public-api ribbons/corners.luau, turns.luau, spins.luau and spots.luau, Studio 0.751.0.7511605): untextured Trails of up
//! to six segments, seen from 60 studs.

use glam::{Vec2, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Ref;

use super::beams::BeamVertex;
use super::recorded_segment_split_tests::image_at;
use super::vfx_docs_tests::play;
use crate::scene::Trail;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::playback::{Motion, MotionKey, Playback};

/// Places in studs, and whether Studio shows what is asked for there.
pub(super) type Shown = &'static [([f32; 2], bool)];

const EYE: Vec3 = Vec3::new(0.0, 0.0, 60.0);

/// Where a Trail's middle goes from where it starts, step by step.
type Middles = &'static [[f32; 3]];

/// The Trail a Trail between Attachments leaves that go these ways.
pub(super) fn trail_between(ends: [[Vec3; 7]; 2], builder: InstanceBuilder) -> Trail {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, ..Default::default() });
	let attachments: [Ref; 2] = ["End0", "End1"].map(|name| model.child(holder, InstanceBuilder::new("Attachment").with_name(name)));
	let strip = model.child(holder, builder.with_name("Trail").with_property("Lifetime", 20.0f32).with_property("MinLength", 0.1f32));
	model.set(strip, "Attachment0", attachments[0]);
	model.set(strip, "Attachment1", attachments[1]);
	let frames: Vec<f32> = (0..7).map(|step| step as f32 * 0.05).collect();
	let motion = ends.iter().enumerate().map(|(end, places)| {
		let keys = frames.iter().zip(places).map(|(&at, place)| MotionKey { at, cframe: place.to_array().into(), easing: Some("Linear".into()), ..Default::default() });
		Motion { target: format!("Docs.Holder.End{end}"), keys: keys.collect(), ..Default::default() }
	});
	play(&mut model.into_document(), Playback { time: 0.3, frames: Some(frames.clone()), motion: motion.collect(), ..Default::default() }).trails.remove(0)
}

/// Where in the picture the scene has its Trail of this number.
fn middle(number: usize) -> Vec3 {
	Vec3::new(((number % 4) as f32 - 1.5) * 10.0, 3.5 - (number / 4) as f32 * 9.0, 0.0)
}

/// The points around a Trail's middle, as the picture has them on the plane through it, that aren't covered as in Studio. `ends` is
/// where its Attachments go.
fn wrong_points(ends: [[Vec3; 7]; 2], middle: Vec3, seen: &[([f32; 2], bool)]) -> Vec<[f32; 2]> {
	let mut ribbon: Vec<BeamVertex> = Vec::new();
	super::trails::triangles(&trail_between(ends, InstanceBuilder::new("Trail").with_property("FaceCamera", true)), EYE, &mut ribbon);
	assert!(!ribbon.is_empty(), "the trail isn't drawn");
	for vertex in &mut ribbon {
		let position = Vec3::from(vertex.position);
		vertex.position = (EYE + (position - EYE) * EYE.z / (EYE.z - position.z)).into();
	}
	seen.iter().filter(|(point, covered)| image_at(&ribbon, middle.truncate() + Vec2::from(*point)).is_some() != *covered).map(|(point, _)| *point).collect()
}

#[test]
fn a_face_camera_trail_turns_corners_as_in_studio() {
	// where each Trail's middle goes (x, y, z towards the camera), and points in studs with whether Studio draws the Trail there:
	// most are the other way with a point square to the way from the one before it to the one after
	#[rustfmt::skip]
	let trails: [&[(Middles, Shown)]; 2] = [&[
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [4.5, 0.0, 0.0], [6.0, 0.0, 0.0], [6.0, 1.5, 0.0]], &[([2.34, 1.03], true), ([2.97, 1.01], false), ([3.49, 0.53], false), ([2.53, 0.46], true)]),
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [4.5, 0.0, 0.0], [4.5, 1.5, 0.0], [4.5, 3.0, 0.0]], &[([0.64, 2.28], true), ([1.50, 2.52], false), ([2.01, 2.07], false), ([0.88, 1.90], true)]),
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 1.5, 0.0], [3.0, 3.0, 0.0], [3.0, 4.5, 0.0]], &[([0.01, 4.01], false), ([0.52, 3.65], false), ([-0.68, 3.32], true)]),
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [4.5, 0.0, 0.0], [6.0, 0.0, 0.0], [6.0, 0.4, 0.0]], &[([3.63, -1.56], true), ([3.02, -0.08], false), ([3.53, -0.56], false), ([-2.73, -0.26], true)]),
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [4.5, 0.0, 0.0], [6.0, 0.0, 0.0], [6.0, 4.0, 0.0]], &[([3.59, -1.56], true), ([1.90, -0.28], true), ([3.01, 3.51], false), ([3.52, 3.01], false), ([2.53, 2.97], true)]),
		(&[[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [6.0, 2.5, 0.0]], &[([3.60, -1.60], true), ([2.36, 2.03], true), ([3.01, 2.02], false), ([3.48, 1.50], false), ([2.54, 1.47], true)]),
		(&[[4.0, 1.0, 0.0]], &[([0.88, 0.89], false), ([1.00, 0.34], false), ([0.52, 0.61], true)]),
		(&[[4.0, 0.0, 0.0], [4.0, 4.0, 0.0]], &[([0.33, 3.52], true), ([1.00, 3.52], false), ([1.51, 3.03], false), ([0.52, 2.97], true)]),
	], &[
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [2.25, 1.3, 0.0], [1.5, 2.6, 0.0]], &[([-2.33, 1.52], true), ([-1.41, 2.14], false), ([-0.90, 1.87], false), ([-1.87, 1.35], true)]),
		(&[[1.5, 0.0, 0.0], [3.0, 0.0, 0.0], [1.7, 0.75, 0.0], [0.4, 1.5, 0.0]], &[([-3.13, 0.10], true), ([-2.39, 1.13], false), ([-1.87, 1.01], false), ([-1.72, 0.51], true)]),
		(&[[2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [2.0, 0.0, 0.0]], &[([0.23, -0.26], false), ([0.74, -0.26], false), ([-2.75, -0.26], true)]),
		(&[[2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 4.0], [4.0, 0.0, 8.0]], &[([3.41, 0.46], false), ([3.07, 0.17], true)]),
		(&[[2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, -4.0], [4.0, 0.0, -8.0]], &[([2.55, 0.49], false), ([2.70, -0.02], false), ([2.17, 0.18], true)]),
		(&[[0.0, 0.0, 4.0], [0.0, 0.0, 8.0], [2.0, 0.0, 8.0], [4.0, 0.0, 8.0]], &[([-4.90, -1.96], true), ([0.57, -1.24], true), ([-2.51, -1.10], false), ([0.15, -2.88], false), ([-3.72, -0.69], true)]),
		(&[[2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 2.0, 3.0], [4.0, 4.0, 6.0]], &[([1.62, 3.35], false), ([2.08, 2.84], false), ([0.91, 2.75], true)]),
		(&[[2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.5, 0.0], [2.0, 3.0, 0.0]], &[([-0.06, 0.10], true), ([-1.02, 2.51], false), ([0.28, -0.24], false), ([-1.76, 1.76], true)]),
	]];
	for (scene, trails) in trails.into_iter().enumerate() {
		for (number, (way, seen)) in trails.iter().enumerate() {
			// the Attachments lie one behind the other: only their distance counts
			let ends = [1.0, -1.0].map(|z| {
				std::array::from_fn(|step| middle(number) + (if step == 0 { Vec3::ZERO } else { Vec3::from(way[(step - 1).min(way.len() - 1)]) }) + Vec3::new(-3.0, -1.0, z))
			});
			let wrong = wrong_points(ends, middle(number), seen);
			assert!(wrong.is_empty(), "scene {scene}, trail {number}: {wrong:?}");
		}
	}
}

#[test]
fn a_face_camera_trail_that_turns_on_the_spot_lies_between_its_attachments() {
	// by how many degrees the Attachments turn each step, how far to the right their middle is after each, and points as above
	#[rustfmt::skip]
	let trails: [(f32, [f32; 6], Shown); 4] = [
		(30.0, [0.0; 6], &[([-1.75, 0.60], true), ([-1.75, 0.09], true)]),
		(30.0, [0.0, 0.0, 0.0, 1.5, 3.0, 4.5], &[([-2.22, -0.65], true), ([-2.10, -0.08], true), ([1.12, 0.75], true)]),
		(30.0, [1.5, 3.0, 4.5, 4.5, 4.5, 4.5], &[([2.75, 0.48], true), ([2.75, -0.03], true), ([2.27, -0.79], false), ([1.74, -0.87], false), ([-1.74, 0.75], true)]),
		(0.0, [0.0, 0.0, 1.5, 3.0, 3.0, 3.0], &[([-1.72, 0.75], true)]),
	];
	for (number, (spin, way, seen)) in trails.into_iter().enumerate() {
		let ends = [1.0, -1.0].map(|up| {
			std::array::from_fn(|step| {
				let (sin, cos) = (step as f32 * spin).to_radians().sin_cos();
				middle(number) + Vec3::new(if step == 0 { 0.0 } else { way[step - 1] } - 2.0 + sin * up, cos * up, 0.0)
			})
		});
		let wrong = wrong_points(ends, middle(number), seen);
		assert!(wrong.is_empty(), "trail {number}: {wrong:?}");
	}
}

#[test]
fn a_recordings_rounding_does_not_turn_a_face_camera_trail() {
	// places as a recording has them, with five decimals
	let recorded = |place: Vec3| (place * 1e5).round() / 1e5;
	let mut wrong = Vec::new();
	// a Trail's middle, how its Attachments lie around it at the start and by how much they turn each step, and points as above
	#[rustfmt::skip]
	let spins: [([f32; 2], f32, f32, Shown); 5] = [
		([-7.25104, 6.95762], -1.2690, 0.4545, &[([-1.28, 0.88], true), ([1.24, -0.98], true), ([-0.22, -1.06], false), ([0.22, 1.06], false)]),
		([2.79875, 6.83736], 1.0200, 0.5137, &[([-0.68, 1.36], true), ([0.70, -1.10], true), ([-0.92, -1.22], false), ([1.00, 0.94], false)]),
		([-12.53532, 2.46005], -0.4328, 0.5871, &[([-1.34, 0.22], true), ([1.36, -0.08], true), ([-0.80, 1.00], false), ([0.76, -0.98], false)]),
		([-2.61363, 2.00553], -3.0366, 0.5987, &[([-0.68, -1.16], true), ([0.64, 1.24], true), ([-1.16, 0.16], false), ([1.18, -0.56], false)]),
		([12.63433, 2.13777], 1.2628, 0.5885, &[([-0.98, 1.00], true), ([1.00, -1.10], true), ([-0.56, -0.74], false), ([0.64, 0.82], false)]),
	];
	for ([x, y], start, turn, seen) in spins {
		let middle = Vec3::new(x, y, 0.0);
		let ends = [1.7, -1.7].map(|out| std::array::from_fn(|step| recorded(middle + Vec2::from_angle(start + turn * step as f32).extend(0.0) * out)));
		wrong.extend(wrong_points(ends, middle, seen).into_iter().map(|point| (middle, point)));
	}
	// a Trail's middle, which way it goes across it, 1.7 studs to either side, before it comes back to it, and points as above
	#[rustfmt::skip]
	let returns: [([f32; 2], f32, Shown); 3] = [
		([-7.39670, -2.56535], 0.8230, &[([-0.68, -0.02], true), ([0.52, 1.00], false), ([0.94, 0.52], false)]),
		([17.53872, -2.40568], 3.0536, &[([0.16, -0.44], true), ([-1.28, -0.62], false), ([-0.50, 0.58], false)]),
		([12.32498, -7.25787], 1.0524, &[([-0.26, 0.28], true), ([0.88, 1.12], false), ([1.00, 1.72], false)]),
	];
	for ([x, y], way, seen) in returns {
		let middle = Vec3::new(x, y, 0.0);
		let across = Vec2::from_angle(way).extend(0.0) * 1.7;
		let ends = [1.0, -1.0].map(|z| std::array::from_fn(|step| recorded(middle + across * [-1.0, 1.0, 0.0][step.min(2)] + Vec3::Z * z)));
		wrong.extend(wrong_points(ends, middle, seen).into_iter().map(|point| (middle, point)));
	}
	assert!(wrong.is_empty(), "{wrong:?}");
}

/// What is left of a trail once its older points are gone lies as if it had begun there, and a head nearer than MinLength turns the
/// point before it as far as one a whole segment on (recorded as parity-inbox-157, two takes: a corner cut by MaxLength and one
/// whose straight expired have the square end of a trail that began at the corner; heads 0.02 to 2.9 studs from the last point at
/// MinLength 3 draw as at MinLength 0).
#[test]
fn a_cut_trail_begins_anew_and_a_short_head_turns_its_end() {
	let corner: Middles = &[[-3.0, -1.0, 0.0], [-2.0, -1.0, 0.0], [-1.0, -1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0]];
	let short_head: Middles = &[[-16.0, 0.0, 0.0], [-12.8, 0.0, 0.0], [-9.6, 0.0, 0.0], [-6.4, 0.0, 0.0], [-3.2, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.02, 0.0]];
	let cases: [(Middles, f32, usize, Shown); 2] = [
		(corner, 3.2, 4, &[([0.9, -0.95], true), ([-0.9, -0.95], true), ([0.9, -1.05], false), ([-0.9, -1.05], false), ([-1.05, 0.0], false), ([0.9, 1.9], true)]),
		(short_head, 0.0, 7, &[([0.4, -0.55], true), ([-1.0, 0.6], true), ([0.4, 0.4], false), ([-0.1, 0.4], false), ([0.0, -0.9], false)]),
	];
	for (middles, max_length, points, seen) in cases {
		let ends = [1.0, -1.0].map(|toward| std::array::from_fn(|step| Vec3::from(middles[step]) + Vec3::Z * toward));
		let trail = trail_between(ends, InstanceBuilder::new("Trail").with_property("FaceCamera", true).with_property("MaxLength", max_length));
		assert_eq!(trail.points.len(), points, "MaxLength {max_length}");
		let mut ribbon: Vec<BeamVertex> = Vec::new();
		super::trails::triangles(&trail, EYE, &mut ribbon);
		let wrong: Vec<_> = seen.iter().filter(|(point, covered)| image_at(&ribbon, Vec2::from(*point)).is_some() != *covered).collect();
		assert!(wrong.is_empty(), "MaxLength {max_length}: {wrong:?}");
	}
}
