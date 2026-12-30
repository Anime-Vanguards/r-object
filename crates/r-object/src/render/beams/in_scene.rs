use glam::{Quat, Vec3};
use crate::scene::{Beam, turns};
use bytemuck::{Pod, Zeroable};
use crate::render::{camera, distance_lod, particles};
include!("vertex.rs");



/// The box holding every point of a beam where it stands, before its ZOffset: its curve's control points (the curve
/// stays within them), widened by half its width; for a straight beam its ends and half its width.
#[doc(hidden)]
pub fn extent(beam: &Beam) -> (Vec3, Vec3) {
	let points = control(beam);
	let reach = Vec3::splat(beam.width0.abs().max(beam.width1.abs()) * 0.5);
	let (low, high) = points.iter().fold((points[0], points[0]), |(low, high), point| (low.min(*point), high.max(*point)));
	(low - reach, high + reach)
}

/// A beam's cubic Bézier: P1 CurveSize0 along Attachment0's X axis, P2 CurveSize1 against Attachment1's (beam-shape:
/// curve); a straight beam is cut evenly (beam-color: gradient3-s10 keeps a vertex at 0.3).
#[doc(hidden)]
pub fn control(beam: &Beam) -> [Vec3; 4] {
	let (a0, a1) = (&beam.attachment0, &beam.attachment1);
	let (start, end) = (Vec3::from(a0.translation), Vec3::from(a1.translation));
	if beam.curve_size0 == 0.0 && beam.curve_size1 == 0.0 {
		[start, start.lerp(end, 1.0 / 3.0), start.lerp(end, 2.0 / 3.0), end]
	} else {
		[start, start + Vec3::from(a0.matrix3.x_axis).normalize_or_zero() * beam.curve_size0, end - Vec3::from(a1.matrix3.x_axis).normalize_or_zero() * beam.curve_size1, end]
	}
}
/// An unlit beam shows Color² · Brightness at this radiance, a particle's (beam-shape: a white Brightness-1 beam displays 223 of 255).
pub const BEAM_RADIANCE: f32 = particles::PARTICLE_RADIANCE;

/// A segment's two triangles, for beams and trails: corners 0 and 1 are one row's sides, 2 and 3 the next row's. They meet along
/// the line from the first row's second side to the next row's first, which shows wherever a segment's two ends aren't
/// parallel: its image is bent there (recorded_segment_split_tests).
pub const SEGMENT: [usize; 6] = [0, 1, 2, 1, 3, 2];

/// The triangles of `segments` segments, as indices into a strip of rows of two vertices each: [`SEGMENT`]'s corners from vertex `2s` on,
/// as [`triangles`] has them.
#[doc(hidden)]
pub fn strip_indices(segments: u32) -> Vec<u32> {
	(0..segments).flat_map(|s| SEGMENT.map(|corner| s * 2 + corner as u32)).collect()
}

/// A beam's box for the occlusion culling, where it stands before its ZOffset: its ends, widened either way by half the largest of its
/// widths and CurveSizes, one below 0 not counted (`cost::beam_box`'s; notes/cost.md has the measurement).
#[doc(hidden)]
pub fn bounds(beam: &Beam) -> (Vec3, Vec3) {
	let (a, b) = (Vec3::from(beam.attachment0.translation), Vec3::from(beam.attachment1.translation));
	let reach = beam.width0.max(beam.width1).max(beam.curve_size0).max(beam.curve_size1).max(0.0) * 0.5;
	(a.min(b) - Vec3::splat(reach), a.max(b) + Vec3::splat(reach))
}

/// A curved FaceCamera beam has one width direction across the plane of the eye and the two
/// attachments. Only the row centres trace the curve. Turning the width with each tangent instead
/// swings the ends and changes which parts of the ribbon pass through the floor.
#[doc(hidden)]
pub fn face_camera_side(beam: &Beam, eye: Vec3, y0: Vec3) -> impl FnMut(Vec3, Vec3) -> Vec3 {
	let fixed = if beam.face_camera && (beam.curve_size0 != 0.0 || beam.curve_size1 != 0.0) {
		// Subtract in double precision too. Rounding the two vectors separately can give an
		// exactly end-on view a spurious width direction when the cross product cancels.
		let start = Vec3::from(beam.attachment0.translation).as_dvec3();
		let end = Vec3::from(beam.attachment1.translation).as_dvec3();
		(eye.as_dvec3() - start).cross(end - start).try_normalize().map(|side| side.as_vec3())
	} else {
		None
	};
	let mut previous = None;
	move |point: Vec3, tangent: Vec3| {
		if let Some(side) = fixed {
			return side;
		}
		// Keep the straight path, also used where the attachments and eye define no plane.
		// Where a loop doubles back, keep successive sides aligned so the strip never twists.
		let side = (eye - point).cross(tangent).normalize_or(y0);
		let side = match previous {
			Some(last) if side.dot(last) < 0.0 => -side,
			_ => side,
		};
		previous = Some(side);
		side
	}
}

