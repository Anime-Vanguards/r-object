//! The shadow maps of the sky's light, the sun's or by night the moon's, that a frame draws again (client 0.751; notes/cost.md "Shadows in
//! motion").
//!
//! - What casts is held in groups ([`super::groups`]). A group is in a map or not by the box round it, laid along the light.
//! - Each of the four maps serves a slice of the view ([`MAPS`]). It holds the groups whose way to the light passes through the ball round
//!   that slice, if their shadow may meet the view ([`Sight`]), and of those the single parts within its window.
//! - A change has the maps that hold its group drawn again in its frame, a part that comes to a group or leaves it in the next one too. The
//!   group is recent for 300 frames after that and after a map first took it in ([`rested`]). While enough of those in a map are at rest, three in
//!   the nearest and three more in each farther one ([`LAYERED`]), the recent groups alone are drawn, over a copy of the others; else all of it.
//! - All of a map is drawn again when its window moves: the first map's with the camera, the farther ones' in steps, all of them with the field
//!   of view and as the light turns ([`Window`]). After a turn of the light nothing is at rest: every group is recent for 300 frames.
//! - The first map is blurred and copied as one piece, a farther one by those of its tiles that changed and may show ([`Ball::tiles`]).
//! - Each successive map draws a mesh one level coarser if available ([`super::STEPS`]), however far it is.

use std::collections::{HashMap, HashSet};

use glam::{BVec2, Vec2, Vec3, Vec3Swizzles};
use rbx_dom_weak::types::Ref;

use super::groups::{Caster, FRAME, Group, Groups, rested};
use super::{Bounds, Skylit, View};
use crate::cost::Count;

/// A map, by the slice of the view it serves.
struct Map {
	/// How far ahead of the camera the slice starts and ends.
	near: f32,
	far: f32,
	/// How far from the ball's middle groups are taken in, in radii.
	reach: f32,
	/// Usual half-width for single parts in radii of the ball. Also the end along the light, which the farther maps may cut at one radius
	/// ([`Held::drawn`]). The window is open towards it.
	window: f32,
	/// The least diagonal of a caster, in radii.
	least: f32,
}

const MAPS: [Map; 4] = [
	Map { near: 0.0, far: 20.0, reach: 1.0, window: 1.05, least: 0.01092 },
	Map { near: 20.0, far: 45.0, reach: 1.0, window: 1.022, least: 0.00535 },
	Map { near: 45.0, far: 140.0, reach: 1.0, window: 1.0195, least: 0.00393 },
	Map { near: 140.0, far: 600.0, reach: 1.004, window: 1.0195, least: 0.00187 },
];
/// The steps in which all maps but the first follow the camera, across the light and along it, each as wide as a tile that is blurred, and the
/// finer tiles their windows are made of, to a radius.
const STEPS: f32 = 4.0;
const TILES: f32 = 16.0;
/// The farthest a group's way to the light may pass the camera.
const FARTHEST: f32 = 600.0;
/// How far a shadow is taken to fall.
const FALL: f32 = 2000.0;
/// How many groups in a map have to be at rest for the recent ones to be drawn over a copy of the others, for each step of its distance: 3, 6, 9 and 12.
/// Each counts once, whatever it holds, seen or not, casting or not.
const LAYERED: usize = 3;
/// Trial half-width of the last map across the light, in radii. Two rows of casters put it between 1.00803 and 1.00963.
const LAST_SIDE: f32 = 1.009;
/// The height of the light above which its maps lie by the world's Z: by the recordings one of 0.73 does, of 0.65, 0.60 and less not. (The lights' ways turn
/// at 0.7, `lamps::Way`.)
const STEEP: f32 = 0.7;
/// The tiles of a map. The nearest one is gone over in one piece as large.
pub(super) const WHOLE: u64 = 64;
/// How far the light turns before the maps are drawn for it: 0.036 degrees redraws nothing, 0.3 does.
const TURN: f32 = 1e-3;
/// The triangles of a tile in a draw that blurs a map or copies one.
const QUAD: u64 = 2;

/// What the sky's light falls on in one frame.
#[derive(Default)]
pub(super) struct Sky {
	pub global_shadows: bool,
	/// The way the light goes; none at Brightness 0, which has no such shadows.
	pub light: Option<Vec3>,
	pub groups: Groups,
}

/// The light's own axes: two across it, then its way.
struct Axes([Vec3; 3]);

impl Axes {
	/// By the world's up, but by its Z under a light steeper than [`STEEP`]: which way the maps' steps go.
	fn of(light: Vec3) -> Self {
		let up = if light.y.abs() > STEEP { Vec3::Z } else { Vec3::Y };
		let across = (up - light * light.dot(up)).try_normalize().unwrap_or(Vec3::X);
		Axes([across, light.cross(across), light])
	}

	fn along(&self, way: Vec3) -> Vec3 {
		Vec3::from(self.0.map(|axis| axis.dot(way)))
	}

	/// A box of the world, laid along them.
	fn lay(&self, (low, high): Bounds) -> Laid {
		let half = (high - low) * 0.5;
		Laid { middle: self.along((low + high) * 0.5), half: Vec3::from(self.0.map(|axis| axis.abs().dot(half))) }
	}
}

struct Laid {
	middle: Vec3,
	half: Vec3,
}

impl Laid {
	/// Whether it overlaps this square of a map, across the light.
	fn overlaps(&self, middle: Vec2, half: f32) -> bool {
		(self.middle.xy() - middle).abs().cmplt(self.half.xy() + Vec2::splat(half)).all()
	}

	/// How far it stands from the light's ray through `place`.
	fn beside(&self, place: Vec3) -> f32 {
		((self.middle - place).xy().abs() - self.half.xy()).max(Vec2::ZERO).length()
	}

	/// Whether its shadow or the box itself meets a ball.
	fn meets(&self, ball: &Ball) -> bool {
		let past = (self.middle.z - self.half.z - ball.middle.z).max(0.0);
		self.beside(ball.middle).hypot(past) <= ball.reach
	}
}

/// The ball round a map's slice of the view, its middle in the light's axes.
struct Ball {
	middle: Vec3,
	radius: f32,
	/// How far from its middle groups are taken in.
	reach: f32,
}

impl Ball {
	/// A single box must overlap the outermost tile on both ends of each axis.
	fn covered_by(&self, laid: &Laid) -> bool {
		let inner = self.radius - self.radius / STEPS;
		((self.middle - laid.middle).xy().abs() + Vec2::splat(inner)).cmplt(laid.half.xy()).all()
	}

	/// How many of the map's tiles are blurred, at least one: those that may show in the view from `eye` between `planes`, all in the light's
	/// axes, and lie under one of the `changed` boxes, if not all of the map is drawn. A tile is as long as the ball along the light.
	fn tiles(&self, eye: Vec3, planes: &[Vec3], changed: Option<&[&Laid]>) -> u64 {
		let half = self.radius / STEPS * 0.5;
		let blurred = self.showing(eye, planes).filter(|&middle| changed.is_none_or(|boxes| boxes.iter().any(|laid| laid.overlaps(middle, half))));
		(blurred.count() as u64).max(1)
	}

	/// The middles of the tiles that may show in the view between `planes`, in the light's axes. A tile is as long as the ball along the light.
	fn showing(&self, eye: Vec3, planes: &[Vec3]) -> impl Iterator<Item = Vec2> {
		let side = self.radius / STEPS;
		let half = Vec3::new(side * 0.5, side * 0.5, self.radius);
		let count = STEPS as i32;
		let tiles = (-count..count).flat_map(move |x| (-count..count).map(move |y| Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * side));
		tiles.filter_map(move |off| {
			let middle = self.middle + off.extend(0.0);
			planes.iter().all(|&plane| (middle - eye).dot(plane) + half.dot(plane.abs()) >= 0.0).then_some(middle.xy())
		})
	}

	/// Count a group's triangles unless it lies over tiles but none of them may show. Keep the rim beyond the last tile and the empty list
	/// (no test, or a blur of one tile whose place we don't know).
	fn charges(&self, group: &Laid, showing: &[Vec2]) -> bool {
		showing.is_empty() || !group.overlaps(self.middle.xy(), self.radius) || showing.iter().any(|&middle| group.overlaps(middle, self.radius / STEPS * 0.5))
	}
}

impl Map {
	fn radius(&self, view: &View) -> f32 {
		let corner = view.tall.hypot(view.wide);
		(self.far * corner).max((self.far - self.near).hypot(self.near * corner))
	}

	fn ball(&self, view: &View, axes: &Axes) -> Ball {
		let radius = self.radius(view);
		let ahead = if self.near == 0.0 { radius } else { self.far };
		let mut middle = axes.along(view.ahead(ahead));
		if self.near > 0.0 {
			let step = radius / STEPS;
			middle = (middle / step).round() * step;
		}
		Ball { middle, radius, reach: radius * self.reach }
	}

