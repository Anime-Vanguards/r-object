// parity-page: measured-rules group="How a Beam's segments are split"
//! Along which of its two diagonals a segment of a Beam is cut into triangles, which shows in the texture of every curve: its
//! stripes bend there. Against an unmodified Studio, recorded through its documented scripting API and screen captures
//! (studio-public-api ribbons/bends.luau, Studio 0.751.0.7511605): Beams that curve, with stripes repeated along them, seen from
//! straight ahead. Trails are cut the same way (ribbons/swings.luau).

use super::beams::{BeamVertex, triangles};
use crate::scene::beams::Beam;
use crate::scene::trails::TrailPoint;
use glam::{Affine3A, Vec2, Vec3};

/// Places on a Beam, and whether Studio shows a stripe there.
type Shown = &'static [([f32; 2], bool)];

/// An Attachment so far to the side and turned by so many degrees.
fn end(x: f32, turn: f32) -> Affine3A {
	Affine3A::from_translation(Vec3::new(x, -1.5, 0.0)) * Affine3A::from_rotation_z(turn.to_radians())
}

/// A flat Beam, white along the first half of each half stud.
fn striped() -> Beam {
	Beam {
		path: "Beam".into(),
		referent: rbx_dom_weak::types::Ref::none(),
		attachment0: Affine3A::IDENTITY,
		attachment1: Affine3A::IDENTITY,
		color: vec![(0.0, Vec3::ONE), (1.0, Vec3::ONE)],
		transparency: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)],
		brightness: 1.0,
		light_emission: 0.0,
		light_influence: 0.0,
		texture: None,
		texture_length: 0.5,
		texture_mode: 1,
		texture_speed: 0.0,
		texture_offset: 0.0,
		width0: 1.1,
		width1: 1.1,
		curve_size0: 0.0,
		curve_size1: 0.0,
		segments: 1,
		face_camera: false,
		z_offset: 0.0,
	}
}

/// How far along its image a ribbon is at a point it covers, seen from straight ahead.
fn image_at(ribbon: &[BeamVertex], point: Vec2) -> Option<f32> {
	ribbon.chunks_exact(3).find_map(|triangle| {
		let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(triangle[corner].position).truncate());
		let area = (b - a).perp_dot(c - a);
		let shares = [(b - point).perp_dot(c - point), (c - point).perp_dot(a - point), (a - point).perp_dot(b - point)].map(|part| part / area);
		let sum = |channel: usize| (0..3).map(|corner| triangle[corner].uvq[channel] * shares[corner]).sum::<f32>();
		shares.iter().all(|share| *share >= 0.0).then(|| sum(0) / sum(2))
	})
}

