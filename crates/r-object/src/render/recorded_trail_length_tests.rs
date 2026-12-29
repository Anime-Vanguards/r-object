// parity-page: measured-rules group="Textures and lengths of Trails whose ends part ways"
//! How long a Trail is whose two Attachments go by different ways, as those of a sword do that swings around its handle: where
//! `Wrap` and `Static` repeat its texture, what `Stretch` stretches it along, and what `MaxLength` leaves of it. Against an
//! unmodified Studio, recorded through its documented scripting API and screen captures (studio-public-api ribbons/wrap.luau,
//! stretch.luau and max.luau, Studio 0.751.0.7511605): flat Trails of six segments with stripes along them, seen from straight
//! ahead.

use glam::{Vec2, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Enum;

use super::beams::BeamVertex;
use super::recorded_trail_turn_tests::{Shown, trail_between};
use crate::scene::Trail;

pub(super) const STRETCH: u32 = 0;
pub(super) const WRAP: u32 = 1;
const STATIC: u32 = 2;

/// Where Attachment0 and Attachment1 are at the start and after each of six steps.
pub(super) type Ends = [[Vec2; 7]; 2];

/// Attachment0 a stud up and Attachment1 a stud down, each going this far to the right by each step.
fn slide(end0: [f32; 6], end1: [f32; 6]) -> Ends {
	[(end0, 1.0), (end1, -1.0)].map(|(steps, y)| std::array::from_fn(|step| Vec2::new(if step == 0 { 0.0 } else { steps[step - 1] } - 4.5, y)))
}

/// Both around one middle by 30 degrees a step, so far from it.
fn around(out: [f32; 2]) -> Ends {
	out.map(|out| std::array::from_fn(|step| Vec2::from_angle((180.0 - step as f32 * 30.0).to_radians()) * out - Vec2::Y * 2.0))
}

const LONG: [f32; 6] = [2.0, 3.0, 5.0, 6.0, 8.0, 9.0];
const SHORT: [f32; 6] = [1.0, 3.0, 4.0, 6.0, 7.0, 9.0];
const EVEN: [f32; 6] = [1.5, 3.0, 4.5, 6.0, 7.5, 9.0];
const STOPS: [f32; 6] = [1.5, 3.0, 4.5, 4.5, 4.5, 4.5];
const WAITS: [f32; 6] = [0.0, 0.0, 0.0, 1.5, 3.0, 4.5];

/// The flat Trail those Attachments leave.
pub(super) fn trail(ends: Ends, mode: u32, texture_length: f32, max_length: f32) -> Trail {
	let builder = InstanceBuilder::new("Trail").with_property("FaceCamera", false).with_property("TextureMode", Enum::from_u32(mode));
	trail_between(ends.map(|places| places.map(|place| place.extend(0.0))), builder.with_property("TextureLength", texture_length).with_property("MaxLength", max_length))
}

/// How far along its image each layer of a ribbon is that covers a point, seen from straight ahead.
pub(super) fn images_at(ribbon: &[BeamVertex], point: Vec2) -> impl Iterator<Item = f32> {
	places_at(ribbon, point).map(|[along, _]| along)
}

/// Where in its image, along and across the ribbon, each layer of it is that covers a point, seen from straight ahead.
pub(super) fn places_at(ribbon: &[BeamVertex], point: Vec2) -> impl Iterator<Item = [f32; 2]> {
	ribbon.chunks_exact(3).filter_map(move |triangle| {
		let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(triangle[corner].position).truncate());
		let area = (b - a).perp_dot(c - a);
		let shares = [(b - point).perp_dot(c - point), (c - point).perp_dot(a - point), (a - point).perp_dot(b - point)].map(|part| part / area);
		let sum = |channel: usize| (0..3).map(|corner| triangle[corner].uvq[channel] * shares[corner]).sum::<f32>();
		shares.iter().all(|share| *share >= 0.0).then(|| [sum(0) / sum(2), sum(1) / sum(2)])
	})
}

