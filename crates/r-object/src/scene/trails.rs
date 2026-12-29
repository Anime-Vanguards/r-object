//! Trails: a ribbon left behind by two Attachments as they move (notes/render.md "Trails"). A model at
//! rest has no motion, so a trail draws only what a playback (scene::playback) recorded for it.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Ref;

use super::load::Document;
use super::props;

/// Where the trail's attachments were at one moment: seconds after the playback started, and the
/// world positions of Attachment0 and Attachment1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPoint {
	pub time: f32,
	pub position0: Vec3,
	pub position1: Vec3,
	/// The first point after the trail was enabled again: no segment joins it to the one before
	/// (trail-shape gap: two strips).
	pub starts_strip: bool,
}

impl TrailPoint {
	/// How far each end of the trail goes from here to `next`.
	pub fn ways(&self, next: &TrailPoint) -> [f32; 2] {
		[self.position0.distance(next.position0), self.position1.distance(next.position1)]
	}

	/// How far the trail goes from here to `next` for its MinLength and for a texture in studs: as far as the end that goes
	/// further, which for one that swings around an Attachment is the other (recorded_trail_length_tests).
	pub fn way(&self, next: &TrailPoint) -> f32 {
		let [way0, way1] = self.ways(next);
		way0.max(way1)
	}
}

/// `Enum.TextureMode`: what is neither is Wrap.
const STRETCH: u32 = 0;
const STATIC: u32 = 2;

/// The least way of one of its ends that `Stretch` stretches an image along, in studs: an end that went 6e-5 studs in all shows 6 %
/// of the image, one that went 6e-4 studs 59 %, one that went 6e-3 studs all of it (`recorded_trail_length_tests`).
const LEAST_STRETCH: f32 = 1e-3;

/// How far along its image each side of a trail is at each of its points in turn, by its `TextureMode` and `TextureLength`: the image
/// runs from the head towards the tail (trail-texture: the arrow pointer's tiles). Each piece between two gaps has the texture of a
/// trail of its own (recorded_trail_piece_tests); `dropped` is [`Trail::dropped_length`].
pub fn along(points: &[TrailPoint], mode: u32, texture_length: f32, dropped: f32) -> impl Iterator<Item = [f32; 2]> + '_ {
	// Each point's way to its piece's newest one: that of the end that goes further in each segment, and each end's own.
	let mut to_head = vec![(0.0f32, [0.0f32; 2]); points.len()];
	for index in (0..points.len().saturating_sub(1)).rev() {
		if !points[index + 1].starts_strip {
			let (way, ends) = to_head[index + 1];
			let ways = points[index].ways(&points[index + 1]);
			to_head[index] = (way + ways[0].max(ways[1]), [ends[0] + ways[0], ends[1] + ways[1]]);
		}
	}
	let every = if texture_length.abs() > 1e-6 { texture_length } else { 1e-6 };
	let mut first = 0;
	(0..points.len()).map(move |index| {
		if points[index].starts_strip {
			first = index;
		}
		let ((way, ends), (length, lengths)) = (to_head[index], to_head[first]);
		match mode {
			// Stretch: TextureLength times over the whole piece (stretch-1, stretch-2), each side by its own end's way, of at least
			// LEAST_STRETCH: one that stands still, but for rounding, keeps the head's place in the image all along
			STRETCH => std::array::from_fn(|end| ends[end] / lengths[end].max(LEAST_STRETCH) * texture_length),
			// Static: every TextureLength studs, fixed where the piece began (static-3: the tiles
			// start at the tail, a third of a tile on at the head after 8 studs, still and moving)
			STATIC => [(way - if first == 0 { dropped } else { 0.0 } - length) / every; 2],
			// Wrap: every TextureLength studs from the piece's newest point (wrap-3)
			_ => [way / every; 2],
		}
	})
}

/// Which of a trail's points `MaxLength` leaves as the oldest: it keeps the newest ones within that many studs of the head, whole
/// points (trail-shape maxlength: 3 studs of 0.267-stud steps leave 11 of them, 2.935 studs), each segment as long as its two ends
/// go on average: one that turns around its own middle is cut too (recorded_trail_length_tests).
pub fn oldest_within(points: &[TrailPoint], max_length: f32) -> usize {
	if max_length > 0.0 {
		let mut length = 0.0;
		for index in (1..points.len()).rev().filter(|&index| !points[index].starts_strip) {
			let step = points[index].ways(&points[index - 1]).iter().sum::<f32>() * 0.5;
			if length + step > max_length + 1e-4 {
				return index;
			}
			length += step;
		}
	}
	0
}

