//! What each view's pixels cost the GPU, part by part: from the renderer's layers of the view
//! ([`crate::render::ids::Layers`]: the frontmost opaque part and its depth at every pixel, and the
//! see-through parts' and decals' fragments in front of it), the effects' quads rasterized here against
//! that depth, and the local lights whose range holds each opaque pixel. Weighed in viewport-units
//! ([`super::prices::weight`]): one viewport of opaque Plastic shaded once is 1.

use std::collections::HashMap;

use glam::{Vec3, Vec4};

use super::in_draw::cut_out;
use super::prices::{Quality, weight};
use super::{ALPHA_TRANSPARENCY, Analysis, GLASS, Kind, PLASTIC, SMOOTH_PLASTIC};
use crate::render::camera::Camera;
use crate::render::Layers;
use crate::scene::{LightKind, Part, Scene};

pub(super) const NEON: u32 = 288;

/// How many layers of a tree's leaves at a pixel a card shades: those behind are hidden by what it has drawn before them, whatever the order. Client
/// 0.751 takes as long for the leaves of 16 views of a map, 56 to 190 of these layers a pixel, as for ten see-through ones (notes/cost.md "Desktop GPU").
pub const SHADED_LAYERS: f64 = 10.0;

/// One view's pixel work.
#[derive(Clone, Debug, Default)]
pub struct ViewPixels {
	pub width: u32,
	pub height: u32,
	/// Per part (index in `Scene::parts`): opaque pixels it is in front at, and the viewport-units they
	/// cost (its shading, sun-shadow sampling).
	pub part_pixels: HashMap<usize, u64>,
	pub part_units: HashMap<usize, f64>,
	/// Per part: blended fragments of it and its decals in front of the opaque surface, and their units.
	pub part_blended: HashMap<usize, u64>,
	pub part_blended_units: HashMap<usize, f64>,
	/// Raw coverage at every quality, including where the voxel grid lights the surface.
	/// Per part: light evaluations on its opaque pixels (each local light holding one, once).
	pub part_light_pixels: HashMap<usize, u64>,
	/// Per part: the same raw coverage on blended fragments. The opaque depth behind each stands in for its surface.
	/// A single plain transparent block supplies its own depth.
	pub part_blended_light: HashMap<usize, f64>,
	/// Of the blended evaluations, those at the single clear pane's own depth.
	pub pane_light: f64,
	/// Per solid part that its SurfaceAppearance's alpha cuts out: of `part_blended`, no more than [`SHADED_LAYERS`] a pixel. It is not in `part_blended_light`.
	pub part_cut: HashMap<usize, f64>,
	/// Distinct pixels under cutouts and the subset exceeding the layer limit.
	pub cut_pixels: u64,
	pub cut_over_limit: u64,
	/// The lights (indices in `Scene::lights`) in the view that need direct lighting setup.
	pub lamps: Vec<usize>,
	/// Camera-space cells with more than eight lights reaching receivers, and their entries beyond eight.
	pub cluster_overflow_cells: u64,
	pub cluster_overflow_excess: u64,
	/// Shadow-casting light evaluations beyond the first on each opaque pixel.
	pub shadow_excess_hits: u64,
	/// Per item (index in `Analysis::items`) of an emitter, beam or trail: its blended fragments.
	pub effect_blended: HashMap<usize, u64>,
	/// Effect fragments behind opaque depth, including fully hidden triangles.
	pub effect_hidden: HashMap<usize, u64>,
	pub effect_units: HashMap<usize, f64>,
	/// Per light (index in `Scene::lights`): opaque pixels in its range, and their units (charged when
	/// the quality lights per pixel).
	pub light_pixels: HashMap<usize, u64>,
	pub light_units: HashMap<usize, f64>,
	pub sky_units: f64,
	/// Per pixel, for the heat images: blended layers (parts, decals and effects), local lights, and
	/// the pixel's cost in units times the pixel count (1: a viewport of Plastic's worth per pixel).
	pub layers: Vec<u32>,
	pub lights: Vec<u16>,
	pub cost: Vec<f32>,
	/// Per pixel: the frontmost opaque part + 1 (0: none), as the renderer gave it.
	pub opaque: Vec<u32>,
}

/// How an opaque part shades a pixel ([`weight`]).
pub fn shading_weight(part: &Part) -> f64 {
	// a character's classic Head is lit without its Material's maps, and neither glows nor refracts
	if let Some(material) = crate::render::classic_head_material(part) {
		return if part.texture.is_some() || material == super::FORCEFIELD { weight::TEXTURED } else { weight::PLAIN };
	}
	match part.material {
		// A SurfaceAppearance or a MeshPart's own image replaces Neon's unlit shading (render::part_material and prepare_part).
		NEON if part.surface_appearance.is_some() => weight::TEXTURED,
		NEON if part.texture.is_some() && part.composite.is_none() && part.class == "MeshPart" && matches!(part.geometry, crate::scene::Geometry::MeshPart { .. }) => weight::TEXTURED,
		NEON => weight::NEON,
		GLASS if part.surface_appearance.is_none() => weight::GLASS,
		_ if part.surface_appearance.is_some() || part.texture.is_some() => weight::TEXTURED,
		PLASTIC | SMOOTH_PLASTIC => weight::PLAIN,
		_ => weight::TEXTURED,
	}
}

/// What one blended fragment of a part (or its decal) costs.
fn blended_weight(part: &Part) -> f64 {
	if part.surface_appearance.as_ref().is_some_and(|appearance| appearance.alpha_mode == ALPHA_TRANSPARENCY) { weight::BLENDED_TEXTURED } else { weight::BLENDED }
}

/// A light's volume: where it shades.
struct LightVolume {
	index: usize,
	shadows: bool,
	position: Vec3,
	range: f32,
	/// A spot or surface light's direction and cos(Angle / 2) (None: all round).
	cone: Option<(Vec3, f32)>,
}

fn light_volumes(scene: &Scene) -> Vec<LightVolume> {
	let normals = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z];
	scene
		.lights
		.iter()
		.enumerate()
		.filter(|(_, light)| light.range > 0.0 && light.brightness > 0.0)
		.map(|(index, light)| {
			let face = normals[light.face.min(5) as usize];
			let direction = Vec3::from(light.cframe.matrix3 * glam::Vec3A::from(face)).normalize_or_zero();
			let mut position = Vec3::from(light.cframe.translation);
			let cone = match light.kind {
				LightKind::Point => None,
				LightKind::Spot => Some((direction, (light.angle.clamp(0.0, 180.0) * 0.5).to_radians().cos())),
				LightKind::Surface => {
					position += direction * (light.part_size.abs().dot(face.abs()) * 0.5);
					Some((direction, (light.angle.clamp(0.0, 180.0) * 0.5).to_radians().cos().min(0.0)))
				}
			};
			// a surface light's face reaches its half extent past its centre
			let range = light.range + if light.kind == LightKind::Surface { light.part_size.length() * 0.5 } else { 0.0 };
			LightVolume { index, position, range, cone, shadows: light.shadows }
		})
		.collect()
}

impl LightVolume {
	/// Past 600 studs local lighting comes from voxels (light-far). Keep the setup
	/// charge if any of the sphere reaches that distance, even over empty sky.
	fn direct(&self, eye: Vec3) -> bool {
		self.position.distance_squared(eye) <= (600.0 + self.range).powi(2)
	}

	fn holds(&self, point: Vec3) -> bool {
		let to = point - self.position;
		let distance = to.length_squared();
		if distance > self.range * self.range {
			return false;
		}
		match self.cone {
			None => true,
			Some((direction, cos)) => distance < 1e-6 || to.dot(direction) >= cos * distance.sqrt(),
		}
	}
}

/// A screen triangle: its corners (pixel x and y, depth) and twice its area.
struct Flat {
	a: Vec3,
	b: Vec3,
	c: Vec3,
	area: f32,
}

/// The pixels tested at once ([`Flat::covers`]).
const LANES: usize = 8;

