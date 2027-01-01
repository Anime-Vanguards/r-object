//! Trails: a ribbon left behind by two Attachments as they move (notes/render.md "Trails"). A model at
//! rest has no motion, so a trail draws only what a playback (scene::playback) recorded for it.

use std::collections::VecDeque;

use glam::{Affine3A, Vec3};
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Ref;

use super::load::Document;
use super::props;

/// Where the trail's attachments were at one moment: seconds after the playback started, and the
/// world positions of Attachment0 and Attachment1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPoint {
	/// When the point came. In a [`Trail`] so long before its `time` as the point has of today's Lifetime behind it ([`LivesNow::drawn`]).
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

/// How many of a trail's points have to be past its Lifetime before Roblox lets go of them, all at once (client 0.751: 64 trails of
/// Lifetime 0.28 swung round the view at 60 frames a second kept 17 to 26 points in the box they leave the view by, for 17 drawn;
/// notes/cost.md "Effects").
pub const TRAIL_HELD: usize = 10;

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

	/// Whether nothing changes from `other` to it.
	fn same(&self, other: &Self) -> bool {
		(self.mode, [self.texture_length, self.lifetime, self.max_length].map(f32::to_bits)) == (other.mode, [other.texture_length, other.lifetime, other.max_length].map(f32::to_bits))
	}

	/// How many of the oldest of `points` Lifetime cuts at `time`, the `released` ones with them, and how many [`MOST_POINTS`] and
	/// MaxLength do with those.
	fn cuts(&self, points: &[TrailPoint], lives: &Lives, released: usize, time: f32) -> (usize, usize) {
		let old = lives.expired(points, released, time, self.lifetime).min(points.len().saturating_sub(1));
		let most = old.max(points.len().saturating_sub(MOST_POINTS));
		(old, most + oldest_within(&points[most..], self.max_length))
	}
}

/// How long the points of a trail live whose Lifetime changed. In Studio a point has a time left, not an age: a frame with a shorter
/// Lifetime cuts that to it, a longer one adds nothing, and its Color, Transparency and WidthScale are read at 1 - left / Lifetime
/// (recorded_trail_life_tests). So a point goes by the Lifetime there was when it came or was last cut, whatever comes later. However
/// many changes there are, one more goes through a few of them, and so does taking the last ones back.
#[derive(Clone, Debug, Default)]
struct Lives {
	/// The changes since the oldest point came, but none longer ago than any point lives, the oldest first. Those that can be the last to have
	/// cut a point are the newest and the ones under it ([`Change::under`]): each cut from a later point on than the one under it.
	changes: VecDeque<Change>,
	/// How many came before those: they are numbered from 1 on, through the forgotten ones
	forgotten: u32,
	/// The Lifetime before the first of them
	before: f32,
	/// When the newest point came that was over as a Lifetime came late: those up to it stay so, whatever that one leaves them
	/// ([`Lay::late`]). The last point is there past its time, as the next one is laid from it.
	gone: Option<f32>,
}

/// A frame that changed a trail's Lifetime.
#[derive(Clone, Copy, Debug)]
struct Change {
	at: f32,
	/// The Lifetime from it on
	now: f32,
	/// When the first point came that it cut, with all after it (none: `at`)
	from: f32,
	/// The number of the newest before it that cut from an earlier point on (0: none). It stands for those between them, which cut no point that
	/// it didn't.
	under: u32,
	/// And of one further under it, `skips` of those down: by these any of them is found in a few steps, however many there are
	skip: u32,
	skips: u32,
}

impl Lives {
	/// When a point came, or was last cut, and the Lifetime it goes by since; none: the trail's own.
	fn since(&self, point: &TrailPoint) -> (f32, Option<f32>) {
		let (number, _) = self.newest(|change| change.from <= point.time);
		// (one from before the point came didn't cut it, but gave it its Lifetime)
		let change = self.numbered(number);
		let life = if number == self.count() { None } else { Some(change.map_or(self.before, |change| change.now)) };
		(change.map_or(point.time, |change| change.at.max(point.time)), life)
	}

