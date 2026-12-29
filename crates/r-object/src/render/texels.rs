//! What a kept texture file (render::texture_files) holds, byte for byte: which image a texture key
//! draws (its upload with r-object's own mips and compression), how it goes up (as it
//! is, or expanded to RGBA8 where the device takes no block compression or its size is not whole
//! blocks) and the `.tex` layout it is written in.
//!
//! The code deciding a kept file's bytes is this file (with its part in texels/in_render.rs) and r-object-image, with the locked versions of r-object-image's
//! dependencies: build.rs hashes exactly those into `R_OBJECT_TEXTURE_CODE` (tests/texture_code.rs fails
//! when they use code it leaves out), the folder the files are kept under, so a build whose texels could differ
//! never reads another's files, and a rebuild that changed none of them keeps every one (the hash took
//! all of resources.rs, texture_files.rs and Cargo.lock before: each change to the GPU caches, the
//! residency's reads or any dependency made every texture again, a map's first frame 10 s instead of
//! 0.1). Keep anything that changes a texel or the layout here; code elsewhere only finds, reads and
//! uploads the files: only this file makes a [`Kept`], and only of a texture made from the sources
//! its name stands for ([`Made::kept`]).

use anyhow::Result;

use crate::scene::{is_editable_image_uri, is_image_copy_uri};

/// What a texture is sampled as. All are uploaded raw (UNORM): the shader decodes colour itself (a
/// square, or sRGB for a SurfaceAppearance's map). Normal and single-channel maps from RGBA8 sources are
/// compressed on upload (BC5 / BC4: 4x / 8x smaller, error under one fourteenth of a block's range),
/// so large scenes' textures fit the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureUse {
	Color,
	Data,
	/// A normal map (BC5 of X and Y when compressible).
	Normal,
	/// A single-channel map read from red: roughness, metalness (BC4 when compressible).
	Scalar,
}

impl TextureUse {
	pub fn is_normal(self) -> bool {
		self == TextureUse::Normal
	}
}

/// A `.tex` file's bytes, as only [`Made::kept`] gives them: what texture_files keeps.
#[doc(hidden)]
pub struct Kept(Vec<u8>);

impl Kept {
	#[doc(hidden)]
	pub fn bytes(&self) -> &[u8] {
		&self.0
	}

	/// The file of `image` (as uploaded, [`uploadable`]) drawn as `usage`, for tests.
	#[doc(hidden)]
	pub fn of(image: &r_object_image::Image, usage: TextureUse) -> Option<Kept> {
		file_bytes(image, usage).map(Kept)
	}
}

/// A texture as made, before [`uploadable`].
#[doc(hidden)]
pub struct Made {
	#[doc(hidden)]
	pub image: r_object_image::Image,
	/// Whether the key always makes these texels: not where a map it reads is refused, which the store asks for again after a day
	/// ([`super::Renderer::rough_levels`])
	#[doc(hidden)]
	pub lasting: bool,
}

impl Made {
	/// The file to keep of it, drawn as `usage` (`bc`: the device takes block-compressed formats);
	/// `None` when its levels are not whole or not [`Made::lasting`] (it is then made every time).
	#[doc(hidden)]
	pub fn kept(&self, usage: TextureUse, bc: bool) -> Option<Kept> {
		if !self.lasting {
			return None;
		}
		file_bytes(&uploadable(&self.image, bc), usage).map(Kept)
	}

	#[doc(hidden)]
	pub fn into_image(self) -> r_object_image::Image {
		self.image
	}
}

/// An EditableImage drawn as a normal map keeps its blue channel as the normal's z: a Roblox client lights such a map
/// by (2 x - 1, 2 y - 1, 2 blue - 1) normalised, whatever its blue (0.747, fixtures/sky-reflections.luau "normal-z":
/// blue 255 to 0 under x 200, 128 and 60), where a BC5 map keeps x and y alone and the shader rebuilds z from them. It stays RGBA8,
/// a copy's with box mips of its stored values.
#[doc(hidden)]
pub fn keeps_blue(uri: &str, usage: TextureUse) -> bool {
	usage == TextureUse::Normal && is_editable_image_uri(uri)
}

/// A local image file's texture: its bytes decoded, with its mips and block compression. An EditableImage has no mips, as in
/// Studio, so a fine pattern stays one seen small (render::recorded_editable_image_tests); a copy of one has them.
#[doc(hidden)]
pub fn local_texture(uri: &str, bytes: &[u8], usage: TextureUse, supports_bc: bool) -> Result<Made> {
	let mut image = r_object_image::decode(bytes).map_err(|error| anyhow::anyhow!("{uri}: {error}"))?;
	if image.format == r_object_image::PixelFormat::Rgba8 && image.levels.len() <= 1 {
		let blue = keeps_blue(uri, usage);
		match usage {
			_ if is_editable_image_uri(uri) && !is_image_copy_uri(uri) => {}
			TextureUse::Normal if blue => r_object_image::generate_mips(&mut image),
			TextureUse::Color => r_object_image::generate_mips_client(&mut image),
			TextureUse::Normal => normal_mips(&mut image),
			TextureUse::Data | TextureUse::Scalar => r_object_image::generate_mips(&mut image),
		}
		let compressed = match usage {
			TextureUse::Normal if blue => None,
			TextureUse::Normal if !image.dxt5nm => r_object_image::encode_bc5(&image),
			TextureUse::Scalar => r_object_image::encode_bc4(&image),
			_ => None,
		};
		if let Some(compressed) = compressed.filter(|_| supports_bc) {
			image = compressed;
		}
	}
	Ok(Made { image, lasting: true })
}

/// A `.tex` file: this, then format, width, height, levels and flags (u32, little-endian), the bytes
/// its levels hold unpadded and the bytes that follow (u64), then the levels.
pub(super) const MAGIC: &[u8; 8] = b"RORTEX1\0";
#[doc(hidden)]
pub const HEADER: usize = 48;
/// Rows padded to this for buffer-to-texture copies.
const ROW_ALIGNMENT: u64 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64;

#[doc(hidden)]
pub const FLAG_ALPHA: u32 = 1;
#[doc(hidden)]
pub const FLAG_DXT5NM: u32 = 2;
#[doc(hidden)]
pub const FLAG_NORMAL_RG: u32 = 4;

