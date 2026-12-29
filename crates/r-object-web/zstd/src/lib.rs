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
	use crate::zstd_safe::{WriteBuf, get_frame_content_size};
	use ruzstd::decoding::FrameDecoder;
	use ruzstd::encoding::{CompressionLevel, compress_to_vec};

	/// The most one call decodes to. A page has 4 GB for everything; the largest texture level a browser takes (8192 x 8192
	/// RGBA8) is this.
	pub const MOST_OUTPUT: usize = 256 << 20;

	/// The history a frame may ask for whatever its output is: what RFC 8878 (3.1.1.1.2) asks every decoder to support. A frame
	/// with more content than this may have a window as large as the room for it.
	pub const MOST_WINDOW: usize = 8 << 20;

	pub fn compress(source: &[u8], _level: i32) -> io::Result<Vec<u8>> {
		Ok(compress_to_vec(source, CompressionLevel::Fastest))
	}

	/// At most `capacity` bytes: a frame that holds more is an error, as with the real crate.
	pub fn decompress(source: &[u8], capacity: usize) -> io::Result<Vec<u8>> {
		Decompressor::new()?.decompress(source, capacity)
	}

	pub fn decompress_to_buffer<C: WriteBuf + ?Sized>(source: &[u8], destination: &mut C) -> io::Result<usize> {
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
			Ok(Self { decoder: FrameDecoder::new(), lifetime: std::marker::PhantomData })
		}
	}

	impl Decompressor<'_> {
		pub fn decompress(&mut self, source: &[u8], capacity: usize) -> io::Result<Vec<u8>> {
			// (nothing is allocated for a frame that says itself it does not fit)
			if let Ok(Some(declared)) = get_frame_content_size(source)
				&& declared > capacity as u64
			{
				return Err(invalid(format!("{declared} bytes of content for {capacity}")));
			}
			within_budget(capacity)?;
			let mut out = Vec::new();
			out.try_reserve_exact(capacity).map_err(|error| io::Error::new(io::ErrorKind::OutOfMemory, error))?;
			self.decompress_to_buffer(source, &mut out)?;
			Ok(out)
		}

		/// Writes from the start of `destination`, within the room it has ([`WriteBuf`]), and returns how much.
		pub fn decompress_to_buffer<C: WriteBuf + ?Sized>(&mut self, source: &[u8], destination: &mut C) -> io::Result<usize> {
			within_budget(destination.capacity())?;
			// (looked at before the decoder makes room for the window, for each frame it reads)
			self.decoder.set_max_window_size(destination.capacity().max(MOST_WINDOW) as u64);
			let decoder = &mut self.decoder;
			destination.write(&mut |room| decoder.decode_all(source, room).map_err(invalid))
		}
	}

	fn within_budget(bytes: usize) -> io::Result<()> {
		if bytes > MOST_OUTPUT {
			return Err(invalid(format!("room for {bytes} bytes asked, of {MOST_OUTPUT} at most")));
		}
		Ok(())
	}
}

/// Reads the content of the frames in `source`, one after another as the real crate does. A frame may ask for a history of
/// [`bulk::MOST_WINDOW`] at most: a reader isn't told how much content there is room for.
pub struct Decoder<'a, R: io::Read> {
	source: io::BufReader<R>,
	decoder: ruzstd::decoding::FrameDecoder,
	lifetime: std::marker::PhantomData<&'a ()>,
}

impl<R: io::Read> Decoder<'static, R> {
	pub fn new(source: R) -> io::Result<Self> {
		let mut source = io::BufReader::new(source);
		let mut decoder = ruzstd::decoding::FrameDecoder::new();
		decoder.set_max_window_size(bulk::MOST_WINDOW as u64);
		decoder.reset(&mut source).map_err(invalid)?;
		Ok(Self { source, decoder, lifetime: std::marker::PhantomData })
	}
}

impl<R: io::Read> io::Read for Decoder<'_, R> {
	fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
		use ruzstd::decoding::BlockDecodingStrategy;
		use std::io::BufRead;
		if out.is_empty() {
			return Ok(0);
		}
		while self.decoder.can_collect() == 0 {
			if !self.decoder.is_finished() {
				self.decoder.decode_blocks(&mut self.source, BlockDecodingStrategy::UptoBlocks(1)).map_err(invalid)?;
			} else if self.source.fill_buf()?.is_empty() {
				return Ok(0);
			} else {
				self.decoder.reset(&mut self.source).map_err(invalid)?;
			}
		}
		self.decoder.read(out)
	}
}

pub mod zstd_safe {
	/// What is decoded into, as the real crate has it: a slice is written over; a vector is filled up to its capacity whatever it
	/// held, and is as long as what was written.
	pub trait WriteBuf {
		fn capacity(&self) -> usize;
		/// Has `fill` write to the start of the room there is and say how much it wrote.
		fn write(&mut self, fill: &mut dyn FnMut(&mut [u8]) -> std::io::Result<usize>) -> std::io::Result<usize>;
	}

	impl WriteBuf for [u8] {
		fn capacity(&self) -> usize {
			self.len()
		}

		fn write(&mut self, fill: &mut dyn FnMut(&mut [u8]) -> std::io::Result<usize>) -> std::io::Result<usize> {
			fill(self)
		}
	}

	impl WriteBuf for Vec<u8> {
		fn capacity(&self) -> usize {
			Vec::capacity(self)
		}

		fn write(&mut self, fill: &mut dyn FnMut(&mut [u8]) -> std::io::Result<usize>) -> std::io::Result<usize> {
			// (its capacity is allocated already)
			self.resize(Vec::capacity(self), 0);
			let written = fill(self);
			self.truncate(*written.as_ref().unwrap_or(&0));
			written
		}
	}

