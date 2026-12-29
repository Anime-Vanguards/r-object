//! What the crate `light` has of `render`, which itself is in `render`

use super::*;
use crate::scene::Trail;
use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use bytemuck::Pod;
use bytemuck::Zeroable;
use glam::{Mat4, Vec3, Vec4};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct LightData {
	#[doc(hidden)]
	pub position: [f32; 4],
	#[doc(hidden)]
	pub direction: [f32; 4],
	#[doc(hidden)]
	pub color: [f32; 4],
	#[doc(hidden)]
	pub right: [f32; 4],
	#[doc(hidden)]
	pub up: [f32; 4],
	/// x: the first of its six shadow map layers (-1 without Shadows), y 1 with Shadows, z how far
	/// behind a SurfaceLight's face its shadow is cast from, w its faces' texels a side
	#[doc(hidden)]
	pub shadow: [f32; 4],
	/// What its voxels give particles, beams, trails and far surfaces (common.wgsl `voxel_light`):
	/// rgb 1.98 · Brightness · Color², Color as `voxel_channel` has it, w how far from the light they reach
	#[doc(hidden)]
	pub voxel_color: [f32; 4],
	/// x: 1 when far surfaces take its voxels, 0 for a light placed with a playback (light-latency);
	/// y: what its shadow's depth goes over: its Range ([`shared_graze_ranges`]), a SurfaceLight's from its shadow's point
	/// behind the face; z: the tangent of half its Angle when its map is one aimed face (0: six faces); w: the first of its
	/// shadow's moment layers in `light_point_moments`
	#[doc(hidden)]
	pub extra: [f32; 4],
	/// rgb: 1 for each channel of its Color a client cannot light with ([`light_void`]), 0 otherwise; w unused
	#[doc(hidden)]
	pub blackout: [f32; 4],
}

impl LightData {
	/// Where it is and how far its voxels reach round there, a SurfaceLight's face's half extents added.
	#[doc(hidden)]
	pub fn voxel_reach(&self) -> (Vec3, f32) {
		(Vec3::new(self.position[0], self.position[1], self.position[2]), self.voxel_color[3] + self.right[3] + self.up[3])
	}
}

/// A view's four sides and its near plane (reversed Z: depth at most 1), a place in the view on the positive side of each.
#[doc(hidden)]
pub fn view_planes(view_projection: Mat4) -> [Vec4; 5] {
	let rows = [view_projection.row(0), view_projection.row(1), view_projection.row(2), view_projection.row(3)];
	[rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[3] - rows[2]]
}

/// Where a view's sun shadow maps reach ([`view_sun_cascades`]): its quality's, none under `RObjectNoSunShadowMaps`.
#[doc(hidden)]
pub fn sun_reach(quality: &crate::quality::Quality, environment: &crate::scene::Environment) -> Option<crate::quality::SunReach> {
	quality.sun_shadows.filter(|_| environment.sun_shadow_maps)
}

/// The box holding a trail from any side: each of its points' middles, half the distance between its ends all round. `None` when nothing
/// of it is drawn.
fn trail_extent(trail: &Trail) -> Option<(Vec3, Vec3)> {
	if trail.points.len() < 2 || !trail.lifetime.is_finite() {
		return None;
	}
	trail.points.iter().map(|point| ((point.position0 + point.position1) * 0.5, Vec3::splat(point.position0.distance(point.position1) * 0.5))).map(|(middle, half)| (middle - half, middle + half)).reduce(|(low, high), (a, b)| (low.min(a), high.max(b)))
}

/// The boxes of the beams and trails the world lights, where they stand (before a beam's ZOffset): the sun's shade falls on them as on parts.
#[doc(hidden)]
pub fn lit_ribbons(scene: &Scene) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
	let beams = scene.beams.iter().filter(|beam| beam.light_influence > 0.0).map(beams::in_draw::extent);
	beams.chain(scene.trails.iter().filter(|trail| trail.light_influence > 0.0).filter_map(trail_extent))
}

/// The sun the light grid carries for `views` (lightgrid::grid_sun): only when one of them can see past its sun
/// shadow maps (a level without them, or a camera farther than their reach from a corner of the scene's box, its ground's too, or of
/// a lit beam's or trail's), where it shades the sun, or when the scene has GUIs in the world the sun lights, whose sides turned from it take
/// their back light through it (gui.wgsl `gui_light`), or particles it lights, which take it through the grid alone
/// (particle.wgsl `particle_light`). Carrying it doubled the grid's build on 30,000 blocks over
/// 1,536 x 324 x 1,536 studs, for views that never read it.
#[doc(hidden)]
pub fn grid_sun_for(scene: &Scene, views: &[ViewRequest], framing: &crate::scene::Framing) -> Option<Vec3> {
	let sun = lightgrid::grid_sun(scene)?;
	if lightgrid::any_lit_gui(scene) || scene.particles.iter().any(|emitter| emitter.light_influence > 0.0) {
		return Some(sun);
	}
	framing.all?;
	let environment = &scene.environment;
	let past = |view: &ViewRequest| match sun_reach(&view_quality(view, environment), environment) {
		None => true,
		Some(reach) => {
			let camera = view.camera.place(framing.camera, view.width.max(1), view.height.max(1));
			framing.all.into_iter().chain(lit_ribbons(scene)).any(|(min, max)| (0..8).any(|corner| {
				let point = Vec3::new(if corner & 1 == 0 { min.x } else { max.x }, if corner & 2 == 0 { min.y } else { max.y }, if corner & 4 == 0 { min.z } else { max.z });
				camera.distance(point) > reach.full
			}))
		}
	};
	views.iter().any(past).then_some(sun)
}

