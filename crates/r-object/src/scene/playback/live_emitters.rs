//! A live scene's emitters, beams and trails from frame to frame ([`Resolved::live_particles`], [`Resolved::live_beams`],
//! [`Resolved::live_trails`]). A beam's scroll goes on through the new frames where its switches, TextureSpeed and
//! attachments stand still from before them on ([`BeamSlot`]); a trail's scan goes on from its slot, its attachments' anchors kept while
//! nothing they are worked out from changed ([`TrailSlot`]).
//!
//! An emitter: Each keeps the births it drew and what
//! its history was worked out from ([`Worked`]); where nothing of that changed but the frames, it goes on from there:
//! the Rate births its scan let go of leave, the new frames' births come, the ages move on. Anything else (its timeline, its place,
//! its properties, a Clear, a scan that filled) works its history out again ([`Resolved::emitter_history`]). Either way
//! what it draws is what working its history out at the moment gives, bit for bit (`R_OBJECT_LIVE_CHECK`;
//! `live_history_matches_anew_across_moving_emitters_bursts_and_long_sessions`).
//!
//! It goes on only where its history is worked out the same way each frame: a frame that stands still
//! ([`TrailAnchor::Static`]) or rides a moving track ([`TrailAnchor::Dynamic`]: its births' places are worked out again
//! each frame, [`super::history_fast`]), a clock that never runs back, Rate's scan going on with room in its ring, no
//! mount and no physics holding its particles back.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use glam::{Affine3A, Vec3};
use rbx_dom_weak::types::Ref;

use super::flown::Flown;
use super::{LONGEST_LIFE, BeamScan, TrailScan, Birth, Births, ChannelState, Document, EmitterPlace, RateScan, Resolved, Timeline, TrailAnchor, affine_bits_eq, live, system_key};
use crate::scene::beams::Beam;
use crate::scene::trails::Trail;
use crate::scene::particles::{Flights, ParticleEmitter};

/// How much earlier than a live birth's frame its emitter's history reads its track and properties ([`live::Needs`]):
/// the velocity's poses half a 60 Hz frame either side.
pub(super) const NEED_MARGIN: f32 = 1.0 / 120.0;

/// A live scene's emitters, in the drawn scene's order ([`Resolved::live_particles`]).
#[derive(Default)]
pub(super) struct LiveEmitters {
	slots: Vec<Slot>,
	/// Each emitter's slot, found when one is asked for ([`LiveEmitters::slot`]) and again once the slots changed
	slot_of: std::cell::OnceCell<HashMap<(Ref, u64), usize>>,
	beams: Vec<BeamSlot>,
	trails: Vec<TrailSlot>,
}

/// One trail's: its scan through the frames so far, and its attachments' anchors.
struct TrailSlot {
	referent: Ref,
	scan: Option<TrailScan>,
}

/// An anchor kept from the frame before for an attachment now at `cframe`: one on a track while nothing its place on the
/// track is worked out from changed ([`live::Extra::places`]), a still one while it stands where it stood.
fn end_holds(end: &super::TrailEnd, cframe: &glam::Affine3A) -> bool {
	match end {
		super::TrailEnd::Anchored(TrailAnchor::Tracked { .. }) => true,
		super::TrailEnd::Anchored(TrailAnchor::Static { cframe: was }) => affine_bits_eq(was, cframe),
		super::TrailEnd::Anchored(TrailAnchor::Dynamic { .. }) | super::TrailEnd::Written => false,
	}
}

/// One beam's: its scan through the frames so far, and what its scroll stands on from some moment on ([`Steady`]).
struct BeamSlot {
	referent: Ref,
	scan: Option<BeamScan>,
	steady: Option<Steady>,
}

/// A beam's switch, TextureSpeed and attachments from some moment on (each from its last change, `enabled_from`, `speed_from` and `anew`, as
/// [`Timeline::enabled_at`] and [`super::Channel::at_f32`] read them there), for its TextureSpeed property and its speed
/// channel then.
#[derive(Clone, Copy)]
struct Steady {
	enabled_from: f32,
	enabled: bool,
	speed_from: f32,
	speed: f32,
	/// The last clear or attachment set: its scroll can start again there
	anew: f32,
	texture_speed: f32,
	speed_index: Option<usize>,
}

/// One emitter's: what tells it apart from the others, the births it drew last and what they were worked out from.
struct Slot {
	referent: Option<Ref>,
	system: u64,
	births: Births,
	kept: Kept,
}

/// What a kept emitter's history goes on from: its Rate's scan, its view and what it worked out last.
#[derive(Default)]
pub(super) struct Kept {
	pub(super) rate: Option<RateScan>,
	pub(super) view: Option<live::ViewScan>,
	pub(super) worked: Option<Worked>,
	/// The births drawn last, for a history worked out again ([`Resolved::emitter_history`]): one made longer ago than the
	/// longest life stays where it was, the sets from then being forgotten ([`Resolved::live_particles`])
	pub(super) drawn: Births,
	/// What they were emitted with ([`Resolved::born_with`])
	pub(super) born: Born,
	/// What its flights go on from ([`Resolved::flights`])
	pub(super) flown: Flown,
}

/// What an emitter's particles were emitted with, as [`ParticleEmitter::born_with`] has it (but a Smoke's `size_add`, the whole size its
/// puffs start at), and the moment it was drawn at. None before any of [`BORN_WITH`] changed.
pub(super) type Born = Option<(f32, Vec<(f32, crate::scene::particles::BornWith)>)>;

/// The properties a ParticleEmitter's particles keep as they were at their birth.
pub(super) const BORN_WITH: [&str; 11] = ["Lifetime", "Speed", "Rotation", "RotSpeed", "SpreadAngle", "EmissionDirection", "Shape", "ShapeInOut", "ShapeStyle", "ShapePartial", "VelocityInheritance"];

/// Whether an emitter's particles keep `property` as it was at their birth: one of [`BORN_WITH`], or a Smoke's Size.
pub(super) fn born_with(property: &str) -> bool {
	property == "Size" || BORN_WITH.contains(&property)
}

/// What stays of an emitter that isn't drawn, or whose resolution is made anew: its births, where sets place it ([`Kept::drawn`]), and
/// what they were emitted with ([`Kept::born`]), and its flights ([`Kept::flown`]).
#[derive(Default)]
pub(super) struct Drawn {
	/// The frame of the latest of its births
	pub(super) newest: f32,
	pub(super) births: Births,
	pub(super) born: Born,
	pub(super) flown: Flown,
}