impl Flat {
	/// Coverage before and after the opaque depth test.
	fn covers_one(&self, x: i64, py: f32, depth: f32) -> (bool, bool) {
		let (a, b, c) = (self.a, self.b, self.c);
		let px = x as f32 + 0.5 + 0.71e-4;
		let w0 = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / self.area;
		let w1 = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / self.area;
		let w2 = 1.0 - w0 - w1;
		if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
			return (false, false);
		}
		(true, w0 * a.z + w1 * b.z + w2 * c.z >= depth)
	}

	/// The covered ones of a row's pixels `x0..=x1` in front of `depths` (the whole row's), told to `pixels` as a first
	/// pixel and a bit for each of the [`LANES`] from it.
	fn covers(&self, (x0, x1): (i64, i64), py: f32, depths: &[f32], pixels: &mut impl FnMut(usize, u32)) -> u64 {
		let mut hidden = 0;
		let mut x = x0;
		#[cfg(target_arch = "x86_64")]
		if std::arch::is_x86_feature_detected!("avx2") {
			// SAFETY: the processor has AVX2
			(x, hidden) = unsafe { self.covers_avx2((x0, x1), py, depths, pixels) };
		}
		while x <= x1 {
			let (inside, visible) = self.covers_one(x, py, depths[x as usize]);
			if visible {
				pixels(x as usize, 1);
			} else if inside {
				hidden += 1;
			}
			x += 1;
		}
		hidden
	}

	/// [`Self::covers`] with [`Self::covers_one`]'s operations in their order, as far as the row has eight pixels to
	/// read. Returns the first pixel left and the number rejected by depth.
	#[cfg(target_arch = "x86_64")]
	#[target_feature(enable = "avx2")]
	fn covers_avx2(&self, (x0, x1): (i64, i64), py: f32, depths: &[f32], pixels: &mut impl FnMut(usize, u32)) -> (i64, u64) {
		let mut hidden = 0;
		use std::arch::x86_64::*;
		let all = |value: f32| _mm256_set1_ps(value);
		let (a, b, c, area) = (self.a, self.b, self.c, all(self.area));
		let mut x = x0;
		while x <= x1 {
			let Some(depth) = depths[x as usize..].first_chunk::<LANES>() else { break };
			// SAFETY: eight numbers
			let depth = unsafe { _mm256_loadu_ps(depth.as_ptr()) };
			let whole = _mm256_add_epi32(_mm256_set1_epi32(x as i32), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
			let px = _mm256_add_ps(_mm256_add_ps(_mm256_cvtepi32_ps(whole), all(0.5)), all(0.71e-4));
			let (ax, bx, cx) = (_mm256_sub_ps(all(a.x), px), _mm256_sub_ps(all(b.x), px), _mm256_sub_ps(all(c.x), px));
			let (ay, by, cy) = (all(a.y - py), all(b.y - py), all(c.y - py));
			let w0 = _mm256_div_ps(_mm256_sub_ps(_mm256_mul_ps(bx, cy), _mm256_mul_ps(by, cx)), area);
			let w1 = _mm256_div_ps(_mm256_sub_ps(_mm256_mul_ps(cx, ay), _mm256_mul_ps(cy, ax)), area);
			let w2 = _mm256_sub_ps(_mm256_sub_ps(all(1.0), w0), w1);
			let zero = _mm256_setzero_ps();
			let out = _mm256_or_ps(_mm256_or_ps(_mm256_cmp_ps::<_CMP_LT_OQ>(w0, zero), _mm256_cmp_ps::<_CMP_LT_OQ>(w1, zero)), _mm256_cmp_ps::<_CMP_LT_OQ>(w2, zero));
			let z = _mm256_add_ps(_mm256_add_ps(_mm256_mul_ps(w0, all(a.z)), _mm256_mul_ps(w1, all(b.z))), _mm256_mul_ps(w2, all(c.z)));
			let covered = _mm256_andnot_ps(out, _mm256_cmp_ps::<_CMP_GE_OQ>(z, depth));
			let left = (x1 - x + 1).min(LANES as i64) as u32;
			let mask = (1 << left) - 1;
			let bits = _mm256_movemask_ps(covered) as u32 & mask;
			hidden += u64::from((mask & !(_mm256_movemask_ps(out) as u32) & !bits).count_ones());
			if bits != 0 {
				pixels(x as usize, bits);
			}
			x += LANES as i64;
		}
		(x, hidden)
	}
}

/// Rasterizes a world-space triangle into a `width` x `height` raster, calling `pixels` with the covered pixels that lie
/// in front of `depth` (reversed infinite Z, as the renderer's): the index of the first of eight, and a bit for each.
/// Returns the number of covered samples rejected by opaque depth.
fn raster(view: &glam::Mat4, triangle: [Vec3; 3], width: u32, height: u32, depth: &[f32], pixels: &mut impl FnMut(usize, u32)) -> u64 {
	let mut hidden = 0;
	let clip = triangle.map(|corner| *view * corner.extend(1.0));
	// clip against the near side (w above a hair), then fan the polygon
	const NEAR: f32 = 1e-3;
	let mut polygon = [Vec4::ZERO; 4];
	let mut corners = 0;
	for index in 0..3 {
		let (a, b) = (clip[index], clip[(index + 1) % 3]);
		if a.w >= NEAR {
			polygon[corners] = a;
			corners += 1;
		}
		if (a.w >= NEAR) != (b.w >= NEAR) {
			let t = (NEAR - a.w) / (b.w - a.w);
			polygon[corners] = a + (b - a) * t;
			corners += 1;
		}
	}
	if corners < 3 {
		return 0;
	}
	let screen = polygon.map(|c| Vec3::new((c.x / c.w * 0.5 + 0.5) * width as f32, (0.5 - c.y / c.w * 0.5) * height as f32, c.z / c.w));
	for fan in 1..corners - 1 {
		let [a, b, c] = [screen[0], screen[fan], screen[fan + 1]];
		let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
		if area.abs() < 1e-9 {
			continue;
		}
		let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as i64;
		let x1 = (a.x.max(b.x).max(c.x).ceil() as i64).min(width as i64 - 1);
		let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as i64;
		let y1 = (a.y.max(b.y).max(c.y).ceil() as i64).min(height as i64 - 1);
		if x0 > x1 {
			continue;
		}
		let flat = Flat { a, b, c, area };
		// samples a hair off the pixel centre, so a pixel on the edge two triangles share counts once
		for y in y0..=y1 {
			let py = y as f32 + 0.5 + 1.37e-4;
			let row = y as usize * width as usize;
			hidden += flat.covers((x0, x1), py, &depth[row..row + width as usize], &mut |x, bits| pixels(row + x, bits));
		}
	}
	hidden
}

/// The readback has counts by part and by pixel, but no depth or owner for a
/// blended fragment. Only a single plain block with no decals gives us both.
struct Pane {
	local: glam::Affine3A,
	eye: Vec3,
	half: Vec3,
}

impl Pane {
	fn single(scene: &Scene, layers: &Layers, clear: u64, eye: Vec3) -> Option<Self> {
		if clear == 0 {
			return None;
		}
		let part = scene.parts.iter().zip(&layers.part_blended).find_map(|(part, &count)| {
			(u64::from(count) == clear && !cut_out(part)).then_some(part)
		})?;
		if part.class != "Part" || !matches!(part.geometry, crate::scene::Geometry::Block) || part.double_sided
			|| !part.decals.is_empty() || part.surface_appearance.is_some() || !matches!(part.material, PLASTIC | SMOOTH_PLASTIC)
			|| !(part.transparency > 0.0 && part.transparency < 1.0)
		{
			return None;
		}
		let local = part.cframe.inverse();
		Some(Self { local, eye: local.transform_point3(eye), half: part.size * 0.5 })
	}