fn format_code(format: r_object_image::PixelFormat) -> u32 {
	use r_object_image::PixelFormat;
	match format {
		PixelFormat::Rgba8 => 1,
		PixelFormat::Bc1 => 2,
		PixelFormat::Bc2 => 3,
		PixelFormat::Bc3 => 4,
		PixelFormat::Bc4 => 5,
		PixelFormat::Bc5 => 6,
		PixelFormat::Bc7 => 7,
	}
}

fn format_of(code: u32) -> Option<r_object_image::PixelFormat> {
	use r_object_image::PixelFormat;
	Some(match code {
		1 => PixelFormat::Rgba8,
		2 => PixelFormat::Bc1,
		3 => PixelFormat::Bc2,
		4 => PixelFormat::Bc3,
		5 => PixelFormat::Bc4,
		6 => PixelFormat::Bc5,
		7 => PixelFormat::Bc7,
		_ => return None,
	})
}

/// A level as it is copied: its copy extent, its rows' bytes unpadded and padded, its rows and its
/// offset in the file's levels.
#[doc(hidden)]
pub struct Level {
	pub extent: wgpu::Extent3d,
	pub row: u64,
	pub padded: u64,
	pub rows: u64,
	pub offset: u64,
}

/// Every level's layout and their total size, as [`super::resources::GpuTexture::upload`] copies them.
#[doc(hidden)]
pub fn layout(format: r_object_image::PixelFormat, width: u32, height: u32, levels: u32) -> (Vec<Level>, u64) {
	let mut offset = 0;
	let mut out = Vec::with_capacity(levels as usize);
	for level in 0..levels {
		let (w, h) = ((width >> level).max(1), (height >> level).max(1));
		let (row, rows, extent) = match format.block_bytes() {
			Some(block) => (w.div_ceil(4) as u64 * block as u64, h.div_ceil(4) as u64, wgpu::Extent3d { width: w.div_ceil(4) * 4, height: h.div_ceil(4) * 4, depth_or_array_layers: 1 }),
			None => (w as u64 * 4, h as u64, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }),
		};
		let padded = row.next_multiple_of(ROW_ALIGNMENT);
		out.push(Level { extent, row, padded, rows, offset });
		offset += padded * rows;
	}
	(out, offset)
}

/// The flags a texture made from `image` (as uploaded, [`uploadable`]) for `usage` takes:
/// `[has_alpha, dxt5nm, normal_rg]`, as [`super::resources::GpuTexture::upload`] sets them.
fn image_flags(image: &r_object_image::Image, usage: TextureUse) -> [bool; 3] {
	[image.has_alpha, image.dxt5nm, usage.is_normal() && image.format == r_object_image::PixelFormat::Bc5]
}

/// The `.tex` file of `image` (as uploaded, [`uploadable`]) drawn as `usage`; `None` when its levels
/// are not whole (it is then made every time).
fn file_bytes(image: &r_object_image::Image, usage: TextureUse) -> Option<Vec<u8>> {
	if image.depth > 1 || image.layers > 1 || image.levels.is_empty() || image.width == 0 || image.height == 0 || image.format.block_bytes().is_none() && image.format != r_object_image::PixelFormat::Rgba8 {
		return None;
	}
	let (levels, size) = layout(image.format, image.width, image.height, image.levels.len() as u32);
	if levels.iter().zip(&image.levels).any(|(level, data)| (data.len() as u64) < level.row * level.rows) {
		return None;
	}
	let [has_alpha, dxt5nm, normal_rg] = image_flags(image, usage);
	let flags = if has_alpha { FLAG_ALPHA } else { 0 } | if dxt5nm { FLAG_DXT5NM } else { 0 } | if normal_rg { FLAG_NORMAL_RG } else { 0 };
	// what GpuTexture::upload counts: every level's bytes as decoded
	let unpadded: u64 = image.levels.iter().map(|level| level.len() as u64).sum();
	let mut bytes = Vec::with_capacity(HEADER + size as usize);
	bytes.extend_from_slice(MAGIC);
	for word in [format_code(image.format), image.width, image.height, image.levels.len() as u32, flags] {
		bytes.extend_from_slice(&word.to_le_bytes());
	}
	bytes.extend_from_slice(&unpadded.to_le_bytes());
	bytes.extend_from_slice(&size.to_le_bytes());
	bytes.resize(HEADER, 0);
	for (level, data) in levels.iter().zip(&image.levels) {
		for row in 0..level.rows {
			let start = (row * level.row) as usize;
			bytes.extend_from_slice(&data[start..start + level.row as usize]);
			bytes.resize(bytes.len() + (level.padded - level.row) as usize, 0);
		}
	}
	Some(bytes)
}

/// What a `.tex` file's header says: format, width, height, levels, flags, unpadded bytes, size.
#[doc(hidden)]
pub struct Header {
	pub format: r_object_image::PixelFormat,
	pub width: u32,
	pub height: u32,
	pub levels: u32,
	pub flags: u32,
	pub bytes: u64,
	pub size: u64,
}

#[doc(hidden)]
pub fn header(bytes: &[u8; HEADER]) -> Option<Header> {
	if &bytes[..8] != MAGIC {
		return None;
	}
	let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
	let long = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
	let header = Header { format: format_of(word(8))?, width: word(12), height: word(16), levels: word(20), flags: word(24), bytes: long(28), size: long(36) };
	(header.width > 0 && header.height > 0 && header.levels > 0 && header.levels <= 32 && layout(header.format, header.width, header.height, header.levels).1 == header.size).then_some(header)
}

/// `image` as [`super::resources::GpuTexture::upload`] puts it on the GPU (`bc`: the device takes
/// block-compressed formats): block-compressed as it is where the device takes BC and its size is
/// whole blocks, else expanded to RGBA8.
pub(super) fn uploadable(image: &r_object_image::Image, bc: bool) -> std::borrow::Cow<'_, r_object_image::Image> {
	if expands(image, bc) { std::borrow::Cow::Owned(texels_of(image)) } else { std::borrow::Cow::Borrowed(image) }
}

