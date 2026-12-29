//! Sky-derived lighting: the skybox cube, its light along six axes, a prefiltered
//! specular cube, the split-sum BRDF lookup table, and the sun's direction and colour.
//!
//! Cube faces are filled through [`cube_direction`] — the texel → direction table every graphics
//! API shares — from [`roblox_sky_direction`], Roblox's skybox face layout, so the hardware lookup
//! returns Roblox's sky for any direction.

use glam::{Vec2, Vec3, Vec4};
use rayon::prelude::*;

use super::scene_scale::WHITE_RADIANCE;

#[doc(hidden)]
pub use r_object_scene::render::environment::in_scene;
pub use in_scene::{moon_direction, sun_direction};

/// Linear RGB radiance images for the six cube faces in API order (+X, -X, +Y, -Y, +Z, -Z).
#[derive(Clone)]
pub struct CubeImage {
	pub size: u32,
	pub faces: [Vec<Vec3>; 6],
}

/// The direction of texel (s, t) of a cube face (s, t in 0..1, t downward).
pub fn cube_direction(face: usize, s: f32, t: f32) -> Vec3 {
	let sc = 2.0 * s - 1.0;
	let tc = 2.0 * t - 1.0;
	let direction = match face {
		0 => Vec3::new(1.0, -tc, -sc),
		1 => Vec3::new(-1.0, -tc, sc),
		2 => Vec3::new(sc, 1.0, tc),
		3 => Vec3::new(sc, -1.0, -tc),
		4 => Vec3::new(sc, -tc, 1.0),
		_ => Vec3::new(-sc, -tc, -1.0),
	};
	direction.normalize()
}

/// The cube face and (s, t) a direction samples.
pub fn cube_lookup(direction: Vec3) -> (usize, f32, f32) {
	let a = direction.abs();
	let (face, sc, tc, ma) = if a.x >= a.y && a.x >= a.z {
		if direction.x > 0.0 { (0, -direction.z, -direction.y, a.x) } else { (1, direction.z, -direction.y, a.x) }
	} else if a.y >= a.z {
		if direction.y > 0.0 { (2, direction.x, direction.z, a.y) } else { (3, direction.x, -direction.z, a.y) }
	} else if direction.z > 0.0 {
		(4, direction.x, -direction.y, a.z)
	} else {
		(5, -direction.x, -direction.y, a.z)
	};
	(face, (sc / ma + 1.0) * 0.5, (tc / ma + 1.0) * 0.5)
}

/// Roblox's skybox: which Sky image (Bk, Dn, Ft, Lf, Rt, Up = 0..5) a direction falls on, and
/// where (u right, v down) in it. Measured on Studio's default sky (`sky-faces`,
/// tools/analysis/sky_faces.py, correlation ≥ 0.987): Ft at -Z and Bk at +Z, upright seen from
/// inside; Lf at +X and Rt at -X (named from the viewer's back, as many skybox formats do); Up and
/// Dn turned a quarter turn (u runs towards -Z, v towards -X on Up and +X on Dn).
pub fn roblox_sky_direction(direction: Vec3) -> (usize, f32, f32) {
	let a = direction.abs();
	let (image, u, v) = if a.x >= a.y && a.x >= a.z {
		if direction.x > 0.0 {
			// Lf: looking +X, right is +Z
			(3, direction.z / a.x, -direction.y / a.x)
		} else {
			// Rt: looking -X, right is -Z
			(4, -direction.z / a.x, -direction.y / a.x)
		}
	} else if a.y >= a.z {
		if direction.y > 0.0 {
			(5, -direction.z / a.y, -direction.x / a.y)
		} else {
			(1, -direction.z / a.y, direction.x / a.y)
		}
	} else if direction.z > 0.0 {
		// Bk: looking +Z, right is -X
		(0, -direction.x / a.z, -direction.y / a.z)
	} else {
		// Ft: looking -Z, right is +X
		(2, direction.x / a.z, -direction.y / a.z)
	};
	(image, (u + 1.0) * 0.5, (v + 1.0) * 0.5)
}

/// A decoded sky face, row-major.
pub struct SkyFace {
	pub width: u32,
	pub height: u32,
	pub pixels: SkyPixels,
	/// Whether some of it is see-through (r_object_image::Image::has_alpha)
	pub has_alpha: bool,
}

/// A sky face's texels: their linear radiance, or an 8-bit image's RGBA texels with the radiance of
/// each channel value, worked out as a texel is read (the same floats: a 1024² face held as radiance
/// took 12 MB, and the default sky's six faces with their copies 130 MB while its maps were made).
pub enum SkyPixels {
	Radiance(Vec<Vec3>),
	Texels { rgba: Vec<u8>, radiance: Box<[f32; 256]> },
}

impl SkyFace {
	/// The RGBA8 texels of a face made from them.
	pub fn texels(&self) -> Option<&[u8]> {
		match &self.pixels {
			SkyPixels::Texels { rgba, .. } => Some(rgba),
			SkyPixels::Radiance(_) => None,
		}
	}

	/// The radiance of texel (x, y).
	pub fn texel(&self, x: u32, y: u32) -> Vec3 {
		let index = (y * self.width + x) as usize;
		match &self.pixels {
			SkyPixels::Radiance(pixels) => pixels[index],
			SkyPixels::Texels { rgba, radiance } => Vec3::new(radiance[rgba[index * 4] as usize], radiance[rgba[index * 4 + 1] as usize], radiance[rgba[index * 4 + 2] as usize]),
		}
	}

	fn sample(&self, u: f32, v: f32) -> Vec3 {
		self.between(u, v, |x, y| self.texel(x, y))
	}

	/// The alpha at (u, v), filtered on its own as the colour is; 1 for an image without see-through parts, whose texels can hold
	/// something else there.
	fn sample_alpha(&self, u: f32, v: f32) -> Vec3 {
		if !self.has_alpha {
			return Vec3::ONE;
		}
		let texels = self.texels().unwrap_or_default();
		self.between(u, v, |x, y| Vec3::splat(texels.get(((y * self.width + x) * 4 + 3) as usize).map_or(1.0, |&alpha| alpha as f32 / 255.0)))
	}

	/// What `texel` gives at (u, v), linearly between the middles of the four texels round it, the face's edges held.
	fn between(&self, u: f32, v: f32, texel: impl Fn(u32, u32) -> Vec3) -> Vec3 {
		let x = (u * self.width as f32 - 0.5).clamp(0.0, self.width as f32 - 1.0);
		let y = (v * self.height as f32 - 0.5).clamp(0.0, self.height as f32 - 1.0);
		let (x0, y0) = (x.floor() as u32, y.floor() as u32);
		let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
		let (fx, fy) = (x - x0 as f32, y - y0 as f32);
		let top = texel(x0, y0).lerp(texel(x1, y0), fx);
		let bottom = texel(x0, y1).lerp(texel(x1, y1), fx);
		top.lerp(bottom, fy)
	}

	/// The radiance at (u, v) with the image's stored values read between its texels, and made light after.
	fn sample_stored(&self, u: f32, v: f32) -> Vec3 {
		let SkyPixels::Texels { rgba, radiance } = &self.pixels else {
			return self.sample(u, v);
		};
		let stored = self.between(u, v, |x, y| {
			let index = ((y * self.width + x) * 4) as usize;
			Vec3::new(rgba[index] as f32, rgba[index + 1] as f32, rgba[index + 2] as f32)
		});
		// (between two steps of 255 the table's own chord, which is less than 0.00001 of white off the square)
		let light = |value: f32| {
			let step = (value as usize).min(254);
			radiance[step] + (radiance[step + 1] - radiance[step]) * (value - step as f32)
		};
		Vec3::new(light(stored.x), light(stored.y), light(stored.z))
	}

	/// The image at `width` x `height` texels, neither more than its own: its stored values averaged over each one's part of
	/// it (whole texels where a side doesn't divide, our own choice), to a whole step of 255. None without stored values.
	fn reduced(&self, width: u32, height: u32) -> Option<SkyFace> {
		let SkyPixels::Texels { rgba, radiance } = &self.pixels else {
			return None;
		};
		let span = |at: u32, own: u32, new: u32| at * own / new..(at + 1) * own / new;
		let mut reduced = Vec::with_capacity((width * height * 4) as usize);
		for y in 0..height {
			for x in 0..width {
				let (across, down) = (span(x, self.width, width), span(y, self.height, height));
				let count = (across.len() * down.len()) as u32;
				let mut sums = [0u32; 4];
				for (row, column) in down.flat_map(|row| across.clone().map(move |column| (row, column))) {
					let index = ((row * self.width + column) * 4) as usize;
					for (sum, &value) in sums.iter_mut().zip(&rgba[index..index + 4]) {
						*sum += u32::from(value);
					}
				}
				reduced.extend(sums.map(|sum| ((sum + count / 2) / count) as u8));
			}
		}
		Some(SkyFace { width, height, pixels: SkyPixels::Texels { rgba: reduced, radiance: radiance.clone() }, has_alpha: self.has_alpha })
	}
}

/// SkyboxOrientation's turn of the skybox: a direction in the world looks along `rotation ·
/// direction` in its images. Rz · Rx · Ry: Sky.SkyboxOrientation "applies rotation **first** around the
/// **Y** axis", environment/skybox "then **X**, and then **Z**", each about the world's axis, so Y spins the
/// sky about a pole that X and Z then tilt ("spin around the **Y** axis (keeping the horizon level), then
/// tilt this axis by setting **X** and **Z**"). Which way a positive angle turns the docs don't say: our
/// own choice is the right-hand rule, as CFrame.Angles turns a part.
pub fn sky_rotation(orientation_degrees: Vec3) -> glam::Mat3 {
	glam::Mat3::from_euler(glam::EulerRot::ZXY, orientation_degrees.z.to_radians(), orientation_degrees.x.to_radians(), orientation_degrees.y.to_radians()).transpose()
}

/// Builds the sky cube from the six Roblox skybox images (Bk, Dn, Ft, Lf, Rt, Up).
pub fn sky_cube(images: &[SkyFace; 6], size: u32, orientation_degrees: Vec3) -> CubeImage {
	let rotation = sky_rotation(orientation_degrees);
	cube_from(size, |_, _, direction| {
		let (image, u, v) = roblox_sky_direction(rotation * direction);
		images[image].sample(u, v)
	})
}

/// The alpha of the skybox images as a cube like [`sky_cube`]'s, in every channel; `None` when all six are solid. Surfaces
/// mirror the sky's light times it, once ([`CubeImage::times`]), where the sky is drawn with its colour as stored times it, so
/// with its square on the light (shaders/sky.wgsl `skybox`); the sky light doesn't heed it (render::recorded_sky_alpha_tests).
pub fn sky_alpha(images: &[SkyFace; 6], size: u32, orientation_degrees: Vec3) -> Option<CubeImage> {
	let rotation = sky_rotation(orientation_degrees);
	images.iter().any(|face| face.has_alpha).then(|| {
		cube_from(size, |_, _, direction| {
			let (image, u, v) = roblox_sky_direction(rotation * direction);
			images[image].sample_alpha(u, v)
		})
	})
}

/// The sky surfaces mirror, a cube of `size` texels a face, from the six images' mirrored levels. All six are taken at the
/// smallest width and height among them, the larger ones averaged as stored, and read between their texels as stored, the light
/// after: so one small image blurs and dims the whole mirrored sky, whichever side it is on, while the sky drawn keeps each
/// image's detail and the sky's light stays the same. Measured on a floor under a custom sky (studio-automation,
/// 3d-light/sky-mirror-sun-w8, -w64, -w256, -bk8, -rt8): one picture of 128 x 128 on four sides and white on the other two shows
/// the same floor with white images of 64 and of 256 texels (within 0.4 of 255), and a floor 9 to 13 % darker with white images
/// of 8. That is 2 % of the light more than there, where today's light between the texels would be 11 % more; six images of
/// other kinds and sizes (-mixed) agree within 1 %. Images smaller than 8 x 8 weren't recorded.
pub fn mirrored_sky_cube(images: &[SkyFace; 6], size: u32, orientation_degrees: Vec3) -> CubeImage {
	let smallest = |side: fn(&SkyFace) -> u32| images.iter().map(side).min().unwrap_or(1).max(1);
	let (width, height) = (smallest(|image| image.width), smallest(|image| image.height));
	// (images of one size, none smaller than the cube's faces, are read at their texels' middles: nothing lies between)
	let as_they_are = width.min(height) >= size && images.iter().all(|image| (image.width, image.height) == (width, height));
	let reduced: Option<Vec<SkyFace>> = if as_they_are { None } else { images.iter().map(|image| image.reduced(width, height)).collect() };
	let Some(reduced) = reduced else {
		return sky_cube(images, size, orientation_degrees);
	};
	let rotation = sky_rotation(orientation_degrees);
	cube_from(size, |_, _, direction| {
		let (image, u, v) = roblox_sky_direction(rotation * direction);
		reduced[image].sample_stored(u, v)
	})
}