/// The graphics quality a view draws at: its `quality` level, level 21 without one, under the scene's Lighting (its
/// LightingStyle and PrioritizeLightingQuality, as a Roblox client at that level draws them).
#[doc(hidden)]
pub fn view_quality(request: &ViewRequest, environment: &crate::scene::Environment) -> crate::quality::Quality {
	crate::quality::Quality::for_environment(request.quality.unwrap_or(crate::quality::TOP), environment)
}

/// The sky light's cube resolution, texels a face side (sky-kernel: a white image over dark ones
/// lights the axis it faces with 0.5438 of a white sky and each neighbour with 0.1140, as 4 x 4
/// texels give, 0.5437 / 0.1141; finer cubes 0.554 / 0.112).
#[doc(hidden)]
pub const SKY_LIGHT_TEXELS: u32 = 4;

/// The sky cube the reflections start from, texels a face side: as many as the sharpest level a client mirrors ([`mirrored_level`]).
#[doc(hidden)]
pub const SKY_CUBE_TEXELS: u32 = 128;

/// The sky pass draws the skybox's images themselves, up to this many texels a side (a place's
/// 1024² skybox drawn from a cube of 256 lost its clouds' edges: the lobby-sky experiment's "sky" runs 64-85 % within
/// 2 of 255, 98.8-99.9 % from the images).
#[doc(hidden)]
pub const SKY_IMAGE_TEXELS: u32 = 1024;

/// Lighting derived from a sky, cached per sky.
pub struct EnvironmentMaps {
	/// Why the skybox drawn is not the scene's own ([`SkyBase`])
	#[doc(hidden)]
	pub instead: Option<Arc<str>>,
	#[doc(hidden)]
	pub sky: wgpu::TextureView,
	/// The skybox's own images, drawn in their detail by the sky pass (else it draws `sky`)
	#[doc(hidden)]
	pub images: Option<SkyImages>,
	#[doc(hidden)]
	pub specular: wgpu::TextureView,
	/// The chain distant surfaces fade into through the Atmosphere: `specular` unless SkyboxOrientation
	/// turns the skybox, which the fade does not take, or the time of day dims the sky, which a mirror
	/// shows dimmer than the sky they fade into ([`CubeImage::mirrored`])
	#[doc(hidden)]
	pub faded: wgpu::TextureView,
	#[doc(hidden)]
	pub specular_levels: u32,
	#[doc(hidden)]
	pub cube: [Vec3; 6],
	/// What the haze drawn adds to the reflected one's, per cube face (frame `haze_light`; the
	/// specular chain's alpha holds the haze's share, blurred level by level as the colour)
	#[doc(hidden)]
	pub haze: Option<[Vec3; 6]>,
	#[doc(hidden)]
	pub bytes: u64,
	/// What counts them ([`gpu::Gpu::count_held`]), its images' apart
	#[doc(hidden)]
	pub _counted: Option<Arc<gpu::HeldBytes>>,
}

/// The texels a face of the size a skybox's images share ([`shared_sky_size`]) has at most, where none of the images has more.
#[doc(hidden)]
pub const SKY_SHARED_TEXELS: u64 = 4096 * 4096;

/// The one size a skybox's six images are drawn at, from their own: the widest by the tallest, so that images of one size keep it. Images
/// of shapes so far apart that this is larger than both [`SKY_SHARED_TEXELS`] and every one of them share it halved along its longer
/// side until it isn't.
#[doc(hidden)]
pub fn shared_sky_size(sizes: &[(u32, u32)]) -> (u32, u32) {
	let texels = |(width, height): (u32, u32)| u64::from(width) * u64::from(height);
	let mut shared = sizes.iter().fold((1, 1), |(wide, high), &(width, height)| (width.max(wide), height.max(high)));
	let most = sizes.iter().map(|&size| texels(size)).fold(SKY_SHARED_TEXELS, u64::max);
	while texels(shared) > most {
		if shared.0 >= shared.1 { shared.0 /= 2 } else { shared.1 /= 2 }
	}
	shared
}

/// The skybox's six images as the sky pass draws them where their own blocks can't be: at one size ([`shared_sky_size`]), as the levels
/// of [`sky_texel_levels`] with the first one's size.
#[doc(hidden)]
pub fn sky_texels(faces: &[environment::SkyFace; 6], below: Vec<Option<Vec<Vec<u8>>>>, sizes: &[(u32, u32)]) -> (u32, u32, Vec<Vec<Vec<u8>>>) {
	let (width, height) = shared_sky_size(sizes);
	sky_texel_levels(faces, below, sizes, width, height)
}

/// Row `y` of a skybox image's RGBA8 texels at `width` x `height`: its own when it has that size, else sampled
/// bilinearly on its stored values at the larger grid's texel centres, its edges clamped, as the GPU
/// samples it stretched over its face (the sky pass's images share one size).
fn stretched_row(face: &environment::SkyFace, width: u32, height: u32, y: u32, out: &mut [u8]) {
	let texels = face.texels().unwrap_or_default();
	if face.width == width && face.height == height {
		let row = width as usize * 4;
		out.copy_from_slice(&texels[y as usize * row..][..row]);
		return;
	}
	let (from_wide, from_high) = (face.width.max(1), face.height.max(1));
	let v = ((y as f32 + 0.5) / height as f32 * from_high as f32 - 0.5).clamp(0.0, (from_high - 1) as f32);
	let (y0, fy) = (v.floor() as u32, v.fract());
	let y1 = (y0 + 1).min(from_high - 1);
	for x in 0..width {
		let u = ((x as f32 + 0.5) / width as f32 * from_wide as f32 - 0.5).clamp(0.0, (from_wide - 1) as f32);
		let (x0, fx) = (u.floor() as u32, u.fract());
		let x1 = (x0 + 1).min(from_wide - 1);
		for channel in 0..4 {
			let at = |x: u32, y: u32| texels.get(((y * from_wide + x) * 4 + channel) as usize).copied().unwrap_or(0) as f32;
			let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * fx;
			let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * fx;
			out[(x * 4 + channel) as usize] = (top + (bottom - top) * fy).round() as u8;
		}
	}
}