/// The points at which a Trail seen from `eye` isn't white where Studio shows white, or is where it doesn't: its texture is white in
/// the first half of each image and nothing in the other.
fn wrong_points(trail: &Trail, eye: Vec3, seen: Shown) -> impl Iterator<Item = [f32; 2]> {
	let mut ribbon = Vec::new();
	super::trails::triangles(trail, eye, &mut ribbon);
	assert!(!ribbon.is_empty(), "the trail isn't drawn");
	seen.iter().filter(move |(point, white)| images_at(&ribbon, (*point).into()).any(|along| along.rem_euclid(1.0) < 0.5) != *white).map(|(point, _)| *point)
}

#[test]
fn a_trail_whose_ends_part_ways_is_as_long_as_in_studio() {
	// each Trail, its TextureMode, TextureLength and MaxLength, points in studs, and whether Studio shows a white stripe there:
	// going by the way of the Trail's middle would show the opposite at each, and for the one around its own middle not cutting it
	// would at the last two
	#[rustfmt::skip]
	let trails: [(Ends, u32, f32, f32, Shown); 21] = [
		(slide(LONG, SHORT), WRAP, 0.75, 0.0, &[([-0.83, 0.82], false), ([-0.83, 0.45], false), ([-0.83, 0.07], false), ([0.82, -0.02], true)]),
		(slide(EVEN, STOPS), WRAP, 0.75, 0.0, &[([0.93, 0.82], false), ([0.52, 0.86], true), ([0.52, 0.48], true), ([0.52, 0.10], true)]),
		(slide(WAITS, EVEN), WRAP, 0.75, 0.0, &[([-4.39, 0.12], false), ([-4.12, -0.26], false), ([-3.84, -0.63], false), ([-3.72, 0.12], false)]),
		(slide(LONG, SHORT), STATIC, 0.75, 0.0, &[([-0.82, 0.82], false), ([-0.82, 0.45], false), ([-0.82, 0.07], false), ([-3.20, 0.84], true)]),
		(around([3.9, 2.1]), WRAP, 0.75, 0.0, &[([0.95, 1.42], false), ([0.95, 1.04], false), ([1.33, 1.33], true), ([-3.43, -0.96], false)]),
		(around([2.1, 3.9]), WRAP, 0.75, 0.0, &[([3.16, -0.76], false), ([0.87, 1.52], false), ([1.24, 1.40], true), ([-1.55, 1.33], true)]),
		(around([3.0, 0.0]), WRAP, 0.75, 0.0, &[([0.69, 0.60], true), ([1.07, 0.49], false), ([0.69, 0.12], true), ([0.69, -0.26], true)]),
		(around([0.0, 3.0]), STATIC, 0.75, 0.0, &[([-0.70, 0.60], false), ([-0.70, 0.22], false), ([-0.70, -0.16], false), ([1.94, -1.15], false)]),
		(slide(LONG, SHORT), STRETCH, 16.0, 0.0, &[([-3.24, 0.86], false), ([-3.24, 0.48], false), ([-0.43, 0.87], false), ([2.67, 0.87], true)]),
		(slide(EVEN, STOPS), STRETCH, 16.0, 0.0, &[([-3.77, 0.91], false), ([-3.77, 0.53], false), ([-3.77, 0.15], false), ([-1.89, 0.93], true)]),
		(slide(WAITS, EVEN), STRETCH, 16.0, 0.0, &[([-4.08, -0.22], true), ([-3.54, 0.14], true), ([-2.97, -0.24], true), ([-2.41, -0.62], true)]),
		(around([3.0, 0.0]), STRETCH, 16.0, 0.0, &[([2.27, -1.29], true), ([2.44, -1.84], true), ([1.29, -1.85], true), ([1.58, 0.12], true)]),
		(around([0.0, 3.0]), STRETCH, 16.0, 0.0, &[([1.48, -0.11], false), ([1.89, -0.52], false), ([0.93, -1.08], false), ([0.28, -0.48], false)]),
		(around([3.0, 0.0]), WRAP, 0.75, 5.0, &[([1.04, 0.50], false), ([-2.54, -1.15], true), ([-2.16, -1.15], true), ([0.68, 0.12], true)]),
		(around([3.9, 2.1]), WRAP, 0.75, 8.0, &[([0.95, 1.42], false), ([0.95, 1.05], false), ([1.33, 1.34], true), ([0.54, 1.59], true)]),
		(around([3.0, 1.0]), WRAP, 0.75, 4.7, &[([1.05, 0.50], false), ([-0.68, 0.65], true), ([-0.88, 0.27], false), ([-0.45, 0.27], true)]),
		(around([1.5, -1.5]), WRAP, 0.75, 3.0, &[([-0.75, -3.05], false), ([0.65, -1.45], false), ([-0.65, -0.8], false), ([0.75, -3.0], false), ([-0.37, -2.26], true)]),
		(slide(LONG, SHORT), WRAP, 0.75, 5.0, &[([0.82, -0.02], true), ([0.80, -0.40], true), ([0.80, -0.77], true), ([1.21, 0.41], false)]),
		(slide(LONG, SHORT), STATIC, 0.75, 5.0, &[([0.81, -0.02], true), ([0.81, -0.40], true), ([0.81, -0.77], true), ([1.21, 0.41], false)]),
		(slide(EVEN, STOPS), WRAP, 0.75, 3.5, &[([0.93, 0.82], false), ([0.52, 0.85], true), ([0.52, 0.48], true), ([0.52, 0.10], true)]),
		(around([3.0, 1.0]), STATIC, 0.75, 4.0, &[([0.76, 0.56], false), ([0.76, 0.18], false), ([1.13, 0.51], true), ([2.54, -0.86], true)]),
	];
	let (mut points, mut wrong) = (0, Vec::new());
	for (index, (ends, mode, texture_length, max_length, seen)) in trails.into_iter().enumerate() {
		points += seen.len();
		wrong.extend(wrong_points(&trail(ends, mode, texture_length, max_length), Vec3::Z * 60.0, seen).map(|point| (index, point)));
	}
	assert!(wrong.is_empty(), "{} of {points} points wrong: {wrong:?}", wrong.len());
	// what MaxLength cut off keeps its place in a Static image: three segments of two studs, by the end that goes further
	assert!((trail(slide(LONG, SHORT), STATIC, 0.75, 5.0).dropped_length - 6.0).abs() < 1e-3);
}

