//! PNG, JPEG, WebP, GIF, BMP and TGA through the `image` crate, decoded to RGBA8.

use std::io::Cursor;

use image::ImageDecoder;

use crate::{Container, Declared, Image, ImageError, PixelFormat, layout, pixel};

fn image_format(container: Container) -> Option<image::ImageFormat> {
	Some(match container {
		Container::Png => image::ImageFormat::Png,
		Container::Jpeg => image::ImageFormat::Jpeg,
		Container::Webp => image::ImageFormat::WebP,
		Container::Gif => image::ImageFormat::Gif,
		Container::Bmp => image::ImageFormat::Bmp,
		Container::Tga => image::ImageFormat::Tga,
		_ => return None,
	})
}

/// Texels a byte of a JPEG holds at most: every 8x8 block takes a bit or more, and with the components' sampling
/// as uneven as it can be a block covers two 8x8 squares of the image. That holds for Huffman coding. Arithmetic coding
/// can take less than a bit; the decoder refuses it as it reads the header.
const JPEG_TEXELS_A_BYTE: u64 = 1024;

/// The decoder at its texels, the header read, and the memory it may take.
fn open(bytes: &[u8], container: Container, limit: layout::Limit) -> Result<(impl ImageDecoder + '_, image::Limits), ImageError> {
	let Some(format) = image_format(container) else {
		return Err(ImageError::Unrecognised);
	};
	let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
	let mut limits = image::Limits::default();
	limits.max_alloc = Some(limit.bytes());
	reader.limits(limits.clone());
	Ok((reader.into_decoder().map_err(|e| map_error(container, e))?, limits))
}

/// What [`decode`] gives, by the header ([`crate::declared`]).
pub(crate) fn declared(bytes: &[u8], container: Container, limit: layout::Limit) -> Option<Declared> {
	let (decoder, _) = open(bytes, container, limit).ok()?;
	let (width, height) = decoder.dimensions();
	limit.check(container, width, height, 1, 1).ok()?;
	let wider = decoder.total_bytes().saturating_sub(u64::from(width) * u64::from(height) * 4);
	Some(Declared { width, height, depth: 1, layers: 1, bytes: layout::chain_bytes(PixelFormat::Rgba8, width, height, 1, 1).saturating_add(wider) })
}

/// An image whose header claims a size past the limits, or a JPEG one its file can't hold (its decoder reports no
/// missing texels), is refused before its texels are allocated.
pub(crate) fn decode(bytes: &[u8], container: Container, limit: layout::Limit) -> Result<Image, ImageError> {
	// As ImageReader::decode, with the size checked in between, before the decoder's own limit on memory: a size too large
	// is then named as one
	let (mut decoder, mut limits) = open(bytes, container, limit)?;
	let (width, height) = decoder.dimensions();
	limit.check(container, width, height, 1, 1)?;
	limits.reserve(decoder.total_bytes()).and_then(|()| decoder.set_limits(limits)).map_err(|e| map_error(container, e))?;
	if container == Container::Jpeg && u64::from(width) * u64::from(height) > bytes.len() as u64 * JPEG_TEXELS_A_BYTE {
		return Err(ImageError::Corrupt { container, detail: format!("{} bytes can't hold {width}x{height} texels", bytes.len()) });
	}
	let decoded = image::DynamicImage::from_decoder(decoder).map_err(|e| map_error(container, e))?;
	let source_alpha = decoded.color().has_alpha();
	// Moves the buffer when the image already is RGBA8
	let rgba = decoded.into_rgba8().into_raw();
	let has_alpha = source_alpha && pixel::any_transparent_rgba8(&rgba);

	Ok(Image {
		width,
		height,
		format: PixelFormat::Rgba8,
		container,
		levels: vec![rgba],
		has_alpha,
		srgb: None,
		depth: 1,
		layers: 1,
		cube: false,
		premultiplied_alpha: false,
		dxt5nm: false,
		metadata: Vec::new(),
	})
}