/// One skybox image: its texels as stored (RGBA8) read as radiance, the same at the sky light's
/// resolution, and its size; a BC1 image's own blocks and mips too.
#[doc(hidden)]
pub struct SkyFaceImages {
	#[doc(hidden)]
	pub radiance: environment::SkyFace,
	#[doc(hidden)]
	pub light: environment::SkyFace,
	/// The level of the image its reflections start from ([`mirrored_level`])
	#[doc(hidden)]
	pub mirror: environment::SkyFace,
	#[doc(hidden)]
	pub blocks: Option<Vec<Vec<u8>>>,
	/// A BC1 image's levels under the first as RGBA8 texels, for a GPU that can't take its blocks ([`sky_texel_levels`])
	#[doc(hidden)]
	pub below: Option<Vec<Vec<u8>>>,
	#[doc(hidden)]
	pub width: u32,
	#[doc(hidden)]
	pub height: u32,
	/// True when the face is remote or its local file bytes were proven to match its snapshot.
	#[doc(hidden)]
	pub verified: bool,
}

#[doc(hidden)]
pub type EnvCacheKey = (String, String, Option<(Vec3, Vec3)>, Option<crate::scene::environment::Atmosphere>, (Vec3, Vec3), Vec3);

/// Computes `(sky_key, env_key, tint, atmosphere, glare_light, glare_tint)` identically for both
/// live [`Renderer::environment`] lookups and zero-VRAM [`prewarm::CpuPrewarm`].
#[doc(hidden)]
pub fn environment_cache_key(scene: &Scene, sky_snaps: &[Option<(std::path::PathBuf, r_object_assets::FileSnapshot)>; 6]) -> EnvCacheKey {
	let sky = match &scene.environment.sky {
		Some(sky) => sky,
		None => &Default::default(),
	};
	let lighting = &scene.environment;
	let atmosphere = lighting.drawn_atmosphere().filter(|atmosphere| atmosphere.haze > 0.0);
	let glare_light = environment::glare_light(lighting.clock_time, lighting.geographic_latitude);
	let glare_tint = environment::glare_tint(lighting.color_shift_top, lighting.environment_diffuse_scale);
	let atmosphere_key = atmosphere.map(|atmosphere| {
		let glare = (atmosphere.glare > 0.0).then(|| format!("{:.4?}|{:.4}|{:.4?}", glare_light, lighting.brightness, glare_tint));
		format!("{:.4}|{:.4?}|{:.4?}|{:.4}|{glare:?}", atmosphere.haze, atmosphere.color, atmosphere.decay, atmosphere.glare)
	});
	let tint = environment::sky_tint(lighting.clock_time, lighting.environment_diffuse_scale);
	let tint_key = tint.map(|tint| format!("{tint:.4?}"));
	let skybox: [String; 6] = std::array::from_fn(|index| match &sky_snaps[index] {
		Some((_, snap)) => snap.stamp.stamp_uri(&sky.skybox[index]),
		None => content_key(&sky.skybox[index]),
	});
	let sky_key = format!("{skybox:?}|{:?}", sky.skybox_orientation);
	let key = format!("{sky_key}|{atmosphere_key:?}|{tint_key:?}");
	(sky_key, key, tint, atmosphere, glare_light, glare_tint)
}

/// The level of a skybox image (RGBA8) its reflections start from, with its size: the last with at least SKY_CUBE_TEXELS a side, one of
/// the image's own, or of the levels a client makes for an image that has none. The levels are averages of the stored values, so bright
/// clouds in a mirror are darker and softer than an average of their light: on the scene board's mirror ball
/// (color/SmoothPlastic-reflectance-1, studio-automation sim-53d9d2c) the default sky's own level of 128 leaves 0.72, 0.93 and 0.76 of 255
/// (RMS in red, green and blue), hardly more than r-object's own picture read back in the same way (0.69, 0.87 and 0.75), where the light
/// of the finer texels averaged leaves 1.66, 1.24 and 0.95. A share of the 256 or the 64 level brings it no closer.
#[doc(hidden)]
pub fn mirrored_level(image: &r_object_image::Image) -> (u32, u32, Vec<u8>) {
	let level = |image: &r_object_image::Image| {
		let level = own_mirrored_level(image);
		let (width, height, _) = image.level_size(level);
		(width, height, image.levels[level].clone())
	};
	if mirrors_a_made_level(image) {
		let mut image = image.clone();
		r_object_image::generate_mips_client(&mut image);
		return level(&image);
	}
	level(image)
}

/// Whether the level an image's reflections start from is one a client makes: of a larger image without levels
fn mirrors_a_made_level(image: &r_object_image::Image) -> bool {
	image.levels.len() == 1 && image.width.min(image.height) >= 2 * SKY_CUBE_TEXELS
}

/// Which of an image's own levels its reflections start from ([`mirrored_level`])
fn own_mirrored_level(image: &r_object_image::Image) -> usize {
	let sharp = |level: &usize| {
		let (width, height, _) = image.level_size(*level);
		width.min(height) >= SKY_CUBE_TEXELS
	};
	(0..image.levels.len()).rev().find(sharp).unwrap_or(0)
}