/// Studio draws a TextureLength of 0, 0.03 or -1 as one of 0.1 (recorded_trail_piece_tests).
const SHORTEST_TEXTURE: f32 = 0.1;

/// The most points of a trail that a frame goes through once the playback changes what its texture lies by ([`Lay`]): beyond them the
/// oldest go for good, as with MaxLength. The longest Lifetime leaves 4,800 at 240 frames a second.
pub const MOST_POINTS: usize = 5_000;

/// What a trail's texture lies by at one frame, and what cuts the trail then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laying {
	pub mode: u32,
	pub texture_length: f32,
	pub lifetime: f32,
	pub max_length: f32,
}

impl Laying {
	/// What a trail's lies by now.
	pub fn of(trail: &Trail) -> Self {
		Self { mode: trail.texture_mode, texture_length: trail.texture_length.max(SHORTEST_TEXTURE), lifetime: Self::life(trail.lifetime), max_length: trail.max_length }
	}

	/// (one that is no number, by which nothing is drawn, lets go of points too)
	fn life(lifetime: f32) -> f32 {
		if lifetime.is_nan() { LONGEST_LIFE } else { lifetime.clamp(SHORTEST_LIFE, LONGEST_LIFE) }
	}

	/// With other values of TextureMode, TextureLength, Lifetime and MaxLength, where given.
	pub fn with(self, [mode, texture_length, lifetime, max_length]: [Option<f32>; 4]) -> Self {
		Self {
			mode: mode.map_or(self.mode, |mode| mode as u32),
			texture_length: texture_length.map_or(self.texture_length, |length| length.max(SHORTEST_TEXTURE)),
			lifetime: lifetime.map_or(self.lifetime, Self::life),
			max_length: max_length.unwrap_or(self.max_length),
		}
	}

	/// How many of the oldest of `points` Lifetime cuts at `time`, and how many [`MOST_POINTS`] and MaxLength do with them.
	fn cuts(&self, points: &[TrailPoint], time: f32) -> (usize, usize) {
		let old = points[..points.len().saturating_sub(1)].partition_point(|point| time - point.time > self.lifetime);
		let most = old.max(points.len().saturating_sub(MOST_POINTS));
		(old, most + oldest_within(&points[most..], self.max_length))
	}
}

/// Where a Static texture lies along a trail's points once it no longer follows from the points and today's values: Studio works out
/// a point's place in the image from the point before it as it leaves it, by the TextureLength of that frame, and leaves it
/// there. So what is out stays as it is when TextureLength changes, and as `Stretch` or `Wrap` last showed it when TextureMode
/// becomes Static (recorded_trail_piece_tests). As [`along`] has them; none as long as nothing changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid(Option<Vec<[f32; 2]>>);

impl Laid {
	/// The texture goes from lying by `was` to lying by `now`. `dropped`: the length of the piece of `points[0]` behind it. How many
	/// points that lays.
	fn turn(&mut self, points: &[TrailPoint], dropped: f32, was: Laying, now: Laying) -> usize {
		if now.mode != STATIC || points.is_empty() {
			self.0 = None;
		} else if was.mode != STATIC {
			self.0 = Some(along(points, was.mode, was.texture_length, 0.0).collect());
			return points.len();
		} else if self.0.is_none() && now.texture_length != was.texture_length {
			self.0 = Some(along(points, STATIC, was.texture_length, dropped).collect());
			return points.len();
		}
		0
	}

	/// A frame lays the newest point, by its TextureLength: `newest`, which comes after `points` or moved on from where it was
	/// there. Where there is none, as the trail is off, or while it rests at the last of `points`, that one is laid anew too.
	pub fn step(&mut self, points: &[TrailPoint], newest: Option<&TrailPoint>, texture_length: f32) {
		let Some(laid) = &mut self.0 else { return };
		let mut lay = |before: &[TrailPoint], point: &TrailPoint| {
			laid.truncate(before.len());
			laid.push(match (before.last(), laid.last()) {
				(Some(last), Some(place)) if !point.starts_strip => place.map(|place| place - last.way(point) / texture_length),
				_ => [0.0; 2],
			});
		};
		if let Some((last, before)) = points.split_last()
			&& newest.is_none_or(|newest| !newest.starts_strip && last.way(newest) < 1e-4)
		{
			// (the oldest point kept has none before it to be laid from)
			if !before.is_empty() || last.starts_strip {
				lay(before, last);
			}
		}
		if let Some(newest) = newest {
			lay(points, newest);
		}
	}