/// `image`'s blocks as texels. A normal map's x lies in its alpha (`dxt5nm`), between a block's two alphas in sevenths, which a graphics card doesn't round to
/// bytes: here each goes to the nearest byte. [`r_object_image::to_rgba8`] lets them fall 2/7 of a byte short on average, which leaned every map by as much: the top
/// of a black Leather block had 147.1 of 255 in the sun instead of 149.5 (recorded_sun_tests `black_blocks_show_the_suns_highlight_as_recorded`).
#[doc(hidden)]
pub fn texels_of(image: &r_object_image::Image) -> r_object_image::Image {
	use r_object_image::PixelFormat;
	let mut texels = r_object_image::to_rgba8(image);
	if image.format == PixelFormat::Bc3 && image.dxt5nm {
		// (a BC3 block's first half is a BC4 block)
		let alphas = |level: &Vec<u8>| level.chunks_exact(16).flat_map(|block| &block[..8]).copied().collect();
		let x = r_object_image::Image { format: PixelFormat::Bc4, width: image.width, height: image.height, levels: image.levels.iter().map(alphas).collect(), ..r_object_image::Image::from_rgba8(1, 1, vec![0; 4]) };
		for (level, x) in texels.levels.iter_mut().zip(r_object_image::to_rgba8(&x).levels) {
			level.iter_mut().skip(3).step_by(4).zip(x.iter().step_by(4)).for_each(|(alpha, x)| *alpha = *x);
		}
	}
	texels
}

fn expands(image: &r_object_image::Image, bc: bool) -> bool {
	let block_aligned = image.width % 4 == 0 && image.height % 4 == 0;
	image.format != r_object_image::PixelFormat::Rgba8 && (!bc || !block_aligned)
}

/// The format of the texture that shows a map kept in `format`: its own, but a normal map's BC3 (`relief`, [`r_object_image::Image::dxt5nm`]) goes up decoded
/// where Windows' software renderer draws. That one cuts the number between the two greens of a block to a whole byte, a graphics card rounds it to the nearest.
/// So the flat byte 127, which a block holds as two thirds of 125 and a third of 130, came out as 126, every flat map leaned by a byte, and a plate at the edge of
/// the sun's light had 143 of 255 instead of 188 (docs_material_tests `a_variants_normal_map_of_127_is_flat`).
pub(super) fn drawn_format(format: r_object_image::PixelFormat, relief: bool, software: bool) -> r_object_image::PixelFormat {
	if software && relief && format == r_object_image::PixelFormat::Bc3 { r_object_image::PixelFormat::Rgba8 } else { format }
}

/// The bytes of [`uploadable`]'s levels, without making them.
#[doc(hidden)]
pub fn uploaded_bytes(image: &r_object_image::Image, bc: bool) -> u64 {
	if !expands(image, bc) {
		return image.levels.iter().map(|level| level.len() as u64).sum();
	}
	let texels = |level: usize| {
		let (width, height, depth) = image.level_size(level);
		u64::from(width) * u64::from(height) * u64::from(depth) * u64::from(image.layers.max(1))
	};
	(0..image.levels.len()).map(|level| texels(level) * 4).sum()
}

