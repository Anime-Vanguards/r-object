//! What the crate `render` has of `render::texels`, which itself is in `draw`

use super::*;
use anyhow::Result;

impl super::super::Renderer {
	/// The image a texture key draws, before [`uploadable`]: its upload with r-object's own mips.
	#[doc(hidden)]
	pub fn texture_image(&self, uri: &str, usage: TextureUse) -> Result<Made> {
		let (raw, uri) = uri.strip_prefix(RAW_PREFIX).map_or((false, uri), |rest| (true, rest));
		// an EmissiveMask image (mask_key): its level 0, its red box-filtered into the smaller levels
		if let Some(mask) = uri.strip_prefix(MASK_PREFIX) {
			let fetched = self.assets.fetch(mask).map_err(|error| anyhow::anyhow!("{error}"))?;
			let image = r_object_image::Origin::of(fetched.downloaded()).decode(&fetched.bytes).map_err(|error| anyhow::anyhow!("{mask}: {error}"))?;
			return Ok(Made { image: mask_layer(image, self.gpu.supports_bc() && !raw), lasting: true });
		}
		// CrackedLava's glow (lava_key): made of its colour and its roughness map, then as a mask's
		if let Some((color, roughness)) = lava_maps(uri) {
			let decode = |uri: &str| {
				let fetched = self.assets.fetch(uri).map_err(|error| anyhow::anyhow!("{error}"))?;
				r_object_image::Origin::of(fetched.downloaded()).decode(&fetched.bytes).map_err(|error| anyhow::anyhow!("{uri}: {error}"))
			};
			let mask = lava_mask(&decode(color)?, &decode(roughness)?).ok_or_else(|| anyhow::anyhow!("{color} and {roughness} differ in size"))?;
			return Ok(Made { image: mask_layer(mask, self.gpu.supports_bc() && !raw), lasting: true });
		}
		if let Some((normal, roughness)) = rough_maps(uri) {
			return self.rough_levels(normal, rough_metalness(uri), roughness, self.gpu.supports_bc() && !raw, is_appearance_rough(uri));
		}
		let (material, uri) = uri.strip_prefix(MATERIAL_PREFIX).map_or((false, uri), |rest| (true, rest));
		let (older, uri) = if material { older_map(uri) } else { (None, uri) };
		let (image, uri) = uri.strip_prefix(IMAGE_PREFIX).map_or((false, uri), |rest| (true, rest));
		let fetched = self.assets.fetch(uri).map_err(|error| anyhow::anyhow!("{error}"))?;
		let colour = match r_object_assets::ContentId::parse(uri) {
			Ok(r_object_assets::ContentId::Asset { .. }) if material => Colour::Material,
			Ok(r_object_assets::ContentId::Asset { .. }) if image => Colour::Image,
			Ok(r_object_assets::ContentId::Asset { .. }) => Colour::Asset,
			_ => Colour::ImageFile,
		};
		if let Some(numbers) = older {
			let map = r_object_image::Origin::of(fetched.downloaded()).decode(&fetched.bytes).map_err(|error| anyhow::anyhow!("{uri}: {error}"))?;
			return Ok(Made { image: self.chain(in_older_colors(&map, numbers), usage, colour, raw), lasting: true });
		}
		Ok(Made { image: self.upload_levels(uri, &fetched, usage, colour, raw)?, lasting: true })
	}