	/// Whether one of a group's casters is drawn.
	fn takes(&self, ball: &Ball, axes: &Axes, group: &Group, caster: &Caster, (side, end): (f32, f32)) -> bool {
		let diagonal = match group.bounds {
			Some((low, high)) if group.character => low.distance(high),
			_ => caster.diagonal,
		};
		let laid = axes.lay(caster.bounds);
		let off = laid.middle - ball.middle;
		let edge = laid.half.xy() + Vec2::splat(side * ball.radius);
		diagonal >= self.least * ball.radius && off.xy().abs().cmple(edge).all() && off.z <= laid.half.z + end * ball.radius
	}
}

/// The ground a map was drawn for, across the light. It serves until the view needs more.
#[derive(Clone, Copy)]
struct Window {
	radius: f32,
	step: Vec2,
	/// The first and the last of its tiles.
	low: Vec2,
	high: Vec2,
}

impl Window {
	fn of(map: &Map, view: &View, axes: &Axes) -> Self {
		let radius = map.radius(view);
		let end = view.ahead(map.far);
		let (right, up) = (view.right * (map.far * view.wide), view.up * (map.far * view.tall));
		let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
		for corner in [view.eye, end + right + up, end + right - up, end - right + up, end - right - up] {
			let corner = axes.along(corner).xy();
			(low, high) = (low.min(corner), high.max(corner));
		}
		let middle = axes.along(end).xy();
		let step = (middle * STEPS / radius).round();
		let (edge, tile) = (Vec2::splat(radius), radius / TILES);
		low = low.max(middle - edge).max(step * radius / STEPS - edge);
		high = high.min(middle + edge).min(step * radius / STEPS + edge);
		Window { radius, step, low: (low / tile).floor(), high: (high / tile).ceil() }
	}

	fn serves(&self, next: &Window) -> bool {
		self.radius == next.radius && self.step == next.step && next.low.cmpge(self.low).all() && next.high.cmple(self.high).all()
	}
}

/// What the maps keep from the frames before, over a timeline.
#[derive(Default)]
pub(super) struct Held {
	groups: HashMap<u64, Kept>,
	hops: HashMap<Ref, (u64, u64)>,
	apart: HashMap<Ref, Arrival>,
	visitors: HashMap<u64, Visitors>,
	windows: [Option<Window>; 4],
	/// No groups were within shadow reach on the previous update.
	vacant: bool,
	/// The last direction drawn, even through consecutive frames without light.
	light: Option<Vec3>,
	/// When it first came on or last turned, if it did since the first frame.
	turned: Option<f32>,
	/// The frame drawn last.
	at: Option<f32>,
	/// What the maps drawn again in it went through.
	pub lit: Skylit,
}

struct Arrival {
	cell: u64,
	state: u64,
	changed: f32,
}

/// What to take out of the cell's rest clock, but not out of the tile updates.
#[derive(Default)]
struct Visitors {
	state: u64,
	parts: u64,
	count: u64,
	recent: HashSet<usize>,
}

struct Kept {
	state: u64,
	parts: u64,
	/// Full group, including recent arrivals, for the dirty tiles.
	raw: (u64, u64),
	raw_came: f32,
	cell: u64,
	/// When any of it changed last, and when a part came or left.
	changed: f32,
	came: f32,
	/// When a map first took it in.
	met: Option<f32>,
	/// Whether the maps that hold it are drawn in this frame.
	due: bool,
	recent: bool,
	/// Whether it has a casting look or a caster, even one too small for a map.
	casting: bool,
	/// Whether passing into or out of the recent layer affects the copy in this frame.
	turned: bool,
}

/// The recent groups' part of a map, or the others'.
#[derive(Default)]
struct Layer {
	batches: HashSet<u64>,
	triangles: u64,
}

impl Held {
	pub(super) fn advance(&mut self, now: &super::Moment, before: &super::Moment, view: &View, was: &View, moved: &[Ref], at: f32) -> Count {
		if self.continuous(at) {
			self.relocate(&now.bodies, &before.bodies, moved, at);
		} else {
			self.hops.clear();
			self.gather(&before.bodies, at - 2.0 * FRAME);
			self.resume(&before.sky, was, at);
		}
		self.gather(&now.bodies, at);
		self.draw(&now.sky, &before.sky, view, was, at)
	}

	fn continuous(&self, at: f32) -> bool {
		self.at.is_some_and(|last| at > last && at - last < 1.5 * FRAME)
	}

	/// Moving through three distinct cells on consecutive updates leaves the arrival out
	/// of its neighbours' rest clock. A pause or a missing update interrupts the route.
	fn relocate(&mut self, now: &HashMap<Ref, super::Body>, before: &HashMap<Ref, super::Body>, moved: &[Ref], at: f32) {
		let mut hops = HashMap::new();
		for id in moved {
			let Some(current) = now.get(id).and_then(|b| b.member.as_ref()) else { continue };
			let Some(prior) = before.get(id).and_then(|b| b.member.as_ref()) else { continue };
			if current.cell == prior.cell {
				continue;
			}
			if let Some(&(from, to)) = self.hops.get(id)
				&& to == prior.cell && from != current.cell
			{
				self.apart.insert(*id, Arrival { cell: current.cell, state: current.state, changed: at + FRAME });
			}
			hops.insert(*id, (prior.cell, current.cell));
		}
		self.hops = hops;
	}

	fn gather(&mut self, now: &HashMap<Ref, super::Body>, at: f32) {
		self.visitors.clear();
		self.apart.retain(|id, Arrival { cell, state, changed }| {
			let Some(part) = now.get(id).and_then(|b| b.member.as_ref()) else { return false };
			if part.cell != *cell { return false; }
			if *state != part.state {
				*state = part.state;
				*changed = at.max(*changed);
			}
			let visitors = self.visitors.entry(*cell).or_default();
			visitors.state = visitors.state.wrapping_add(part.state);
			visitors.parts = visitors.parts.wrapping_add(super::hashed(id));
			visitors.count += 1;
			if !rested(at, *changed) {
				visitors.recent.extend(part.casters.clone());
			}
			true
		});
	}

	/// Frames were left out. Take the maps as the last frame before this one drew them.
	fn resume(&mut self, before: &Sky, was: &View, at: f32) {
		self.turn(before.light, at - 2.0 * FRAME);
		self.light = before.light;
		self.vacant = false;
		self.windows = [None; 4];
		if let Some(light) = before.light {
			let axes = Axes::of(light);
			self.windows = MAPS.each_ref().map(|map| Some(Window::of(map, was, &axes)));
		}
		self.note(before, was, at - 2.0 * FRAME);
	}

	#[cfg(test)]
	fn drawn(&mut self, now: &Sky, before: &Sky, view: &View, was: &View, at: f32) -> Count {
		if !self.continuous(at) {
			self.resume(before, was, at);
		}
		self.draw(now, before, view, was, at)
	}