	/// What an error's code stands for. There is the one here ([`find_frame_compressed_size`]).
	pub fn get_error_name(_code: usize) -> &'static str {
		"a frame that is damaged or cut short"
	}

	/// The bytes the first frame of `source` takes, by its block headers (RFC 8878, 3.1.1). `Err` where they can't be read or
	/// run past its end.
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

	/// What r-object-archive refuses a chunk by.
	#[test]
	fn a_frame_cut_short_is_an_error_with_a_name() {
		let frame = bulk::compress(&sample(), 3).unwrap();
		assert_eq!(zstd_safe::find_frame_compressed_size(&frame), Ok(frame.len()));
		let code = zstd_safe::find_frame_compressed_size(&frame[..frame.len() - 1]).unwrap_err();
		assert_eq!(zstd_safe::get_error_name(code), "a frame that is damaged or cut short");
	}

	#[test]
	fn a_vector_is_filled_to_its_capacity_and_is_as_long_as_what_was_written() {
		let sample = sample();
		let frame = bulk::compress(&sample, 3).unwrap();
		let mut decompressor = bulk::Decompressor::new().unwrap();
		// empty with room, as r-object-image's KTX2 levels are read
		let mut out = Vec::with_capacity(sample.len());
		assert_eq!(decompressor.decompress_to_buffer(&frame, &mut out).unwrap(), sample.len());
		assert_eq!(out, sample);
		// used before, for something longer
		let mut out = vec![7; sample.len() + 100];
		assert_eq!(decompressor.decompress_to_buffer(&frame, &mut out).unwrap(), sample.len());
		assert_eq!(out, sample);
		// a slice keeps what is past it
		let mut out = vec![7; sample.len() + 100];
		assert_eq!(decompressor.decompress_to_buffer(&frame, &mut out[..]).unwrap(), sample.len());
		assert!(out[..sample.len()] == sample && out[sample.len()..] == [7; 100]);
		// no room at all
		assert!(decompressor.decompress_to_buffer(&frame, &mut Vec::new()).is_err());
	}

	/// A frame of one raw block with `content`, and a window of 1 KB << `exponent` (RFC 8878 3.1.1.1.2).
	fn windowed(exponent: u8, content: &[u8]) -> Vec<u8> {
		let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0, exponent << 3];
		frame.extend_from_slice(&((content.len() as u32) << 3 | 1).to_le_bytes()[..3]);
		frame.extend_from_slice(content);
		frame
	}

	#[test]
	fn a_window_far_past_the_output_is_refused_also_after_a_good_frame() {
		// (exponent 13: 8 MB; 14: 16 MB; 31: 2 TB)
		for exponent in [14, 20, 31] {
			assert!(bulk::decompress(&windowed(exponent, b"small"), 5).is_err(), "{exponent}");
		}
		let mut decompressor = bulk::Decompressor::new().unwrap();
		let mut out = [0; 5];
		for _ in 0..2 {
			assert_eq!(decompressor.decompress_to_buffer(&windowed(13, b"small"), &mut out[..]).unwrap(), 5);
			assert_eq!(&out, b"small");
			assert!(decompressor.decompress_to_buffer(&windowed(14, b"other"), &mut out[..]).is_err());
			// two frames in one source, the second the greedy one
			assert!(decompressor.decompress_to_buffer(&[windowed(13, b"sm"), windowed(31, b"all")].concat(), &mut out[..]).is_err());
		}
		// room for as much content allows the window
		assert_eq!(decompressor.decompress(&windowed(14, b"small"), 16 << 20).unwrap(), b"small");
	}

	#[test]
	fn a_reader_gives_every_frame_and_no_more_than_is_asked_of_it() {
		use std::io::Read;
		let read = |source: &[u8], most: u64| {
			let mut out = Vec::new();
			Decoder::new(source).and_then(|reader| reader.take(most).read_to_end(&mut out)).map(|_| out)
		};
		let sample = sample();
		let frame = bulk::compress(&sample, 3).unwrap();
		assert_eq!(read(&frame, u64::MAX).unwrap(), sample);
		assert_eq!(read(&[&frame[..], &frame[..]].concat(), u64::MAX).unwrap(), sample.repeat(2));
		assert_eq!(read(&frame, 100).unwrap(), sample[..100]);
		// cut short, followed by something else, or no frame at all
		assert!(read(&frame[..frame.len() / 2], u64::MAX).is_err());
		assert!(read(&[&frame[..], b"more"].concat(), u64::MAX).is_err());
		assert!(read(b"not zstd", u64::MAX).is_err() && read(b"", u64::MAX).is_err());
		// a history past the most, in the first frame and in a later one
		assert_eq!(read(&windowed(13, b"small"), u64::MAX).unwrap(), b"small");
		assert!(read(&windowed(14, b"small"), u64::MAX).is_err());
		assert!(read(&[windowed(13, b"small"), windowed(31, b"other")].concat(), u64::MAX).is_err());
	}

	#[test]
	fn more_output_than_the_budget_is_refused_before_it_is_allocated() {
		let frame = bulk::compress(&sample(), 3).unwrap();
		for capacity in [bulk::MOST_OUTPUT + 1, usize::MAX] {
			assert_eq!(bulk::decompress(&frame, capacity).unwrap_err().kind(), io::ErrorKind::InvalidData);
		}
		// (a header alone that declares 4 GB)
		let declared = [0x28, 0xb5, 0x2f, 0xfd, 0xa0, 0xff, 0xff, 0xff, 0xff];
		assert!(bulk::decompress(&declared, 1000).unwrap_err().to_string().contains("4294967295 bytes of content"));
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
