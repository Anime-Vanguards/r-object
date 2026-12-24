//! What a file takes once it is decoded, told before it is: a small download can hold more than a tab has.

use anyhow::{Result, bail};

/// The most one asset may take, unpacked and decoded: a 4096 x 4096 texture with its levels is 85 MB.
pub const MOST_ASSET: u64 = 128 << 20;
/// The most all of a model's assets may take together.
pub const MOST_ASSETS: u64 = 1 << 30;
/// The most the model's own file may take, unpacked.
pub const MOST_MODEL: u64 = 512 << 20;

/// The bytes `bytes` decodes to, by what its headers declare: an image's texels, a Draco mesh's vertices, a binary model's
/// chunks. Anything else is as large as it is.
pub fn decoded_bytes(bytes: &[u8]) -> Result<u64> {
	let declared = if bytes.starts_with(b"<roblox!") {
		chunk_bytes(bytes)?
	} else if let Some(texels) = r_object_image::decoded_bytes(bytes) {
		texels
	} else {
		r_object_mesh::draco_decoded_bytes(bytes)?.unwrap_or(0)
	};
	Ok(declared.max(bytes.len() as u64))
}

/// A binary model's chunks unpacked: after a header of 32 bytes each has a name, its bytes stored (0: as they are) and unpacked,
/// and 4 bytes of nothing.
fn chunk_bytes(bytes: &[u8]) -> Result<u64> {
	let mut rest = bytes.get(32..).unwrap_or_default();
	let mut total = 0u64;
	while let Some((header, after)) = rest.split_first_chunk::<16>() {
		let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
		let (stored, unpacked) = (word(4), word(8));
		total += u64::from(unpacked);
		if header.starts_with(b"END\0") {
			return Ok(total);
		}
		let Some(next) = after.get(if stored == 0 { unpacked } else { stored } as usize..) else { break };
		rest = next;
	}
	bail!("a model file that is cut short")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn model(chunks: &[(&[u8; 4], u32, u32, &[u8])]) -> Vec<u8> {
		let mut bytes = b"<roblox!\x89\xff\x0d\x0a\x1a\x0a\0\0".to_vec();
		bytes.resize(32, 0);
		for (name, stored, unpacked, data) in chunks {
			bytes.extend_from_slice(*name);
			bytes.extend_from_slice(&stored.to_le_bytes());
			bytes.extend_from_slice(&unpacked.to_le_bytes());
			bytes.extend_from_slice(&[0; 4]);
			bytes.extend_from_slice(data);
		}
		bytes
	}

	#[test]
	fn a_model_counts_what_its_chunks_unpack_to() {
		let end: (&[u8; 4], u32, u32, &[u8]) = (b"END\0", 0, 9, b"</roblox>");
		assert_eq!(decoded_bytes(&model(&[(b"INST", 3, 4_000_000_000, b"abc"), (b"PROP", 0, 2, b"ab"), end])).unwrap(), 4_000_000_011);
		assert!(decoded_bytes(&model(&[(b"INST", 300, 4, b"abc")])).is_err());
		assert!(decoded_bytes(b"<roblox!").is_err());
		let real = r_object::scene::build::ModelBuilder::new("Empty").to_rbxm().unwrap();
		assert!(decoded_bytes(&real).unwrap() >= real.len() as u64);
	}

	#[test]
	fn an_image_counts_its_texels_and_anything_else_its_length() {
		let png = r_object::output::encode_png(1024, 1024, &[200; 4 << 20], true).unwrap();
		assert!(png.len() < 100_000);
		assert!(decoded_bytes(&png).unwrap() >= 4 << 20);
		assert_eq!(decoded_bytes(b"version 2.00\nshort").unwrap(), 18);
	}
}