	fn draw(&mut self, now: &Sky, before: &Sky, view: &View, was: &View, at: f32) -> Count {
		self.at = Some(at);
		self.lit = Skylit { casts: now.light.is_some(), ..Skylit::default() };
		// The sun keeps its direction while GlobalShadows is off, but its maps need drawing on return.
		let redraw = self.turn(now.light, at) || before.light.is_none() || (now.global_shadows && !before.global_shadows);
		self.note(now, view, at);
		let mut drawn = Count::default();
		let Some(light) = now.light else {
			// Relighting redraws the windows, but only a turn starts another 300 frames.
			self.windows = [None; 4];
			self.vacant = false;
			return drawn;
		};
		let axes = Axes::of(light);
		let eye = axes.along(view.eye);
		let planes = view.planes.map(|plane| axes.along(plane));
		let sight = Sight::of(view, &axes);
		let laid = now.groups.0.iter().filter_map(|(key, group)| Some((group, axes.lay(group.bounds?), self.groups.get(key)?)));
		let groups: Vec<(&Group, Laid, &Kept)> = laid.filter(|(_, laid, _)| sight.shows(laid)).collect();
		// With no group in reach there is no shadow pass, even on a zoom or when the last group left.
		// An invisible part or a part that casts nothing still keeps its group in this test.
		if groups.is_empty() {
			self.vacant = true;
			return drawn;
		}
		// On return the copies are made again, but the windows and the groups' rest clocks survive.
		let returned = std::mem::take(&mut self.vacant) && view != was;
		// (what changed or left has its shadow taken out where it was)
		let changed = before.groups.0.iter().filter(|(key, group)| now.groups.0.get(*key).is_none_or(|now| now.state != group.state));
		let left: Vec<Laid> = changed.filter_map(|(_, group)| Some(axes.lay(group.bounds?))).filter(|laid| sight.shows(laid)).collect();
		for (step, (map, held)) in MAPS.iter().zip(&mut self.windows).enumerate() {
			let (ball, window) = (map.ball(view, &axes), Window::of(map, view, &axes));
			let whole = redraw || if map.near == 0.0 { view != was } else { held.is_none_or(|held| !held.serves(&window)) };
			if whole {
				*held = Some(window);
			}
			let inside: Vec<&(&Group, Laid, &Kept)> = groups.iter().filter(|(_, laid, _)| laid.meets(&ball)).collect();
			if !whole && !inside.iter().any(|(_, _, kept)| kept.due) && !left.iter().any(|laid| laid.meets(&ball)) {
				continue;
			}
			self.lit.maps += 1;
			self.lit.parts += inside.iter().map(|(group, ..)| group.all).sum::<u64>();
			let mut showing = Vec::new();
			let tiles = if map.near == 0.0 {
				1
			} else if whole && step + 1 == MAPS.len() {
				showing.extend(ball.showing(eye, &planes));
				// For a full far update, limit the blur and copy to tiles that reach the camera's
				// shadow range in both light-plane axes. Caster batches keep the view test below.
				let reach = FARTHEST + ball.radius / STEPS * 0.5;
				(showing.iter().filter(|&&middle| (middle - eye.xy()).abs().max_element() < reach).count() as u64).max(1)
			} else if whole {
				ball.tiles(eye, &planes, None)
			} else {
				let due = inside.iter().filter(|(_, _, kept)| kept.due).map(|(_, laid, _)| laid);
				let changed: Vec<&Laid> = due.chain(left.iter().filter(|laid| laid.meets(&ball))).collect();
				ball.tiles(eye, &planes, Some(&changed))
			};
			let ground = if map.near == 0.0 { WHOLE } else { tiles };
			let side = if step + 1 == MAPS.len() { LAST_SIDE } else { map.window };
			// (only the first map was seen to go past its ball along the light: a caster at 1.024 R in it, none at 1.001 to 1.019 in the others)
			let end = map.window;
			let (mut others, mut recent) = (Layer::default(), Layer::default());
			for (group, laid, kept) in &inside {
				// The batch still takes its draw. Only the triangles placed in it depend on which tiles may show.
				let charge = ball.charges(laid, &showing);
				let visitors = self.visitors.get(&kept.cell);
				let detail = if group.character { 0 } else { step.min(super::STEPS - 1) };
				for (i, caster) in group.casters.iter().enumerate().filter(|(_, caster)| map.takes(&ball, &axes, group, caster, (side, end))) {
					let layer = if kept.recent || visitors.is_some_and(|v| v.recent.contains(&i)) { &mut recent } else { &mut others };
					layer.batches.insert(caster.batch);
					if charge {
						layer.triangles += u64::from(caster.triangles.sun[detail]);
					}
				}
			}
			if inside.iter().filter(|(_, _, kept)| !kept.recent).count() >= LAYERED * (step + 1) {
				// (a draw copies the others, two blur the map)
				// (the nearest map is copied by one triangle, as a lamp's is)
				let copy = if map.near == 0.0 { 1 } else { QUAD * tiles };
				drawn.add(recent.batches.len() as u64 + 3, recent.triangles + 2 * QUAD * tiles + copy);
				self.lit.blurred += 2 * ground;
				self.lit.copied += ground;
				// With every tile already due, try keeping the copy through a wider view on the same grid.
				// Keep the regular redraw rules for relights, turns, zooms and layer changes.
				let covered = !redraw && map.near > 0.0 && view.tall == was.tall && view.wide == was.wide
					&& (inside.iter().any(|(_, laid, kept)| kept.due && ball.covered_by(laid))
						|| left.iter().any(|laid| laid.meets(&ball) && ball.covered_by(laid)));
				let refresh = if covered {
					let last = map.ball(was, &axes);
					last.radius != ball.radius || last.middle != ball.middle
				} else {
					whole
				};
				if returned || refresh || inside.iter().any(|(_, _, kept)| kept.turned) {
					self.lit.remade += ground;
					drawn.add(others.batches.len() as u64, others.triangles);
				}
			} else if inside.is_empty() {
				// A clear uses one quad over the map, independent of how many tiles its window covers.
				drawn.add(1, QUAD);
				self.lit.blurred += ground;
			} else {
				drawn.add(others.batches.union(&recent.batches).count() as u64 + 2, others.triangles + recent.triangles + 2 * QUAD * tiles);
				self.lit.blurred += 2 * ground;
			}
		}
		drawn
	}

	/// Whether this is a new direction as of `at`. What lit the first frame is taken to have stood long.
	fn turn(&mut self, light: Option<Vec3>, at: f32) -> bool {
		let turned = light.is_some_and(|light| self.light.is_none_or(|held| held.distance(light) > TURN));
		if turned {
			(self.light, self.turned) = (light, self.at.map(|_| at));
		}
		turned
	}

	/// Takes note of what changed since the last frame and of what the maps of `view` take in for the first time, as of `at`. What stands in the
	/// first one is taken to have stood there long.
	fn note(&mut self, sky: &Sky, view: &View, at: f32) {
		let first = if self.at.is_none() { f32::NEG_INFINITY } else { at };
		let fresh = self.turned.is_some_and(|turned| !rested(at, turned));
		self.groups.retain(|key, _| sky.groups.0.contains_key(key));
		let axes = sky.light.map(Axes::of);
		let taken = axes.as_ref().map(|axes| (axes, Sight::of(view, axes), MAPS.each_ref().map(|map| map.ball(view, axes))));
		for (&key, group) in &sky.groups.0 {
			let raw = (group.state, group.parts);
			let (state, parts) = match self.visitors.get(&key) {
				Some(v) if v.count < group.all => (group.state.wrapping_sub(v.state), group.parts.wrapping_sub(v.parts)),
				_ => raw,
			};
			let kept = self.groups.entry(key).or_insert(Kept { state, parts, raw, raw_came: first, cell: key, changed: first, came: first, met: None, due: false, recent: false, casting: false, turned: false });
			if kept.state != state {
				(kept.state, kept.changed) = (state, at);
			}
			if kept.parts != parts {
				(kept.parts, kept.came) = (parts, at);
			}
			if kept.raw.1 != raw.1 {
				kept.raw_came = at;
			}
			if kept.met.is_none()
				&& let (Some((axes, sight, balls)), Some(bounds)) = (&taken, group.bounds)
			{
				let laid = axes.lay(bounds);
				if sight.shows(&laid) && balls.iter().any(|ball| laid.meets(ball)) {
					kept.met = Some(first);
				}
			}
			kept.due = kept.raw.0 != raw.0 || at - kept.raw_came < 1.5 * FRAME;
			kept.raw = raw;
			let changed = kept.changed.max(kept.came + FRAME);
			let recent = fresh || !rested(at, kept.met.unwrap_or(at).max(changed));
			// A noncasting cell still dirties tiles. Keep the old look for a frame so losing the last caster clears its shadow.
			let casting = !group.looks.is_empty() || !group.casters.is_empty();
			kept.turned = recent != kept.recent && (kept.casting || casting);
			kept.casting = casting;
			kept.recent = recent;
		}
	}
}

/// Where the light may cast a shadow into the view from, all in the light's axes.
struct Sight {
	eye: Vec3,
	/// The normals of the view's four sides and its near plane, into it.
	sides: [Vec3; 5],
	/// Whether the view, taken without an end, goes down and up from the eye along each of the axes across the light.
	down: BVec2,
	up: BVec2,
}

impl Sight {
	fn of(view: &View, axes: &Axes) -> Self {
		let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
		let corners = corners.map(|(x, y)| axes.along(view.look + view.right * (x * view.wide) + view.up * (y * view.tall)).xy());
		let (low, high) = corners.iter().fold((Vec2::ZERO, Vec2::ZERO), |(low, high), &corner| (low.min(corner), high.max(corner)));
		Sight { eye: axes.along(view.eye), sides: view.planes.map(|plane| axes.along(plane)), down: low.cmplt(Vec2::splat(-1e-4)), up: high.cmpgt(Vec2::splat(1e-4)) }
	}

	/// Whether a box, on its way along the light, meets the upright frame round the view.
	fn frames(&self, laid: &Laid) -> bool {
		let (place, half) = ((laid.middle - self.eye).xy(), laid.half.xy());
		(((place + half).cmpge(Vec2::ZERO) | self.down) & ((place - half).cmple(Vec2::ZERO) | self.up)).all()
	}

	/// Whether its shadow may show: it falls [`FALL`] studs and isn't wholly outside one of the view's sides.
	fn shows(&self, laid: &Laid) -> bool {
		let place = laid.middle - self.eye;
		let (from, to) = (place - laid.half, place + laid.half + Vec3::Z * FALL);
		laid.beside(self.eye) <= FARTHEST && self.frames(laid) && self.sides.iter().all(|&side| Vec3::select(side.cmpgt(Vec3::ZERO), to, from).dot(side) >= 0.0)
	}
}

#[cfg(test)]
mod tests {
	use super::super::groups::Part;
	use super::*;
	use rbx_dom_weak::types::Ref;

	/// Where the probes stood, by the cells' borders.
	const SPOT: Vec3 = Vec3::new(0.0, 32.0, 0.0);
	const BALL: u64 = 432;

