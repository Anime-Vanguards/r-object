//! What the crate `scene` has of `scene::legacy`, which itself is in `extract`

use glam::Vec3;
use rbx_dom_weak::Instance;

use crate::scene::props;

/// How long a puff of a Smoke lives, in seconds.
#[doc(hidden)]
pub const SMOKE_LIFE: f32 = 5.0;

/// Whether this system of a ForceField (its emitter's path ends in its name) is one of the shield's discs, not a ring or a star.
#[doc(hidden)]
pub fn is_shield_disc(path: &str) -> bool {
	["#fringe", "#rim", "#glow", "#inner"].iter().any(|name| path.ends_with(name))
}

/// Fire's flames and sparks leave at this many studs a second and rise at this many a second² at Size 5
/// and Heat 9 (`fire_motion`).
#[doc(hidden)]
pub const FIRE_SPEED: f32 = 0.0894 * 9.0 + 0.0069 * 25.0;
#[doc(hidden)]
pub const FIRE_RISE: f32 = 0.28 * 9.0 + 0.008 * 25.0;

/// A Fire's speed and rise for its Size and Heat, as shares of the reference's: 0.0894 Heat + 0.0069 Size² studs a
/// second and 0.28 Heat + 0.008 Size² a second². Heat's share goes down where Heat is negative ("negative values are in the
/// downward (-Y) direction", create.roblox.com/docs/reference/engine/classes/Fire#Heat), Size's always up: in recording
/// live-1 of 2026-12-24 (studio-automation, Studio 0.751, 10 or 15 Fires a picture) flames 0.7 to 0.8 s old at Size 2,
/// 5 and 10 are 1.08, 0.92 and 0.69 studs under the Fire at Heat -9 and 0.02, 0.17 and 0.66 over it at Heat 0. This
/// gives every flame's height at Heat -9, 0, 9 and 25 within 0.11 studs.
#[doc(hidden)]
pub fn fire_motion(size: f32, heat: f32) -> (f32, f32) {
	((0.0894 * heat + 0.0069 * size * size) / FIRE_SPEED, (0.28 * heat + 0.008 * size * size) / FIRE_RISE)
}

/// A Fire's Size as it draws it.
#[doc(hidden)]
pub fn fire_size(instance: &Instance) -> f32 {
	props::f32(instance, "Size", 5.0).clamp(2.0, 30.0)
}

/// A Smoke's.
#[doc(hidden)]
pub fn smoke_size(instance: &Instance) -> f32 {
	props::f32(instance, "Size", 1.0).clamp(0.1, 100.0)
}

/// The most a Smoke's puffs of this Size grow to.
#[doc(hidden)]
pub fn smoke_most(size: f32) -> f32 {
	size + 2.0 * SMOKE_LIFE
}

/// How large an effect's quads are, and how fast its particles go and rise, as shares of its class's reference.
#[doc(hidden)]
pub fn shares(instance: &Instance) -> (f32, f32, f32) {
	match instance.class.as_str() {
		// Size scales the particles and where they leave from; Heat and Size their speed and rise (`fire_motion`)
		"Fire" => {
			let size = fire_size(instance);
			let (speed, rise) = fire_motion(size, props::f32(instance, "Heat", 9.0).clamp(-25.0, 25.0));
			(size / 5.0, speed, rise)
		}
		// RiseVelocity is the puffs' speed (`smoke_system`)
		"Smoke" => (1.0, props::f32(instance, "RiseVelocity", 1.0).clamp(-25.0, 25.0), 0.0),
		_ => (1.0, 1.0, 1.0),
	}
}

/// The properties of a Fire or a Smoke by which its particles go another way ([`Reference::sent`]).
#[doc(hidden)]
pub const SENT_BY: [&str; 3] = ["Size", "Heat", "RiseVelocity"];

/// What the way of a legacy system's particles is made of, at its class's reference.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct Reference {
	/// Speed's Max, and the largest its quads get
	pub speed: f32,
	pub largest: f32,
	/// Studs per second² along the emitter's up axis
	pub rise: f32,
	/// The box they leave from
	pub spawn: Vec3,
}

impl Reference {
	/// As its effect's `instance` is set.
	#[doc(hidden)]
	pub fn sent(&self, instance: &Instance) -> Self {
		let (scale, speed, rise) = shares(instance);
		let largest = if instance.class == "Smoke" { smoke_most(smoke_size(instance)) } else { self.largest * scale };
		Self { speed: self.speed * speed, largest, rise: self.rise * rise, spawn: self.spawn * scale }
	}
}

/// The systems of an effect that lasts until it is switched off: of each its name, its particles a second and the longest one lives.
#[doc(hidden)]
pub fn lasting(class: &str) -> &'static [(&'static str, f32, f32)] {
	match class {
		"Fire" => &[("flame", 60.0, 1.5), ("sparks", 60.0, 2.6)],
		"Sparkles" => &[("stars", 30.0, 1.333), ("cores", 30.0, 1.333)],
		"Smoke" => &[("puffs", 7.0, SMOKE_LIFE)],
		_ => &[],
	}
}