	/// A material's roughness map ([`rough_key`]): each smaller level the average of the stored values squared, widened by the relief
	/// the normal map's level of its size has lost ([`relief_roughness`]); where `bc`, in the green of BC1 blocks that hold the
	/// metalness in their red, as a client keeps the two (`r_object_image::rough_level`; without BC the metalness counts for nothing). One smaller than its normal map gets the
	/// levels it lacks above its own first, which stands for lost relief too (pre-2022 Foil's is 4 x 4 beside 512 x 512). The plain
	/// levels alone where either map brings its own, and where Roblox will not give the normal map ([`super::super::refused_for_good`]),
	/// which a surface then draws without. A metalness map it will not give counts as none. One of the two that has only not come (offline,
	/// a timeout) fails this map too, or the levels made without it would stay once it is there. An `appearance`'s ([`appearance_rough_key`])
	/// keeps the blocks of a map alone, BC4: 2022 Metal's roughness is over 1 level of 255 off a client's at 23 % of the pixels in those, at 47 %
	/// in a material's.
	fn rough_levels(&self, normal: &str, metalness: Option<&str>, roughness: &str, bc: bool, appearance: bool) -> Result<Made> {
		use r_object_image::{LevelEncoder, PixelFormat};
		let fetch = |uri: &str| self.assets.fetch(uri).map_err(|error| anyhow::anyhow!("{error}"));
		let bytes = fetch(roughness)?;
		let plain = || self.upload_levels(roughness, &bytes, TextureUse::Scalar, Colour::Asset, !bc);
		let refused = |uri: &str| self.assets.local_only().fetch(uri).is_err_and(|error| super::super::refused_for_good(&error));
		let normals = match fetch(normal) {
			Err(_) if refused(normal) => return Ok(Made { image: plain()?, lasting: false }),
			normals => normals?,
		};
		let (metalness, lasting) = match metalness.map(|uri| (uri, fetch(uri))) {
			None => (None, true),
			Some((uri, Err(_))) if refused(uri) => (None, false),
			Some((uri, fetched)) => {
				let fetched = fetched?;
				(metalness_levels(uri, &fetched)?, true)
			}
		};
		let red = |width: u32, height: u32| (Averages::<1>::new(width, height), Vec::with_capacity(width as usize * height as usize));
		let relief = lost_relief(normal, &normals)?;
		let stored = first_level(roughness, &bytes, red, |(_, stored), row| stored.extend(row.chunks_exact(4).map(|texel| texel[0])))?;
		let (Some(relief), Some((mut averages, stored))) = (relief, stored) else {
			return Ok(Made { image: plain()?, lasting: true });
		};
		let (width, height) = (averages.width, averages.height);
		// how many halvings the normal map is larger by
		let above = (relief.size.0 as usize / width).min(relief.size.1 as usize / height).max(1).ilog2() as usize;
		let size = ((width << above) as u32, (height << above) as u32);
		let blocks = if appearance { PixelFormat::Bc4 } else { PixelFormat::Bc1 };
		let format = if bc && size.0.is_multiple_of(4) && size.1.is_multiple_of(4) { blocks } else { PixelFormat::Rgba8 };
		let encoder = |(width, height)| match format {
			PixelFormat::Bc1 => r_object_image::rough_level(width, height),
			_ => LevelEncoder::new(format, width, height),
		};
		let sizes: Vec<_> = (0..=above + averages.begun.len()).map(|level| ((size.0 >> level).max(1), (size.1 >> level).max(1))).collect();
		let lost: Vec<_> = sizes.iter().map(|&size| relief.at(size)).collect();
		let metal_at = |&size: &(u32, u32)| match &metalness {
			Some(metalness) if format == PixelFormat::Bc1 => metalness.at(size),
			_ => std::borrow::Cow::Borrowed(&[][..]),
		};
		let metal: Vec<_> = sizes.iter().map(metal_at).collect();
		let mut levels: Vec<_> = sizes.iter().zip(lost.iter().zip(&metal)).map(|(&size, (lost, metal))| (encoder(size), &lost[..], &metal[..])).collect();
		let mut push = |level: usize, row: &[[f32; 1]]| {
			let (encoder, lost, metal) = &mut levels[level];
			let (relief, rest) = lost.split_at(row.len().min(lost.len()));
			*lost = rest;
			let (metals, rest) = metal.split_at(row.len().min(metal.len()));
			*metal = rest;
			let under = relief.iter().copied().chain(std::iter::repeat(0.0)).zip(metals.iter().copied().chain(std::iter::repeat(0)));
			let texels = row.iter().zip(under).flat_map(|([value], (lost, metal))| {
				let value = (relief_roughness(*value, lost) * 255.0 + 0.5) as u8;
				// (outside a material's blocks a surface reads the red)
				if format == PixelFormat::Bc1 { [metal, value, 0, 255] } else { [value, value, value, 255] }
			});
			encoder.push(&texels.collect::<Vec<u8>>());
		};
		let value = |x: usize, y: usize| stored[(y % height) * width + x % width] as f32 / 255.0;
		for level in 0..above {
			// between the map's own texels as the card's filter reads it: the texel before, and the next one's share
			let scale = 1usize << (above - level);
			let between = |at: usize, side: usize| {
				let at = (at as f32 + 0.5) / scale as f32 - 0.5 + side as f32;
				(at as usize, at.fract())
			};
			for y in 0..height * scale {
				let (top, down) = between(y, height);
				let row: Vec<[f32; 1]> = (0..width * scale)
					.map(|x| {
						let (left, across) = between(x, width);
						let mix = |y: usize| value(left, y) * (1.0 - across) + value(left + 1, y) * across;
						[(mix(top) * (1.0 - down) + mix(top + 1) * down).powi(2)]
					})
					.collect();
				push(level, &row);
			}
		}
		for row in stored.chunks_exact(width) {
			averages.push(row.iter().map(|&value| [(value as f32 / 255.0).powi(2)]).collect(), |level, row| push(above + level, row));
		}
		let image = r_object_image::Image { has_alpha: false, srgb: Some(false), ..r_object_image::Image::from_rgba8(1, 1, vec![0; 4]) };
		let levels = levels.into_iter().map(|(encoder, ..)| encoder.finish()).collect();
		Ok(Made { image: r_object_image::Image { format, width: size.0, height: size.1, levels, ..image }, lasting })
	}

