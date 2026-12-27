//! Trails (notes/render.md "Trails"): the ribbon between the points a trail's attachments left,
//! built on the CPU for every view (FaceCamera depends on the camera) and drawn with the beams'
//! pipeline and shading into the √-space scene target.

use std::ops::Range;

use glam::Vec3;

use super::beams::{BEAM_RADIANCE, BeamVertex, SEGMENT};
use crate::scene::particles::{color_at, number_at};
use crate::scene::trails::TrailPoint;
use crate::scene::Trail;


/// How many evenly spaced values a trail's Color, Transparency and WidthScale are sampled into over
/// a point's life, as beams and particles do.
const SEQUENCE_SAMPLES: usize = 32;

/// A view's trail geometry: one vertex buffer, each trail's vertex range and the point it sorts by.
pub struct ViewTrails {
	#[doc(hidden)]
	pub buffer: Option<wgpu::Buffer>,
	pub draws: Vec<TrailDraw>,
	/// The box where its trails with LightInfluence read the lights' voxels (render::voxel_field).
	pub lit: Option<(Vec3, Vec3)>,
}

pub struct TrailDraw {
	pub trail: usize,
	pub vertices: Range<u32>,
	pub center: Vec3,
	/// As `ParticleDraw`'s: whether it adds light (LightEmission above 0), whether it blends over what is there
	/// (below 1), and the box it covers in clip space, for the scene target's cap
	pub adds: bool,
	pub over: bool,
	pub screen: [f32; 4],
}

/// A sequence resampled into [`SEQUENCE_SAMPLES`] values, taken at `f` (0..1), linear in between.
fn resampled(at: impl Fn(f32) -> f32, f: f32) -> f32 {
	let position = f.clamp(0.0, 1.0) * (SEQUENCE_SAMPLES - 1) as f32;
	let index = (position.floor() as usize).min(SEQUENCE_SAMPLES - 2);
	let (a, b) = (at(index as f32 / (SEQUENCE_SAMPLES - 1) as f32), at((index + 1) as f32 / (SEQUENCE_SAMPLES - 1) as f32));
	a + (b - a) * (position - index as f32)
}

/// The width direction of a FaceCamera trail at each of its points. A segment lies square to the sight of its older point and to
/// the way the trail's middle goes; where only the middle stays, between the Attachments. A point turns halfway from the point
/// before it to its own segment, so a trail that turns a corner takes several points to follow, and has no width where those two
/// are opposite. The newest point of a strip turns as the one before it, and so does a point the trail rests at
/// (recorded_trail_turn_tests). What Studio draws right after a trail is enabled again is not settled: its first segment or two
/// are odd shapes there.
///
/// A recording's places have five decimals, so a middle that stays seems to move by up to 2e-5 studs, and one that goes
/// straight back turns by not quite half a turn. Neither counts.
fn camera_sides(points: &[TrailPoint], middles: &[Vec3], eye: Vec3) -> Vec<Vec3> {
	let mut side = Vec3::ZERO;
	(0..points.len())
		.map(|index| {
			let point = &points[index];
			let starts = index == 0 || point.starts_strip;
			if points.get(index + 1).is_some_and(|next| !next.starts_strip && (starts || point.way(next) > 0.0)) {
				let across = (point.position0 - point.position1).normalize_or_zero();
				let way = middles[index + 1] - middles[index];
				let stays = way.length() <= 2e-5 + f32::EPSILON * middles[index].abs().max_element();
				let square = if stays { across } else { (eye - middles[index]).cross(way).normalize_or(across) };
				let turned = side + square;
				side = if starts { square } else if turned.length() > 1e-3 { turned.normalize() } else { Vec3::ZERO };
			}
			side
		})
		.collect()
}

/// The least way of one of its ends that `Stretch` stretches an image along, in studs: an end that went 6e-5 studs in all shows 6 %
/// of the image, one that went 6e-4 studs 59 %, one that went 6e-3 studs all of it (`recorded_trail_length_tests`).
const LEAST_STRETCH: f32 = 1e-3;

