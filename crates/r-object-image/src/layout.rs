//! The size an image may claim, and texture dimension helpers shared by the containers.

use crate::{Container, ImageError, PixelFormat};

/// The one limit on what an image claims, by its largest side ([`crate::Origin::largest_side`]): every container is held
/// to it before memory is taken for its texels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limit {
	pub(crate) side: u32,
}

impl Limit {
	/// Texels of level 0 over all its layers and slices: a square image's of that side.
	fn texels(self) -> u64 {
		u64::from(self.side) * u64::from(self.side)
	}

	/// Memory a decoder may take: 8 bytes for each of those texels, what 16 bits a channel need, or a GIF's canvas beside
	/// its frame.
	pub(crate) fn bytes(self) -> u64 {
		self.texels() * 8
	}

	pub(crate) fn check(self, container: Container, width: u32, height: u32, depth: u32, layers: u32) -> Result<(), ImageError> {
		if width == 0 || height == 0 || depth == 0 || layers == 0 {
			return Err(ImageError::Corrupt { container, detail: format!("size {width}x{height}x{depth}, {layers} layers") });
		}
		let side = self.side;
		let claimed = if depth == 1 && layers == 1 { format!("{width}x{height}") } else { format!("{width}x{height}x{depth}, {layers} layers") };
		if width > side || height > side || depth > side || layers > side {
			return Err(ImageError::Unsupported { container, detail: format!("too large: {claimed}, at most {side} a side") });
		}
		// (each 2^14 at most: no overflow)
		if u64::from(width) * u64::from(height) * u64::from(depth) * u64::from(layers) > self.texels() {
			return Err(ImageError::Unsupported { container, detail: format!("too large: {claimed}, at most the texels of {side}x{side}") });
		}
		Ok(())
	}
}

/// Number of levels in a full mip chain down to 1x1x1.
pub(crate) fn full_chain_len(width: u32, height: u32, depth: u32) -> u32 {
	let largest = width.max(height).max(depth).max(1);
	32 - largest.leading_zeros()
}

/// Size of `level` (each dimension halved per level, rounded down, at least 1).
pub(crate) fn level_dims(width: u32, height: u32, depth: u32, level: u32) -> (u32, u32, u32) {
	let shrink = |v: u32| v.checked_shr(level).unwrap_or(0).max(1);
	(shrink(width), shrink(height), shrink(depth))
}

/// Bytes of one 2D surface of block data (whole 4x4 blocks).
pub(crate) fn block_surface_bytes(format: PixelFormat, width: u32, height: u32) -> Option<usize> {
	let block = format.block_bytes()?;
	let blocks = (width as usize).div_ceil(4).max(1).checked_mul((height as usize).div_ceil(4).max(1))?;
	blocks.checked_mul(block)
}

/// Bytes of the whole mip chain as RGBA8, over all layers: a level is counted as its blocks where those are more (4 x 4
/// texels at the least). `u64::MAX` where that is past counting.
pub(crate) fn chain_bytes(format: PixelFormat, width: u32, height: u32, depth: u32, layers: u32) -> u64 {
	(0..full_chain_len(width, height, depth))
		.map(|level| {
			let (w, h, d) = level_dims(width, height, depth, level);
			let texels = u64::from(w) * u64::from(h) * 4;
			let blocks = format.block_bytes().map_or(0, |block| u64::from(w.div_ceil(4)) * u64::from(h.div_ceil(4)) * block as u64);
			texels.max(blocks).saturating_mul(u64::from(d)).saturating_mul(u64::from(layers))
		})
		.fold(0, u64::saturating_add)
}

/// Bytes of one 2D surface in `format` (blocks or RGBA8).
pub(crate) fn surface_bytes(format: PixelFormat, width: u32, height: u32) -> Option<usize> {
	match format {
		PixelFormat::Rgba8 => (width as usize).checked_mul(height as usize)?.checked_mul(4),
		_ => block_surface_bytes(format, width, height),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_limit_is_a_side_and_the_texels_of_its_square() {
		let limit = Limit { side: 16_384 };
		let error = |width, height, depth, layers| limit.check(Container::Dds, width, height, depth, layers).unwrap_err().to_string();
		assert!(limit.check(Container::Dds, 16_384, 16_384, 1, 1).is_ok());
		assert!(limit.check(Container::Dds, 4096, 4096, 1, 6).is_ok(), "a cube map");
		assert_eq!(error(16_385, 1, 1, 1), "unsupported Dds image: too large: 16385x1, at most 16384 a side");
		assert_eq!(error(1, 1, 1, 16_385), "unsupported Dds image: too large: 1x1x1, 16385 layers, at most 16384 a side");
		assert_eq!(error(8192, 8192, 1, 6), "unsupported Dds image: too large: 8192x8192x1, 6 layers, at most the texels of 16384x16384");
		assert_eq!(error(16_384, 16_384, 16_384, 16_384), "unsupported Dds image: too large: 16384x16384x16384, 16384 layers, at most the texels of 16384x16384");
		assert_eq!(error(0, 4, 1, 1), "corrupt Dds image: size 0x4x1, 1 layers");
	}

	#[test]
	fn chains() {
		assert_eq!(full_chain_len(1, 1, 1), 1);
		assert_eq!(full_chain_len(1024, 1024, 1), 11);
		assert_eq!(full_chain_len(416, 416, 1), 9);
		assert_eq!(full_chain_len(128, 2048, 1), 12);
		assert_eq!(level_dims(13, 7, 1, 2), (3, 1, 1));
		assert_eq!(level_dims(13, 7, 1, 40), (1, 1, 1));
		assert_eq!(block_surface_bytes(PixelFormat::Bc1, 13, 1), Some(4 * 8));
		assert_eq!(block_surface_bytes(PixelFormat::Bc3, 1, 1), Some(16));
	}
}