	/// Without the oldest points.
	pub fn drop_oldest(&mut self, count: usize) {
		if let Some(laid) = &mut self.0 {
			laid.drain(..count.min(laid.len()));
		}
	}

	/// The places of a trail's `points`, one for each, where they are laid.
	pub fn places(&self, points: &[TrailPoint]) -> Option<&[[f32; 2]]> {
		self.0.as_deref().filter(|laid| laid.len() == points.len())
	}
}

/// What the history of a trail whose TextureMode, TextureLength, Lifetime or MaxLength changes knows of its texture from frame to frame.
#[derive(Clone, Default)]
pub struct Lay {
	pub laid: Laid,
	by: Option<Laying>,
	/// How many of the oldest points Lifetime has cut before the first change, which go when the frames are read ([`Lay::settle`]):
	/// taken out one by one they would move all others at each frame.
	old: usize,
	/// How many MaxLength and [`MOST_POINTS`] have with them: only from the first change on does it matter that those are gone for
	/// good, and what is drawn before it can't depend on whether it comes.
	beyond: usize,
	/// How many points the frames went through (tests)
	pub visited: usize,
}

impl Lay {
	pub fn clear(&mut self) {
		(self.laid, self.old, self.beyond) = Default::default();
	}

	/// A frame at `time` finds the trail's `points` as the one before left them, the last perhaps `following` its attachments: the
	/// texture lies by `now` from here on. Studio lets go of a point for good once Lifetime or MaxLength cut it, and here so
	/// does every frame from the first change on (`changed`). `dropped` is the length of the piece of `points[0]` behind it.
	pub fn frame(&mut self, points: &mut Vec<TrailPoint>, following: Option<TrailPoint>, dropped: &mut f32, time: f32, now: Laying, changed: bool) {
		let was = self.by.replace(now);
		if changed {
			let beyond = std::mem::take(&mut self.beyond);
			self.old = 0;
			self.let_go(points, beyond, dropped);
			points.extend(following);
			if let Some(was) = was {
				self.visited += self.laid.turn(points, *dropped, was, now);
			}
		} else {
			points.extend(following);
		}
		let (old, gone) = now.cuts(points, time);
		if now.max_length > 0.0 {
			self.visited += points.len() - gone;
		}
		points.truncate(points.len() - usize::from(following.is_some()));
		if changed {
			self.let_go(points, gone, dropped);
		} else {
			(self.old, self.beyond) = (old, self.beyond.max(gone));
		}
	}

	/// The frames are read as far as they go: the points Lifetime cut before the first change go too.
	pub fn settle(&mut self, points: &mut Vec<TrailPoint>, dropped: &mut f32) {
		let old = std::mem::take(&mut self.old).min(points.len().saturating_sub(1));
		self.beyond = self.beyond.saturating_sub(old);
		self.let_go(points, old, dropped);
	}

	/// Without the oldest `gone` points, but for the last: the next is laid from it.
	fn let_go(&mut self, points: &mut Vec<TrailPoint>, gone: usize, dropped: &mut f32) {
		let gone = gone.min(points.len().saturating_sub(1));
		if gone > 0 {
			for pair in points[..=gone].windows(2) {
				*dropped = if pair[1].starts_strip { 0.0 } else { *dropped + pair[0].way(&pair[1]) };
			}
			points.drain(..gone);
			self.laid.drop_oldest(gone);
			self.visited += points.len();
		}
	}

	/// Where the texture lies at a moment after the last frame, which the trail's `points` are from.
	pub fn at(&self, points: &[TrailPoint], dropped: f32, now: Laying) -> Laid {
		let mut laid = self.laid.clone();
		if let Some(was) = self.by {
			laid.turn(points, dropped, was, now);
		}
		laid
	}