	/// Distance along the look direction. An eye inside a single-sided block
	/// sees no front face, nor does a ray whose entry precedes the near plane.
	fn front(&self, ray: Vec3, near: f32) -> Option<f32> {
		let direction = self.local.transform_vector3(ray);
		let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
		for axis in 0..3 {
			let (eye, half, d) = (self.eye[axis], self.half[axis], direction[axis]);
			if d == 0.0 {
				if eye.abs() > half {
					return None;
				}
				continue;
			}
			let (a, b) = ((-half - eye) / d, (half - eye) / d);
			enter = enter.max(a.min(b));
			exit = exit.min(a.max(b));
		}
		(enter >= near && enter <= exit && enter.is_finite()).then_some(enter)
	}
}

/// A light's row can be passed over: no point the row shows is within the light's range. The points of a row lie in one
/// plane through the eye, `normal` its (not unit) normal.
fn row_misses(light: &LightVolume, eye: Vec3, normal: Vec3) -> bool {
	let to = light.position - eye;
	// (the points are rounded: a thousandth of the distances they are made of is far more than that)
	let slack = 1e-3 * (to.length() + light.range) + 1e-5 * eye.length();
	to.dot(normal).abs() > (light.range + slack) * normal.length()
}

/// `step` added `times` times to nothing, one after the other: the same bits as the loop, in a few steps. While the sum
/// stays under the next power of two, each addition of the same step is rounded to the same step, after the first.
fn added(step: f64, times: u64) -> f64 {
	let mut sum = 0.0f64;
	if step == 0.0 {
		return sum;
	}
	let mut left = times;
	while left > 0 {
		if left >= 8 && sum.is_normal() {
			let first = sum + step;
			let second = first + step;
			let taken = second - first;
			let end = f64::from_bits((sum.to_bits() | ((1 << 52) - 1)) + 1);
			if second < end && taken > 0.0 {
				// (whole steps that stay under `end`, one fewer for the division's rounding)
				let whole = (((end - second) / taken) as u64).saturating_sub(1).min(left - 2);
				sum = second + taken * whole as f64;
				left -= 2 + whole;
				continue;
			}
		}
		sum += step;
		left -= 1;
	}
	sum
}

/// Where a view's pixels lie: a pixel's point is `eye + right * (across[x] * d) + up * (rise * d) + look * d`, `d` its
/// distance and `rise` its row's.
struct Rays {
	eye: Vec3,
	right: Vec3,
	up: Vec3,
	look: Vec3,
	near: f32,
	across: Vec<f32>,
}

impl Rays {
	fn point(&self, x: usize, rise: f32, depth: f32) -> Vec3 {
		let distance = self.near / depth;
		self.eye + self.right * (self.across[x] * distance) + self.up * (rise * distance) + self.look * distance
	}

	/// Count the cells touched by each receiver-reaching sphere, including tangencies.
	/// Eight-stud cells are centered on the sight line, with a depth boundary at the eye.
	fn cluster_overflow(&self, lamps: &[(Vec3, f32)]) -> (u64, u64) {
		if lamps.len() <= 8 {
			return (0, 0);
		}
		let mut cells = HashMap::new();
		let (mut full, mut excess) = (0, 0);
		for &(position, range) in lamps {
			let to = position - self.eye;
			let center = Vec3::new(to.dot(self.right), to.dot(self.up), to.dot(self.look)) / 8.0 + Vec3::new(0.5, 0.5, 0.0);
			let radius = range / 8.0;
			let lo = ((center - radius).ceil() - 1.0).as_ivec3();
			let hi = (center + radius).floor().as_ivec3();
			for z in lo.z..=hi.z {
				for y in lo.y..=hi.y {
					for x in lo.x..=hi.x {
						let corner = Vec3::new(x as f32, y as f32, z as f32);
						if center.distance_squared(center.clamp(corner, corner + 1.0)) > radius * radius {
							continue;
						}
						let count = cells.entry((x, y, z)).or_insert(0usize);
						*count += 1;
						full += u64::from(*count == 9);
						excess += u64::from(*count > 8);
					}
				}
			}
		}
		(full, excess)
	}

	/// For each pixel of a row that an opaque part is at (`shown` not 0), how many of the lights hold it, and for each
	/// light the pixels it holds.
	fn lights(&self, rise: f32, depth: &[f32], shown: &[u32], lights: &[(usize, &LightVolume)], reached: &mut [u32], out: &mut Opaque) {
		reached.fill(0);
		#[cfg(target_arch = "x86_64")]
		let from = if std::arch::is_x86_feature_detected!("avx2") {
			// SAFETY: the processor has AVX2
			unsafe { self.lights_avx2(rise, depth, shown, lights, reached, out) }
		} else {
			0
		};
		#[cfg(not(target_arch = "x86_64"))]
		let from = 0;
		for x in from..depth.len() {
			if shown[x] == 0 {
				continue;
			}
			let point = self.point(x, rise, depth[x]);
			let mut shadows = 0u64;
			for (slot, light) in lights {
				if light.holds(point) {
					reached[x] += 1;
					out.lights[*slot] += 1;
					shadows += u64::from(light.shadows);
				}
			}
			out.shadow_excess_hits += shadows.saturating_sub(1);
		}
	}

	/// [`Self::lights`] eight pixels at a time, the same operations in the same order: the pixels done.
	#[cfg(target_arch = "x86_64")]
	#[target_feature(enable = "avx2")]
	fn lights_avx2(&self, rise: f32, depth: &[f32], shown: &[u32], lights: &[(usize, &LightVolume)], reached: &mut [u32], out: &mut Opaque) -> usize {
		use std::arch::x86_64::*;
		let whole = depth.len() / 8;
		let (depths, showns, acrosses, reacheds) = (depth.as_chunks::<8>().0, shown.as_chunks::<8>().0, self.across.as_chunks::<8>().0, reached.as_chunks_mut::<8>().0);
		for (((depth, shown), across), reached) in depths.iter().zip(showns).zip(acrosses).zip(reacheds) {
			// SAFETY: each is eight numbers
			let (depth, shown, across) = unsafe { (_mm256_loadu_ps(depth.as_ptr()), _mm256_loadu_si256(shown.as_ptr().cast()), _mm256_loadu_ps(across.as_ptr())) };
			let hidden = _mm256_castsi256_ps(_mm256_cmpeq_epi32(shown, _mm256_setzero_si256()));
			if _mm256_movemask_ps(hidden) == 0xff {
				continue;
			}
			let distance = _mm256_div_ps(_mm256_set1_ps(self.near), depth);
			let (a, b) = (_mm256_mul_ps(across, distance), _mm256_mul_ps(_mm256_set1_ps(rise), distance));
			let axis = |eye: f32, right: f32, up: f32, look: f32| {
				let point = _mm256_add_ps(_mm256_set1_ps(eye), _mm256_mul_ps(_mm256_set1_ps(right), a));
				let point = _mm256_add_ps(point, _mm256_mul_ps(_mm256_set1_ps(up), b));
				_mm256_add_ps(point, _mm256_mul_ps(_mm256_set1_ps(look), distance))
			};
			let x = axis(self.eye.x, self.right.x, self.up.x, self.look.x);
			let y = axis(self.eye.y, self.right.y, self.up.y, self.look.y);
			let z = axis(self.eye.z, self.right.z, self.up.z, self.look.z);
			let mut count = _mm256_setzero_si256();
			let mut shadowed = 0;
			for (slot, light) in lights {
				let to = [_mm256_sub_ps(x, _mm256_set1_ps(light.position.x)), _mm256_sub_ps(y, _mm256_set1_ps(light.position.y)), _mm256_sub_ps(z, _mm256_set1_ps(light.position.z))];
				let dot = |by: [__m256; 3]| _mm256_add_ps(_mm256_add_ps(_mm256_mul_ps(to[0], by[0]), _mm256_mul_ps(to[1], by[1])), _mm256_mul_ps(to[2], by[2]));
				let distance = dot(to);
				// (out of range as `holds` has it: a distance that is no number is not greater)
				let outside = _mm256_or_ps(hidden, _mm256_cmp_ps::<_CMP_GT_OQ>(distance, _mm256_set1_ps(light.range * light.range)));
				if _mm256_movemask_ps(outside) == 0xff {
					continue;
				}
				let inside = match light.cone {
					None => _mm256_castsi256_ps(_mm256_set1_epi32(-1)),
					Some((direction, cos)) => {
						let along = dot([_mm256_set1_ps(direction.x), _mm256_set1_ps(direction.y), _mm256_set1_ps(direction.z)]);
						let at_it = _mm256_cmp_ps::<_CMP_LT_OQ>(distance, _mm256_set1_ps(1e-6));
						_mm256_or_ps(at_it, _mm256_cmp_ps::<_CMP_GE_OQ>(along, _mm256_mul_ps(_mm256_set1_ps(cos), _mm256_sqrt_ps(distance))))
					}
				};
				let holds = _mm256_andnot_ps(outside, inside);
				let mask = _mm256_movemask_ps(holds);
				out.lights[*slot] += u64::from(mask.count_ones());
				if light.shadows {
					// Each lane contributes once per shadow after its first.
					out.shadow_excess_hits += u64::from((mask & shadowed).count_ones());
					shadowed |= mask;
				}
				count = _mm256_sub_epi32(count, _mm256_castps_si256(holds));
			}
			// SAFETY: eight numbers
			unsafe { _mm256_storeu_si256(reached.as_mut_ptr().cast(), count) };
		}
		whole * 8
	}
}