	/// A pan at 28.869 degrees, in radii about the last map. Of 943,548 triangles priced for the frame the client saw 882,485.
	#[test]
	fn six_groups_over_the_hidden_corner_of_the_last_map() {
		let ball = Ball { middle: Vec3::ZERO, radius: 1.0, reach: 1.004 };
		let eye = Vec3::new(-0.714513, 0.211532, -0.995949);
		let planes = [
			Vec3::new(0.588449, -0.074195, 0.805118),
			Vec3::new(0.096983, 0.846228, 0.523921),
			Vec3::new(0.392727, -0.907976, 0.146099),
			Vec3::new(0.913691, 0.226693, -0.337313),
			Vec3::new(-0.620320, -0.263682, 0.738698),
		];
		let showing: Vec<_> = ball.showing(eye, &planes).collect();
		assert_eq!(showing.len(), 55);
		assert_eq!(ball.tiles(eye, &planes, None), 55);
		let groups = [
			(-0.64437, 0.98101, 0.24732, 0.14216, 24_018_u64),
			(-0.71518, 0.94633, 0.23422, 0.12212, 19_098),
			(-0.93202, 0.94949, 0.35853, 0.13962, 11_194),
			(-0.83376, 1.35378, 0.41373, 0.54696, 4_784),
			(-0.58631, 0.90084, 0.11921, 0.12583, 3_324),
			(-0.81694, 1.07119, 0.52986, 0.25525, 12),
		];
		let mut triangles = 943_548_u64;
		for (x, y, w, h, count) in groups {
			let group = Laid { middle: Vec3::new(x, y, -1.0), half: Vec3::new(w, h, 0.0) };
			assert!(group.meets(&ball));
			assert!(ball.charges(&group, &[]));
			if !ball.charges(&group, &showing) {
				triangles -= count;
			}
		}
		assert_eq!(triangles, 881_118);
		assert!(20 * triangles.abs_diff(882_485) <= 882_485);
	}

	#[test]
	fn a_group_has_to_cross_into_a_tile_but_the_outer_rim_is_kept() {
		let ball = Ball { middle: Vec3::ZERO, radius: 4.0, reach: 4.016 };
		let showing = [Vec2::splat(0.5)];
		let charge = |x| ball.charges(&Laid { middle: Vec3::new(x, 0.5, -50.0), half: Vec3::splat(0.25) }, &showing);
		assert!(!charge(-0.25));
		assert!(charge(-0.24));
		assert!(!charge(1.25));
		assert!(charge(4.26));
	}

	/// A view with a Field of View of `fov`, turned by `yaw`, then `pitch`.
	fn view(eye: Vec3, yaw: f32, pitch: f32, fov: f32) -> View {
		let turn = glam::Quat::from_rotation_y(yaw.to_radians()) * glam::Quat::from_rotation_x(pitch.to_radians());
		let [right, up, look] = [Vec3::X, Vec3::Y, Vec3::NEG_Z].map(|axis| turn * axis);
		let tall = (fov.to_radians() * 0.5).tan();
		let wide = tall * 16.0 / 9.0;
		View { eye, look, planes: [look * wide - right, look * wide + right, look * tall - up, look * tall + up, look].map(Vec3::normalize), right, up, tall, wide }
	}

	#[test]
	fn the_length_of_the_camera_axis_does_not_move_a_map_across_a_tile() {
		let axes = Axes::of(Vec3::NEG_Y);
		let map = MAPS.last().unwrap();
		let mut camera = view(SPOT, 0.0, 0.0, 70.0);
		camera.eye.z = map.far + 0.500001 * map.radius(&camera) / STEPS;
		let mut recorded = camera;
		recorded.look *= 1.00001;
		assert_eq!(map.ball(&recorded, &axes).middle, map.ball(&camera, &axes).middle);
		assert_eq!(Window::of(map, &recorded, &axes).step, Window::of(map, &camera, &axes).step);
	}

	#[test]
	fn passing_through_a_cell_leaves_the_arrival_out_of_its_neighbours_clock() {
		use super::super::Moment;
		use crate::scene::build::{ModelBuilder, PartSpec, cframe};
		use glam::Affine3A;

		let level = view(SPOT, 0.0, 0.0, 70.0);
		let mut model = ModelBuilder::new("World");
		let place = |x| Affine3A::from_translation(SPOT + Vec3::new(x, 0.0, -20.0));
		let witness = model.part(&PartSpec { cframe: place(8.0), ..Default::default() });
		let mover = model.part(&PartSpec { cframe: place(-400.0), transparency: 1.0, ..Default::default() });
		let mut world = model.into_document();
		let mut pose = |x| {
			world.dom.get_by_ref_mut(mover).unwrap().properties.insert("CFrame".into(), cframe(place(x)).into());
			let mut moment = Moment::of(&world, &crate::scene::extract::extract(&world), None, None, 1.0);
			moment.sky.light = Some(Vec3::NEG_Y);
			moment
		};
		let start = pose(-400.0);
		let end = pose(12.0);
		let cell = end.bodies[&witness].member.as_ref().unwrap().cell;
		assert_eq!(cell, end.bodies[&mover].member.as_ref().unwrap().cell);
		for (x, frame, recent) in [(-150.0, 2, false), (-405.0, 2, true), (-150.0, 3, true)] {
			let middle = pose(x);
			let mut held = Held::default();
			held.advance(&start, &start, &level, &level, &[], 0.0);
			held.advance(&middle, &start, &level, &level, &[mover], FRAME);
			held.advance(&end, &middle, &level, &level, &[mover], frame as f32 * FRAME);
			assert!(held.groups[&cell].due);
			assert_eq!(held.groups[&cell].recent, recent, "middle {x} at {frame}");
			held.advance(&end, &end, &level, &level, &[], (frame + 1) as f32 * FRAME);
			assert_eq!(held.groups[&cell].recent, recent);
		}
	}

	/// A cube `size` studs wide, a ball where it has a ball's triangles; `state` tells a change of it.
	fn cube(sky: &mut Sky, referent: Ref, place: Vec3, size: f32, triangles: u64, state: u64) {
		let bounds = (place - size * 0.5, place + size * 0.5);
		let caster = Caster { bounds, diagonal: size * 3f32.sqrt(), longest: size, batch: triangles, lamp_batch: triangles, triangles: super::super::MapTriangles::fixed(triangles as u32) };
		sky.groups.take(Part { referent, rig: None, cell: crate::lod::group_cell(place).unwrap(), bounds, state, shown: true, look: Some(triangles), casters: vec![caster] });
	}

	/// A part that nobody sees and that casts nothing.
	fn bare(sky: &mut Sky, referent: Ref, place: Vec3) {
		let bounds = (place - 1.0, place + 1.0);
		sky.groups.take(Part { referent, rig: None, cell: crate::lod::group_cell(place).unwrap(), bounds, state: 0, shown: false, look: None, casters: Vec::new() });
	}

	fn lit(light: Vec3) -> Sky {
		Sky { light: Some(light), ..Sky::default() }
	}

	#[test]
	fn enabling_global_shadows_draws_a_stationary_world_once() {
		// Studio 0.751, 55 blocks and a fixed camera. The first sun update was 11 draws and 2,504 triangles.
		let eye = Vec3::new(64.0, 40032.0, 312.0);
		let camera = view(eye, 0.0, 0.0, 70.0);
		let mut off = lit(-crate::render::environment::sun_direction(14.5, 0.0));
		let mut on = lit(off.light.unwrap());
		on.global_shadows = true;
		for i in 0..10 {
			let (x, y) = if i == 0 { (52, 0) } else { (((i - 1) % 3 - 1) * 26, ((i - 1) / 3 - 1) * 26) };
			let at = eye + Vec3::new(x as f32, y as f32, -84.0);
			for axis in [Vec3::NEG_Z, Vec3::Z, Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
				let id = Ref::new();
				for sky in [&mut off, &mut on] {
					cube(sky, id, at + axis * 5.0, 1.5, 12, 0);
				}
				if i == 0 {
					break;
				}
			}
		}
		let mut held = Held::default();
		let first = held.drawn(&on, &off, &camera, &camera, 1.0);
		assert_eq!(first.draws, 11);
		assert!(first.triangles.abs_diff(2504) * 20 <= 2504, "{first:?}");
		assert_eq!(held.drawn(&on, &on, &camera, &camera, 1.0 + FRAME), Count::default());
		assert_eq!(Held::default().drawn(&on, &on, &camera, &camera, 1.0), Count::default());
	}