/// The same with `FaceCamera` on, for an end that stands still but for a step to and fro in each frame, and past where `MaxLength`
/// cuts, by recordings of our own: two takes, the same to the pixel, seen from straight ahead and 400 studs off.
#[test]
fn a_trail_that_faces_the_camera_goes_by_its_ends_too() {
	let under = |end0, end1| slide(end0, end1).map(|places| places.map(|place| place * Vec2::new(1.0, -1.0)));
	let to_and_fro = |step: f32| {
		let [end0, end1] = slide([0.0; 6], EVEN);
		[std::array::from_fn(|index| end0[index] + Vec2::X * if index % 2 == 0 { step } else { 0.0 }), end1]
	};
	let halfway = slide(WAITS, EVEN).map(|places| std::array::from_fn(|step| places[step.min(4)]));
	// each Trail, whether it faces the camera, its TextureMode, TextureLength and MaxLength, points in studs, and whether Studio
	// shows a white stripe there. Another rule would show the opposite at each: for the first nine the way of the Trail's middle,
	// for the next five a least way of an end other than 0.001 studs, for the last four a longer Trail.
	#[rustfmt::skip]
	let trails: [(Ends, bool, u32, f32, f32, Shown); 18] = [
		(slide(LONG, SHORT), true, STRETCH, 4.0, 0.0, &[([3.17, 0.88], true), ([-3.32, -0.96], false), ([0.20, -1.02], true), ([-2.28, 0.97], false)]),
		(under(LONG, SHORT), true, STRETCH, 4.0, 0.0, &[([-3.15, -0.90], false), ([3.32, 1.03], true), ([-0.20, 0.99], false), ([2.31, -0.99], true)]),
		(halfway, true, STRETCH, 4.0, 0.0, &[([-3.96, 0.08], false), ([-1.33, -2.39], true), ([-1.05, 2.35], false), ([-1.33, 0.02], true)]),
		(slide(LONG, SHORT), true, WRAP, 0.7, 0.0, &[([-2.75, 0.85], false), ([3.37, -1.02], true), ([0.95, 0.97], false), ([-0.88, -0.89], true)]),
		(slide(LONG, SHORT), true, STATIC, 0.7, 5.0, &[([2.99, 0.35], false), ([0.61, -0.93], true), ([0.94, 0.96], false), ([3.30, -0.99], true)]),
		(around([1.5, -1.5]), true, WRAP, 0.7, 3.0, &[([-0.28, -1.03], false), ([0.37, -3.33], false), ([1.38, -2.10], false), ([-1.41, -1.92], false)]),
		(around([3.0, 0.0]), true, STRETCH, 4.0, 0.0, &[([-1.69, -1.40], true), ([1.64, 0.10], false), ([0.39, -1.55], true), ([-0.50, 0.50], false)]),
		(around([3.0, 0.0]), true, WRAP, 0.7, 0.0, &[([-0.97, -1.22], false), ([1.84, 0.10], true), ([-0.24, 0.80], false), ([-2.75, -1.58], true)]),
		(around([3.0, 1.0]), true, WRAP, 0.7, 4.7, &[([1.10, -0.45], true), ([-0.64, 0.74], false), ([1.16, -2.04], true), ([-0.37, -1.03], false)]),
		(to_and_fro(0.0), false, STRETCH, 4.0, 0.0, &[([-2.81, -0.54], true), ([-0.79, -0.75], false), ([-4.40, -0.69], true), ([-4.34, 0.63], false)]),
		(to_and_fro(1e-5), false, STRETCH, 4.0, 0.0, &[([-3.59, 0.19], true), ([-0.83, -0.73], false), ([-2.33, -0.64], true), ([-4.41, 0.71], false)]),
		(to_and_fro(1e-4), false, STRETCH, 4.0, 0.0, &[([-3.69, -0.24], false), ([-2.62, -0.36], true), ([-1.37, -0.48], false), ([-4.43, -0.42], true)]),
		(to_and_fro(1e-3), false, STRETCH, 4.0, 0.0, &[([-3.31, 0.01], false), ([-0.71, -0.79], true), ([-2.08, -0.73], false), ([-4.41, 0.62], true)]),
		(to_and_fro(1e-5), true, STRETCH, 4.0, 0.0, &[([-0.72, 0.56], true), ([-3.90, -0.67], false), ([-0.87, 3.53], true), ([-2.77, 1.20], false)]),
		(slide(LONG, SHORT), false, STATIC, 0.7, 5.0, &[([-0.18, 0.64], false), ([-4.10, -0.61], false), ([-1.56, -0.92], false)]),
		(slide(LONG, SHORT), true, STATIC, 0.7, 5.0, &[([-3.65, -0.81], false), ([-0.40, 0.96], false), ([-1.51, -0.93], false)]),
		(around([3.0, 1.0]), false, WRAP, 0.7, 4.7, &[([-1.22, -0.60], false), ([-2.84, -1.91], false), ([-1.49, -1.91], false)]),
		(around([1.5, -1.5]), true, WRAP, 0.7, 3.0, &[([-0.68, -1.74], false), ([0.37, -0.63], true), ([1.28, -2.50], false)]),
	];
	let mut wrong = Vec::new();
	for (index, (ends, face_camera, mode, texture_length, max_length, seen)) in trails.into_iter().enumerate() {
		let trail = Trail { face_camera, ..trail(ends, mode, texture_length, max_length) };
		wrong.extend(wrong_points(&trail, Vec3::Z * 400.0, seen).map(|point| (index, point)));
	}
	assert!(wrong.is_empty(), "wrong points: {wrong:?}");
}
