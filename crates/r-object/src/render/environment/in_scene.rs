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
	let (hour, tilt) = hour_and_tilt(clock_time, latitude_degrees);
	let (x, y) = (hour.sin(), -hour.cos());
	let one_long = 1.0 / (y * y + x * x).sqrt();
	tilted((x, y), (-y * one_long, x * one_long), tilt)
}

/// `Lighting:GetMoonDirection()`: across from the sun on its circle. It is no exact mirror of it: half a turn is added to the hour in 32
/// bits, and the line the circle tilts about isn't made one long first. That gives all 188 directions recorded beside the sun's to the
/// last bit; the sun's mirrored in X and Y gives none, up to 3.3e-7 off.
#[inline(never)]
pub fn moon_direction(clock_time: f32, latitude_degrees: f32) -> Vec3 {
	let (hour, tilt) = hour_and_tilt(clock_time, latitude_degrees);
	let hour = hour + std::f32::consts::PI;
	let (x, y) = (hour.sin(), -hour.cos());
	tilted((x, y), (-y, x), tilt)
}

/// How far the clock has turned the sun from midnight, and the season less the latitude, both in radians.
fn hour_and_tilt(clock_time: f32, latitude_degrees: f32) -> (f32, f32) {
	use std::f32::consts::{PI, TAU};
	// (an hour in 32 bits lies up to 0.0035 seconds beside the whole second it stands for, one added up from a TimeOfDay up to 0.0067,
	// and one that a recorded playback holds in five decimals up to 0.0233)
	let seconds = (f64::from(clock_time) * 3_600.0 + 0.025).floor();
	let season = 23.5_f64.to_radians() * (seconds / 86_400.0 / 182.6282 * std::f64::consts::PI).cos();
	(TAU * seconds as f32 / 86_400.0, (season - f64::from(latitude_degrees * PI / 180.0)) as f32)
}

/// A place on the circle round the Z axis with the circle tilted about the line in it square to that place: the rotation matrix of
/// that axis and the tilt, times the place.
fn tilted((x, y): (f32, f32), (axis_x, axis_y): (f32, f32), tilt: f32) -> Vec3 {
	let (sin, cos) = (tilt.sin(), tilt.cos());
	let rest = 1.0 - cos;
	let across = axis_x * axis_y * rest;
	Vec3::new(
		(axis_x * axis_x * rest + cos) * x + across * y,
		across * x + (axis_y * axis_y * rest + cos) * y,
		-(axis_y * sin) * x + axis_x * sin * y,
	)
}

/// A plain sky's radiance at a direction's `height` (its y, 1 straight up): from `horizon` to `zenith` above it and to `ground`
/// below it.
pub fn gradient(height: f32, zenith: Vec3, horizon: Vec3, ground: Vec3) -> Vec3 {
	if height >= 0.0 { horizon.lerp(zenith, height.powf(0.6)) } else { horizon.lerp(ground, (-height).powf(0.4)) }
}