#[test]
fn a_curved_beam_bends_its_stripes_where_studio_does() {
	// each Beam, points of it (studs to the right of its middle and up), and whether Studio shows a white stripe there: all of
	// them lie where the other diagonal would show the opposite
	#[rustfmt::skip]
	let beams: [(Beam, Shown); 7] = [
		(Beam { attachment0: end(-1.5, 89.9), attachment1: end(1.5, -89.9), curve_size0: 4.0, curve_size1: 4.0, segments: 12, ..striped() }, &[([-1.58, -0.96], false), ([1.43, -0.17], false), ([-1.43, -0.24], true), ([1.57, -0.89], true), ([0.56, 1.32], true), ([0.94, 1.01], true), ([1.19, 0.60], true)]),
		(Beam { attachment0: end(-1.5, 89.9), attachment1: end(1.5, -89.9), curve_size0: 4.0, curve_size1: 4.0, segments: 4, ..striped() }, &[([-0.49, 1.23], false), ([0.35, 1.39], false), ([1.11, -0.89], false), ([1.48, -0.89], false), ([-1.69, -1.01], false), ([-1.31, -1.01], false), ([0.52, 1.01], true)]),
		(Beam { attachment0: end(-1.5, 89.9), attachment1: end(1.5, -89.9), curve_size0: 4.0, curve_size1: 4.0, segments: 6, ..striped() }, &[([-1.04, 0.70], true), ([1.02, 0.67], false), ([-1.55, -0.38], false), ([1.55, -0.39], true), ([-1.52, -0.75], true), ([1.50, -0.77], false), ([-0.35, 1.40], true)]),
		(Beam { attachment0: end(-2.5, 60.0), attachment1: end(2.5, -60.0), curve_size0: 2.0, curve_size1: 6.0, segments: 8, ..striped() }, &[([2.02, -0.67], true), ([1.12, 0.58], true), ([1.94, -1.04], false), ([-0.42, 1.25], false), ([0.31, 1.25], true), ([-1.59, 0.34], false), ([1.87, -0.02], true)]),
		(Beam { attachment0: end(-1.5, 89.9), attachment1: end(1.5, -89.9), curve_size0: 4.0, curve_size1: 0.0, segments: 12, ..striped() }, &[([-1.65, -0.91], false), ([-1.27, -1.08], false), ([-0.11, 0.24], true), ([-1.48, -0.09], true), ([-1.46, -0.47], false), ([1.28, -1.05], false), ([-1.72, -1.29], true)]),
		(Beam { attachment0: end(-2.0, 45.0), attachment1: end(2.0, -45.0), curve_size0: 4.0, curve_size1: 4.0, segments: 12, ..striped() }, &[([-1.16, -0.57], true), ([-1.70, -1.07], false), ([1.82, -1.17], false)]),
		(Beam { attachment0: end(-3.0, 89.9), attachment1: end(3.0, -89.9), curve_size0: 4.0, curve_size1: 4.0, segments: 12, ..striped() }, &[([-3.09, -0.96], false), ([2.98, -1.00], false), ([-0.54, 1.66], true), ([0.26, 1.66], false), ([1.03, 1.50], true), ([-1.01, 1.45], true), ([-0.23, 1.28], false)]),
	];
	let (mut points, mut wrong) = (0, Vec::new());
	for (index, (beam, seen)) in beams.iter().enumerate() {
		let mut ribbon = Vec::new();
		triangles(beam, Vec3::Z * 60.0, Vec3::Z, &mut ribbon);
		for &(point, white) in *seen {
			points += 1;
			if image_at(&ribbon, point.into()).map(|along| along.rem_euclid(1.0) < 0.5) != Some(white) {
				wrong.push((index, point));
			}
		}
	}
	assert!(wrong.is_empty(), "{} of {points} points wrong: {wrong:?}", wrong.len());
}

#[test]
fn a_trail_is_split_as_a_beam() {
	let beam = Beam { attachment0: end(-1.5, 89.9), attachment1: end(1.5, -89.9), curve_size0: 4.0, curve_size1: 4.0, segments: 6, ..striped() };
	let mut ribbon = Vec::new();
	triangles(&beam, Vec3::Z * 60.0, Vec3::Z, &mut ribbon);
	// a Trail whose Attachments went along the Beam's two sides
	let mut rows: Vec<[Vec3; 2]> = ribbon.chunks_exact(6).map(|segment| [0, 1].map(|corner| segment[corner].position.into())).collect();
	rows.push([2, 4].map(|corner| ribbon[ribbon.len() - 6 + corner].position.into()));
	let points = rows.iter().enumerate().map(|(index, row)| TrailPoint { time: index as f32 * 0.1, position0: row[0], position1: row[1], starts_strip: index == 0 });
	let mut trail = Vec::new();
	super::trails::triangles(&super::trails::tests::trail(points.collect()), Vec3::Z * 60.0, &mut trail);
	assert_eq!(trail.len(), ribbon.len());
	for (index, (from_trail, from_beam)) in trail.iter().zip(&ribbon).enumerate() {
		assert!(Vec3::from(from_trail.position).distance(from_beam.position.into()) < 1e-4, "corner {index}: {:?} and {:?}", from_trail.position, from_beam.position);
	}
}
