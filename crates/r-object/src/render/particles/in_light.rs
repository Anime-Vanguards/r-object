//! What the crate `light` has of `render::particles`, which itself is in `effects`

use glam::{Mat4, Vec3};
use std::sync::Arc;
use super::super::resources::TextureUse;
use super::super::in_light::{LightData, view_planes};
use super::super::voxel_field;

/// One particle of a snapshot.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
	pub position: Vec3,
	pub velocity: Vec3,
	pub age: f32,
	/// The Lifetime it was born with.
	pub lifetime: f32,
	/// Side of the square, studs, and Squash.
	pub size: f32,
	pub squash: f32,
	/// Degrees, clockwise on screen.
	pub rotation: f32,
	/// sRGB.
	pub color: Vec3,
	pub opacity: f32,
	/// Flipbook frame, the next one and the blend towards it.
	pub frames: (u32, u32, f32),
	/// Emitted by Rate, not by Emit (`quads` thins those far off).
	pub rate: bool,
	/// Its emission's stream (Rate's count up from 1, bursts from 2^40): which particle it is from frame
	/// to frame, whatever dies around it (`quads` thins by it).
	pub stream: u64,
}

/// Precomputed camera-independent per-emitter summaries so `encode` never scans all particles.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct EmitterSummary {
	/// Tight AABB of particle center positions alone (before `follow_offset`).
	pub pos_bounds: Option<(Vec3, Vec3)>,
	/// Maximum corner reach `size * (1 + |squash|) * sqrt(2)` across particles.
	pub corner_reach: f32,
	/// Maximum particle `size` across particles.
	pub max_size: f32,
	/// `ParticleEmitter::reach` with these particles alive: what orders emitters at one distance, and what must lie behind opaque parts
	/// for one with a ZOffset not to be drawn.
	pub reach: (Vec3, Vec3),
	/// Whether any particle is a burst (`!particle.rate`).
	pub has_non_rate: bool,
	/// How many are out, Rate's and bursts', also past what an emitter draws (`particles::out_now`).
	pub out: [usize; 2],
}

/// Precomputed camera-independent CPU IEEE-754 trig/fade/velocity data per particle so
/// `encode: particles` does zero trig/pow/sqrt while remaining bit-identical to the reference path.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct PrecomputedParticle {
	#[doc(hidden)]
	pub vel_norm: Vec3,
	#[doc(hidden)]
	pub sin_r: f32,
	#[doc(hidden)]
	pub cos_r: f32,
	#[doc(hidden)]
	pub stretch: f32,
	#[doc(hidden)]
	pub vel_ok: bool,
}

/// Every emitter's particles (camera-independent) and texture bind group.
pub struct PreparedParticles {
	#[doc(hidden)]
	pub particles: Vec<Vec<Particle>>,
	#[doc(hidden)]
	pub pre: Vec<Vec<PrecomputedParticle>>,
	#[doc(hidden)]
	pub groups: Vec<ParticleGroup>,
	#[doc(hidden)]
	pub summaries: Vec<EmitterSummary>,
	#[doc(hidden)]
	pub drawn_count: usize,
}

/// How many texels across and down a particle's light is worked out at (particle.wgsl `carried_light`).
#[doc(hidden)]
pub const LIGHT_TEXELS: usize = 8;

/// How many light pictures a row of their texture holds at most, and how many a view draws: 2,048 texels across and down, as many as the smallest
/// GPUs take, 16 MB. The lit particles after those read their light at each pixel.
#[doc(hidden)]
pub const PICTURES_ACROSS: usize = 256;
const MOST_PICTURES: usize = PICTURES_ACROSS * PICTURES_ACROSS;

/// Where a lit particle's corners take their light, round from the first (particle.wgsl `vs_light_picture`).
#[doc(hidden)]
pub type LightPicture = [[f32; 4]; 4];

/// What the light of a particle with `corners` (the first two above the others), seen from `eye`, is read by at each of them (particle.wgsl
/// `carried_light`): its place in a picture of its own, added to `pictures`, or where to read the light itself once those are full.
#[doc(hidden)]
pub fn carried(corners: &[Vec3; 4], eye: Vec3, pictures: &mut Vec<LightPicture>) -> [[f32; 4]; 4] {
	let texels = LIGHT_TEXELS as f32;
	// a client works out where the corners take their light, 6 studs nearer to the eye (light-particle-field), and goes in straight lines
	// between, over two triangles that meet from the first corner to the third
	let [first, second, fourth, third] = corners.map(|corner| corner + (eye - corner).normalize_or_zero() * voxel_field::PARTICLE_READ);
	// the outermost texels' middles are at the edges
	let (near, far) = (0.5 / texels, 1.0 - 0.5 / texels);
	if pictures.len() < MOST_PICTURES {
		let index = pictures.len() as f32;
		pictures.push([first, second, third, fourth].map(|corner| corner.extend(0.0).to_array()));
		return [(near, near), (far, near), (near, far), (far, far)].map(|(x, y)| [x * texels, y * texels, index, 1.0]);
	}
	let (above, below) = (|x: f32, y: f32| first + (second - first) * x + (third - second) * y, |x: f32, y: f32| first + (third - fourth) * x + (fourth - first) * y);
	[above(near, near), above(far, near), below(near, far), above(far, far)].map(|place| place.extend(0.0).to_array())
}