	/// The number of the last change, or of the last forgotten one.
	fn count(&self) -> u32 {
		self.forgotten + self.changes.len() as u32
	}

	/// The change of that number, unless it is forgotten.
	fn numbered(&self, number: u32) -> Option<&Change> {
		self.changes.get(number.checked_sub(self.forgotten + 1)? as usize)
	}

	/// The number of the newest that is so, of the last change and those under it, of which all under one that is so are too (none: of the last
	/// forgotten one). And how many it goes through.
	fn newest(&self, is_so: impl Fn(&Change) -> bool) -> (u32, usize) {
		let (mut number, mut visited) = (self.count(), 0);
		while let Some(change) = self.numbered(number).filter(|change| !is_so(change)) {
			number = if self.numbered(change.skip).is_some_and(|skip| !is_so(skip)) { change.skip } else { change.under };
			visited += 1;
		}
		(number.max(self.forgotten), visited)
	}

	/// Whether a point has no time left at `time`, where the trail's own Lifetime is `lifetime`.
	fn over(&self, point: &TrailPoint, time: f32, lifetime: f32) -> bool {
		self.is_gone(point) || over(self.since(point), time, lifetime)
	}

	fn is_gone(&self, point: &TrailPoint) -> bool {
		self.gone.is_some_and(|gone| point.time <= gone)
	}

	/// How many of the oldest of `points` have none, the `released` ones with them, whose changes can be forgotten. (Where it never
	/// changed, all that ever were can be there still. Else each frame lets go of them, and what two of different Lifetimes have left can
	/// be the same but for rounding: the older goes first.)
	fn expired(&self, points: &[TrailPoint], released: usize, time: f32, lifetime: f32) -> usize {
		let points = &points[released..];
		released + if self.changes.is_empty() { points.partition_point(|point| self.is_gone(point) || time - point.time > lifetime) } else { points.iter().take_while(|point| self.over(point, time, lifetime)).count() }
	}

	/// When the first of `points` came, the oldest first, that a Lifetime which goes from `was` to `now` at `time` cuts; none: `time`.
	fn cut<'a>(&self, points: impl IntoIterator<Item = &'a TrailPoint>, was: f32, now: f32, time: f32) -> f32 {
		let cut = points.into_iter().find(|point| {
			let (since, life) = self.since(point);
			f64::from(life.unwrap_or(was)) - (f64::from(time) - f64::from(since)) > f64::from(now)
		});
		cut.map_or(time, |point| point.time)
	}

	/// Lifetime goes from `was` to `now` in the frame at `time`, which finds these points, the oldest first. How many changes that goes
	/// through.
	fn change<'a>(&mut self, points: impl IntoIterator<Item = &'a TrailPoint>, was: f32, now: f32, time: f32) -> usize {
		let from = self.cut(points, was, now, time);
		let (under, visited) = self.newest(|change| change.from < from);
		let (skip, skips) = match self.numbered(under).map(|below| (below, self.numbered(below.skip))) {
			Some((below, Some(further))) if below.skips == further.skips => (further.skip, 1 + below.skips + further.skips),
			_ => (under, 1),
		};
		if self.changes.is_empty() {
			self.before = was;
		}
		self.changes.push_back(Change { at: time, now, from, under, skip, skips });
		visited + 1
	}

	/// Without the changes that no point which came at `oldest` or later goes by, and without the room for many once none is left. How
	/// many that goes through.
	fn forget(&mut self, oldest: f32) -> usize {
		let mut visited = 0;
		while let Some(change) = self.changes.front().copied().filter(|change| change.at <= oldest) {
			self.changes.pop_front();
			self.forgotten += 1;
			self.before = change.now;
			visited += 1;
		}
		if self.changes.is_empty() && self.changes.capacity() > 64 {
			self.changes = Default::default();
		}
		visited
	}

	/// As before the frame at `time`: the Lifetime there was then; none: today's. And how many later changes that takes back.
	fn back_to(&mut self, time: f32) -> (Option<f32>, usize) {
		let kept = self.changes.partition_point(|change| change.at < time);
		let visited = self.changes.len() - kept;
		self.changes.truncate(kept);
		((visited > 0).then(|| self.changes.back().map_or(self.before, |change| change.now)), visited)
	}
}