/// The mip chain of an RGBA8 tangent-space normal map (x in red, y in green, levels 1.. replaced): each texel the
/// renormalised average of the 2 x 2 unit normals below it (z rebuilt from x and y), alpha averaged. A box filter of the
/// stored values would flatten the slopes level by level. Sizes that do not halve evenly fall back to that box filter.
pub fn normal_mips(image: &mut r_object_image::Image) {
	use r_object_image::PixelFormat;
	let (mut width, mut height) = (image.width as usize, image.height as usize);
	if image.format != PixelFormat::Rgba8 || image.levels.len() != 1 || image.depth > 1 || image.layers > 1 || image.levels[0].len() != width * height * 4 {
		r_object_image::generate_mips(image);
		return;
	}
	let mut dims = (width, height);
	while dims != (1, 1) {
		if (dims.0 > 1 && dims.0 % 2 == 1) || (dims.1 > 1 && dims.1 % 2 == 1) {
			r_object_image::generate_mips(image);
			return;
		}
		dims = ((dims.0 / 2).max(1), (dims.1 / 2).max(1));
	}
	// unit normals and alpha in floats, so levels do not drift through rounding
	let mut texels: Vec<[f32; 4]> = image.levels[0]
		.chunks_exact(4)
		.map(|p| {
			let x = p[0] as f32 / 127.5 - 1.0;
			let y = p[1] as f32 / 127.5 - 1.0;
			let z = (1.0 - x * x - y * y).max(0.0).sqrt();
			[x, y, z, p[3] as f32 / 255.0]
		})
		.collect();
	let encode = |value: f32| ((value * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
	while (width, height) != (1, 1) {
		let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
		let (step_x, step_y) = (width / next_width, height / next_height);
		let mut next = Vec::with_capacity(next_width * next_height);
		for y in 0..next_height {
			for x in 0..next_width {
				let mut sum = [0.0f32; 4];
				for dy in 0..step_y {
					for dx in 0..step_x {
						let texel = texels[(y * step_y + dy) * width + x * step_x + dx];
						for (total, value) in sum.iter_mut().zip(texel) {
							*total += value;
						}
					}
				}
				let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt().max(1e-6);
				let count = (step_x * step_y) as f32;
				next.push([sum[0] / length, sum[1] / length, sum[2] / length, sum[3] / count]);
			}
		}
		image.levels.push(next.iter().flat_map(|n| [encode(n[0]), encode(n[1]), encode(n[2]), (n[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect());
		texels = next;
		(width, height) = (next_width, next_height);
	}
}

/// [`normal_mips`] of `image`'s first level, then `format` of it (BC5 or a material's BC3; a size of whole blocks, not DXT5nm)
/// as [`r_object_image::encode_bc5`] makes it, bit for bit, made a row at a time ([`NormalChain`]): neither
/// the levels nor the unit normals of the first one (a 4096² map's 256 MB of floats) are held whole.
/// Chains normal_mips makes otherwise (sides that do not halve evenly, not one RGBA8 level) are made
/// whole as before.
pub fn normal_chain(mut image: r_object_image::Image, format: r_object_image::PixelFormat) -> r_object_image::Image {
	use r_object_image::PixelFormat;
	let single = image.format == PixelFormat::Rgba8 && image.levels.len() == 1 && image.depth <= 1 && image.layers <= 1 && image.levels[0].len() == image.width as usize * image.height as usize * 4;
	let format = if image.dxt5nm { PixelFormat::Rgba8 } else { format };
	let Some(mut chain) = single.then(|| NormalChain::new(image.width, image.height, format, false)).flatten() else {
		normal_mips(&mut image);
		return r_object_image::encode_bc5(&image).filter(|_| format != PixelFormat::Rgba8).unwrap_or(image);
	};
	let base = std::mem::take(&mut image.levels[0]);
	for row in base.chunks_exact(image.width as usize * 4) {
		chain.push(row);
	}
	chain.finish_like(image, base)
}

/// [`normal_chain`] of a first level that comes a row at a time: each level made from two rows of the
/// one above as normal_mips sums them (the unit normals of the first level's texels, renormalised
/// sums, alpha averaged), encoded as its rows come.
pub struct NormalChain {
	levels: Vec<r_object_image::LevelEncoder>,
	/// A row of the level above each level's next row reads with it, where it halves down
	pending: Vec<Option<Vec<[f32; 4]>>>,
	format: r_object_image::PixelFormat,
	keep_first: bool,
	width: u32,
	height: u32,
}

impl NormalChain {
	/// The chain of a `width` x `height` normal map in `format`: RGBA8, or where the size is whole blocks BC5, or BC3 as a client keeps a
	/// material's ([`r_object_image::normal_level`]); `None` where normal_mips makes it otherwise (a side that does not halve evenly at
	/// some level).
	/// `keep_first`: the first level's rows are kept too (else the caller has them).
	pub fn new(width: u32, height: u32, format: r_object_image::PixelFormat, keep_first: bool) -> Option<NormalChain> {
		use r_object_image::PixelFormat;
		let count = u32::BITS - width.max(height).max(1).leading_zeros();
		let dims = |level: u32| ((width >> level).max(1), (height >> level).max(1));
		let halves = (0..count).all(|level| {
			let (w, h) = dims(level);
			(w == 1 || w.is_multiple_of(2)) && (h == 1 || h.is_multiple_of(2))
		});
		if !halves {
			return None;
		}
		let format = if width.is_multiple_of(4) && height.is_multiple_of(4) { format } else { PixelFormat::Rgba8 };
		let encoder = |(width, height)| match format {
			PixelFormat::Bc3 => r_object_image::normal_level(width, height),
			_ => r_object_image::LevelEncoder::new(format, width, height),
		};
		let levels = (0..count).map(|level| encoder(dims(level))).collect();
		Some(NormalChain { levels, pending: vec![None; count as usize], format, keep_first: keep_first || format != PixelFormat::Rgba8, width, height })
	}

	/// Takes the first level's next row (`width` RGBA8 texels).
	pub fn push(&mut self, row: &[u8]) {
		if self.keep_first {
			self.levels[0].push(row);
		}
		let dims = |level: usize| (((self.width >> level).max(1)) as usize, ((self.height >> level).max(1)) as usize);
		let encode = |value: f32| ((value * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
		// unit normals and alpha in floats, as normal_mips reads the first level
		let mut row: Vec<[f32; 4]> = row
			.chunks_exact(4)
			.map(|p| {
				let x = p[0] as f32 / 127.5 - 1.0;
				let y = p[1] as f32 / 127.5 - 1.0;
				let z = (1.0 - x * x - y * y).max(0.0).sqrt();
				[x, y, z, p[3] as f32 / 255.0]
			})
			.collect();
		for level in 0..self.levels.len() - 1 {
			let ((w, h), (next_width, next_height)) = (dims(level), dims(level + 1));
			let (step_x, step_y) = (w / next_width, h / next_height);
			let rows = if step_y == 2 {
				match self.pending[level].take() {
					Some(first) => [first, row],
					None => {
						self.pending[level] = Some(row);
						return;
					}
				}
			} else {
				[row, Vec::new()]
			};
			// each texel the renormalised sum of the unit normals below it, alpha averaged: normal_mips' sums
			let next: Vec<[f32; 4]> = (0..next_width)
				.map(|x| {
					let mut sum = [0.0f32; 4];
					for below in &rows[..step_y] {
						for dx in 0..step_x {
							for (total, value) in sum.iter_mut().zip(below[x * step_x + dx]) {
								*total += value;
							}
						}
					}
					let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt().max(1e-6);
					let count = (step_x * step_y) as f32;
					[sum[0] / length, sum[1] / length, sum[2] / length, sum[3] / count]
				})
				.collect();
			let bytes: Vec<u8> = next.iter().flat_map(|n| [encode(n[0]), encode(n[1]), encode(n[2]), (n[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect();
			self.levels[level + 1].push(&bytes);
			row = next;
		}
	}

	/// The image, once every row came: a decoded PNG's (`has_alpha`: r_object_image::PngRows::has_alpha).
	pub fn finish(self, has_alpha: bool) -> r_object_image::Image {
		let like = r_object_image::Image { has_alpha, ..r_object_image::Image::from_rgba8(1, 1, vec![0; 4]) };
		let like = r_object_image::Image { width: self.width, height: self.height, levels: Vec::new(), ..like };
		self.finish_like(like, Vec::new())
	}

	/// The image `like` describes with the levels made (`first`: its first level, where it was not kept).
	fn finish_like(self, mut like: r_object_image::Image, first: Vec<u8>) -> r_object_image::Image {
		let format = self.format;
		let mut made: Vec<Vec<u8>> = self.levels.into_iter().map(r_object_image::LevelEncoder::finish).collect();
		if format == r_object_image::PixelFormat::Rgba8 && !first.is_empty() {
			made[0] = first;
		}
		like.levels = made;
		if format == r_object_image::PixelFormat::Rgba8 {
			return like;
		}
		// as encode_bc5 marks a normal map's blocks; a material's hold x in their alpha
		r_object_image::Image { format, has_alpha: false, srgb: Some(false), dxt5nm: format == r_object_image::PixelFormat::Bc3, ..like }
	}
}

/// Which chain a texture's colour takes ([`super::Renderer::chain`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Colour {
	/// An image file's (`r_object_image::generate_mips_client`)
	ImageFile,
	/// A downloaded asset's: a box in linear light, stored as sRGB, BC7 where the device takes it (BC3's few steps left a material's
	/// colour up to 2 levels of 255 off)
	Asset,
	/// A material's downloaded colour map ([`material_key`]), built in or a MaterialVariant's, as a client keeps it
	/// (`r_object_image::MaterialChain`; notes/materials.md "Smaller levels"): the square root of light. The same image on a Texture is
	/// kept as an image's
	Material,
	/// A Texture's and a mesh's own downloaded image, and a Decal's by analogy ([`image_key`]): a box on the stored values, as an image
	/// file's, packed as a client packs it (`r_object_image::encode_bc3`): BC3, BC1 where it is opaque
	Image,
}

/// What [`mask_key`] puts before an EmissiveMask image's URI.
#[doc(hidden)]
pub const MASK_PREFIX: &str = "r-object-mask:";

/// What [`material_key`] puts before the URI of a material's colour or normal map, or of a SurfaceAppearance's normal map.
#[doc(hidden)]
pub const MATERIAL_PREFIX: &str = "r-object-material:";

/// The texture key of a material's colour or normal map (an asset; other content by its own URI): the image packed as a material's
/// ([`Colour::Material`], [`r_object_image::normal_level`]), apart from the same image on a Decal or a mesh. The shader squares a colour
/// map's texels ([`keeps_root_light`]).
#[doc(hidden)]
pub fn material_key(uri: &str) -> String {
	let asset = matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. }));
	if asset { format!("{MATERIAL_PREFIX}{uri}") } else { uri.to_string() }
}

/// What [`older_key`] puts after [`MATERIAL_PREFIX`], before the two numbers, a `|` and the colour map's URI.
const OLDER_PREFIX: &str = "r-object-older:";

/// The texture key of a built-in material's colour map: where it shows its 2022 map in other colours without the 2022 materials
/// ([`super::materials::older_colors`]) that map in those ([`in_older_colors`]).
#[doc(hidden)]
pub fn color_key(uri: &str, material: u32, use_2022: bool) -> String {
	super::materials::older_colors(material, use_2022).map_or_else(|| material_key(uri), |numbers| older_key(uri, numbers))
}

/// [`material_key`] with [`in_older_colors`]'s two numbers.
#[doc(hidden)]
pub fn older_key(uri: &str, [share, more]: [f32; 2]) -> String {
	material_key(uri).replacen(MATERIAL_PREFIX, &format!("{MATERIAL_PREFIX}{OLDER_PREFIX}{share},{more}|"), 1)
}

/// The two numbers of an [`older_key`] less its [`MATERIAL_PREFIX`], and the map's URI; of any other key none, and the key.
#[doc(hidden)]
pub fn older_map(key: &str) -> (Option<[f32; 2]>, &str) {
	let read = || {
		let (numbers, uri) = key.strip_prefix(OLDER_PREFIX)?.split_once('|')?;
		let (share, more) = numbers.split_once(',')?;
		Some((Some([share.parse().ok()?, more.parse().ok()?]), uri))
	};
	read().unwrap_or((None, key))
}

/// A material's colour map, its first level alone, so that every surface shows the first number x its stored colour today + the second.
/// Today's is the texel x (1 - alpha + alpha x the part's colour), all as stored: the texel takes both numbers, and the alpha gives up
/// what the second adds, which no part's colour tints (by the texel's mean over red, green and blue, as there is one alpha for them).
#[doc(hidden)]
pub fn in_older_colors(image: &r_object_image::Image, [share, more]: [f32; 2]) -> r_object_image::Image {
	let roots = r_object_image::linear().map(f32::sqrt);
	// (as uploaded again, sRGB, which its levels are made from)
	let codes = roots.map(|root| {
		let light = (share * root + more).clamp(0.0, 1.0).powi(2);
		let code = if light <= 0.003_130_8 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 };
		(code * 255.0 + 0.5) as u8
	});
	let mut image = r_object_image::to_rgba8(image);
	image.levels.truncate(1);
	for texel in image.levels.iter_mut().flat_map(|level| level.chunks_exact_mut(4)) {
		let scaled = share * texel[..3].iter().map(|&code| roots[code as usize]).sum::<f32>() / 3.0;
		let kept = if scaled + more > 0.0 { (scaled / (scaled + more)).min(1.0) } else { 1.0 };
		texel[..3].iter_mut().for_each(|code| *code = codes[*code as usize]);
		texel[3] = (texel[3] as f32 * kept + 0.5) as u8;
	}
	image
}

/// Whether a colour map's texels, by its key, are the square root of light ([`Colour::Material`]) and not sRGB.
#[doc(hidden)]
pub fn keeps_root_light(key: &str) -> bool {
	key.strip_prefix(RAW_PREFIX).unwrap_or(key).starts_with(MATERIAL_PREFIX)
}

/// What [`image_key`] puts before a Decal's, Texture's or mesh's image's URI.
#[doc(hidden)]
pub const IMAGE_PREFIX: &str = "r-object-image:";

/// The texture key of the image a Decal, a Texture or a mesh's TextureID names (an asset; other content by its own URI): the image with its smaller levels
/// averaged on the stored values ([`Colour::Image`]).
#[doc(hidden)]
pub fn image_key(uri: &str) -> String {
	let asset = matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. }));
	if asset { format!("{IMAGE_PREFIX}{uri}") } else { uri.to_string() }
}

/// What [`rough_key`] puts before a normal map's URI, a `|`, a metalness map's or nothing, a `|` and a roughness map's.
const ROUGH_PREFIX: &str = "r-object-rough:";

/// What [`appearance_rough_key`] puts in [`ROUGH_PREFIX`]'s place.
const APPEARANCE_ROUGH_PREFIX: &str = "r-object-appearance-rough:";

/// The texture key of a material's roughness map beside its normal map (both assets; else the roughness map's own URI) and its metalness
/// map, if that is one: its smaller levels take in the relief the normal map's level of the same size has lost, and its blocks hold the
/// metalness too ([`super::Renderer::rough_levels`]). The other two maps keep their plain averages and their own keys.
#[doc(hidden)]
pub fn rough_key(normal: Option<&str>, metalness: Option<&str>, roughness: &str) -> String {
	rough_key_of(ROUGH_PREFIX, normal, metalness, roughness)
}

/// The texture key of a SurfaceAppearance's own roughness map beside its own normal map (both assets; else the roughness map's own URI): as
/// [`rough_key`], but its levels stay a map of their own, not in a material's blocks.
#[doc(hidden)]
pub fn appearance_rough_key(normal: Option<&str>, roughness: &str) -> String {
	rough_key_of(APPEARANCE_ROUGH_PREFIX, normal, None, roughness)
}

fn rough_key_of(prefix: &str, normal: Option<&str>, metalness: Option<&str>, roughness: &str) -> String {
	let asset = |uri: &str| matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. }));
	match normal {
		Some(normal) if asset(normal) && asset(roughness) && !normal.contains('|') => {
			let metalness = metalness.filter(|metalness| asset(metalness) && !metalness.contains('|')).unwrap_or_default();
			format!("{prefix}{normal}|{metalness}|{roughness}")
		}
		_ => roughness.to_string(),
	}
}

/// Whether a key is an [`appearance_rough_key`] that names two maps.
#[doc(hidden)]
pub fn is_appearance_rough(key: &str) -> bool {
	key.starts_with(APPEARANCE_ROUGH_PREFIX)
}

/// The normal map's and the roughness map's URIs of a [`rough_key`] or an [`appearance_rough_key`], a Pixelated one's ([`raw_key`]) too.
#[doc(hidden)]
pub fn rough_maps(key: &str) -> Option<(&str, &str)> {
	let key = key.strip_prefix(RAW_PREFIX).unwrap_or(key);
	let (normal, rest) = [ROUGH_PREFIX, APPEARANCE_ROUGH_PREFIX].into_iter().find_map(|prefix| key.strip_prefix(prefix))?.split_once('|')?;
	Some((normal, rest.split_once('|')?.1))
}

/// The key of a roughness map without its normal map's relief: what a surface's average roughness is taken from.
#[doc(hidden)]
pub fn plain_rough(key: &str) -> &str {
	rough_maps(key).map_or(key, |(_, roughness)| roughness)
}

/// The metalness map's URI of a [`rough_key`] that names one.
#[doc(hidden)]
pub fn rough_metalness(key: &str) -> Option<&str> {
	let (_, rest) = key.strip_prefix(ROUGH_PREFIX)?.split_once('|')?;
	Some(rest.split_once('|')?.0).filter(|metalness| !metalness.is_empty())
}

/// How long the mean of a GGX surface's normals is, each weighed by the light it takes from straight above (its cosine): 1 for a mirror, 2/3 at
/// roughness 1. ∫ D(n) cos² with α = `roughness`², in closed form.
fn mean_normal(roughness: f64) -> f64 {
	let alpha = (roughness * roughness).max(1e-9);
	let rest = 1.0 - alpha * alpha;
	// (the two terms grow without bound towards roughness 1, their difference to 2/3)
	if rest < 1e-4 {
		return 2.0 / 3.0;
	}
	1.0 / rest - alpha * alpha * ((1.0 + rest.sqrt()) / alpha).ln() / rest.powf(1.5)
}

/// The roughness of a texel under which the stored roughness squared, GGX's α, averages to `alpha` and the mean of the unit normals is
/// 1 - `lost` long: that whose own mean normal ([`mean_normal`]) is as long as the two together leave it. Materials, MaterialVariants and
/// SurfaceAppearances widen alike. No number in it is fitted: the light of six level squares under the sun, 2022 Leather's and Slate's normal
/// maps over roughness 0.18 to 0.64, is within 2 % of a client's whatever a texel has lost (texels::tests `lost_relief_widens_a_shine_as_recorded`),
/// and that of thirteen black blocks as near as with the straight line fitted to them (notes/materials.md "Sharpness and relief").
#[doc(hidden)]
pub fn relief_roughness(alpha: f32, lost: f32) -> f32 {
	const STEPS: usize = 1024;
	static LENGTHS: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| (0..=STEPS).map(|step| mean_normal(step as f64 / STEPS as f64) as f32).collect());
	let roughness = alpha.clamp(0.0, 1.0).sqrt();
	// (nothing lost, as everywhere in the first level)
	if lost <= 0.0 {
		return roughness;
	}
	let (at, lengths) = (roughness * STEPS as f32, &LENGTHS[..]);
	let step = (at as usize).min(STEPS - 1);
	let length = (lengths[step] + (lengths[step + 1] - lengths[step]) * (at - step as f32)) * (1.0 - lost);
	let next = lengths.partition_point(|&other| other > length).max(1);
	if next > STEPS {
		return 1.0;
	}
	((next as f32 - (length - lengths[next]) / (lengths[next - 1] - lengths[next])) / STEPS as f32).max(roughness)
}