/// What an emitter's history was worked out from, and how its births stand.
pub(super) struct Worked {
	/// The emitter's properties the history reads ([`signature`])
	pub(super) props: Signature,
	pub(super) parent: Ref,
	/// Its place is its own frame, not its parent's ([`EmitterPlace::fixed`])
	pub(super) fixed: bool,
	pub(super) track: Option<usize>,
	pub(super) anchor: TrailAnchor,
	pub(super) historical: bool,
	/// The instances its place is worked out from: its parent and those up to its moving target ([`place_chain`])
	pub(super) chain: Vec<Ref>,
	pub(super) size_index: Option<usize>,
	/// The version of its timeline ([`live::Extra::version`])
	pub(super) version: u64,
	/// Its last Clear
	pub(super) cleared: f32,
	pub(super) longest: f32,
	/// Its births' velocities are those their parts were said to have ([`Resolved::tell_velocities`])
	pub(super) told: bool,
	/// It can go on from here (module docs)
	pub(super) incremental: bool,
	/// How many of its births are bursts' (in front of Rate's)
	pub(super) bursts: usize,
	/// How many more its bursts made that are as old as any particle gets, and not among its births any more
	pub(super) gone: usize,
	/// What its next burst has room for ([`super::BurstsOut`])
	pub(super) bursts_out: super::BurstsOut,
	/// The first of its timeline's emits not drawn yet
	pub(super) burst_next: usize,
	/// Each birth's frame
	pub(super) frames: VecDeque<f32>,
	/// Cached track poses `[pose(f), pose(f + 1/120), pose(f - 1/120)]` parallel to `frames` for `TrailAnchor::Dynamic`.
	pub(super) poses: VecDeque<[Affine3A; 3]>,
	/// The burst particles before each burst
	pub(super) bursts_before: Vec<u64>,
	/// The Rate spawns so far
	pub(super) stream: u64,
}

/// What an emitter's history reads of its properties, bit for bit ([`signature`]).
pub(super) type Signature = [u32; 28];

/// An emitter's properties its history reads: its particles' way, its size and shape (its view), its lifetimes, Rate,
/// a legacy system's emit count, whether its particles are locked to its part and whether it has a mount.
pub(super) fn signature(emitter: &ParticleEmitter) -> Signature {
	let mut signature = [0; 28];
	signature[..13].copy_from_slice(&emitter.way().bits());
	signature[13..].copy_from_slice(&[
		emitter.size.x.to_bits(),
		emitter.size.y.to_bits(),
		emitter.size.z.to_bits(),
		emitter.shape_partial.to_bits(),
		emitter.lifetime.0.to_bits(),
		emitter.lifetime.1.to_bits(),
		emitter.rate.to_bits(),
		u32::from(emitter.attachment),
		emitter.shape,
		emitter.emission_direction,
		emitter.shape_style,
		u32::from(emitter.locked_to_part),
		emitter.emit_count.unwrap_or(u32::MAX),
		u32::from(emitter.emit_count.is_some()),
		u32::from(emitter.mount.is_some()),
	]);
	signature
}

/// The instances an emitter's place is worked out from ([`Worked::chain`]): its parent, and on up to its moving target
/// (the attachments and parts between, whose frames and channels make its place on the track).
pub(super) fn place_chain(document: &Document, parent: Ref, track: Option<Ref>) -> Vec<Ref> {
	let mut chain = vec![parent];
	if let Some(track) = track {
		let mut at = parent;
		while at != track && chain.len() < 32 {
			match document.dom.get_by_ref(at) {
				Some(instance) if instance.parent().is_some() => {
					at = instance.parent();
					chain.push(at);
				}
				_ => break,
			}
		}
	}
	chain
}

impl Slot {
	fn new(emitter: &ParticleEmitter) -> Self {
		Self { referent: emitter.referent, system: system_key(emitter), births: Births::default(), kept: Kept::default() }
	}

	/// What stays of its births, if anything.
	fn drawn(&mut self) -> Option<Drawn> {
		if self.births.is_empty() {
			return None;
		}
		let placed_by_sets = self.kept.worked.as_ref().is_some_and(|worked| worked.historical || worked.told);
		let newest = self.births.iter().map(|birth| birth.at).fold(f32::NEG_INFINITY, f32::max);
		let (born, flown) = (self.kept.born.take(), std::mem::take(&mut self.kept.flown));
		(placed_by_sets || born.is_some() || flown.cut.is_some()).then(|| Drawn { newest, births: if placed_by_sets { std::mem::take(&mut self.births) } else { Births::default() }, born, flown })
	}

	fn is(&self, emitter: &ParticleEmitter) -> bool {
		self.referent == emitter.referent
			&& (emitter.births.as_ref().is_some_and(|births| Arc::ptr_eq(births, &self.births)) || self.system == system_key(emitter))
	}
}

impl LiveEmitters {
	/// Lines its slots up with the drawn scene's emitters: each emitter takes the slot it had, by its referent and which
	/// of the instance's systems it is ([`system_key`]), or a new one. One that left the scene (its part
	/// parented out of the world) leaves its Rate and view scans where a resolution keeps them, to go on from when it
	/// comes back, as a resolution's emitter does ([`Resolved::emitter_history`]), not from the start.
	fn align(&mut self, particles: &[ParticleEmitter], r: &Resolved<'_>, live: &live::Extra) {
		if self.slots.len() == particles.len() && self.slots.iter().zip(particles).all(|(slot, emitter)| slot.is(emitter)) {
			return;
		}
		self.slot_of.take();
		let mut old: HashMap<(Option<Ref>, u64), Slot> = self.slots.drain(..).map(|slot| ((slot.referent, slot.system), slot)).collect();
		self.slots = particles.iter().map(|emitter| old.remove(&(emitter.referent, system_key(emitter))).unwrap_or_else(|| {
			let mut slot = Slot::new(emitter);
			if let Some(drawn) = emitter.referent.and_then(|referent| live.births.lock().remove(&(referent, slot.system))) {
				(slot.births, slot.kept.born, slot.kept.flown) = (drawn.births, drawn.born, drawn.flown);
			}
			slot
		})).collect();
		for ((referent, system), mut slot) in old {
			let Some(referent) = referent else { continue };
			let key = (referent, system);
			slot.kept.flown.park(&slot.births);
			if let Some(drawn) = slot.drawn() {
				live.births.lock().insert(key, drawn);
			}
			if let Some(mut rate) = slot.kept.rate {
				// A fresh resolution takes up the Rate scan without the parked view.
				rate.mask = slot.kept.view.as_ref().and_then(live::ViewScan::mask);
				r.scans.lock().insert(key, rate);
			}
			if let Some(view) = slot.kept.view {
				live.views.lock().insert(key, view);
			}
		}
	}

