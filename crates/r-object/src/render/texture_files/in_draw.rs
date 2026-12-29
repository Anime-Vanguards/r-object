//! What the crate `draw` has of `render::texture_files`, which itself is in `effects`

use super::*;
use anyhow::Result;
use parking_lot::Mutex;
use std::io::Read;

/// A kept texture's open `.tex` file and its header.
#[doc(hidden)]
pub struct Source {
	#[doc(hidden)]
	pub file: Mutex<std::fs::File>,
	#[doc(hidden)]
	pub format: r_object_image::PixelFormat,
	#[doc(hidden)]
	pub width: u32,
	#[doc(hidden)]
	pub height: u32,
	#[doc(hidden)]
	pub levels: u32,
	#[doc(hidden)]
	pub max_base: u32,
	/// Whether it is a normal map with its x in alpha ([`super::super::texels::drawn_format`])
	#[doc(hidden)]
	pub relief: bool,
	#[doc(hidden)]
	pub label: String,
}

impl Source {
	/// Reallocates heap strings on the calling thread so parallel prewarm worker pages are not pinned.
	pub(crate) fn repack_strings(&mut self) {
		self.label = self.label.as_str().to_owned();
	}

	#[doc(hidden)]
	pub fn lock(&self) -> parking_lot::MutexGuard<'_, std::fs::File> {
		self.file.lock()
	}

	/// The format of the texture made of it ([`super::super::texels::drawn_format`])
	#[doc(hidden)]
	pub fn drawn_format(&self, gpu: &Gpu) -> r_object_image::PixelFormat {
		super::super::texels::drawn_format(self.format, self.relief, gpu.is_software())
	}

	/// Its levels from `base` on: their bytes as copied (rows padded) and as held (the
	/// GPU's).
	#[doc(hidden)]
	pub fn span(&self, gpu: &Gpu, base: u32) -> (u64, u64) {
		let (levels, size) = layout(self.drawn_format(gpu), self.width, self.height, self.levels);
		let levels = &levels[base as usize..];
		(size - levels[0].offset, levels.iter().map(|level| level.row * level.rows).sum())
	}

	/// Reads its levels from `base` on into `staging` (as long as their span) for a texture of the format `drawn` ([`Source::drawn_format`]): decoded where
	/// that one holds texels and the file blocks.
	#[doc(hidden)]
	pub fn read_into(&self, drawn: r_object_image::PixelFormat, file: &mut std::fs::File, base: u32, staging: &mut [u8]) -> Result<()> {
		if drawn == self.format {
			return self.read_stored(file, base, staging);
		}
		let (stored, size) = layout(self.format, self.width, self.height, self.levels);
		let (levels, _) = layout(drawn, self.width, self.height, self.levels);
		let (stored, levels) = (&stored[base as usize..], &levels[base as usize..]);
		let mut blocks = vec![0u8; (size - stored[0].offset) as usize];
		self.read_stored(file, base, &mut blocks)?;
		for (from, to) in stored.iter().zip(levels) {
			let rows = blocks[(from.offset - stored[0].offset) as usize..].chunks(from.padded as usize).take(from.rows as usize);
			let level = rows.flat_map(|row| &row[..from.row as usize]).copied().collect();
			let image = r_object_image::Image { format: self.format, width: to.extent.width, height: to.extent.height, levels: vec![level], dxt5nm: self.relief, ..r_object_image::Image::from_rgba8(1, 1, vec![0; 4]) };
			let texels = super::super::texels::texels_of(&image);
			let into = staging[(to.offset - levels[0].offset) as usize..].chunks_mut(to.padded as usize);
			texels.levels[0].chunks(to.row as usize).zip(into).for_each(|(row, into)| into[..row.len()].copy_from_slice(row));
		}
		Ok(())
	}

	/// Reads its levels from `base` on into `levels`, as the file has them.
	fn read_stored(&self, file: &mut std::fs::File, base: u32, levels: &mut [u8]) -> Result<()> {
		use std::io::Seek;
		let (stored, _) = layout(self.format, self.width, self.height, self.levels);
		file.seek(std::io::SeekFrom::Start(HEADER as u64 + stored[base as usize].offset))
			.and_then(|_| file.read_exact(levels))
			.map_err(|error| anyhow::anyhow!("{}: reading its kept levels: {error}", self.label))
	}

	/// The average of its red channel, as its coarsest level holds it ([`GpuTexture::mean`]).
	#[doc(hidden)]
	pub fn mean(&self) -> Option<f32> {
		let (levels, _) = layout(self.format, self.width, self.height, self.levels);
		let (coarsest, last) = (self.levels - 1, levels.last()?);
		let mut padded = vec![0u8; (last.padded * last.rows) as usize];
		self.read_stored(&mut self.lock(), coarsest, &mut padded).ok()?;
		let texels: Vec<u8> = padded.chunks(last.padded as usize).flat_map(|row| &row[..last.row as usize]).copied().collect();
		Some(super::super::resources::red_mean(self.format, (self.width >> coarsest).max(1), (self.height >> coarsest).max(1), texels))
	}

	/// A texture of its levels from `base` on, copied by `encoder` from `staging` at `offset` (where
	/// [`Source::read_into`] put them).
	#[doc(hidden)]
	pub fn make(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, staging: &wgpu::Buffer, offset: u64, base: u32) -> super::super::resources::Held {
		let format = self.drawn_format(gpu);
		let (levels, _) = layout(format, self.width, self.height, self.levels);
		let levels = &levels[base as usize..];
		let start = levels[0].offset;
		let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
			label: Some(&self.label),
			size: wgpu::Extent3d { width: (self.width >> base).max(1), height: (self.height >> base).max(1), depth_or_array_layers: 1 },
			mip_level_count: self.levels - base,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: super::super::resources::texture_format(format),
			usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
			view_formats: &[],
		});
		for (index, level) in levels.iter().enumerate() {
			encoder.copy_buffer_to_texture(
				wgpu::TexelCopyBufferInfo { buffer: staging, layout: wgpu::TexelCopyBufferLayout { offset: offset + level.offset - start, bytes_per_row: Some(level.padded as u32), rows_per_image: Some(level.rows as u32) } },
				wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: index as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
				level.extent,
			);
		}
		let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
		let bytes = self.span(gpu, base).1;
		let _counted = gpu.count_held(bytes, [super::super::gpu::Owned::Texture(texture.clone())]);
		super::super::resources::Held { texture, view, base, bytes, _counted }
	}

	/// Its levels from `base` on, read straight into a staging buffer of their own and copied level
	/// by level into a texture of their own.
	pub(crate) fn read(&self, gpu: &Gpu, file: &mut std::fs::File, base: u32, room: &dyn Fn(u64) -> Result<()>) -> Result<super::super::resources::Held> {
		let (span, bytes) = self.span(gpu, base);
		room(bytes)?;
		let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("texture staging"), size: span.max(4), usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: true });
		let read = self.read_into(self.drawn_format(gpu), file, base, &mut staging.slice(..span.max(4)).get_mapped_range_mut()[..span as usize]);
		staging.unmap();
		read?;
		let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("texture upload") });
		let held = self.make(gpu, &mut encoder, &staging, 0, base);
		gpu.submit([encoder.finish()]);
		Ok(held)
	}
}
