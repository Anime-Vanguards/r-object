// parity-page: measured-rules group="ParticleEmitters at one place"
//! Which of two effects at one place draws on top, against a Roblox client recorded with our own automation tool (studio-automation ties-1 of
//! 2026-12-25, graphics quality level 21, two takes with their views in opposite orders, every pair alike in all pictures): a Fire, Sparkles or a
//! Smoke beside a still square of a ParticleEmitter or beside one another, on one part of 0.05 studs, at most 24 emitters in view; and an
//! Explosion that goes off on such a square.

use super::vfx_docs_tests::constant;
use super::*;
use crate::scene::ParticleEmitter;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::particles::from_box;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{NumberRange, Vector2};

/// One of a pair, with its Size.
#[derive(Clone, Copy, Debug)]
enum Thing {
	Square(f32),
	Fire(f32),
	Sparkles,
	Smoke(f32),
	Explosion,
}
use Thing::{Explosion, Fire, Smoke, Sparkles, Square};

impl Thing {
	fn instance(self) -> InstanceBuilder {
		match self {
			Square(size) => InstanceBuilder::new("ParticleEmitter")
				.with_property("Size", constant(size))
				.with_property("Speed", NumberRange::new(0.0, 0.0))
				.with_property("Lifetime", NumberRange::new(20.0, 20.0))
				.with_property("SpreadAngle", Vector2::new(0.0, 0.0)),
			Fire(size) => InstanceBuilder::new("Fire").with_property("Size", size).with_property("Heat", 9.0f32),
			Sparkles => InstanceBuilder::new("Sparkles"),
			Smoke(size) => InstanceBuilder::new("Smoke").with_property("Size", size).with_property("RiseVelocity", 1.0f32),
			Explosion => InstanceBuilder::new("Explosion"),
		}
	}
}

/// The emitters of the two in the order they draw, seen from `eye`: whose they are (0 the one made first) and what they are called.
fn drawn(things: [Thing; 2], eye: Vec3) -> Vec<(usize, String)> {
	let mut model = ModelBuilder::new("Order");
	let holder = model.part(&PartSpec { size: Vec3::splat(0.05), transparency: 1.0, ..Default::default() });
	let made = things.map(|thing| Some(model.child(holder, thing.instance())));
	let mut emitters: Vec<ParticleEmitter> = crate::scene::extract::extract(&model.into_document()).particles;
	// (as `submit_views` sorts what lies at one depth: by `ParticleDraw::reach`, then in the order made)
	emitters.sort_by(|a, b| from_box(a.reach([]), eye).total_cmp(&from_box(b.reach([]), eye)));
	emitters.iter().map(|emitter| (usize::from(emitter.referent == made[1]), emitter.path.rsplit('#').next().unwrap_or_default().to_owned())).collect()
}

/// Which of a pair lies on top: the one made first, or the other.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Top {
	First,
	Second,
}
use Top::{First, Second};

