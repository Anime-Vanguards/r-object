//! How an emitter's particles have come along since its Acceleration, Drag or LockedToPart changed ([`super::Resolved::flights`]),
//! and what a live scene keeps of it from frame to frame: what lies longer ago than the longest life is folded once
//! ([`Flown::fold`]) and the sets it was worked out from are forgotten ([`super::live::Needs::born`]), so an emitter whose
//! clock stands still at TimeScale 0, or that is out of view, holds no more however long that lasts.

use std::collections::{HashMap, VecDeque};

use glam::{Affine3A, Vec3};

use super::Birth;
use crate::render::particles::in_scene::Flight;

/// What moves an emitter's particles: its Acceleration, Drag and LockedToPart.
pub(super) type Forces = (Vec3, f32, bool);

/// From when on an emitter had its `forces`: `from` the frame before the one of the `set` that gave them, at `time` on its clock.
#[derive(Clone, Copy)]
pub(super) struct Run {
	pub(super) from: f32,
	pub(super) set: f32,
	pub(super) time: f32,
	pub(super) forces: Forces,
	/// LockedToPart in the step before: what those emitted at `from` left with
	pub(super) locked_before: bool,
}

/// Where an emitter was, and when physics took the part it was on then, by the moment's bits.
pub(super) type Places = HashMap<u32, (Affine3A, f32)>;

/// Those emitted in one frame: the frame, the emitter's clock at it and where it was.
pub(super) type Born = (f32, f32, Affine3A);

/// The frames `births` were emitted in, of those that are `out`, the latest first.
pub(super) fn born_in(births: &VecDeque<Birth>, out: impl Fn(&Birth) -> bool) -> Vec<Born> {
	let mut born: Vec<Born> = Vec::new();
	let mut seen = None;
	for birth in births {
		if seen.replace(birth.at) != Some(birth.at) && out(birth) {
			born.push((birth.at, birth.born, birth.cframe));
		}
	}
	born.sort_by(|a, b| b.0.total_cmp(&a.0));
	born.dedup_by_key(|birth| birth.0);
	born
}

/// The flights through the `runs` until a moment (`until`, and the emitter's clock then) of those `born` in them, the latest first as
/// they are; and the flight through all of the runs, where `through` asks for it.
pub(super) fn legs(runs: &[Run], (mut until, mut until_time): (f32, f32), born: &[Born], through: bool, wind: Vec3, place: &mut impl FnMut(f32) -> (Affine3A, f32)) -> (Vec<(f32, Flight)>, Flight) {
	let mut born = born.iter().copied().peekable();
	let mut flights = Vec::new();
	// back from the end, a run at a time: what comes after it, for all that were out then
	let mut after = Flight::NONE;
	for run in runs.iter().rev() {
		if born.peek().is_none() && !through {
			break;
		}
		let (acceleration, drag, locked) = run.forces;
		let wind = if drag > 0.0 { wind } else { Vec3::ZERO };
		// (`born`: the place of those emitted at `at`)
		let mut piece = |at: f32, time: f32, born: Option<Affine3A>| {
			let seconds = (f64::from(until_time) - f64::from(time)).max(0.0);
			if !locked {
				return Flight::under(acceleration, drag, wind, seconds);
			}
			let frame = born.unwrap_or_else(|| place(at).0);
			let flight = Flight::under(frame.transform_vector3(acceleration), drag, wind, seconds);
			// once physics moves the part they are on at a piece's end its particles stay behind ([`super::Motion::physics_from`])
			let physics = place(until).1;
			if at >= physics { flight } else { flight.carried(place(until.min(physics)).0.as_daffine3() * frame.as_daffine3().inverse()) }
		};
		while let Some((at, time, frame)) = born.next_if(|birth| birth.0 >= run.from - 1e-6) {
			let mut flight = piece(at, time, Some(frame)).then(&after);
			// (what is set in the frame after, whose step starts at `at`, came too late for its velocity)
			flight.locked = if run.from < at - 1e-6 { locked } else { run.locked_before };
			flights.push((at, flight));
		}
		if born.peek().is_none() && !through {
			break;
		}
		after = piece(run.from, run.time, None).then(&after);
		(until, until_time) = (run.from, run.time);
	}
	(flights, after)
}

/// What a live scene keeps of an emitter's flights.
#[derive(Default)]
pub(super) struct Flown {
	/// Where it was at the changes, as drawn last: longer ago than the longest life, or up to the cut, it stays so, the sets from
	/// then being forgotten
	pub(super) places: Places,
	/// The flights up to the cut of those emitted before it, by their frame's bits
	pub(super) folded: HashMap<u32, Flight>,
	/// The run that starts at the cut. What was set up to its set is not read again
	pub(super) cut: Option<Run>,
	/// The runs drawn last, from the cut on
	pub(super) runs: Vec<Run>,
	pub(super) wind: Vec3,
}

impl Flown {
	/// Folds the first `count` of the `runs`, for those `born` in them (the latest first) and those folded before.
	pub(super) fn fold(folded: &mut HashMap<u32, Flight>, runs: &mut Vec<Run>, count: usize, born: &[Born], wind: Vec3, place: &mut impl FnMut(f32) -> (Affine3A, f32)) {
		let (first, cut) = (runs[0].from, runs[count]);
		let from = born.partition_point(|birth| birth.0 >= cut.from - 1e-6);
		let to = born.partition_point(|birth| birth.0 >= first - 1e-6);
		let (flights, whole) = legs(&runs[..count], (cut.from, cut.time), &born[from..to], !folded.is_empty(), wind, place);
		for flight in folded.values_mut() {
			*flight = flight.then(&whole);
		}
		folded.extend(flights.into_iter().map(|(at, flight)| (at.to_bits(), flight)));
		runs.drain(..count);
	}

	/// Its emitter is not drawn any more, and what is set meanwhile may be forgotten before it is again: all up to the last change
	/// drawn is folded.
	pub(super) fn park(&mut self, births: &VecDeque<Birth>) {
		let Some(last) = self.runs.len().checked_sub(1) else { return };
		if last > 0 {
			let places = &self.places;
			let mut place = |at: f32| places.get(&at.to_bits()).copied().unwrap_or((Affine3A::IDENTITY, f32::INFINITY));
			Self::fold(&mut self.folded, &mut self.runs, last, &born_in(births, |_| true), self.wind, &mut place);
		}
		self.cut = self.runs.pop();
	}
}
