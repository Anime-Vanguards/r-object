//! KTX2: BC1-BC5/BC7, ETC2 / EAC (decoded to RGBA8) and 8-bit uncompressed vkFormats; supercompression
//! none, zstd and zlib; the level index decides where each level is; the DFD gives sRGB / premultiplied information.

use std::cell::RefCell;

use crate::etc::{self, Etc};
use crate::pixel::{self, Uncompressed};
use crate::{Container, Declared, Image, ImageError, PixelFormat, layout};

pub(crate) const IDENTIFIER: [u8; 12] = [0xab, b'K', b'T', b'X', b' ', b'2', b'0', 0xbb, b'\r', b'\n', 0x1a, b'\n'];

/// Bytes a byte of zstd gives at most: a block is 128 KiB or less, and takes 4 bytes or more.
const ZSTD_BYTES_A_BYTE: u64 = (128 << 10) / 4;

/// Bytes a byte of zlib gives at most: 258 for 2 bits.
const ZLIB_BYTES_A_BYTE: u64 = 1032;

fn corrupt(detail: impl Into<String>) -> ImageError {
	ImageError::Corrupt { container: Container::Ktx2, detail: detail.into() }
}

fn unsupported(detail: impl Into<String>) -> ImageError {
	ImageError::Unsupported { container: Container::Ktx2, detail: detail.into() }
}

#[derive(Clone, Copy)]
enum Source {
	Block(PixelFormat),
	Raw(Uncompressed),
	/// ETC2 / EAC blocks, decoded to RGBA8 here
	Etc(Etc),
}

struct VkFormat {
	source: Source,
	srgb: bool,
	/// The format has no alpha channel (BC1 RGB, RGB8): alpha reads as opaque
	opaque: bool,
}

fn vk_format(vk: u32) -> Result<VkFormat, ImageError> {
	let b = |format, srgb, opaque| VkFormat { source: Source::Block(format), srgb, opaque };
	let r = |format: Uncompressed, srgb| VkFormat { source: Source::Raw(format), srgb, opaque: !format.has_alpha() };
	let e = |kind: Etc, srgb| VkFormat { source: Source::Etc(kind), srgb, opaque: kind.opaque() };
	Ok(match vk {
		131 => b(PixelFormat::Bc1, false, true),
		132 => b(PixelFormat::Bc1, true, true),
		133 => b(PixelFormat::Bc1, false, false),
		134 => b(PixelFormat::Bc1, true, false),
		135 => b(PixelFormat::Bc2, false, false),
		136 => b(PixelFormat::Bc2, true, false),
		137 => b(PixelFormat::Bc3, false, false),
		138 => b(PixelFormat::Bc3, true, false),
		139 => b(PixelFormat::Bc4, false, true),
		141 => b(PixelFormat::Bc5, false, true),
		145 => b(PixelFormat::Bc7, false, false),
		146 => b(PixelFormat::Bc7, true, false),
		147 => e(Etc::Rgb, false),
		148 => e(Etc::Rgb, true),
		149 => e(Etc::RgbPunchThrough, false),
		150 => e(Etc::RgbPunchThrough, true),
		151 => e(Etc::Rgba, false),
		152 => e(Etc::Rgba, true),
		153 => e(Etc::R11, false),
		155 => e(Etc::Rg11, false),
		37 => r(Uncompressed::Rgba8, false),
		43 => r(Uncompressed::Rgba8, true),
		44 => r(Uncompressed::Bgra8, false),
		50 => r(Uncompressed::Bgra8, true),
		23 => r(Uncompressed::Rgb8, false),
		29 => r(Uncompressed::Rgb8, true),
		30 => r(Uncompressed::Bgr8, false),
		36 => r(Uncompressed::Bgr8, true),
		9 => r(Uncompressed::R8, false),
		15 => r(Uncompressed::R8, true),
		16 => r(Uncompressed::Rg8, false),
		22 => r(Uncompressed::Rg8, true),
		140 | 142 => return Err(unsupported(format!("signed BC4/BC5 (vkFormat {vk})"))),
		143 | 144 => return Err(unsupported(format!("BC6H (vkFormat {vk})"))),
		154 | 156 => return Err(unsupported(format!("signed EAC (vkFormat {vk})"))),
		157..=184 => return Err(unsupported(format!("ASTC (vkFormat {vk})"))),
		0 => return Err(unsupported("vkFormat 0 (Basis Universal / undefined)")),
		other => return Err(unsupported(format!("vkFormat {other}"))),
	})
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
	let mut b = [0u8; 4];
	b.copy_from_slice(&bytes[offset..offset + 4]);
	u32::from_le_bytes(b)
}