	/// One mesh so far ahead that trembles under a sun straight above (`shadow_lod`): of five levels three high-quality ones, then two; and
	/// the first in a narrow view.
	#[test]
	fn a_farther_map_draws_a_mesh_coarser() {
		let by_owner = |triangles: [u32; super::super::STEPS], size: Vec3, fov: f32, ahead: &[f32], rig: Option<Ref>| -> Vec<(u64, u64)> {
			let (spot, referent) = (Vec3::new(64.0, 47032.0, 64.0), Ref::new());
			let view = view(spot, 0.0, 0.0, fov);
			let sky = |ahead: f32, state: u64| {
				let place = spot - Vec3::Z * ahead;
				let bounds = (place - size * 0.5, place + size * 0.5);
				let mut sky = lit(Vec3::NEG_Y);
				let casters = vec![Caster { bounds, diagonal: size.length(), longest: size.max_element(), batch: 0, lamp_batch: 0, triangles: super::super::MapTriangles::same(triangles) }];
				sky.groups.take(Part { referent, rig, cell: crate::lod::group_cell(place).unwrap(), bounds, state, shown: true, look: Some(0), casters });
				sky
			};
			ahead.iter().map(|&ahead| Held::default().drawn(&sky(ahead, 1), &sky(ahead, 0), &view, &view, 1.0)).map(|count| (count.draws, count.triangles)).collect()
		};
		let (torso, hair) = (Vec3::new(3.657, 3.976, 2.7), Vec3::new(1.446, 1.93, 1.963));
		let drawn = |triangles, size, fov, ahead: &[f32]| by_owner(triangles, size, fov, ahead, None);
		let distances = [24.0, 60.0, 130.0, 510.0];
		let body = [3560, 1780, 898, 898];
		assert_eq!(by_owner(body, torso, 70.0, &distances, Some(Ref::new())), drawn([3560; 4], torso, 70.0, &distances));
		assert_eq!(drawn(body, torso, 70.0, &distances), [(12, 7156), (9, 3592), (6, 1804), (3, 902)]);
		assert_eq!(drawn([2072, 1035, 1035, 1035], hair, 70.0, &distances), [(12, 5197), (9, 3121), (6, 2078), (3, 1039)]);
		assert_eq!(drawn(body, torso, 20.0, &[12.0, 24.0, 60.0, 300.0]), [(3, 3564), (6, 5360), (6, 2690), (3, 902)]);
		assert_eq!(drawn([1046, 522, 260, 104], torso, 70.0, &distances), [(12, 1952), (9, 902), (6, 372), (3, 108)]);
	}

	/// Frames of a field of balls, `counts` to a cell from -`across` to `across` and from -`far` cells ahead, with a block in one of them.
	struct Field {
		balls: Vec<(Ref, Vec3)>,
		/// Blocks far below, as the probe left those it had no use for.
		idle: Vec<Ref>,
		size: f32,
		block: Ref,
		light: Vec3,
		held: Held,
		was: (Sky, View),
		frame: u64,
	}

	impl Field {
		fn new(size: f32, across: i32, far: i32, counts: &[i32]) -> Self {
			let depth = counts.len() as i32 / (2 * across);
			let mut balls = Vec::new();
			for (index, &count) in counts.iter().enumerate() {
				let cell = Vec3::new((index as i32 / depth - across) as f32, 0.0, (index as i32 % depth - far) as f32);
				for ball in 1..=count {
					let place = Vec3::new(64.0 + (ball % 5 - 2) as f32 * 3.0, 6.0, 64.0 + (ball / 5 - 2) as f32 * 3.0);
					balls.push((Ref::new(), SPOT + cell * 128.0 + place));
				}
			}
			Field { balls, idle: Vec::new(), size, block: Ref::new(), light: Vec3::NEG_Y, held: Held::default(), was: (lit(Vec3::NEG_Y), view(SPOT, 0.0, 0.0, 70.0)), frame: 0 }
		}

		/// The next frame's draws and triangles, the block in the cell at `x` and `z`; `state` tells a change of it.
		fn next(&mut self, (x, z): (f32, f32), state: u64, view: View) -> (u64, u64) {
			let mut now = lit(self.light);
			for &(referent, place) in &self.balls {
				cube(&mut now, referent, place, self.size, BALL, 0);
			}
			for &referent in &self.idle {
				cube(&mut now, referent, SPOT - Vec3::Y * 3000.0, self.size, 12, 0);
			}
			cube(&mut now, self.block, SPOT + Vec3::new(x * 128.0 + 64.0, 12.0, z * 128.0 + 64.0), self.size, 12, state);
			self.frame += 1;
			let drawn = self.held.drawn(&now, &self.was.0, &view, &self.was.1, 1.0 + self.frame as f32 / 60.0);
			self.was = (now, view);
			(drawn.draws, drawn.triangles)
		}

		/// What the block has drawn as it moves for so many frames, alike neighbours once.
		fn shaken(&mut self, cell: (f32, f32), frames: u64) -> Vec<(u64, u64)> {
			let mut drawn: Vec<_> = (0..frames).map(|_| self.next(cell, self.frame + 1, self.was.1)).collect();
			drawn.dedup();
			drawn
		}
	}

	const NEAR: [i32; 20] = [24, 21, 1, 11, 4, 8, 2, 3, 18, 8, 20, 5, 12, 13, 5, 8, 23, 2, 5, 5];
	const FAR: [i32; 90] = [
		20, 22, 14, 11, 4, 20, 12, 13, 10, 11, 8, 19, 8, 23, 15, 23, 24, 15, 10, 2, 11, 24, 23, 6, 22, 4, 15, 18, 19, 23, 19, 4, 2, 8, 9, 19, 14, 9, 23, 10, 13, 17, 9, 21, 20, 11, 17, 10, 22, 9, 20, 7, 7,
		22, 24, 4, 14, 21, 16, 7, 23, 9, 12, 11, 12, 8, 19, 5, 23, 1, 13, 11, 11, 19, 18, 23, 17, 23, 11, 24, 9, 19, 7, 10, 24, 3, 1, 3, 5, 19,
	];

	#[test]
	fn a_mover_has_all_of_a_map_drawn_and_once_enough_of_it_rests_its_own_cell_alone() {
		// (client 0.751 drew these counts, and as a map appears a frame or two of others. The last map holds 21 of the cells)
		let mut field = Field::new(2.0, 5, 7, &FAR);
		// (sun_layers, map 4: from first draw to first copy 302 frames)
		let drawn = field.shaken((0.0, -4.0), 302);
		assert_eq!(drawn[1..], [(4, 130_912)]);
		assert_eq!(field.shaken((0.0, -4.0), 18), [(6, 130_914), (5, 9_522)]);
		assert_eq!(field.shaken((1.0, -4.0), 4).last(), Some(&(5, 18_594)), "the cell it left stays recent");
		let (state, view) = (field.frame, field.was.1);
		assert_eq!(field.next((1.0, -4.0), state, view), (0, 0), "at rest");
	}

	fn balls_in(cell: usize) -> usize {
		if cell < 8 { 1 } else { 30 }
	}

	fn sixteen_cells() -> Field {
		let mut field = Field::new(2.0, 1, 0, &[]);
		let cells: Vec<Vec3> = (0..2).flat_map(|y| (-4..4).map(move |x| Vec3::new(x as f32 * 128.0 + 64.0, y as f32 * 64.0 + 20.0, -448.0))).collect();
		field.balls = cells.iter().enumerate().flat_map(|(cell, &place)| (1..=balls_in(cell)).map(move |ball| (Ref::new(), SPOT + place + Vec3::new((ball % 6) as f32 * 3.0 - 7.5, 0.0, (ball / 6) as f32 * 3.0 - 7.5)))).collect();
		field
	}

	#[test]
	fn a_copy_of_the_last_map_takes_twelve_cells_at_rest_in_it() {
		// (client 0.751: fourteen cells in the last map, two beside it and five blocks 3,000 studs below. As the block that moves has been in one or two
		// of the cells the last map is a copy, once it has been in three not. Its balls are too small to draw in that map, and the third map's 7 cells are
		// too few)
		let mut field = Field::new(0.8, 2, 4, &NEAR);
		field.idle = (0..5).map(|_| Ref::new()).collect();
		assert_eq!(field.shaken((0.0, -2.0), 320)[1..], [(6, 23_780), (7, 23_782)]);
		for (cell, drawn) in [((1.0, -2.0), (7, 23_782)), ((1.0, -3.0), (2, 4)), ((0.0, -2.0), (6, 23_780))] {
			assert_eq!(field.shaken(cell, 20).last(), Some(&drawn), "{cell:?}");
		}
		// (sixteen cells 448 studs ahead, the four outer ones beside the map, and a block that trembles behind them, the cells taken away one by one: few
		// balls or many, they count alike)
		let mut field = sixteen_cells();
		let (level, block) = (view(SPOT, 0.0, 0.0, 70.0), (0.0, -634.0 / 128.0));
		for _ in 0..330 {
			field.next(block, field.frame + 1, level);
		}
		for (cells, drawn) in [(16, (4, 18)), (15, (4, 18)), (14, (4, 67_408)), (13, (4, 54_448))] {
			field.balls.truncate((0..cells).map(balls_in).sum());
			assert_eq!(field.shaken(block, 5).last(), Some(&drawn), "{cells} cells");
		}
	}