/// How many degrees above its cells and how many studs off a view was, and its pairs: where they stood across and up the picture (studs),
/// the one made first, the other, and which lay on top.
type View = (f32, f32, &'static [(f32, f32, Thing, Thing, Top)]);

const VIEWS: [View; 8] = [
	(0.0, 60.0, &[
		(-21.0, 7.0, Square(0.5), Fire(3.0), Second), (-7.0, 7.0, Fire(3.0), Square(0.7), Second),
		(7.0, 7.0, Square(0.9), Fire(3.0), First), (21.0, 7.0, Fire(3.0), Square(1.0), First),
		(-21.0, -7.0, Square(1.1), Fire(3.0), First), (-7.0, -7.0, Fire(3.0), Square(1.25), First),
		(7.0, -7.0, Square(1.5), Fire(3.0), Second), (21.0, -7.0, Fire(3.0), Square(2.0), First),
	]),
	(0.0, 60.0, &[
		(-21.0, 7.0, Square(1.0), Fire(5.0), First), (-7.0, 7.0, Fire(5.0), Square(1.4), First),
		(7.0, 7.0, Square(1.7), Fire(5.0), Second), (21.0, 7.0, Fire(5.0), Square(1.85), First),
		(-21.0, -7.0, Square(2.0), Fire(5.0), Second), (-7.0, -7.0, Fire(5.0), Square(2.3), First),
		(7.0, -7.0, Square(2.7), Fire(5.0), Second), (21.0, -7.0, Fire(5.0), Square(3.5), First),
	]),
	(45.0, 60.0, &[
		(-22.5, 7.5, Square(1.0), Fire(5.0), First), (-7.5, 7.5, Fire(5.0), Square(2.0), Second),
		(7.5, 7.5, Square(3.0), Fire(5.0), First), (22.5, 7.5, Fire(5.0), Square(3.6), Second),
		(-22.5, -7.5, Square(4.6), Fire(5.0), First), (-7.5, -7.5, Fire(5.0), Square(5.5), Second),
		(7.5, -7.5, Square(6.6), Fire(5.0), First), (22.5, -7.5, Fire(5.0), Square(8.0), First),
	]),
	(0.0, 60.0, &[
		(-10.0, 10.0, Square(2.0), Fire(12.0), Second), (10.0, 10.0, Fire(12.0), Square(3.5), First),
		(-10.0, -10.0, Square(5.0), Fire(12.0), Second), (10.0, -10.0, Fire(12.0), Square(7.0), First),
	]),
	(0.0, 100.0, &[
		(-36.0, 12.0, Square(5.5), Sparkles, First), (-12.0, 12.0, Sparkles, Square(6.0), Second),
		(12.0, 12.0, Square(6.5), Sparkles, First), (36.0, 12.0, Sparkles, Square(7.0), Second),
		(-36.0, -12.0, Square(7.5), Sparkles, Second), (-12.0, -12.0, Sparkles, Square(8.0), First),
		(12.0, -12.0, Square(8.5), Sparkles, Second), (36.0, -12.0, Sparkles, Square(9.0), First),
	]),
	(0.0, 140.0, &[
		(-22.5, 22.5, Square(15.0), Smoke(5.0), First), (22.5, 22.5, Smoke(5.0), Square(17.0), Second),
		(-22.5, -22.5, Square(19.0), Smoke(5.0), First), (22.5, -22.5, Smoke(5.0), Square(21.0), Second),
	]),
	(45.0, 80.0, &[
		(-24.0, 12.0, Fire(12.0), Sparkles, Second), (0.0, 12.0, Sparkles, Fire(12.0), First),
		(24.0, 12.0, Fire(12.0), Smoke(5.0), First), (-24.0, -12.0, Smoke(5.0), Fire(12.0), Second),
		(0.0, -12.0, Sparkles, Smoke(5.0), First), (24.0, -12.0, Smoke(5.0), Sparkles, Second),
	]),
	(-45.0, 80.0, &[
		(-24.0, 12.0, Fire(12.0), Sparkles, First), (0.0, 12.0, Sparkles, Fire(12.0), Second),
		(24.0, 12.0, Fire(12.0), Smoke(5.0), First), (-24.0, -12.0, Smoke(5.0), Fire(12.0), Second),
		(0.0, -12.0, Sparkles, Smoke(5.0), First), (24.0, -12.0, Smoke(5.0), Sparkles, Second),
	]),
];

/// Each effect takes its place by the box nearest to the camera, as ParticleEmitters do, but by one of its own (scene/legacy.rs `reckon`). The
/// recording's 52 pairs all come out but one: a square of Size 0.5 beside a Fire of Size 3, where Roblox put the Fire on top, but the
/// square at Sizes 0.7, 0.9 and 1.1. All of these lie within a hair of the least box there is.
#[test]
fn effects_at_one_place_lie_over_and_under_one_another_as_recorded() {
	let mut off = Vec::new();
	for (tilt, distance, pairs) in VIEWS {
		let (sin, cos) = tilt.to_radians().sin_cos();
		for &(across, up, one, other, top) in pairs {
			let eye = Vec3::new(0.0, sin, cos) * distance - Vec3::X * across - Vec3::new(0.0, cos, -sin) * up;
			let order = drawn([one, other], eye);
			// (all of an effect's emitters lie on one side of the other thing)
			assert_eq!(order.windows(2).filter(|pair| pair[0].0 != pair[1].0).count(), 1, "{one:?} and {other:?} mix: {order:?}");
			let ours = if order.last().is_some_and(|last| last.0 == 1) { Second } else { First };
			if ours != top {
				off.push(format!("{one:?} and {other:?}"));
			}
		}
	}
	assert_eq!(off, ["Square(0.5) and Fire(3.0)"]);
}

/// An Explosion's layers go one by one: a square of any Size from 2 to 45 lies over its flash, its ring and the bright part of its fire, and
/// under its sparks and its smoke (10, 25 and 45 frames after it went off, seen level from 110 studs).
#[test]
fn an_explosions_smoke_and_sparks_lie_over_an_emitter_at_its_place_and_its_fire_under() {
	for size in [2.0, 4.0, 6.0, 9.0, 12.0, 18.0, 30.0, 45.0] {
		let order: Vec<String> = drawn([Square(size), Explosion], Vec3::new(0.0, 0.0, 110.0)).into_iter().map(|(whose, name)| if whose == 0 { "the square".to_owned() } else { name }).collect();
		assert_eq!(order, ["flash", "ring", "fireball", "the square", "sparks", "smoke"], "a square of Size {size}");
	}
}

/// A Fire's sparks lie over its flame from above as well as seen level (blue sparks and black flames, from 45 degrees up).
#[test]
fn a_fires_sparks_lie_over_its_flame_from_above() {
	for tilt in [0.0f32, 27.0, 45.0] {
		let eye = Vec3::new(0.0, tilt.to_radians().sin(), tilt.to_radians().cos()) * 60.0;
		let order: Vec<String> = drawn([Fire(5.0), Square(0.5)], eye).into_iter().filter(|(whose, _)| *whose == 0).map(|(_, name)| name).collect();
		assert_eq!(order, ["flame", "sparks"], "from {tilt} degrees above");
	}
}