fn u64_at(bytes: &[u8], offset: usize) -> u64 {
	let mut b = [0u8; 8];
	b.copy_from_slice(&bytes[offset..offset + 8]);
	u64::from_le_bytes(b)
}

/// `bytes[offset..offset + len]` with overflow and bounds checks.
fn range(bytes: &[u8], offset: u64, len: u64, what: &str) -> Result<std::ops::Range<usize>, ImageError> {
	let end = offset.checked_add(len).filter(|&end| end <= bytes.len() as u64).ok_or_else(|| corrupt(format!("{what} outside the file")))?;
	Ok(offset as usize..end as usize)
}

/// Basic data format descriptor fields we use.
#[derive(Default)]
struct Dfd {
	/// KHR_DF_TRANSFER: 1 linear, 2 sRGB
	transfer: Option<u8>,
	premultiplied: bool,
}

fn parse_dfd(bytes: &[u8]) -> Dfd {
	// u32 total size, then the basic descriptor block: u32 vendor/type, u32 version/size,
	// u8 model, u8 primaries, u8 transfer, u8 flags, ...
	if bytes.len() < 4 + 12 {
		return Dfd::default();
	}
	let vendor_type = u32_at(bytes, 4);
	let (vendor, kind) = (vendor_type & 0x1ffff, vendor_type >> 17);
	if vendor != 0 || kind != 0 {
		return Dfd::default();
	}
	Dfd { transfer: Some(bytes[14]), premultiplied: bytes[15] & 1 != 0 }
}

/// Key/value pairs; values are stored as text (trailing NULs removed, invalid UTF-8 replaced).
fn parse_kvd(bytes: &[u8]) -> Vec<(String, String)> {
	let mut out = Vec::new();
	let mut offset = 0usize;
	while offset + 4 <= bytes.len() {
		let len = u32_at(bytes, offset) as usize;
		let start = offset + 4;
		let Some(end) = start.checked_add(len).filter(|&e| e <= bytes.len()) else {
			break;
		};
		let entry = &bytes[start..end];
		if let Some(nul) = entry.iter().position(|&b| b == 0) {
			let key = String::from_utf8_lossy(&entry[..nul]).into_owned();
			let mut value = &entry[nul + 1..];
			while let [rest @ .., 0] = value {
				value = rest;
			}
			out.push((key, String::from_utf8_lossy(value).into_owned()));
		}
		// Entries are padded to 4 bytes
		offset = end.div_ceil(4) * 4;
	}
	out
}

thread_local! {
	static ZSTD: RefCell<Option<zstd::bulk::Decompressor<'static>>> = const { RefCell::new(None) };
}

fn zstd_level(src: &[u8], expected: usize) -> Result<Vec<u8>, ImageError> {
	let mut out = Vec::with_capacity(expected);
	ZSTD.with(|cell| {
		let mut slot = cell.borrow_mut();
		let dctx = match slot.as_mut() {
			Some(dctx) => dctx,
			None => slot.insert(zstd::bulk::Decompressor::new().map_err(|e| corrupt(format!("zstd: {e}")))?),
		};
		dctx.decompress_to_buffer(src, &mut out).map_err(|e| corrupt(format!("zstd: {e}")))
	})?;
	Ok(out)
}

fn zlib_level(src: &[u8], expected: usize) -> Result<Vec<u8>, ImageError> {
	use std::io::Read;
	let mut out = Vec::with_capacity(expected);
	flate2::read::ZlibDecoder::new(src)
		.take(expected as u64)
		.read_to_end(&mut out)
		.map_err(|e| corrupt(format!("zlib: {e}")))?;
	Ok(out)
}

/// A level as the index gives it: where its bytes are, how many it holds uncompressed, and its size.
struct Level {
	src: std::ops::Range<usize>,
	expected: usize,
	size: (u32, u32, u32),
}

/// The format and size a file has.
struct Shape {
	format: VkFormat,
	width: u32,
	height: u32,
	depth: u32,
	/// A cube map's faces among them
	layers: u32,
	cube: bool,
}