	#[test]
	fn a_new_noncasting_cell_dirties_its_tiles_and_a_relight_redraws_once() {
		// The same field and moving block, with a large invisible part crossing a cell edge.
		let field = sixteen_cells();
		let (east, west, moving) = (Ref::new(), Ref::new(), Ref::new());
		let (level, noon) = (view(SPOT, 0.0, 0.0, 70.0), Some(Vec3::NEG_Y));
		let sky = |frame: u64, x: f32, seeded: bool, light: Option<Vec3>| {
			let mut sky = Sky { light, ..Sky::default() };
			for &(referent, place) in &field.balls {
				cube(&mut sky, referent, place, 2.0, BALL, 0);
			}
			cube(&mut sky, field.block, SPOT + Vec3::new(64.0, 20.0, -570.0), 2.0, 12, frame);
			for (referent, at) in [(east, 1.0), (moving, x), (west, -1.0)] {
				if referent == west && !seeded {
					continue;
				}
				let middle = SPOT + Vec3::new(at, 20.0, -340.0);
				let half = Vec3::new(140.0, 45.5, 140.0);
				let bounds = (middle - half, middle + half);
				let cell = crate::lod::group_cell(middle).unwrap();
				sky.groups.take(Part { referent, rig: None, cell, bounds, state: u64::from(at.to_bits()), shown: false, look: None, casters: Vec::new() });
			}
			sky
		};
		let (mut held, mut before, mut frame) = (Held::default(), sky(0, 0.1, false, noon), 0_u64);
		let mut next = |x, seeded, light| {
			frame += 1;
			let now = sky(frame, x, seeded, light);
			let count = held.drawn(&now, &before, &level, &level, frame as f32 * FRAME);
			before = now;
			(count.draws, count.triangles)
		};
		next(0.1, false, noon);
		assert_eq!(next(0.1, false, noon), (4, 18));
		for seeded in [false, true] {
			if seeded {
				assert_eq!(next(0.1, true, noon), (6, 120), "seed the empty cell");
				next(0.1, true, noon);
			}
			for x in [-0.1, 0.1] {
				assert_eq!(next(x, seeded, noon), (6, 120));
				assert_eq!(next(x, seeded, noon), (6, 120), "a part came or left");
				assert_eq!(next(x, seeded, noon), (4, 18));
			}
		}
		for light in [noon, Some(glam::Quat::from_rotation_x(0.3_f32.to_radians()) * Vec3::NEG_Y)] {
			assert_eq!(next(0.1, true, None), (0, 0));
			assert_eq!(next(0.1, true, None), (0, 0));
			assert!(next(0.1, true, light).1 > 80_368, "all windows on return");
			assert_eq!(next(0.1, true, light), if light == noon { (4, 18) } else { (4, 80_368) });
		}
	}

	#[test]
	fn the_last_caster_leaving_and_a_hidden_casting_look_still_turn_the_layer() {
		let (level, part) = (view(SPOT, 0.0, 0.0, 70.0), Ref::new());
		let world = |state| {
			let mut sky = lit(Vec3::NEG_Y);
			cube(&mut sky, part, SPOT - Vec3::Z * 10.0, 2.0, 12, state);
			sky
		};
		let (mut now, mut held) = (world(1), Held::default());
		let group = now.groups.0.values_mut().next().unwrap();
		group.casters.clear();
		group.looks.clear();
		held.drawn(&now, &world(0), &level, &level, 1.0);
		assert!(held.groups.values().next().unwrap().turned);

		let mut held = Held::default();
		now.groups.0.values_mut().next().unwrap().looks.insert(12);
		held.drawn(&now, &lit(Vec3::NEG_Y), &level, &level, 1.0);
		assert!(held.groups.values().next().unwrap().turned);
	}

	/// A tower of cells over the eye taken down from its top, a block that trembles in the eye's own cell (copy_rule, client 0.751): each cell holds a
	/// ball for the last map, two more for the third, four more for the second and eight more for the first.
	#[test]
	fn a_map_takes_a_copy_by_the_cells_at_rest_in_it() {
		let eye = SPOT + Vec3::X * 4_160.0;
		let (level, ahead) = (view(eye, 0.0, 0.0, 70.0), eye - Vec3::Z * 28.0);
		let balls: Vec<f32> = [(1, 2.0), (2, 0.7), (4, 0.24), (8, 0.19)].into_iter().flat_map(|(count, size)| std::iter::repeat_n(size, count)).collect();
		let tower: Vec<Vec<Ref>> = (0..12).map(|_| balls.iter().map(|_| Ref::new()).collect()).collect();
		let (block, beside) = (Ref::new(), Ref::new());
		let drawn = |cells: usize, also: bool| {
			let world = |state: u64| {
				let mut sky = lit(Vec3::NEG_Y);
				for (cell, held) in tower[..cells].iter().enumerate() {
					for (n, (&referent, &size)) in held.iter().zip(&balls).enumerate() {
						let place = Vec3::new((n % 5) as f32 * 2.4 - 4.8, (cell + 2) as f32 * 64.0, (n / 5) as f32 * 2.4 - 2.4);
						cube(&mut sky, referent, ahead + place, size, BALL, 0);
					}
				}
				if also {
					bare(&mut sky, beside, ahead + Vec3::Y * 64.0);
				}
				cube(&mut sky, block, ahead + Vec3::Y * 4.0, 2.0, 12, state);
				sky
			};
			let (first, mut held) = (world(1), Held::default());
			held.drawn(&first, &world(0), &level, &level, 1.0);
			let count = held.drawn(&world(2), &first, &level, &level, 1.0 + FRAME);
			(count.draws, count.triangles)
		};
		let read = [(12, (16, 71)), (11, (16, 4_821)), (9, (16, 3_957)), (8, (16, 13_891)), (6, (16, 10_435)), (5, (16, 23_825)), (3, (16, 14_321)), (2, (16, 22_528)), (0, (12, 64))];
		for (cells, client) in read {
			assert_eq!(drawn(cells, false), client, "{cells} cells");
		}
		// (with ten blocks that nobody sees and that cast nothing in a cell of their own each map goes over to a copy a cell sooner)
		for (cells, client) in [(11, (16, 71)), (10, (16, 4_389)), (8, (16, 3_525)), (7, (16, 12_163)), (5, (16, 8_707)), (4, (16, 19_073)), (2, (16, 9_569)), (1, (16, 11_296))] {
			assert_eq!(drawn(cells, true), client, "{cells} cells and one that casts nothing");
		}
	}

	#[test]
	fn a_map_takes_in_what_may_cast_a_shadow_into_the_view() {
		// (client 0.751: cubes of 3 studs in a layer towards the light from the last map, those nearest its edges; of 754 the rule takes in, 750 were
		// drawn. Some 6 % of those outside were drawn too, wherever they stood: the probe puts them all elsewhere in every frame)
		type Places = &'static [[f32; 3]];
		// (how the view turns, the light, what was drawn and what wasn't)
		type Case = ((f32, f32, f32), [f32; 3], Places, Places);
		let eye = Vec3::new(64.0, 47_032.0, 64.0);
		let views: [Case; 5] = [
			((20.0, 30.0, 10.0), [-0.705_788, -0.705_788, 0.061_04], &[[-106.3, 444.3, -465.6], [162.9, 170.4, -520.1]], &[[177.6, 157.3, -502.7], [185.7, 156.6, -416.1]]),
			(
				(45.0, 120.0, 0.0),
				[0.760_677, -0.583_688, -0.284_04],
				&[[-875.3, 113.9, 646.2], [-1016.8, 49.1, 400.4], [-775.0, 196.2, 745.8]],
				&[[-606.9, 542.8, 483.6], [-808.3, 543.4, -56.9]],
			),
			((70.0, 300.0, -20.0), [-0.489_961, -0.848_638, -0.199_378], &[[482.2, 830.9, -328.3], [945.5, 450.2, 153.7]], &[[475.5, 835.4, -331.2], [461.5, 820.5, -233.1]]),
			(
				(20.0, 90.0, 30.0),
				[0.126_92, -0.964_055, 0.233_429],
				&[[-682.3, 721.4, -52.8], [-372.8, 700.8, -306.1], [-345.1, 706.2, -298.9]],
				&[[-320.7, 703.7, -322.7], [-215.8, 723.6, -297.5], [-573.5, 655.6, -383.9]],
			),
			((20.0, 210.0, -10.0), [-0.705_788, -0.705_788, 0.061_04], &[[365.0, 361.8, 238.1], [678.3, 59.6, 367.3]], &[[364.7, 373.4, 369.3], [360.3, 378.4, 375.6]]),
		];
		for ((fov, yaw, pitch), light, drawn, not) in views {
			let (view, axes) = (view(eye, yaw, pitch, fov), Axes::of(light.into()));
			let (sight, ball) = (Sight::of(&view, &axes), MAPS[3].ball(&view, &axes));
			let taken = |place: &[f32; 3]| {
				let place = eye + Vec3::from(*place);
				let laid = axes.lay((place - 1.5, place + 1.5));
				sight.shows(&laid) && laid.meets(&ball)
			};
			assert_eq!((drawn.iter().map(taken).collect::<Vec<_>>(), not.iter().map(taken).collect::<Vec<_>>()), (vec![true; drawn.len()], vec![false; not.len()]), "yaw {yaw}, pitch {pitch}, {fov} degrees");
		}
	}