/// What lies in front at a view's pixels: how many of them are sky, each part's pixels and light evaluations, and each
/// light's pixels.
#[derive(Debug, Default, PartialEq)]
struct Opaque {
	sky: u64,
	parts: Vec<(u64, u64)>,
	lights: Vec<u64>,
	shadow_excess_hits: u64,
}

/// Counts a view's opaque pixels, telling `row` each row's parts (index + 1, 0: the sky) and light counts.
fn opaque_pixels(
	layers: &Layers,
	lights: &[LightVolume],
	rays: &Rays,
	rise_of: impl Fn(usize) -> f32,
	pane: bool,
	mut row: impl FnMut(usize, &[u32], &[u32], &[(usize, &LightVolume)]),
) -> Opaque {
	let width = (layers.width as usize).max(1);
	let mut out = Opaque { lights: vec![0; lights.len()], ..Default::default() };
	let (mut shown, mut reached, mut near) = (vec![0u32; width], vec![0u32; width], Vec::with_capacity(lights.len()));
	for (y, (parts, depth)) in layers.opaque.chunks(width).zip(layers.depth.chunks(width)).enumerate() {
		// (a depth so small that its point is out of all bounds, or none at all, is left to each light)
		let (mut any, mut odd) = (0, false);
		for ((shown, &part), &depth) in shown.iter_mut().zip(parts).zip(depth) {
			*shown = if depth <= 0.0 { 0 } else { part };
			any |= *shown;
			odd |= *shown != 0 && (depth < 1e-30 || depth.is_nan());
		}
		let (shown, reached) = (&shown[..parts.len()], &mut reached[..parts.len()]);
		let rise = rise_of(y);
		near.clear();
		if any != 0 || pane {
			let normal = (rays.up * rise + rays.look).cross(rays.right);
			near.extend(lights.iter().enumerate().filter(|(_, light)| odd || !row_misses(light, rays.eye, normal)));
		}
		if any == 0 || near.is_empty() {
			reached.fill(0);
		} else {
			rays.lights(rise, depth, shown, &near, reached, &mut out);
		}
		// runs of one part
		let mut start = 0;
		while start < shown.len() {
			let part = shown[start];
			let end = shown[start..].iter().position(|&other| other != part).map_or(shown.len(), |run| start + run);
			if part == 0 {
				out.sky += (end - start) as u64;
			} else {
				if out.parts.len() < part as usize {
					out.parts.resize(part as usize, (0, 0));
				}
				let sums = &mut out.parts[part as usize - 1];
				sums.0 += (end - start) as u64;
				if !near.is_empty() {
					sums.1 += reached[start..end].iter().map(|&count| u64::from(count)).sum::<u64>();
				}
			}
			start = end;
		}
		row(y, shown, reached, &near);
	}
	out
}

