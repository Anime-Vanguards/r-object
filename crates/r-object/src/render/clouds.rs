//! Terrain Clouds: the sky pass marches each sky pixel's ray through r-object's own cloud volumes ([`own`]; no Roblox install is
//! read for them), the shape volume (128 x 128 x 32, its mips by distance) eaten by the detail volume (32³), cut where Cover
//! puts its threshold, lit by the sun, the sky and the flat ambient, and laid over the sky; they also dim the sun on what is
//! near the camera ([`sun_cover`]).
//! The model is a generic one (clouds.wgsl, [`generic`]; docs/rendering.md "Clouds"), not calibrated against Studio.

use crate::scene::environment::{Atmosphere, Clouds};

/// The Covers that have a threshold of their own ([`Tuning::thresholds`]), with 0 and 1 at the ends.
const COVERS: [f32; 5] = [0.3, 0.45, 0.6, 0.75, 0.9];

/// The shape field's threshold by Cover, in between linearly.
pub fn threshold(cover: f32) -> f32 {
	let measured = tuned().thresholds;
	let mut table = vec![(0.0, 0.0)];
	table.extend(COVERS.iter().copied().zip(measured));
	table.push((1.0, 1.0));
	let cover = cover.clamp(0.0, 1.0);
	let upper = table.iter().position(|&(at, _)| at >= cover).unwrap_or(table.len() - 1).max(1);
	let ((x0, y0), (x1, y1)) = (table[upper - 1], table[upper]);
	y0 + (y1 - y0) * (cover - x0) / (x1 - x0)
}

/// The march and how the clouds are lit and laid over the sky (the sky pass's `clouds` and
/// `over_clouds`). `R_OBJECT_TUNE_CLOUDS="key=value,..."` sets them for fits (the keys are the fields' names).
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
	/// The march's steps through the layer
	pub steps: f32,
	/// The detail volume's amplitude against the shape field's values
	pub detail: f32,
	/// The detail volume's scale: its texture coordinate per unit of the clouds' space
	pub detail_scale: f32,
	/// Where the march's samples fall along the ray (a share of the way in)
	pub jitter: f32,
	/// The cover under which a pixel shows the sky alone
	pub cutoff: f32,
	/// How far the clouds' own √ radiance is weighed by the square of their cover as the sky's is
	/// (1, plain alpha blending) rather than added as it is (0)
	pub blend: f32,
	/// The sun's light's weight
	pub sun: f32,
	/// The sky light's weight
	pub sky: f32,
	/// The flat ambient's weight
	pub ambient: f32,
	/// The optical depth towards the sun's scale
	pub shadow: f32,
	/// The sky light's gray at the layer's bottom (rising 0.3 through it) while the sun is up
	pub sky_floor: f32,
	/// The sky light's gray once the sun is down
	pub sky_low: f32,
	/// The sun light scattered on however deep the point
	pub multiple: f32,
	/// Color's exponent
	pub power: f32,
	/// The threshold at Cover 0.3, 0.45, 0.6, 0.75 and 0.9. They were fitted on the shape volume of a Studio install (clouds
	/// and clouds-horizon: each Cover's clouded share of the views against Studio's); over r-object's own shape they are its
	/// own choice
	pub thresholds: [f32; 5],
	/// The extinction's scale (Density's own scale)
	pub extinction: f32,
	/// Density's exponent
	pub density_power: f32,
}

mod generic;
mod own;
pub use generic::{TUNING, sun_cover};
use own::Volume;


fn tuned() -> Tuning {
	static TUNED: std::sync::OnceLock<Tuning> = std::sync::OnceLock::new();
	*TUNED.get_or_init(|| {
		let mut tuning = TUNING;
		for pair in std::env::var("R_OBJECT_TUNE_CLOUDS").unwrap_or_default().split(',') {
			let Some((key, value)) = pair.split_once('=') else {
				continue;
			};
			let Ok(value) = value.trim().parse::<f32>() else {
				continue;
			};
			let field = match key.trim() {
				"steps" => &mut tuning.steps,
				"detail" => &mut tuning.detail,
				"detail_scale" => &mut tuning.detail_scale,
				"jitter" => &mut tuning.jitter,
				"cutoff" => &mut tuning.cutoff,
				"blend" => &mut tuning.blend,
				"sun" => &mut tuning.sun,
				"sky" => &mut tuning.sky,
				"ambient" => &mut tuning.ambient,
				"shadow" => &mut tuning.shadow,
				"sky_floor" => &mut tuning.sky_floor,
				"sky_low" => &mut tuning.sky_low,
				"multiple" => &mut tuning.multiple,
				"power" => &mut tuning.power,
				"t30" => &mut tuning.thresholds[0],
				"t45" => &mut tuning.thresholds[1],
				"t60" => &mut tuning.thresholds[2],
				"t75" => &mut tuning.thresholds[3],
				"t90" => &mut tuning.thresholds[4],
				"extinction" => &mut tuning.extinction,
				"density_power" => &mut tuning.density_power,
				_ => continue,
			};
			*field = value;
		}
		tuning
	})
}