	/// Drop revised scans before alignment can park one or the steady path can consume one.
	/// A scene that let go of its past (`forgot`) keeps a trail's, which goes back to the frame that something came late for.
	pub(super) fn revise(&mut self, revised: &HashMap<Ref, super::Late>, forgot: bool) {
		for slot in &mut self.trails {
			slot.scan.take_if(|scan| !scan.revise(revised.get(&slot.referent), forgot));
		}
		for slot in &mut self.beams {
			if let Some(&[lifetime, at]) = revised.get(&slot.referent)
				&& slot.scan.is_some_and(|scan| lifetime.min(at) <= scan.time + 1e-6)
			{
				slot.scan = None;
				slot.steady = None;
			}
		}
	}

	/// Drops the scans that counted a Rate that came late: `late`, the earliest one of each emitter.
	pub(super) fn revise_rates(&mut self, late: &HashMap<Ref, f32>) {
		for slot in &mut self.slots {
			if let Some(&at) = slot.referent.and_then(|referent| late.get(&referent))
				&& slot.kept.rate.as_ref().is_some_and(|scan| scan.counted(at))
			{
				slot.kept.rate = None;
			}
		}
	}

	/// The view an emitter is drawn with, by its instance and which of its systems it is ([`system_key`]).
	pub(super) fn mask(&self, emitter: (Ref, u64)) -> Option<Arc<super::Timeline>> {
		self.slots[self.slot(emitter)?].kept.view.as_ref()?.mask()
	}

	/// From when on it has what moves its particles now, where what it had before is folded ([`Flown::cut`]).
	pub(super) fn cut(&self, emitter: (Ref, u64)) -> Option<f32> {
		Some(self.slots[self.slot(emitter)?].kept.flown.cut?.from)
	}

	/// None: it isn't drawn. Its view, if it has one.
	pub(super) fn view(&mut self, emitter: (Ref, u64)) -> Option<Option<&mut live::ViewScan>> {
		let slot = self.slot(emitter)?;
		Some(self.slots[slot].kept.view.as_mut())
	}

	pub(super) fn views(&self) -> impl Iterator<Item = (Ref, &live::ViewScan)> {
		self.slots.iter().filter_map(|slot| Some((slot.referent?, slot.kept.view.as_ref()?)))
	}

	/// Their views, for a resolution made anew: each Rate's scan takes along what it had seen.
	pub(super) fn take_views(&mut self) -> Vec<((Ref, u64), live::ViewScan)> {
		self.slots.iter_mut().filter_map(|slot| {
			let (referent, view) = (slot.referent?, slot.kept.view.take()?);
			if let Some(rate) = &mut slot.kept.rate {
				rate.mask = view.mask();
			}
			Some(((referent, slot.system), view))
		}).collect()
	}

	fn slot(&self, emitter: (Ref, u64)) -> Option<usize> {
		let slot_of = self.slot_of.get_or_init(|| {
			let mut slot_of = HashMap::with_capacity(self.slots.len());
			for (index, slot) in self.slots.iter().enumerate() {
				if let Some(referent) = slot.referent {
					slot_of.entry((referent, slot.system)).or_insert(index);
				}
			}
			slot_of
		});
		slot_of.get(&emitter).copied()
	}

	/// Its emitters' Rate scans and births and its trails' scans, for a resolution made anew ([`super::Scans`]).
	pub(super) fn into_scans(self, scans: &mut HashMap<(Ref, u64), RateScan>, births: &mut HashMap<(Ref, u64), Drawn>, trails: &mut HashMap<Ref, TrailScan>) {
		for mut slot in self.slots {
			if let Some(referent) = slot.referent
				&& let Some(drawn) = slot.drawn()
			{
				births.insert((referent, slot.system), drawn);
			}
			if let (Some(referent), Some(mut rate)) = (slot.referent, slot.kept.rate) {
				if let Some(view) = &slot.kept.view {
					rate.mask = view.mask();
				}
				scans.insert((referent, slot.system), rate);
			}
		}
		for slot in self.trails {
			if let Some(scan) = slot.scan {
				trails.insert(slot.referent, scan);
			}
		}
	}

	/// Lines its trails' slots up with the drawn scene's trails, by referent (one that left leaves its scan where a
	/// resolution keeps it: [`LiveEmitters::align`]).
	fn align_trails(&mut self, trails: &[Trail], r: &Resolved<'_>) {
		if self.trails.len() == trails.len() && self.trails.iter().zip(trails).all(|(slot, trail)| slot.referent == trail.referent) {
			return;
		}
		let mut old: HashMap<Ref, TrailSlot> = self.trails.drain(..).map(|slot| (slot.referent, slot)).collect();
		self.trails = trails.iter().map(|trail| old.remove(&trail.referent).unwrap_or(TrailSlot { referent: trail.referent, scan: None })).collect();
		for (referent, slot) in old {
			if let Some(scan) = slot.scan {
				r.trails.lock().insert(referent, scan);
			}
		}
	}

	/// Lines its beams' slots up with the drawn scene's beams, by referent (one that left leaves its scan where a
	/// resolution keeps it: [`LiveEmitters::align`]).
	fn align_beams(&mut self, beams: &[Beam], r: &Resolved<'_>) {
		if self.beams.len() == beams.len() && self.beams.iter().zip(beams).all(|(slot, beam)| slot.referent == beam.referent) {
			return;
		}
		let mut old: HashMap<Ref, BeamSlot> = self.beams.drain(..).map(|slot| (slot.referent, slot)).collect();
		self.beams = beams.iter().map(|beam| old.remove(&beam.referent).unwrap_or(BeamSlot { referent: beam.referent, scan: None, steady: None })).collect();
		for (referent, slot) in old {
			if let Some(scan) = slot.scan {
				r.beams.lock().insert(referent, scan);
			}
		}
	}
}