/// The width direction a fraction `f` of the way from Attachment0 to Attachment1: the Y axis of
/// their rotations slerped ([`turns`]), not a normalised lerp of the axes (beam-shape: twist), nor a slerp of
/// the Y axes alone (beam-misc: twist-diagonal, Attachment1 turned about the diagonal). Where they are half a
/// turn apart, as the two ends of a flat arch are, one way round the arch keeps its width and the other it is
/// pinched twice (recorded_beam_half_turn_tests).
#[doc(hidden)]
pub fn twist(rotation0: Quat, rotation1: Quat, f: f32) -> Vec3 {
	turns::lerp(rotation0, rotation1, f) * Vec3::Y
}

#[doc(hidden)]
pub fn bezier(p: [Vec3; 4], t: f32) -> Vec3 {
	let u = 1.0 - t;
	p[0] * (u * u * u) + p[1] * (3.0 * u * u * t) + p[2] * (3.0 * u * t * t) + p[3] * (t * t * t)
}

#[doc(hidden)]
pub fn row_tangent(p: [Vec3; 4], index: usize, segments: usize) -> Vec3 {
	let t = index as f32 / segments as f32;
	let u = 1.0 - t;
	let tangent = (p[1] - p[0]) * (3.0 * u * u) + (p[2] - p[1]) * (6.0 * u * t) + (p[3] - p[2]) * (3.0 * t * t);
	if tangent.length_squared() >= 1e-10 {
		return tangent.normalize_or(Vec3::X);
	}

	// At a fold or a zero CurveSize end, use the neighbouring segment. Subtracting two
	// rounded world positions can tilt a very short segment even on a single axis.
	let first = index.min(segments - 1);
	let [_, a, b, c] = p.map(|v| v.as_dvec3() - p[0].as_dvec3());
	let local = |row: usize| {
		let t = row as f64 / segments as f64;
		let u = 1.0 - t;
		a * (3.0 * u * u * t) + b * (3.0 * u * t * t) + c * (t * t * t)
	};
	(local(first + 1) - local(first)).normalize_or(glam::DVec3::X).as_vec3()
}

/// A vertex reads the beam's sequences this far (of the beam's length) before its place: a channel rising through a whole
/// 255th shows the one below it, a falling one keeps it, and the last vertex of a channel that ends at 1 shows 254
/// (beams/color-gradient on the board, red to green to blue over ten segments: its vertices ask for 0, 50, 101, 152, 203 on
/// the way up, 255, 204, 153, 102, 51 on the way down and 254 at the end, each within 0.15).
const READ_BEFORE: f32 = 1e-5;

/// A beam's vertex holds its colour and opacity (1 - Transparency) in whole 255ths, cut down, as a particle does
/// ([`particles::cut_to_255ths`]): seven flat beams on the board of colours and transparencies between them (fuzz-00, -03,
/// -06, -08, -18, -19, -22) are 0.39 levels of 255 off Roblox's with both cut, 0.55 with neither, 0.64 rounded.
/// The hair over is a tenth of a particle's: [`READ_BEFORE`] takes only 5e-4 of a 255th from a channel that rises by 0.2 along the
/// beam, and a particle's 1e-3 gave it back (banding/beam-gradient-color on the board, blue 0.1 to 0.3: the middle vertex asks for 50,
/// not 51, in all three takes). The arithmetic itself is within 2e-5 of a whole 255th.
#[doc(hidden)]
pub fn vertex_color(color: Vec3, opacity: f32) -> [f32; 4] {
	let cut = |value: f32| (value * 255.0 + 1e-4).floor() / 255.0;
	[cut(color.x), cut(color.y), cut(color.z), cut(opacity)]
}

/// A row of a beam's curve nearer than this to the row before it (studs) is left out: 19 beams that turn back on themselves,
/// recorded from 30 and from 120 studs with FaceCamera on and off, end at the row before the turn while that is 0.0146 to 0.0484
/// studs short of it and at the turn from 0.0585 on, whatever that is in pixels.
const ROW_GAP: f32 = 0.05;

