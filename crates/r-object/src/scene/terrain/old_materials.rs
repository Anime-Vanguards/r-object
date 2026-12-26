//! The terrain's colours in a place without the 2022 materials (MaterialService.Use2022Materials off, the default of a place file
//! that does not say). Studio shows textures of the terrain's own there, which the Materials guide lists ("Pre-2022 Terrain") and
//! nothing here draws yet: r-object keeps the 2022 maps' pattern (super) and gives each material the mean colour Studio shows.
//!
//! The rule, measured in Studio 0.751 on flat terrain of each default material under white ambient light alone, against plates of
//! known colour in the same picture (studio-public-api): in the material's default colour its texture shows as it is; another
//! colour ("Terrain material will shift its base color toward specified color", Terrain:SetMaterialColor) moves the texture from
//! the default colour to the new one by hue, saturation and value. On sRGB values, in luma and two chromas (YCoCg), the texture's
//! luma is scaled by the ratio of the two values, its chromas by that and the ratio of the two saturations, each ratio at most 2,
//! and the chromas turn by the difference of the two hues. So any grey makes every texel grey, and red Grass is pink. The mean of
//! 62 of 63 pictures (21 materials in white, dark red and dark green) is within 1 of 255 of it; CrackedLava in green clips.

use glam::Vec3;

/// The furthest a colour moves its material's value and saturation, as a ratio to the default colour's
const MOST: f32 = 2.0;

/// By default material ([`super::DEFAULT_MATERIALS`]): the mean colour Studio shows it in without the 2022 materials, and with
/// them on in white, which is its 2022 map's own (sRGB, of 255; means of 0.7 million pixels)
const MEANS: [([f32; 3], [f32; 3]); 21] = [
	([80.1, 84.8, 42.0], [186.6, 185.7, 177.8]), // Grass
	([85.6, 93.4, 84.0], [229.8, 229.1, 230.2]), // Slate
	([114.1, 112.1, 103.3], [217.5, 218.3, 217.5]), // Concrete
	([123.0, 86.6, 67.7], [219.6, 202.9, 191.9]), // Brick
	([137.3, 121.8, 88.3], [211.2, 208.7, 201.8]), // Sand
	([127.4, 102.6, 66.1], [198.7, 199.2, 197.4]), // WoodPlanks
	([68.8, 75.1, 78.7], [199.1, 198.4, 196.7]), // Rock
	([161.6, 184.1, 215.0], [218.1, 222.4, 223.2]), // Glacier
	([178.9, 184.4, 207.3], [235.2, 236.1, 236.7]), // Snow
	([119.7, 80.9, 61.2], [237.0, 228.1, 223.4]), // Sandstone
	([75.7, 67.9, 53.4], [182.6, 181.4, 182.1]), // Mud
	([41.1, 40.6, 35.7], [148.3, 148.6, 146.7]), // Basalt
	([73.7, 68.9, 44.0], [154.5, 154.0, 148.7]), // Ground
	([58.0, 26.0, 19.8], [63.3, 65.4, 68.5]), // CrackedLava
	([102.1, 106.6, 93.3], [220.9, 220.9, 221.4]), // Asphalt
	([96.2, 89.1, 60.8], [209.2, 209.5, 210.1]), // Cobblestone
	([122.1, 185.7, 213.6], [229.2, 233.7, 236.8]), // Ice
	([81.3, 83.1, 40.6], [170.5, 164.3, 160.2]), // LeafyGrass
	([189.3, 189.1, 187.8], [246.1, 246.2, 246.5]), // Salt
	([211.0, 183.1, 139.1], [246.9, 244.8, 239.6]), // Limestone
	([86.7, 91.2, 78.0], [205.2, 205.2, 205.7]), // Pavement
];

/// Hue in turns, saturation and value
fn hsv(color: Vec3) -> (f32, f32, f32) {
	let (value, low) = (color.max_element(), color.min_element());
	let range = value - low;
	if range <= 0.0 {
		return (0.0, 0.0, value);
	}
	let sixth = if value == color.x {
		(color.y - color.z) / range
	} else if value == color.y {
		(color.z - color.x) / range + 2.0
	} else {
		(color.x - color.y) / range + 4.0
	};
	(sixth / 6.0, range / value, value)
}

/// A colour of a material's texture as the terrain shows it when the material's colour is `to` in place of `default` (all sRGB)
fn shifted(texture: Vec3, default: Vec3, to: Vec3) -> Vec3 {
	let ((hue, saturation, value), (to_hue, to_saturation, to_value)) = (hsv(default), hsv(to));
	let ratio = |to: f32, from: f32| if from > 0.0 { (to / from).min(MOST) } else { 1.0 };
	let brighter = ratio(to_value, value);
	let richer = brighter * ratio(to_saturation, saturation);
	let (sin, cos) = ((to_hue - hue) * std::f32::consts::TAU).sin_cos();
	let (orange, green) = ((texture.x - texture.z) * 0.5, (2.0 * texture.y - texture.x - texture.z) * 0.25);
	let luma = (texture.x + 2.0 * texture.y + texture.z) * 0.25 * brighter;
	let (orange, green) = (richer * (orange * cos - green * sin), richer * (orange * sin + green * cos));
	Vec3::new(luma - green + orange, luma + green, luma - green - orange).clamp(Vec3::ZERO, Vec3::ONE)
}