/// How many lights out of a view its particles take light from at most, the nearest ones: each can have the voxels round it worked out
/// (`voxel_field::visibility`).
const MOST_ASIDE: usize = 64;

/// Those of `lights` that the view doesn't have as its `own` (their places) and whose voxels reach where the particles of `pictures` take their
/// light, the nearest to the camera at `stand` first. A light that reaches a place in the view is one of its own, so only a picture that sticks out of
/// the view (`view_projection`) can take light from others: up to PARTICLE_READ nearer to the eye than its particle, it can lie beside or behind it.
#[doc(hidden)]
pub fn lights_aside(pictures: &[LightPicture], lights: &[LightData], own: &[usize], stand: Vec3, view_projection: Mat4) -> Vec<LightData> {
	if own.len() == lights.len() {
		return Vec::new();
	}
	let planes = view_planes(view_projection);
	let out = |corner: &[f32; 4]| planes.iter().any(|plane| plane.truncate().dot(Vec3::from_slice(corner)) + plane.w < 0.0);
	let sticking_out = pictures.iter().filter(|picture| picture.iter().any(out)).flatten().map(|corner| Vec3::from_slice(corner));
	let Some((low, high)) = voxel_field::bounds(sticking_out, 0.0) else { return Vec::new() };
	let (low, high) = (low.max(stand - voxel_field::LIGHT_REACH), high.min(stand + voxel_field::LIGHT_REACH));
	let mut left = vec![true; lights.len()];
	for &place in own {
		left[place] = false;
	}
	let mut aside: Vec<(f32, LightData)> = lights
		.iter()
		.zip(left)
		.filter_map(|(light, left)| {
			let (centre, reach) = light.voxel_reach();
			(left && (centre + reach).cmpge(low).all() && (centre - reach).cmple(high).all()).then(|| (centre.distance(stand) - reach, *light))
		})
		.collect();
	aside.sort_by(|a, b| a.0.total_cmp(&b.0));
	aside.truncate(MOST_ASIDE);
	aside.into_iter().map(|(_, light)| light).collect()
}

impl PreparedParticles {
	/// Precomputed summary for one emitter.
	#[doc(hidden)]
	pub fn summary(&self, emitter: usize) -> Option<&EmitterSummary> {
		self.summaries.get(emitter)
	}

	/// Texture bind group for one emitter.
	#[doc(hidden)]
	pub fn group(&self, emitter: usize) -> &wgpu::BindGroup {
		self.groups[emitter].group.as_ref()
	}

	/// How many particles draw (any opacity).
	#[doc(hidden)]
	pub fn drawn(&self) -> usize {
		self.drawn_count
	}

	/// The box the live particles fill at this moment (each a square of its size round its place).
	#[doc(hidden)]
	pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
		self.particles.iter().flatten().filter(|particle| particle.opacity > 0.0).fold(None, |bounds, particle| {
			let half = Vec3::splat(particle.size.max(0.0) * 0.5);
			let (low, high) = (particle.position - half, particle.position + half);
			Some(bounds.map_or((low, high), |(min, max): (Vec3, Vec3)| (min.min(low), max.max(high))))
		})
	}
}

/// An emitter's texture bind group and what of it loaded.
#[derive(Clone)]
#[doc(hidden)]
pub struct ParticleGroup {
	pub group: Arc<wgpu::BindGroup>,
	/// Its texture loaded: one that did not draws no particle.
	pub texture: bool,
	/// Its texture's width and height, none for one that did not load or stands in for another.
	pub texture_size: Option<(u32, u32)>,
	/// Which of its layers draw.
	pub layers: LayersLoaded,
	/// Why its texture or a layer of it is not drawn, or is drawn from a stand-in, each by what it was loaded as: a
	/// render reports each once, with the first emitter it is met on, and keeps them here for every emitter of the
	/// group (the live fast path's cached entries, live_gpu::FastEffectBindings).
	pub reasons: Arc<[(LoadedAs, String)]>,
}

/// What a particle texture was loaded as: an emitter's own by its key (None), a layer's by its key and use.
#[doc(hidden)]
pub type LoadedAs = (Option<TextureUse>, String);

/// Whether an emitter's detail and warp did not fail to load (true where it has none): one that did draws as none, the
/// texture's own colour kept and its reads unmoved.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct LayersLoaded {
	pub detail: bool,
	pub warp: bool,
}
