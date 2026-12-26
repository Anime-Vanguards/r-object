// parity-page: measured-rules group="Textures on Beams that narrow to a tip"
//! Where the texture of a Beam lies that narrows to nothing, or nearly so. Against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api ribbons/tips.luau, Studio 0.751.0.7511605): stripes repeated
//! four times along Beams of one segment, 9 studs long and seen from straight ahead.

use super::beams::{build_cached_beam_curve, triangles};
use crate::scene::beams::Beam;
use glam::{Affine3A, Vec3};

/// `Width0` and `Width1`, `FaceCamera`, and where along the Beam (0 at Attachment0, 1 at Attachment1) each stripe begins or
/// ends: the first at so many repeats of the image, the others half a repeat further each.
#[rustfmt::skip]
const BEAMS: [([f32; 2], bool, f32, &[f32]); 7] = [
	([3.6, 0.0], false, 0.5, &[0.8354, 0.9227, 0.9549, 0.9722, 0.9831, 0.9911, 0.9948]),
	([1.8, 0.0], false, 0.5, &[0.7184, 0.8576, 0.9150, 0.9474, 0.9675, 0.9826, 0.9910]),
	([0.6, 0.0], false, 0.5, &[0.4600, 0.6680, 0.7827, 0.8579, 0.9088, 0.9487, 0.9765]),
	([7.0, 0.0], false, 0.5, &[0.9088, 0.9596, 0.9771, 0.9869, 0.9913, 0.9968, 0.9977]),
	([3.6, 0.05], false, 0.5, &[0.8373, 0.9241, 0.9565, 0.9741, 0.9845, 0.9923, 0.9967]),
	([3.6, 0.0], true, 0.5, &[0.8373, 0.9241, 0.9565, 0.9741, 0.9845, 0.9923, 0.9963]),
	([0.0, 3.6], false, 1.0, &[0.0091, 0.0155, 0.0269, 0.0436, 0.0772, 0.1614]),
];

#[test]
fn a_beam_keeps_its_texture_almost_to_the_tip() {
	for ([width0, width1], face_camera, first, stripes) in BEAMS {
		let beam = Beam {
			path: "Beam".into(),
			referent: rbx_dom_weak::types::Ref::none(),
			attachment0: Affine3A::from_translation(Vec3::X * -4.5),
			attachment1: Affine3A::from_translation(Vec3::X * 4.5),
			color: vec![(0.0, Vec3::ONE), (1.0, Vec3::ONE)],
			transparency: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)],
			brightness: 1.0,
			light_emission: 0.0,
			light_influence: 0.0,
			texture: None,
			texture_length: 2.25,
			texture_mode: 1,
			texture_speed: 0.0,
			texture_offset: 0.0,
			width0,
			width1,
			curve_size0: 0.0,
			curve_size1: 0.0,
			segments: 1,
			face_camera,
			z_offset: 0.0,
		};
		let mut drawn = Vec::new();
		triangles(&beam, Vec3::Z * 60.0, Vec3::Z, &mut drawn);
		assert_eq!(drawn.len(), 6);
		// drawn at all: a trapezoid 9 studs long
		let corner = |index: usize| Vec3::from(drawn[index].position);
		let area = |first: usize| (corner(first + 1) - corner(first)).cross(corner(first + 2) - corner(first)).length() * 0.5;
		assert!((area(0) + area(3) - (width0 + width1) * 4.5).abs() < 1e-3, "{width0} to {width1}");
		let (first_row, last_row) = (drawn[0].uvq, drawn[2].uvq);
		let cached = build_cached_beam_curve(&beam, 1).rows;
		assert_eq!(cached.len(), 2);
		for (row, uvq) in cached.iter().zip([first_row, last_row]) {
			assert_eq!([row.u_base * row.q, row.q], [uvq[0], uvq[2]], "both ways of building it place the image alike");
			let wide = row.half_width * 2.0;
			assert!((wide - if row.point.x < 0.0 { width0 } else { width1 }).abs() < 1e-5, "{width0} to {width1}: {wide} wide at x {}", row.point.x);
		}
		for (index, &along) in stripes.iter().enumerate() {
			let stripe = first + index as f32 * 0.5;
			// where the image has come to at that point: u times its weight over the weight, both even along the segment
			let at = |channel: usize| first_row[channel] + (last_row[channel] - first_row[channel]) * along;
			// a stripe may lie 0.003 of the Beam, a pixel and a half of the picture, from where Studio has it
			let slope = first_row[2] * last_row[2] * 4.0 / (at(2) * at(2));
			let off = (at(0) / at(2) - stripe) / slope;
			assert!(off.abs() < 0.003, "{width0} to {width1}: stripe {stripe} is {off} of the Beam from {along}");
		}
	}
}