/// One skybox image's file, and whether it is proven to match its snapshot ([`SkyFaceImages::verified`]).
#[doc(hidden)]
pub fn fetch_sky_face(assets: &r_object_assets::Assets, uri: &str, snap: Option<&(std::path::PathBuf, r_object_assets::FileSnapshot)>) -> Result<(Arc<r_object_assets::Fetched>, bool)> {
	Ok(match snap {
		Some((path, snap)) => {
			run_test_read_hook(path);
			assets.fetch_local_with_snapshot(uri, path, *snap).map_err(|error| anyhow!("{error}"))?
		}
		None => (assets.fetch(uri).map_err(|error| anyhow!("{error}"))?, !names_local_file(uri)),
	})
}

/// Decodes one skybox image on CPU into radiance, sky-light level, and optional BC1 blocks.
#[doc(hidden)]
pub fn decode_sky_face(assets: &r_object_assets::Assets, uri: &str, snap: Option<&(std::path::PathBuf, r_object_assets::FileSnapshot)>) -> Result<SkyFaceImages> {
	decode_fetched_sky_face(uri, fetch_sky_face(assets, uri, snap)?)
}

/// [`decode_sky_face`] of a file fetched before ([`fetch_sky_face`]).
#[doc(hidden)]
pub fn decode_fetched_sky_face(uri: &str, (fetched, verified): (Arc<r_object_assets::Fetched>, bool)) -> Result<SkyFaceImages> {
	let image = r_object_image::Origin::of(fetched.downloaded()).decode(&fetched.bytes).map_err(|error| anyhow!("{uri}: {error}"))?;
	let blocks = (image.format == r_object_image::PixelFormat::Bc1 && image.layers <= 1 && image.depth <= 1 && image.width % 4 == 0 && image.height % 4 == 0).then(|| image.levels.clone());
	// the level it mirrors, when that is one of the file's own in BC1 blocks: in the card's blend of their colours, for a client's card reads
	// it into the sky's cube (r-object-image bc.rs `bc1_green_is_drawn_as_recorded`). That is 0.2 % more green light in the default sky
	let drawn = if mirrors_a_made_level(&image) { None } else { r_object_image::bc1_level_as_drawn(&image, own_mirrored_level(&image)) };
	let mut image = r_object_image::to_rgba8(&image);
	let level = image.levels.first().context("sky face without pixels")?;
	let radiance = |texel: Vec3| linear(texel) * SKY_RADIANCE;
	let table: Box<[f32; 256]> = Box::new(std::array::from_fn(|value| radiance(Vec3::splat(value as f32 / 255.0)).x));
	let light_level = |image: &r_object_image::Image| {
		(0..image.levels.len()).find(|&level| {
			let (width, height, _) = image.level_size(level);
			width <= SKY_LIGHT_TEXELS && height <= SKY_LIGHT_TEXELS
		})
	};
	let light_scale = own_sky::light_scale(&fetched);
	// the level the light reads: the file's own, or the one of the chain a client makes of an image file, on the stored
	// values (so a skybox of light and dark areas lights less than its picture's light averages to)
	let halves = image.width == image.height && image.width > SKY_LIGHT_TEXELS && image.width.is_power_of_two();
	let made = (halves && light_level(&image).is_none()).then(|| {
		let mut chain = image.clone();
		r_object_image::generate_mips_client(&mut chain);
		chain
	});
	let lit = made.as_ref().unwrap_or(&image);
	let light = match light_level(lit) {
		// (an image of 4 x 4 or less is its own level, whatever smaller ones it brings: read below)
		Some(mip) if mip > 0 => {
			let (width, height, _) = lit.level_size(mip);
			let pixels = lit.levels[mip].chunks_exact(4).map(|px| radiance(Vec3::new(px[0] as f32, px[1] as f32, px[2] as f32) / 255.0) * light_scale).collect();
			environment::SkyFace { width, height, pixels: environment::SkyPixels::Radiance(pixels), has_alpha: false }
		}
		_ => {
			let side = SKY_LIGHT_TEXELS;
			let mut pixels = Vec::with_capacity((side * side) as usize);
			for y in 0..side {
				for x in 0..side {
					let (x0, x1) = (x * image.width / side, ((x + 1) * image.width / side).max(x * image.width / side + 1).min(image.width));
					let (y0, y1) = (y * image.height / side, ((y + 1) * image.height / side).max(y * image.height / side + 1).min(image.height));
					let mut sum = Vec3::ZERO;
					for py in y0.min(image.height - 1)..y1 {
						for px in x0.min(image.width - 1)..x1 {
							let at = ((py * image.width + px) * 4) as usize;
							sum += Vec3::new(level[at] as f32, level[at + 1] as f32, level[at + 2] as f32) / 255.0;
						}
					}
					let count = ((x1 - x0.min(image.width - 1)) * (y1 - y0.min(image.height - 1))).max(1) as f32;
					// (a side the chain doesn't halve to 4: the same average, exact; our own choice)
					pixels.push(radiance(sum / count) * light_scale);
				}
			}
			environment::SkyFace { width: side, height: side, pixels: environment::SkyPixels::Radiance(pixels), has_alpha: false }
		}
	};
	// (an image without levels: the chain already made for the light. One with some of its own keeps them, though its light may need a made one)
	let (wide, high, rgba) = mirrored_level(if image.levels.len() == 1 { lit } else { &image });
	let rgba = drawn.unwrap_or(rgba);
	let mirror = environment::SkyFace { width: wide, height: high, pixels: environment::SkyPixels::Texels { rgba, radiance: table.clone() }, has_alpha: image.has_alpha };
	let (width, height) = (image.width, image.height);
	let rgba = std::mem::take(&mut image.levels[0]);
	let below = blocks.is_some().then(|| image.levels.split_off(1));
	let face = environment::SkyFace { width, height, pixels: environment::SkyPixels::Texels { rgba, radiance: table }, has_alpha: image.has_alpha };
	Ok(SkyFaceImages { radiance: face, light, mirror, blocks, below, width, height, verified })
}

