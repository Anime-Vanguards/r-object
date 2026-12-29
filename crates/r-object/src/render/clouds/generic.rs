//! Terrain Clouds' figures (clouds.wgsl) and the sun's dimming near the camera: a plain single-scattering march
//! fitted to Studio's pictures (docs/rendering.md "Clouds").

use super::{CpuVolume, CpuVolumes, Tuning, threshold, tuned};
use crate::scene::environment::Clouds;

/// The march's figures (clouds.wgsl), fitted together to the scene board's Studio recordings of Cover 0.6, 0.7 and 0.9 at
/// noon (`sky/clouds-*`, two takes each) on an install's volumes, and checked on the recordings of Cover 0.6 and 0.9 at
/// 17.8, which the fit never saw. Studio moves the detail along x from run to run and keeps the shape in place, so each
/// take had its own place for the detail; here it stays at 0. `sky` and `spread` come from overcast skies instead, where
/// a cloud shows its own light alone. The thresholds at Cover 0.3, 0.5 and 0.8 come from recordings of those Covers with
/// the rest held. r-object's own volumes ([`super::own`]) are ranked evenly, so the same thresholds cut a share of them that
/// rises with Cover too.
pub const TUNING: Tuning = Tuning {
	steps: 24.0,
	detail: 0.202,
	detail_scale: 0.307,
	jitter: 0.5,
	cutoff: 0.02,
	blend: 1.0,
	sun: 0.083,
	sky: 0.326,
	spread: 0.0305,
	shadow: 0.205,
	thresholds: [0.05, 0.28, 0.351, 0.474, 0.7, 0.773],
	extinction: 4.78,
	density_power: 1.0,
};

/// The layer as clouds.wgsl has it: studs a unit, the planet's radius and the shell round its centre
/// (in units), the shape volume's tile. Its proportions are measured ([`TUNING`]): against the height of its bottom,
/// the layer is a quarter as thick, the pattern repeats every 8.8 and the planet's radius is 340. Its size is our own
/// choice, the bottom 6,000 studs up.
const STUDS: f32 = 4000.0;
const PLANET: f32 = 510.0;
const BOTTOM: f32 = 511.5;
const TOP: f32 = 511.882;
const TILE: f32 = 13.16;
/// The share of the sun's light the clouds leave however thick they are (`cloud-sun-cover`: 0.50-0.52
/// of the light under any cloud thick enough, in Studio)
const FLOOR: f32 = 0.5;
/// The share of the cloud's depth that counts against the light on its way to the camera's place (the floor of
/// `sky/clouds-0.9-0.3-clock-12` loses 0.88 of what it loses under a full cover)
const CAST: f32 = 0.33;
/// Steps through the layer along the light
const STEPS: usize = 16;

/// The field at a point of the layer's space (x and z across in units, y the height through it), as
/// clouds.wgsl's `cloud_field` reads it at its finest level
fn field(volumes: &(CpuVolume, CpuVolume), p: glam::Vec3, tuning: &Tuning) -> f32 {
	let (shape, detail) = volumes;
	shape.sample(glam::Vec3::new(p.x / TILE, p.z / TILE, p.y)) + tuning.detail * (detail.sample(glam::Vec3::new(p.x, p.y * (TOP - BOTTOM), p.z) * tuning.detail_scale) * 2.0 - 1.0)
}

/// The share of the sun's (or moon's) light Terrain Clouds take off for a camera at `camera` (studs)
/// with the light coming from `towards`: the cloud the light's ray meets on its way through the layer
/// to the camera's place, by Beer-Lambert as the sky's march dims its own light, the light keeping at
/// least [`FLOOR`] of itself; 0 without clouds or volumes. It dims only what is near the camera
/// (shadow.wgsl `cloud_sun`).
pub fn sun_cover(volumes: &CpuVolumes, assets: &r_object_assets::Assets, camera: glam::Vec3, towards: glam::Vec3, clouds: Option<&Clouds>) -> f32 {
	let (Some(clouds), Some(towards)) = (clouds, towards.try_normalize()) else {
		return 0.0;
	};
	let Some(volumes) = volumes.get(assets) else {
		return 0.0;
	};
	let tuning = tuned();
	let threshold = threshold(clouds.cover);
	// thinning out as the camera nears the layer, as the sky's march does
	let below = (BOTTOM - PLANET) * STUDS;
	let density = clouds.density.clamp(0.0, 1.0).powf(tuning.density_power) * tuning.extinction * ((below - camera.y) / (0.25 * below)).clamp(0.0, 1.0);
	if density <= 0.0 {
		return 0.0;
	}
	// up through the layer towards the light, kept at least 0.3 off level
	let mut up = towards;
	up.y = up.y.max(0.3);
	let up = up.normalize();
	let origin = camera / STUDS + glam::Vec3::new(0.0, PLANET, 0.0);
	let b = up.dot(origin);
	let c = origin.dot(origin);
	let enter = (-b + (b * b - (c - BOTTOM * BOTTOM)).max(0.0).sqrt()).max(0.0);
	let leave = -b + (b * b - (c - TOP * TOP)).max(0.0).sqrt();
	let step = (leave - enter).max(0.0) / STEPS as f32;
	let mut depth = 0.0;
	for index in 0..STEPS {
		let point = origin + up * (enter + (index as f32 + 0.5) * step);
		let p = glam::Vec3::new(point.x, (point.length() - BOTTOM) / (TOP - BOTTOM), point.z);
		depth += (threshold - field(volumes, p, &tuning)).max(0.0) * step;
	}
	let through = (-density * 40.0 * depth * CAST).exp();
	(1.0 - FLOOR) * (1.0 - through)
}