	/// An upload's levels ([`Self::chain`]), read a row at a time where its chain takes rows (an 8-bit
	/// PNG, r_object_image::png_rows): neither the upload decoded nor any of its levels uncompressed is then
	/// held whole, only the levels' blocks (a 4096² map's 64 MB of texels, 112 MB while an RGB PNG's
	/// were widened to RGBA8, for each of a variant's maps at once). The same texels as decoding it whole.
	fn upload_levels(&self, uri: &str, fetched: &r_object_assets::Fetched, usage: TextureUse, colour: Colour, raw: bool) -> Result<r_object_image::Image> {
		let (origin, bytes) = (r_object_image::Origin::of(fetched.downloaded()), &fetched.bytes);
		if let Some(mut rows) = origin.png_rows(bytes)
			&& let Some(mut chain) = self.plan(usage, colour, raw).rows(rows.width(), rows.height())
		{
			while let Some(row) = rows.next_row().map_err(|error| anyhow::anyhow!("{uri}: {error}"))? {
				chain.push(row);
			}
			return Ok(chain.finish(rows.has_alpha()));
		}
		let image = origin.decode(bytes).map_err(|error| anyhow::anyhow!("{uri}: {error}"))?;
		Ok(self.chain(image, usage, colour, raw))
	}

	/// How an upload drawn as `usage` (its colour by `colour`'s chain) takes its levels, block-compressed
	/// where the device takes it: colour by `colour` (a material's and an image's as BC1, BC3 with alpha), a normal map's renormalised normals as BC5 (a material's as BC3), a single-channel map's
	/// box as BC4, data
	/// a box, RGBA8. A `raw` upload (a Pixelated map, [`raw_key`]) is never block-compressed.
	#[doc(hidden)]
	pub fn plan(&self, usage: TextureUse, colour: Colour, raw: bool) -> Plan {
		use r_object_image::{MipFilter, MipSpace, PixelFormat};
		let bc = self.gpu.supports_bc() && !raw;
		let compressed = |format: PixelFormat| if bc { format } else { PixelFormat::Rgba8 };
		match usage {
			TextureUse::Color => match colour {
				Colour::ImageFile => Plan::Client,
				Colour::Asset => Plan::Chain(MipFilter::Box, MipSpace::Linear, compressed(PixelFormat::Bc7)),
				Colour::Material => Plan::Material(bc),
				Colour::Image => Plan::Chain(MipFilter::Box, MipSpace::Stored, compressed(PixelFormat::Bc3)),
			},
			TextureUse::Normal => Plan::Normal(compressed(if colour == Colour::Material { PixelFormat::Bc3 } else { PixelFormat::Bc5 })),
			TextureUse::Scalar => Plan::Chain(MipFilter::Box, MipSpace::Stored, compressed(PixelFormat::Bc4)),
			TextureUse::Data => Plan::Chain(MipFilter::Box, MipSpace::Stored, PixelFormat::Rgba8),
		}
	}

	/// A decoded upload's levels below its first (one RGBA8 level; others as they are) by [`Self::plan`].
	/// Each but an image file's colour is made a few rows at a time (r_object_image::generate_mips_encoded,
	/// [`normal_chain`]): the same texels as their whole chains, without holding those (a 4096² map's
	/// levels and float copies took 200-450 MB a map while its pack was made).
	fn chain(&self, mut image: r_object_image::Image, usage: TextureUse, colour: Colour, raw: bool) -> r_object_image::Image {
		if usage == TextureUse::Color && colour == Colour::Material && image.depth <= 1 && image.layers <= 1 {
			// whatever it was uploaded as: the shader squares what a material's map holds
			if image.format != r_object_image::PixelFormat::Rgba8 {
				image = r_object_image::to_rgba8(&image);
			}
			image.levels.truncate(1);
		}
		if image.format != r_object_image::PixelFormat::Rgba8 || image.levels.len() > 1 {
			return image;
		}
		match self.plan(usage, colour, raw) {
			Plan::Client => {
				r_object_image::generate_mips_client(&mut image);
				image
			}
			Plan::Chain(filter, space, format) => r_object_image::generate_mips_encoded(image, filter, space, format),
			Plan::Material(bc) => {
				let mut chain = r_object_image::MaterialChain::new(image.width, image.height, bc);
				image.levels[0].chunks_exact(image.width as usize * 4).for_each(|row| chain.push(row));
				chain.finish(image.has_alpha)
			}
			Plan::Normal(format) => normal_chain(image, format),
		}
	}
}