/// A PNG read a row at a time: the texels [`decode`] gives (RGBA8, bit for bit), without holding the
/// whole image. 8-bit, non-interlaced PNGs only ([`crate::png_rows`]).
pub struct PngRows<'a> {
	reader: png::Reader<Cursor<&'a [u8]>>,
	width: u32,
	height: u32,
	/// Samples a texel the reader gives (gray, gray + alpha, RGB, RGBA)
	samples: usize,
	transparent: bool,
	row: Vec<u8>,
}

/// [`crate::png_rows`], within `limit`.
pub(crate) fn png_rows(bytes: &[u8], limit: layout::Limit) -> Option<PngRows<'_>> {
	if crate::sniff(bytes) != Some(Container::Png) {
		return None;
	}
	let limits = png::Limits { bytes: usize::try_from(limit.bytes()).unwrap_or(usize::MAX) };
	let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
	decoder.set_transformations(png::Transformations::EXPAND);
	let reader = decoder.read_info().ok()?;
	let (width, height) = (reader.info().width, reader.info().height);
	if reader.info().interlaced || limit.check(Container::Png, width, height, 1, 1).is_err() {
		return None;
	}
	let samples = match reader.output_color_type() {
		(png::ColorType::Grayscale, png::BitDepth::Eight) => 1,
		(png::ColorType::GrayscaleAlpha, png::BitDepth::Eight) => 2,
		(png::ColorType::Rgb, png::BitDepth::Eight) => 3,
		(png::ColorType::Rgba, png::BitDepth::Eight) => 4,
		_ => return None,
	};
	Some(PngRows { reader, width, height, samples, transparent: false, row: vec![0; width as usize * 4] })
}

impl PngRows<'_> {
	pub fn width(&self) -> u32 {
		self.width
	}

	pub fn height(&self) -> u32 {
		self.height
	}

	/// The next row as RGBA8 (gray as R = G = B, opaque where the PNG has no alpha, as
	/// `DynamicImage::into_rgba8` expands them), `None` after the last.
	pub fn next_row(&mut self) -> Result<Option<&[u8]>, ImageError> {
		let Some(row) = self.reader.next_row().map_err(|error| ImageError::Corrupt { container: Container::Png, detail: error.to_string() })? else {
			return Ok(None);
		};
		let data = row.data();
		for (texel, out) in data.chunks_exact(self.samples).zip(self.row.chunks_exact_mut(4)) {
			let rgba = match *texel {
				[l] => [l, l, l, 255],
				[l, a] => [l, l, l, a],
				[r, g, b] => [r, g, b, 255],
				[r, g, b, a] => [r, g, b, a],
				_ => unreachable!("1 to 4 samples"),
			};
			out.copy_from_slice(&rgba);
		}
		if self.samples.is_multiple_of(2) && !self.transparent {
			self.transparent = pixel::any_transparent_rgba8(&self.row);
		}
		Ok(Some(&self.row))
	}

	/// Whether a row read so far has a texel less than opaque ([`Image::has_alpha`] once every row
	/// was read).
	pub fn has_alpha(&self) -> bool {
		self.transparent
	}
}

fn map_error(container: Container, error: image::ImageError) -> ImageError {
	match error {
		image::ImageError::Unsupported(e) => ImageError::Unsupported { container, detail: e.to_string() },
		image::ImageError::Limits(e) => ImageError::Unsupported { container, detail: e.to_string() },
		other => ImageError::Corrupt { container, detail: other.to_string() },
	}
}