/// The tint that gives default material `index`'s 2022 map the mean colour Studio shows for it in the colour `to`. A channel is
/// above 1 where the map is darker than that. (r-object decodes a colour as its square, so a ratio of two is a tint.)
pub fn tint(index: usize, default: [u8; 3], to: [u8; 3]) -> Vec3 {
	let srgb = |color: [u8; 3]| Vec3::from(color.map(f32::from)) / 255.0;
	let (shown, map) = MEANS[index];
	shifted(Vec3::from(shown) / 255.0, srgb(default), srgb(to)) / (Vec3::from(map) / 255.0)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::terrain::{DEFAULT_MATERIALS, Look};

	/// The mean colour the terrain shows default material `name` in when its colour is `to` (sRGB, of 255)
	fn shown(name: &str, to: [u8; 3]) -> [f32; 3] {
		let index = DEFAULT_MATERIALS.iter().position(|own| *own == name).unwrap();
		(tint(index, Look::default_color(index + 2), to) * Vec3::from(MEANS[index].1)).to_array()
	}

	/// The means of Studio 0.751's pictures (studio-public-api, terrain-tints: MaterialService.Use2022Materials off, white ambient
	/// light alone, quality 21; each read as the colour of the SmoothPlastic plate that shows as light). None of them is in
	/// [`MEANS`], which holds the materials in their default colours.
	#[test]
	fn a_material_color_shifts_the_older_materials_as_in_studio() {
		let measured: [(&str, [u8; 3], [f32; 3]); 26] = [
			("Grass", [0, 0, 0], [0.0, 0.0, 0.0]),
			("Grass", [64, 64, 64], [36.7, 36.7, 36.7]),
			("Grass", [128, 128, 128], [73.5, 73.5, 73.5]),
			("Grass", [192, 192, 192], [110.3, 110.3, 110.3]),
			("Grass", [255, 255, 255], [146.0, 146.0, 146.0]),
			("Grass", [128, 0, 0], [137.0, 40.2, 76.6]),
			("Grass", [0, 128, 0], [44.5, 116.3, 16.8]),
			("Grass", [255, 128, 128], [208.3, 113.1, 149.1]),
			("Grass", [53, 64, 32], [40.1, 42.9, 20.9]),
			("Grass", [212, 254, 126], [160.4, 169.6, 84.2]),
			("Grass", [255, 255, 0], [213.8, 164.7, 40.2]),
			("Slate", [255, 255, 255], [178.1, 178.1, 178.1]),
			("Slate", [128, 0, 0], [99.4, 81.2, 97.1]),
			("Slate", [0, 128, 0], [91.3, 95.1, 77.7]),
			("Sand", [255, 255, 255], [208.7, 208.7, 208.7]),
			("Sand", [128, 0, 0], [165.5, 83.5, 87.0]),
			("Sand", [0, 128, 0], [59.1, 149.5, 61.5]),
			("Rock", [255, 255, 255], [149.0, 149.0, 149.0]),
			("Rock", [128, 0, 0], [101.3, 80.5, 81.0]),
			("Rock", [0, 128, 0], [73.9, 97.3, 74.9]),
			("Mud", [255, 255, 255], [132.5, 132.5, 132.5]),
			("Mud", [128, 0, 0], [189.4, 117.9, 104.2]),
			("Mud", [0, 128, 0], [79.3, 176.6, 96.9]),
			("Ice", [255, 255, 255], [201.0, 201.0, 201.0]),
			("Ice", [128, 0, 0], [174.0, 74.3, 81.2]),
			("Ice", [0, 128, 0], [47.6, 154.4, 47.7]),
		];
		let off: Vec<_> = measured.iter().map(|(name, to, studio)| (name, to, shown(name, *to), studio)).filter(|(.., ours, studio)| !Vec3::from(*ours).abs_diff_eq(Vec3::from(**studio), 1.5)).collect();
		assert!(off.is_empty(), "{off:?}");
	}

	/// A material in its default colour shows its texture as it is, whichever it is.
	#[test]
	fn the_default_colours_leave_the_older_materials_as_they_are() {
		for (index, (name, (own, _))) in DEFAULT_MATERIALS.iter().zip(MEANS).enumerate() {
			let ours = shown(name, Look::default_color(index + 2));
			assert!(Vec3::from(ours).abs_diff_eq(Vec3::from(own), 0.01), "{name}: {ours:?}, Studio {own:?}");
		}
	}
}