/// The plain averages of a map's texels, `N` numbers each, whose first level comes a row at a time: every smaller level's texel the
/// mean of all the texels under it.
#[doc(hidden)]
pub struct Averages<const N: usize> {
	#[doc(hidden)]
	pub width: usize,
	#[doc(hidden)]
	pub height: usize,
	/// Of each level: how many of its rows came, and the smaller level's row they have begun
	#[doc(hidden)]
	pub begun: Vec<(usize, Vec<[f32; N]>)>,
}

/// What a smaller level's texel `at` takes of the three texels from twice `at` on, along a side of `side`: half of two, or where the side is
/// odd the share of each that lies under it (as `r_object_image::MipFilter::Box`).
fn shares(side: usize, at: usize) -> [f32; 3] {
	if side.is_multiple_of(2) {
		return [0.5, 0.5, 0.0];
	}
	[side / 2 - at, side / 2, at + 1].map(|share| share as f32 / side as f32)
}

impl<const N: usize> Averages<N> {
	#[doc(hidden)]
	pub fn new(width: u32, height: u32) -> Averages<N> {
		let halvings = width.max(height).max(1).ilog2() as usize;
		Averages { width: width as usize, height: height as usize, begun: vec![(0, Vec::new()); halvings] }
	}

	/// Takes the first level's next row; `made` gets every row that completes, with its level.
	#[doc(hidden)]
	pub fn push(&mut self, mut row: Vec<[f32; N]>, mut made: impl FnMut(usize, &[[f32; N]])) {
		made(0, &row);
		for (level, (came, begun)) in self.begun.iter_mut().enumerate() {
			let (across, down) = (self.width >> level, self.height >> level);
			if down > 1 {
				let (at, second, odd) = (*came / 2, *came % 2 == 1, down % 2 == 1);
				*came += 1;
				let mut add = |share: f32| {
					for (sum, texel) in begun.iter_mut().zip(&row) {
						*sum = std::array::from_fn(|n| sum[n] + texel[n] * share);
					}
				};
				if second {
					add(shares(down, at)[1]);
					if odd {
						return;
					}
					row = std::mem::take(begun);
				} else {
					// where the side is odd, a row between two of the smaller level's ends the one and begins the other
					let ends = odd && at > 0;
					if ends {
						add(shares(down, at - 1)[2]);
					}
					let share = shares(down, at)[0];
					let begins = row.iter().map(|texel| texel.map(|value| value * share)).collect();
					row = std::mem::replace(begun, begins);
					if !ends {
						return;
					}
				}
			}
			if across > 1 {
				row = (0..across / 2)
					.map(|x| row[2 * x..].iter().zip(shares(across, x)).fold([0.0; N], |sum, (texel, share)| std::array::from_fn(|n| sum[n] + texel[n] * share)))
					.collect();
			}
			made(level + 1, &row);
		}
	}
}