/// Heuristic TGA check (TGA has no magic number): a v2 footer, or a plausible header.
pub(crate) fn looks_like_tga(bytes: &[u8]) -> bool {
	if bytes.len() < 18 {
		return false;
	}
	if bytes.len() >= 44 && bytes.ends_with(b"TRUEVISION-XFILE.\0") {
		return true;
	}
	let color_map_type = bytes[1];
	let image_type = bytes[2];
	let color_map_depth = bytes[7];
	let width = u16::from_le_bytes([bytes[12], bytes[13]]);
	let height = u16::from_le_bytes([bytes[14], bytes[15]]);
	let depth = bytes[16];
	let descriptor = bytes[17];

	let mapped = matches!(image_type, 1 | 9);
	let truecolor = matches!(image_type, 2 | 10);
	let gray = matches!(image_type, 3 | 11);
	if color_map_type > 1 || !(mapped || truecolor || gray) || width == 0 || height == 0 || descriptor & 0xc0 != 0 {
		return false;
	}
	if mapped && (color_map_type != 1 || !matches!(color_map_depth, 15 | 16 | 24 | 32) || !matches!(depth, 8 | 16)) {
		return false;
	}
	if truecolor && !matches!(depth, 15 | 16 | 24 | 32) {
		return false;
	}
	if gray && !matches!(depth, 8 | 16) {
		return false;
	}
	// Uncompressed images must contain all their pixels
	if matches!(image_type, 1..=3) {
		let id_len = bytes[0] as usize;
		let map_len = if color_map_type == 1 { u16::from_le_bytes([bytes[5], bytes[6]]) as usize * (color_map_depth as usize).div_ceil(8) } else { 0 };
		let pixels = width as usize * height as usize * (depth as usize).div_ceil(8);
		if bytes.len() < 18 + id_len + map_len + pixels {
			return false;
		}
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{Origin, png_rows};

	#[test]
	fn a_small_file_says_how_much_it_decodes_to() {
		let said = |image: image::DynamicImage| {
			let mut file = Vec::new();
			image.write_to(&mut std::io::Cursor::new(&mut file), image::ImageFormat::Png).unwrap();
			assert!(file.len() < 100_000, "{} bytes", file.len());
			crate::declared(&file).unwrap()
		};
		// 2048 x 1024 texels down to 2 x 1 and 1 x 1
		let gray = said(image::DynamicImage::new_luma8(2048, 1024));
		assert_eq!(gray, Declared { width: 2048, height: 1024, depth: 1, layers: 1, bytes: (2 * (4u64.pow(11) - 1) / 3 + 1) * 4 });
		// a strip's smaller levels are as much as itself, not a third of it
		assert_eq!(said(image::DynamicImage::new_luma8(8192, 1)).bytes, 16383 * 4);
		// 16 bits a channel are read as they are, then narrowed
		assert_eq!(said(image::DynamicImage::new_rgba16(4, 4)).bytes, (16 + 4 + 1) * 4 + 16 * 4);
	}

	/// A PNG of `width` x `height` written by the png crate: `color`, 8 or 16 bits, an optional
	/// palette and transparency chunk.
	fn png(width: u32, height: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8], palette: Option<&[u8]>, trns: Option<&[u8]>) -> Vec<u8> {
		let mut out = Vec::new();
		{
			let mut encoder = png::Encoder::new(&mut out, width, height);
			encoder.set_color(color);
			encoder.set_depth(depth);
			if let Some(palette) = palette {
				encoder.set_palette(palette.to_vec());
			}
			if let Some(trns) = trns {
				encoder.set_trns(trns.to_vec());
			}
			let mut writer = encoder.write_header().unwrap();
			writer.write_image_data(data).unwrap();
		}
		out
	}

	/// A JPEG of `width` x `height` whose texels are `texel` of their place, claiming a size of `claimed`.
	fn jpeg(width: u32, height: u32, quality: u8, claimed: (u16, u16), texel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
		let texels: Vec<u8> = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| texel(x, y)).collect();
		let mut out = Vec::new();
		image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode(&texels, width, height, image::ExtendedColorType::Rgb8).unwrap();
		// the frame header: marker, length, bits a sample, height, width
		let frame = out.windows(2).position(|marker| marker == [0xff, 0xc0]).expect("a baseline frame");
		out[frame + 5..frame + 7].copy_from_slice(&claimed.1.to_be_bytes());
		out[frame + 7..frame + 9].copy_from_slice(&claimed.0.to_be_bytes());
		out
	}

	/// `file`, a PNG, claiming a size of `width` x `height`.
	fn png_claiming(file: &[u8], width: u32, height: u32) -> Vec<u8> {
		let mut out = file.to_vec();
		out[16..20].copy_from_slice(&width.to_be_bytes());
		out[20..24].copy_from_slice(&height.to_be_bytes());
		let mut crc = flate2::Crc::new();
		crc.update(&out[12..29]);
		out[29..33].copy_from_slice(&crc.sum().to_be_bytes());
		out
	}

	/// A progressive JPEG with one scan, of its blocks' averages alone, each a single bit: `components` are the
	/// sampling factors (across, down) of each, `blocks` how many there are in all.
	fn one_bit_jpeg(width: u16, height: u16, components: &[(u8, u8)], blocks: usize) -> Vec<u8> {
		let count = components.len() as u8;
		let mut out = vec![0xff, 0xd8];
		let mut segment = |marker: u8, data: &[u8]| {
			out.extend_from_slice(&[0xff, marker]);
			out.extend_from_slice(&(data.len() as u16 + 2).to_be_bytes());
			out.extend_from_slice(data);
		};
		let mut quantization = vec![0];
		quantization.extend_from_slice(&[1; 64]);
		segment(0xdb, &quantization);
		let mut frame = vec![8];
		frame.extend_from_slice(&height.to_be_bytes());
		frame.extend_from_slice(&width.to_be_bytes());
		frame.push(count);
		for (id, (across, down)) in (1..).zip(components) {
			frame.extend_from_slice(&[id, (across << 4) | down, 0]);
		}
		segment(0xc2, &frame);
		// one code, of one bit: no change from the block before
		let mut table = vec![0u8; 18];
		table[1] = 1;
		segment(0xc4, &table);
		let mut scan = vec![count];
		for id in 1..=count {
			scan.extend_from_slice(&[id, 0]);
		}
		scan.extend_from_slice(&[0, 0, 0]);
		segment(0xda, &scan);
		out.extend(std::iter::repeat_n(0, blocks.div_ceil(8)));
		out.extend_from_slice(&[0xff, 0xd9]);
		out
	}

	/// A BMP's headers: 8 bits a texel, run-length coded, a palette of one colour, no rows.
	fn bmp(width: i32, height: i32) -> Vec<u8> {
		let mut out = b"BM".to_vec();
		out.extend_from_slice(&[0; 8]);
		out.extend_from_slice(&58u32.to_le_bytes());
		out.extend_from_slice(&40u32.to_le_bytes());
		out.extend_from_slice(&width.to_le_bytes());
		out.extend_from_slice(&height.to_le_bytes());
		out.extend_from_slice(&[1, 0, 8, 0]);
		for value in [1u32, 0, 0, 0, 1, 0] {
			out.extend_from_slice(&value.to_le_bytes());
		}
		out.extend_from_slice(&[0, 0, 0, 0]);
		// the end of the bitmap
		out.extend_from_slice(&[0, 1]);
		out
	}

	/// A GIF with a canvas of `canvas` and one frame that claims `frame`, with the data of one texel.
	fn gif(canvas: (u16, u16), frame: (u16, u16)) -> Vec<u8> {
		let mut out = b"GIF89a".to_vec();
		let size = |out: &mut Vec<u8>, (width, height): (u16, u16)| {
			out.extend_from_slice(&width.to_le_bytes());
			out.extend_from_slice(&height.to_le_bytes());
		};
		size(&mut out, canvas);
		out.extend_from_slice(&[0x80, 0, 0, 0, 0, 0, 255, 255, 255, 0x2c, 0, 0, 0, 0]);
		size(&mut out, frame);
		out.extend_from_slice(&[0, 2, 2, 0x44, 0x01, 0, 0x3b]);
		out
	}

	/// An animated WebP's headers, with a canvas of `width` x `height` and no frame.
	fn animated_webp(width: u32, height: u32) -> Vec<u8> {
		let mut chunks = b"WEBPVP8X\x0a\0\0\0\x02\0\0\0".to_vec();
		chunks.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
		chunks.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
		chunks.extend_from_slice(b"ANIM\x06\0\0\0\0\0\0\0\0\0");
		// a frame of one texel at 0, 0, its data empty
		chunks.extend_from_slice(b"ANMF\x18\0\0\0");
		chunks.extend_from_slice(&[0; 16]);
		chunks.extend_from_slice(b"VP8L\0\0\0\0");
		let mut out = b"RIFF".to_vec();
		out.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
		out.extend_from_slice(&chunks);
		out
	}

	/// A TGA's header: RGB, run-length coded, no rows.
	fn tga(width: u16, height: u16) -> Vec<u8> {
		let mut out = vec![0u8; 18];
		out[2] = 10;
		out[12..14].copy_from_slice(&width.to_le_bytes());
		out[14..16].copy_from_slice(&height.to_le_bytes());
		out[16] = 24;
		out
	}

	/// Every format is held to the same side: 16,384 for a file, 8,192 for a download, and says so whatever memory it
	/// would take. (DDS and KTX2: beside their decoders.)
	#[test]
	fn a_side_past_the_limit_is_refused_in_every_format() {
		let noise = |x: u32, y: u32| [(x * 37 + y * 91) as u8, (x * y) as u8, (x ^ y) as u8];
		let texel = png(1, 1, png::ColorType::Rgb, png::BitDepth::Eight, &[1, 2, 3], None, None);
		let claiming = |container: Container, width: u32, height: u32| match container {
			Container::Png => png_claiming(&texel, width, height),
			Container::Jpeg => jpeg(16, 16, 75, (width as u16, height as u16), noise),
			Container::Webp => animated_webp(width, height),
			Container::Gif => gif((width as u16, height as u16), (1, 1)),
			Container::Bmp => bmp(width as i32, height as i32),
			_ => tga(width as u16, height as u16),
		};
		for container in [Container::Png, Container::Jpeg, Container::Webp, Container::Gif, Container::Bmp, Container::Tga] {
			let error = |origin: Origin, width: u32, height: u32| origin.decode(&claiming(container, width, height)).err().map_or_else(String::new, |error| error.to_string());
			for (width, height) in [(16_385, 4), (4, 16_385), (32_768, 32_768), (40_000, 40_000)] {
				assert_eq!(error(Origin::File, width, height), format!("unsupported {container:?} image: too large: {width}x{height}, at most 16384 a side"));
			}
			assert_eq!(error(Origin::Download, 8193, 4), format!("unsupported {container:?} image: too large: 8193x4, at most 8192 a side"));
			for (origin, side) in [(Origin::File, 16_384), (Origin::Download, 8192)] {
				let error = error(origin, side, 4);
				assert!(!error.contains("too large"), "{container:?}: {error}");
			}
		}
	}

	/// A GIF's frame may claim more than its canvas: the decoder's memory is bounded by the same limit.
	#[test]
	fn a_gifs_frame_is_held_to_the_limit_too() {
		assert_eq!(crate::decode(&gif((1, 1), (1, 1))).unwrap().levels[0].len(), 4);
		assert!(matches!(crate::decode(&gif((1, 1), (32_767, 32_767))), Err(ImageError::Unsupported { .. })));
	}

	/// A size a JPEG's file can just hold is not taken for a false one: one bit a block, and the most uneven sampling of
	/// three components (9 blocks for 16 squares of 8x8).
	#[test]
	fn a_jpeg_near_the_most_texels_a_byte_is_read() {
		let gray = one_bit_jpeg(2048, 2048, &[(1, 1)], 256 * 256);
		assert!(2048 * 2048 / gray.len() > 500, "{} bytes", gray.len());
		let image = crate::decode(&gray).unwrap();
		assert!(image.levels[0].chunks_exact(4).all(|texel| texel == [128, 128, 128, 255]));

		let uneven = one_bit_jpeg(2048, 2048, &[(4, 1), (1, 4), (1, 1)], 64 * 64 * 9);
		assert!(2048 * 2048 / uneven.len() > 850, "{} bytes", uneven.len());
		// (whether the decoder reads such sampling is its matter)
		let error = crate::decode(&uneven).err().map_or_else(String::new, |error| error.to_string());
		assert!(!error.contains("can't hold"), "{error}");
	}

	/// An image is refused by the size its header claims before its texels are read, and a JPEG by one that its
	/// file can't hold. One of a single colour and one cut in half are still read.
	#[test]
	fn a_claimed_size_is_checked_before_the_texels() {
		let noise = |x: u32, y: u32| [(x * 37 + y * 91) as u8, (x * y) as u8, (x ^ y) as u8];
		// Without its texels: a PNG's rows would be missed only after the size
		let rows = png(1, 1, png::ColorType::Rgb, png::BitDepth::Eight, &[1, 2, 3], None, None);
		let large = png_claiming(&rows, 35_000, 35_000);
		let error = |bytes: &[u8]| crate::decode(bytes).unwrap_err().to_string();
		assert_eq!(error(&large), "unsupported Png image: too large: 35000x35000, at most 16384 a side");

		let lying = jpeg(64, 64, 75, (4096, 4096), noise);
		assert_eq!(error(&lying), format!("corrupt Jpeg image: {} bytes can't hold 4096x4096 texels", lying.len()));
		assert_eq!(error(&jpeg(64, 64, 75, (35_000, 35_000), noise)), "unsupported Jpeg image: too large: 35000x35000, at most 16384 a side");

		let plain = jpeg(2048, 1024, 1, (2048, 1024), |_, _| [128; 3]);
		assert!(crate::decode(&plain).is_ok(), "{} bytes", plain.len());
		let whole = jpeg(256, 256, 75, (256, 256), noise);
		assert_eq!(crate::decode(&whole[..whole.len() / 2]).unwrap().height, 256);
	}

	/// png_rows gives the texels decode gives, row by row, and the same transparency: gray, gray and
	/// alpha, RGB (with and without a transparent colour), RGBA, palettes with transparency, 2-bit
	/// gray; 16-bit PNGs and other containers are left to decode.
	#[test]
	fn png_rows_match_decode() {
		let (width, height) = (7u32, 5u32);
		let n = (width * height) as usize;
		let bytes = |samples: usize| -> Vec<u8> { (0..n * samples).map(|i| (i * 37 % 256) as u8).collect() };
		let packed2: Vec<u8> = (0..height).flat_map(|y| [(y * 51) as u8, 0b1110_0100]).collect();
		let cases: Vec<(&str, Vec<u8>)> = vec![
			("gray", png(width, height, png::ColorType::Grayscale, png::BitDepth::Eight, &bytes(1), None, None)),
			("gray2", png(width, height, png::ColorType::Grayscale, png::BitDepth::Two, &packed2, None, None)),
			("gray-alpha", png(width, height, png::ColorType::GrayscaleAlpha, png::BitDepth::Eight, &bytes(2), None, None)),
			("rgb", png(width, height, png::ColorType::Rgb, png::BitDepth::Eight, &bytes(3), None, None)),
			("rgb-trns", png(width, height, png::ColorType::Rgb, png::BitDepth::Eight, &bytes(3), None, Some(&[0, 37, 0, 74, 0, 111]))),
			("rgba", png(width, height, png::ColorType::Rgba, png::BitDepth::Eight, &bytes(4), None, None)),
			("rgba-opaque", png(width, height, png::ColorType::Rgba, png::BitDepth::Eight, &(0..n * 4).map(|i| if i % 4 == 3 { 255 } else { i as u8 }).collect::<Vec<u8>>(), None, None)),
			("palette", png(width, height, png::ColorType::Indexed, png::BitDepth::Eight, &(0..n).map(|i| (i % 4) as u8).collect::<Vec<u8>>(), Some(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]), Some(&[255, 128]))),
		];
		for (name, file) in cases {
			let whole = crate::decode(&file).unwrap();
			let mut rows = png_rows(&file).unwrap_or_else(|| panic!("{name}: streamed"));
			assert_eq!((rows.width(), rows.height()), (width, height), "{name}");
			let mut texels = Vec::new();
			while let Some(row) = rows.next_row().unwrap() {
				texels.extend_from_slice(row);
			}
			assert_eq!(texels, whole.levels[0], "{name}");
			assert_eq!(rows.has_alpha(), whole.has_alpha, "{name}");
		}
		let deep = png(width, height, png::ColorType::Rgb, png::BitDepth::Sixteen, &bytes(6), None, None);
		assert!(png_rows(&deep).is_none() && crate::decode(&deep).is_ok());
		assert!(png_rows(b"not a png").is_none());
	}
}