/// Appends a trail's triangles (a list) seen from `eye`; returns the point it sorts by among the
/// transparent geometry (the middle of its newest point), `None` without at least two points.
pub fn triangles(trail: &Trail, eye: Vec3, out: &mut Vec<BeamVertex>) -> Option<Vec3> {
	let points = &trail.points;
	if points.len() < 2 || !trail.lifetime.is_finite() {
		return None;
	}
	let lifetime = trail.lifetime.max(1e-6);
	let middles: Vec<Vec3> = points.iter().map(|point| (point.position0 + point.position1) * 0.5).collect();
	// Each point's way to the head: that of the end that goes further in each segment, and each end's own. As in trail_history, a
	// gap while disabled contributes nothing.
	let mut to_head = vec![(0.0f32, [0.0f32; 2]); points.len()];
	for index in (0..points.len() - 1).rev() {
		let (mut way, mut ends) = to_head[index + 1];
		if !points[index + 1].starts_strip {
			let ways = points[index].ways(&points[index + 1]);
			way += ways[0].max(ways[1]);
			ends = [ends[0] + ways[0], ends[1] + ways[1]];
		}
		to_head[index] = (way, ends);
	}
	let (length, lengths) = to_head[0];
	let texture_length = if trail.texture_length.abs() > 1e-6 { trail.texture_length } else { 1e-6 };
	let emission = trail.brightness.max(0.0) * BEAM_RADIANCE;
	let params = [emission, trail.light_influence.clamp(0.0, 1.0), trail.light_emission, 0.0];
	let sides = if trail.face_camera { camera_sides(points, &middles, eye) } else { Vec::new() };
	let mut rows = Vec::with_capacity(points.len());
	for (index, point) in points.iter().enumerate() {
		let life = ((trail.time - point.time) / lifetime).clamp(0.0, 1.0);
		let width_scale = resampled(|t| number_at(&trail.width_scale, t, &[]), life);
		let transparency = resampled(|t| number_at(&trail.transparency, t, &[]), life);
		let color = {
			let position = life * (SEQUENCE_SAMPLES - 1) as f32;
			let sample = (position.floor() as usize).min(SEQUENCE_SAMPLES - 2);
			let (a, b) = (color_at(&trail.color, sample as f32 / (SEQUENCE_SAMPLES - 1) as f32), color_at(&trail.color, (sample + 1) as f32 / (SEQUENCE_SAMPLES - 1) as f32));
			a.lerp(b, position - sample as f32)
		};
		let center = middles[index];
		let across = (point.position0 - point.position1) * 0.5;
		// FaceCamera: the attachments' distance across the view; else between the attachments.
		// WidthScale narrows a trail but never widens it: a Roblox client draws 1.5, 2 and 4 as 1, a
		// FaceCamera trail too, and a ramp from 0 to 4 reaches full width where it passes 1 (clamped
		// after the sequence is read, not per keypoint: a 0.747 client's trails at 0.5-4 and a 0-4 ramp)
		let half = if trail.face_camera {
			sides[index] * across.length()
		} else {
			across
		} * width_scale.clamp(0.0, 1.0);
		// the image runs from the head towards the tail (trail-texture: the arrow pointer's tiles)
		let (way, ends) = to_head[index];
		let u: [f32; 2] = match trail.texture_mode {
			// Stretch: TextureLength times over the whole trail (stretch-1, stretch-2), each side by its own end's way, of at least
			// LEAST_STRETCH: one that stands still, but for rounding, keeps the head's place in the image all along
			0 => std::array::from_fn(|end| ends[end] / lengths[end].max(LEAST_STRETCH) * trail.texture_length),
			// Static: every TextureLength studs, fixed where the trail began (static-3: the tiles
			// start at the tail, a third of a tile on at the head after 8 studs, still and moving)
			2 => [(way - trail.dropped_length - length) / texture_length; 2],
			// Wrap: every TextureLength studs from the head (wrap-3)
			_ => [way / texture_length; 2],
		};
		let opacity = 1.0 - transparency.clamp(0.0, 1.0);
		// flat over each segment's two triangles, not in perspective as a beam's: a trail's stripes stay as far apart where it
		// narrows (recorded_trail_flat_tests)
		let vertex = |position: Vec3, u: f32, v: f32| BeamVertex { position: position.into(), uvq: [u, v, 1.0], color: [color.x, color.y, color.z, opacity], params };
		rows.push((vertex(center + half, u[0], 0.0), vertex(center - half, u[1], 1.0)));
	}
	for (index, pair) in rows.windows(2).enumerate() {
		// a strip begins after the trail was enabled again: no segment joins it to the one before
		if points[index + 1].starts_strip {
			continue;
		}
		let corners = [pair[0].0, pair[0].1, pair[1].0, pair[1].1];
		out.extend(SEGMENT.map(|corner| corners[corner]));
	}
	Some(middles[middles.len() - 1])
}