/// A view's pixel work from its layers (`camera` as drawn). `maps`: also what each pixel has ([`ViewPixels::layers`],
/// `lights`, `cost` and `opaque`), for the heat images; without them those stay empty.
#[allow(clippy::too_many_arguments)]
pub fn view(scene: &Scene, analysis: &Analysis, drawn_items: &[usize], camera: &Camera, layers: &Layers, quality: &Quality, sun_shadows: bool, maps: bool) -> ViewPixels {
	let (width, height) = (layers.width, layers.height);
	let count = width as usize * height as usize;
	let mut out = ViewPixels { width, height, ..Default::default() };
	if maps {
		out.layers = layers.blended.clone();
		out.lights = vec![0; count];
		out.cost = vec![0.0; count];
		out.opaque = layers.opaque.clone();
	}
	let per_pixel = 1.0 / count.max(1) as f64;
	let aspect = width as f32 / height.max(1) as f32;
	let tan = (camera.fov.to_radians() * 0.5).tan();
	let (right, up, back) = (Vec3::from(camera.world.matrix3.x_axis), Vec3::from(camera.world.matrix3.y_axis), Vec3::from(camera.world.matrix3.z_axis));
	let look = -back;
	// the lights that can reach what the view shows: in front of the camera, their sphere in the frustum
	let lights: Vec<LightVolume> = light_volumes(scene)
		.into_iter()
		.filter(|light| {
			let to = light.position - camera.eye;
			let ahead = to.dot(look);
			if ahead < -light.range {
				return false;
			}
			let x = to.dot(right).abs() - light.range;
			let y = to.dot(up).abs() - light.range;
			let reach = ahead.max(0.0) + light.range;
			x <= reach * tan * aspect * 1.05 && y <= reach * tan * 1.05
		})
		.collect();
	out.lamps = lights.iter().filter(|light| light.direct(camera.eye)).map(|light| light.index).collect();
	let light_charge = if quality.per_pixel_lights { weight::LIGHT } else { 0.0 };
	let shadow_charge = if sun_shadows { weight::SUN_SHADOW } else { 0.0 };
	let shade = |part: usize| scene.parts.get(part).map_or(weight::PLAIN, |part| shading_weight(part)) + shadow_charge;
	let shades: Vec<f64> = if maps { (0..scene.parts.len()).map(shade).collect() } else { Vec::new() };
	let across = (0..width).map(|x| (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan * aspect).collect();
	let rays = Rays { eye: camera.eye, right, up, look, near: camera.near, across };
	let rise_of = |y: usize| (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan;
	let cut_out = |part: usize| scene.parts.get(part).is_some_and(|part| cut_out(part));
	let count_of = |only_cut: bool| layers.part_blended.iter().take(scene.parts.len()).enumerate().filter(|&(part, _)| !only_cut || cut_out(part)).map(|(_, &count)| count as u64).sum::<u64>();
	let (all, cuts) = (count_of(false), count_of(true));
	// Only a mix needs its own readback. With cutouts alone the total already counts them.
	let cut_layers = if cuts == all { Some(layers.blended.as_slice()) } else { layers.cut.as_deref() };
	debug_assert!(cuts == 0 || cut_layers.is_some());
	let (mut shaded, mut lit) = (0.0, 0.0);
	let pane = if lights.is_empty() { None } else { Pane::single(scene, layers, all - cuts, camera.eye) };
	let mut pane_reached = vec![false; lights.len()];
	let opaque = opaque_pixels(layers, &lights, &rays, rise_of, pane.is_some(), |y, shown, reached, near| {
		let from = y * width as usize;
		for (x, (&total, &reached)) in layers.blended.get(from..).unwrap_or_default().iter().zip(reached).enumerate() {
			if total == 0 {
				continue;
			}
			let cut = cut_layers.map_or(0, |counts| counts[from + x]);
			out.cut_pixels += u64::from(cut != 0);
			out.cut_over_limit += u64::from(f64::from(cut) > SHADED_LAYERS);
			shaded += f64::from(cut).min(SHADED_LAYERS);
			// Only one owner and one face are unambiguous. Count that face in place of the depth proxy.
			if let Some(pane) = &pane && !near.is_empty() && total - cut == 1 {
				let ray = look + right * rays.across[x] + up * rise_of(y);
				if let Some(distance) = pane.front(ray, camera.near) {
					let point = camera.eye + ray * distance;
					for &(slot, light) in near {
						if light.holds(point) {
							pane_reached[slot] = true;
							out.pane_light += 1.0;
						}
					}
					continue;
				}
			}
			lit += f64::from(total - cut) * f64::from(reached);
		}
		if !maps {
			return;
		}
		for (((&part, &reached), lights), cost) in shown.iter().zip(reached).zip(&mut out.lights[from..]).zip(&mut out.cost[from..]) {
			if part == 0 {
				*cost = weight::SKY as f32;
				continue;
			}
			*lights = reached as u16;
			*cost = (shades.get(part as usize - 1).copied().unwrap_or(weight::PLAIN + shadow_charge) + light_charge * f64::from(reached)) as f32;
		}
	});
	lit += out.pane_light;
	if scene.environment.global_shadows {
		out.shadow_excess_hits = opaque.shadow_excess_hits;
	}
	if out.lamps.len() > 8 {
		// Other blended layers use the opaque depth behind them, already counted here.
		let mut receivers = Vec::new();
		for ((light, &pixels), pane) in lights.iter().zip(&opaque.lights).zip(pane_reached) {
			let reached_visible_receiver = pane || pixels > 0;
			if reached_visible_receiver && light.direct(camera.eye) {
				// Use the lamp's own range. A surface light's enlarged culling sphere includes the whole part.
				receivers.push((light.position, scene.lights[light.index].range));
			}
		}
		(out.cluster_overflow_cells, out.cluster_overflow_excess) = rays.cluster_overflow(&receivers);
	}
	// (each sum is its pixels' units added one by one)
	out.sky_units = added(weight::SKY * per_pixel, opaque.sky);
	for (part, &(pixels, lit)) in opaque.parts.iter().enumerate().filter(|(_, sums)| sums.0 > 0) {
		out.part_pixels.insert(part, pixels);
		out.part_units.insert(part, added(shade(part) * per_pixel, pixels));
		if lit > 0 {
			out.part_light_pixels.insert(part, lit);
		}
	}
	for (light, &pixels) in lights.iter().zip(&opaque.lights).filter(|(_, pixels)| **pixels > 0) {
		out.light_pixels.insert(light.index, pixels);
		out.light_units.insert(light.index, added(light_charge * per_pixel, pixels));
	}
	// see-through parts and decals: the renderer counted their fragments per part and per pixel
	for (part, &fragments) in layers.part_blended.iter().enumerate() {
		if fragments == 0 {
			continue;
		}
		let Some(drawn) = scene.parts.get(part) else { continue };
		let w = blended_weight(drawn);
		out.part_blended.insert(part, fragments as u64);
		out.part_blended_units.insert(part, w * fragments as f64 * per_pixel);
	}
	if maps {
		for (index, &layers) in layers.blended.iter().enumerate() {
			if layers > 0 {
				out.cost[index] += (weight::BLENDED * layers as f64) as f32;
			}
		}
	}
	// Share each class's pixel sum among its parts by their fragment counts.
	for (&part, &count) in &out.part_blended {
		if cut_out(part) {
			out.part_cut.insert(part, shaded * count as f64 / cuts as f64);
		} else if lit > 0.0 {
			out.part_blended_light.insert(part, lit * count as f64 / (all - cuts) as f64);
		}
	}
	// effects: their quads and ribbons against the opaque depth
	let view_projection = camera.endless_view_projection(aspect);
	for &index in drawn_items {
		let item = &analysis.items[index];
		let mut triangles: Vec<[Vec3; 3]> = Vec::new();
		let mut share = 1.0f32;
		let mut full_triangles = 0;
		match item.kind {
			Kind::Emitter => {
				let Some(emitter) = analysis.emitters.get(&index) else { continue };
				let offset = emitter.follow.map(|follow| follow.offset(camera.stand(), look)).unwrap_or(Vec3::ZERO);
				let mut source = emitter.emitter.clone();
				source.cframe.translation += glam::Vec3A::from(offset);
				let mut particles: Vec<_> = emitter.particles.iter().map(|particle| crate::render::particles::Particle { position: particle.position + offset, ..*particle }).collect();
				let mut vertices = Vec::new();
				// The rate cap applies to streams alone. Count burst triangles before the scaled ones.
				if source.rate > quality.max_rate {
					share = quality.max_rate / source.rate;
					particles.sort_unstable_by_key(|p| p.rate);
					let bursts = particles.partition_point(|p| !p.rate);
					crate::render::particles::quads(&source, &particles[..bursts], camera, 1.0, Some(&view_projection), &mut vertices);
					full_triangles = vertices.len() / 3;
					crate::render::particles::quads(&source, &particles[bursts..], camera, 1.0, Some(&view_projection), &mut vertices);
				} else {
					crate::render::particles::quads(&source, &particles, camera, 1.0, Some(&view_projection), &mut vertices);
				}
				triangles.extend(vertices.as_chunks::<3>().0.iter().map(|t| [Vec3::from(t[0].position), Vec3::from(t[1].position), Vec3::from(t[2].position)]));
			}
			Kind::Beam => {
				let Some(beam) = analysis.beams.get(&index) else { continue };
				let mut vertices = Vec::new();
				crate::render::beams::triangles_before(beam, camera, &mut vertices);
				triangles.extend(vertices.as_chunks::<3>().0.iter().map(|t| [Vec3::from(t[0].position), Vec3::from(t[1].position), Vec3::from(t[2].position)]));
			}
			Kind::Trail => {
				let Some(trail) = analysis.trails.get(&index) else { continue };
				let mut vertices = Vec::new();
				crate::render::trails::triangles(trail, camera.eye, &mut vertices);
				triangles.extend(vertices.as_chunks::<3>().0.iter().map(|t| [Vec3::from(t[0].position), Vec3::from(t[1].position), Vec3::from(t[2].position)]));
			}
			_ => continue,
		}
		let (mut fragments, mut hidden) = ([0u64; 2], [0u64; 2]);
		let w = if item.kind == Kind::Emitter { weight::PARTICLE } else { weight::BLENDED };
		for (at, triangle) in triangles.into_iter().enumerate() {
			let group = usize::from(at >= full_triangles);
			let factor = if group == 0 { 1.0 } else { f64::from(share) };
			let rejected = raster(&view_projection, triangle, width, height, &layers.depth, &mut |first, bits| {
				fragments[group] += u64::from(bits.count_ones());
				if maps {
					for pixel in (0..LANES).filter(|lane| bits >> lane & 1 != 0).map(|lane| first + lane) {
						out.layers[pixel] += 1;
						out.cost[pixel] += (w * factor) as f32;
					}
				}
			});
			hidden[group] += rejected;
		}
		let weighted = |[whole, capped]: [u64; 2]| whole as f64 + capped as f64 * f64::from(share);
		let (fragments, hidden) = (weighted(fragments), weighted(hidden));
		if hidden > 0.0 {
			out.effect_hidden.insert(index, hidden.round() as u64);
		}
		if fragments > 0.0 {
			let fragments = fragments.round() as u64;
			out.effect_blended.insert(index, fragments);
			out.effect_units.insert(index, w * fragments as f64 * per_pixel);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn each(first: usize, bits: u32, pixel: &mut impl FnMut(usize)) {
		(0..LANES).filter(|lane| bits >> lane & 1 != 0).for_each(|lane| pixel(first + lane));
	}

	#[test]
	fn opaque_neon_with_a_lit_surface_uses_the_textured_weight() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use crate::scene::{Geometry, SurfaceAppearance};

		let mut model = ModelBuilder::new("Neon");
		model.part(&PartSpec { material: NEON, ..Default::default() });
		let scene = crate::scene::extract::extract(&model.into_document());
		let mut part = (*scene.parts[0]).clone();
		assert_eq!(shading_weight(&part), weight::NEON);
		part.class = "MeshPart".into();
		part.texture = Some("image".into());
		assert_eq!(shading_weight(&part), weight::NEON, "a block fallback");
		part.geometry = Geometry::MeshPart { mesh: "mesh".into(), initial_size: Vec3::ONE, fidelity: 0 };
		assert_eq!(shading_weight(&part), weight::TEXTURED);
		part.texture = None;
		assert_eq!(shading_weight(&part), weight::NEON);
		part.surface_appearance = Some(SurfaceAppearance::default());
		assert_eq!(shading_weight(&part), weight::TEXTURED);
		part.texture = Some("image".into());
		assert_eq!(shading_weight(&part), weight::TEXTURED);
	}

	/// The triangle's pixels one by one, as they were tested before.
	fn raster_one_by_one(view: &glam::Mat4, triangle: [Vec3; 3], width: u32, height: u32, depth: &[f32], pixel: &mut impl FnMut(usize)) {
		let clip: Vec<Vec4> = triangle.iter().map(|corner| *view * corner.extend(1.0)).collect();
		// clip against the near side (w above a hair), then fan the polygon
		const NEAR: f32 = 1e-3;
		let mut polygon: Vec<Vec4> = Vec::with_capacity(4);
		for index in 0..3 {
			let (a, b) = (clip[index], clip[(index + 1) % 3]);
			if a.w >= NEAR {
				polygon.push(a);
			}
			if (a.w >= NEAR) != (b.w >= NEAR) {
				let t = (NEAR - a.w) / (b.w - a.w);
				polygon.push(a + (b - a) * t);
			}
		}
		if polygon.len() < 3 {
			return;
		}
		let screen: Vec<Vec3> = polygon.iter().map(|c| Vec3::new((c.x / c.w * 0.5 + 0.5) * width as f32, (0.5 - c.y / c.w * 0.5) * height as f32, c.z / c.w)).collect();
		for fan in 1..screen.len() - 1 {
			let [a, b, c] = [screen[0], screen[fan], screen[fan + 1]];
			let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
			if area.abs() < 1e-9 {
				continue;
			}
			let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as i64;
			let x1 = (a.x.max(b.x).max(c.x).ceil() as i64).min(width as i64 - 1);
			let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as i64;
			let y1 = (a.y.max(b.y).max(c.y).ceil() as i64).min(height as i64 - 1);
			// samples a hair off the pixel centre, so a pixel on the edge two triangles share counts once
			for y in y0..=y1 {
				let py = y as f32 + 0.5 + 1.37e-4;
				for x in x0..=x1 {
					let px = x as f32 + 0.5 + 0.71e-4;
					let w0 = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
					let w1 = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
					let w2 = 1.0 - w0 - w1;
					if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
						continue;
					}
					let z = w0 * a.z + w1 * b.z + w2 * c.z;
					let index = y as usize * width as usize + x as usize;
					if z >= depth[index] {
						pixel(index);
					}
				}
			}
		}
	}

	#[test]
	fn triangles_cover_the_pixels_they_do_one_by_one() {
		let mut seed = 0x0dd0_1234_9e37_79b9u64;
		let mut next = move || {
			seed ^= seed << 13;
			seed ^= seed >> 7;
			seed ^= seed << 17;
			(seed >> 40) as f32 / (1u32 << 24) as f32
		};
		let mut total = 0;
		for round in 0..4000 {
			let (width, height) = (1 + (next() * 70.0) as u32, 1 + (next() * 40.0) as u32);
			let eye = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * if round % 7 == 0 { 9000.0 } else { 20.0 };
			let turn = glam::Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::YXZ, next() * 6.3, next() * 3.0 - 1.5, next()), eye);
			let camera = Camera { eye, world: turn, fov: 20.0 + next() * 80.0, near: 0.1, pull: 0.0 };
			let view = camera.endless_view_projection(width as f32 / height as f32);
			let depth: Vec<f32> = (0..width * height).map(|_| if next() < 0.3 { 0.0 } else { 0.1 / (0.2 + next() * 60.0) }).collect();
			// corners on all sides of the eye: some triangles cross the near side, some lie behind, some are lines
			let size = if round % 3 == 0 { 0.6 } else { 40.0 };
			let middle = turn.transform_point3(Vec3::new((next() - 0.5) * 20.0, (next() - 0.5) * 20.0, 4.0 - next() * 40.0));
			let mut triangle = [(); 3].map(|()| middle + Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * size);
			if round % 50 == 0 {
				triangle[2] = triangle[1];
			}
			let (mut ours, mut theirs) = (Vec::new(), Vec::new());
			let hidden = raster(&view, triangle, width, height, &depth, &mut |first, bits| each(first, bits, &mut |pixel| ours.push(pixel)));
			let mut submitted = 0;
			raster_one_by_one(&view, triangle, width, height, &vec![f32::NEG_INFINITY; depth.len()], &mut |_| submitted += 1);
			assert_eq!(ours.len() as u64 + hidden, submitted, "round {round}");
			raster_one_by_one(&view, triangle, width, height, &depth, &mut |pixel| theirs.push(pixel));
			assert_eq!(ours, theirs, "round {round}");
			total += ours.len();
		}
		assert!(total > 100_000, "the triangles cover pixels: {total}");
	}

	#[test]
	fn a_triangle_counts_where_it_lies_in_front() {
		let camera = Camera { eye: Vec3::new(0.0, 0.0, 10.0), world: glam::Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0)), fov: 90.0, near: 0.1, pull: 0.0 };
		let view = camera.endless_view_projection(1.0);
		let (width, height) = (32u32, 32u32);
		// an opaque wall at distance 5 over the left half
		let wall = 0.1 / 5.0;
		let depth: Vec<f32> = (0..width * height).map(|index| if index % width < 16 { wall } else { 0.0 }).collect();
		// a quad over the whole view at distance 8: behind the wall, in front of the sky
		let quad = [[Vec3::new(-20.0, -20.0, 2.0), Vec3::new(20.0, -20.0, 2.0), Vec3::new(20.0, 20.0, 2.0)], [Vec3::new(-20.0, -20.0, 2.0), Vec3::new(20.0, 20.0, 2.0), Vec3::new(-20.0, 20.0, 2.0)]];
		let mut covered = vec![0u32; (width * height) as usize];
		let mut hidden = 0;
		for triangle in quad {
			hidden += raster(&view, triangle, width, height, &depth, &mut |first, bits| each(first, bits, &mut |pixel| covered[pixel] += 1));
		}
		let left: u32 = (0..height).flat_map(|y| (0..16).map(move |x| (y * width + x) as usize)).map(|index| covered[index]).sum();
		let right: u32 = (0..height).flat_map(|y| (16..32).map(move |x| (y * width + x) as usize)).map(|index| covered[index]).sum();
		assert_eq!(left, 0, "hidden by the wall");
		assert_eq!(hidden, 16 * 32);
		assert_eq!(right, 16 * 32, "every pixel of the right half once (the shared edge drawn once)");
	}

	/// The counts pixel by pixel, each light asked for each pixel.
	fn one_by_one(layers: &Layers, lights: &[LightVolume], rays: &Rays, rise_of: impl Fn(usize) -> f32) -> Opaque {
		let mut out = Opaque { lights: vec![0; lights.len()], ..Default::default() };
		for (index, (&part, &depth)) in layers.opaque.iter().zip(&layers.depth).enumerate() {
			if part == 0 || depth <= 0.0 {
				out.sky += 1;
				continue;
			}
			let slot = part as usize - 1;
			if out.parts.len() <= slot {
				out.parts.resize(slot + 1, (0, 0));
			}
			out.parts[slot].0 += 1;
			let point = rays.point(index % layers.width as usize, rise_of(index / layers.width as usize), depth);
			let mut shadows = 0u64;
			for (light, held) in lights.iter().zip(&mut out.lights) {
				if light.holds(point) {
					*held += 1;
					shadows += u64::from(light.shadows);
					out.parts[slot].1 += 1;
				}
			}
			out.shadow_excess_hits += shadows.saturating_sub(1);
		}
		out
	}

	#[test]
	fn rows_and_runs_count_what_the_pixels_do_one_by_one() {
		let mut seed = 0x9e37_79b9_7f4a_7c15u64;
		let mut next = move || {
			seed ^= seed << 13;
			seed ^= seed >> 7;
			seed ^= seed << 17;
			(seed >> 40) as f32 / (1u32 << 24) as f32
		};
		let mut lit = 0;
		for round in 0..300 {
			let (width, height) = (1 + (next() * 90.0) as u32, 1 + (next() * 50.0) as u32);
			let turn = glam::Mat3::from_euler(glam::EulerRot::YXZ, next() * 6.3, next() * 3.0 - 1.5, next() - 0.5);
			let far = if round % 5 == 0 { 20000.0 } else { 40.0 };
			let eye = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * far;
			let tan = 0.2 + next();
			let aspect = width as f32 / height as f32;
			let across = (0..width).map(|x| (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan * aspect).collect();
			let rays = Rays { eye, right: turn.x_axis, up: turn.y_axis, look: -turn.z_axis, near: 0.1, across };
			let rise_of = |y: usize| (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan;
			let mut layers = Layers { width, height, ..Default::default() };
			let (mut part, mut distance) = (0u32, 10.0f32);
			for _ in 0..width * height {
				if next() < 0.2 {
					part = (next() * 9.0) as u32;
					distance = 0.5 + next() * 60.0;
				}
				layers.opaque.push(part);
				// (some pixels of a part have no depth, and in some rounds one that is no number)
				let odd = next();
				let depth = 0.1 / (distance + next());
				layers.depth.push(if odd < 0.02 { 0.0 } else if odd < 0.022 && round % 3 == 0 { f32::NAN } else { depth });
			}
			let lights: Vec<LightVolume> = (0..(next() * 7.0) as usize)
				.map(|index| {
					let away = rays.look * (next() * 60.0) + Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * 50.0;
					let direction = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5).normalize_or_zero();
					let range = next() * 40.0;
					LightVolume { index, shadows: index % 2 == 0, position: eye + away, range, cone: (next() < 0.5).then(|| (direction, next() * 1.5 - 0.5)) }
				})
				.collect();
			let mut seen = 0;
			let rows = opaque_pixels(&layers, &lights, &rays, rise_of, false, |y, shown, reached, _| {
				seen += shown.len();
				assert!(y < height as usize && shown.iter().zip(reached).all(|(part, lights)| *part != 0 || *lights == 0));
			});
			assert_eq!(seen, layers.opaque.len());
			lit += rows.lights.iter().sum::<u64>();
			assert_eq!(rows, one_by_one(&layers, &lights, &rays, rise_of), "round {round}");
		}
		assert!(lit > 10_000, "the lights reach the pixels: {lit}");
	}

	#[test]
	fn a_step_added_many_times_is_the_loops_sum() {
		let units = [weight::SKY, weight::PLAIN, weight::PLAIN + weight::SUN_SHADOW, weight::TEXTURED, weight::NEON, weight::GLASS, weight::LIGHT];
		let mut steps: Vec<f64> = units.iter().flat_map(|units| [921_600.0, 2_073_600.0, 1.0, 1024.0].map(|count| units / count)).collect();
		steps.extend([0.0, 1.0, 3.0, f64::from_bits(0x3ff0_0000_0000_0001), f64::from_bits(0x3fff_ffff_ffff_ffff)]);
		let mut seed = 0x1234_5678_9abc_def1u64;
		for _ in 0..60 {
			seed ^= seed << 13;
			seed ^= seed >> 7;
			seed ^= seed << 17;
			// (any fraction, and fractions with only a few bits at their ends, whose additions are ties)
			let fraction = seed >> 12;
			steps.push(f64::from_bits(fraction | 0x3eb0_0000_0000_0000));
			steps.push(f64::from_bits((fraction & 0x000f_0000_0000_0007) | 0x3eb0_0000_0000_0000));
		}
		for step in steps {
			let mut sum = 0.0f64;
			for times in 0..40_000u64 {
				if times < 200 || times % 97 == 0 {
					assert_eq!(added(step, times).to_bits(), sum.to_bits(), "{step:e} {times} times");
				}
				sum += step;
			}
		}
	}

	/// Of a tree's leaves a pixel shades [`SHADED_LAYERS`] layers, of the see-through part among them every one, each under every light there.
	#[test]
	fn a_card_shades_ten_layers_of_leaves_and_no_more() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::{InstanceBuilder, types::Enum};
		let mut model = ModelBuilder::new("Map");
		let floor = model.part(&PartSpec { size: Vec3::new(40.0, 1.0, 40.0), ..Default::default() });
		let leaves = model.child(model.model, InstanceBuilder::new("MeshPart").with_property("Size", rbx_dom_weak::types::Vector3::new(4.0, 4.0, 4.0)));
		model.child(leaves, InstanceBuilder::new("SurfaceAppearance").with_property("AlphaMode", Enum::from_u32(ALPHA_TRANSPARENCY)));
		model.part(&PartSpec { transparency: 0.5, ..Default::default() });
		model.child(floor, InstanceBuilder::new("PointLight").with_property("Range", 60.0f32).with_property("Brightness", 1.0f32));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-leaves-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 20.0, 20.0], target: [0.0; 3], fov: 70.0 }.place(None, 4, 1);
		// two pixels of floor 25 studs away, one under 40 layers and one under 4, then the sky under 20: of each four, three are leaves
		let near = camera.near / 25.0;
		let mut layers = Layers { width: 4, height: 1, opaque: vec![1, 1, 0, 0], depth: vec![near, near, 0.0, 0.0], blended: vec![40, 4, 20, 0], cut: Some(vec![30, 3, 15, 0]), part_blended: vec![0, 48, 16] };
		let count = |layers: &Layers, maps| view(&scene, &analysis, &[], &camera, layers, &Quality::of_scale(21, None, false), false, maps);
		let counted = count(&layers, true);
		let _ = std::fs::remove_dir_all(&state);
		assert_eq!(scene.parts.iter().map(|part| cut_out(part)).collect::<Vec<_>>(), [false, true, false]);
		assert_eq!((counted.cut_pixels, counted.cut_over_limit), (3, 2));
		assert_eq!(counted.part_cut, HashMap::from([(1, 10.0 + 3.0 + 10.0)]));
		assert_eq!((counted.lamps.as_slice(), &counted.lights[..]), (&[0][..], &[1, 1, 0, 0][..]));
		assert_eq!(counted.part_blended_light, HashMap::from([(2, 10.0 + 1.0)]));
		// The same part totals and depth, now with twelve clear layers over the sky.
		layers.cut = Some(vec![40, 0, 8, 0]);
		let moved = count(&layers, true);
		assert_eq!(moved.layers, counted.layers);
		assert_eq!((moved.cut_pixels, moved.cut_over_limit), (2, 1));
		assert_eq!(moved.part_cut, HashMap::from([(1, 18.0)]));
		assert_eq!(moved.part_blended_light, HashMap::from([(2, 4.0)]));
		// Overlap beyond 16 bits in each class. Only the cutouts are capped.
		layers.blended = vec![160_000, 0, 0, 0];
		layers.cut = Some(vec![70_000, 0, 0, 0]);
		layers.part_blended = vec![0, 70_000, 90_000];
		let overlap = count(&layers, false);
		assert_eq!((overlap.cut_pixels, overlap.cut_over_limit), (1, 1));
		assert_eq!(overlap.part_cut, HashMap::from([(1, 10.0)]));
		assert_eq!(overlap.part_blended_light, HashMap::from([(2, 90_000.0)]));
		layers.cut = None;
		layers.part_blended = vec![0, 160_000, 0];
		let leaves = count(&layers, false);
		assert!(leaves.part_blended_light.is_empty());
		assert_eq!(leaves.part_cut, overlap.part_cut);
		layers.part_blended = vec![0, 0, 160_000];
		let clear = count(&layers, false);
		assert!(clear.part_cut.is_empty());
		assert_eq!((clear.cut_pixels, clear.cut_over_limit), (0, 0));
		assert_eq!(clear.part_blended_light, HashMap::from([(2, 160_000.0)]));
	}

	#[test]
	fn a_pane_uses_its_front_face_and_only_when_the_readback_identifies_it() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		let mut model = ModelBuilder::new("Pane");
		let spec = PartSpec { transparency: 0.5, size: Vec3::new(8.0, 4.0, 1.0), ..Default::default() };
		model.part(&spec);
		model.part(&spec);
		let document = model.into_document();
		let mut scene = crate::scene::extract::extract(&document);
		let transform = glam::Affine3A::from_rotation_y(0.7);
		std::sync::Arc::make_mut(&mut scene.parts[0]).cframe = transform;
		let eye = transform.transform_point3(Vec3::new(0.0, 0.0, 10.0));
		let layers = Layers { part_blended: vec![3, 0], ..Default::default() };
		let pane = Pane::single(&scene, &layers, 3, eye).unwrap();
		let look = transform.transform_vector3(Vec3::NEG_Z);
		assert!((pane.front(look, 0.1).unwrap() - 9.5).abs() < 1e-4);
		assert_eq!(pane.front(look, 10.0), None);
		assert_eq!(pane.front(-look, 0.1), None);
		assert_eq!(pane.front(look + Vec3::Y, 0.1), None);
		assert_eq!(pane.front(Vec3::X, 0.1), None);
		let mixed = Layers { part_blended: vec![2, 1], ..Default::default() };
		assert!(Pane::single(&scene, &mixed, 3, eye).is_none());
		std::sync::Arc::make_mut(&mut scene.parts[0]).double_sided = true;
		assert!(Pane::single(&scene, &layers, 3, eye).is_none());
	}

	#[test]
	fn a_light_may_reach_only_part_of_a_pane_against_the_sky() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		let mut model = ModelBuilder::new("Pane");
		let pane = model.part(&PartSpec { transparency: 0.5, size: Vec3::new(30.0, 10.0, 1.0), ..Default::default() });
		for range in [2.0f32, 30.0] {
			model.child(pane, InstanceBuilder::new("PointLight").with_property("Range", range).with_property("Brightness", 1.0f32));
		}
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-pane-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 60.0 }.place(None, 3, 1);
		let mut layers = Layers { width: 3, height: 1, opaque: vec![0; 3], depth: vec![0.0; 3], blended: vec![1; 3], cut: None, part_blended: vec![3] };
		let count = |layers: &Layers, maps| view(&scene, &analysis, &[], &camera, layers, &Quality::of_scale(21, None, false), false, maps);
		let sky = count(&layers, true);
		assert_eq!(sky.part_blended_light, HashMap::from([(0, 4.0)]));
		assert_eq!(sky.pane_light, 4.0);
		assert!(sky.light_pixels.is_empty() && sky.part_light_pixels.is_empty());
		assert_eq!(sky.lights, [0, 0, 0]);
		assert_eq!(count(&layers, false).part_blended_light, sky.part_blended_light);
		layers.blended[1] = 0;
		layers.part_blended[0] = 2;
		assert_eq!(count(&layers, false).part_blended_light, HashMap::from([(0, 2.0)]));
		// With opaque depth the face replaces the proxy without adding a second charge.
		layers.opaque.fill(1);
		layers.depth.fill(camera.near / 11.0);
		let backed = count(&layers, false);
		assert_eq!(backed.part_blended_light, HashMap::from([(0, 2.0)]));
		assert_eq!(backed.pane_light, 2.0);
		assert_eq!(backed.light_pixels.values().sum::<u64>(), 4);
		layers.opaque[0] = 0;
		let mixed = count(&layers, false);
		assert_eq!(mixed.pane_light, 2.0);
		assert_eq!(mixed.part_blended_light, HashMap::from([(0, 2.0)]));
		layers.opaque.fill(1);
		layers.depth.fill(camera.near / 50.0);
		layers.blended[1] = 1;
		layers.part_blended[0] = 3;
		let far_wall = count(&layers, false);
		assert!(far_wall.light_pixels.is_empty());
		assert_eq!(far_wall.pane_light, 4.0);
		assert_eq!(far_wall.part_blended_light, sky.part_blended_light);
	}

	#[test]
	fn only_lights_reaching_a_receiver_fill_the_camera_cells() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use rbx_dom_weak::InstanceBuilder;
		let mut model = ModelBuilder::new("Lights");
		let part = model.part(&PartSpec { transparency: 0.5, ..Default::default() });
		for i in 0..9 {
			model.child(part, InstanceBuilder::new("PointLight").with_property("Range", 2.0f32).with_property("Shadows", i < 3));
		}
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-light-test")) });
		let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 60.0 }.place(None, 1, 1);
		let count = |layers: &Layers| view(&scene, &analysis, &[], &camera, layers, &Quality::of_scale(21, None, false), true, false);
		let mut layers = Layers { width: 1, height: 1, opaque: vec![1], depth: vec![camera.near / 4.0], blended: vec![0], cut: None, part_blended: vec![0] };
		let wall = count(&layers);
		assert_eq!((wall.lamps.len(), wall.cluster_overflow_cells, wall.cluster_overflow_excess, wall.shadow_excess_hits), (9, 0, 0, 0));
		layers.depth[0] = camera.near / 12.0;
		let lit = count(&layers);
		assert_eq!((lit.cluster_overflow_cells, lit.cluster_overflow_excess, lit.shadow_excess_hits), (1, 1, 2));
		layers.opaque[0] = 0;
		layers.depth[0] = 0.0;
		layers.blended[0] = 1;
		layers.part_blended[0] = 1;
		let pane = count(&layers);
		assert_eq!((pane.cluster_overflow_cells, pane.cluster_overflow_excess, pane.shadow_excess_hits), (1, 1, 0));
	}

	#[test]
	fn light_cells_move_with_the_camera() {
		for eye in [Vec3::ZERO, Vec3::new(4.0, 4.0, 0.0)] {
			let rays = Rays { eye, right: Vec3::X, up: Vec3::Y, look: Vec3::NEG_Z, near: 0.1, across: Vec::new() };
			let lamps = [(eye + rays.look * 28.0, 8.0); 32];
			assert_eq!(rays.cluster_overflow(&lamps[..8]), (0, 0));
			assert_eq!(rays.cluster_overflow(&lamps[..9]), (27, 27));
			assert_eq!(rays.cluster_overflow(&lamps), (27, 648));
		}
	}

	#[test]
	fn direct_setup_includes_a_sphere_touching_the_voxel_handoff() {
		let light = LightVolume { index: 0, shadows: false, position: Vec3::new(372.0, 0.0, 496.0), range: 20.0, cone: None };
		assert!(light.direct(Vec3::ZERO));
		assert!(!light.direct(Vec3::NEG_X));
	}

	#[test]
	fn lights_hold_what_their_range_and_cone_hold() {
		let point = LightVolume { index: 0, shadows: false, position: Vec3::ZERO, range: 10.0, cone: None };
		assert!(point.holds(Vec3::new(0.0, 9.0, 0.0)) && !point.holds(Vec3::new(0.0, 11.0, 0.0)));
		let spot = LightVolume { index: 0, shadows: false, position: Vec3::ZERO, range: 10.0, cone: Some((Vec3::NEG_Y, 45f32.to_radians().cos())) };
		assert!(spot.holds(Vec3::new(1.0, -5.0, 0.0)) && !spot.holds(Vec3::new(6.0, -5.0, 0.0)) && !spot.holds(Vec3::new(0.0, 5.0, 0.0)));
	}
}