/// What a row's texture coordinates weigh at least, in studs of width: a beam that narrows to nothing keeps its image almost to
/// the tip, one stripe after the other, where a weight of nothing would leave the whole segment to what the other end shows
/// (recorded_beam_tip_tests).
#[doc(hidden)]
pub const LEAST_WEIGHT: f32 = 0.1;

/// Which rows of a beam's curve its ribbon has: its first, its last and between them each at least [`ROW_GAP`] from the last one kept.
/// (Measured from the last one kept: straight beams of rows 0.02 and 0.03 studs apart, coloured row by row, show the colours of every
/// third and every second row, within 2 levels of 255.)
#[doc(hidden)]
pub fn kept_rows(points: &[Vec3]) -> impl Iterator<Item = usize> + '_ {
	let mut last = points[0];
	(0..points.len()).filter(move |&index| {
		let keep = index == 0 || index + 1 == points.len() || points[index].distance(last) >= ROW_GAP;
		if keep {
			last = points[index];
		}
		keep
	})
}

/// How many evenly spaced values a beam's Color and Transparency sequences are sampled into.
#[doc(hidden)]
pub const SEQUENCE_SAMPLES: usize = 32;

/// A resampled sequence at `f` (0..1), linear between its samples.
#[doc(hidden)]
pub fn resampled<T: Copy>(samples: &[T], f: f32, lerp: impl Fn(T, T, f32) -> T) -> T {
	let position = (f - READ_BEFORE).clamp(0.0, 1.0) * (samples.len() - 1) as f32;
	let index = (position.floor() as usize).min(samples.len() - 2);
	lerp(samples[index], samples[index + 1], position - index as f32)
}

/// The segments a beam is drawn with from `eye`: all of them while its farther attachment is within
/// 200 studs, then Segments · (1000 - d) / 800 rounded down (`distance_lod`), d that
/// attachment's distance, at least a tenth of them and at least one. Its Color and Transparency are
/// taken at those vertices only, so a beam transparent at both ends vanishes once it is down to one
/// segment (an effect's sky beams).
/// beam-lod-grid (faded beams, Segments 2 to 12, 40 to 2,350 studs; a beam's middle shows its count,
/// opaque for an even one, 1 - 1 / n for an odd one): every count, odd and even, where the rule puts
/// it, FaceCamera on or off, and a curved beam's polyline loses its corners alike; beam-lod-edges:
/// Segments 2, 3, 4 and 5 vanish between 199 and 202, 465 and 470, 597 and 603, 677 and 683 studs
/// (200, 467, 600 and 680 by the rule), at 2,000 studs Segments 18 is gone and 20 shows (the tenth),
/// beams reaching from 300 to 900 studs vanish whichever end is Attachment0 (the midpoint, 600, would
/// keep 2), and the same with the camera turned 25 degrees (the distance, not the depth);
/// beam-lod-few: a beam four times as wide alike.
pub fn lod_segments(segments: u32, start: Vec3, end: Vec3, eye: Vec3) -> usize {
	let distance = eye.distance(start).max(eye.distance(end));
	let factor = distance_lod(distance).max(0.1);
	((segments.clamp(1, 1024) as f32 * factor).floor() as usize).max(1)
}

/// Appends a beam's triangles (a list) seen from `eye` (`back`: the camera's backward axis); returns
/// the point it sorts by among transparent geometry: midway between its attachments, not the curve's
/// middle (beam-sort: a U-shaped beam sorts behind glass in front of its bulge), moved by ZOffset.
pub fn triangles(beam: &Beam, eye: Vec3, back: Vec3, out: &mut Vec<BeamVertex>) -> Vec3 {
	triangles_seen(beam, eye, (eye, back), out)
}

/// [`triangles`] before `camera`: its segments by the distance from where it stands, which an orthographic one's eye is far
/// behind.
pub fn triangles_before(beam: &Beam, camera: &camera::Camera, out: &mut Vec<BeamVertex>) -> Vec3 {
	triangles_seen(beam, camera.stand(), (camera.eye, camera.world.matrix3.z_axis.into()), out)
}

