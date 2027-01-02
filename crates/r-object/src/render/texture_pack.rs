//! Texture packs: the small XML assets behind `SurfaceAppearance.TexturePack`,
//! `MaterialVariant.TexturePack` and the built-in materials' textures (notes/materials.md).
//!
//! ```xml
//! <roblox>
//!   <texturepack_version>2</texturepack_version>
//!   <alphamode>2</alphamode>
//!   <tiling>1</tiling>
//!   <color>1111111111</color>
//!   <normal>...</normal>
//!   <roughness>...</roughness>
//! </roblox>
//! ```

use anyhow::{Result, bail};

/// A client cannot build a texture pack from a file in the install, even one a MeshPart can draw directly.
fn local_pack_map(uri: &str) -> bool {
	const SCHEME: &str = "rbxasset://";
	uri.trim_start().get(..SCHEME.len()).is_some_and(|scheme| scheme.eq_ignore_ascii_case(SCHEME))
}

#[doc(hidden)]
pub fn variant_unloadable(variant: &crate::scene::MaterialVariant) -> bool {
	[&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask].into_iter().flatten().any(|uri| local_pack_map(uri))
}

/// The first local source, for the part's missing-assets report.
#[doc(hidden)]
pub fn local_appearance_map(appearance: &crate::scene::SurfaceAppearance) -> Option<(&'static str, &str)> {
	[
		("ColorMap", &appearance.color_map),
		("NormalMap", &appearance.normal_map),
		("MetalnessMap", &appearance.metalness_map),
		("RoughnessMap", &appearance.roughness_map),
		("EmissiveMask", &appearance.emissive_mask),
	]
	.into_iter()
	.find_map(|(name, map)| map.as_deref().filter(|uri| local_pack_map(uri)).map(|uri| (name, uri)))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TexturePack {
	pub color: Option<String>,
	pub normal: Option<String>,
	pub metalness: Option<String>,
	pub roughness: Option<String>,
	pub emissive: Option<String>,
	pub alpha_mode: u32,
	pub tiling: u32,
	/// `<usage>`: 0 on SurfaceAppearance packs.
	pub usage: u32,
	/// Local-file stamp provenance for this pack.
	pub proof: super::resources::StampProof,
}

/// A tag's text (the tag may carry attributes: `<usage version="1">3</usage>`).
#[doc(hidden)]
pub fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
	let open = format!("<{name}");
	let mut from = 0;
	let start = loop {
		let at = text[from..].find(&open)? + from + open.len();
		match text[at..].chars().next() {
			Some('>') => break at + 1,
			Some(' ') => break text[at..].find('>')? + at + 1,
			_ => from = at,
		}
	};
	let end = text[start..].find('<')? + start;
	Some(text[start..end].trim()).filter(|value| !value.is_empty())
}

/// A map reference: asset ids become `rbxassetid://` URIs, anything else is kept as written.
fn map(text: &str, name: &str) -> Option<String> {
	let value = tag(text, name)?;
	Some(if value.bytes().all(|byte| byte.is_ascii_digit()) { format!("rbxassetid://{value}") } else { value.to_string() })
}

impl TexturePack {
	/// The URIs of the maps the pack names.
	pub fn maps(&self) -> impl Iterator<Item = &str> {
		[&self.color, &self.normal, &self.metalness, &self.roughness, &self.emissive].into_iter().filter_map(|map| map.as_deref())
	}
}

impl super::resources::Weighed for TexturePack {
	fn bytes(&self) -> u64 {
		256
	}
}

pub fn parse(bytes: &[u8]) -> Result<TexturePack> {
	let text = String::from_utf8_lossy(bytes);
	if !text.contains("<texturepack_version>") {
		bail!("not a texture pack");
	}
	Ok(TexturePack {
		color: map(&text, "color"),
		normal: map(&text, "normal"),
		metalness: map(&text, "metalness"),
		roughness: map(&text, "roughness"),
		emissive: map(&text, "emissive"),
		alpha_mode: tag(&text, "alphamode").and_then(|value| value.parse().ok()).unwrap_or(0),
		tiling: tag(&text, "tiling").and_then(|value| value.parse().ok()).unwrap_or(0),
		usage: tag(&text, "usage").and_then(|value| value.parse().ok()).unwrap_or(0),
		proof: Default::default(),
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_packs_maps_are_the_ones_it_names() {
		let pack = parse(b"<texturepack_version>2</texturepack_version><url><color>11</color><roughness>rbxassetid://12</roughness></url>").unwrap();
		assert_eq!(pack.maps().collect::<Vec<_>>(), ["rbxassetid://11", "rbxassetid://12"]);
		assert_eq!(TexturePack::default().maps().count(), 0);
	}

	#[test]
	fn parses_maps_and_fields() {
		let pack = parse(
			b"<roblox>\n  <texturepack_version>2</texturepack_version>\n  <alphamode>2</alphamode>\n  <tiling>1</tiling>\n  <color>1111111111</color>\n  <normal>123</normal>\n  <roughness>456</roughness>\n</roblox>",
		)
		.unwrap();
		assert_eq!(pack.color.as_deref(), Some("rbxassetid://1111111111"));
		assert_eq!(pack.normal.as_deref(), Some("rbxassetid://123"));
		assert_eq!(pack.metalness, None);
		assert_eq!(pack.roughness.as_deref(), Some("rbxassetid://456"));
		assert_eq!((pack.alpha_mode, pack.tiling, pack.usage), (2, 1, 0));
		assert!(parse(b"<roblox></roblox>").is_err());
		// a usage with an attribute, a normal map only
		let pack = parse(b"<roblox>\n  <texturepack_version>2</texturepack_version>\n  <usage version=\"1\">3</usage>\n  <alphamode>2</alphamode>\n  <tiling>1</tiling>\n  <normal>2222222222</normal>\n</roblox>").unwrap();
		assert_eq!((pack.usage, pack.alpha_mode, pack.tiling), (3, 2, 1));
		assert_eq!(pack.normal.as_deref(), Some("rbxassetid://2222222222"));
		assert_eq!(pack.color, None);
	}
}