/// The first of `levels` of an image `size` a side of at most SKY_IMAGE_TEXELS.
#[doc(hidden)]
pub fn first_sky_level(levels: usize, size: u32) -> usize {
	(0..levels).find(|&level| (size >> level) <= SKY_IMAGE_TEXELS).unwrap_or(0)
}

/// The bytes made on the way from six faces of `sizes` to levels of `width` x `height` ([`stretched_texels`],
/// [`sky_texel_levels`]): every face not of that size at it, and the levels under all six, a third of them.
#[doc(hidden)]
pub fn sky_stretch_bytes(sizes: &[(u32, u32)], width: u32, height: u32) -> u64 {
	let stretched = sizes.iter().filter(|size| **size != (width, height)).count() as u64;
	(stretched + 2) * u64::from(width) * u64::from(height) * 4
}

/// Six skybox faces as RGBA8 levels, [level][face], from the first of at most SKY_IMAGE_TEXELS a side, with that level's size:
/// the images' own smaller levels where all six are square, of one size and have as many (`below`: BC1 images, the levels the
/// GPU reads of their blocks, so the sky is the same in either form), box-filtered ones otherwise.
fn sky_texel_levels(faces: &[environment::SkyFace; 6], below: Vec<Option<Vec<Vec<u8>>>>, sizes: &[(u32, u32)], width: u32, height: u32) -> (u32, u32, Vec<Vec<Vec<u8>>>) {
	let alike = width == height && sizes.iter().all(|size| *size == (width, height));
	let own: Option<Vec<Vec<Vec<u8>>>> = below.into_iter().collect();
	let Some(own) = own.filter(|own| alike && own.iter().all(|face| face.len() == own[0].len())) else {
		return build_sky_rgba_mips(faces, width, height);
	};
	let count = own[0].len() + 1;
	let first = (0..count).find(|&level| (width >> level) <= SKY_IMAGE_TEXELS).unwrap_or(0);
	let levels = (first..count)
		.map(|level| match level {
			0 => faces.iter().map(|face| face.texels().unwrap_or_default().to_vec()).collect(),
			_ => own.iter().map(|face| face[level - 1].clone()).collect(),
		})
		.collect();
	((width >> first).max(1), (height >> first).max(1), levels)
}

/// Box-filters six skybox images, stretched to `width` x `height`, down to mip levels starting at `<= SKY_IMAGE_TEXELS`.
/// The levels above that one are only passed through, two rows of each at a time: six faces of 4096 x 4096 take
/// 32 MiB, the levels given back, instead of 512.
fn build_sky_rgba_mips(faces: &[environment::SkyFace; 6], width: u32, height: u32) -> (u32, u32, Vec<Vec<Vec<u8>>>) {
	let mut sizes = vec![(width, height)];
	while let Some(&(wide, high)) = sizes.last()
		&& (wide > 1 || high > 1)
	{
		sizes.push(((wide / 2).max(1), (high / 2).max(1)));
	}
	let first = (0..sizes.len()).find(|&level| (width.max(height) >> level) <= SKY_IMAGE_TEXELS).unwrap_or(0);
	let mut chains: Vec<std::vec::IntoIter<Vec<u8>>> = faces.par_iter().map(|face| sky_face_levels(face, &sizes, first).into_iter()).collect();
	let levels = (first..sizes.len()).map(|_| chains.iter_mut().map(|chain| chain.next().unwrap_or_default()).collect()).collect();
	((width >> first).max(1), (height >> first).max(1), levels)
}

/// One face's levels from `first` on, of the chain of `sizes`, box-filtered row by row.
fn sky_face_levels(face: &environment::SkyFace, sizes: &[(u32, u32)], first: usize) -> Vec<Vec<u8>> {
	/// Takes the next row of level `at`: kept if the level is, and halved into the next level with the row it pairs with.
	fn take(row: &[u8], at: usize, sizes: &[(u32, u32)], first: usize, waiting: &mut [Option<Vec<u8>>], taken: &mut [u32], kept: &mut [Vec<u8>]) {
		if at >= first {
			kept[at - first].extend_from_slice(row);
		}
		let (Some(&next), (wide, high)) = (sizes.get(at + 1), sizes[at]) else { return };
		let y = taken[at];
		taken[at] += 1;
		if y.is_multiple_of(2) && high > 1 {
			let waiting = waiting[at].get_or_insert_default();
			waiting.clear();
			waiting.extend_from_slice(row);
			return;
		}
		let mut out = vec![0u8; next.0 as usize * 4];
		{
			let above = if high > 1 { waiting[at].as_deref().unwrap_or(row) } else { row };
			for x in 0..next.0 {
				for channel in 0..4 {
					let at = |row: &[u8], dx: u32| row[((x * 2 + dx).min(wide - 1) * 4 + channel) as usize] as u32;
					out[(x * 4 + channel) as usize] = ((at(above, 0) + at(above, 1) + at(row, 0) + at(row, 1) + 2) / 4) as u8;
				}
			}
		}
		take(&out, at + 1, sizes, first, waiting, taken, kept);
	}
	let (width, height) = sizes[0];
	let mut kept: Vec<Vec<u8>> = sizes[first..].iter().map(|size| Vec::with_capacity(size.0 as usize * size.1 as usize * 4)).collect();
	let (mut waiting, mut taken) = (vec![None; sizes.len()], vec![0; sizes.len()]);
	let mut row = vec![0u8; width as usize * 4];
	for y in 0..height {
		stretched_row(face, width, height, y, &mut row);
		take(&row, 0, sizes, first, &mut waiting, &mut taken, &mut kept);
	}
	kept
}