/// A cube of `size` texels a face from each texel's face, index on it and direction, the texels in
/// parallel.
fn cube_from(size: u32, texel: impl Fn(usize, usize, Vec3) -> Vec3 + Sync) -> CubeImage {
	let faces: Vec<Vec<Vec3>> = (0..6)
		.map(|face| {
			(0..size * size)
				.into_par_iter()
				.map(|index| {
					let (x, y) = (index % size, index / size);
					texel(face, index as usize, cube_direction(face, (x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32))
				})
				.collect()
		})
		.collect();
	CubeImage { size, faces: faces.try_into().unwrap_or_else(|_| unreachable!()) }
}

/// A plain sky's radiance at a direction's `height` (its y, 1 straight up): from `horizon` to `zenith` above it and to `ground`
/// below it.
pub fn gradient(height: f32, zenith: Vec3, horizon: Vec3, ground: Vec3) -> Vec3 {
	if height >= 0.0 { horizon.lerp(zenith, height.powf(0.6)) } else { horizon.lerp(ground, (-height).powf(0.4)) }
}

/// A plain sky for when no skybox images are available: a vertical gradient.
pub fn gradient_cube(size: u32, zenith: Vec3, horizon: Vec3, ground: Vec3) -> CubeImage {
	let faces: Vec<Vec<Vec3>> = (0..6)
		.map(|face| {
			let mut pixels = Vec::with_capacity((size * size) as usize);
			for y in 0..size {
				for x in 0..size {
					let direction = cube_direction(face, (x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
					pixels.push(gradient(direction.y, zenith, horizon, ground));
				}
			}
			pixels
		})
		.collect();
	CubeImage { size, faces: faces.try_into().unwrap_or_else(|_| unreachable!()) }
}

impl CubeImage {
	pub fn sample(&self, direction: Vec3) -> Vec3 {
		let (face, s, t) = cube_lookup(direction);
		let size = self.size;
		let x = ((s * size as f32) as u32).min(size - 1);
		let y = ((t * size as f32) as u32).min(size - 1);
		self.faces[face][(y * size + x) as usize]
	}

	/// Bilinear lookup that continues across face edges (a texel beyond an edge is the neighbouring
	/// face's texel in that direction), like a GPU's seamless cube filtering: what [`Bordered`] looks up.
	#[cfg(test)]
	fn sample_bilinear(&self, direction: Vec3) -> Vec3 {
		let (face, s, t) = cube_lookup(direction);
		let size = self.size as f32;
		let (x, y) = (s * size - 0.5, t * size - 0.5);
		let (x0, y0) = (x.floor(), y.floor());
		let (fx, fy) = (x - x0, y - y0);
		let texel = |xi: f32, yi: f32| -> Vec3 {
			if xi >= 0.0 && yi >= 0.0 && xi < size && yi < size {
				self.faces[face][(yi as u32 * self.size + xi as u32) as usize]
			} else {
				self.sample(cube_direction(face, (xi + 0.5) / size, (yi + 0.5) / size))
			}
		};
		let top = texel(x0, y0).lerp(texel(x0 + 1.0, y0), fx);
		let bottom = texel(x0, y0 + 1.0).lerp(texel(x0 + 1.0, y0 + 1.0), fx);
		top.lerp(bottom, fy)
	}

	/// Whether it is one colour all over.
	fn is_even(&self) -> bool {
		let first = self.faces[0].first().copied().unwrap_or_default();
		self.faces.iter().flatten().all(|texel| texel.abs_diff_eq(first, 1e-6))
	}

	/// Every texel times the time of day's tint along its direction ([`tint_at`]).
	pub fn tinted(&self, tint: (Vec3, Vec3)) -> CubeImage {
		cube_from(self.size, |face, index, direction| self.faces[face][index] * tint_at(tint, direction))
	}

	/// Every texel times `other`'s, a cube of the same size.
	pub fn times(mut self, other: &CubeImage) -> CubeImage {
		self.faces.iter_mut().zip(&other.faces).for_each(|(face, other)| face.iter_mut().zip(other).for_each(|(texel, other)| *texel *= *other));
		self
	}

	/// The sky a surface mirrors under the time of day's tint: where the sky is drawn at T of its daytime light, the one
	/// mirrored has T squared of it, per channel and at the height mirrored (the faint light on top of it is shaders/mesh.wgsl's
	/// MIRROR_GLOW, with what is still unsure). Measured on a white Metal and a black SmoothPlastic ball under
	/// the default sky alone, at 16 pairs of an hour from 17:45 to 6:15 and a latitude, recorded with our own automation tool
	/// (studio-automation, 3d-light/lane-sky-balls-*), against the sky drawn in the same picture: the metal a mean 1.7 of 255 off
	/// on the 11 the rule was chosen on and 2.1 on the five others, where a mirror of the sky as drawn is 77 and 96 off.
	pub fn mirrored(&self, tint: (Vec3, Vec3)) -> CubeImage {
		cube_from(self.size, |face, index, direction| {
			let drawn = tint_at(tint, direction);
			self.faces[face][index] * drawn * drawn
		})
	}

	/// Box-filtered half-size cube.
	pub fn downsample(&self) -> CubeImage {
		let size = (self.size / 2).max(1);
		let faces: Vec<Vec<Vec3>> = self
			.faces
			.iter()
			.map(|face| {
				let mut pixels = Vec::with_capacity((size * size) as usize);
				for y in 0..size {
					for x in 0..size {
						let at = |dx: u32, dy: u32| face[((y * 2 + dy).min(self.size - 1) * self.size + (x * 2 + dx).min(self.size - 1)) as usize];
						pixels.push((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) * 0.25);
					}
				}
				pixels
			})
			.collect();
		CubeImage { size, faces: faces.try_into().unwrap_or_else(|_| unreachable!()) }
	}

	/// The sky light along the six axes, +X, -X, +Y, -Y, +Z, -Z: the clamped-cosine average of the
	/// cube's texels (by solid angle) around each axis, what a surface of albedo 1 facing that way
	/// reflects (irradiance / π; a uniform sky gives its radiance). Studio's sky light is this ambient
	/// cube of the sky box-filtered to 4 x 4 texels a face, blended by the normal's squared
	/// components (shaders/common.wgsl `sky_light`; notes/render.md "Sky").
	/// Each texel counts by the cosine at its middle and the exact solid angle of its square ([`solid_angle`]): so a Roblox
	/// client weighs them, freely fitted to eight pictures as skyboxes on one face and on all six (0.0592 of the light for a
	/// middle texel of the face straight on, where the middle's own solid angle gives 0.0607; ro-sky-1224 takeC, takeE, takeF).
	pub fn ambient_cube(&self) -> [Vec3; 6] {
		let axes = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
		let mut light = [Vec3::ZERO; 6];
		let mut weights = [0.0f32; 6];
		let size = self.size;
		for face in 0..6 {
			for y in 0..size {
				for x in 0..size {
					let s = (x as f32 + 0.5) / size as f32;
					let t = (y as f32 + 0.5) / size as f32;
					let (sc, tc) = (2.0 * s - 1.0, 2.0 * t - 1.0);
					let weight = solid_angle([sc, tc], 1.0 / size as f32);
					let direction = cube_direction(face, s, t);
					let color = self.faces[face][(y * size + x) as usize];
					for (index, axis) in axes.iter().enumerate() {
						let cosine = axis.dot(direction).max(0.0) * weight;
						light[index] += color * cosine;
						weights[index] += cosine;
					}
				}
			}
		}
		std::array::from_fn(|index| light[index] / weights[index])
	}
}

/// The sky's light along the six axes ([`CubeImage::ambient_cube`]) under the time of day's tint: a face up takes it at the square of
/// the tint above the horizon, one down at the square of the tint below, and one sideways at the mean of the two squares, however
/// much of its light comes from above.
pub fn tinted_light(light: [Vec3; 6], (above, below): (Vec3, Vec3)) -> [Vec3; 6] {
	let (above, below) = (above * above, below * below);
	let sideways = (above + below) * 0.5;
	let [right, left, up, down, back, front] = light;
	[right * sideways, left * sideways, up * above, down * below, back * sideways, front * sideways]
}

/// The solid angle of a square on a cube's face one unit away, `half` to each side of `middle`.
fn solid_angle(middle: [f32; 2], half: f32) -> f32 {
	let corner = |x: f32, y: f32| (x * y).atan2((x * x + y * y + 1.0).sqrt());
	let [x, y] = middle;
	corner(x + half, y + half) - corner(x - half, y + half) - corner(x + half, y - half) + corner(x - half, y - half)
}

fn hammersley(index: u32, count: u32) -> Vec2 {
	Vec2::new(index as f32 / count as f32, index.reverse_bits() as f32 * 2.328_306_4e-10)
}

fn importance_sample_ggx(xi: Vec2, roughness: f32, normal: Vec3) -> Vec3 {
	let (tangent, bitangent) = tangent_frame(normal);
	about(ggx_half(xi, roughness), normal, tangent, bitangent)
}

/// A GGX half vector about +Z.
fn ggx_half(xi: Vec2, roughness: f32) -> Vec3 {
	let a = roughness * roughness;
	let phi = 2.0 * std::f32::consts::PI * xi.x;
	let cos_theta = ((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y)).sqrt();
	let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
	Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta)
}

/// The tangent and bitangent a half vector about +Z is turned about `normal` with.
fn tangent_frame(normal: Vec3) -> (Vec3, Vec3) {
	let up = if normal.z.abs() < 0.999 { Vec3::Z } else { Vec3::X };
	let tangent = up.cross(normal).normalize();
	(tangent, normal.cross(tangent))
}

fn about(h: Vec3, normal: Vec3, tangent: Vec3, bitangent: Vec3) -> Vec3 {
	(tangent * h.x + bitangent * h.y + normal * h.z).normalize()
}

/// The specular mip chain: level 0 is the sky at 128 texels a side, each further level half the size and GGX-filtered
/// (N = V = R) at roughness `i / (levels - 1)` from the level before it, so the blur accumulates down the chain: 6
/// levels, looked up at lod 0.375 + 4.5 · roughness (shaders/mesh.wgsl), explain metal spheres of roughness 0..1 under
/// Studio's sky (ibl-spheres; a quarter of a level less since the levels are kept as they are here). The
/// first blurred level is filtered from the half-size mip of the sky's own light, each further one from the mip of the stored level
/// before it, and every level is kept as Roblox's client keeps it ([`kept_level`]).
pub fn prefilter_specular(source: &CubeImage, levels: u32) -> Vec<CubeImage> {
	let [chain] = prefilter_specular_all([source], levels);
	chain
}

/// The half vectors each texel of [`prefilter_specular_all`] is averaged over
const SPECULAR_SAMPLES: usize = 128;

/// A number for each of a texel's half vectors
type PerSample<T> = [T; SPECULAR_SAMPLES];

/// A cube's faces, each with the texels just past its edges round it, one row of one face after another: a texel between four
/// of them is found without asking for each whether it lies on another face.
struct Bordered {
	/// A face's texels in a row, those past its edges too
	stride: usize,
	texels: Vec<Vec4>,
}

impl Bordered {
	fn new(cube: &CubeImage) -> Self {
		let (size, stride) = (cube.size as i32, cube.size as usize + 2);
		let mut texels = Vec::with_capacity(6 * stride * stride);
		for (face, own) in cube.faces.iter().enumerate() {
			for y in -1..=size {
				for x in -1..=size {
					let inside = (0..size).contains(&x) && (0..size).contains(&y);
					let texel = if inside { own[(y * size + x) as usize] } else { cube.sample(cube_direction(face, (x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32)) };
					texels.push(texel.extend(0.0));
				}
			}
		}
		Self { stride, texels }
	}

	/// The colour `x` and `y` of the way from the texel `at` to the ones beside and under it.
	fn between(&self, at: usize, x: f32, y: f32) -> Vec4 {
		let (top, bottom) = (&self.texels[at..at + 2], &self.texels[at + self.stride..at + self.stride + 2]);
		top[0].lerp(top[1], x).lerp(bottom[0].lerp(bottom[1], x), y)
	}
}

/// Where a texel's samples fall in a [`Bordered`] cube, and what each weighs: N·L, 0 or less for one that counts for nothing.
struct Mirrored {
	at: PerSample<i32>,
	x: PerSample<f32>,
	y: PerSample<f32>,
	n_dot_l: PerSample<f32>,
}

impl Mirrored {
	/// The view along `normal` mirrored in each of the half vectors about +Z (their x, y and z), looked up in a cube of `size`
	/// texels a side. Short loops without a branch, which the compiler works out several samples at a time: all in one, it does
	/// not (WebAssembly).
	fn new(halves: &[PerSample<f32>; 3], normal: Vec3, size: u32) -> Self {
		let (tangent, bitangent) = tangent_frame(normal);
		let (side, stride) = (size as f32, size as i32 + 2);
		let mut mirrored = Self { at: [0; SPECULAR_SAMPLES], x: [0.0; SPECULAR_SAMPLES], y: [0.0; SPECULAR_SAMPLES], n_dot_l: [0.0; SPECULAR_SAMPLES] };
		let mut directions = [[0.0f32; SPECULAR_SAMPLES]; 3];
		for index in 0..SPECULAR_SAMPLES {
			// (as `about` and Vec3's own operators work it out, to the bit)
			let turned = |tangent: f32, bitangent: f32, normal: f32| tangent * halves[0][index] + bitangent * halves[1][index] + normal * halves[2][index];
			let (x, y, z) = (turned(tangent.x, bitangent.x, normal.x), turned(tangent.y, bitangent.y, normal.y), turned(tangent.z, bitangent.z, normal.z));
			let shorter = 1.0 / (x * x + y * y + z * z).sqrt();
			let (x, y, z) = (x * shorter, y * shorter, z * shorter);
			let twice = 2.0 * (normal.x * x + normal.y * y + normal.z * z);
			let (x, y, z) = (twice * x - normal.x, twice * y - normal.y, twice * z - normal.z);
			mirrored.n_dot_l[index] = normal.x * x + normal.y * y + normal.z * z;
			(directions[0][index], directions[1][index], directions[2][index]) = (x, y, z);
		}
		// (cube_lookup)
		let (mut face, mut across, mut down) = ([0i32; SPECULAR_SAMPLES], [0.0f32; SPECULAR_SAMPLES], [0.0f32; SPECULAR_SAMPLES]);
		for index in 0..SPECULAR_SAMPLES {
			let (x, y, z) = (directions[0][index], directions[1][index], directions[2][index]);
			let (wide, tall, deep) = (x.abs(), y.abs(), z.abs());
			let along_x = (wide >= tall) & (wide >= deep);
			let along_y = tall >= deep;
			let pick = |x: f32, y: f32, z: f32| {
				let other = if along_y { y } else { z };
				if along_x { x } else { other }
			};
			let ahead = pick(x, y, z) > 0.0;
			let other = if along_y { 2 } else { 4 };
			face[index] = if along_x { 0 } else { other } + if ahead { 0 } else { 1 };
			let longest = pick(wide, tall, deep);
			across[index] = pick(if ahead { -z } else { z }, x, if ahead { x } else { -x }) / longest;
			down[index] = pick(-y, if ahead { z } else { -z }, -y) / longest;
		}
		// (`floor` is a call for a processor without SSE4.1)
		let floor = |value: f32| {
			let cut = value as i32;
			cut - i32::from(value < cut as f32)
		};
		for index in 0..SPECULAR_SAMPLES {
			let (x, y) = ((across[index] + 1.0) * 0.5 * side - 0.5, (down[index] + 1.0) * 0.5 * side - 0.5);
			let (column, row) = (floor(x), floor(y));
			(mirrored.x[index], mirrored.y[index]) = (x - column as f32, y - row as f32);
			mirrored.at[index] = (face[index] * stride + row + 1) * stride + column + 1;
		}
		mirrored
	}
}

/// [`prefilter_specular`] of cubes of one size together: each sample's direction is worked out once
/// for all of them, and every level's rows are filtered in parallel (a clip whose Lighting changes
/// filters a chain, and the haze's, each frame).
pub fn prefilter_specular_all<const N: usize>(sources: [&CubeImage; N], levels: u32) -> [Vec<CubeImage>; N] {
	let mut chains: [Vec<CubeImage>; N] = sources.map(|source| vec![source.clone()]);
	let even = sources.iter().all(|source| source.is_even());
	for level in 1..levels as usize {
		if even && level == 1 {
			for (chain, source) in chains.iter_mut().zip(sources) {
				chain.push(cube_from((source.size / 2).max(1), |face, _, direction| kept_of_even_sky(source.faces[0][0], face, direction)));
			}
			continue;
		}
		let roughness = level as f32 / (levels - 1) as f32;
		let mips: [CubeImage; N] = std::array::from_fn(|index| chains[index][level - 1].downsample());
		let size = mips.first().map_or(1, |mip| mip.size);
		assert!(mips.iter().all(|mip| mip.size == size), "cubes of one size");
		let mips = mips.map(|mip| Bordered::new(&mip));
		let halves: PerSample<Vec3> = std::array::from_fn(|index| ggx_half(hammersley(index as u32, SPECULAR_SAMPLES as u32), roughness));
		let halves = [halves.map(|half| half.x), halves.map(|half| half.y), halves.map(|half| half.z)];
		let rows: Vec<[Vec<Vec3>; N]> = (0..6 * size)
			.into_par_iter()
			.map(|row| {
				let (face, y) = ((row / size) as usize, row % size);
				let mut pixels: [Vec<Vec3>; N] = std::array::from_fn(|_| Vec::with_capacity(size as usize));
				for x in 0..size {
					let normal = cube_direction(face, (x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
					let mirrored = Mirrored::new(&halves, normal, size);
					let mut sums = [Vec4::ZERO; N];
					let mut weight = 0.0;
					for index in 0..SPECULAR_SAMPLES {
						let n_dot_l = mirrored.n_dot_l[index];
						if n_dot_l > 0.0 {
							for (sum, mip) in sums.iter_mut().zip(&mips) {
								*sum += mip.between(mirrored.at[index] as usize, mirrored.x[index], mirrored.y[index]) * n_dot_l;
							}
							weight += n_dot_l;
						}
					}
					for (pixels, sum) in pixels.iter_mut().zip(sums) {
						pixels.push(if weight > 0.0 { sum.truncate() / weight } else { Vec3::ZERO });
					}
				}
				pixels
			})
			.collect();
		for (index, chain) in chains.iter_mut().enumerate() {
			let faces: [Vec<Vec3>; 6] =
				std::array::from_fn(|face| rows[face * size as usize..(face + 1) * size as usize].iter().flat_map(|row| row[index].iter().map(move |&texel| kept_level(texel, level))).collect());
			chain.push(CubeImage { size, faces });
		}
	}
	for sky in chains.iter_mut().filter_map(|chain| chain.first_mut()) {
		sky.faces.par_iter_mut().flatten().for_each(|texel| *texel = kept_level(*texel, 0));
	}
	chains
}

/// What Roblox's client keeps of a texel of the mirrored sky's `level`: R11G11B10 of its light in white's own ([`WHITE_RADIANCE`]),
/// and of the first blurred level [`FILTERED_STEPS`] whole steps less. White's light is 1, which is a step: the sky's own level keeps
/// it, and the first blurred one, its weights a hair under 1 together, falls to the step below. A further level is filtered from
/// stored texels: where they are all alike it keeps them, elsewhere rounding takes half a step more on average at every level.
fn kept_level(color: Vec3, level: usize) -> Vec3 {
	let light = color / WHITE_RADIANCE;
	if level == 1 { steps_less(stored(light * 0.999_99), FILTERED_STEPS) * WHITE_RADIANCE } else { stored(light * 1.000_01) * WHITE_RADIANCE }
}

/// What the first blurred level keeps of a sky that is `color` all over, towards `direction` on this `face` of the cube: its light as the sky's
/// own level stores it, whole steps lower. On the cube's four sides it is the three of [`kept_level`] under a white sky. On its top and bottom
/// it is two, and one nearer than 25.5 degrees to straight up or down: balls of Glass under it show a mean loss of 0.5 to 0.8 steps within 12
/// degrees of the pole (in blue beside green), 1.2 from 12 to 21, 1.8 from 30 to 39 and 3.0 from 51 on, up and down alike to 0.4 of one. At the pole
/// itself it is no less: a Metal plate seen from 20 studs over it mirrors 16 degrees round straight up, one seen from 150 the 2 degrees next to it,
/// and the one is as bright beside the other from the middle out, to 0.3 % under a white sky, where a step is 0.8 % of red and green and 1.6 % of blue.
/// (A sky of many levels loses the same in every direction, 2.2 to 2.6 steps from the pole to the horizon.) A sky of [89, 169, 226], whose light lies between
/// two steps, loses the one step too: a Metal plate seen from 20 studs over it keeps 0.987, 0.979 and 0.971 of its red, green and blue
/// (0.986, 0.987 and 0.975 here; counted from the light before it is stored, 0.994, 0.996 and 0.995).
/// Source: studio-automation measure-doc/rules-packs and rules-rest (2026-12-24, four balls and a plate, two takes each)
fn kept_of_even_sky(color: Vec3, face: usize, direction: Vec3) -> Vec3 {
	let from_pole = direction.y.abs().min(1.0).acos().to_degrees();
	let steps = match face {
		2 | 3 if from_pole < 25.5 => 1,
		2 | 3 => 2,
		_ => FILTERED_STEPS + 1,
	};
	steps_less(stored(color / WHITE_RADIANCE * 1.000_01), steps) * WHITE_RADIANCE
}

/// A stored light ([`stored`]) this many whole steps of R11G11B10 lower.
fn steps_less(kept: Vec3, steps: u32) -> Vec3 {
	let less = |value: f32, step: u32| f32::from_bits(value.to_bits().saturating_sub(steps * step));
	Vec3::new(less(kept.x, 0x2_0000), less(kept.y, 0x2_0000), less(kept.z, 0x4_0000))
}

/// The whole steps of R11G11B10 the first blurred level of the mirrored sky loses beside the one that rounding it towards zero takes.
/// Under an even white sky slabs of Glass at Reflectance 1 show 0.9783 of the sky's red and green and 0.9559 of its blue (twelve colours,
/// two takes, studio-automation avprobe6): the level keeps 0.9766 and 0.9531 of it, and the ninth of the sky's own level that Glass reads
/// with it brings that to 0.979 and 0.958. A white sky loses nothing further down: its image on surfaces of roughness 0.2 to 0.8 has 0.975 to
/// 0.978 of green in blue (studio-automation low-angle), here 0.976 at every level.
///
/// The default sky does, half a step a level, as its haze shows: an Atmosphere of Offset 1 takes it from the last level, of
/// which Roblox shows 0.948, 0.950 and 0.917 of the red, green and blue on far pillars (recorded_atmosphere_offset_1); here 0.953, 0.952 and
/// 0.912, and with the two steps taken from every level's own light 0.976, 0.972 and 0.953, 2.7 of 255 too bright. That sky
/// on SmoothPlastic at roughness 0.4 is right to 0.3 % this way and 0.9 % that way (studio-automation grid-20261225T121626).
///
/// A sky of one even colour loses fewer straight up and down: [`kept_of_even_sky`].
const FILTERED_STEPS: u32 = 2;

/// What an R11G11B10 float texel keeps of a colour: its mantissas cut to 6 bits (red, green) and 5
/// (blue), rounded towards zero, a mean loss of 0.35 · 2⁻⁶ and 0.35 · 2⁻⁵ (as Studio's bloom levels
/// keep theirs, shaders/bloom.wgsl).
pub fn stored(color: Vec3) -> Vec3 {
	let cut = |value: f32, mask: u32| f32::from_bits(value.max(0.0).to_bits() & mask);
	Vec3::new(cut(color.x, 0xfffe_0000), cut(color.y, 0xfffe_0000), cut(color.z, 0xfffc_0000))
}

/// Split-sum BRDF table (Karis 2013): x = roughness, y = N·V (texel centres) → (scale, bias) of F0. GGX with
/// α = roughness² and the height-correlated Smith visibility (Heitz 2014).
pub fn brdf_lut(size: u32) -> Vec<[f32; 2]> {
	// (so few that the mirrored share is up to 6.5 % over the exact one at a low angle: mesh.wgsl's `sky_fresnel_by_angle` is measured over
	// this table and goes with it)
	let samples = 512;
	// (a column's texels share their roughness, so its half vectors)
	let at = |index: u32| (index as f32 + 0.5) / size as f32;
	let angles: Vec<f32> = (0..size).map(at).collect();
	let columns: Vec<Vec<[f32; 2]>> = (0..size).into_par_iter().map(|x| split_sums_over(&ggx_halves(at(x), samples), at(x), &angles)).collect();
	(0..size as usize).flat_map(|y| columns.iter().map(move |column| column[y])).collect()
}

/// A side of [`brdf_table`], in texels
pub const BRDF_TEXELS: u32 = 128;

/// [`brdf_lut`] of [`BRDF_TEXELS`] a side as Rg16Float words, worked out once a process for all its renderers.
pub fn brdf_table() -> &'static [u16] {
	static TABLE: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
	if let Some(table) = TABLE.get() {
		return table;
	}
	// (worked out before the cell is asked for: a rayon worker waiting inside its initialiser could take on another
	// renderer's start, which would wait for the cell its own thread is filling)
	let table = brdf_lut(BRDF_TEXELS).iter().flat_map(|[a, b]| [super::half(*a), super::half(*b)]).collect();
	TABLE.get_or_init(|| table)
}

/// The GGX half vectors about +Z that [`split_sums_over`] sums over at a roughness.
fn ggx_halves(roughness: f32, samples: u32) -> Vec<Vec3> {
	(0..samples).map(|sample| importance_sample_ggx(hammersley(sample, samples), roughness, Vec3::Z)).collect()
}

/// A column of [`brdf_lut`]: (scale, bias) of F0 at a roughness and each of the N·V, over the roughness' half vectors
/// ([`ggx_halves`]). One half vector after another for all the angles, in a loop over plain numbers without a branch, which the
/// compiler works out several angles at a time: a light under the surface counts for nothing by its N·L of 0, not by a condition.
fn split_sums_over(halves: &[Vec3], roughness: f32, angles: &[f32]) -> Vec<[f32; 2]> {
	let a2 = (roughness * roughness).powi(2);
	// the view's x (it lies in the xz plane), and the light's side of the visibility's divisor over its N·L
	let across: Vec<f32> = angles.iter().map(|n_dot_v| (1.0 - n_dot_v * n_dot_v).sqrt()).collect();
	let light_side: Vec<f32> = angles.iter().map(|n_dot_v| (n_dot_v * n_dot_v * (1.0 - a2) + a2).sqrt()).collect();
	let (mut scales, mut biases) = (vec![0.0f32; angles.len()], vec![0.0f32; angles.len()]);
	// (`f32::max` takes a browser twice as long: it has to mind a NaN)
	let positive = |cosine: f32| if cosine > 0.0 { cosine } else { 0.0 };
	for h in halves {
		let n_dot_h = h.z.max(1e-6);
		for ((((scale, bias), &n_dot_v), &across), &light_side) in scales.iter_mut().zip(&mut biases).zip(angles).zip(&across).zip(&light_side) {
			let v_dot_h = across * h.x + n_dot_v * h.z;
			let n_dot_l = positive(2.0 * v_dot_h * h.z - n_dot_v);
			let v_dot_h = positive(v_dot_h);
			let g = 2.0 * n_dot_v * n_dot_l / (n_dot_l * light_side + n_dot_v * (n_dot_l * n_dot_l * (1.0 - a2) + a2).sqrt());
			let g_vis = g * v_dot_h / (n_dot_h * n_dot_v);
			let fc = (1.0 - v_dot_h).powi(5);
			*scale += (1.0 - fc) * g_vis;
			*bias += fc * g_vis;
		}
	}
	scales.iter().zip(&biases).map(|(scale, bias)| [scale / halves.len() as f32, bias / halves.len() as f32]).collect()
}

/// How much of the sun's disc shows by its height (the sine of it), as a share of its weight over the sky's √ radiance: all of it
/// above the horizon, none from 5.7 degrees under it, whatever the hour (our own automation tool's Studio recordings of the discs
/// over a black sky, studio-automation studio-greys 3d-light/lane-discs-south: within 0.24 levels of 255 on the scenes fitted,
/// 0.18 on those held out).
pub fn sun_disc(height: f32) -> f32 {
	(1.0 + 10.0 * height).clamp(0.0, 1.0)
}

/// What dims the moon's disc at EnvironmentDiffuseScale 0, by ClockTime ([`moon_disc`]): read back from the disc over a black sky
/// at two latitudes (studio-automation studio-greys 3d-light/lane-discs-south-43 and -90). The path from 5:00 to 5:30 rests on
/// one reading at 5:15.
const MOON_DIMMED: [(f32, f32); 9] = [
	(0.0, 0.0),
	(5.0, 0.071),
	(5.5, 0.15),
	(6.0, 0.15),
	(6.5, 1.0),
	(17.5, 1.0),
	(18.0, 0.2),
	(18.333, 0.0),
	(24.0, 0.0),
];

/// How much of the moon's disc shows, as a share of its weight over the sky's √ radiance: 1.1 less the green of the hour's tint
/// above the horizon ([`SKY_TINT`], 1 by day), at most all of it; so 0.9 at midnight and 0.1 by day. That is at
/// EnvironmentDiffuseScale 1; at 0 [`MOON_DIMMED`] stands in the tint's place, and between them the two are mixed in proportion.
/// It goes by the clock alone, not by the moon's height or the latitude, and the moon is drawn under the horizon too. Recorded in
/// one session of our own automation tool (a Roblox 0.751 client, studio-automation ro-sky-1224/takeA) from 12:00 to 23:30 at
/// EnvironmentDiffuseScale 1, 0.5 and 0: within 0.005 of it from 22:00, where the sky behind is dark, and within 0.045 at the
/// other hours, where the disc was read over a brighter sky. A second session over a black sky, recorded after the rule was
/// written (ro-sky-1224/takeC, 18 hours at 1 and 0), is within 0.0025 of it everywhere.
pub fn moon_disc(clock_time: f32, diffuse_scale: f32) -> f32 {
	let clock = clock_time.rem_euclid(24.0);
	let tint = tint_rows(clock).0.y;
	let unscaled = table(&MOON_DIMMED, clock);
	(1.1 - (unscaled + (tint - unscaled) * diffuse_scale.clamp(0.0, 1.0))).min(1.0)
}

/// The one directional light Lighting gives: where it comes from and its strength per channel as a
/// share of Brightness (a white surface facing it reaches this · Brightness, tinted by
/// ColorShift_Top).
#[derive(Clone, Copy, Debug)]
pub struct DirectLight {
	pub direction: Vec3,
	pub strength: Vec3,
}

/// The sun's strength per channel by ClockTime from 5.25 to 18.75, whether it is up or not yet: it
/// comes up within half an hour of sunrise, yellow first (blue from 6.15 to 6.5), and goes down within
/// half an hour before sunset, by the time, not the sun's height (light-night-sky, light-night-terms,
/// light-night-twilight: a white wall facing -Z over the noon sun's, every 0.05 hours; 6.25 at
/// latitudes 0, 30 and 60 alike, the sun 3.0-3.7 degrees up); below the horizon it still lights what
/// faces it, little.
const SUN_STRENGTH: [(f32, [f32; 3]); 31] = [
	(5.25, [0.008, 0.008, 0.008]),
	(5.4, [0.007, 0.007, 0.007]),
	(5.5, [0.005, 0.005, 0.005]),
	(5.75, [0.002, 0.002, 0.002]),
	(6.0, [0.0, 0.0, 0.0]),
	(6.05, [0.105, 0.105, 0.0]),
	(6.1, [0.41, 0.41, 0.0]),
	(6.15, [0.663, 0.663, 0.005]),
	(6.2, [0.707, 0.707, 0.042]),
	(6.25, [0.752, 0.752, 0.113]),
	(6.3, [0.801, 0.801, 0.221]),
	(6.35, [0.849, 0.849, 0.364]),
	(6.4, [0.896, 0.896, 0.538]),
	(6.45, [0.953, 0.953, 0.752]),
	(6.5, [1.0, 1.0, 1.0]),
	(17.5, [1.0, 1.0, 1.0]),
	(17.55, [0.688, 0.688, 0.672]),
	(17.6, [0.427, 0.427, 0.409]),
	(17.65, [0.233, 0.233, 0.216]),
	(17.7, [0.097, 0.097, 0.081]),
	(17.75, [0.018, 0.018, 0.011]),
	(17.8, [0.018, 0.014, 0.008]),
	(17.85, [0.018, 0.011, 0.008]),
	(17.9, [0.018, 0.008, 0.007]),
	(17.95, [0.018, 0.007, 0.005]),
	(18.0, [0.018, 0.005, 0.005]),
	(18.25, [0.018, 0.011, 0.011]),
	(18.5, [0.018, 0.018, 0.018]),
	(18.6, [0.020, 0.020, 0.020]),
	(18.7, [0.020, 0.020, 0.020]),
	(18.75, [0.020, 0.020, 0.020]),
];
/// The sun's light by day on a white surface facing it, over Brightness: [`SUN_STRENGTH`] counts in it. The same in all three
/// channels. Measured on the open floors of the scene board under about 50 lighting setups, in the steps of the client's scene
/// target (`SCENE_STEP`): the floor's light against the sun's height gives 1.0033 ± 0.0003 in red, 1.0034 ± 0.0004 in green and
/// 1.0043 ± 0.0007 in blue. Drawn with it, 641 readings of white and grey floors and boxes at 14 hours from 6.7 to 17.4 o'clock,
/// under the sun alone and under the board's light, are 0.04 % under the recorded ones in the middle (sd 0.2 %), the channels
/// within 0.02 % of each other (our own automation tool, studio-automation ro-sky-1224/takeL).
const SUN_BY_DAY: Vec3 = Vec3::splat(1.0033);
/// The hours whose sun [`SUN_STRENGTH`] gives; [`SUN_BY_DAY`] counts in them alone.
const SUN_HOURS: std::ops::Range<f32> = 5.25..18.75;
/// What [`direct_light`] raises the sun by at a ClockTime ([`SUN_BY_DAY`], or 1 outside its hours). Terrain Clouds are lit
/// without it: at noon sky/clouds-1-1-clock-12 has 45,000 pixels past the scene board's limit without it and 133,000 with it.
pub fn sun_raise(clock_time: f32) -> Vec3 {
	if SUN_HOURS.contains(&clock_time.rem_euclid(24.0)) { SUN_BY_DAY } else { Vec3::ONE }
}
/// The moon's strength by ClockTime from 19.375 to 4.625 (hours past 19.375; 24 + the morning
/// hours): it follows the time, not the moon's height, the evening a little brighter than the
/// morning (light-night, light-night-twilight: white floors and walls over r-object's; at midnight
/// 0.071-0.073 at latitudes -30, 0, 23.5 and 60, the moon 36 to 90 degrees up).
const MOON_STRENGTH: [(f32, f32); 14] = [
	(19.375, 0.026),
	(19.75, 0.029),
	(20.0, 0.0298),
	(21.0, 0.0383),
	(22.0, 0.0485),
	(23.0, 0.0586),
	(24.0, 0.0714),
	(25.0, 0.0578),
	(26.0, 0.0465),
	(27.0, 0.0351),
	(28.0, 0.0263),
	(28.25, 0.025),
	(28.5, 0.023),
	(28.625, 0.023),
];
/// The sky supplies at least this much of Brightness · EnvironmentDiffuseScale² along the selected
/// direction whenever the sun or moon alone gives less, including the gap between the two curves
/// (light-night-terms, -twilight: a white wall's light with it over without it, 0.206 ± 0.003 from
/// 19.5 to 4.5 and from 5.3 to 6 and 17.75 to 18.7 at the default Lighting, where the sky specular
/// keeps 0.961 of the noon sun's; 0.052-0.068 at EnvironmentDiffuseScale 0.5, 0.206 · 0.25 = 0.052,
/// the moon alone 0.072 at midnight; white, shadowing as the sun, ColorShift_Top tinting it; none of
/// it from Ambient, OutdoorAmbient or EnvironmentSpecularScale). At EnvironmentDiffuseScale 1 it is the same at every hour: on a
/// white floor and box at Brightness 2 less the same at 0, 113 faces at 35 hours from 19:30 to 6:00 differ by a sd of 0.0017 (five
/// spans of hours 0.2188 to 0.2202; our own automation tool, studio-automation ro-sky-1224/takeA). Read again in the steps of the
/// client's scene target (`SCENE_STEP`), 24 faces from 18:00 to 6:00 give 0.2186 (sd 0.0003), in all three channels.
const NIGHT_SKY_LIGHT: f32 = 0.2186;

fn table(points: &[(f32, f32)], at: f32) -> f32 {
	let next = points.iter().position(|&(time, _)| time >= at).unwrap_or(points.len() - 1);
	if next == 0 {
		return points[0].1;
	}
	let ((t0, v0), (t1, v1)) = (points[next - 1], points[next]);
	v0 + (v1 - v0) * ((at - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0)
}

fn table3(points: &[(f32, [f32; 3])], at: f32) -> Vec3 {
	let next = points.iter().position(|&(time, _)| time >= at).unwrap_or(points.len() - 1);
	if next == 0 {
		return Vec3::from(points[0].1);
	}
	let ((t0, v0), (t1, v1)) = (points[next - 1], points[next]);
	Vec3::from(v0).lerp(Vec3::from(v1), ((at - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0))
}

/// Sun height at which the moon takes over the directional light. On a ball and a turned box with no floor
/// (studio-automation light-measure, Studio 0.751.0.7511587), the highlight and the brighter side both followed
/// the sun down to y = -0.2998 at latitude -90 and the moon at -0.3040 at latitude 38.
const SUN_LIGHTS_DOWN_TO: f32 = -0.3;

/// The sun's height selects the light's direction. Its strength follows the clock and EnvironmentDiffuseScale,
/// even where the moon lights the scene by day or the sun lights it at night.
pub fn direct_light(clock_time: f32, latitude_degrees: f32, diffuse_scale: f32) -> DirectLight {
	// A non-finite angle would feed an invalid direction to the shadow maps even when only the sky lights the scene.
	let clock_time = if clock_time.is_finite() { clock_time } else { crate::scene::Environment::default().clock_time };
	let latitude_degrees = if latitude_degrees.is_finite() { latitude_degrees } else { crate::scene::Environment::default().geographic_latitude };
	let hours = clock_time.rem_euclid(24.0);
	let night_sky = Vec3::splat(NIGHT_SKY_LIGHT * diffuse_scale.clamp(0.0, 1.0).powi(2));
	let sun = sun_direction(clock_time, latitude_degrees);
	let direction = if sun.y < SUN_LIGHTS_DOWN_TO { moon_direction(clock_time, latitude_degrees) } else { sun };
	if SUN_HOURS.contains(&hours) {
		return DirectLight { direction, strength: (table3(&SUN_STRENGTH, hours) * SUN_BY_DAY).max(night_sky) };
	}
	let since = if hours < 12.0 { hours + 24.0 } else { hours };
	if MOON_HOURS.contains(&since) {
		return DirectLight { direction, strength: Vec3::splat(table(&MOON_STRENGTH, since)).max(night_sky) };
	}
	// Between the two strength curves the directional part of the sky light still reaches exposed faces.
	// Clouds still read the direction with no direct light. Preserve their previous input in that case.
	let direction = if night_sky == Vec3::ZERO { moon_direction(clock_time, latitude_degrees) } else { direction };
	DirectLight { direction, strength: night_sky }
}

/// Hours of the moon's strength curve, also used for atmospheric glare (morning hours past 24).
const MOON_HOURS: std::ops::Range<f32> = 19.375..28.625;

/// A ViewportFrame's light in Lighting's units (notes/render.md "ViewportFrames"): a white surface facing a `LightColor` c shows
/// VIEWPORT_LIGHT · c² of it, one under an `Ambient` a VIEWPORT_LIGHT · a² (about half Lighting.Ambient's 1.98 · a²), and the light
/// travels along `LightDirection`. Roblox shows √ of the light, in a haze ([`VIEWPORT_FOG`]), cut at white. Read off 3,072 SmoothPlastic faces,
/// one to a ViewportFrame of 16 pixels: every Ambient on three greys, every colour under three Ambients, every LightColor at 60 degrees
/// on three greys and a light turned by half degrees on four (studio-automation ui-draw/vp-ambient, vp-colour, vp-lightcolor and
/// vp-angle, two takes each, alike to the pixel). The share is 1.02367 from the Ambients and from the colours, 258/255 of a colour squared,
/// to 0.003 of 255 rms, and 1.02362 from the turned light, whose highlight is the world's own (mesh.wgsl `highlight_lobe`): 0.995 of it
/// fitted. `R_OBJECT_TUNE_VIEWPORT="light,ambient,towards[,neon]"` overrides them for fits (towards -1: the light comes from
/// `LightDirection`).
const VIEWPORT_LIGHT: f32 = (258.0 / 255.0) * (258.0 / 255.0);
const VIEWPORT_TOWARDS: f32 = 1.0;
/// Neon in a ViewportFrame as a share of its emission in Lighting's world (`NEON_EMISSION`; Roblox draws Neon "at the lowest quality"
/// there): 13.286 · c⁴ of every colour, whatever the Ambient and the LightColor, to 0.003 of 255 rms
/// (studio-automation ui-draw/vp-neon: 256 colours in no light, in the default one and in white).
const VIEWPORT_NEON: f32 = 0.516;
/// The light of the haze in a ViewportFrame, on top of a surface's own: the default fog's, from the camera to 100,000 studs away, whatever
/// Lighting's own fog says. A face shows 2 of 255 where nothing lights it 5 studs from the camera, 8 at 80, 26 at 1,000 and 88 at 12,000,
/// Neon and Glass alike, and a lit one goes the same way towards it. 384 faces 4 to 12,000 studs away, black, orange and Neon, are met to
/// 0.04 of 255 rms, 0.15 at most, by 0.750 and the world's own curve (common.wgsl `linear_fog_share`), and the picture is the same in a
/// place whose red fog ends at 1,000 studs (studio-automation ui-draw/vp-far and vp-far-fog).
pub const VIEWPORT_FOG: f32 = 0.75;
/// The noise's width in a ViewportFrame's picture, in the √light shown. The picture holds √light up to 2 in 8 bits, so a surface shows even
/// levels of 255 alone (mesh.wgsl `framed_steps`), after the noise of the world's own target (mesh.wgsl `grain`) at 1/1023 of the range, the
/// share render::SCENE_STEP is of the scene's. 99.7 % of 1.18 million texels of vp-ambient and vp-colour come out as recorded so.
pub const VIEWPORT_NOISE: f32 = 2.0 / 1023.0;

/// The sky a ViewportFrame without a Sky mirrors, in the environment map's units, of which Reflectance shows half: plain white, lit
/// as the part's own colour is (Studio's edit view, studio-public-api viewport-reflections: black SmoothPlastic at Reflectance
/// 0.25 / 0.5 / 1 under an Ambient of 200 reads 100 / 142 / 200 of 255, as a grey part of that colour does).
pub const VIEWPORT_WHITE: Vec3 = Vec3::splat(2.0);

fn viewport_tune() -> [f32; 4] {
	static TUNE: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
	*TUNE.get_or_init(|| {
		let mut tuned = [VIEWPORT_LIGHT, VIEWPORT_LIGHT, VIEWPORT_TOWARDS, VIEWPORT_NEON];
		if let Ok(text) = std::env::var("R_OBJECT_TUNE_VIEWPORT") {
			for (slot, value) in tuned.iter_mut().zip(text.split(',').filter_map(|part| part.trim().parse::<f32>().ok())) {
				*slot = value;
			}
		}
		tuned
	})
}

/// A ViewportFrame's directional light: towards where its light comes from, and its strength per
/// channel as a share of a Brightness-1 sun's. Roblox takes a LightDirection whose length squared is under 1e-5 for
/// the default (-1, -1, -1) (Studio 0.751, studio-public-api viewport-light-direction/direction.luau).
pub fn viewport_light(lighting: &crate::scene::environment::ViewportLighting) -> DirectLight {
	let [light, _, towards, _] = viewport_tune();
	// (one that isn't finite, in a damaged file, too)
	let set = Some(lighting.light_direction).filter(|direction| direction.length_squared() >= 1e-5).and_then(|direction| (direction / direction.abs().max_element()).try_normalize());
	let travels = set.unwrap_or(Vec3::NEG_ONE.normalize());
	// (a colour whose square a float barely holds, or doesn't: [`sun_tint`] squares it again, and an infinity there came out as no light)
	let strength = (lighting.light_color * lighting.light_color * light).min(Vec3::splat(VIEWPORT_LIGHT_MOST));
	DirectLight { direction: -travels * towards.signum(), strength }
}

/// The strongest a ViewportFrame's light is worked out with, far past where every surface shows its most.
const VIEWPORT_LIGHT_MOST: f32 = 1e12;

/// A ViewportFrame's flat ambient (the shader's `Frame.ambient`).
pub fn viewport_ambient(lighting: &crate::scene::environment::ViewportLighting) -> Vec3 {
	lighting.ambient * lighting.ambient * viewport_tune()[1]
}

/// Neon's emission in a ViewportFrame, as a share of what it emits in Lighting's world.
pub fn viewport_neon() -> f32 {
	viewport_tune()[3]
}

/// Where the Atmosphere's glare sits and how bright it is as a share of the day's, per channel, at a
/// ClockTime and latitude: about the sun, at the sun's strength by the hour ([`SUN_STRENGTH`]) but
/// never below [`GLARE_NIGHT`], and about the moon at [`GLARE_NIGHT`] in the moon's hours
/// (atmosphere-sky, atmosphere-night-glare: a dark skybox under haze, Decay (1, 0.5, 0); the red,
/// even, reads the sun's table to 0.003 at 17.6, 6.1, 6.25 and 6.4; the glare about the moon from
/// 19.5 to 4.5, about the sun below the horizon at 4.75-5.5 and 18-19.25, at latitudes 0 and 45).
pub fn glare_light(clock_time: f32, latitude_degrees: f32) -> (Vec3, Vec3) {
	let hours = clock_time.rem_euclid(24.0);
	let night = Vec3::splat(GLARE_NIGHT);
	let since = if hours < 12.0 { hours + 24.0 } else { hours };
	if MOON_HOURS.contains(&since) {
		return (moon_direction(clock_time, latitude_degrees), night);
	}
	let strength = if SUN_HOURS.contains(&hours) { table3(&SUN_STRENGTH, hours) } else { Vec3::ZERO };
	(sun_direction(clock_time, latitude_degrees), strength.max(night))
}

/// Roblox tints the skybox by the time of day, from a colour above the horizon to one below it ([`tint_at`] blends them): none from
/// 6:30 to 17:30, orange at dusk and dawn, purple near the horizon early in the night. (ClockTime, above, below) as display (√)
/// multipliers, straight lines between the rows, round the clock.
///
/// Surfaces take the same tint, by the squares of the two colours ([`tinted_light`]). Both are read from one session of our own
/// automation tool (a Roblox 0.751 client, studio-automation ro-sky-1224/takeA) over a white floor and a white box under the
/// default sky, no sun and no ambient light, at 63 hours, as shares of the same session's noon. The sky as drawn is within 0.0007
/// of these rows in 95 % of 1,770 strips of it (by hour, height, channel and camera; the worst 0.0043, at 17:36), and the light on
/// the floor and on four sides within 0.0015 of √ light (rms; the worst 0.0067), beside the same small amount at every hour (0.0031
/// up, 0.0024 sideways: the default fog and what the light grid closes off the sky). The rows are the hours where the lines bend.
/// No scene of the board went into them.
const SKY_TINT: [(f32, [f32; 3], [f32; 3]); 13] = [
	(0.0, [0.2, 0.2, 0.2], [0.1, 0.1, 0.1]),
	(3.0, [0.125, 0.125, 0.125], [0.2, 0.2, 0.2]),
	(4.0, [0.1, 0.1, 0.1], [0.21, 0.21, 0.28]),
	(5.0, [0.17, 0.17, 0.2], [0.337, 0.27, 0.293]),
	(5.5, [0.3, 0.25, 0.11], [0.4, 0.3, 0.3]),
	(6.0, [0.3, 0.25, 0.11], [0.3, 0.2, 0.3]),
	(6.5, [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]),
	(17.5, [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]),
	(18.0, [0.5, 0.3, 0.15], [0.4, 0.3, 0.2]),
	(18.333, [0.1, 0.1, 0.1], [0.3, 0.2, 0.3]),
	(20.0, [0.129, 0.129, 0.129], [0.3, 0.2, 0.3]),
	(21.0, [0.147, 0.147, 0.147], [0.2, 0.2, 0.2]),
	(24.0, [0.2, 0.2, 0.2], [0.1, 0.1, 0.1]),
];

/// The grey part of [`SKY_TINT`]'s colours above and below the horizon that goes with EnvironmentDiffuseScale, on straight lines as
/// they do: the night's own light. All of both colours at night, the one above alone at dusk and dawn, nothing by day.
///
/// Recorded at 18:30, 0:00 and 12:00 at a scale of 1, 0.5 and 0 (studio-automation ro-sky-1224/takeD): over the same session's noon the sky
/// at 18:30 keeps (0.2995, 0.1999, 0.2995) of the colour below at every scale and has 0.103 of the one above times the scale. That
/// was read at 1 and 0; the sky at 0.5 is within 0.06 steps of the client's scene target of it on average. Dawn, recorded at 4:30 to 6:33
/// at a scale of 1 and 0 (ro-sky-1224/takeM1, takeM2): 0.098 to 0.100 of the colour above from 4:30 to 6:00, 0.070 at 6:09, 0.042 at
/// 6:17, 0.016 at 6:25 and none at 6:33, in every colour alike, and nothing of the one below (0.001 or less). An older recording fits
/// between the rows: at a scale of 0 the sky is black at 21:00 and 3:00 and 2 to 5 of 255 at 20:30 and 3:30, where this gives 1 to 8.
/// Assumed: that the colour above at 18:00 has as much of it as at 18:20.
const SKY_TINT_BY_SCALE: [(f32, [f32; 2]); 13] = [
	(0.0, [0.2, 0.1]),
	(3.0, [0.125, 0.2]),
	(4.0, [0.1, 0.0]),
	(5.0, [0.1, 0.0]),
	(5.5, [0.1, 0.0]),
	(6.0, [0.1, 0.0]),
	(6.5, [0.0, 0.0]),
	(17.5, [0.0, 0.0]),
	(18.0, [0.1, 0.0]),
	(18.333, [0.1, 0.0]),
	(20.0, [0.129, 0.0]),
	(21.0, [0.147, 0.2]),
	(24.0, [0.2, 0.1]),
];

/// The skybox's display tint above and below the horizon at a ClockTime ([`SKY_TINT`]) under
/// EnvironmentDiffuseScale `diffuse_scale`: the night's part of the two ([`SKY_TINT_BY_SCALE`]) goes with the scale, so the
/// light of a night's sky with its square. None by day.
pub fn sky_tint(clock_time: f32, diffuse_scale: f32) -> Option<(Vec3, Vec3)> {
	let clock = clock_time.rem_euclid(24.0);
	if (6.5..=17.5).contains(&clock) {
		return None;
	}
	let (above, below) = tint_rows(clock);
	let [by_scale_above, by_scale_below] = [0, 1].map(|side| table(&SKY_TINT_BY_SCALE.map(|(hour, parts)| (hour, parts[side])), clock));
	let less = 1.0 - diffuse_scale.clamp(0.0, 1.0);
	// (at a scale of 0 the two are equal at night, but interpolated apart: no colour a rounding below 0)
	Some(((above - by_scale_above * less).max(Vec3::ZERO), (below - by_scale_below * less).max(Vec3::ZERO)))
}

/// [`SKY_TINT`] above and below the horizon at an hour from 0 to 24.
fn tint_rows(clock: f32) -> (Vec3, Vec3) {
	let next = SKY_TINT.iter().position(|row| row.0 >= clock).unwrap_or(SKY_TINT.len() - 1).max(1);
	let ((c0, a0, b0), (c1, a1, b1)) = (SKY_TINT[next - 1], SKY_TINT[next]);
	let t = ((clock - c0) / (c1 - c0)).clamp(0.0, 1.0);
	(Vec3::from(a0).lerp(Vec3::from(a1), t), Vec3::from(b0).lerp(Vec3::from(b1), t))
}

/// The most stars a Sky draws: StarCount above it draws as many as this (the Roblox client 0.747, a dark
/// skybox at midnight seen straight up: 5,000, 6,000 and 10,000 drew the same 1,173 and 1,197 stars in two
/// sessions, 4,000 drew 936 and 983).
pub const STARS_MAX: i32 = 5000;

/// Which stars the sun's height shows (shaders/sky.wgsl STAR_KEEPS): the night's in full, twilight's and the day's fainter
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stars {
	Night,
	Twilight,
	Day,
}

/// The sun's heights (the sine of its angle over the horizon) up to which the stars are the night's, twilight's and the day's; above
/// the last there are none. They change at once at each, and by the sun alone, whatever the hour and the latitude: over a black
/// skybox the night's last at -0.22 and twilight's from -0.1999, twilight's last at 0.09997 and the day's from 0.10003, the day's
/// last at 0.26 and none from 0.30006 (studio-automation ro-sky-1224/takeG).
const STAR_SUNS: [(f32, Stars); 3] = [(-0.2, Stars::Night), (0.1, Stars::Twilight), (0.3, Stars::Day)];

/// The stars there are with the sun at this height ([`STAR_SUNS`]).
pub fn stars_at(sun: f32) -> Option<Stars> {
	STAR_SUNS.iter().find(|&&(until, _)| sun < until).map(|&(_, stars)| stars)
}

/// What the stars keep of their light at EnvironmentDiffuseScale 0, linear up to all of it at 1 (the upper quartile
/// and decile of their light against the same at 1: midnight 0.875, 0.917, 0.942, 0.985 at 0, 0.25,
/// 0.5, 0.75; 20 and 3 o'clock 0.91 and 0.90 at 0; 18.5 0.87).
const STAR_DIFFUSE: f32 = 0.89;

/// The stars at a ClockTime, GeographicLatitude and EnvironmentDiffuseScale: how much of their opacity at EnvironmentDiffuseScale 1
/// they have, and which they are ([`stars_at`]). None where the sun is too high for any. The opacity lies over the sky in √light
/// (shaders/sky.wgsl `under_stars`), so it goes by the root of what [`STAR_DIFFUSE`] leaves of their light.
pub fn star_light(clock_time: f32, latitude: f32, diffuse_scale: f32) -> Option<(f32, Stars)> {
	let stars = stars_at(sun_direction(clock_time, latitude).y)?;
	let light = STAR_DIFFUSE + (1.0 - STAR_DIFFUSE) * diffuse_scale.clamp(0.0, 1.0);
	Some((light.sqrt(), stars))
}

/// How much of the tint from below the horizon the sky has a third of the way up the cube's sides ([`tint_at`]).
const SKY_THIRD: f32 = 0.471;

/// The radiance tint along `direction`: the display tints above and below the horizon are blended by the height on the sky's
/// cube, y / max(|x|, |z|), on straight lines between its thirds: all "below" from -1/3 down, [`SKY_THIRD`] of it at 1/3, all
/// "above" from the side faces' top edge, 1. Recorded with our own automation tool (a Roblox 0.751 client, studio-automation
/// ro-sky-1224/takeA) at eight hours with two cameras: free, the three values come out at 0.9996, 0.4709 and 0.0001, the middle
/// one at 0.469 to 0.473 whatever the hour, the channel or the place across the face, and the pixels within 0.0054 of the lines
/// (rms). By the elevation's sine or tangent they scatter four times as much.
pub fn tint_at((above, below): (Vec3, Vec3), direction: Vec3) -> Vec3 {
	let side = direction.x.abs().max(direction.z.abs());
	let blend = if side > 0.0 {
		let height = (direction.y / side).clamp(-1.0 / 3.0, 1.0);
		if height > 1.0 / 3.0 { SKY_THIRD * 1.5 * (1.0 - height) } else { 1.0 - (1.0 - SKY_THIRD) * 1.5 * (height + 1.0 / 3.0) }
	} else if direction.y > 0.0 {
		0.0
	} else {
		1.0
	};
	let shown = above.lerp(below, blend);
	shown * shown
}

/// How much of the skybox Studio's Atmosphere haze hides by elevation e (atmosphere-haze: a white
/// skybox through an orange Color, the blue channel keeps the skybox's share alone): the share
/// left is exp(-τ0 · (sin(e) + o)^-b) above the horizon, none below it: with o the haze ends a little below the horizon. Fitted per Haze
/// within 0.0044 rms up to Haze 2 (a step of those captures there is 0.012) and 0.0002 from 3;
/// (Haze, τ0, b, o), interpolated linearly between. Up to Haze 2 only the exponent grows, 2 % hidden at
/// the zenith; from 2 to 3 the haze thickens (τ0 to 1.02) and above 3 it climbs up the sky, leaving a
/// hole of 36 % skybox straight up.
///
/// Nothing but the haze hides the sky: with a floor of 0.992 up to Haze 2 and of 0.84 from 3 in the offset's place every
/// Haze fitted worse (rms 0.0060 for 0.0036 at 0.05, 0.0018 for 0.0002 at 10), and the recorded Atmosphere case Color red (Haze 2; its green and blue show the skybox's share alone) had
/// 0.934 of the skybox left 27 degrees up, 0.133 at 3 and 0.029 at 2 where that gave 0.921, 0.124 and 0.021; now 0.930, 0.132
/// and 0.027. The glare, which follows the haze's square, says the same ([`AtmosphereSky::sky`]).
///
/// The rows at 1.5 and 2 are read finer, from pictures of a Roblox client against the same sky without the haze: 1.5 from two hours
/// of the scene board (banding/sky-horizon-atmosphere-clock9 and -clock17, green and blue; 0.40 of a `SCENE_STEP` rms for 0.87
/// before), 2 from the case Color red (0.50 for 1.08), checked on the grey haze of the case Glare 0, which it isn't fitted on
/// (0.03 of a step off in the mean for 0.72). At both the haze hid up to 0.006 too much of the sky 6 to 13 degrees up.
const HAZE_PROFILE: [(f32, f32, f32, f32); 22] = [
	(0.05, 0.0233, 0.61, 0.005),
	(0.1, 0.0228, 0.642, 0.005),
	(0.25, 0.022, 0.729, 0.005),
	(0.5, 0.021, 0.869, 0.005),
	(0.75, 0.0206, 1.001, 0.005),
	(1.0, 0.0201, 1.132, 0.005),
	(1.5, 0.01938, 1.3794, 0.00424),
	(2.0, 0.01932, 1.6535, 0.00785),
	(2.05, 0.0737, 1.616, 0.005),
	(2.1, 0.1251, 1.644, 0.005),
	(2.15, 0.1764, 1.668, 0.005),
	(2.2, 0.2271, 1.693, 0.005),
	(2.4, 0.4286, 1.797, 0.005),
	(2.6, 0.6325, 1.891, 0.005),
	(2.8, 0.8327, 1.999, 0.005),
	(3.0, 1.0154, 2.098, 0.005),
	(3.5, 1.0168, 2.347, 0.005),
	(4.0, 1.0178, 2.597, 0.005),
	(5.0, 1.0202, 3.096, 0.005),
	(6.0, 1.0232, 3.591, 0.005),
	(8.0, 1.0283, 4.586, 0.005),
	(10.0, 1.0332, 5.582, 0.005),
];

/// The haze light: Studio lights the haze with the sky light's ambient cube of the skybox (a white
/// skybox's haze is 1.024 x its radiance; one-image skies blend by n² like the sky light,
/// atmosphere-sky face0..5), here relative to the cube [`CubeImage::ambient_cube`] returns.
const HAZE_LIGHT_SCALE: f32 = 1.024;

/// The glare: 0.975 · Brightness · Glare (atmosphere-glare: linear in both, the same at every sun
/// height while the sun is up), about the sun in a lobe ((1 + cos θ) / 2)^n per channel whose
/// exponent n follows that channel's Decay ([`glare_exponent`]: Decay 1 fills the sky evenly, Decay
/// 0 narrows it to about 40 degrees; Color plays no part); dimmer by night ([`glare_light`]).
const GLARE_SCALE: f32 = 0.975;
/// The night's glare as a share of the day's (atmosphere-sky at 0, 18 and 19 o'clock, the haze's own
/// light the skybox's untinted: the even red reads 0.221; atmosphere-night-glare: so from 17.75 to
/// 6.25 wherever the sun's table gives less, green and blue alike at 19.25 and 4.75-5.5; just after
/// sunset, 17.75-17.9, Studio's blue reads 0.256, the Roblox client 0.747's no more than its red).
const GLARE_NIGHT: f32 = 0.221;

/// ColorShift_Top tints the glare keeping its channels' sum: 1 + k (s² - mean(s²)) per channel, k =
/// 1.73 (1 - 0.47 EnvironmentDiffuseScale) (atmosphere-shift: Haze 10, Glare 1, no sky light, the
/// haze's own light taken off: a dusk place's pink (1, 0.525, 0.675) gives 1.739 / 0.479 / 0.791 of the
/// untinted glare, red 2.164 / 0.423 / 0.428, white the same as black, at every ClockTime and
/// exposure; lobby-sky tint-black-*: 0.765 and 0.53 of that at EnvironmentDiffuseScale 0.5 and 1,
/// nothing from Ambient, OutdoorAmbient or EnvironmentSpecularScale).
const GLARE_SHIFT: f32 = 1.73;
const GLARE_SHIFT_DIFFUSE: f32 = 0.47;

/// The glare's tint under ColorShift_Top `shift` and EnvironmentDiffuseScale `diffuse_scale`. The
/// sun's light has a rule of its own ([`sun_tint`]), the same at EnvironmentDiffuseScale 0 under a
/// white sun.
pub fn glare_tint(shift: Vec3, diffuse_scale: f32) -> Vec3 {
	let squared = shift * shift;
	let strength = GLARE_SHIFT * (1.0 - GLARE_SHIFT_DIFFUSE * diffuse_scale.max(0.0));
	(Vec3::ONE + strength * (squared - Vec3::splat(squared.element_sum() / 3.0))).max(Vec3::ZERO)
}

/// The directional light's strength per channel (`strength`, [`direct_light`]'s) under ColorShift_Top
/// `shift` and EnvironmentDiffuseScale `diffuse_scale`, linear in the scale between two tints (u =
/// shift², D = u - mean(u), r the strength's root mean square):
/// at 0 strength + 1.73 r D, the glare's shift added in proportion to the light's brightness, not its
/// colour; at 1 strength (1 - 0.955 |D|) + 1.69 r |D| u, the light's own colour kept by how grey the
/// shift is and the shift's colour laid on by how far from grey it is (shift-diffuse: 19 shifts,
/// primaries, mixes, half tones and greys, at EnvironmentDiffuseScale 0-1 in quarters at noon and 0
/// and 1 at 6.3; dawn-tint at 6.1-6.5 and 17.6-17.7: mean error 0.5 % of the light against 10 % for
/// the glare's rule, which kept the light's colour and turned a red shift's green and blue to 0.69 at
/// 1 where Studio shows 0.22, and a blue shift at dawn to 0.36 of the yellow sun's blue for 0.91).
pub fn sun_tint(strength: Vec3, shift: Vec3, diffuse_scale: f32) -> Vec3 {
	let mix = diffuse_scale.clamp(0.0, 1.0);
	let squared = shift * shift;
	let deviation = squared - Vec3::splat(squared.element_sum() / 3.0);
	let spread = deviation.length();
	let brightness = (strength.length_squared() / 3.0).sqrt();
	let none = strength + SUN_SHIFT * brightness * deviation;
	let full = strength * (1.0 - SUN_SHIFT_KEEP * spread) + SUN_SHIFT_FULL * brightness * spread * squared;
	none.lerp(full, mix).max(Vec3::ZERO)
}

/// [`sun_tint`]'s figures: the shift's weight at EnvironmentDiffuseScale 0, and at 1 the light's own
/// colour's loss and the shift colour's weight by the shift's distance from grey.
const SUN_SHIFT: f32 = 1.73;
const SUN_SHIFT_KEEP: f32 = 0.955;
const SUN_SHIFT_FULL: f32 = 1.69;

/// [`AtmosphereSky`] as the sky pass reads it: haze (τ0, b, floor, 1 when on), the haze colour, the
/// light along +X, -X, +Y, -Y, +Z, -Z, the glare, its exponents, the sun's direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct AtmosphereParams {
	pub haze: [f32; 4],
	pub color: [f32; 4],
	pub light: [[f32; 4]; 6],
	pub glare: [f32; 4],
	pub decay: [f32; 4],
	pub sun: [f32; 4],
}

/// The Atmosphere's sky: what Studio draws behind everything, and what its reflections and the
/// light distant objects fade into are made from (atmosphere-light: the sky specular changes with
/// the haze, the sky diffuse does not).
#[derive(Clone, Copy, Debug)]
pub struct AtmosphereSky {
	/// The haze profile (τ0, b, o) for the Haze; None without haze
	haze: Option<(f32, f32, f32)>,
	/// Color², the haze's tint of the sky light
	color: Vec3,
	/// The skybox's ambient cube times the haze light scale: +X, -X, +Y, -Y, +Z, -Z
	light: [Vec3; 6],
	/// The glare's radiance at its peak, per channel
	glare: Vec3,
	/// The glare lobe's exponent per channel (from Decay)
	decay: Vec3,
	sun: Vec3,
}

impl AtmosphereSky {
	/// `light` is the skybox's ambient cube ([`CubeImage::ambient_cube`]), `glare` [`glare_light`]'s
	/// direction and share, `brightness` Lighting.Brightness and `glare_tint` [`glare_tint`]'s.
	pub fn new(atmosphere: &crate::scene::environment::Atmosphere, light: [Vec3; 6], (towards, share): (Vec3, Vec3), brightness: f32, glare_tint: Vec3) -> Self {
		let haze = (atmosphere.haze > 0.0).then(|| haze_profile(atmosphere.haze));
		Self {
			haze,
			color: atmosphere.color * atmosphere.color,
			light: light.map(|value| value * HAZE_LIGHT_SCALE),
			glare: glare_tint * share * (GLARE_SCALE * brightness.max(0.0) * atmosphere.glare.max(0.0)),
			decay: atmosphere.decay.map(glare_exponent),
			sun: towards,
		}
	}

	/// What the haze of `drawn`, the same Atmosphere under another sky light, shows over this one's
	/// per cube face (+X, -X, +Y, -Y, +Z, -Z), the haze's share along a direction still to apply
	/// ([`Self::haze_cube`]).
	pub fn light_over(&self, drawn: &AtmosphereSky) -> [Vec3; 6] {
		std::array::from_fn(|face| self.color * (drawn.light[face] - self.light[face]))
	}

	/// The haze's share of the sky ([`Self::haze`]) per direction, in every channel.
	pub fn haze_cube(&self, size: u32) -> CubeImage {
		cube_from(size, |_, _, direction| Vec3::splat(self.haze(direction)))
	}

	/// The share of the skybox the haze hides looking along `direction`.
	pub fn haze(&self, direction: Vec3) -> f32 {
		let Some((tau, exponent, horizon)) = self.haze else {
			return 0.0;
		};
		if direction.y <= 0.0 {
			return 1.0;
		}
		1.0 - (-tau * (direction.y + horizon).powf(-exponent)).exp()
	}

	/// These parameters for the sky pass, which draws the same [`Self::sky`] from the skybox's images
	/// (shaders/sky.wgsl `through_atmosphere`).
	pub fn shader_params(&self) -> AtmosphereParams {
		let (tau, exponent, horizon) = self.haze.unwrap_or_default();
		AtmosphereParams {
			haze: [tau, exponent, horizon, if self.haze.is_some() { 1.0 } else { 0.0 }],
			color: self.color.extend(0.0).to_array(),
			light: self.light.map(|light| light.extend(0.0).to_array()),
			glare: self.glare.extend(0.0).to_array(),
			decay: self.decay.extend(0.0).to_array(),
			sun: self.sun.extend(0.0).to_array(),
		}
	}

	/// The sky along `direction` (unit) whose skybox there is `skybox`.
	pub fn sky(&self, direction: Vec3, skybox: Vec3) -> Vec3 {
		let haze = self.haze(direction);
		if haze <= 0.0 {
			return skybox;
		}
		let n2 = direction * direction;
		let axis = |positive: bool, plus: usize| if positive { self.light[plus] } else { self.light[plus + 1] };
		let light = (axis(direction.x > 0.0, 0) * n2.x + axis(direction.y > 0.0, 2) * n2.y + axis(direction.z > 0.0, 4) * n2.z) / (n2.x + n2.y + n2.z).max(1e-8);
		let lobe = (0.5 + 0.5 * direction.dot(self.sun)).max(0.0);
		let glare = self.glare * Vec3::new(lobe.powf(self.decay.x), lobe.powf(self.decay.y), lobe.powf(self.decay.z));
		// the haze takes over from the skybox, its glare grows with its square (from 1 to 75 degrees up: the recorded cases
		// Glare 5 and 10 and the atmosphere-sky captures)
		skybox * (1.0 - haze) + self.color * light * haze + glare * (haze * haze)
	}
}

/// (τ0, b, o) of [`HAZE_PROFILE`] at a Haze.
fn haze_profile(haze: f32) -> (f32, f32, f32) {
	let first = HAZE_PROFILE[0];
	if haze <= first.0 {
		return (first.1, first.2, first.3);
	}
	for pair in HAZE_PROFILE.windows(2) {
		let ((h0, t0, b0, o0), (h1, t1, b1, o1)) = (pair[0], pair[1]);
		if haze <= h1 {
			let t = (haze - h0) / (h1 - h0);
			return (t0 + (t1 - t0) * t, b0 + (b1 - b0) * t, o0 + (o1 - o0) * t);
		}
	}
	let last = HAZE_PROFILE[HAZE_PROFILE.len() - 1];
	(last.1, last.2, last.3)
}

/// The glare lobe's exponent for a channel's Decay D: 2^(5 (1 - D) / (1 + 0.225 D)) - 1. Measured where the haze hides the whole
/// skybox (atmosphere-glare, Haze 10, below the horizon): 31.1, 20.2, 10.9, 3.75, 2.39, 1.09 and 0.33 at Decay 0, 0.1, 0.25, 0.5,
/// 0.6, 0.75 and 0.9, which this gives within 2 %; the recorded Atmosphere cases' Decay of 0.42, 0.44 and 0.49 within 3 %.
fn glare_exponent(decay: f32) -> f32 {
	let decay = decay.clamp(0.0, 1.0);
	(5.0 * (1.0 - decay) / (1.0 + 0.225 * decay)).exp2() - 1.0
}

/// The skybox cube seen through the Atmosphere ([`AtmosphereSky::sky`] per texel).
pub fn atmosphere_cube(sky: &CubeImage, atmosphere: &AtmosphereSky) -> CubeImage {
	cube_from(sky.size, |face, index, direction| atmosphere.sky(direction, sky.faces[face][index]))
}

#[cfg(test)]
mod tests {
	use super::*;

	/// What the haze hides of the sky by the sine of the elevation, read from pictures of a Roblox client with and without the haze:
	/// at Haze 1.5 (the scene board's sky-horizon-atmosphere-clock9 over sky-horizon-clock9, the mean of green and blue) and at Haze 2
	/// (the documented case Color red over Haze 0, the mean of green and blue; studio-automation measure-doc 2026-12-24).
	#[test]
	fn haze_hides_as_much_sky_as_recorded() {
		let recorded: [(f32, &[(f32, f32)]); 2] = [
			(1.5, &[(0.0218, 0.9482), (0.0333, 0.8351), (0.0554, 0.6127), (0.0767, 0.4615), (0.1105, 0.3196), (0.1489, 0.2292), (0.2134, 0.1464), (0.288, 0.1004)]),
			(2.0, &[(0.0341, 0.9738), (0.0433, 0.9288), (0.055, 0.847), (0.07, 0.7324), (0.0889, 0.6004), (0.1131, 0.4683), (0.1437, 0.3516), (0.2323, 0.1857)]),
		];
		for (haze, shares) in recorded {
			let (tau, exponent, horizon) = haze_profile(haze);
			for &(height, hidden) in shares {
				let share = 1.0 - (-tau * (height + horizon).powf(-exponent)).exp();
				assert!((share - hidden).abs() < 0.003, "Haze {haze} at {height}: {share} for {hidden}");
			}
		}
	}

	/// The night's direct light is the same from dusk to dawn.
	#[test]
	fn the_nights_light_is_even_from_dusk_to_dawn() {
		for clock in [18.9f32, 19.5, 21.0, 22.5, 0.0, 1.5, 3.0, 4.5, 5.0] {
			assert_eq!(direct_light(clock, 0.0, 1.0).strength, Vec3::splat(NIGHT_SKY_LIGHT), "{clock} o'clock");
		}
	}

	/// What the hour leaves of the sky's light on a floor and on a wall, as shares of noon's in √ light, recorded in a Roblox 0.751
	/// client over a white floor and a white box, less the little light that stays at every hour (ro-sky-1224 takeA). The box's four
	/// sides are within 0.0016 of the mean given here, though they take 45 to 48 % of their light from above the horizon. The last
	/// two rows, recorded after the rule was written down (takeG), are under a skybox that is white in its top picture alone: the
	/// walls take the lower tint in with it all the same. White in the bottom picture alone gives the same to 0.0001.
	#[test]
	fn a_wall_takes_the_tints_above_and_below_alike() {
		let recorded = [
			(0.0f32, [0.201f32, 0.2, 0.2], [0.161f32, 0.159, 0.159]),
			(3.0, [0.126, 0.125, 0.125], [0.169, 0.168, 0.168]),
			(5.5, [0.3, 0.25, 0.111], [0.355, 0.276, 0.226]),
			(18.0, [0.5, 0.3, 0.15], [0.452, 0.3, 0.178]),
			(18.333, [0.103, 0.101, 0.1], [0.226, 0.159, 0.224]),
			(19.0, [0.113, 0.112, 0.111], [0.229, 0.163, 0.227]),
			(20.0, [0.132, 0.13, 0.13], [0.233, 0.169, 0.231]),
			(22.0, [0.165, 0.164, 0.165], [0.168, 0.167, 0.167]),
			(18.4, [0.101, 0.101, 0.101], [0.223, 0.157, 0.223]),
			(0.0, [0.2, 0.2, 0.2], [0.156, 0.157, 0.157]),
		];
		for (clock, floor, wall) in recorded {
			let [side, other, up, ..] = tinted_light([Vec3::ONE; 6], sky_tint(clock, 1.0).expect("a tint at night"));
			assert_eq!(side, other);
			for channel in 0..3 {
				assert!((up[channel].sqrt() - floor[channel]).abs() < 0.0035, "floor at {clock} o'clock: {up}, recorded {floor:?} in √ light");
				assert!((side[channel].sqrt() - wall[channel]).abs() < 0.0035, "wall at {clock} o'clock: {side}, recorded {wall:?} in √ light");
			}
		}
	}

	/// The moon's disc as recorded, as a share of its whole weight, 1.392: over a black sky at EnvironmentDiffuseScale 0
	/// (studio-greys 3d-light/lane-discs-south), and at 1 and 0.5 where the sky behind it is dark (ro-sky-1224/takeA).
	#[test]
	fn the_moons_disc_dims_with_the_hours_sky() {
		for (clock, weight) in [(0.0f32, 1.392f32), (4.0, 1.3925), (5.5, 1.323), (5.8, 1.323), (6.0, 1.323), (6.25, 0.7305), (6.5, 0.1406), (12.0, 0.1407), (17.5, 0.1408), (18.0, 1.2532), (18.2, 1.3921), (20.0, 1.3922)] {
			let shown = moon_disc(clock, 0.0);
			assert!((shown - weight / 1.392).abs() < 0.003, "{clock} o'clock: {shown}, recorded {}", weight / 1.392);
		}
		for (clock, whole, half) in [(22.0f32, 0.939f32, 1.001f32), (22.5, 0.929, 1.001), (23.0, 0.919, 1.001), (23.5, 0.907, 0.999)] {
			let shown = [1.0, 0.5].map(|scale| moon_disc(clock, scale));
			assert!((shown[0] - whole).abs() < 0.007 && (shown[1] - half).abs() < 0.007, "{clock} o'clock: {shown:?}, recorded {whole} and {half}");
		}
		assert!((moon_disc(18.0, 0.5) - 0.5 * (moon_disc(18.0, 0.0) + moon_disc(18.0, 1.0))).abs() < 1e-6);
		assert_eq!(moon_disc(24.0, 1.0), moon_disc(0.0, 1.0));
	}

	/// A sky of images of 128 texels and one of 8: every side is mirrored at 8 texels, each the average of the stored values, and
	/// between them the stored values blend, not their light. Six images of 128 are mirrored as they are.
	#[test]
	fn a_mirrored_sky_takes_every_image_at_the_smallest_ones_size() {
		let image = |side: u32, value: fn(u32, u32) -> u8| {
			let rgba = (0..side * side).flat_map(|texel| [value(texel % side, texel / side); 4]).collect();
			let radiance = Box::new(std::array::from_fn(|step| (step as f32 / 255.0).powi(2)));
			SkyFace { width: side, height: side, pixels: SkyPixels::Texels { rgba, radiance }, has_alpha: false }
		};
		let mirrored = |other: u32| {
			let images = std::array::from_fn(|side| match side {
				// Ft: white on its left half; Lf: a checker of single texels, white and black
				2 => image(128, |x, _| if x < 64 { 255 } else { 0 }),
				3 => image(128, |x, y| if (x + y) % 2 == 0 { 255 } else { 0 }),
				_ => image(other, |_, _| 0),
			});
			mirrored_sky_cube(&images, 128, Vec3::ZERO)
		};
		// (`across` Ft, 0 its left edge and 1 its right)
		let front = |cube: &CubeImage, across: f32| cube.sample(Vec3::new(2.0 * across - 1.0, 0.0, -1.0)).x;
		let (alike, small) = (mirrored(128), mirrored(8));
		for (cube, across, light) in [(&alike, 0.2, 1.0), (&alike, 0.49, 1.0), (&alike, 0.51, 0.0), (&alike, 0.8, 0.0), (&small, 0.2, 1.0), (&small, 0.8, 0.0)] {
			assert!((front(cube, across) - light).abs() < 0.001, "{across}: {}, not {light}", front(cube, across));
		}
		assert!(alike.faces[0].iter().all(|light| light.x < 0.001 || light.x > 0.999), "the checker's own texels");
		// halfway from white to black the stored value is half of white's, a quarter of its light
		let halfway = (front(&small, 0.499) + front(&small, 0.501)) / 2.0;
		assert!((halfway - 0.25).abs() < 0.01, "{halfway}");
		assert!(small.faces[0].iter().all(|light| (light.x - 0.25).abs() < 0.003), "the checker's average, {}", small.faces[0][0]);
	}

	/// What one bright texel in 16 of the upper face lights a floor with: a Roblox client's weights, fitted to its recorded
	/// light under skyboxes of eight pictures (ro-sky-1224 takeC, takeE, takeF), within 0.0004 of the whole.
	#[test]
	fn a_skys_texels_light_by_their_true_solid_angle() {
		let light = |face: usize, texel: usize| {
			let mut faces: [Vec<Vec3>; 6] = std::array::from_fn(|_| vec![Vec3::ZERO; 16]);
			faces[face][texel] = Vec3::ONE;
			CubeImage { size: 4, faces }.ambient_cube()[2].x
		};
		let all = |face: usize| (0..16).map(|texel| light(face, texel)).sum::<f32>();
		for (texel, recorded) in [(0, 0.0174), (1, 0.0292), (5, 0.0595)] {
			assert!((light(2, texel) - recorded).abs() < 0.0004, "texel {texel}: {}", light(2, texel));
		}
		// (a floor under a sky white in the upper picture alone took 0.5415 of an all-white sky's light, and 0.1146 from each side's)
		assert!((all(2) - 0.5415).abs() < 0.001 && all(3) == 0.0, "{} from above, {} from below", all(2), all(3));
		for side in [0, 1, 4, 5] {
			assert!((all(side) - 0.1146).abs() < 0.001, "face {side}: {}", all(side));
		}
	}

	/// The share of the tint from below by the height on the sky's cube, as recorded ([`tint_at`]; ro-sky-1224/takeA, the median of
	/// eight hours in strips 0.02 high).
	#[test]
	#[allow(clippy::approx_constant)] // (0.318 is a recorded level, not 1/π)
	fn the_skys_tint_blends_between_the_cubes_thirds() {
		let share = |height: f32| tint_at((Vec3::ZERO, Vec3::ONE), Vec3::new(1.0, height, 0.4)).x.sqrt();
		for (height, recorded) in [(-0.25f32, 0.933f32), (-0.15, 0.854), (-0.05, 0.774), (0.05, 0.695), (0.15, 0.616), (0.25, 0.537), (0.35, 0.459), (0.45, 0.388), (0.55, 0.318), (0.65, 0.247), (0.75, 0.176), (0.85, 0.106), (0.95, 0.040)] {
			assert!((share(height) - recorded).abs() < 0.006, "at {height}: {}, recorded {recorded}", share(height));
		}
		assert!((share(1.0 / 3.0 - 1e-4) - share(1.0 / 3.0 + 1e-4)).abs() < 1e-3, "one line runs into the other");
		assert_eq!([share(-0.5), share(1.0), share(3.0)], [1.0, 0.0, 0.0]);
		assert_eq!([Vec3::Y, Vec3::NEG_Y].map(|up| tint_at((Vec3::ZERO, Vec3::ONE), up).x), [0.0, 1.0]);
	}

	/// `Lighting:GetSunDirection()` in a Roblox 0.751 client (studio-automation ro-sky-1224 takeA and takeC): the season moves
	/// with the clock, so the sun's circle tips by 0.003 degrees from midnight to midnight.
	#[test]
	fn the_suns_circle_tips_with_the_clock() {
		for (clock, latitude, recorded) in [
			(0.0, 41.733, [0.0, -0.949_792, 0.312_882]),
			(6.0, 41.733, [0.949_790_8, 0.0, 0.312_885_6]),
			(12.0, 41.733, [0.0, 0.949_787_3, 0.312_896_5]),
			(18.5, 41.733, [-0.941_655_1, -0.123_971_5, 0.312_916_3]),
			(23.5, 41.733, [-0.123_969_9, -0.941_648_4, 0.312_937_3]),
			(22.0, 60.0, [-0.401_913, -0.696_134_3, 0.594_863_8]),
			(22.0, -43.0, [-0.199_397_8, -0.345_367_4, -0.917_039_8]),
			(9.0, -90.0, [-0.281_952_7, -0.281_952_7, -0.917_063_5]),
		] {
			let found = sun_direction(clock, latitude);
			assert!((found - Vec3::from(recorded)).abs().max_element() < 1.5e-6, "{clock} at {latitude}: {found} for {recorded:?}");
		}
	}

	/// The client's own 32 bits (studio-automation ro-sky-1224, and fleet-1224 camera/sungrid for the last row). 17.107 is cut to the
	/// whole second. Only values that don't hang on how a C library rounds a sine: 21:00 at 41.733 does.
	#[test]
	fn the_suns_direction_is_the_clients_to_the_last_bit() {
		for (clock, latitude, recorded) in [
			(14.5, 38.0, [-0.589_367_75, 0.768_078_6, 0.250_401_44]),
			(15.0, 38.0, [-0.684_579_7, 0.684_579_5, 0.250_402_93]),
			(16.0, 38.0, [-0.838_434_7, 0.484_070_36, 0.250_406_12]),
			(16.5, 38.0, [-0.894_445_36, 0.370_491_03, 0.250_407_76]),
			(17.0, 38.0, [-0.935_151_46, 0.250_573, 0.250_409_5]),
			(6.0, 41.733, [0.949_790_84, 1.547_405_8e-7, 0.312_885_64]),
			(12.0, 41.733, [-3.094_8e-7, 0.949_787_26, 0.312_896_46]),
			(18.0, 41.733, [-0.949_781_3, -1.132_602_9e-8, 0.312_914_46]),
			(0.0, 20.0, [0.0, -0.998_134_8, -0.061_048_523]),
			(8.0, -75.0, [-0.128_001_03, -0.073_901_445, -0.989_016_83]),
			(12.0, -52.0, [-8.158_892e-8, 0.250_394_6, -0.968_143_9]),
			(9.0, -60.0, [0.080_052_7, 0.080_052_7, -0.993_571]),
			(14.0, -90.0, [0.199_365_14, -0.345_310_4, -0.917_068_36]),
			(22.0, 20.0, [-0.499_068_7, -0.864_412_9, -0.060_997_628]),
			(19.0, 41.733, [-0.917_417_1, -0.245_821_16, 0.312_918_2]),
			(17.107, 41.733, [-0.923_941_3, 0.220_042_82, 0.312_911_33]),
			(18.2, 41.733, [-0.948_479_4, -0.049_707_882, 0.312_915_18]),
			(9.25, 10.0, [0.641_129_4, 0.731_068_1, -0.233_436_58]),
		] {
			assert_eq!(sun_direction(clock, latitude), Vec3::from(recorded), "{clock} at {latitude}");
		}
	}

	/// A second of the day is the same sun and moon written as ClockTime, as TimeOfDay, whose hour is rounded twice (16:02:59 comes out
	/// 0.0066 seconds under its second), or in a recorded playback, which keeps five decimals of the hour.
	#[test]
	fn a_second_of_the_day_is_one_sun_however_it_is_written() {
		for second in 0..86_400 {
			let text = format!("{:02}:{:02}:{:02}", second / 3600, second / 60 % 60, second % 60);
			let written = crate::scene::environment::time_of_day(&text).expect("a time of day");
			let hours = (f64::from(second) / 3_600.0) as f32;
			assert_eq!(sun_direction(written, 38.0), sun_direction(hours, 38.0), "the sun at {text}");
			assert_eq!(moon_direction(written, 38.0), moon_direction(hours, 38.0), "the moon at {text}");
			for hour in [f64::from(second) / 3_600.0, f64::from(hours)] {
				let played: f32 = format!("{hour:.5}").parse().expect("an hour");
				assert_eq!(sun_direction(played, 38.0), sun_direction(hours, 38.0), "the sun at {text}, played as {played}");
				assert_eq!(moon_direction(played, 38.0), moon_direction(hours, 38.0), "the moon at {text}, played as {played}");
			}
		}
	}

	/// `Lighting:GetMoonDirection()` in 32 bits, from the same sessions.
	#[test]
	fn the_moons_direction_is_the_clients_to_the_last_bit() {
		for (clock, latitude, recorded) in [
			(14.5, 38.0, [0.589_367_8, -0.768_078_57, 0.250_401_44]),
			(12.0, 38.0, [6.309_226e-7, -0.968_143_8, 0.250_394_7]),
			(19.0, 38.0, [0.935_149_6, 0.250_572_38, 0.250_416_82]),
			(0.0, 20.0, [-8.725_971_4e-8, 0.998_134_8, -0.061_048_523]),
			(21.0, 41.733, [0.671_594_26, 0.671_593_9, 0.312_926_17]),
			(8.0, -75.0, [0.128_001, 0.073_901_385, -0.989_016_83]),
			(9.0, -60.0, [-0.080_052_7, -0.080_052_76, -0.993_570_9]),
			(14.0, -90.0, [-0.199_365_26, 0.345_310_33, -0.917_068_36]),
			(22.0, 20.0, [0.499_068_83, 0.864_412_8, -0.060_997_62]),
			(17.107, 41.733, [0.923_941_25, -0.220_042_97, 0.312_911_3]),
		] {
			assert_eq!(moon_direction(clock, latitude), Vec3::from(recorded), "{clock} at {latitude}");
		}
	}

	/// EnvironmentDiffuseScale dims the night's part of the sky's tint alone. At 18:30 a client's sky (ro-sky-1224 takeD) keeps the
	/// colour below the horizon at every scale and has the one above times the scale; a wall's light there falls to 0.462, 0.426 and
	/// 0.462 of itself at a scale of 0.5, the scale and the tint together. At midnight both colours go with the scale.
	#[test]
	fn the_scale_dims_the_nights_part_of_the_skys_tint() {
		for scale in [1.0, 0.5, 0.0f32] {
			let (above, below) = sky_tint(18.5, scale).expect("a tint at dusk");
			assert!((above - Vec3::splat(0.1031) * scale).abs().max_element() < 0.001, "above at {scale}: {above}");
			assert!((below - Vec3::new(0.2995, 0.1999, 0.2995)).abs().max_element() < 0.001, "below at {scale}: {below}");
			// dawn (takeM1, takeM2): a grey 0.1 of the colour above until 6:00, 0.070 at 6:09, 0.042 at 6:17.4
			for (clock, part) in [(4.5, 0.1), (5.0, 0.1), (5.5, 0.1), (6.0, 0.1), (6.15, 0.070), (6.29, 0.042), (6.42, 0.016)] {
				let (full, dimmed) = (sky_tint(clock, 1.0).expect("a tint"), sky_tint(clock, scale).expect("a tint"));
				assert!((full.0 - dimmed.0 - part * (1.0 - scale)).abs().max_element() < 0.001, "above at {clock}, {scale}: {dimmed:?}");
				assert_eq!(full.1, dimmed.1, "below at {clock}, {scale}");
			}
			for clock in [21.0, 0.0, 3.0] {
				let (full, dimmed) = (sky_tint(clock, 1.0).expect("a tint"), sky_tint(clock, scale).expect("a tint"));
				assert!((full.0 * scale - dimmed.0).abs().max_element() < 1e-6 && (full.1 * scale - dimmed.1).abs().max_element() < 1e-6, "{clock} at {scale}: {dimmed:?}");
			}
		}
		let wall = |scale| tinted_light([Vec3::ONE; 6], sky_tint(18.5, scale).expect("a tint at dusk"))[0];
		let share = wall(0.5) * 0.5 / wall(1.0);
		assert!((share - Vec3::new(0.462, 0.426, 0.462)).abs().max_element() < 0.006, "a wall at 0.5: {share}");
		assert!((0..240).filter_map(|tenth| sky_tint(tenth as f32 * 0.1, 0.0)).all(|(above, below)| above.min_element() >= 0.0 && below.min_element() >= 0.0));
		assert_eq!(sky_tint(12.0, 0.0), None);
	}

	/// Where the sky is drawn at T of its daytime light a surface mirrors T squared of it, per channel and at the height it
	/// mirrors ([`CubeImage::mirrored`]).
	#[test]
	fn a_surface_mirrors_the_dimmed_sky_dimmed_again() {
		let day = Vec3::new(0.5, 1.0, 1.25);
		let sky = CubeImage { size: 8, faces: std::array::from_fn(|_| vec![day; 64]) };
		let tint = sky_tint(18.0, 1.0).expect("dusk dims the sky");
		let (drawn, mirrored) = (sky.tinted(tint), sky.mirrored(tint));
		for direction in [Vec3::Y, Vec3::NEG_Y, Vec3::X, Vec3::new(1.0, 0.2, 0.3), Vec3::new(-0.4, -0.2, 1.0)] {
			let share = drawn.sample(direction) / day;
			assert!((mirrored.sample(direction) - day * share * share).abs().max_element() < 1e-5, "{direction}");
		}
		let up = |sky: &CubeImage| sky.sample(Vec3::Y);
		assert!(up(&mirrored).x > up(&mirrored).z && up(&mirrored).x < 0.3 * up(&drawn).x, "{} of {}", up(&mirrored), up(&drawn));
	}

	/// What the captures read (our own pictures of Studio, `out/calibrate/atmosphere-glare` and `atmosphere-sky` in the
	/// maintainers' checkout, and the recorded Atmosphere case Color red): the glare lobe's exponent by Decay, and by elevation
	/// at Haze 2 the glare's share and the skybox's.
	#[test]
	fn the_glare_and_the_haze_are_as_measured() {
		for (decay, measured) in [(0.0f32, 31.1f32), (0.1, 20.2), (0.25, 10.9), (0.5, 3.75), (0.6, 2.39), (0.75, 1.09), (0.9, 0.328)] {
			let exponent = glare_exponent(decay);
			assert!((exponent / measured - 1.0).abs() < 0.025, "Decay {decay}: {exponent}, measured {measured}");
		}
		assert_eq!(glare_exponent(1.0), 0.0, "Decay 1 fills the sky evenly");
		let atmosphere = crate::scene::environment::Atmosphere { density: 0.395, offset: 0.0, color: Vec3::ONE, decay: Vec3::ONE, glare: 1.0, haze: 2.0 };
		let sky = AtmosphereSky::new(&atmosphere, [Vec3::ZERO; 6], (Vec3::Y, Vec3::ONE), 2.0, Vec3::ONE);
		for (degrees, measured, within) in [(5.5f32, 0.316f32, 0.01f32), (8.0, 0.136, 0.005), (11.0, 0.0598, 0.003), (15.0, 0.0251, 0.002), (26.0, 0.0055, 0.0005), (75.0, 0.0005, 0.0002)] {
			let up = degrees.to_radians();
			let share = sky.haze(Vec3::new(up.cos(), up.sin(), 0.0)).powi(2);
			assert!((share - measured).abs() < within, "the glare {degrees} degrees up: {share}, measured {measured}");
		}
		for (degrees, measured) in [(2.0f32, 0.0287f32), (3.0, 0.1326), (4.0, 0.2652), (6.0, 0.4897), (10.0, 0.7254), (17.0, 0.8697), (27.0, 0.9344)] {
			let up = degrees.to_radians();
			let left = 1.0 - sky.haze(Vec3::new(up.cos(), up.sin(), 0.0));
			assert!((left - measured).abs() < 0.006, "the skybox {degrees} degrees up: {left}, measured {measured}");
		}
	}

	#[test]
	fn viewport_frame_light() {
		// the match place's cards: LightColor 175 gray along (1, 1, 0.5), Ambient 210 gray
		let lighting = crate::scene::environment::ViewportLighting { ambient: Vec3::splat(210.0 / 255.0), light_color: Vec3::splat(175.0 / 255.0), light_direction: Vec3::new(1.0, 1.0, 0.5), sky: None };
		let light = viewport_light(&lighting);
		// towards where the light comes from: against the way LightDirection says it travels
		assert!((light.direction + Vec3::new(1.0, 1.0, 0.5).normalize()).length() < 1e-6, "{:?}", light.direction);
		assert!((light.strength - Vec3::splat((175.0f32 / 255.0).powi(2) * VIEWPORT_LIGHT)).abs().max_element() < 1e-6);
		assert!((viewport_ambient(&lighting) - Vec3::splat((210.0f32 / 255.0).powi(2) * VIEWPORT_LIGHT)).abs().max_element() < 1e-6);
		// a LightDirection of next to no length, or one that isn't finite: the default (-1, -1, -1); from 0.0031623 along Z the one set
		let default = Vec3::ONE.normalize();
		// (the square of 1e20 is past the largest f32)
		for (z, from) in [(0.0, default), (0.0031622, default), (0.0031623, Vec3::NEG_Z), (1e20, Vec3::NEG_Z), (f32::INFINITY, default), (f32::NAN, default)] {
			let light = viewport_light(&crate::scene::environment::ViewportLighting { light_direction: Vec3::new(0.0, 0.0, z), ..lighting.clone() });
			assert!((light.direction - from).length() < 1e-6, "{z}: {:?}", light.direction);
		}
		// (along X, where a client reads back the default for a stored 0.003 and keeps 0.0032)
		for (x, from) in [(0.003, default), (0.0032, Vec3::NEG_X)] {
			let light = viewport_light(&crate::scene::environment::ViewportLighting { light_direction: Vec3::X * x, ..lighting.clone() });
			assert!((light.direction - from).length() < 1e-6, "{x}: {:?}", light.direction);
		}
		for colour in [1e6, 1e14, 1e20] {
			let strong = viewport_light(&crate::scene::environment::ViewportLighting { light_color: Vec3::splat(colour), ..lighting.clone() });
			let tinted = sun_tint(strong.strength, Vec3::ZERO, 0.0);
			assert!(tinted.is_finite() && tinted.min_element() > 1e11, "{colour}: {tinted}");
		}
	}

	/// The mirrored sky keeps of an even white sky what Roblox's client shows of it at every level but the first, on the cube's four sides: the
	/// slabs of [`FILTERED_STEPS`], each channel within 0.003. With every level stored at 0.70 of its light, as before, levels 1 to 4 kept
	/// 0.978, 0.978, 0.967 and 0.967 of red and green and 0.967, 0.963, 0.944 and 0.942 of blue. Above and below it keeps more:
	/// `an_even_sky_loses_less_straight_up_and_down`.
	#[test]
	fn every_filtered_level_keeps_the_same_of_a_white_sky_as_recorded() {
		let recorded = Vec3::new(0.9783, 0.9783, 0.9559);
		let chain = prefilter_specular(&cube_from(16, |_, _, _| Vec3::splat(WHITE_RADIANCE)), 5);
		for (level, image) in chain.iter().enumerate() {
			let (want, limit) = if level == 0 { (Vec3::ONE, 1e-6) } else { (recorded, 0.003) };
			let apart = |texel: &Vec3| (*texel / WHITE_RADIANCE - want).abs().max_element();
			let sides = [0, 1, 4, 5].map(|face| &image.faces[face]);
			assert!(sides.into_iter().flatten().all(|texel| apart(texel) < limit), "level {level}: {:?}", image.faces[0][0] / WHITE_RADIANCE);
		}
	}

	/// Of an even white sky the first blurred level loses fewer steps towards straight up and down, as balls of Glass show under one: the
	/// mean loss of blue in steps of 1/64 by the angle from the pole, up and down together, within 0.3 of a step, and 0.5 nearer than 6 degrees
	/// ([`kept_of_even_sky`]'s recordings; three steps everywhere were 2.5 off at the pole). There the balls have half a step where a Metal plate
	/// that mirrors those 6 degrees has as much as further out: a whole one. Within 6 degrees of it a varied sky still loses
	/// its three. A sky of [89, 169, 226] keeps the share of its light that a Metal plate shows from 20 studs, to 0.01, and as much straight up.
	#[test]
	fn an_even_sky_loses_less_straight_up_and_down() {
		let lost = |sky: &CubeImage, from: f32, to: f32| {
			let level = &prefilter_specular(sky, 6)[1];
			let (mut sum, mut count) = (0.0, 0.0);
			for (face, texels) in level.faces.iter().enumerate() {
				for (index, texel) in texels.iter().enumerate() {
					let (x, y) = (index as u32 % level.size, index as u32 / level.size);
					let up = cube_direction(face, (x as f32 + 0.5) / level.size as f32, (y as f32 + 0.5) / level.size as f32).y;
					if (from..to).contains(&up.abs().min(1.0).acos().to_degrees()) {
						sum += 64.0 * (1.0 - texel.z / WHITE_RADIANCE);
						count += 1.0;
					}
				}
			}
			sum / count
		};
		let white = cube_from(128, |_, _, _| Vec3::splat(WHITE_RADIANCE));
		for (from, to, recorded) in [(0.0, 6.0, 0.55), (6.0, 12.0, 0.79), (12.0, 21.0, 1.16), (21.0, 30.0, 1.53), (30.0, 39.0, 1.83), (39.0, 45.0, 2.20), (45.0, 51.0, 2.66), (51.0, 60.0, 3.00), (60.0, 90.0, 3.00)] {
			let drawn = lost(&white, from, to);
			let limit = if to <= 6.0 { 0.5 } else { 0.3 };
			assert!((drawn - recorded).abs() < limit, "{from} to {to} degrees from the pole: {drawn:.2} steps lost, recorded {recorded}");
		}
		let nearly = cube_from(128, |_, _, direction| Vec3::splat(WHITE_RADIANCE * if direction.y.abs() < 0.2 { 0.9 } else { 1.0 }));
		assert!((lost(&nearly, 0.0, 6.0) - 3.0).abs() < 1e-3, "{}", lost(&nearly, 0.0, 6.0));
		let blue = Vec3::new(89.0, 169.0, 226.0) / 255.0;
		let blue = blue * blue * WHITE_RADIANCE;
		let kept = kept_of_even_sky(blue, 2, Vec3::new(0.2, 1.0, 0.0).normalize()) / blue;
		assert!((kept - Vec3::new(0.987, 0.979, 0.971)).abs().max_element() < 0.01, "{kept}");
		assert_eq!(kept_of_even_sky(blue, 2, Vec3::Y) / blue, kept, "straight up as 11 degrees from it");
	}

	/// The first level of the mirrored sky keeps the blue that Roblox's client shows of the default sky's own level of 128: two balls of
	/// Reflectance 1 (the scene board's color/SmoothPlastic-reflectance-1 and tricks/mirror-1), by the level of 255 of the images'
	/// texels, in 64ths of white's light, for every level that 500 pixels or more lie on. Each is a whole step of R11G11B10 in white's
	/// own light, to 0.3 of one. Kept in the scene's light, as before, 236 was 0.56 off, 217 0.55 and 222 0.52.
	#[test]
	fn the_first_level_keeps_the_blue_of_a_sky_as_recorded() {
		let recorded = [
			(181, 31.94),
			(189, 34.93),
			(192, 35.92),
			(195, 36.91),
			(197, 37.94),
			(200, 38.94),
			(203, 39.95),
			(206, 40.90),
			(208, 41.85),
			(211, 43.12),
			(214, 44.72),
			(217, 45.92),
			(219, 46.73),
			(222, 47.94),
			(225, 49.00),
			(228, 50.72),
			(230, 51.85),
			(233, 52.84),
			(236, 54.09),
			(239, 55.76),
			(241, 56.85),
			(244, 57.87),
			(247, 59.93),
		];
		for (level, want) in recorded {
			let light = (level as f32 / 255.0).powi(2) * WHITE_RADIANCE;
			let blue = 64.0 * kept_level(Vec3::splat(light), 0).z / WHITE_RADIANCE;
			assert!((blue - want).abs() < 0.3, "level {level}: {blue}, recorded {want}");
		}
	}

	#[test]
	fn prefiltering_cubes_together_changes_no_texel() {
		// the chain as it was filtered: face by face, one cube at a time, each sample turned anew
		fn one_at_a_time(source: &CubeImage, levels: u32) -> Vec<CubeImage> {
			let mut chain = vec![source.clone()];
			for level in 1..levels {
				let roughness = level as f32 / (levels - 1) as f32;
				let previous = &chain[level as usize - 1].downsample();
				let size = previous.size;
				let faces: [Vec<Vec3>; 6] = std::array::from_fn(|face| {
					let mut pixels = Vec::new();
					for y in 0..size {
						for x in 0..size {
							let normal = cube_direction(face, (x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
							let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
							for index in 0..128 {
								let h = importance_sample_ggx(hammersley(index, 128), roughness, normal);
								let l = 2.0 * normal.dot(h) * h - normal;
								let n_dot_l = normal.dot(l);
								if n_dot_l > 0.0 {
									sum += previous.sample_bilinear(l) * n_dot_l;
									weight += n_dot_l;
								}
							}
							pixels.push(if weight > 0.0 { sum / weight } else { Vec3::ZERO });
						}
					}
					pixels
				});
				chain.push(cube_from(size, |face, index, _| kept_level(faces[face][index], level as usize)));
			}
			chain[0] = cube_from(source.size, |face, index, _| kept_level(source.faces[face][index], 0));
			chain
		}
		let sky = gradient_cube(16, Vec3::new(0.2, 0.4, 0.9), Vec3::new(0.6, 0.7, 0.9), Vec3::new(0.3, 0.3, 0.2));
		let haze = cube_from(16, |_, _, direction| Vec3::splat(direction.y.max(0.0).powf(0.7)));
		// (each texel its own colour, so that no face, row or column passes for another)
		let own = cube_from(16, |face, index, _| Vec3::new(((index * 37 + face * 101) % 251) as f32, ((index * 59 + face * 17) % 241) as f32, ((index * 83 + face * 43) % 239) as f32) / 100.0);
		let bits = |cube: &CubeImage| cube.faces.iter().flatten().map(|texel| texel.to_array().map(f32::to_bits)).collect::<Vec<_>>();
		let cubes = [&sky, &haze, &own];
		// (down to one texel a side)
		for (index, (together, cube)) in prefilter_specular_all(cubes, 5).iter().zip(cubes).enumerate() {
			let alone = one_at_a_time(cube, 5);
			assert_eq!(together.iter().map(|level| level.size).collect::<Vec<_>>(), [16, 8, 4, 2, 1]);
			for (a, b) in together.iter().zip(&alone) {
				assert!(a.size == b.size && bits(a) == bits(b), "cube {index}, {} texels a side", a.size);
			}
		}
	}

	/// The BRDF table is, bit for bit, the split sum with each texel's half vectors worked out for it alone, and every
	/// renderer of a process reads the same one.
	#[test]
	fn the_brdf_table_is_each_texels_own_split_sum() {
		let alone = |roughness: f32, n_dot_v: f32| {
			let v = Vec3::new((1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v);
			let a2 = (roughness * roughness).powi(2);
			let (mut a, mut b) = (0.0f32, 0.0f32);
			for sample in 0..512 {
				let h = importance_sample_ggx(hammersley(sample, 512), roughness, Vec3::Z);
				let l = 2.0 * v.dot(h) * h - v;
				if l.z > 0.0 {
					let (n_dot_h, v_dot_h) = (h.z.max(1e-6), v.dot(h).max(0.0));
					let g = 2.0 * n_dot_v * l.z / (l.z * (n_dot_v * n_dot_v * (1.0 - a2) + a2).sqrt() + n_dot_v * (l.z * l.z * (1.0 - a2) + a2).sqrt());
					let g_vis = g * v_dot_h / (n_dot_h * n_dot_v);
					let fc = (1.0 - v_dot_h).powi(5);
					a += (1.0 - fc) * g_vis;
					b += fc * g_vis;
				}
			}
			[a / 512.0, b / 512.0]
		};
		let (size, table) = (BRDF_TEXELS, brdf_table());
		assert_eq!(table.len(), (size * size * 2) as usize);
		let lut = brdf_lut(size);
		let at = |index: u32| (index as f32 + 0.5) / size as f32;
		for x in (0..size).step_by(9).chain([size - 1]) {
			for y in 0..size {
				let (want, index) = (alone(at(x), at(y)), (y * size + x) as usize);
				assert_eq!(lut[index].map(f32::to_bits), want.map(f32::to_bits), "roughness {}, n·v {}", at(x), at(y));
				assert_eq!([table[index * 2], table[index * 2 + 1]], want.map(super::super::half), "roughness {}, n·v {}", at(x), at(y));
			}
		}
		assert!(std::ptr::eq(table, brdf_table()));
	}

	/// The share of an even white sky a black surface mirrors, by roughness and n·v, is Studio's within 2 %
	/// (studio-automation parity-opus-1223-ro-text/fxprobe/20261225T0140Z-lowang: panels with their normals set by hand, one brightness of
	/// the sky for all of them), n·v 0 included. The table alone is up to 3.7 % off, for its 512 samples: `sky_fresnel_by_angle` makes
	/// up for that and belongs to this table. Work the table out more finely and the rule has to go or be measured again.
	#[test]
	fn a_dark_surface_mirrors_studios_share_of_an_even_sky() {
		let shader = include_str!("../../shaders/mesh.wgsl");
		assert!(shader.contains("let rise = saturate((n_dot_v - 0.2) / 0.12) - saturate((n_dot_v - 0.4) / 0.1);"));
		assert!(shader.contains("return 1.0 - 0.3 * max(0.12 - n_dot_v, 0.0) + 0.011 * rise;"));
		let by_angle = |n_dot_v: f32| {
			let rise = ((n_dot_v - 0.2) / 0.12).clamp(0.0, 1.0) - ((n_dot_v - 0.4) / 0.1).clamp(0.0, 1.0);
			1.0 - 0.3 * (0.12 - n_dot_v).max(0.0) + 0.011 * rise
		};
		// as the sampler reads the table: between the four texels round a place, the outermost held
		let table = brdf_lut(BRDF_TEXELS);
		let read = |roughness: f32, n_dot_v: f32| {
			let last = BRDF_TEXELS - 1;
			let place = |at: f32| {
				let at = (at * BRDF_TEXELS as f32 - 0.5).clamp(0.0, last as f32);
				(at as u32, (at as u32 + 1).min(last), at.fract())
			};
			let ((x0, x1, fx), (y0, y1, fy)) = (place(roughness), place(n_dot_v));
			let texel = |x: u32, y: u32| Vec2::from(table[(y * BRDF_TEXELS + x) as usize]);
			texel(x0, y0).lerp(texel(x1, y0), fx).lerp(texel(x0, y1).lerp(texel(x1, y1), fx), fy)
		};
		let angles = [0.0f32, 0.0217, 0.0401, 0.0583, 0.0764, 0.1019, 0.1518, 0.2016, 0.2993, 0.4536, 0.6498, 0.9041];
		let measured = [
			(0.2f32, [0.4927f32, 0.4908, 0.4814, 0.4694, 0.452, 0.4234, 0.3577, 0.2925, 0.1861, 0.0886, 0.0471, 0.0406]),
			(0.4, [0.26, 0.2521, 0.2449, 0.2377, 0.23, 0.2189, 0.1955, 0.1721, 0.1297, 0.0784, 0.0486, 0.0407]),
			(0.502, [0.1934, 0.1871, 0.1811, 0.1753, 0.1695, 0.1616, 0.1461, 0.1313, 0.1032, 0.0698, 0.048, 0.0408]),
			(0.6, [0.1508, 0.146, 0.1412, 0.1366, 0.1322, 0.1263, 0.1152, 0.104, 0.085, 0.0624, 0.0468, 0.0409]),
			(0.8, [0.1035, 0.1, 0.097, 0.0941, 0.0913, 0.0876, 0.0799, 0.0733, 0.0636, 0.0527, 0.0445, 0.0408]),
		];
		for (roughness, shares) in measured {
			for (n_dot_v, share) in angles.into_iter().zip(shares) {
				let ab = read(0.1 + 0.9 * roughness, n_dot_v);
				let ours = (0.04 * ab.x + ab.y) / (ab.x + ab.y) * by_angle(n_dot_v);
				assert!((ours / share - 1.0).abs() < 0.02, "roughness {roughness}, n·v {n_dot_v}: {ours:.4}, Studio {share:.4}");
			}
		}
	}

	/// The split sum's scale and bias: a smooth surface reflects all of a white F0 and Schlick's share of a black one, a
	/// rough one less, and neither ever more than the light there is.
	#[test]
	fn split_sum_keeps_its_bounds() {
		let angles = [0.1f32, 0.5, 1.0];
		let [smooth, rough] = [0.001, 1.0].map(|roughness| split_sums_over(&ggx_halves(roughness, 4096), roughness, &angles));
		for (n_dot_v, ([a, b], [rough_a, rough_b])) in angles.into_iter().zip(smooth.into_iter().zip(rough)) {
			let rise = (1.0 - n_dot_v).powi(5);
			assert!((a + b - 1.0).abs() < 0.01 && (b - rise).abs() < 0.01, "smooth, n·v {n_dot_v}: {a} {b}");
			assert!(rough_a > 0.0 && rough_b >= 0.0 && rough_a + rough_b < a + b, "rough, n·v {n_dot_v}: {rough_a} {rough_b}");
		}
	}

	/// Between the hours round sunrise and sunset the sun is grey and equally strong (studio-automation ro-sky-1224/takeL).
	#[test]
	fn the_sun_by_day_is_grey() {
		for step in 0..=18 {
			let clock = 8.0 + step as f32 * 0.5;
			let light = direct_light(clock, 41.7333, 1.0);
			assert!((light.strength - Vec3::splat(1.0033)).abs().max_element() < 1e-4, "{clock} o'clock: {light:?}");
		}
	}

	/// By day near latitude -90 the moon lights the scene board's sun scenes at noon's strength while the sun is far under the
	/// horizon; nearer it, and wherever the sun is up, the sun does. The hours round sunrise and sunset never get there.
	#[test]
	fn the_moon_lights_by_day_where_the_sun_is_far_under() {
		let light = |clock: f32, latitude: f32| direct_light(clock, latitude, 1.0);
		for (clock, latitude) in [(12.0, -90.0), (10.0, -90.0)] {
			let light = light(clock, latitude);
			assert_eq!(light.direction, moon_direction(clock, latitude), "{clock} o'clock, {latitude}");
			assert!(light.direction.y > 0.3 && light.strength == SUN_BY_DAY, "{clock} o'clock, {latitude}: {light:?}");
		}
		for (clock, latitude) in [(8.0, -90.0), (17.0, -90.0), (12.0, -60.0), (12.0, 90.0), (12.0, 0.0)] {
			assert_eq!(light(clock, latitude).direction, sun_direction(clock, latitude), "{clock} o'clock, {latitude}");
		}
		for step in 0..=1800 {
			let latitude = step as f32 * 0.1 - 90.0;
			for clock in [5.25, 5.5, 6.0, 6.25, 6.5, 17.5, 18.0, 18.5, 18.74] {
				assert_eq!(light(clock, latitude).direction, sun_direction(clock, latitude), "{clock} o'clock, {latitude}");
			}
		}
	}

	/// The ball's highlight changes sides in both sweeps in light-measure (lm-23 to lm-25,
	/// lm-17 to lm-20). Seen from -Z, the sun still lights the ball at 9 and 9.25 near the pole and at
	/// 21.1 and 21.5 farther north. Its strength stays on the day or night curve for the hour.
	#[test]
	fn the_light_follows_the_suns_height_by_day_and_by_night() {
		for (latitude, clock, from_sun) in [
			(-90.0, 9.0, true),
			(-90.0, 9.25, true),
			(-90.0, 9.55, false),
			(-45.0, 21.1, true),
			(-45.0, 21.5, true),
			(-45.0, 21.9, false),
		] {
			let light = direct_light(clock, latitude, 1.0);
			let expected = if from_sun { sun_direction(clock, latitude) } else { moon_direction(clock, latitude) };
			assert_eq!(light.direction, expected, "{clock} o'clock, {latitude}");
			assert_eq!(light.strength, direct_light(clock, 38.0, 1.0).strength);
		}
	}

	/// At latitude 38 the two sides of the suspended box in light-measure differ by at least 37 levels
	/// of 255 in the twilight sweep. The brighter side reverses between lm-08 and lm-09 and between lm-12 and lm-13.
	#[test]
	fn the_sky_still_lights_exposed_faces_through_twilight() {
		for (clock, from_sun) in [(4.74, false), (4.82, true), (19.0, true), (19.18, true), (19.22, false)] {
			let light = direct_light(clock, 38.0, 1.0);
			let expected = if from_sun { sun_direction(clock, 38.0) } else { moon_direction(clock, 38.0) };
			assert_eq!(light.direction, expected, "{clock} o'clock");
			assert_eq!(light.strength, Vec3::splat(NIGHT_SKY_LIGHT));
			let unlit = direct_light(clock, 38.0, 0.0);
			assert_eq!(unlit.strength, Vec3::ZERO);
			assert_eq!(unlit.direction, moon_direction(clock, 38.0));
		}
	}

	/// At half diffuse scale the directional sky contribution exceeds both curves at their ends.
	/// Crossing those clock times should neither extinguish the light nor switch bodies.
	#[test]
	fn the_sky_bridges_both_strength_curves() {
		for (edge, from_sun) in [(4.625, false), (5.25, true), (18.75, true), (19.375, false)] {
			for clock in [edge - 0.001, edge, edge + 0.001] {
				let light = direct_light(clock, 38.0, 0.5);
				let expected = if from_sun { sun_direction(clock, 38.0) } else { moon_direction(clock, 38.0) };
				assert_eq!(light.direction, expected, "{clock} o'clock");
				assert_eq!(light.strength, Vec3::splat(NIGHT_SKY_LIGHT * 0.25), "{clock} o'clock");
			}
		}
	}

	#[test]
	fn sun_matches_studio_samples() {
		// latitude, clock time, Studio's GetSunDirection()
		let samples = [
			(0.0, 14.5, Vec3::new(-0.558276, 0.727560, -0.398729)),
			(41.7333, 14.5, Vec3::new(-0.578192, 0.753514, 0.312908)),
			(-30.0, 3.0, Vec3::new(0.420604, -0.420604, -0.803856)),
			(90.0, 21.0, Vec3::new(-0.281928, -0.281928, 0.917079)),
			(23.5, 6.0, Vec3::new(1.0, 0.0, 0.000004)),
		];
		for (latitude, time, expected) in samples {
			let direction = sun_direction(time, latitude);
			assert!(direction.distance(expected) < 2e-4, "{latitude} {time}: {direction} vs {expected}");
		}
	}
}