	#[test]
	fn what_a_map_takes_in_for_the_first_time_rests_as_late_as_what_changed() {
		// (client 0.751: a fight that had stood out of the view for 420 frames had copies in its maps 302 frames after a cut to it)
		let mut field = Field::new(2.0, 5, 7, &FAR);
		let away = view(SPOT, 180.0, 0.0, 70.0);
		for _ in 0..420 {
			field.next((0.0, -4.0), 1, away);
		}
		let ahead = view(SPOT, 0.0, 0.0, 70.0);
		field.next((0.0, -4.0), 1, ahead);
		assert_eq!(field.shaken((0.0, -4.0), 300), [(4, 130_912)]);
		assert_eq!(field.shaken((0.0, -4.0), 20), [(6, 130_914), (5, 9_522)]);
		// another cut to what the maps know has all of it drawn once
		field.next((0.0, -4.0), field.frame, away);
		field.next((0.0, -4.0), field.frame, ahead);
		assert_eq!(field.shaken((0.0, -4.0), 4), [(5, 9_522)]);
	}

	#[test]
	fn an_empty_view_keeps_the_rest_clock_but_the_copy_is_made_again_on_return() {
		// Client 0.751, twenty cells of four balls each, with a moving block in its own cell.
		let home = view(SPOT, 0.0, 0.0, 70.0);
		let away = view(SPOT + Vec3::X * 4000.0, 0.0, 0.0, 70.0);
		let block = (0.0, -634.0 / 128.0);
		for (before, absence) in [(325, 320), (325, 600), (325, 640), (325, 760), (35, 760)] {
			let mut field = Field::new(6.0, 1, 0, &[]);
			for x in -5..5 {
				for y in 0..2 {
					for n in 0..4 {
						field.balls.push((Ref::new(), SPOT + Vec3::new((128 * x + 52 + 8 * n) as f32, (64 * y + 20) as f32, -448.0)));
					}
				}
			}
			field.shaken(block, before);
			for _ in 0..absence {
				assert_eq!(field.next(block, field.frame + 1, away), (0, 0));
			}
			assert_eq!(field.next(block, field.frame + 1, home), (6, 20_756));
			assert_eq!(field.shaken(block, 305), [(4, 18)]);
		}
	}

	#[test]
	fn a_light_that_turned_leaves_nothing_at_rest() {
		// (client 0.751, a battle whose sun turns by 78 degrees: all of every map for 300 frames, copies from the 301st on. In a cutscene that
		// turns it at every cut, three seconds apart at most, never a copy)
		let mut field = Field::new(2.0, 5, 7, &FAR);
		assert_eq!(field.shaken((0.0, -4.0), 320).last(), Some(&(5, 9_522)));
		field.light = glam::Quat::from_rotation_x(0.3_f32.to_radians()) * Vec3::NEG_Y;
		field.shaken((0.0, -4.0), 1);
		field.light = Vec3::NEG_Y;
		// The frame of the turn and 300 more, then a draw to make the copy and one over it.
		assert!(field.shaken((0.0, -4.0), 301).iter().all(|&(_, triangles)| triangles >= 130_912), "the others have long stood still");
		assert_eq!(field.shaken((0.0, -4.0), 2), [(6, 130_914), (5, 9_522)]);
	}

	#[test]
	fn a_change_across_every_tile_keeps_a_copy_until_the_grid_steps() {
		// Five resting casters in four batches. Change the mover once before panning.
		let parts = [4_854, 2_584, 2_584, 536, 464].map(|n| (Ref::new(), n));
		let mover = Ref::new();
		let rest: Vec<Ref> = (0..LAYERED * MAPS.len()).map(|_| Ref::new()).collect();
		let price = |eye: Vec3, fov: f32, size: f32, add: bool| {
			let world = |state: u64| {
				let mut sky = lit(Vec3::NEG_Y);
				for (id, triangles) in parts {
					cube(&mut sky, id, SPOT + Vec3::new(1.0, 6.0, -12.0), 4.0, triangles, 0);
				}
				// (enough cells at rest over it for a copy of every map)
				for (cell, &referent) in rest.iter().enumerate() {
					bare(&mut sky, referent, SPOT + Vec3::new(1.0, 64.0 * (cell + 2) as f32, -12.0));
				}
				cube(&mut sky, mover, SPOT + Vec3::new(-1.0, 6.0, -12.0), size, 12, state);
				sky
			};
			let mut held = Held::default();
			let (was, now) = (view(SPOT, 0.0, 0.0, 70.0), view(eye, 0.0, 0.0, fov));
			let first = world(1);
			held.drawn(&first, &world(0), &was, &was, 1.0);
			let mut next = world(2);
			if add {
				cube(&mut next, Ref::new(), SPOT + Vec3::new(-3.0, 6.0, -12.0), 4.0, BALL, 0);
			}
			let n = held.drawn(&next, &first, &now, &was, 1.0 + FRAME);
			(n.draws, n.triangles)
		};
		let pan = SPOT + Vec3::X * 0.5;
		let rise = SPOT + Vec3::Y * 9.0;
		// A pan keeps the copy of the resting casters (11,022 triangles in four draws) in a map whose every tile is due; nine studs up steps its grid,
		// and a mover over a few tiles, a zoom (which has two more maps drawn again) or a new caster has them drawn as ever.
		let [kept, stepped] = [pan, rise].map(|eye| price(eye, 70.0, 256.0, false));
		let (few, zoomed, new) = (price(pan, 70.0, 2.0, false), price(pan, 69.9, 256.0, false), price(pan, 70.0, 256.0, true));
		assert_eq!([kept, stepped, few, zoomed, new], [(20, 11_489), (24, 22_517), (24, 22_415), (32, 44_849), (36, 46_283)]);
	}

	#[test]
	fn covering_the_grid_requires_the_outer_rows_to_overlap() {
		let ball = Ball { middle: Vec3::ZERO, radius: STEPS, reach: STEPS };
		for (half, covered) in [(3.0, false), (3.25, true)] {
			let laid = Laid { middle: Vec3::X, half: Vec3::new(half + 1.0, half, 1.0) };
			assert_eq!(ball.covered_by(&laid), covered);
			assert_eq!(ball.tiles(Vec3::ZERO, &[], Some(&[&laid])) == 64, covered);
		}
	}

	#[test]
	fn the_last_maps_side_can_be_tighter_than_its_end() {
		let map = MAPS.last().unwrap();
		let ball = Ball { middle: Vec3::ZERO, radius: 1000.0, reach: 1000.0 * map.reach };
		let axes = Axes([Vec3::X, Vec3::Y, Vec3::Z]);
		let takes = |near: Vec3, side| {
			let caster = Caster { bounds: (near, near + Vec3::splat(2.0)), diagonal: 2.0 * 3f32.sqrt(), longest: 2.0, batch: 0, lamp_batch: 0, triangles: super::super::MapTriangles::fixed(397) };
			map.takes(&ball, &axes, &Group::default(), &caster, (side, map.window))
		};
		// Distances of the inside faces across the light in radii.
		let cost = |faces: &[f32], side| faces.iter().filter(|&&x| takes(Vec3::X * (1000.0 * x), side)).count() * 397;
		let four = [1.001636, 1.009626, 1.013515, 1.018574];
		let three = [1.003236, 1.008027, 1.012226];
		assert_eq!(cost(&four, map.window), 4 * 397);
		assert_eq!(cost(&four, LAST_SIDE), 397);
		assert_eq!(cost(&three, LAST_SIDE), 2 * 397);
		// Compare the two cell totals with client 0.751, keeping the other copies in each cell.
		assert_eq!(9_131 - cost(&four, map.window) + cost(&four, LAST_SIDE), 7_940);
		assert_eq!(9_378 - cost(&three, map.window) + cost(&three, LAST_SIDE), 8_981);
		assert!(takes(Vec3::Z * 1015.0, LAST_SIDE));
	}

	#[test]
	fn a_caster_past_the_last_maps_side_leaves_with_its_own_detail() {
		let level = view(SPOT, 0.0, 0.0, 10.0);
		let axes = Axes::of(Vec3::NEG_Y);
		let ball = MAPS.last().unwrap().ball(&level, &axes);
		// In this view the first axis is world Z. One part keeps the group inside the ball.
		let (anchor, part) = (Ref::new(), Ref::new());
		let sky = |state, character, side| {
			let mut sky = lit(Vec3::NEG_Y);
			let z = |side: f32| SPOT + Vec3::Z * (ball.middle.x + side * ball.radius + 1.0);
			cube(&mut sky, anchor, z(1.0), 2.0, 12, 0);
			cube(&mut sky, part, z(side), 2.0, 397, state);
			assert_eq!(sky.groups.0.len(), 1);
			let group = sky.groups.0.values_mut().next().unwrap();
			group.character = character;
			group.casters[1].triangles = super::super::MapTriangles::same([397, 201, 101, 101]);
			sky
		};
		for (character, cost) in [(false, 101), (true, 397)] {
			let price = |side| Held::default().drawn(&sky(1, character, side), &sky(0, character, side), &level, &level, 1.0);
			let (within, past) = (price(1.008), price(1.012226));
			assert_eq!((past.draws + 1, past.triangles + cost), (within.draws, within.triangles));
		}
	}