/// Reads an upload's first level a row of RGBA8 texels at a time into what `begin` makes of its size; `None` where the upload has levels or
/// blocks of its own.
#[doc(hidden)]
pub fn first_level<T>(uri: &str, fetched: &r_object_assets::Fetched, begin: impl FnOnce(u32, u32) -> T, mut push: impl FnMut(&mut T, &[u8])) -> Result<Option<T>> {
	let failed = |error| anyhow::anyhow!("{uri}: {error}");
	let (origin, bytes) = (r_object_image::Origin::of(fetched.downloaded()), &fetched.bytes);
	if let Some(mut rows) = origin.png_rows(bytes) {
		let mut made = begin(rows.width(), rows.height());
		while let Some(row) = rows.next_row().map_err(failed)? {
			push(&mut made, row);
		}
		return Ok(Some(made));
	}
	let image = origin.decode(bytes).map_err(failed)?;
	if image.format != r_object_image::PixelFormat::Rgba8 || image.levels.len() != 1 || image.depth > 1 || image.layers > 1 {
		return Ok(None);
	}
	let mut made = begin(image.width, image.height);
	for row in image.levels[0].chunks_exact(image.width as usize * 4) {
		push(&mut made, row);
	}
	Ok(Some(made))
}

/// What a normal map's smaller levels have lost of its relief: 1 less the length of the mean of the unit normals under each texel.
#[doc(hidden)]
pub struct LostRelief {
	/// The normal map's own size
	#[doc(hidden)]
	pub size: (u32, u32),
	/// Every level's texels from the second on
	levels: Vec<Vec<f32>>,
}