/// The sky pass's six rows of cloud parameters (sky.wgsl `SkyParams`): `clouds` (x 1 when drawn, y the threshold, z
/// Density, w the steps), `cloud_color` (Color to [`Tuning::power`], w the detail's amplitude), `cloud_shape_params` (the
/// detail's scale, the march's start, the cutoff, the blend), `cloud_light` (sun, sky, ambient, shadow), `cloud_sky` (the
/// sky light's floor and low gray, the multiple scattering, the extinction) and `cloud_spare` (z and w what an Atmosphere
/// leaves of them: [`atmosphere_fade`]).
pub(crate) fn sky_uniform(clouds: Option<&Clouds>, atmosphere: Option<&Atmosphere>) -> [[f32; 4]; 6] {
	let Some(clouds) = clouds else {
		return [[0.0; 4]; 6];
	};
	let tuning = tuned();
	let density = clouds.density.clamp(0.0, 1.0).powf(tuning.density_power);
	let color = clouds.color.max(glam::Vec3::ZERO).powf(tuning.power);
	let [fade, fade_power] = atmosphere_fade(atmosphere);
	[
		[1.0, threshold(clouds.cover), density, tuning.steps.round().max(1.0)],
		[color.x, color.y, color.z, tuning.detail],
		[tuning.detail_scale, tuning.jitter, tuning.cutoff, tuning.blend],
		[tuning.sun, tuning.sky, tuning.ambient, tuning.shadow],
		[tuning.sky_floor, tuning.sky_low, tuning.multiple, tuning.extinction],
		[0.0, 0.0, fade, fade_power],
	]
}

/// What an Atmosphere leaves of the clouds along a direction `e` above the horizon: exp(-c sin(e)^-b),
/// [c, b]; [0, 0] without one. A Roblox client (0.747, level 21, Offset 0-0.5, Haze 0; notes/render.md
/// "Clouds"): none faded at Density 0.1, half their contrast against the hazed sky about 4 degrees up
/// at 0.3, 10 at 0.45, 17 at 0.6, 28 at 0.8: c = 0.544 max(Density - 0.08, 0)^3.4, b 1.95 (rms 0.024
/// over five Densities and eleven elevations). Offset 1 fades less and Haze 1 a little less (not
/// followed).
pub(crate) fn atmosphere_fade(atmosphere: Option<&Atmosphere>) -> [f32; 2] {
	let Some(atmosphere) = atmosphere else {
		return [0.0, 0.0];
	};
	[0.544 * (atmosphere.density - 0.08).max(0.0).powf(3.4), 1.95]
}

/// How many of a view's pixels (each way, its output pixels whatever the supersampling) one texel of the
/// clouds' buffer stands for: the march runs once a texel, blurred there by a 3 x 3 tent and read
/// through a second one (sky.wgsl `fs_clouds`, `fs_cloud_blur`, `buffered_clouds`), so their edges are
/// as soft in pixels at any view size.
const BUFFER_SCALE: u32 = 4;

/// The clouds' buffer's size for a target of `render_width` x `render_height` drawn at `supersample`.
pub fn buffer_size(render_width: u32, render_height: u32, supersample: u32) -> (u32, u32) {
	let scale = BUFFER_SCALE * supersample.max(1);
	(render_width.div_ceil(scale).max(1), render_height.div_ceil(scale).max(1))
}


/// A volume and its mips as an R8 3D texture.
fn upload(gpu: &super::gpu::Gpu, label: &str, [width, height, depth]: [u32; 3], levels: &[Vec<u8>]) -> wgpu::TextureView {
	let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
		label: Some(label),
		size: wgpu::Extent3d { width, height, depth_or_array_layers: depth },
		mip_level_count: levels.len() as u32,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D3,
		format: wgpu::TextureFormat::R8Unorm,
		usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
		view_formats: &[],
	});
	for (level, texels) in levels.iter().enumerate() {
		let size = [(width >> level).max(1), (height >> level).max(1), (depth >> level).max(1)];
		gpu.write_texture(
			wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
			texels,
			wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0]), rows_per_image: Some(size[1]) },
			wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] },
		);
	}
	texture.create_view(&Default::default())
}

/// r-object's own cloud volumes on the GPU, the shape's and the detail's.
pub struct Volumes {
	pub shape: wgpu::TextureView,
	pub detail: wgpu::TextureView,
}

/// r-object's own cloud volumes ([`own`]) with their mips.
pub fn load(gpu: &super::gpu::Gpu) -> Volumes {
	let (shape, detail) = own::volumes();
	Volumes { shape: upload(gpu, "cloud shape", shape.size, &shape.levels), detail: upload(gpu, "cloud detail", detail.size, &detail.levels) }
}

