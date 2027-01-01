// parity-page: measured-rules group="Trails whose Lifetime changes"
//! How long the points of a Trail stay and how old they look once its Lifetime changed. Against an unmodified Studio, recorded through
//! its documented scripting API and screen captures on a play test's client (studio-public-api trail-lifetime/death.luau, Studio
//! 0.751.0.7511605): Trails that fade from Transparency 0 to 1 over their life, seen 1.2271 and 8.1770 s after their first step. Graphics
//! quality level 21, LightingStyle Soft, PrioritizeLightingQuality off; the Trails have LightInfluence 0 and stand before a flat grey wall.
//!
//! The script takes one step in each frame drawn, and holds each frame until a 60th of a second after the last. By `os.clock` all its steps
//! were a 60th apart (to 0.1 ms), so its step n is at (n - 1) / 60 s here. A label in each picture gives the `os.clock` of its own frame on
//! the same scale, and those are the two moments.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Ref;
use serde_json::json;

use super::vfx_docs_tests::play;
use crate::scene::Trail;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::playback::{Action, Motion, MotionKey, Playback};

/// A Trail that goes an eighth of a stud a step for 40 steps of a 60th of a second and rests then, seen `time` seconds after the first,
/// with the Lifetime it has at the start and the ones a script gives it at a step.
fn trail(lifetime: f32, changes: &[(usize, f32)], time: f32) -> Trail {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, ..Default::default() });
	let ends: [Ref; 2] = ["End0", "End1"].map(|name| model.child(holder, InstanceBuilder::new("Attachment").with_name(name)));
	let strip = model.child(holder, InstanceBuilder::new("Trail").with_name("Trail").with_property("Lifetime", lifetime).with_property("MinLength", 0.05f32));
	model.set(strip, "Attachment0", ends[0]);
	model.set(strip, "Attachment1", ends[1]);
	let at = |step: usize| (step - 1) as f32 / 60.0;
	let motion = [0.8, -0.8].into_iter().enumerate().map(|(end, up)| {
		let keys = (1..=40).map(|step| MotionKey { at: at(step), cframe: vec![step as f32 / 8.0, up, 0.0], easing: Some("Linear".into()), ..Default::default() });
		Motion { target: format!("Docs.Holder.End{end}"), keys: keys.collect(), ..Default::default() }
	});
	let actions = changes.iter().map(|&(step, lifetime)| Action { at: at(step), target: "Docs.Holder.Trail".into(), set: [("Lifetime".to_string(), json!(lifetime))].into_iter().collect(), ..Default::default() });
	let playback = Playback { time, frames: Some((1..=600).map(at).collect()), motion: motion.collect(), actions: actions.collect(), ..Default::default() };
	play(&mut model.into_document(), playback).trails.remove(0)
}

/// How much of its life a trail's segment from `step` to the next has behind it, halfway along; all of it where there is none.
fn used(trail: &Trail, step: usize) -> f32 {
	let life = |step: usize| trail.points.iter().find(|point| (point.position0.x - step as f32 / 8.0).abs() < 1e-3).map(|point| (trail.time - point.time) / trail.lifetime);
	life(step).zip(life(step + 1)).map_or(1.0, |(a, b)| (a + b) / 2.0)
}

/// A point has a time left, which a shorter Lifetime cuts and a longer one leaves, and looks as old as the share of today's Lifetime
/// that this isn't.
#[test]
fn a_trail_s_points_keep_the_time_they_have_left_when_its_lifetime_changes() {
	const STEPS: [usize; 5] = [4, 18, 24, 34, 38];
	// the Lifetime at the start, what it is set to at which step, and the life each segment has behind it in Studio. Read from its grey, by
	// the greys the three Trails of an unchanged Lifetime have in seven other pictures with the same label, from three play tests. (One grey
	// stands for up to 0.0152 of a life there, and reads as the middle of it: more digits than these say nothing.)
	type Seen = (f32, &'static [(usize, f32)], [[f32; 5]; 2]);
	#[rustfmt::skip]
	let trails: [Seen; 15] = [
		(6.0, &[], [[0.1970, 0.1558, 0.1436, 0.1065, 0.1065], [1.0; 5]]),
		(9.0, &[], [[0.1310, 0.1065, 0.0946, 0.0703, 0.0703], [0.9032, 0.8792, 0.8644, 0.8459, 0.8402]]),
		(20.0, &[], [[0.0529, 0.0410, 0.0410, 0.0320, 0.0320], [0.4027, 0.3960, 0.3890, 0.3814, 0.3814]]),
		(6.0, &[(20, 20.0)], [[0.7607, 0.7510, 0.0410, 0.0320, 0.0320], [1.0, 1.0, 0.3890, 0.3814, 0.3814]]),
		(6.0, &[(20, 9.0)], [[0.4642, 0.4369, 0.0946, 0.0703, 0.0703], [1.0, 1.0, 0.8644, 0.8459, 0.8407]]),
		(9.0, &[(20, 6.0)], [[0.1558, 0.1558, 0.1436, 0.1065, 0.1065], [1.0; 5]]),
		(20.0, &[(20, 6.0)], [[0.1558, 0.1558, 0.1436, 0.1065, 0.1065], [1.0; 5]]),
		(20.0, &[(20, 6.0), (21, 20.0)], [[0.7470, 0.7470, 0.0410, 0.0320, 0.0320], [1.0, 1.0, 0.3890, 0.3814, 0.3814]]),
		(20.0, &[(20, 6.0), (30, 20.0)], [[0.7470, 0.7470, 0.7438, 0.0320, 0.0320], [1.0, 1.0, 1.0, 0.3814, 0.3814]]),
		(6.0, &[(40, 20.0)], [[0.7607, 0.7470, 0.7438, 0.7329, 0.7329], [1.0; 5]]),
		(9.0, &[(10, 6.0), (30, 9.0)], [[0.4505, 0.4369, 0.4232, 0.0703, 0.0703], [1.0, 1.0, 1.0, 0.8476, 0.8422]]),
		(6.0, &[(10, 9.0), (20, 20.0)], [[0.7607, 0.5982, 0.0410, 0.0320, 0.0320], [1.0, 0.9437, 0.3890, 0.3814, 0.3814]]),
		(20.0, &[(10, 9.0), (20, 6.0), (30, 20.0)], [[0.7470, 0.7470, 0.7438, 0.0320, 0.0320], [1.0, 1.0, 1.0, 0.3814, 0.3814]]),
		(6.0, &[(20, 20.0), (21, 6.0)], [[0.1970, 0.1558, 0.1436, 0.1065, 0.1065], [1.0; 5]]),
		(6.0, &[(2, 20.0)], [[0.0529, 0.0410, 0.0410, 0.0320, 0.0320], [0.4027, 0.3960, 0.3890, 0.3814, 0.3814]]),
	];
	let mut wrong = Vec::new();
	for (lifetime, changes, seen) in trails {
		for (time, seen) in [1.2271, 8.1770].into_iter().zip(seen) {
			let trail = trail(lifetime, changes, time);
			let drawn = STEPS.map(|step| used(&trail, step));
			// (the furthest is 0.0061 from what is read)
			if drawn.iter().zip(seen).any(|(drawn, seen)| (drawn - seen).abs() > 0.0062 || (*drawn >= 1.0) != (seen >= 1.0)) {
				wrong.push(format!("{lifetime}, {changes:?} at {time} s: {drawn:.4?} instead of {seen:.4?}"));
			}
		}
	}
	assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