/// The header's part of [`decode`], refusing what it refuses.
fn shape(bytes: &[u8], limit: layout::Limit) -> Result<Shape, ImageError> {
	if bytes.len() < 80 || bytes[0..12] != IDENTIFIER {
		return Err(corrupt("truncated header"));
	}
	let [vk, width, height, pixel_depth, layer_count, face_count] = [12, 20, 24, 28, 32, 36].map(|offset| u32_at(bytes, offset));
	let format = vk_format(vk)?;
	if !matches!(face_count, 1 | 6) {
		return Err(corrupt(format!("{face_count} faces")));
	}
	let (height, depth) = (height.max(1), pixel_depth.max(1));
	let layers = layer_count.max(1).checked_mul(face_count).ok_or_else(|| corrupt("layer count"))?;
	limit.check(Container::Ktx2, width, height, depth, layers)?;
	Ok(Shape { format, width, height, depth, layers, cube: face_count == 6 })
}

/// What [`decode`] gives, by the header ([`crate::declared`]).
pub(crate) fn declared(bytes: &[u8], limit: layout::Limit) -> Option<Declared> {
	let Shape { format, width, height, depth, layers, .. } = shape(bytes, limit).ok()?;
	let format = if let Source::Block(format) = format.source { format } else { PixelFormat::Rgba8 };
	Some(Declared { width, height, depth, layers, bytes: layout::chain_bytes(format, width, height, depth, layers) })
}