	#[test]
	fn the_farther_maps_can_end_at_one_radius_along_the_light() {
		let light = Vec3::NEG_Y;
		let axes = Axes::of(light);
		let ball = Ball { middle: Vec3::ZERO, radius: 100.0, reach: 100.0 };
		let takes = |map: &Map, center: Vec3| {
			let mut sky = lit(light);
			cube(&mut sky, Ref::new(), center, 2.0, 12, 0);
			let group = sky.groups.0.values().next().unwrap();
			map.takes(&ball, &axes, group, &group.casters[0], (map.window, if map.near > 0.0 { 1.0 } else { map.window }))
		};
		for map in &MAPS[1..] {
			assert!(takes(map, light * 101.0));
			assert!(!takes(map, light * 102.0));
			assert!(takes(map, Vec3::Z * 102.0));
			assert!(takes(map, -light * 200.0));
		}
		// Client 0.751, the nearest points of casters along the light in the isolated cells, in radii.
		let at = |map: &Map, depth: f32| takes(map, light * (1.0 + depth * ball.radius));
		assert!(at(&MAPS[0], 1.02412));
		assert!(!at(&MAPS[1], 1.01867));
		for depth in [1.01626, 1.00852, 1.00156] {
			assert!(!at(&MAPS[2], depth));
		}
		assert!(!at(&MAPS[3], 1.00111));
	}

	#[test]
	fn a_camera_that_moves_draws_the_first_map_and_one_that_zooms_them_all() {
		let mut field = Field::new(0.8, 2, 4, &NEAR);
		field.shaken((0.0, -2.0), 2);
		for _ in 0..310 {
			field.next((0.0, -2.0), 2, field.was.1);
		}
		let at = |x: f32, fov: f32| view(SPOT + Vec3::X * x, 0.0, 0.0, fov);
		assert_eq!(field.next((0.0, -2.0), 2, at(0.05, 70.0)), (1, 2), "nothing is in it: a draw that blurs");
		assert_eq!(field.next((0.0, -2.0), 2, at(0.05, 70.0)), (0, 0));
		assert!(field.next((0.0, -2.0), 2, at(0.05, 70.01)).1 > 23_782);
	}

	/// How many of a row of 120 balls across the view are drawn, `along` studs from the camera and `step` apart.
	fn row(light: Vec3, view: &View, size: f32, along: f32, step: f32) -> u64 {
		let ahead = (view.look - light * view.look.dot(light)).normalize();
		let side = ahead.cross(-light);
		let mut now = lit(light);
		for index in 0..120 {
			cube(&mut now, Ref::new(), view.eye - light * 1.5 + ahead * along + side * ((index as f32 - 59.5) * step), size, BALL, 0);
		}
		Held::default().drawn(&now, &lit(light), view, view, 1.0).triangles / BALL
	}

	#[test]
	fn a_map_holds_what_the_client_drew_of_rows_of_balls() {
		let level = view(SPOT, 0.0, 0.0, 70.0);
		// (each row twice half a map's window ahead of the last one's middle; a ball counts once for every map it is in)
		for (size, half, step, drawn) in [(0.19, 29.9967, 0.6499, 92), (0.32, 65.9928, 1.4298, 134), (0.75, 201.9778, 4.3762, 88), (2.0, 559.9386, 12.132, 98)] {
			assert_eq!(row(Vec3::NEG_Y, &level, size, half * 0.5, step), drawn, "balls of {size}");
		}
		let light = Vec3::new(0.55828, -0.72756, 0.39873);
		assert_eq!(row(light, &view(SPOT, 60.0, -15.0, 70.0), 0.19, 29.9967 * 0.75, 0.6499), 94, "a low sun, looking down");
	}

	#[test]
	fn a_map_is_blurred_where_it_changed_and_shows() {
		// (what client 0.751 drew as a sheet under the camera changed, by its far edge along x and along z; in this view all five fit; over
		// 527 steps of such sheets in ten views a frame was off by 11 tiles of 128)
		let eye = Vec3::new(0.0, 40_032.0, 0.0);
		let (view, light) = (view(eye, 270.0, -20.0, 40.0), Vec3::new(-0.866_025_4, -0.5, 0.0));
		let referent = Ref::new();
		let sheet = |x: f32, z: f32, state: u64| {
			let bounds = (eye + Vec3::new(-1000.0, -12.0, -1000.0), eye + Vec3::new(x, -11.0, z));
			let size = bounds.1 - bounds.0;
			let caster = Caster { bounds, diagonal: size.length(), longest: size.max_element(), batch: 0, lamp_batch: 0, triangles: super::super::MapTriangles::fixed(12) };
			let mut sky = lit(light);
			sky.groups.take(Part { referent, rig: None, cell: glam::IVec3::ZERO, bounds, state, shown: true, look: Some(0), casters: vec![caster] });
			sky
		};
		for (x, z, drawn) in [(94.2, 1000.0, (9, 328)), (363.3, 1000.0, (12, 628)), (971.3, 1000.0, (12, 724)), (1000.0, 94.2, (12, 664)), (1000.0, 363.3, (12, 724))] {
			let count = Held::default().drawn(&sheet(x, z, 1), &sheet(x, z, 0), &view, &view, 1.0);
			assert_eq!((count.draws, count.triangles), drawn, "a sheet to {x} and {z}");
		}
	}

	#[test]
	fn only_groups_in_shadow_reach_keep_the_maps_active() {
		let light = Vec3::NEG_Y;
		let empty = lit(light);
		let was = view(SPOT, 0.0, 0.0, 70.0);
		let zoom = view(SPOT, 0.0, 0.0, 71.0);
		let mut held = Held::default();
		let mut near = lit(light);
		bare(&mut near, Ref::new(), SPOT - Vec3::Z * 10.0);
		let mut far = lit(light);
		cube(&mut far, Ref::new(), SPOT - Vec3::Z * 4000.0, 10.0, 12, 0);
		assert_eq!(held.drawn(&empty, &empty, &zoom, &was, 1.0), Count::default());
		assert_eq!(held.lit.maps, 0);
		assert_eq!(held.drawn(&far, &empty, &was, &zoom, 1.0 + FRAME), Count::default());
		assert_eq!(held.drawn(&near, &far, &zoom, &was, 1.0 + 2.0 * FRAME).draws, 8);
		assert_eq!(held.drawn(&empty, &near, &zoom, &zoom, 1.0 + 3.0 * FRAME), Count::default());
		assert_eq!(held.lit.blurred, 0);
	}

	#[test]
	fn a_zoom_clears_three_maps_once_and_blurs_the_far_block_in_range() {
		let eye = Vec3::new(0.0, 40_032.0, 0.0);
		let was = view(eye, 0.0, 0.0, 70.0);
		let zoom = view(eye, 0.0, 0.0, 70.0625);
		let mut sky = lit(Vec3::NEG_Y);
		cube(&mut sky, Ref::new(), eye + Vec3::new(72.0, 0.0, -490.0), 10.0, 12, 0);
		let far = Held::default().drawn(&sky, &sky, &zoom, &was, 1.0);
		// With the light straight overhead the far block takes 18 tiles. Each empty map takes one quad.
		assert_eq!(far, Count { draws: 6, triangles: 12 + 3 * QUAD + 2 * QUAD * 18 });
		cube(&mut sky, Ref::new(), eye - Vec3::Z * 14.0, 1.5, 12, 0);
		let both = Held::default().drawn(&sky, &sky, &zoom, &was, 1.0);
		assert_eq!(both.draws, 12);
		assert_eq!(both.triangles - far.triangles, 536 - 90);
	}

	#[test]
	fn no_light_draws_nothing_and_one_that_turns_draws_all() {
		let level = view(SPOT, 0.0, 0.0, 70.0);
		let world = |light: Option<Vec3>, referent: Ref| {
			let mut sky = Sky { light, ..Sky::default() };
			cube(&mut sky, referent, SPOT + Vec3::new(0.0, 0.0, -30.0), 4.0, 12, 0);
			sky
		};
		let block = Ref::new();
		let turned = |degrees: f32| Some(glam::Quat::from_rotation_x(degrees.to_radians()) * Vec3::NEG_Y);
		let since = |before: Option<Vec3>, now: Option<Vec3>| Held::default().drawn(&world(now, block), &world(before, block), &level, &level, 1.0);
		assert_eq!(since(turned(0.0), turned(0.036)), Count::default());
		// (123 tiles may show within range, counting the nearest map as one)
		assert_eq!(since(turned(0.0), turned(0.3)), Count { draws: 4 * 3, triangles: 4 * 12 + 4 * 123 });
		// (two blurs go over the 122 of the three farther maps, and over all of the nearest)
		let mut held = Held::default();
		held.drawn(&world(turned(0.3), block), &world(turned(0.0), block), &level, &level, 1.0);
		assert_eq!((held.lit.maps, held.lit.blurred, held.lit.copied), (4, 2 * (122 + WHOLE), 0));
		assert_eq!(since(turned(0.0), None), Count::default());
	}
}