/// Converts a cubemap (with optional haze alpha cube) to packed `Rgba16Float` half-precision words.
#[doc(hidden)]
pub fn cube_to_halves(cube: &CubeImage, alpha: Option<&CubeImage>) -> Vec<u16> {
	let mut halves = Vec::with_capacity(cube.faces.iter().map(|face| face.len() * 4).sum());
	for (face, texels) in cube.faces.iter().enumerate() {
		for (index, c) in texels.iter().enumerate() {
			halves.extend([half(c.x), half(c.y), half(c.z), half(alpha.map_or(1.0, |alpha| alpha.faces[face][index].x))]);
		}
	}
	halves
}

/// One mip level of a prefiltered specular cubemap: `(side_texels, packed_rgba16f_halves)`.
#[doc(hidden)]
pub type SpecularLevel = (u32, Vec<u16>);
/// A full prefiltered specular cubemap chain: `(base_side_texels, mip_levels)`.
#[doc(hidden)]
pub type SpecularChain = (u32, Vec<SpecularLevel>);

/// Prefilters `source` into `levels` specular mip levels packed as `Rgba16Float` words, times the skybox images' `alpha`
/// ([`environment::sky_alpha`]) where they have any.
#[doc(hidden)]
pub fn build_specular_chain(source: &CubeImage, alpha: Option<&CubeImage>, haze: Option<&environment::AtmosphereSky>, levels: u32) -> SpecularChain {
	let halved = |mut cube: CubeImage| {
		while cube.size > 128 {
			cube = cube.downsample();
		}
		cube
	};
	let base = halved(alpha.map_or_else(|| source.clone(), |alpha| source.clone().times(alpha)));
	let haze = haze.map(|hazed| hazed.haze_cube(base.size)).map(|haze| match alpha {
		Some(alpha) => haze.times(&halved(alpha.clone())),
		None => haze,
	});
	let make = || filtered_chain(&base, haze.as_ref(), levels);
	if crate::testing::on() { kept_skies::chain(&base, haze.as_ref(), levels, make) } else { make() }
}

/// The chain filtered from `base`, its alpha from `haze` filtered as it is.
#[doc(hidden)]
pub fn filtered_chain(base: &CubeImage, haze: Option<&CubeImage>, levels: u32) -> SpecularChain {
	let (chain, shares) = match haze {
		Some(haze) => {
			let [chain, shares] = environment::prefilter_specular_all([base, haze], levels);
			(chain, Some(shares))
		}
		None => (environment::prefilter_specular(base, levels), None),
	};
	let packed = chain
		.iter()
		.enumerate()
		.map(|(level, image)| (image.size, cube_to_halves(image, shares.as_ref().map(|shares| &shares[level]))))
		.collect();
	(base.size, packed)
}

/// The skybox's six images for the sky pass (shaders/sky.wgsl `skybox`): a 2D array in Bk, Dn, Ft,
/// Lf, Rt, Up order with mips, its size in bytes, and what the pass does with them as the cube had.
#[doc(hidden)]
pub struct SkyImages {
	#[doc(hidden)]
	pub view: wgpu::TextureView,
	#[doc(hidden)]
	pub bytes: u64,
	#[doc(hidden)]
	pub _counted: Option<Arc<gpu::HeldBytes>>,
	#[doc(hidden)]
	pub rotation: glam::Mat3,
	#[doc(hidden)]
	pub tint: Option<(Vec3, Vec3)>,
	#[doc(hidden)]
	pub atmosphere: Option<environment::AtmosphereParams>,
	/// Which of the six images have see-through parts, by bits. The others' alpha is not read: a BC1 image without alpha can
	/// hold blocks whose fourth colour is black, which the GPU, taking them for BC1 with alpha, reads as clear
	#[doc(hidden)]
	pub see_through: u32,
}

/// The skybox images' alpha as a cube like the sky's ([`environment::sky_alpha`]), when they have any, and the same without
/// SkyboxOrientation's turn, when it turns the skybox.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct SkyAlpha {
	/// Which of the six have some, by bits ([`SkyImages::see_through`])
	#[doc(hidden)]
	pub faces: u32,
	#[doc(hidden)]
	pub turned: Option<CubeImage>,
	#[doc(hidden)]
	pub upright: Option<CubeImage>,
}

impl SkyAlpha {
	#[doc(hidden)]
	pub fn of(faces: &[environment::SkyFace; 6], orientation: Vec3) -> Self {
		let turned = environment::sky_alpha(faces, SKY_CUBE_TEXELS, orientation);
		let upright = (turned.is_some() && orientation != Vec3::ZERO).then(|| environment::sky_alpha(faces, SKY_CUBE_TEXELS, Vec3::ZERO)).flatten();
		let faces = faces.iter().enumerate().fold(0, |bits, (index, face)| bits | u32::from(face.has_alpha) << index);
		Self { faces, turned, upright }
	}

	/// The one of the sky distant surfaces fade into, which keeps the skybox unturned
	#[doc(hidden)]
	pub fn faded(&self) -> Option<&CubeImage> {
		self.upright.as_ref().or(self.turned.as_ref())
	}
}