impl Volume {
	/// The first level at `at` (each coordinate 0 to 1 across the volume): trilinear, repeating every way, texel centres at
	/// (i + 0.5) / n, as the sampler reads it.
	fn sample(&self, at: glam::Vec3) -> f32 {
		let [nx, ny, nz] = self.size.map(|side| side as usize);
		let x = at.x * nx as f32 - 0.5;
		let y = at.y * ny as f32 - 0.5;
		let z = at.z * nz as f32 - 0.5;
		let (x0, y0, z0) = (x.floor(), y.floor(), z.floor());
		let (fx, fy, fz) = (x - x0, y - y0, z - z0);
		let wrap = |value: f32, n: usize| (value as i64).rem_euclid(n as i64) as usize;
		let mut sum = 0.0;
		for (dz, wz) in [(0.0, 1.0 - fz), (1.0, fz)] {
			for (dy, wy) in [(0.0, 1.0 - fy), (1.0, fy)] {
				for (dx, wx) in [(0.0, 1.0 - fx), (1.0, fx)] {
					let index = (wrap(z0 + dz, nz) * ny + wrap(y0 + dy, ny)) * nx + wrap(x0 + dx, nx);
					sum += wx * wy * wz * self.levels[0][index] as f32;
				}
			}
		}
		sum / 255.0
	}
}

/// A 1 x 1 x 1 stand-in: no clouds drawn.
pub fn empty(gpu: &super::gpu::Gpu) -> wgpu::TextureView {
	upload(gpu, "no clouds", [1, 1, 1], &[vec![255]])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_buffer_is_a_quarter_of_the_view_each_way() {
		assert_eq!(buffer_size(1600, 900, 1), (400, 225));
		assert_eq!(buffer_size(1601, 902, 1), (401, 226), "a part texel covers the edge");
		assert_eq!(buffer_size(3200, 1800, 2), (400, 225), "the output's pixels, whatever the supersampling");
		assert_eq!(buffer_size(1, 1, 1), (1, 1));
	}

	#[test]
	fn an_atmosphere_fades_the_clouds_by_its_density() {
		let atmosphere = |density: f32| Atmosphere { density, offset: 0.25, color: glam::Vec3::splat(0.78), decay: glam::Vec3::splat(0.44), glare: 0.0, haze: 0.0 };
		assert_eq!(atmosphere_fade(None), [0.0, 0.0]);
		assert_eq!(atmosphere_fade(Some(&atmosphere(0.05)))[0], 0.0, "too thin to fade them");
		// half their contrast about 4 degrees up at Density 0.3, 17 at 0.6 (a client's)
		let kept = |density: f32, degrees: f32| {
			let [c, b] = atmosphere_fade(Some(&atmosphere(density)));
			(-c * degrees.to_radians().sin().powf(-b)).exp()
		};
		assert!((kept(0.3, 4.0) - 0.5).abs() < 0.1 && (kept(0.6, 17.0) - 0.5).abs() < 0.1, "{} {}", kept(0.3, 4.0), kept(0.6, 17.0));
		assert!(kept(0.1, 2.0) > 0.98 && kept(0.8, 10.0) < 0.05);
	}

	#[test]
	fn the_uniform_carries_the_clouds() {
		let clouds = Clouds { cover: 0.6, density: 0.7, color: glam::Vec3::ONE };
		let rows = sky_uniform(Some(&clouds), None);
		assert_eq!(rows[0], [1.0, threshold(0.6), 0.7, TUNING.steps]);
		assert_eq!(sky_uniform(None, None), [[0.0; 4]; 6]);
	}

	#[test]
	fn cover_runs_through_the_measured_thresholds() {
		assert_eq!(threshold(0.0), 0.0);
		assert!((threshold(0.6) - TUNING.thresholds[2]).abs() < 1e-6);
		assert_eq!(threshold(2.0), 1.0);
		assert!(threshold(0.3) <= threshold(0.45), "the threshold rises with Cover");
	}

	#[test]
	fn a_volume_is_read_between_its_texels_and_round_its_edges() {
		let volume = Volume { size: [2, 1, 1], levels: vec![vec![0, 255]] };
		let read = |x: f32| volume.sample(glam::Vec3::new(x, 0.5, 0.5));
		assert_eq!((read(0.25), read(0.75)), (0.0, 1.0), "at the texels' middles");
		assert!((read(0.5) - 0.5).abs() < 1e-6 && (read(0.0) - 0.5).abs() < 1e-6 && (read(1.0) - 0.5).abs() < 1e-6, "between them, and round the edge");
		assert!((read(1.25) - read(0.25)).abs() < 1e-6, "it repeats");
	}
}
