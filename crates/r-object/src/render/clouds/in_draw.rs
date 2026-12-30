use super::{VOLUME_BYTES, read_volume, volume_file};
use crate::render::gpu;

/// A volume and its mips as an R8 3D texture.
fn upload(gpu: &gpu::Gpu, label: &str, [width, height, depth]: [u32; 3], levels: &[Vec<u8>]) -> wgpu::TextureView {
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
	gpu.count_upload(levels.iter().map(|level| level.len() as u64).sum());
	texture.create_view(&Default::default())
}

/// The cloud volumes, the shape's and the detail's.
pub struct Volumes {
	pub shape: wgpu::TextureView,
	pub detail: wgpu::TextureView,
	_counted: Option<std::sync::Arc<gpu::HeldBytes>>,
}

fn load_volume(gpu: &gpu::Gpu, assets: &r_object_assets::Assets, path: &str) -> Result<wgpu::TextureView, String> {
	let (size, levels) = read_volume(&volume_file(assets, path)?.bytes).ok_or_else(|| format!("rbxasset://{path}: not an R8 3D DDS"))?;
	Ok(upload(gpu, path, size, &levels))
}

/// The cloud volumes with their mips (the install's, or r-object's own without one), or why not.
pub fn load(gpu: &gpu::Gpu, assets: &r_object_assets::Assets) -> Result<Volumes, String> {
	let (shape, detail) = (load_volume(gpu, assets, "sky/clouds.dds")?, load_volume(gpu, assets, "sky/cloudDetail3D.dds")?);
	let owned = [&shape, &detail].map(|view| gpu::Owned::Texture(view.texture().clone()));
	Ok(Volumes { _counted: gpu.count_held(VOLUME_BYTES, owned), shape, detail })
}

/// A 1 x 1 x 1 stand-in: no clouds drawn.
pub fn empty(gpu: &gpu::Gpu) -> wgpu::TextureView {
	upload(gpu, "no clouds", [1, 1, 1], &[vec![255]])
}