impl Weighed for EnvironmentMaps {
	fn bytes(&self) -> u64 {
		self.bytes
	}
}

/// The effects' textures and bind groups a frame drew with ([`Renderer::effect_bindings`]): the
/// next frame whose emitters, beams and trails name the same textures in the same order takes them as
/// they are. A recorded fight's 368 emitters and 71 beams (145 textures) looked their textures up
/// and made their bind groups again every frame, 1.1 ms of each frame's draw thread.
#[derive(Clone)]
#[doc(hidden)]
pub struct EffectBindings {
	/// Of the scene's effects' textures in order
	#[doc(hidden)]
	pub hash: u64,
	/// The textures, and the views their groups bind
	#[doc(hidden)]
	pub held: Vec<(Arc<GpuTexture>, wgpu::TextureView)>,
	#[doc(hidden)]
	pub particles: Vec<particles::ParticleGroup>,
	#[doc(hidden)]
	pub beams: Vec<Option<Arc<wgpu::BindGroup>>>,
	#[doc(hidden)]
	pub trails: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// Missing/stand-in reports replayed when these bindings are reused
	#[doc(hidden)]
	pub missing: Vec<String>,
	/// Why a beam's or a trail's texture is not drawn, or is drawn from a stand-in, by its URI
	#[doc(hidden)]
	pub ribbon_reasons: HashMap<String, String>,
	/// Until when failed effect loads stand for fresh loads
	#[doc(hidden)]
	pub retry: Option<prepared::Retry>,
	/// True when prepared by an offline view with missing or stand-in textures (never reused by online views)
	#[doc(hidden)]
	pub offline_only: bool,
}

/// A scene ready to draw from any camera.
#[doc(hidden)]
pub struct Prepared {
	#[doc(hidden)]
	pub geometry: Arc<prepared::PreparedGeometry>,
	/// Each view's light grid, and which of them is drawn now
	#[doc(hidden)]
	pub view_lights: Vec<ViewLight>,
	#[doc(hidden)]
	pub view: usize,
	/// While a view draws under levels of detail (`geometry` its copy, render::levels): the shared
	/// preparation, which its shadow maps draw from, at full detail as Studio draws shadows (a
	/// Performance mesh at its third level cast its full shadow, notes/cost.md "Levels of detail")
	#[doc(hidden)]
	pub casters: Option<Arc<prepared::PreparedGeometry>>,
	#[doc(hidden)]
	pub immutable: bool,
	/// Every local light (each view binds those it can see, `view_lights`)
	#[doc(hidden)]
	pub lights: Vec<LightData>,
	#[doc(hidden)]
	pub environment: Arc<EnvironmentMaps>,
	/// GlobalShadows with the sun or moon lighting: each view draws its cascades (`sun_cascades`)
	#[doc(hidden)]
	pub sun_shadows: bool,
	#[doc(hidden)]
	pub bounds: Option<(Vec3, Vec3)>,
	/// Lighting's directional light (environment::direct_light): towards it, and its strength as a
	/// share of Brightness
	#[doc(hidden)]
	pub sun_direction: Vec3,
	#[doc(hidden)]
	pub sun_strength: Vec3,
	/// Each beam's texture bind group (white where its texture cannot be loaded)
	#[doc(hidden)]
	pub beam_textures: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// Each trail's texture bind group (as beams')
	#[doc(hidden)]
	pub trail_textures: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// The scene's Highlights, when any covers a drawn part.
	#[doc(hidden)]
	pub highlights: Option<Arc<highlights::PreparedHighlights>>,
	/// Every emitter's particles and texture
	#[doc(hidden)]
	pub particles: particles::PreparedParticles,
}

/// The light grid as one view reads it.
#[doc(hidden)]
pub struct ViewLight {
	#[doc(hidden)]
	pub light_box: Option<light_box::LightBox>,
	/// [`lightgrid::Place::sun_apart`]
	#[doc(hidden)]
	pub sun_apart: bool,
	#[doc(hidden)]
	pub grid: Option<(wgpu::TextureView, Vec3, Vec3, Option<Vec3>)>,
}

impl std::ops::Deref for Prepared {
	type Target = prepared::PreparedGeometry;

	fn deref(&self) -> &Self::Target {
		&self.geometry
	}
}

impl Prepared {
	/// The light grid of the view drawn now.
	#[doc(hidden)]
	pub fn light(&self) -> Option<&ViewLight> {
		self.view_lights.get(self.view)
	}

	/// What shadow maps draw (and the shadow cache keys on): the shared preparation, at full detail.
	#[doc(hidden)]
	pub fn casters(&self) -> &Arc<prepared::PreparedGeometry> {
		self.casters.as_ref().unwrap_or(&self.geometry)
	}
}

/// Roblox's colour decode: a square (gamma 2.0), measured against Studio (notes/render.md).
#[doc(hidden)]
pub fn linear(color: Vec3) -> Vec3 {
	color * color
}

/// The CPU state and its exact texture belong to one live clip. Neither can
/// expire or be displaced by a different view in the shared preparation cache.
#[doc(hidden)]
pub struct LiveGrid {
	#[doc(hidden)]
	pub state: lightgrid::GridState,
	#[doc(hidden)]
	pub drawn: Arc<prepared::PreparedGrid>,
	/// Light-grid key when `state` has no incremental `Detail` (built by `CpuPrewarm` with
	/// `keep = false`): while subsequent frames produce the same key, `drawn` is reused directly;
	/// on the first filler change, `build_live` lazily builds full `Detail`.
	#[doc(hidden)]
	pub key: Option<Vec<u8>>,
}