impl LostRelief {
	/// What is lost under each texel of another map's level of `size`: this map's level of that size; where it has none, the two levels next
	/// to it in size mixed as the card mixes them there, each read in the texel's middle. Empty for the first level, whose normals are whole.
	#[doc(hidden)]
	pub fn at(&self, size: (u32, u32)) -> std::borrow::Cow<'_, [f32]> {
		let sized = |level: usize| ((self.size.0 >> level).max(1), (self.size.1 >> level).max(1));
		if let Some(level) = (0..=self.levels.len()).find(|&level| sized(level) == size) {
			return level.checked_sub(1).map_or(&[][..], |level| self.levels[level].as_slice()).into();
		}
		let texels = |(width, height): (u32, u32)| width as f32 * height as f32;
		let depth = ((texels(self.size) / texels(size)).log2() * 0.5).clamp(0.0, self.levels.len() as f32);
		let read = |level: usize, x: u32, y: u32| {
			let Some(lost) = level.checked_sub(1).and_then(|level| self.levels.get(level)) else { return 0.0 };
			let (width, height) = sized(level);
			let middle = |at: u32, of: u32, side: u32| ((2 * at + 1) * side / (2 * of)) as usize;
			lost[middle(y, size.1, height) * width as usize + middle(x, size.0, width)]
		};
		let (above, share) = (depth as usize, depth.fract());
		let mixed = |x: u32, y: u32| read(above, x, y) * (1.0 - share) + read(above + 1, x, y) * share;
		(0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| mixed(x, y)).collect::<Vec<f32>>().into()
	}
}

/// A normal map's [`LostRelief`] (x in red, y in green), `None` as for [`first_level`].
#[doc(hidden)]
pub fn lost_relief(uri: &str, fetched: &r_object_assets::Fetched) -> Result<Option<LostRelief>> {
	let begin = |width, height| {
		let averages = Averages::<3>::new(width, height);
		let levels = vec![Vec::new(); averages.begun.len()];
		(averages, LostRelief { size: (width, height), levels })
	};
	let made = first_level(uri, fetched, begin, |(averages, lost), row| {
		let normals = row.chunks_exact(4).map(|texel| {
			let [x, y] = [texel[0], texel[1]].map(|value| value as f32 / 127.5 - 1.0);
			[x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
		});
		averages.push(normals.collect(), |level, row| {
			if level > 0 {
				lost.levels[level - 1].extend(row.iter().map(|[x, y, z]| (1.0 - (x * x + y * y + z * z).sqrt()).max(0.0)));
			}
		});
	})?;
	Ok(made.map(|(_, lost)| lost))
}

/// A metalness map's levels as they lie beside the roughness, each texel the root of the mean of the metalness under it
/// (r_object_image::rough_level).
#[doc(hidden)]
pub struct Metalness {
	size: (u32, u32),
	levels: Vec<Vec<u8>>,
}

impl Metalness {
	/// What lies under each texel of another map's level of `size`: this map's level of that size, or its largest that is no larger, whose
	/// texels then lie under several.
	#[doc(hidden)]
	pub fn at(&self, size: (u32, u32)) -> std::borrow::Cow<'_, [u8]> {
		let sized = |level: usize| ((self.size.0 >> level).max(1), (self.size.1 >> level).max(1));
		let last = self.levels.len() - 1;
		let level = (0..last).find(|&level| sized(level).0 <= size.0 && sized(level).1 <= size.1).unwrap_or(last);
		let (texels, (width, height)) = (&self.levels[level], sized(level));
		if (width, height) == size {
			return texels.as_slice().into();
		}
		let under = |x: u32, y: u32| texels[(y * height / size.1 * width + x * width / size.0) as usize];
		(0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| under(x, y)).collect::<Vec<u8>>().into()
	}
}

/// A metalness map's levels (its red), `None` as for [`first_level`].
#[doc(hidden)]
pub fn metalness_levels(uri: &str, fetched: &r_object_assets::Fetched) -> Result<Option<Metalness>> {
	let begin = |width, height| {
		let averages = Averages::<1>::new(width, height);
		let levels = vec![Vec::new(); averages.begun.len() + 1];
		(averages, Metalness { size: (width, height), levels })
	};
	let made = first_level(uri, fetched, begin, |(averages, metalness), row| {
		let texels = row.chunks_exact(4).map(|texel| [texel[0] as f32]).collect();
		averages.push(texels, |level, row| metalness.levels[level].extend(row.iter().map(|[value]| ((value * 255.0).sqrt() + 0.5) as u8)));
	})?;
	Ok(made.map(|(_, metalness)| metalness))
}

