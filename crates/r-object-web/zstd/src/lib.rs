//! The part of the `zstd` crate's API that r-object's browser build calls, over `ruzstd`, which is Rust alone. The real
//! crate compiles C, and a wasm32 target without a libc needs a clang for that (docs/web.md).
//!
//! Compression levels are taken and ignored: a page keeps nothing it compresses.

use std::io;

fn invalid(error: impl std::fmt::Display) -> io::Error {
	io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

pub mod bulk {
	use super::*;
	use ruzstd::decoding::FrameDecoder;
	use ruzstd::encoding::{CompressionLevel, compress_to_vec};

	pub fn compress(source: &[u8], _level: i32) -> io::Result<Vec<u8>> {
		Ok(compress_to_vec(source, CompressionLevel::Fastest))
	}

	/// At most `capacity` bytes: a frame that holds more is an error, as with the real crate.
	pub fn decompress(source: &[u8], capacity: usize) -> io::Result<Vec<u8>> {
		Decompressor::new()?.decompress(source, capacity)
	}

	pub fn decompress_to_buffer(source: &[u8], destination: &mut [u8]) -> io::Result<usize> {
		Decompressor::new()?.decompress_to_buffer(source, destination)
	}

	pub struct Compressor<'a>(std::marker::PhantomData<&'a ()>);

	impl Compressor<'static> {
		pub fn new(_level: i32) -> io::Result<Self> {
			Ok(Self(std::marker::PhantomData))
		}
	}

	impl Compressor<'_> {
		pub fn compress(&mut self, source: &[u8]) -> io::Result<Vec<u8>> {
			super::bulk::compress(source, 0)
		}
	}

	pub struct Decompressor<'a> {
		decoder: FrameDecoder,
		lifetime: std::marker::PhantomData<&'a ()>,
	}

	impl Decompressor<'static> {
		pub fn new() -> io::Result<Self> {
			let mut decoder = FrameDecoder::new();
			// (the real crate's limit where the whole output is at hand: none)
			decoder.set_max_window_size(u64::MAX);
			Ok(Self { decoder, lifetime: std::marker::PhantomData })
		}
	}

	impl Decompressor<'_> {
		pub fn decompress(&mut self, source: &[u8], capacity: usize) -> io::Result<Vec<u8>> {
			let mut out = vec![0; capacity];
			let written = self.decompress_to_buffer(source, &mut out)?;
			out.truncate(written);
			Ok(out)
		}

		pub fn decompress_to_buffer(&mut self, source: &[u8], destination: &mut [u8]) -> io::Result<usize> {
			self.decoder.decode_all(source, destination).map_err(invalid)
		}
	}
}

pub mod zstd_safe {
	/// The bytes the first frame of `source` takes, by its block headers (RFC 8878, 3.1.1). Not read: `Err`, which callers take
	/// as not known.
	pub fn find_frame_compressed_size(source: &[u8]) -> Result<usize, usize> {
		let descriptor = *source.get(4).ok_or(0usize)?;
		if source[..4] != [0x28, 0xb5, 0x2f, 0xfd] {
			return Err(0);
		}
		let mut at = header_size(descriptor);
		loop {
			let block = source.get(at..at + 3).ok_or(0usize)?;
			let header = u32::from_le_bytes([block[0], block[1], block[2], 0]);
			let size = (header >> 3) as usize;
			at += 3 + match (header >> 1) & 3 {
				0 | 2 => size,
				1 => 1,
				_ => return Err(0),
			};
			if header & 1 == 1 {
				break;
			}
		}
		at += if descriptor & 4 != 0 { 4 } else { 0 };
		if at <= source.len() { Ok(at) } else { Err(0) }
	}

	/// The content size could not be read: no frame starts the bytes.
	#[derive(Debug, PartialEq, Eq)]
	pub struct ContentSizeError;

	/// The size the first frame of `source` declares for its content, if it does.
	pub fn get_frame_content_size(source: &[u8]) -> Result<Option<u64>, ContentSizeError> {
		let descriptor = *source.get(4).ok_or(ContentSizeError)?;
		if source[..4] != [0x28, 0xb5, 0x2f, 0xfd] {
			return Err(ContentSizeError);
		}
		let bytes = content_size_bytes(descriptor);
		if bytes == 0 {
			return Ok(None);
		}
		let end = header_size(descriptor);
		let field = source.get(end - bytes..end).ok_or(ContentSizeError)?;
		let value = field.iter().rev().fold(0u64, |value, &byte| value << 8 | u64::from(byte));
		Ok(Some(if bytes == 2 { value + 256 } else { value }))
	}

	fn content_size_bytes(descriptor: u8) -> usize {
		match descriptor >> 6 {
			0 if descriptor & 0x20 != 0 => 1,
			0 => 0,
			1 => 2,
			2 => 4,
			_ => 8,
		}
	}

	/// The magic number, the descriptor, the window (none for a single segment), the dictionary's id and the content's size
	fn header_size(descriptor: u8) -> usize {
		5 + usize::from(descriptor & 0x20 == 0) + [0, 1, 2, 4][usize::from(descriptor & 3)] + content_size_bytes(descriptor)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sample() -> Vec<u8> {
		b"r-object ".repeat(5000)
	}

	#[test]
	fn a_frame_comes_back_as_it_was() {
		let sample = sample();
		let frame = bulk::compress(&sample, 3).unwrap();
		assert!(frame.len() < sample.len() / 10);
		assert_eq!(bulk::decompress(&frame, sample.len()).unwrap(), sample);
		let mut out = vec![0; sample.len()];
		let mut decompressor = bulk::Decompressor::new().unwrap();
		// one decompressor reads frame after frame
		for _ in 0..3 {
			assert_eq!(decompressor.decompress_to_buffer(&frame, &mut out).unwrap(), sample.len());
			assert_eq!(out, sample);
		}
	}

	#[test]
	fn content_past_the_capacity_is_refused() {
		let frame = bulk::compress(&sample(), 3).unwrap();
		assert!(bulk::decompress(&frame, 100).is_err());
	}

	#[test]
	fn a_frame_is_measured_without_reading_past_it() {
		let mut frame = bulk::compress(&sample(), 3).unwrap();
		let size = frame.len();
		assert_eq!(zstd_safe::find_frame_compressed_size(&frame), Ok(size));
		frame.extend([7; 5]);
		assert_eq!(zstd_safe::find_frame_compressed_size(&frame), Ok(size));
		assert!(zstd_safe::find_frame_compressed_size(&frame[..size - 1]).is_err());
		assert!(zstd_safe::find_frame_compressed_size(b"not zstd").is_err());
	}

	#[test]
	fn a_declared_size_is_read() {
		// (RFC 8878 3.1.1.1: a single segment with a one byte size, then a two byte one, which counts from 256)
		assert_eq!(zstd_safe::get_frame_content_size(&[0x28, 0xb5, 0x2f, 0xfd, 0x20, 200]), Ok(Some(200)));
		assert_eq!(zstd_safe::get_frame_content_size(&[0x28, 0xb5, 0x2f, 0xfd, 0x60, 1, 1]), Ok(Some(513)));
		assert_eq!(zstd_safe::get_frame_content_size(&[0x28, 0xb5, 0x2f, 0xfd, 0x00, 0]), Ok(None));
	}
}