/// A live view's next light grid, built on a thread of its own while the frames draw with the one they have ([`lightgrid::LivePlace`]).
#[doc(hidden)]
pub struct NextGrid {
	place: lightgrid::Place,
	made: std::sync::mpsc::Receiver<LiveGrid>,
	/// What its thread made, once that is done: none in it where that made no grid
	ready: Option<Option<LiveGrid>>,
}

impl NextGrid {
	/// Starts to build the grid at `place`. One thread builds them all, and what a build spreads over threads stays on it: a frame
	/// that waits for the pool's threads would take up such work itself.
	pub fn start(place: lightgrid::Place, build: impl FnOnce() -> Option<LiveGrid> + Send + 'static) -> NextGrid {
		static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
		let (sender, made) = std::sync::mpsc::sync_channel(1);
		let run = move || {
			// (a panic ends the process on such a pool: without a grid the view goes on with the one it has)
			if let Ok(Some(grid)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(build)) {
				let _ = sender.send(grid);
			}
		};
		match POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(1).thread_name(|_| "r-object-next-grid".into()).build().ok()) {
			Some(pool) => pool.spawn(run),
			None => run(),
		}
		NextGrid { place, made, ready: None }
	}

	pub fn place(&self) -> lightgrid::Place {
		self.place
	}

	fn asked(&mut self) -> Option<&Option<LiveGrid>> {
		if self.ready.is_none() {
			self.ready = match self.made.try_recv() {
				Err(std::sync::mpsc::TryRecvError::Empty) => None,
				made => Some(made.ok()),
			};
		}
		self.ready.as_ref()
	}

	pub fn is_ready(&mut self) -> bool {
		matches!(self.asked(), Some(Some(_)))
	}

	/// Whether its thread ended without a grid.
	pub fn failed(&mut self) -> bool {
		matches!(self.asked(), Some(None))
	}

	/// The grid, once it [`is_ready`](Self::is_ready).
	pub fn take(self) -> Option<LiveGrid> {
		self.ready.flatten()
	}

	/// Waits for its thread (a test's frames would go by faster).
	pub fn wait(&mut self) {
		if self.ready.is_none() {
			self.ready = Some(self.made.recv().ok());
		}
	}
}

#[cfg(test)]
mod sky_level_tests {
	use super::*;

	/// The levels of six images made row by row are, byte for byte, the ones of whole stretched images halved one after another,
	/// whatever the images' sizes and the size they are stretched to.
	#[test]
	fn levels_made_row_by_row_are_those_of_whole_images() {
		let mut seed = 0x9e37_79b9u32;
		let mut random = move || {
			seed ^= seed << 13;
			seed ^= seed >> 17;
			seed ^= seed << 5;
			seed >> 7
		};
		let sizes = [(1, 1), (1, 8), (8, 1), (2, 7), (7, 2), (5, 3), (16, 16), (64, 32), (2048, 2), (3, 2050), (2049, 5), (4096, 3)];
		for (width, height) in sizes {
			for own in [true, false] {
				let faces: [environment::SkyFace; 6] = std::array::from_fn(|_| {
					let (wide, high) = if own { (width, height) } else { (1 + random() % 9, 1 + random() % 9) };
					let rgba = (0..wide * high * 4).map(|_| random() as u8).collect();
					environment::SkyFace { width: wide, height: high, pixels: environment::SkyPixels::Texels { rgba, radiance: Box::new([0.0; 256]) }, has_alpha: true }
				});
				let mut sides = (width, height);
				let mut whole: Vec<Vec<u8>> = faces
					.iter()
					.map(|face| {
						let texels = face.texels().unwrap();
						if own {
							return texels.to_vec();
						}
						let mut out = Vec::new();
						for y in 0..height {
							let v = ((y as f32 + 0.5) / height as f32 * face.height as f32 - 0.5).clamp(0.0, (face.height - 1) as f32);
							for x in 0..width {
								let u = ((x as f32 + 0.5) / width as f32 * face.width as f32 - 0.5).clamp(0.0, (face.width - 1) as f32);
								for channel in 0..4 {
									let at = |x: u32, y: u32| texels[((y.min(face.height - 1) * face.width + x.min(face.width - 1)) * 4 + channel) as usize] as f32;
									let row = |y: u32| at(u as u32, y) + (at(u as u32 + 1, y) - at(u as u32, y)) * u.fract();
									out.push((row(v as u32) + (row(v as u32 + 1) - row(v as u32)) * v.fract()).round() as u8);
								}
							}
						}
						out
					})
					.collect();
				let (first_width, first_height, levels) = build_sky_rgba_mips(&faces, width, height);
				let mut given = levels.into_iter();
				let mut shown = false;
				loop {
					if sides.0.max(sides.1) <= SKY_IMAGE_TEXELS {
						if !shown {
							assert_eq!((first_width, first_height), sides, "{width} x {height}");
							shown = true;
						}
						assert!(given.next().expect("a level") == whole, "{width} x {height}: its level of {sides:?}");
					}
					if sides == (1, 1) {
						break;
					}
					let next = ((sides.0 / 2).max(1), (sides.1 / 2).max(1));
					for face in &mut whole {
						let mut out = Vec::new();
						for y in 0..next.1 {
							for x in 0..next.0 {
								for channel in 0..4 {
									let at = |x: u32, y: u32| u32::from(face[((y.min(sides.1 - 1) * sides.0 + x.min(sides.0 - 1)) * 4 + channel) as usize]);
									out.push(((at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1) + 2) / 4) as u8);
								}
							}
						}
						*face = out;
					}
					sides = next;
				}
				assert!(given.next().is_none(), "{width} x {height}: levels past the last");
			}
		}
	}
}
