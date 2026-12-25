//! What the crate `scene` has of `render::environment`, which itself is in `draw`

use glam::Vec3;

/// Direction towards the sun for a clock time and latitude, as `Lighting:GetSunDirection()` returns
/// it: the sun circles the Z axis, its circle tilted by the latitude less the season's 23.5 degrees. The clock moves the season
/// on too, as its part of a day in half a year of 182.6282 days (so 23.4967 degrees at 23:30), within 7e-7 of the direction a
/// Roblox 0.751 client returns at 121 hours and latitudes (studio-automation ro-sky-1224); 5.5e-5 without it.
/// The hour is counted in seconds from midnight and rounded to 32 bits at each step: the client's X at noon, -3.0948e-7 at latitude 41.733, is what
/// that order leaves. Of 184 recorded directions 38 are the client's to the last bit and all are 8e-8 off (rms); counted from noon none were, 1.7e-7 off, which
/// moved the shadow map's texels by a tenth of one at 50,000 studs.
// Keep one evaluation path: folding a constant hour's sine at a call site can round
// differently from the same clock time passed to direct_light at run time.
#[inline(never)]
pub fn sun_direction(clock_time: f32, latitude_degrees: f32) -> Vec3 {
	let hour_angle = f64::from(std::f32::consts::TAU * (clock_time * 3_600.0) / 86_400.0);
	let season = 23.5 * (clock_time / 24.0 / 182.6282 * std::f32::consts::PI).cos();
	let tilt = f64::from((latitude_degrees - season).to_radians());
	let circle = tilt.cos() as f32;
	Vec3::new(hour_angle.sin() as f32 * circle, -(hour_angle.cos() as f32) * circle, tilt.sin() as f32)
}

/// `Lighting:GetMoonDirection()`: the sun's direction mirrored in X and Y.
pub fn moon_direction(clock_time: f32, latitude_degrees: f32) -> Vec3 {
	moon_from_sun(sun_direction(clock_time, latitude_degrees))
}

#[doc(hidden)]
pub fn moon_from_sun(sun: Vec3) -> Vec3 {
	Vec3::new(-sun.x, -sun.y, sun.z)
}