#[cfg(test)]
mod tests {
	use super::*;

	fn trail(points: Vec<TrailPoint>) -> Trail {
		Trail {
			path: "Test.Trail".into(),
			referent: rbx_dom_weak::types::Ref::none(),
			attachment0: rbx_dom_weak::types::Ref::none(),
			attachment1: rbx_dom_weak::types::Ref::none(),
			cframe0: glam::Affine3A::IDENTITY,
			cframe1: glam::Affine3A::IDENTITY,
			color: vec![(0.0, Vec3::ONE)],
			transparency: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)],
			width_scale: vec![(0.0, 1.0, 0.0), (1.0, 1.0, 0.0)],
			brightness: 1.0,
			light_emission: 0.0,
			light_influence: 0.0,
			lifetime: 10.0,
			min_length: 0.0,
			max_length: 0.0,
			face_camera: false,
			enabled: true,
			texture: None,
			texture_length: 1.0,
			texture_mode: 0,
			points,
			time: 1.0,
			dropped_length: 0.0,
		}
	}

	#[test]
	fn ribbon_spans_the_attachments() {
		let point = |time: f32, x: f32| TrailPoint { time, position0: Vec3::new(x, 0.5, 0.0), position1: Vec3::new(x, -0.5, 0.0), starts_strip: time == 0.0 };
		let trail = trail(vec![point(0.0, 0.0), point(0.5, 4.0), point(1.0, 8.0)]);
		let mut vertices = Vec::new();
		assert!(triangles(&trail, Vec3::new(0.0, 0.0, -20.0), &mut vertices).is_some());
		assert_eq!(vertices.len(), 12);
		let ys: Vec<f32> = vertices.iter().map(|vertex| vertex.position[1]).collect();
		assert!(ys.iter().all(|y| (y.abs() - 0.5).abs() < 1e-5), "{ys:?}");
	}

	/// Two straight strips of 2 and 4 studs, with the trail disabled for 7 studs between them.
	fn interrupted() -> Trail {
		let point = |time, x, y: f32, starts_strip| TrailPoint { time, position0: Vec3::new(x, y + 0.5, 0.0), position1: Vec3::new(x, y - 0.5, 0.0), starts_strip };
		trail(vec![point(0.0, 0.0, 0.0, true), point(0.2, 2.0, 0.0, false), point(0.6, 2.0, 7.0, true), point(1.0, 6.0, 7.0, false)])
	}

	/// Trail.Enabled and TextureMode (create.roblox.com/docs/reference/engine/classes/Trail):
	/// no segments while disabled. Stretch repeats across the overall length, Wrap tiles from the head.
	#[test]
	fn interrupted_trail_textures_span_only_drawn_segments() {
		let mut ribbon = interrupted();
		ribbon.texture_length = 3.0;
		for (mode, repeats) in [(0, 3.0), (1, 2.0)] {
			ribbon.texture_mode = mode;
			let mut vertices = Vec::new();
			assert!(triangles(&ribbon, Vec3::Z * 20.0, &mut vertices).is_some());
			assert_eq!(vertices.len(), 12);
			let u = |i: usize| vertices[i].uvq[0] / vertices[i].uvq[2];
			assert_eq!(u(2), u(6), "no texture between strips, mode {mode}");
			assert!((u(0) - u(2) - repeats / 3.0).abs() < 1e-5, "first strip, mode {mode}");
			assert!((u(6) - 2.0 * repeats / 3.0).abs() < 1e-5 && u(8) == 0.0, "second strip, mode {mode}");
		}
	}

	/// Trail.TextureMode.Static stays stamped in place when the preceding strip expires.
	#[test]
	fn interrupted_trail_keeps_its_static_texture() {
		let mut ribbon = interrupted();
		ribbon.texture_mode = 2;
		ribbon.texture_length = 3.0;
		let mut before = Vec::new();
		assert!(triangles(&ribbon, Vec3::Z * 20.0, &mut before).is_some());
		ribbon.points.drain(..2);
		ribbon.dropped_length = 2.0;
		let mut after = Vec::new();
		assert!(triangles(&ribbon, Vec3::Z * 20.0, &mut after).is_some());
		assert_eq!((before.len(), after.len()), (12, 6));
		for (old, new) in before[6..].iter().zip(after) {
			assert_eq!(old.uvq, new.uvq);
		}
	}

	/// Trail.FaceCamera turns each strip to the camera, including both ends at the break.
	#[test]
	fn interrupted_trail_faces_the_camera_on_each_strip() {
		let mut ribbon = interrupted();
		ribbon.face_camera = true;
		let mut vertices = Vec::new();
		assert!(triangles(&ribbon, Vec3::Z * 20.0, &mut vertices).is_some());
		assert_eq!(vertices.len(), 12);
		// Both strips run along X. Each pair of corners must stay across that axis.
		for (segment, (start, end)) in vertices.chunks_exact(6).zip([(0.0, 2.0), (2.0, 6.0)]) {
			for (vertex, x) in segment.iter().zip([start, start, end, start, end, end]) {
				assert!((vertex.position[0] - x).abs() < 1e-5, "{:?}", vertex.position);
			}
		}
	}

	/// WidthScale above 1 draws the attachments' own width (a client's trails at 1.5, 2 and 4 alike);
	/// a ramp past 1 holds full width from where it passes 1
	#[test]
	fn width_scale_never_widens_a_trail() {
		let point = |time: f32, x: f32| TrailPoint { time, position0: Vec3::new(x, 0.5, 0.0), position1: Vec3::new(x, -0.5, 0.0), starts_strip: time == 0.0 };
		let mut wide = trail(vec![point(0.0, 0.0), point(0.5, 4.0), point(1.0, 8.0)]);
		wide.width_scale = vec![(0.0, 4.0, 0.0), (1.0, 4.0, 0.0)];
		wide.lifetime = 2.0;
		let mut vertices = Vec::new();
		assert!(triangles(&wide, Vec3::new(0.0, 0.0, -20.0), &mut vertices).is_some());
		assert!(vertices.iter().all(|vertex| (vertex.position[1].abs() - 0.5).abs() < 1e-5));
		// 0 at the head to 4 at the end of life: the point 0.5 s old (life 0.25) is at full width, the
		// head at none
		let mut ramp = wide.clone();
		ramp.width_scale = vec![(0.0, 0.0, 0.0), (1.0, 4.0, 0.0)];
		vertices.clear();
		assert!(triangles(&ramp, Vec3::new(0.0, 0.0, -20.0), &mut vertices).is_some());
		let half_at = |x: f32| vertices.iter().filter(|vertex| (vertex.position[0] - x).abs() < 1e-4).map(|vertex| vertex.position[1].abs()).fold(0.0f32, f32::max);
		assert!(half_at(8.0) < 1e-5);
		assert!((half_at(4.0) - 0.5).abs() < 1e-5);
		assert!((half_at(0.0) - 0.5).abs() < 1e-5);
	}
}