/// Whether nothing is left at `time` of what goes by a Lifetime (none: `lifetime`) since then.
fn over((since, life): (f32, Option<f32>), time: f32, lifetime: f32) -> bool {
	time - since > life.unwrap_or(lifetime)
}

/// What a trail's points live by at the moment drawn ([`Lay::lives_at`]).
#[derive(Default)]
pub struct LivesNow<'a> {
	lives: Option<&'a Lives>,
	/// How many of the oldest points Roblox has let go of: a Lifetime that comes late brings none of them back
	released: usize,
	/// What changed since the last frame: when, from which point on it cut them ([`Change::from`]), and the Lifetime of that frame
	change: Option<[f32; 3]>,
}

impl LivesNow<'_> {
	fn since(&self, point: &TrailPoint) -> (f32, Option<f32>) {
		let (since, life) = self.lives.map_or((point.time, None), |lives| lives.since(point));
		match self.change {
			Some([at, from, _]) if from <= point.time => (at.max(point.time), None),
			Some([_, _, was]) => (since, life.or(Some(was))),
			None => (since, life),
		}
	}

	/// Whether the `index`th of the trail's points is gone at `time`, where its own Lifetime is `lifetime`.
	pub fn over(&self, index: usize, point: &TrailPoint, time: f32, lifetime: f32) -> bool {
		index < self.released || self.lives.is_some_and(|lives| lives.is_gone(point)) || over(self.since(point), time, lifetime)
	}

	/// A `time` for a point that is so long before `now` as it has of the trail's own `lifetime` behind it.
	pub fn drawn(&self, point: &TrailPoint, now: f32, lifetime: f32) -> f32 {
		let (since, life) = self.since(point);
		life.map_or(since, |life| ((f64::from(since) + f64::from(life) - f64::from(lifetime)) as f32).min(now))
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
			&& Self::rests(last, newest)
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

	/// Whether the newest point is at the `last` one, or there is none.
	fn rests(last: &TrailPoint, newest: Option<&TrailPoint>) -> bool {
		newest.is_none_or(|newest| !newest.starts_strip && last.way(newest) < 1e-4)
	}

	/// With no more than the oldest points.
	fn keep_oldest(&mut self, count: usize) {
		if let Some(laid) = &mut self.0 {
			laid.truncate(count);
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
	/// Some frame changed one of them. (Set to what it was, or changed and set back within a frame, it changes nothing.)
	changed: bool,
	/// How many of the oldest points Lifetime has cut before the first change, which go when the frames are read ([`Lay::settle`]):
	/// taken out one by one they would move all others at each frame.
	old: usize,
	/// How many MaxLength and [`MOST_POINTS`] have with them: only from the first change on does it matter that those are gone for
	/// good, and what is drawn before it can't depend on whether it comes.
	beyond: usize,
	/// The points past Lifetime that Roblox still keeps ([`TRAIL_HELD`]) and that are gone from the trail's own here
	pub held: Vec<TrailPoint>,
	/// How many of the trail's oldest points Roblox has let go of that are still there here. They are gone for good, whatever Lifetime
	/// comes for the frames that let go of them.
	pub released: usize,
	/// The two newest points it let go of that are no longer there, the older first: the one after them was laid from the last, which
	/// followed its attachments until it was far enough from the one before it. Where MaxLength cut them they can be newer than some `held`
	behind: [Option<TrailPoint>; 2],
	lives: Lives,
	/// Its last frame
	time: f32,
	/// From which frames on the texture was laid by another TextureLength, each with that one, and what it was laid by before the first
	lengths: std::collections::VecDeque<(f32, f32)>,
	length: f32,
	/// The TextureLength that the only point left was last laid by, as the one before it went (0: none did)
	alone: f32,
	/// While frames are read again ([`Lay::back_to`]): [`Lives::gone`] as they had left it, which counts again after them
	gone: Option<f32>,
	/// And when the newest point came that it had let go of then, and how many it `held` that weren't read again
	out: Option<f32>,
	stayed: usize,
	/// The point before the only one left, and its place, where only a later frame than the one that is read again let go of it: this one still
	/// lays the last from it
	from: Option<(TrailPoint, [f32; 2])>,
	/// How many points and changes of Lifetime the frames went through (tests)
	pub visited: usize,
}

impl Lay {
	/// Of a trail that begins, which has nothing yet and lay `by` this before its first frame.
	pub fn begun(by: Laying) -> Self {
		Self { by: Some(by), ..Self::default() }
	}

	/// A frame clears the trail.
	pub fn clear(&mut self) {
		(self.laid, self.old, self.beyond, self.held, self.released, self.behind, self.lives) = Default::default();
		self.lengths.clear();
		self.from = None;
	}

	/// A frame lays the newest point ([`Laid::step`]).
	pub fn step(&mut self, points: &[TrailPoint], newest: Option<&TrailPoint>, texture_length: f32) {
		if let (Some((before, place)), [last], Some(laid)) = (self.from.take(), points, self.laid.0.as_mut().and_then(|laid| laid.first_mut()))
			&& !last.starts_strip
			&& Laid::rests(last, newest)
		{
			*laid = place.map(|place| place - before.way(last) / texture_length);
			self.alone = texture_length;
		}
		self.laid.step(points, newest, texture_length);
	}

	/// The newest of the points it let go of, if it knows it, and the first after that of those it still has: how far back the trail can be
	/// read again.
	pub fn ends<'a>(&'a self, points: &'a [TrailPoint]) -> [Option<&'a TrailPoint>; 2] {
		let (released, left) = points.split_at(self.released.min(points.len()));
		let gone = released.last().or(self.behind[1].as_ref());
		let held = gone.map_or(0, |gone| self.held.partition_point(|point| point.time <= gone.time));
		[gone, self.held.get(held).or(left.first())]
	}

	/// Whether it knows how far the newest of the points it let go of was from the one before it.
	pub fn knows_step(&self, points: &[TrailPoint]) -> bool {
		self.ends(points)[0].is_some_and(|point| point.starts_strip) || self.released.min(points.len()) + self.behind.iter().flatten().count() > 1
	}

	/// These points, the oldest first, are let go of and no longer there.
	fn leave(behind: &mut [Option<TrailPoint>; 2], points: &[TrailPoint]) {
		for &point in &points[points.len().saturating_sub(2)..] {
			if behind[1].is_none_or(|last| last.time < point.time) {
				*behind = [behind[1], Some(point)];
			} else if behind[0].is_none_or(|last| last.time < point.time) && behind[1].is_some_and(|last| last.time > point.time) {
				// (an expired one, where MaxLength cut the next before the tenth let it go)
				behind[0] = Some(point);
			}
		}
	}

	/// The TextureLength that the last frame before the one at `time` laid the texture by (none: the last one it read).
	fn laid_by(&self, time: Option<f32>) -> f32 {
		let last = time.map_or(self.lengths.len(), |time| self.lengths.partition_point(|&(from, _)| from < time - 1e-6));
		match last.checked_sub(1) {
			Some(last) => self.lengths[last].1,
			None if self.lengths.is_empty() => self.by.map_or(1.0, |by| by.texture_length),
			None => self.length,
		}
	}

	/// When the newest of the trail's points came that has no time left at `last`, the last frame it read. (Also the last point and the one
	/// that follows the attachments, which are there past their time.)
	fn went<'a>(&mut self, points: impl Iterator<Item = &'a TrailPoint>, last: f32) -> Option<f32> {
		let lifetime = self.by?.lifetime;
		let over = points.enumerate().take_while(|(index, point)| *index < self.released || self.lives.over(point, last, lifetime)).last();
		self.visited += over.map_or(0, |(index, _)| index) + 1;
		over.map(|(_, point)| point).or(self.held.last()).map(|point| point.time).or(self.lives.gone)
	}

	/// Back to before the frame at `start`, as something came late for it: the frames from there to `last` are read again. The `points` that
	/// had come by then stay as they are, and so do the expired ones that Roblox still keeps, but for those that the
	/// next one is laid from. `following`: where its attachments were then, if a point followed them. `by`: what the texture lay by.
	pub fn back_to(&mut self, points: &mut Vec<TrailPoint>, dropped: &mut f32, start: f32, last: f32, following: Option<&TrailPoint>, by: Laying) {
		// (the last one is laid anew from the one before it while the trail rests or is off, and so is one that follows its attachments)
		let least = 2 + usize::from(following.is_some());
		let gone = self.went(points.iter(), last);
		self.out = self.ends(points)[0].map(|point| point.time);
		let (mut next, mut after) = (points.first().copied(), points.get(1).map(|point| point.time));
		let mut alone = Some(self.alone).filter(|&length| length > 0.0 && points.len() == 1);
		let mut place = self.laid.0.as_ref().and_then(|laid| laid.first().copied());
		points.truncate(points.partition_point(|point| point.time < start));
		self.laid.keep_oldest(points.len());
		self.released = self.released.min(points.len());
		while points.len() < least {
			// (none that is only expired comes before one that is let go of)
			let newer = |point: &TrailPoint| self.released == 0 && self.behind[1].is_none_or(|gone| gone.time < point.time);
			let (point, released) = match self.held.pop_if(|point| newer(point)) {
				Some(point) => (point, 0),
				None => match self.behind[1].take() {
					Some(point) => (point, 1),
					None => break,
				},
			};
			if released > 0 {
				self.behind = [None, self.behind[0]];
			}
			*dropped = next.filter(|next| !next.starts_strip).map_or(0.0, |next| (*dropped - point.way(&next)).max(0.0));
			// (the one after it was laid from it by the TextureLength of the last frame that had none newer, or one that hadn't left it yet. That one
			// can be a point by now, as old as when it was first there)
			let waits = following.is_some() && points.len() <= 2 && points.first().is_some_and(|last| Laid::rests(last, following));
			let length = alone.take().or(waits.then_some(by.texture_length)).unwrap_or_else(|| self.laid_by(after));
			place = place.zip(next).map(|(place, next)| if next.starts_strip { [0.0; 2] } else { place.map(|place| place + point.way(&next) / length) });
			(after, next) = (next.map(|next| next.time), Some(point));
			if point.time < start {
				points.insert(0, point);
				match (&mut self.laid.0, place) {
					(Some(laid), Some(place)) => laid.insert(0, place),
					_ => self.laid = Laid::default(),
				}
				self.released += released;
			}
		}
		if points.is_empty() {
			// (what lies behind the one it is read again from stays: the point before that isn't known any more)
			self.laid = Laid::default();
		}
		self.stayed = self.held.len();
		self.lengths.truncate(self.lengths.partition_point(|&(from, _)| from < start - 1e-6));
		// (the newest is laid anew in each frame until the next comes, so by a later TextureLength since)
		if points.last().is_some_and(|last| Laid::rests(last, following)) {
			self.laid.step(points, None, by.texture_length);
		}
		let (lifetime, visited) = self.lives.back_to(start);
		self.visited += visited;
		self.by = self.by.map(|was| Laying { lifetime: lifetime.unwrap_or(was.lifetime), ..by });
		// (what MaxLength had cut by the frame before, which the next change leaves gone)
		let found = &points[..points.partition_point(|point| point.time < last - 1e-6)];
		let cut = by.max_length > 0.0 && !found.is_empty();
		(self.old, self.beyond) = self.by.filter(|_| cut).map(|by| by.cuts(found, &self.lives, self.released.min(found.len()), last)).filter(|(old, gone)| gone > old).unwrap_or_default();
		self.visited += if cut { found.len() } else { 0 };
		(self.gone, self.lives.gone, self.time) = (gone, None, f32::NEG_INFINITY);
	}

	/// Back to before its first frame ([`Lay::back_to`]), as [`Lay::begun`].
	pub fn begin(&mut self, by: Laying) {
		(self.by, self.changed) = (Some(by), false);
	}

	/// A Clear came late for the frame at `at`, after which the trail is read again from later on: none of its `points` from before it is there,
	/// and what lies behind the first is counted from the Clear, if the point before that one is known.
	pub fn clear_before(&mut self, points: &mut Vec<TrailPoint>, dropped: &mut f32, at: f32) {
		let before = |point: &TrailPoint| point.time < at - 1e-6;
		let (held, gone) = (self.held.partition_point(before), points.partition_point(before));
		if held + gone > 0 || self.behind[1].as_ref().is_some_and(before) {
			self.held.drain(..held);
			points.drain(..gone);
			self.laid.drop_oldest(gone);
			self.released = self.released.saturating_sub(gone);
			// (what MaxLength cut since then stays the last that is gone)
			if self.behind[1].as_ref().is_some_and(before) {
				self.behind = Default::default();
			}
			let left = self.held.iter().chain(points.first());
			*dropped = left.clone().zip(left.skip(1)).fold(0.0, |length, (point, next)| if next.starts_strip { 0.0 } else { length + point.way(next) });
		}
		self.visited += held + gone + self.held.len();
	}

	/// The last frame lets go of the expired once there are [`TRAIL_HELD`], with the point that came in it, which can be past its time after a rest.
	fn release(&mut self, points: &[TrailPoint]) {
		let Some(by) = self.by else { return };
		// (one more is past it where the last point is too, which stays)
		let expired = self.lives.expired(points, self.released, self.time, by.lifetime);
		if self.held.len() + expired >= self.released + TRAIL_HELD {
			Self::leave(&mut self.behind, &self.held);
			self.held.clear();
			self.stayed = 0;
			self.released = expired;
		}
	}

	/// A frame at `time` finds the trail's `points` as the one before left them, the last perhaps `following` its attachments: they
	/// live and the texture lies by `now` from here on. Studio lets go of a point for good once Lifetime or MaxLength cut it, and here so
	/// does every frame from the first change on. `dropped` is the length of the piece of `points[0]` behind it.
	pub fn frame(&mut self, points: &mut Vec<TrailPoint>, following: &mut Option<TrailPoint>, dropped: &mut f32, time: f32, now: Laying) {
		self.release(points);
		self.time = time;
		let (was, several) = (self.by.replace(now), points.len() > 1);
		self.changed |= was.is_some_and(|was| !was.same(&now));
		if self.changed {
			// (before the rest: however many points came until the first change, it goes through the most there can be after it)
			let (old, beyond) = (std::mem::take(&mut self.old), std::mem::take(&mut self.beyond));
			self.let_go(points, old, beyond, dropped);
		}
		// (what is let go of is still among them where it went as a Lifetime came late)
		let out = &points[self.released..];
		let oldest = self.held.first().or(out.first()).or(following.as_ref()).map_or(time, |point| point.time).max(time - LONGEST_LIFE);
		self.visited += self.lives.forget(oldest);
		// (one from the frame the oldest came in stays: the point before that was laid by the length until then, [`Lay::laid_by`])
		while let Some(&(_, length)) = self.lengths.front().filter(|(from, _)| *from < oldest - 1e-6) {
			self.length = length;
			self.lengths.pop_front();
		}
		if let Some(was) = was.filter(|was| was.texture_length != now.texture_length) {
			if self.lengths.is_empty() {
				self.length = was.texture_length;
			}
			self.lengths.push_back((time, now.texture_length));
		}
		if let Some(was) = was.filter(|was| was.lifetime != now.lifetime) {
			self.visited += self.lives.change(out.iter().chain(following.as_ref()), was.lifetime, now.lifetime, time) + points.len();
		}
		points.extend(*following);
		if let Some(was) = was.filter(|_| self.changed) {
			self.visited += self.laid.turn(points, *dropped, was, now);
		}
		let released = self.released;
		let (old, gone) = now.cuts(points, &self.lives, released, time);
		if now.max_length > 0.0 {
			self.visited += points.len() - gone;
		}
		let lays = self.changed && released > 0 && released + 1 + usize::from(following.is_some()) == points.len() && now.cuts(points, &self.lives, 0, time).1 < released;
		points.truncate(points.len() - usize::from(following.is_some()));
		if self.changed {
			self.from = self.laid.0.as_ref().filter(|_| lays).and_then(|laid| Some((points[released - 1], *laid.get(released - 1)?)));
			self.let_go(points, old, gone, dropped);
			if let Some(was) = was.filter(|_| several && points.len() == 1) {
				self.alone = was.texture_length;
			}
		} else {
			(self.old, self.beyond) = (old, self.beyond.max(gone));
		}
	}

	/// The frames are read as far as they go: the points Lifetime cut before the first change go too, and those Roblox let go of.
	pub fn settle(&mut self, points: &mut Vec<TrailPoint>, dropped: &mut f32) {
		self.release(points);
		self.lives.gone = self.gone.take().into_iter().chain(self.lives.gone).reduce(f32::max);
		// (what followed the attachments again was let go of all the same)
		if let Some(out) = self.out.take() {
			let stayed = self.stayed.min(self.held.len());
			let held = stayed + self.held[stayed..].partition_point(|point| point.time <= out);
			Self::leave(&mut self.behind, &self.held[stayed..held]);
			self.held.drain(stayed..held);
			self.released = self.released.max(points.partition_point(|point| point.time <= out));
		}
		let old = std::mem::take(&mut self.old).max(self.released).min(points.len().saturating_sub(1));
		self.beyond = self.beyond.saturating_sub(old);
		let several = points.len() > 1;
		self.let_go(points, old, old, dropped);
		if let Some(by) = self.by.filter(|_| several && points.len() == 1) {
			self.alone = by.texture_length;
		}
	}

	/// Without the oldest `gone` points, `old` of them for their Lifetime, but for the last: the next is laid from it.
	fn let_go(&mut self, points: &mut Vec<TrailPoint>, old: usize, gone: usize, dropped: &mut f32) {
		let gone = gone.min(points.len().saturating_sub(1));
		if gone > 0 {
			let (old, released) = (old.min(gone), self.released.min(gone));
			Self::leave(&mut self.behind, &points[..released]);
			self.held.extend(points[..old].iter().skip(released));
			// (MaxLength's are gone for good at once. The one before the first of them is the last of the expired, if there are any since)
			if old.max(released) < gone {
				if self.held.last().zip(self.behind[1]).is_some_and(|(held, gone)| gone.time < held.time) {
					self.behind = Default::default();
				}
				Self::leave(&mut self.behind, &points[old.max(released)..gone]);
			}
			self.released = self.released.saturating_sub(gone);
			for pair in points[..=gone].windows(2) {
				*dropped = if pair[1].starts_strip { 0.0 } else { *dropped + pair[0].way(&pair[1]) };
			}
			points.drain(..gone);
			self.laid.drop_oldest(gone);
			self.visited += gone + points.len();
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

	/// What the trail's `points` live by at a moment after the last frame, which they are from, where it goes by `now`.
	pub fn lives_at(&self, points: &[TrailPoint], time: f32, now: Laying) -> LivesNow<'_> {
		let change = self.by.filter(|was| was.lifetime != now.lifetime).map(|was| {
			let from = self.lives.cut(&points[self.released..], was.lifetime, now.lifetime, time);
			[time, from, was.lifetime]
		});
		LivesNow { lives: Some(&self.lives), released: self.released, change }
	}

	/// Lifetime came late, in a live scene that let go of its past, for frames the trail has read: for the first of `frames`, which go on
	/// to the last one it read. From there on each frame has the `lifetime` it has now, for what is out and for what Roblox still keeps
	/// of the expired. What went by then stays gone. `began`: the Lifetime it had before its first frame, where that came late too. `follows`:
	/// whether a point followed the attachments in a frame.
	pub fn late(&mut self, points: &mut Vec<TrailPoint>, following: Option<TrailPoint>, dropped: &mut f32, frames: &[f32], began: Option<f32>, (lifetime, follows): (impl Fn(f32) -> f32, impl Fn(f32) -> bool)) {
		let (Some(by), Some((&first, &last))) = (self.by, frames.first().zip(frames.last())) else { return };
		let before = began.unwrap_or(by.lifetime);
		let changes = self.changed || frames.iter().any(|&frame| lifetime(frame) != before);
		if !changes && before == by.lifetime {
			return;
		}
		if changes && !self.changed {
			// (its first change: as in [`Lay::frame`], what follows goes through the most points there can be after it)
			self.changed = true;
			let (old, beyond) = (std::mem::take(&mut self.old), std::mem::take(&mut self.beyond));
			self.let_go(points, old, beyond.max(points.len().saturating_sub(MOST_POINTS)), dropped);
		}
		let gone = self.went(points.iter().chain(&following), last);
		let kept: Vec<TrailPoint> = self.held.iter().chain(points.iter().skip(self.released)).copied().chain(following).collect();
		let fixed = kept.len() - usize::from(following.is_some());
		let (then, visited) = self.lives.back_to(first);
		self.visited += visited;
		let mut was = began.or(then).unwrap_or(by.lifetime);
		let (mut expired, mut released, mut changed) = (0, 0, false);
		for (index, &frame) in frames.iter().enumerate() {
			let now = lifetime(frame);
			if now != was {
				let found = kept.partition_point(|point| point.time < frame);
				self.visited += self.lives.change(&kept[..found], was, now, frame) + found;
				(was, changed) = (now, true);
			}
			while expired < fixed && over(self.lives.since(&kept[expired]), frame, was) {
				// (the newest there was then had yet to come if it still followed the attachments: the next one is from the frame after it came)
				let newest = frames.get(index + 1).is_some_and(|&next| kept.get(expired + 1).is_none_or(|point| point.time > next));
				if newest && follows(frame) {
					break;
				}
				expired += 1;
			}
			if expired >= released + TRAIL_HELD {
				released = expired;
			}
		}
		// (as in [`Lay::frame`], which doesn't see a Lifetime that came late for the frame before it change)
		self.visited += self.lives.forget(kept.get(released).map_or(last, |point| point.time).max(last - LONGEST_LIFE));
		let held = released.min(self.held.len());
		Self::leave(&mut self.behind, &self.held[..held]);
		self.held.drain(..held);
		self.released += released - held;
		self.by = Some(Laying { lifetime: was, ..by });
		// (a frame that is as the one before it again took a change back: what went by that one is gone all the same)
		if changed || began.or(then).is_some() {
			self.lives.gone = gone;
		}
	}

	/// How many changes of Lifetime and TextureLength it keeps (tests).
	pub fn changes(&self) -> usize {
		self.lives.changes.len() + self.lengths.len()
	}

	/// Goes on from a trail that nothing had changed yet, which lay by `by`. `found`: the points that its last frame, at `time`, found
	/// and cut, so without the one it made itself. (An earlier frame can have cut more where the newest point, following its
	/// attachments, came back towards the one before it: one or two points, or more where those behind lie closer together than
	/// today's MinLength.) `held_from`: when the first came of those that Roblox has not let go of.
	pub fn from(by: Laying, found: &[TrailPoint], time: f32, held_from: f32) -> Self {
		let (old, beyond) = by.cuts(found, &Lives::default(), 0, time);
		let released = found.partition_point(|point| point.time < held_from);
		Self { by: Some(by), old, beyond, released, ..Self::default() }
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
	/// The moment drawn, seconds after the playback started (what each point has of its Lifetime behind it is `time - point.time`).
	pub time: f32,
	/// The distance along the trail of its oldest point from where that point's piece began (points dropped
	/// for age or MaxLength), for Static textures.
	pub dropped_length: f32,
	/// The box round the points past Lifetime that Roblox still keeps ([`TRAIL_HELD`]): they draw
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