	/// Goes on from a trail that nothing had changed yet, which lay by `by`. `found`: the points that its last frame, at `time`, found
	/// and cut, so without the one it made itself. (An earlier frame can have cut more where the newest point, following its
	/// attachments, came back towards the one before it: one or two points, or more where those behind lie closer together than
	/// today's MinLength.)
	pub fn from(by: Laying, found: &[TrailPoint], time: f32) -> Self {
		let (old, beyond) = by.cuts(found, time);
		Self { by: Some(by), old, beyond, ..Self::default() }
	}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
	pub path: String,
	/// The Trail instance (its playback's events).
	pub referent: Ref,
	/// The Attachments (their motion is the trail) and their world CFrames at the moment drawn.
	pub attachment0: Ref,
	pub attachment1: Ref,
	pub cframe0: Affine3A,
	pub cframe1: Affine3A,
	/// `Trail.Color` keypoints over a point's life (time 0..1, sRGB colour 0..1).
	pub color: Vec<(f32, Vec3)>,
	/// `Trail.Transparency` and `Trail.WidthScale` over a point's life: (time, value, envelope).
	pub transparency: Vec<(f32, f32, f32)>,
	pub width_scale: Vec<(f32, f32, f32)>,
	pub brightness: f32,
	pub light_emission: f32,
	pub light_influence: f32,
	/// Seconds a point lasts.
	pub lifetime: f32,
	/// Studs the attachments move before the next point; MaxLength caps the whole trail (0: none).
	pub min_length: f32,
	pub max_length: f32,
	pub face_camera: bool,
	pub enabled: bool,
	pub texture: Option<String>,
	pub texture_length: f32,
	/// `Enum.TextureMode`: 0 Stretch, 1 Wrap, 2 Static.
	pub texture_mode: u32,
	/// The recorded points, oldest first, the newest at the moment drawn (the attachments' current
	/// place, the head); empty for a trail that never moved.
	pub points: Vec<TrailPoint>,
	/// The moment drawn, seconds after the playback started (each point's age is `time - point.time`).
	pub time: f32,
	/// The distance along the trail of its oldest point from where that point's piece began (points dropped
	/// for age or MaxLength), for Static textures.
	pub dropped_length: f32,
	/// The box round the points past Lifetime that Roblox still keeps (`scene::playback`'s TRAIL_HELD): they draw
	/// nothing, but the trail leaves the view, or goes behind a wall, only with them.
	pub expired: Option<(Vec3, Vec3)>,
	/// Where a Static texture lies that changed while the trail was out.
	pub laid: Laid,
}

/// Trail.Lifetime goes from this many seconds to [`LONGEST_LIFE`].
const SHORTEST_LIFE: f32 = 0.01;
#[doc(hidden)]
pub const LONGEST_LIFE: f32 = 20.0;

/// A Trail instance, or `None` when it is missing an attachment or an attachment has no place.
///
/// Its attachments need not be in the world: a Roblox client's trail goes on from attachments whose
/// part is out of the world as from ones in it (a 0.747 client on its exact frame clock, a part with both
/// attachments parented out for 30 frames while it moved on: the trail the same as its twin's in the
/// world, still growing, in two sessions; `fixtures/playback-timing.luau` "parentout3").
pub fn read(document: &Document, referent: Ref, instance: &Instance, warnings: &mut Vec<String>) -> Option<Trail> {
	let path = document.path_of(referent);
	let attachment = |name: &str| -> Option<(Ref, Affine3A)> {
		let target = props::reference(instance, name)?;
		Some((target, super::beams::world_cframe(document, target)?))
	};
	let (Some((attachment0, cframe0)), Some((attachment1, cframe1))) = (attachment("Attachment0"), attachment("Attachment1")) else {
		warnings.push(format!("{path}: trail without both attachments (not drawn)"));
		return None;
	};
	let color = super::particles::color_keys(instance, "Color");
	let mut transparency = super::particles::number_keys(instance, "Transparency", 0.5);
	props::fade_keys(&mut transparency, props::local_transparency(instance));
	Some(Trail {
		path,
		referent,
		attachment0,
		attachment1,
		cframe0,
		cframe1,
		color,
		transparency,
		width_scale: super::particles::number_keys(instance, "WidthScale", 1.0),
		brightness: super::beams::brightness(instance),
		light_emission: props::f32(instance, "LightEmission", 0.0),
		light_influence: props::f32(instance, "LightInfluence", 1.0),
		lifetime: props::f32(instance, "Lifetime", 2.0).clamp(SHORTEST_LIFE, LONGEST_LIFE),
		min_length: props::f32(instance, "MinLength", 0.1),
		max_length: props::f32(instance, "MaxLength", 0.0),
		face_camera: props::bool(instance, "FaceCamera", false),
		enabled: props::bool(instance, "Enabled", true),
		texture: props::content(instance, &["TextureContent", "Texture"]),
		texture_length: props::f32(instance, "TextureLength", 1.0),
		texture_mode: props::enum_value(instance, "TextureMode", 0),
		points: Vec::new(),
		time: 0.0,
		dropped_length: 0.0,
		expired: None,
		laid: Laid::default(),
	})
}