pub(crate) fn decode(bytes: &[u8], limit: layout::Limit) -> Result<Image, ImageError> {
	let Shape { format, width, height, depth, layers, cube } = shape(bytes, limit)?;
	let level_count = u32_at(bytes, 40);
	let scheme = u32_at(bytes, 44);
	let dfd_offset = u32_at(bytes, 48) as u64;
	let dfd_len = u32_at(bytes, 52) as u64;
	let kvd_offset = u32_at(bytes, 56) as u64;
	let kvd_len = u32_at(bytes, 60) as u64;

	// levelCount 0 means "level 0 only, generate the rest"
	let levels_in_file = level_count.max(1);
	if levels_in_file > layout::full_chain_len(width, height, depth) {
		return Err(corrupt(format!("{level_count} levels for {width}x{height}x{depth}")));
	}
	let index_end = 80 + levels_in_file as usize * 24;
	if bytes.len() < index_end {
		return Err(corrupt("truncated level index"));
	}

	let dfd = if dfd_len > 0 { parse_dfd(&bytes[range(bytes, dfd_offset, dfd_len, "DFD")?]) } else { Dfd::default() };
	let metadata = if kvd_len > 0 { parse_kvd(&bytes[range(bytes, kvd_offset, kvd_len, "key/value data")?]) } else { Vec::new() };

	// Every level against what its bytes can hold, before memory is taken for one
	let mut index = Vec::with_capacity(levels_in_file as usize);
	for level in 0..levels_in_file {
		let entry = 80 + level as usize * 24;
		let offset = u64_at(bytes, entry);
		let length = u64_at(bytes, entry + 8);
		let uncompressed = u64_at(bytes, entry + 16);
		let src = range(bytes, offset, length, "level data")?;

		let (w, h, d) = layout::level_dims(width, height, depth, level);
		let slice_bytes = match format.source {
			Source::Block(f) => layout::block_surface_bytes(f, w, h),
			Source::Raw(raw) => (w as usize).checked_mul(h as usize).and_then(|n| n.checked_mul(raw.bytes_per_pixel())),
			Source::Etc(kind) => (w.div_ceil(4) as usize).checked_mul(h.div_ceil(4) as usize).and_then(|n| n.checked_mul(kind.block_bytes())),
		};
		let expected = slice_bytes
			.and_then(|s| s.checked_mul(d as usize))
			.and_then(|s| s.checked_mul(layers as usize))
			.ok_or_else(|| corrupt("level too large"))?;
		let bytes_a_byte = match scheme {
			0 if src.len() < expected => return Err(corrupt(format!("level {level}: {} bytes, {expected} expected", src.len()))),
			0 => 1,
			1 => return Err(unsupported("BasisLZ supercompression")),
			2 => ZSTD_BYTES_A_BYTE,
			3 => ZLIB_BYTES_A_BYTE,
			other => return Err(unsupported(format!("supercompression scheme {other}"))),
		};
		if scheme != 0 && uncompressed < expected as u64 {
			return Err(corrupt(format!("level {level}: {uncompressed} uncompressed bytes, {expected} expected")));
		}
		if expected as u64 > (src.len() as u64).saturating_mul(bytes_a_byte) {
			return Err(corrupt(format!("level {level}: {} bytes can't hold {expected}", src.len())));
		}
		index.push(Level { src, expected, size: (w, h, d) });
	}

	let mut levels = Vec::with_capacity(index.len());
	for (level, Level { src, expected, size: (w, h, d) }) in index.into_iter().enumerate() {
		let src = &bytes[src];
		let data = match scheme {
			0 => std::borrow::Cow::Borrowed(&src[..expected]),
			_ => {
				let out = if scheme == 2 { zstd_level(src, expected)? } else { zlib_level(src, expected)? };
				if out.len() < expected {
					return Err(corrupt(format!("level {level}: decompressed {} bytes, {expected} expected", out.len())));
				}
				let mut out = out;
				out.truncate(expected);
				std::borrow::Cow::Owned(out)
			}
		};

		let level_data = match format.source {
			Source::Block(_) => data.into_owned(),
			Source::Raw(raw) => {
				let mut out = Vec::with_capacity(expected / raw.bytes_per_pixel() * 4);
				pixel::convert_into(raw, &data, &mut out);
				out
			}
			Source::Etc(kind) => {
				let slice = expected / (d as usize * layers as usize).max(1);
				data.chunks(slice.max(1)).flat_map(|blocks| etc::to_rgba8(kind, blocks, w, h)).collect()
			}
		};
		levels.push(level_data);
	}

	// sRGB: the vkFormat, then the data format descriptor's transfer function
	let srgb = match (format.srgb, dfd.transfer) {
		(true, _) | (_, Some(2)) => Some(true),
		(_, Some(1)) => Some(false),
		_ => None,
	};

	let pixel_format = match format.source {
		Source::Block(f) => f,
		Source::Raw(_) | Source::Etc(_) => PixelFormat::Rgba8,
	};
	let has_alpha = !format.opaque
		&& match format.source {
			Source::Block(f) => crate::bc::levels_transparent(f, &levels, (width, height, depth), true),
			Source::Raw(_) | Source::Etc(_) => levels.iter().any(|l| pixel::any_transparent_rgba8(l)),
		};

	Ok(Image {
		width,
		height,
		format: pixel_format,
		container: Container::Ktx2,
		levels,
		has_alpha,
		srgb,
		depth,
		layers,
		cube,
		premultiplied_alpha: dfd.premultiplied,
		dxt5nm: false,
		metadata,
	})
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	/// Builds a KTX2 file. `levels` are uncompressed level payloads (level 0 first); `scheme` 0 or
	/// 2; `smallest_first` stores level data in reverse order (as the KTX2 spec recommends).
	pub(crate) fn build(vk: u32, width: u32, height: u32, levels: &[Vec<u8>], scheme: u32, smallest_first: bool, kv: &[(&str, &str)]) -> Vec<u8> {
		let mut kvd = Vec::new();
		for (k, v) in kv {
			let entry_len = k.len() + 1 + v.len() + 1;
			kvd.extend_from_slice(&(entry_len as u32).to_le_bytes());
			kvd.extend_from_slice(k.as_bytes());
			kvd.push(0);
			kvd.extend_from_slice(v.as_bytes());
			kvd.push(0);
			while kvd.len() % 4 != 0 {
				kvd.push(0);
			}
		}
		// Minimal basic DFD: total size, vendor/type 0, version 2 / size 24, model, primaries, transfer=1, flags
		let mut dfd = Vec::new();
		dfd.extend_from_slice(&28u32.to_le_bytes());
		dfd.extend_from_slice(&0u32.to_le_bytes());
		dfd.extend_from_slice(&((24u32 << 16) | 2).to_le_bytes());
		dfd.extend_from_slice(&[128, 1, 1, 0]);
		dfd.extend_from_slice(&[3, 3, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0]);

		let index_end = 80 + levels.len() * 24;
		let dfd_offset = index_end;
		let kvd_offset = dfd_offset + dfd.len();
		let mut data_offset = kvd_offset + kvd.len();

		let payloads: Vec<Vec<u8>> = levels
			.iter()
			.map(|l| if scheme == 2 { zstd::bulk::compress(l, 3).unwrap() } else { l.clone() })
			.collect();
		let mut offsets = vec![0usize; levels.len()];
		let order: Vec<usize> = if smallest_first { (0..levels.len()).rev().collect() } else { (0..levels.len()).collect() };
		for &i in &order {
			offsets[i] = data_offset;
			data_offset += payloads[i].len();
		}

		let mut file = Vec::new();
		file.extend_from_slice(&IDENTIFIER);
		for v in [vk, 1, width, height, 0, 0, 1, levels.len() as u32, scheme] {
			file.extend_from_slice(&v.to_le_bytes());
		}
		for v in [dfd_offset as u32, dfd.len() as u32, kvd_offset as u32, kvd.len() as u32] {
			file.extend_from_slice(&v.to_le_bytes());
		}
		file.extend_from_slice(&0u64.to_le_bytes());
		file.extend_from_slice(&0u64.to_le_bytes());
		for (i, level) in levels.iter().enumerate() {
			file.extend_from_slice(&(offsets[i] as u64).to_le_bytes());
			file.extend_from_slice(&(payloads[i].len() as u64).to_le_bytes());
			file.extend_from_slice(&(level.len() as u64).to_le_bytes());
		}
		file.extend_from_slice(&dfd);
		file.extend_from_slice(&kvd);
		for &i in &order {
			file.extend_from_slice(&payloads[i]);
		}
		file
	}

	fn bc1_levels(width: u32, height: u32, count: u32) -> Vec<Vec<u8>> {
		(0..count)
			.map(|level| {
				let (w, h, _) = layout::level_dims(width, height, 1, level);
				let size = layout::block_surface_bytes(PixelFormat::Bc1, w, h).unwrap();
				(0..size).map(|i| (i as u32 * 31 + level * 7) as u8).collect()
			})
			.collect()
	}

	#[test]
	fn a_files_decoded_size_is_read_from_its_header() {
		let levels = bc1_levels(16, 8, 5);
		for scheme in [0, 2] {
			let mut file = build(131, 16, 8, &levels, scheme, true, &[]);
			let said = crate::declared(&file).unwrap();
			// (16 x 8, 8 x 4, 4 x 2, 2 x 1 and 1 x 1 texels of four bytes, the last two no less than a block of eight)
			assert_eq!((said.width, said.height, said.depth, said.layers, said.bytes), (16, 8, 1, 1, (128 + 32 + 8) * 4 + 8 + 8));
			// a header alone that claims 16384 x 16384, the most a file may
			file.truncate(80);
			file[20..28].copy_from_slice(&[0, 64, 0, 0, 0, 64, 0, 0]);
			assert!(crate::declared(&file).unwrap().bytes > 5 << 28);
			// past that nothing decodes it
			file[20..28].copy_from_slice(&[0, 128, 0, 0, 0, 128, 0, 0]);
			assert_eq!(crate::declared(&file), None);
			assert!(crate::decode(&file).is_err());
		}
		assert_eq!(crate::declared(b"no image"), None);
	}

	/// Every shape counts at least what decoding and widening it takes, and no more than its missing levels past that.
	#[test]
	fn a_declared_size_is_never_less_than_what_drawing_takes() {
		for (width, height) in [(1, 1), (3, 5), (16, 8), (17, 9), (256, 1), (1, 300), (64, 64)] {
			for count in 1..=layout::full_chain_len(width, height, 1) {
				let file = build(131, width, height, &bc1_levels(width, height, count), 0, true, &[]);
				let image = crate::decode(&file).unwrap();
				let held = |image: &Image| image.levels.iter().map(|level| level.len() as u64).sum::<u64>();
				let (blocks, wide) = (held(&image), held(&crate::to_rgba8(&image)));
				let said = crate::declared(&file).unwrap().bytes;
				assert!(said >= blocks.max(wide), "{width} x {height}, {count} levels: {said} for {blocks} and {wide}");
				assert!(said <= u64::from(width * height) * 4 * 2 + 9 * 8, "{width} x {height}: {said}");
			}
		}
	}

	/// 40 MB of blocks in two levels, 320 MB as RGBA8: what a device draws whose blocks must be whole.
	#[test]
	fn blocks_that_widen_and_layers_are_counted() {
		let mut file = build(131, 16, 8, &bc1_levels(16, 8, 2), 0, true, &[]);
		let set = |file: &mut Vec<u8>, at: usize, value: u32| file[at..at + 4].copy_from_slice(&value.to_le_bytes());
		set(&mut file, 20, 8191);
		set(&mut file, 24, 8192);
		assert!(crate::declared(&file).unwrap().bytes > (8191 * 8192 + 4095 * 4096) * 4);
		// a thin array: 8192 x 1 texels, each of 2048 layers with a chain as large as its first level again
		set(&mut file, 24, 1);
		set(&mut file, 32, 2048);
		let thin = crate::declared(&file).unwrap();
		assert_eq!((thin.width, thin.height, thin.layers), (8192 - 1, 1, 2048));
		assert!(thin.bytes > 2048 * 8191 * 4 * 2 - (1 << 20), "{}", thin.bytes);
		// a cube map's faces are layers; so many layers that a header's product is past counting are refused, as decoding does
		set(&mut file, 32, 0);
		set(&mut file, 36, 6);
		assert_eq!(crate::declared(&file).unwrap().layers, 6);
		set(&mut file, 32, u32::MAX);
		assert_eq!(crate::declared(&file), None);
		assert!(crate::decode(&file).is_err());
	}

	#[test]
	fn zstd_levels_in_either_order() {
		let levels = bc1_levels(16, 8, 5);
		for smallest_first in [false, true] {
			let file = build(131, 16, 8, &levels, 2, smallest_first, &[("avgAlpha", "255")]);
			let image = crate::decode(&file).unwrap();
			assert_eq!((image.width, image.height, image.format, image.container), (16, 8, PixelFormat::Bc1, Container::Ktx2));
			assert_eq!(image.levels, levels, "smallest_first={smallest_first}");
			// BC1 RGB: never alpha, even with punch-through blocks in the data
			assert!(!image.has_alpha);
			assert_eq!(image.srgb, Some(false), "linear by its DFD");
			assert_eq!(image.meta("avgAlpha"), Some("255"));
		}
	}

	#[test]
	fn a_zstd_level_of_another_length_than_declared_is_refused() {
		let levels = bc1_levels(16, 8, 5);
		let declared = levels[0].len();
		for bytes in [declared / 2, declared + 8] {
			let mut changed = levels.clone();
			changed[0].resize(bytes, 7);
			let mut file = build(131, 16, 8, &changed, 2, false, &[]);
			// (level 0's uncompressed length, in the index after the header)
			file[80 + 16..80 + 24].copy_from_slice(&(declared as u64).to_le_bytes());
			assert!(matches!(crate::decode(&file), Err(ImageError::Corrupt { .. })), "{bytes} bytes for {declared}");
		}
	}

	#[test]
	fn etc2_decodes_to_rgba8() {
		// ETC2 RGB (147) and ETC2 RGBA (151); zstd, two levels. A block of grey 8 / 8 (136) with modifier +2 everywhere
		let grey = [0x88u8, 0x88, 0x88, 0, 0, 0, 0, 0];
		let levels = vec![grey.repeat(4), grey.to_vec()];
		let image = crate::decode(&build(147, 8, 8, &levels, 2, false, &[])).unwrap();
		assert_eq!((image.format, image.levels.len(), image.has_alpha, image.srgb), (PixelFormat::Rgba8, 2, false, Some(false)));
		assert!(image.levels[0].chunks(4).all(|texel| texel == [138, 138, 138, 255]));
		assert_eq!(image.levels[1].len(), 4 * 4 * 4);
		// an EAC alpha block of 128 (multiplier 0) before the colour block
		let mut block = vec![128u8, 0, 0, 0, 0, 0, 0, 0];
		block.extend_from_slice(&grey);
		let image = crate::decode(&build(151, 4, 4, &[block], 0, false, &[])).unwrap();
		assert!(image.has_alpha);
		assert_eq!(&image.levels[0][..4], &[138, 138, 138, 128]);
		// ASTC is named, not decoded
		let astc = crate::decode(&build(157, 4, 4, &[vec![0; 16]], 0, false, &[]));
		assert!(matches!(astc, Err(ImageError::Unsupported { .. })), "{astc:?}");
	}

	#[test]
	fn srgb_sources() {
		let levels = bc1_levels(4, 4, 1);
		let srgb_format = crate::decode(&build(132, 4, 4, &levels, 0, false, &[])).unwrap();
		assert_eq!(srgb_format.srgb, Some(true));
		// the DFD's transfer function (linear in `build`)
		let dfd_only = crate::decode(&build(131, 4, 4, &levels, 0, false, &[])).unwrap();
		assert_eq!(dfd_only.srgb, Some(false));
	}

	#[test]
	fn bc3_alpha_scan_and_rgba8() {
		// BC3 block with alpha endpoints 255/0 and index 1 everywhere: alpha 0
		let mut block = vec![255u8, 0, 0x49, 0x92, 0x24, 0x49, 0x92, 0x24];
		block.extend_from_slice(&[0; 8]);
		let image = crate::decode(&build(137, 4, 4, &[block], 0, false, &[])).unwrap();
		assert!(image.has_alpha);

		let rgba: Vec<u8> = (0..2 * 2 * 4).map(|i| if i % 4 == 3 { 255 } else { i as u8 }).collect();
		let image = crate::decode(&build(37, 2, 2, std::slice::from_ref(&rgba), 2, false, &[])).unwrap();
		assert_eq!(image.format, PixelFormat::Rgba8);
		assert_eq!(image.levels[0], rgba);
		assert!(!image.has_alpha);

		let rgb = vec![1u8, 2, 3, 4, 5, 6];
		let image = crate::decode(&build(23, 2, 1, &[rgb], 0, false, &[])).unwrap();
		assert_eq!(image.levels[0], [1, 2, 3, 255, 4, 5, 6, 255]);
	}

	/// A size past the limit is refused by its header, and one that a level's bytes can't hold before memory is taken for
	/// any level. A whole level of one colour, zstd's smallest, is still read.
	#[test]
	fn a_claimed_size_is_checked_before_the_levels() {
		let claiming = |scheme: u32, width: u32, height: u32| {
			let mut file = build(131, 4, 4, &bc1_levels(4, 4, 1), scheme, false, &[]);
			file[20..24].copy_from_slice(&width.to_le_bytes());
			file[24..28].copy_from_slice(&height.to_le_bytes());
			file[80 + 16..80 + 24].copy_from_slice(&(u64::from(width.div_ceil(4)) * u64::from(height.div_ceil(4)) * 8).to_le_bytes());
			file
		};
		let error = |bytes: &[u8]| crate::decode(bytes).unwrap_err().to_string();
		assert_eq!(error(&claiming(2, 16_388, 4)), "unsupported Ktx2 image: too large: 16388x4, at most 16384 a side");
		assert_eq!(error(&claiming(0, 16_384, 16_384)), "corrupt Ktx2 image: level 0: 8 bytes, 134217728 expected");
		for scheme in [2, 3] {
			let error = error(&claiming(scheme, 16_384, 16_384));
			assert!(error.starts_with("corrupt Ktx2 image: level 0: ") && error.ends_with(" bytes can't hold 134217728"), "{error}");
		}
		let error = crate::Origin::Download.decode(&claiming(2, 8196, 4)).unwrap_err().to_string();
		assert_eq!(error, "unsupported Ktx2 image: too large: 8196x4, at most 8192 a side");
		// a decoder takes that size of a file, so what it takes is said whoever asks
		assert_eq!(crate::declared(&claiming(2, 8196, 4)).unwrap().bytes, layout::chain_bytes(PixelFormat::Bc1, 8196, 4, 1, 1));

		let plain = build(131, 4096, 4096, &[vec![0; 1024 * 1024 * 8]], 2, false, &[]);
		assert!(plain.len() < 4096, "{} bytes", plain.len());
		assert_eq!(crate::Origin::Download.decode(&plain).unwrap().levels[0].len(), 1024 * 1024 * 8);
	}

	#[test]
	fn corrupt_files_error() {
		let levels = bc1_levels(16, 16, 3);
		let file = build(131, 16, 16, &levels, 2, true, &[]);
		for cut in [0, 12, 79, 100, file.len() / 2, file.len() - 1] {
			assert!(crate::decode(&file[..cut]).is_err(), "cut at {cut}");
		}
		// Garbage zstd payload
		let mut bad = file.clone();
		let last = bad.len() - 3;
		bad[last] ^= 0xff;
		bad[last - 5] ^= 0xff;
		let _ = crate::decode(&bad);

		// Absurd sizes are rejected before allocating
		let mut huge = build(131, 4, 4, &bc1_levels(4, 4, 1), 0, false, &[]);
		huge[20..24].copy_from_slice(&60000u32.to_le_bytes());
		huge[24..28].copy_from_slice(&60000u32.to_le_bytes());
		assert!(crate::decode(&huge).is_err());
	}
}