/// What [`raw_key`] puts before the key of a map that is read uncompressed.
#[doc(hidden)]
pub const RAW_PREFIX: &str = "r-object-raw:";

/// The key of a map of a Decal, Texture or SurfaceAppearance whose ResampleMode is Pixelated: Decal.ResampleMode, "Pixelated mode uses
/// uncompressed texture assets to avoid compression artifacts." Only an asset's levels are block-compressed, so other keys stay as they are.
#[doc(hidden)]
pub fn raw_key(key: &str) -> String {
	let asset = matches!(r_object_assets::ContentId::parse(super::downloads::key_source(key)), Ok(r_object_assets::ContentId::Asset { .. }));
	if asset { format!("{RAW_PREFIX}{key}") } else { key.to_string() }
}

/// The texture key of a SurfaceAppearance's EmissiveMask image (an asset; other content by its own URI): the image
/// read as a single-channel map, its red box-filtered on the stored values into the smaller levels (BC4 where the device
/// takes it).
#[doc(hidden)]
pub fn mask_key(uri: &str) -> String {
	let asset = matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. }));
	if asset { format!("{MASK_PREFIX}{uri}") } else { uri.to_string() }
}

/// What [`lava_key`] puts before a colour map's URI, a `|` and a roughness map's.
const LAVA_PREFIX: &str = "r-object-lava:";

/// How strongly a texel of CrackedLava glows, made of its colour and its roughness map ([`lava_mask`]): the first + the second times the
/// square root of the colour's light + the third times the roughness, none below 0. Roblox glows by a mask of its own, which no published
/// asset id names; its other maps say most of it, as the older terrain's do (scene::terrain::old_materials GLOW). Fitted to the glow of a
/// plate of it under two strengths of ambient light alone, two takes (studio-automation 3d-light/lane-material-levels): it explains 90 % of the
/// glow's pattern 129 studs away, 85 to 93 % on the quarter of a tile a fit left out, and the glow's mean as drawn at 65, 129 and 258 studs within 6 %.
#[doc(hidden)]
pub const LAVA_GLOW: [f32; 3] = [-0.650, 0.662, 0.565];

/// The texture key of CrackedLava's glow, an image made of its colour and its roughness map ([`lava_mask`]).
#[doc(hidden)]
pub fn lava_key(color: &str, roughness: &str) -> String {
	format!("{LAVA_PREFIX}{color}|{roughness}")
}

/// The colour map's and the roughness map's URIs of a [`lava_key`].
#[doc(hidden)]
pub fn lava_maps(key: &str) -> Option<(&str, &str)> {
	key.strip_prefix(LAVA_PREFIX)?.split_once('|')
}

/// The mask [`LAVA_GLOW`] makes of CrackedLava's maps, its first level; none where the two differ in size.
#[doc(hidden)]
pub fn lava_mask(color: &r_object_image::Image, roughness: &r_object_image::Image) -> Option<r_object_image::Image> {
	if (color.width, color.height) != (roughness.width, roughness.height) {
		return None;
	}
	let light = r_object_image::linear();
	let (mut mask, roughness) = (r_object_image::to_rgba8(color), r_object_image::to_rgba8(roughness));
	mask.levels.truncate(1);
	let [least, by_root, by_roughness] = LAVA_GLOW;
	for (texel, rough) in mask.levels.first_mut()?.chunks_exact_mut(4).zip(roughness.levels.first()?.chunks_exact(4)) {
		let root = (texel[..3].iter().map(|&code| light[code as usize]).sum::<f32>() / 3.0).sqrt();
		let glow = (least + by_root * root + by_roughness * rough[0] as f32 / 255.0).clamp(0.0, 1.0);
		texel.copy_from_slice(&[(glow * 255.0 + 0.5) as u8; 4]);
	}
	Some(mask)
}

/// `image`'s level 0 as an EmissiveMask's layer ([`mask_key`]): RGBA8, every smaller level box-filtered on the
/// stored values, BC4 of its red where the device takes block compression.
#[doc(hidden)]
pub fn mask_layer(mut image: r_object_image::Image, bc: bool) -> r_object_image::Image {
	image.levels.truncate(1);
	let mut layer = if image.format == r_object_image::PixelFormat::Rgba8 { image } else { r_object_image::to_rgba8(&image) };
	r_object_image::generate_mips(&mut layer);
	if bc { r_object_image::encode_bc4(&layer).unwrap_or(layer) } else { layer }
}

/// How an upload takes its levels ([`super::Renderer::plan`]).
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub enum Plan {
	/// An image file's colour, as a Roblox client builds it (made whole)
	Client,
	/// r_object_image::generate_mips_encoded's chain: its filter, space and format
	Chain(r_object_image::MipFilter, r_object_image::MipSpace, r_object_image::PixelFormat),
	/// A material's colour map as a client keeps it (`r_object_image::MaterialChain`), in blocks where the device takes them
	Material(bool),
	/// [`normal_chain`] in this format
	Normal(r_object_image::PixelFormat),
}

/// A chain made from its first level's rows as they are decoded.
#[doc(hidden)]
pub enum Rows {
	Chain(r_object_image::ChainEncoder),
	Material(r_object_image::MaterialChain),
	Normal(NormalChain),
}

impl Plan {
	/// The chain of a `width` x `height` first level coming a row at a time, where one takes rows.
	#[doc(hidden)]
	pub fn rows(self, width: u32, height: u32) -> Option<Rows> {
		match self {
			Plan::Client => None,
			Plan::Chain(filter, space, format) => r_object_image::ChainEncoder::new(width, height, filter, space, format, true).map(Rows::Chain),
			Plan::Material(bc) => Some(Rows::Material(r_object_image::MaterialChain::new(width, height, bc))),
			Plan::Normal(format) => NormalChain::new(width, height, format, true).map(Rows::Normal),
		}
	}
}

impl Rows {
	#[doc(hidden)]
	pub fn push(&mut self, row: &[u8]) {
		match self {
			Rows::Chain(chain) => chain.push(row),
			Rows::Material(chain) => chain.push(row),
			Rows::Normal(chain) => chain.push(row),
		}
	}

	#[doc(hidden)]
	pub fn finish(self, has_alpha: bool) -> r_object_image::Image {
		match self {
			Rows::Chain(chain) => chain.finish(has_alpha),
			Rows::Material(chain) => chain.finish(has_alpha),
			Rows::Normal(chain) => chain.finish(has_alpha),
		}
	}
}