#[doc(hidden)]
pub fn triangles_seen<V: From<BeamVertex>>(beam: &Beam, stand: Vec3, (eye, back): (Vec3, Vec3), out: &mut Vec<V>) -> Vec3 {
	let (a0, a1) = (&beam.attachment0, &beam.attachment1);
	let start = Vec3::from(a0.translation);
	let end = Vec3::from(a1.translation);
	let control = control(beam);
	let (rotation0, rotation1) = (turns::rotation(a0), turns::rotation(a1));
	let y0 = rotation0 * Vec3::Y;
	let segments = lod_segments(beam.segments, start, end, stand);
	let points: Vec<Vec3> = (0..=segments).map(|index| bezier(control, index as f32 / segments as f32)).collect();
	// distance along the polyline from Attachment0
	let mut along = Vec::with_capacity(points.len());
	let mut length = 0.0;
	for (index, point) in points.iter().enumerate() {
		if index > 0 {
			length += point.distance(points[index - 1]);
		}
		along.push(length);
	}
	// a beam with both attachments on one point and no curve draws nothing (vfx-beam-zero: facing the
	// camera, flat and with its second attachment turned, where r-object's rows took their directions from
	// rounding and drew a diamond or a pinwheel; an effect's chain; 0.001 studs apart Studio draws
	// a speck, a curved one its loop)
	if length < 1e-5 {
		return (start + end) * 0.5 + back * beam.z_offset;
	}
	let emission = beam.brightness.max(0.0) * BEAM_RADIANCE;
	let params = [emission, beam.light_influence.clamp(0.0, 1.0), beam.light_emission, beam.z_offset];
	let texture_length = if beam.texture_length.abs() > 1e-6 { beam.texture_length } else { 1e-6 };
	// Color and Transparency as Studio samples them: 32 values at k / 31, linear in between
	// (beam-sequence: keypoints between those times lose their corners)
	let colors: Vec<Vec3> = (0..SEQUENCE_SAMPLES).map(|k| beam.color_at(k as f32 / (SEQUENCE_SAMPLES - 1) as f32)).collect();
	let transparencies: Vec<f32> = (0..SEQUENCE_SAMPLES).map(|k| beam.transparency_at(k as f32 / (SEQUENCE_SAMPLES - 1) as f32)).collect();
	let mut rows = Vec::with_capacity(points.len());
	let mut camera_side = face_camera_side(beam, eye, y0);
	for index in kept_rows(&points) {
		let point = points[index];
		let t = index as f32 / segments as f32;
		// width, twist, Color and Transparency follow the distance along the beam, not the curve's
		// parameter (beam-shape: pitch's twist; beam-color: curve-gradient)
		let f = if length > 1e-6 { along[index] / length } else { t };
		let tangent = row_tangent(control, index, segments);
		// Without FaceCamera the width follows the attachments' slerped Y axes (beam-shape: pitch, twist).
		let side = if beam.face_camera { camera_side(point, tangent) } else { twist(rotation0, rotation1, f) };
		let half_width = (beam.width0 + (beam.width1 - beam.width0) * f).max(0.0) * 0.5;
		// ZOffset moves the whole beam towards the camera along its view axis, so it also grows on
		// screen (beam-order: zoffset-oblique, 3 studs at 42 studs is 7.5 % larger)
		let toward = |position: Vec3| position + back * beam.z_offset;
		// along the beam from Attachment0: Stretch repeats the image TextureLength times over the whole
		// length, Wrap and Static every TextureLength studs (beam-texture: stretch-3, wrap-3; Static
		// equals Wrap at rest, also when the beam is moved along its line); TextureSpeed moves the
		// image towards Attachment1 by its offset in repeats
		let u = match beam.texture_mode {
			0 => f * beam.texture_length,
			_ => along[index] / texture_length,
		} - beam.texture_offset;
		let color = resampled(&colors, f, |a, b, w| a + (b - a) * w);
		let opacity = 1.0 - resampled(&transparencies, f, |a, b, w| a + (b - a) * w).clamp(0.0, 1.0);
		let q = (half_width * 2.0).max(LEAST_WEIGHT);
		let vertex = |position: Vec3, v: f32| BeamVertex { position: toward(position).into(), uvq: [u * q, v * q, q], color: vertex_color(color, opacity), params };
		rows.push((vertex(point + side * half_width, 0.0), vertex(point - side * half_width, 1.0)));
	}
	for pair in rows.windows(2) {
		let corners = [pair[0].0, pair[0].1, pair[1].0, pair[1].1];
		out.extend(SEGMENT.map(|corner| V::from(corners[corner])));
	}
	(start + end) * 0.5 + back * beam.z_offset
}