impl Resolved<'_> {
	/// [`Resolved::apply_history_timed`]'s emitters for a live scene's resolution: each goes on from the frame before
	/// where it can (module docs), else its history is worked out again. The Rate substeps taken, and the emitters that
	/// went on.
	pub(super) fn live_particles(&self, live: &live::Extra, document: &Document, particles: &mut [ParticleEmitter]) -> (u64, u64) {
		let mut emitters = live.emitters.lock();
		emitters.align(particles, self, live);
		let (mut substeps, mut kept) = (0, 0);
		for (slot, emitter) in emitters.slots.iter_mut().zip(particles.iter_mut()) {
			// the emitter drawn last frame has the slot's births; one read anew (something of it changed) has none
			let read_anew = emitter.births.take().is_none_or(|births| !Arc::ptr_eq(&births, &slot.births));
			substeps += match self.go_on(live, document, slot, emitter, read_anew) {
				Some((taken, clocks, flights)) => {
					emitter.births = Some(slot.births.clone());
					emitter.clocks = clocks;
					emitter.flights = flights;
					emitter.born_with = self.born_with(document, emitter, Some(&mut slot.kept.born));
					kept += 1;
					taken
				}
				None => {
					slot.kept.worked = None;
					slot.kept.drawn = slot.births.clone();
					let taken = self.emitter_history(document, emitter, Some(&mut slot.kept));
					slot.births = emitter.births.clone().unwrap_or_default();
					emitter.born_with = self.born_with(document, emitter, Some(&mut slot.kept.born));
					taken
				}
			};
		}
		// how far back the live births read: their frames, and a velocity's half frame either side ([`live::Needs`])
		let mut needs = live::Needs::default();
		for (slot, emitter) in emitters.slots.iter().zip(particles.iter()) {
			if slot.births.is_empty() {
				continue;
			}
			// (births whose place is not known: every list keeps all)
			let Some(worked) = slot.kept.worked.as_ref() else {
				needs.all = Some(f32::NEG_INFINITY);
				continue;
			};
			// Both runs are in frame order: bursts first, then Rate births. A burst's births may still be there when they are
			// gone, and nothing draws them: only those still out read back. (Only where the clock never runs back and there is no
			// mount: `into_live_scans` keeps the calls of ParticleEmitters alone.)
			let gone = if worked.incremental {
				slot.births.iter().take(worked.bursts).take_while(|birth| emitter.lived(birth) > LONGEST_LIFE).count()
			} else {
				0
			};
			let burst = worked.frames.get(gone).filter(|_| gone < worked.bursts);
			let Some(made) = burst.into_iter().chain(worked.frames.get(worked.bursts)).copied().reduce(f32::min) else { continue };
			// At TimeScale 0, also the one its emitter comes back into the view with, a birth doesn't age. Where sets place it, it is kept as drawn from
			// the longest life on (`Kept::drawn`), so its part's sets needn't be, and what it was emitted with is kept so too
			// (`Kept::born`); the emitter's Emits and Clears are read back to its birth.
			let settled = made.max(self.time - LONGEST_LIFE);
			let earliest = if worked.historical || worked.told { settled } else { made };
			let oldest = earliest - NEED_MARGIN;
			if let Some(id) = emitter.referent {
				for (needs, at) in [(&mut needs.own, made), (&mut needs.born, settled)] {
					let from = needs.entry(id).or_insert(at - NEED_MARGIN);
					*from = from.min(at - NEED_MARGIN);
				}
			}
			if let Some(track) = worked.track {
				let at = needs.tracks.entry(track).or_insert(oldest);
				*at = at.min(oldest);
			}
			// A local attachment depends on its supporting part even without Motion.
			// After a move, the former mount can still supply an earlier birth pose.
			// A velocity its part was said to have is read at each birth's frame, wherever the part stands.
			if (worked.historical || worked.told) && let Some(id) = emitter.referent {
				let mut models = std::collections::HashSet::new();
				let mut retain = |at: Ref| {
					if at.is_none() {
						return;
					}
					let first = needs.refs.entry(at).or_insert(oldest);
					*first = first.min(oldest);
					if let Some(track) = self.birth_track(at) {
						let first = needs.tracks.entry(track).or_insert(oldest);
						*first = first.min(oldest);
					}
				};
				let mut previous = None;
				// A mount parented once at creation has the same chain for all
				// retained births. Only later parent changes require another walk.
				let changes_after_birth = |at: Ref| self.parent_by_ref.get(&at)
					.and_then(|&index| self.parents[index].1.last())
					.is_some_and(|&(at, _)| at > earliest);
				let mut moved = changes_after_birth(id);
				// (nor only where they were born: the ends of what a changed Acceleration, Drag or LockedToPart cuts their way into)
				let cuts = slot.kept.flown.runs.iter().filter(|run| run.set > earliest + 1e-6).map(|run| run.from);
				for frame in worked.frames.iter().skip(gone).copied().chain(cuts).map(|frame| frame.max(earliest)) {
					if previous == Some(frame) {
						continue;
					}
					previous = Some(frame);
					for at in self.birth_chain(document, self.birth_mount(document, id, emitter.mount, frame), frame) {
						moved |= changes_after_birth(at);
						retain(at);
						let Some(instance) = document.dom.get_by_ref(at) else { continue };
						if !super::props::is_a(instance, "Model") || super::props::is_a(instance, "WorldRoot") || (moved && !models.insert(at)) {
							continue;
						}
						self.model_supports(document, at, oldest, &mut retain);
					}
					if !moved {
						break;
					}
				}
			}
			for &referent in worked.chain.iter().chain(emitter.referent.iter()).chain(std::iter::once(&worked.parent)) {
				let at = needs.refs.entry(referent).or_insert(oldest);
				*at = at.min(oldest);
			}
		}
		let mut parked = live.births.lock();
		// (one that left the world is cleared as it goes: none of its particles is there again when it is back)
		parked.retain(|(id, _), drawn| document.dom.get_by_ref(*id).is_some() && self.timelines.get(id).and_then(|timeline| timeline.last_clear(self.time)).is_none_or(|cleared| drawn.newest >= cleared));
		// one that left the scene goes on from its last change drawn when it is back ([`Flown::park`])
		for ((id, _), drawn) in parked.iter() {
			if let Some(cut) = &drawn.flown.cut {
				let recent = cut.set.max(self.time - LONGEST_LIFE) - NEED_MARGIN;
				let from = needs.born.entry(*id).or_insert(recent);
				*from = from.min(recent);
			}
		}
		drop(parked);
		// (trails are drawn before: their scans are this frame's)
		for slot in &emitters.trails {
			if let Some(scan) = &slot.scan {
				self.trail_needs(document, slot.referent, scan, &mut needs);
			}
		}
		// one not drawn now, an attachment of it out of the world, goes on from its scan when it is back
		for (&trail, scan) in self.trails.lock().iter().filter(|(_, scan)| scan.time > self.time - crate::scene::trails::LONGEST_LIFE) {
			self.trail_needs(document, trail, scan, &mut needs);
		}
		*live.needs.lock() = needs;
		(substeps, kept)
	}

	/// What can carry a Model from `oldest` on: the PrimaryPart it is given by then and every later one, and where it has
	/// none and no pivot the parts its box is around.
	fn model_supports(&self, document: &Document, model: Ref, oldest: f32, retain: &mut impl FnMut(Ref)) {
		let mut fallback = self.birth_primary(document, model, oldest).is_none();
		if let Some((initial, changes)) = self.reference_steps(model, "PrimaryPart") {
			// The primary at the floor and every later choice can
			// support a retained birth or its velocity samples.
			let end = changes.partition_point(|&(time, _)| time <= oldest);
			retain(changes[..end].last().map_or(initial, |&(_, part)| part));
			for &(_, part) in &changes[end..] {
				retain(part);
				fallback |= crate::scene::beams::primary_part(document, part).is_none();
			}
		}
		if fallback && self.birth_pose(document, model, "WorldPivotData", oldest).is_none() {
			for &(part, ..) in &self.birth_bounds(document, model).parts {
				retain(part);
			}
		}
	}

	/// How far back a trail reads: what comes late, a place or something of its own, has it scanned again from there on. The oldest point
	/// of one that is changed, or whose attachments are set or tweened, can be from long ago (a trail that is off or stands still makes no
	/// new ones), but none older than the longest Lifetime is drawn, whatever Lifetime the playback gives it later. One in motion that
	/// nothing has changed reads back to its oldest point that has time left, so nothing once it was off or stood still for its Lifetime.
	pub(super) fn trail_needs(&self, document: &Document, trail: Ref, scan: &TrailScan, needs: &mut live::Needs) {
		let floor = |at: f32| at.max(self.time - crate::scene::trails::LONGEST_LIFE) - NEED_MARGIN;
		let first = scan.needs();
		// its own switches and MinLength back to there too, and to the Clear that took what was before
		let cleared = self.timelines.get(&trail).and_then(|timeline| timeline.last_clear(self.time));
		if let Some(own) = first.into_iter().chain(cleared).reduce(f32::min).map(floor) {
			let from = needs.refs.entry(trail).or_insert(own);
			*from = from.min(own);
		}
		let Some(oldest) = first.map(floor) else { return };
		// An end in motion is read again with the other one, back to where that is written late: also the first time it is.
		for end in [scan.end0, scan.end1] {
			if let super::TrailEnd::Anchored(super::TrailAnchor::Tracked { track, .. } | super::TrailAnchor::Dynamic { track, .. }) = end {
				let from = needs.tracks.entry(track).or_insert(oldest);
				*from = from.min(oldest);
			}
		}
		// everything that carried an attachment since, a parent it had only for a while too
		let mut open: Vec<Ref> = [(scan.end0, scan.attachment0), (scan.end1, scan.attachment1)].into_iter()
			.filter(|(end, _)| matches!(end, super::TrailEnd::Written)).map(|(_, attachment)| attachment).collect();
		let mut seen = std::collections::HashSet::new();
		while let Some(at) = open.pop() {
			if at.is_none() || !seen.insert(at) {
				continue;
			}
			let from = needs.refs.entry(at).or_insert(oldest);
			*from = from.min(oldest);
			if let Some(track) = self.birth_track(at) {
				let from = needs.tracks.entry(track).or_insert(oldest);
				*from = from.min(oldest);
			}
			// (up from it as [`Resolved::birth_chain`] goes at one frame)
			let Some(instance) = document.dom.get_by_ref(at) else { continue };
			if super::props::is_a(instance, "BasePart") || super::props::is_a(instance, "WorldRoot") {
				continue;
			}
			if super::props::is_a(instance, "Model") {
				open.extend(self.birth_primary(document, at, oldest));
				self.model_supports(document, at, oldest, &mut |part| open.push(part));
				continue;
			}
			open.push(self.birth_parent(document, at, oldest));
			if let Some(&index) = self.parent_by_ref.get(&at) {
				let changes = &self.parents[index].1;
				open.extend(changes[changes.partition_point(|&(time, _)| time <= oldest)..].iter().map(|&(_, parent)| parent));
			}
		}
	}

	/// [`Resolved::apply_history_timed`]'s trails for a live scene's resolution: each scan goes on from its slot, its
	/// attachments' anchors kept where they hold ([`end_holds`]).
	pub(super) fn live_trails(&self, live: &live::Extra, document: &Document, trails: &mut [Trail], next_frame: Option<f32>) {
		let mut emitters = live.emitters.lock();
		emitters.align_trails(trails, self);
		for (slot, trail) in emitters.trails.iter_mut().zip(trails.iter_mut()) {
			let (end0, end1) = match &slot.scan {
				Some(scan)
					if scan.attachment0 == trail.attachment0
						&& scan.attachment1 == trail.attachment1
						&& !live.places
						&& live.place_refs.is_empty()
						&& end_holds(&scan.end0, &trail.cframe0)
						&& end_holds(&scan.end1, &trail.cframe1) =>
				{
					(scan.end0, scan.end1)
				}
				_ => self.trail_ends(document, trail),
			};
			// (or the one a resolution made anew took up: [`Resolved::resume`])
			let mut kept = slot.scan.take().or_else(|| self.trails.lock().remove(&trail.referent));
			kept.iter_mut().for_each(|scan| scan.place(live.placed_from));
			slot.scan = Some(self.trail_history(document, trail, end0, end1, kept, next_frame));
		}
	}

	/// [`Resolved::apply_history_timed`]'s beams for a live scene's resolution: each scroll goes on through the new frames
	/// where its switches and speed stood still from before them on (module docs), else its scan is taken on as a
	/// resolution's is ([`Resolved::beam_scroll`]).
	pub(super) fn live_beams(&self, live: &live::Extra, beams: &mut [Beam]) {
		let mut emitters = live.emitters.lock();
		emitters.align_beams(beams, self);
		let time = self.time;
		for (slot, beam) in emitters.beams.iter_mut().zip(beams.iter_mut()) {
			let changed = live.touched.contains(&beam.referent)
				|| slot.steady.is_none_or(|steady| {
					steady.texture_speed.to_bits() != beam.texture_speed.to_bits()
						|| match steady.speed_index {
							Some(index) => live.channels.contains(&index),
							None => live.new_channels && self.channel_by_key.contains_key(&(beam.referent, "TextureSpeed")),
						}
				});
			if changed {
				slot.steady = self.beam_steady(beam);
			}
			if let (Some(steady), Some(scan)) = (slot.steady, slot.scan.as_mut())
				&& scan.time <= time
				&& scan.index <= self.frames.len()
				&& scan.speed.to_bits() == beam.texture_speed.to_bits()
				// (what takes a waiting offset with it is for the scan to find)
				&& (steady.enabled || !scan.waits())
			{
				let frames = &self.frames[scan.index..];
				let steady_at = |t: f32| steady.enabled_from <= t + 1e-6 && steady.speed_from <= t + 1e-6;
				let scanned = scan.index.checked_sub(1).map_or(f32::NEG_INFINITY, |index| self.frames[index]);
				if frames.first().is_none_or(|&first| steady_at(first)) && steady_at(time) && steady.anew <= scanned + 1e-6 {
					for &frame in frames {
						if !steady.enabled {
							scan.offset = 0.0;
							scan.previous = None;
							continue;
						}
						if let Some(prev) = scan.previous
							&& frame > prev
						{
							scan.offset += (steady.speed * (frame - prev)) as f64;
						}
						scan.previous = Some(frame);
					}
					(scan.time, scan.index) = (time, self.frames.len());
					let mut offset = scan.offset;
					if !steady.enabled {
						offset = 0.0;
					} else if let Some(prev) = scan.previous
						&& time > prev
					{
						offset += (steady.speed * (time - prev)) as f64;
					}
					beam.texture_offset = offset.rem_euclid(1.0) as f32;
					continue;
				}
			}
			// (or the one a resolution made anew took up: [`Resolved::resume`])
			let kept = slot.scan.or_else(|| self.beams.lock().remove(&beam.referent));
			let (scan, offset) = self.beam_scroll(beam, kept);
			slot.scan = Some(scan);
			beam.texture_offset = offset;
		}
	}

	/// What a beam's scroll stands on from its switch's and its speed channel's last changes on ([`Steady`]); None
	/// where its speed is tweened or its texture's offset is set.
	fn beam_steady(&self, beam: &Beam) -> Option<Steady> {
		if self.timelines.get(&beam.referent).is_some_and(|timeline| !timeline.offsets.is_empty()) {
			return None;
		}
		let (enabled_from, enabled) = match self.timelines.get(&beam.referent).and_then(|timeline| timeline.enabled.last()) {
			Some(&(at, on)) => (at, on),
			None => (f32::NEG_INFINITY, false),
		};
		let mut anew = self.timelines.get(&beam.referent).and_then(|timeline| timeline.clears.last()).copied().unwrap_or(f32::NEG_INFINITY);
		for name in ["Attachment0", "Attachment1"] {
			if let Some(&(at, _)) = self.reference_steps(beam.referent, name).and_then(|(_, steps)| steps.last()) {
				anew = anew.max(at);
			}
		}
		let speed_index = self.channel_by_key.get(&(beam.referent, "TextureSpeed")).copied();
		let (speed_from, speed) = match speed_index.map(|index| &self.channels[index]) {
			None => (f32::NEG_INFINITY, beam.texture_speed),
			Some(channel) if !channel.keyframes.is_empty() => return None,
			Some(channel) => match channel.states.last() {
				None => (f32::NEG_INFINITY, beam.texture_speed),
				Some((at, ChannelState::Value { json, .. })) => (*at, json.as_ref().and_then(|value| value.as_f64()).map_or(beam.texture_speed, |value| value as f32)),
				Some(_) => return None,
			},
		};
		Some(Steady { enabled_from, enabled, speed_from, speed, anew, texture_speed: beam.texture_speed, speed_index })
	}

	/// An emitter going on from the frame before (module docs): its births brought to the moment drawn, and the Rate
	/// substeps taken, with its clocks and its particles' flights at that moment; None where its history is to be worked out
	/// again.
	fn go_on(&self, live: &live::Extra, document: &Document, slot: &mut Slot, emitter: &mut ParticleEmitter, read_anew: bool) -> Option<(u64, (f32, f32), Option<Flights>)> {
		let referent = emitter.referent?;
		let time = self.time;
		let worked = slot.kept.worked.as_mut()?;
		if !worked.incremental || live.touched.contains(&referent) || (read_anew && signature(emitter) != worked.props) {
			return None;
		}
		// where it emits from now, as [`Resolved::emitter_place`] works it out (its parent's frame read again, not the
		// one the scene read it with: an attachment's is worked out another way, an ulp apart), and set so as
		// [`Resolved::emitter_history`] sets it
		let historical = worked.historical;
		// The first CFrame write may be on an untracked ancestor outside the old chain.
		let check_place = historical || live.places || (live.new_channels && live.written_from.is_finite())
			|| (!live.place_refs.is_empty() && worked.chain.iter().any(|referent| live.place_refs.contains(referent)));
		let (parent_now, anchor) = if check_place {
			let EmitterPlace { parent, parent_now, track, anchor, historical: now_historical, fixed, .. } = self.emitter_place(document, emitter, referent)?;
			let size_index = self.channel_by_key.get(&(parent, "Size")).copied();
			if historical != now_historical || (historical && live.structure) {
				return None;
			}
			let anchor_ok = historical || matches!((anchor, worked.anchor), (TrailAnchor::Dynamic { track: a, .. }, TrailAnchor::Dynamic { track: b, .. }) if a == b) || anchor.bits_eq(&worked.anchor);
			if parent != worked.parent || fixed != worked.fixed || track != worked.track || !anchor_ok || size_index != worked.size_index {
				return None;
			}
			(parent_now, anchor)
		} else if let TrailAnchor::Dynamic { track, .. } = worked.anchor {
			let parent_now = if worked.fixed { emitter.cframe } else { super::rest_cframe(document, worked.parent)? };
			let anchor = TrailAnchor::Dynamic { track, inv: self.tracks[track].pose(time).inverse(), cframe: parent_now };
			(parent_now, anchor)
		} else if worked.fixed || (!read_anew && matches!(worked.anchor, TrailAnchor::Static { .. })) {
			// (one the walk kept holds the frame set last frame: the walk reads it again when anything that frame is
			// worked out from changes, its attachment's chain up to the part or its Model's parts: extract::kept)
			(emitter.cframe, worked.anchor)
		} else {
			(super::rest_cframe(document, worked.parent)?, worked.anchor)
		};
		// (a part that came to say how fast it goes: every particle out is asked again)
		if self.takes_velocity(emitter, referent) && self.tells_velocity(document, Self::lender(document, worked.parent).0) {
			return None;
		}
		// a frame that stands still: where it stood
		if !historical && let TrailAnchor::Static { cframe } = worked.anchor
			&& !affine_bits_eq(&cframe, &parent_now)
		{
			return None;
		}
		// (what working its history out again reads is the same either way: its own frame where it is fixed, else its
		// parent's)
		emitter.cframe = parent_now;
		let emitter = &*emitter;
		// (physics took its part over: its particles stay behind)
		if emitter.locked_to_part
			&& let Some(track) = worked.track
			&& self.tracks[track].physics_from.is_some_and(|from| time > from)
		{
			return None;
		}
		let empty = Timeline::default();
		let size_channel = worked.size_index.map(|index| &self.channels[index]);
		let mount = super::EmitterFrames { anchor: &anchor, source: historical.then_some((document, referent)), mount: None };
		let timeline: &Timeline = if self.playback.viewer.is_empty() {
			self.timelines.get(&referent).unwrap_or(&empty)
		} else {
			let view = slot.kept.view.as_mut()?;
			let (timeline, revised) = view.advance(self, live, document, || self.timelines.get(&referent).unwrap_or(&empty), emitter, mount, size_channel, None, worked.version);
			if revised {
				// Old bursts also carry both clocks. Rebuild them and the Rate accumulator together.
				slot.kept.rate = None;
				return None;
			}
			timeline
		};
		let start = -self.playback.prewarm;
		if !timeline.time_curve.valid_for(start) || !timeline.time_curve.monotonic {
			return None;
		}
		let now = timeline.particle_time(start, time);
		let spawn_now = timeline.spawn_time(start, time);
		let cleared = timeline.last_clear(time).unwrap_or(f32::NEG_INFINITY);
		if cleared.to_bits() != worked.cleared.to_bits() {
			return None;
		}
		let longest = worked.longest;
		let mut substeps = 0;
		let mut scan = None;
		let rates = self.rates(emitter, referent);
		if rates.any() {
			let rate = slot.kept.rate.as_mut()?;
			if rate.capped || rate.time > time || rate.rate.to_bits() != rates.file.to_bits() || rate.longest.to_bits() != longest.to_bits() || rate.index > self.frames.len() {
				return None;
			}
			substeps = rate.step(&self.frames, |_| 1.0, timeline, start, now, cleared, longest, rates, true, |_, _, _, _| {});
			if rate.capped {
				return None;
			}
			rate.time = time;
			scan = Some(&*rate);
		}
		let frame_at = |t: f32| mount.sample(self, t);
		let mover = worked.track;
		let pushed = |t: f32| self.pushed(mover, t);
		let velocity_at = |t: f32| if pushed(t) { (Vec3::from(frame_at(t + 1.0 / 120.0).translation) - Vec3::from(frame_at(t - 1.0 / 120.0).translation)) * 60.0 } else { Vec3::ZERO };
		let size_at = |t: f32| -> Vec3 { mount.size_at(self, emitter, size_channel, t) };
		let sample_birth = |t: f32| -> (Affine3A, Vec3, Option<[Affine3A; 3]>) {
			if !historical && let TrailAnchor::Dynamic { track, inv, cframe } = anchor {
				let p0 = self.tracks[track].pose(t);
				let p1 = self.tracks[track].pose(t + 1.0 / 120.0);
				let p2 = self.tracks[track].pose(t - 1.0 / 120.0);
				let cf = (p0 * inv) * cframe;
				let vel = if !pushed(t) || affine_bits_eq(&p1, &p2) && cf.translation.is_finite() {
					Vec3::ZERO
				} else {
					let t1 = Vec3::from((p1 * inv).transform_point3a(cframe.translation));
					let t2 = Vec3::from((p2 * inv).transform_point3a(cframe.translation));
					(t1 - t2) * 60.0
				};
				(cf, vel, Some([p0, p1, p2]))
			} else {
				(frame_at(t), velocity_at(t), None)
			}
		};
		let is_dynamic = !historical && matches!(anchor, TrailAnchor::Dynamic { .. });
		let births = Arc::make_mut(&mut slot.births);
		let frames = &mut worked.frames;
		let poses = &mut worked.poses;
		debug_assert_eq!(births.len(), frames.len());
		debug_assert!(!is_dynamic || poses.len() == frames.len());
		// the bursts come since
		let emits = &timeline.emits;
		let ordinal = live.prior.get(&referent).map_or(0, |&(ordinal, _)| ordinal);
		// (a frame grown but not drawn brings bursts its history has not counted)
		let per_burst = u64::from(emitter.emit_count.unwrap_or(1));
		let told = self.timelines.get(&referent).map_or(&[][..], |timeline| &timeline.emits);
		while worked.bursts_before.len() <= emits.len() {
			let last = worked.bursts_before.len() - 1;
			worked.bursts_before.push(worked.bursts_before[last] + u64::from(told[last].count) * per_burst);
		}
		let mut new_bursts = false;
		while worked.burst_next < emits.len() && emits[worked.burst_next].at <= time + 1e-6 {
			let burst = worked.burst_next;
			worked.burst_next += 1;
			let (at, count) = (emits[burst].at, emits[burst].count);
			if at < cleared {
				continue;
			}
			let pt = timeline.particle_time(start, at);
			let spawned = timeline.spawn_time(start, at);
			let (cframe, velocity, birth_poses) = sample_birth(at);
			let size = size_at(at);
			// after the bursts before it, in front of the Rate births
			let made = worked.bursts_out.make(pt, count, emitter.emit_count);
			let (stream, before) = (Birth::BURST_STREAM + ((ordinal + burst as u64) << 20), worked.bursts_before[burst]);
			insert_all(births, worked.bursts, (0..made).map(|index| Birth { at, born: pt, spawned, cframe, velocity, spin: Vec3::ZERO, stream: stream + index, index: before + index, size, follow: None }));
			insert_all(frames, worked.bursts, std::iter::repeat_n(at, made as usize));
			if let Some(p) = birth_poses {
				insert_all(poses, worked.bursts, std::iter::repeat_n(p, made as usize));
			}
			worked.bursts += made as usize;
			new_bursts = true;
		}
		// those as old as any particle gets go, as working its history out again leaves them out: they only take room under
		// the cap on births
		let over = births.iter().take(worked.bursts).take_while(|birth| now - birth.born > LONGEST_LIFE).count();
		if over > 0 {
			births.drain(..over);
			frames.drain(..over);
			if is_dynamic {
				poses.drain(..over);
			}
			worked.bursts -= over;
			worked.gone += over;
		}
		if let Some(scan) = scan {
			let ring = worked.bursts;
			// the Rate births its scan let go of, and those it took since, as far as the cap leaves room
			let front = scan.live.front().map_or(u64::MAX, |birth| birth.stream);
			let mut dead = 0;
			while ring + dead < births.len() && births[ring + dead].stream < front {
				dead += 1;
			}
			if dead > 0 {
				births.drain(ring..ring + dead);
				frames.drain(ring..ring + dead);
				if is_dynamic {
					poses.drain(ring..ring + dead);
				}
			}
			let want = scan.live.len().min(4096usize.saturating_sub(worked.gone + ring));
			let have = births.len() - ring;
			if have > want {
				births.truncate(ring + want);
				frames.truncate(ring + want);
				if is_dynamic {
					poses.truncate(ring + want);
				}
			}
			let through = |frame: f32| worked.bursts_before[emits.partition_point(|emitted| emitted.at <= frame + 1e-6)];
			for birth in scan.live.range(have.min(want)..want) {
				let (cframe, velocity, birth_poses) = sample_birth(birth.frame);
				births.push_back(Birth {
					at: birth.frame,
					born: birth.pt,
					spawned: birth.cur_s,
					cframe,
					velocity,
					spin: Vec3::ZERO,
					stream: birth.stream,
					index: birth.stream - 1 + through(birth.frame),
					size: size_at(birth.frame),
					follow: None,
				});
				frames.push_back(birth.frame);
				if let Some(p) = birth_poses {
					poses.push_back(p);
				}
			}
			// a burst's place comes after the Rate spawns before it, all so far where the scan has not passed it
			if ring > 0 && (new_bursts || scan.stream != worked.stream) {
				for birth in births.range_mut(..ring) {
					let burst = (((birth.stream - (1 << 40)) >> 20) - ordinal) as usize;
					let index = birth.stream & ((1 << 20) - 1);
					birth.index = worked.bursts_before[burst] + index + scan.burst_rates.get(burst).copied().unwrap_or(scan.stream);
				}
			}
			worked.stream = scan.stream;
		}
		// where the take's new keys may have moved its part (and for Dynamic anchors, exact `(pose * inv) * cframe`
		// refresh over all living births using cached per-birth track poses)
		if is_dynamic && let TrailAnchor::Dynamic { track, inv, cframe } = anchor {
			let anchor_changed = !anchor.bits_eq(&worked.anchor);
			worked.anchor = anchor;
			if let Some(&from) = live.track_from.get(&track) {
				for range in [0..worked.bursts, worked.bursts..births.len()] {
					for index in range.rev() {
						let frame = frames[index];
						if frame + 1.0 / 120.0 < from {
							break;
						}
						let p0 = self.tracks[track].pose(frame);
						let p1 = self.tracks[track].pose(frame + 1.0 / 120.0);
						let p2 = self.tracks[track].pose(frame - 1.0 / 120.0);
						poses[index] = [p0, p1, p2];
						if !anchor_changed {
							let cf = (p0 * inv) * cframe;
							births[index].cframe = cf;
							births[index].velocity = if !pushed(frame) || affine_bits_eq(&p1, &p2) && cf.translation.is_finite() {
								Vec3::ZERO
							} else {
								let t1 = Vec3::from((p1 * inv).transform_point3a(cframe.translation));
								let t2 = Vec3::from((p2 * inv).transform_point3a(cframe.translation));
								(t1 - t2) * 60.0
							};
						}
					}
				}
			}
			if anchor_changed {
				for ((birth, &[p0, p1, p2]), &frame) in births.iter_mut().zip(poses.iter()).zip(frames.iter()) {
					let cf = (p0 * inv) * cframe;
					birth.cframe = cf;
					birth.velocity = if !pushed(frame) || affine_bits_eq(&p1, &p2) && cf.translation.is_finite() {
						Vec3::ZERO
					} else {
						let t1 = Vec3::from((p1 * inv).transform_point3a(cframe.translation));
						let t2 = Vec3::from((p2 * inv).transform_point3a(cframe.translation));
						(t1 - t2) * 60.0
					};
				}
			}
		} else if historical || worked.track.is_some() {
			// A new Motion key can change earlier interpolated poses. A discrete write
			// only changes births from its own frame on. Both runs are in frame order.
			worked.anchor = anchor;
			let from = mount.changed_from(self, live) - 1e-6;
			for range in [0..worked.bursts, worked.bursts..births.len()] {
				for index in range.rev() {
					let frame = frames[index];
					if frame + 1.0 / 120.0 < from {
						break;
					}
					births[index].cframe = frame_at(frame);
					births[index].velocity = velocity_at(frame);
					if self.parent_by_ref.contains_key(&referent) {
						births[index].size = size_at(frame);
					}
				}
			}
		}
		// its part's size given new states
		if let Some(index) = worked.size_index
			&& live.channels.contains(&index)
		{
			for (birth, &frame) in births.iter_mut().zip(frames.iter()) {
				birth.size = size_at(frame);
			}
		}
		// (its births' ages are the time on its clocks since they were born: the clocks move on, the births stay)
		let flights = self.flights(document, emitter, births, mount, mover, timeline, (now, spawn_now), Some(&mut slot.kept.flown));
		Some((substeps, (now, spawn_now), flights))
	}
}

/// Puts `new` in `list` at `at`, all at once: what is behind it moves once.
fn insert_all<T>(list: &mut VecDeque<T>, at: usize, new: impl Iterator<Item = T>) {
	let before = list.len();
	list.extend(new);
	let added = list.len() - before;
	list.make_contiguous()[at..].rotate_right(added);
}
