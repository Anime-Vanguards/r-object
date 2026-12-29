// parity-page: measured-rules group="Textures on Trails that narrow"
//! Where the texture of a Trail lies that narrows or widens, by its Attachments or by its WidthScale. Against an unmodified
//! Studio, recorded through its documented scripting API and screen captures (studio-public-api ribbons/opens.luau and
//! thins.luau, Studio 0.751.0.7511605): Trails of six segments, 9 studs long, with a stripe every 1.5 studs, seen from straight
//! ahead.

use glam::{Vec2, Vec3};

use super::recorded_trail_length_tests::{Ends, STRETCH, WRAP, images_at, places_at, trail};
use super::recorded_trail_turn_tests::Shown;
use crate::scene::Trail;

/// Attachments so far above and below the middle of the Trail after each step.
fn wide(half: [f32; 7]) -> Ends {
	[1.0, -1.0].map(|up| std::array::from_fn(|step| Vec2::new(step as f32 * 1.5 - 4.5, half[step] * up)))
}

const OPENS: [f32; 7] = [0.3, 0.55, 0.8, 1.05, 1.3, 1.55, 1.8];
const CLOSES: [f32; 7] = [1.8, 1.55, 1.3, 1.05, 0.8, 0.55, 0.3];
const STAYS: [f32; 7] = [1.5; 7];

/// How far apart the Attachments are, FaceCamera, WidthScale at the end of the Trail, and where along the Trail's middle its
/// stripes end and begin, half a repeat of the image further from the head each.
#[rustfmt::skip]
const TRAILS: [([f32; 7], bool, f32, &[f32]); 5] = [
	(OPENS, false, 1.0, &[3.766, 3.014, 2.285, 1.537, 0.804, 0.053, -0.677, -1.424, -2.155, -2.907, -3.639, -4.387]),
	(OPENS, true, 1.0, &[3.777, 3.026, 2.293, 1.542, 0.817, 0.066, -0.666, -1.415, -2.146, -2.897, -3.626, -4.374]),
	(CLOSES, false, 1.0, &[3.766, 3.014, 2.285, 1.537, 0.804, 0.053, -0.677, -1.424, -2.155, -2.907, -3.639, -4.387]),
	(STAYS, false, 0.5, &[3.752, 2.994, 2.253, 1.492, 0.753, -0.009, -0.750, -1.508, -2.247, -3.011, -3.748]),
	(STAYS, true, 0.5, &[3.765, 3.007, 2.266, 1.504, 0.765, 0.004, -0.737, -1.495, -2.238, -2.999, -3.738]),
];

#[test]
fn a_trails_stripes_stay_as_far_apart_where_it_narrows() {
	for (index, (half, face_camera, scale, stripes)) in TRAILS.into_iter().enumerate() {
		let mut trail = trail(wide(half), WRAP, 1.5, 0.0);
		trail.face_camera = face_camera;
		// its oldest point has lived half its Lifetime
		(trail.lifetime, trail.width_scale) = (0.6, vec![(0.0, 1.0, 0.0), (1.0, scale * 2.0 - 1.0, 0.0)]);
		let mut ribbon = Vec::new();
		super::trails::triangles(&trail, Vec3::Z * 60.0, &mut ribbon);
		for (number, &along) in stripes.iter().enumerate() {
			let stripe = (number + 1) as f32 * 0.5;
			let image = images_at(&ribbon, Vec2::new(along, 0.0)).next().expect("the trail covers its middle");
			assert!((image - stripe).abs() < 0.015, "trail {index}: {image} instead of {stripe} at {along}");
		}
	}
}

/// Across a Trail its texture lies flat over each segment's two triangles as well, so where it narrows the image's middle leaves the
/// Trail's, and in a segment that runs to a tip meets its outline half way: a texture that is white in the half of the image on
/// Attachment0's side, from recordings of our own, two takes that are the same to the pixel, seen from straight ahead and 400 studs off.
#[test]
fn a_trails_image_leaves_its_middle_where_it_narrows() {
	let (closes, opens) = ([1.8, 1.5, 1.2, 0.9, 0.6, 0.3, 0.0], [0.0, 0.3, 0.6, 0.9, 1.2, 1.5, 1.8]);
	// one segment from 3.6 studs wide to a tip
	let one: Ends = [1.8, -1.8].map(|up| std::array::from_fn(|step| if step == 0 { Vec2::new(-4.5, up) } else { Vec2::new(4.5, 0.0) }));
	// each Trail, FaceCamera, points in studs, and whether Studio shows white there: with the image's middle on the Trail's it would
	// be the opposite at each
	#[rustfmt::skip]
	let trails: [(Ends, bool, Shown); 10] = [
		(wide(opens), false, &[([-3.66, 0.08], false), ([4.06, 0.05], false), ([0.45, 0.05], false), ([2.25, 0.11], false)]),
		(wide(closes), false, &[([0.78, -0.04], true), ([-4.02, -0.04], true), ([4.06, -0.04], true), ([-1.97, -0.04], true)]),
		(wide(OPENS), false, &[([-0.96, 0.05], false), ([4.0, 0.05], false), ([-3.99, 0.05], false), ([2.01, 0.05], false)]),
		(one, false, &[([-2.25, -0.32], true), ([3.69, -0.07], true), ([0.72, -0.63], true), ([-0.72, -0.07], true)]),
		(wide(closes.map(|half| -half)), false, &[([-3.72, 0.08], true), ([4.06, 0.05], true), ([0.48, 0.05], true), ([2.28, 0.08], true)]),
		(wide(opens), true, &[([3.6, 0.05], false), ([-4.05, 0.05], false), ([-0.44, 0.05], false), ([-2.25, 0.11], false)]),
		(wide(closes), true, &[([-3.87, -0.04], true), ([4.03, -0.04], true), ([0.51, -0.04], true), ([-2.03, -0.04], true)]),
		(wide(OPENS), true, &[([3.66, 0.05], false), ([-3.99, 0.05], false), ([-0.5, 0.05], false), ([-2.25, 0.08], false)]),
		(one, true, &[([1.88, -0.29], true), ([-3.62, -0.07], true), ([-0.9, -0.56], true), ([3.44, -0.11], true)]),
		(wide(closes.map(|half| -half)), true, &[([0.72, -0.04], true), ([-4.02, -0.04], true), ([4.09, -0.04], true), ([-1.94, -0.04], true)]),
	];
	let mut wrong = Vec::new();
	for (index, (ends, face_camera, seen)) in trails.into_iter().enumerate() {
		let trail = Trail { face_camera, ..trail(ends, STRETCH, 1.0, 0.0) };
		let mut ribbon = Vec::new();
		super::trails::triangles(&trail, Vec3::Z * 400.0, &mut ribbon);
		assert!(!ribbon.is_empty(), "trail {index} isn't drawn");
		for &(point, white) in seen {
			if places_at(&ribbon, point.into()).any(|[_, across]| across < 0.5) != white {
				wrong.push((index, point));
			}
		}
	}
	assert!(wrong.is_empty(), "wrong points: {wrong:?}");
}
