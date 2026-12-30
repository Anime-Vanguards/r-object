/// The asset a texture key draws: an EmissiveMask's ([`mask_key`]), a material's colour map's ([`material_key`], [`super::super::texels::color_key`]), a Decal's, Texture's
/// or mesh's image's ([`image_key`]), a material's roughness map's ([`rough_key`], which reads the normal and the metalness map too) or a Pixelated
/// map's ([`raw_key`]), CrackedLava's colour map for its glow ([`super::super::texels::lava_key`], which reads the roughness map too), else the
/// key itself.
#[doc(hidden)]
pub fn key_source(key: &str) -> &str {
	let key = key.strip_prefix(super::super::texels::RAW_PREFIX).unwrap_or(key);
	if let Some((_, roughness)) = super::super::texels::rough_maps(key) {
		return roughness;
	}
	if let Some((color, _)) = super::super::texels::lava_maps(key) {
		return color;
	}
	let key = [super::super::texels::MASK_PREFIX, super::super::texels::MATERIAL_PREFIX, super::super::texels::IMAGE_PREFIX].into_iter().find_map(|prefix| key.strip_prefix(prefix)).unwrap_or(key);
	super::super::texels::older_map(key).1
}
