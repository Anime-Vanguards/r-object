//! What the crate `scene` has of `render::environment`, which itself is in `draw`

use glam::Vec3;

/// Direction towards the sun for a clock time and latitude, as `Lighting:GetSunDirection()` returns
/// it: the sun circles the Z axis, its circle tilted by the latitude less the season's 23.5 degrees. The clock moves the season
/// on too, as its part of a day in half a year of 182.6282 days (so 23.4967 degrees at 23:30).
/// The clock counts in whole seconds, as Lighting cuts a ClockTime. From there the order of the 32-bit steps is the client's: it gives
/// all 188 directions recorded in a Roblox 0.751 client (studio-automation ro-sky-1224, 14 latitudes) to the last bit, where the
/// order before gave 38. A corner in a shadow map can turn on that bit.
// Keep one evaluation path: folding a constant hour's sine at a call site can round
// differently from the same clock time passed to direct_light at run time.
#[inline(never)]
pub fn sun_direction(clock_time: f32, latitude_degrees: f32) -> Vec3 {
	use std::f32::consts::{PI, TAU};
	// (an hour in 32 bits is up to 0.0035 seconds off the whole second it stands for)
	let seconds = (f64::from(clock_time) * 3_600.0 + 0.005).floor();
	let season = 23.5_f64.to_radians() * (seconds / 86_400.0 / 182.6282 * std::f64::consts::PI).cos();
	let tilt = (season - f64::from(latitude_degrees * PI / 180.0)) as f32;
	let hour = TAU * seconds as f32 / 86_400.0;
	let (x, y) = (hour.sin(), -hour.cos());
	// The circle tilts about the line in it square to the sun: a rotation matrix from that axis, one long, and the tilt.
	let one_long = 1.0 / (y * y + x * x).sqrt();
	let (axis_x, axis_y) = (-y * one_long, x * one_long);
	let (sin, cos) = (tilt.sin(), tilt.cos());
	let rest = 1.0 - cos;
	let across = axis_x * axis_y * rest;
	Vec3::new(
		(axis_x * axis_x * rest + cos) * x + across * y,
		across * x + (axis_y * axis_y * rest + cos) * y,
		-(axis_y * sin) * x + axis_x * sin * y,
	)
}

/// `Lighting:GetMoonDirection()`: the sun's direction mirrored in X and Y.
pub fn moon_direction(clock_time: f32, latitude_degrees: f32) -> Vec3 {
	moon_from_sun(sun_direction(clock_time, latitude_degrees))
}

#[doc(hidden)]
pub fn moon_from_sun(sun: Vec3) -> Vec3 {
	Vec3::new(-sun.x, -sun.y, sun.z)
}
