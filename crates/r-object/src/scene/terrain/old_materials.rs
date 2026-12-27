//! The terrain's textures in a place without the 2022 materials (MaterialService.Use2022Materials off, the default of a place file
//! that does not say): those the Materials guide lists under "Pre-2022 Terrain"
//! (docs https://create.roblox.com/docs/parts/materials#pre-2022-terrain), some with pictures of their own for the top, the sides and
//! the bottom. r-object loads them by asset id, as it does the 2022 ones.
//!
//! How Studio lays them on, measured in Studio 0.751 by matching pictures of each material on flat terrain and on balls against the
//! guide's (studio-public-api): they lie upright, at the tile sizes of [`PICTURES`], and a face takes the top picture where its
//! normal points up by more than 0.4, the bottom one where it points down by more than 0.6, the same in every direction round the balls,
//! within 1 degree (as with the 2022 materials: super::surface `faced`). At every
//! corner of the 4 stud grid the picture is shifted, in some materials by whole steps, and turned in others, and the three nearest
//! corners are blended. Those corners are the surface's vertices ([`super::layers`]), which lay these pictures as they do the 2022 maps
//! (mesh.wgsl `place_corner`), on slopes too, where it isn't measured. Studio's shifts stay the same when the cells are filled again;
//! r-object draws its own ones from the vertex's random byte. Where two materials meet, each stands as high as with the 2022 maps
//! ([`super::layers::stands`]; own, not measured with these).
//!
//! The colour rule, measured on flat terrain of each default material under white ambient light alone, against plates of known
//! colour in the same picture: in the material's default colour its texture shows as it is; another colour ("Terrain material will
//! shift its base color toward specified color", Terrain:SetMaterialColor) moves the texture from the default colour to the new one
//! by hue, saturation and value. In luma and two chromas (YCoCg) of the texel as a part's colour is stored (the square root of its
//! light), the luma is scaled by the ratio of the two values, the chromas by that and the ratio of the two saturations, each ratio
//! at most 2, and the chromas turn by the difference of the two hues ([`shift`]; mesh.wgsl `terrain_shifted`). The mean of 62 of 63
//! pictures (21 materials in white, dark red and dark green) is within 1 of 255 of it; CrackedLava in green clips. So any grey makes
//! every texel grey, and red Grass is pink. Studio also shows the maps a little more colourful and blurrier than they are (TERRAIN_LIFT
//! and TERRAIN_LEVELS there).
//!
//! CrackedLava glows: without any light its cracks still show, in the slot's colour ([`GLOW`]).

use std::sync::LazyLock;

use glam::Vec3;

use super::{DEFAULT_MATERIALS, Look, material_value};
use crate::scene::MaterialVariant;

/// The furthest a colour moves its material's value and saturation, as a ratio to the default colour's
const MOST: f32 = 2.0;

/// How much CrackedLava glows: a texel whose light is (r, g, b) in the map emits GLOW * (r + g + b)^0.66 times its light in the slot's
/// colour, whatever the light on it. So a dark slot dims the glow as it dims the texture, and no more. Fitted to one block without light
/// and under white ambient light (Studio 0.751) in two bright colours, the default (232, 156, 74) and (31, 63, 213): within 2.1 of 255
/// rms in both. They do not tell whether the strength goes by the map's texel or by that in the slot's colour; six darker colours, not
/// fitted, do. In (58, 39, 18), (8, 16, 53), (58, 58, 58), (58, 10, 0), (116, 78, 37) and (16, 32, 107) this rule is within 0.4 to 1.0,
/// the other one 1.4 to 6.0 off, its cracks all but black.
const GLOW: f32 = 4.12;

/// A picture's colour, normal and roughness maps (asset ids), the studs its tiles are across, how many steps a tile its shifts at the
/// grid's corners take (0: any shift) and the degrees it is turned by there at most, either way
type Picture = ([u64; 3], f32, f32, f32);

/// By default material ([`DEFAULT_MATERIALS`]): its picture on every face; or on the top and the bottom, and on the sides; or on the
/// top, the sides and the bottom.
///
/// The sizes are our own measurement, none is from a file of Roblox's. Where the shifts take whole steps, the size is the one at which
/// they fall on the steps, good to 0.05 studs (Ice's sides measure 16.79). The others come from matching the pictures alone, good to
/// 1 to 2 %. Nine of those are set to the nearest size measured the first way, in this material or another: the tops of Grass,
/// Sandstone, LeafyGrass and Asphalt, the sides of Sand, Glacier and Asphalt, and Snow and Ground.
const PICTURES: [&[Picture]; 21] = [
	&[([7_547_307_376, 7_547_336_606, 7_547_308_019], 16.84, 0.0, 90.0), ([7_547_621_556, 7_547_191_705, 7_547_622_691], 21.05, 5.0, 0.0), ([7_551_927_733, 7_547_193_357, 7_547_625_590], 9.3, 0.0, 0.0)], // Grass
	&[([7_547_309_616, 7_546_656_859, 7_547_626_537], 7.65, 0.0, 0.0)], // Slate
	&[([7_547_196_561, 7_547_337_919, 7_547_197_958], 8.42, 5.0, 0.0), ([7_547_628_584, 7_547_199_386, 7_547_310_473], 10.53, 5.0, 0.0)], // Concrete
	&[([7_547_631_333, 7_547_633_037, 7_546_657_679], 5.0, 5.0, 0.0)], // Brick
	&[([7_547_635_114, 7_547_311_493, 7_546_658_153], 16.84, 4.0, 0.0), ([7_546_658_461, 7_546_659_003, 7_546_659_187], 16.84, 0.0, 0.0)], // Sand
	&[([7_547_637_836, 7_547_639_230, 7_547_640_511], 5.0, 2.0, 0.0)], // WoodPlanks
	&[([7_546_659_890, 7_546_660_701, 7_547_643_804], 7.65, 0.0, 30.0)], // Rock
	&[([7_547_646_888, 7_551_930_815, 7_551_932_698], 18.2, 0.0, 0.0), ([7_551_937_696, 7_551_940_030, 7_551_941_712], 21.05, 0.0, 0.0), ([7_551_946_144, 7_551_948_150, 7_551_932_698], 18.2, 0.0, 0.0)], // Glacier
	&[([7_547_315_875, 7_547_201_338, 7_547_316_776], 14.04, 0.0, 0.0)], // Snow
	&[([7_547_202_858, 7_547_204_511, 7_551_954_003], 8.42, 0.0, 30.0), ([7_551_958_805, 7_551_960_790, 7_551_962_377], 14.04, 2.0, 0.0), ([7_551_967_204, 7_551_968_869, 7_551_970_693], 9.35, 10.0, 0.0)], // Sandstone
	&[([7_551_972_606, 7_552_022_188, 7_552_023_936], 14.04, 10.0, 0.0)], // Mud
	&[([7_551_975_939, 7_547_348_152, 7_551_977_581], 7.6, 0.0, 0.0)], // Basalt
	&[([7_547_348_623, 7_547_348_887, 7_547_349_016], 14.04, 0.0, 30.0)], // Ground
	&[([7_551_980_711, 7_547_320_674, 7_551_982_079], 14.9, 0.0, 30.0)], // CrackedLava
	&[([7_547_349_715, 7_547_350_415, 7_551_984_908], 16.84, 0.0, 0.0), ([7_551_989_667, 7_547_322_693, 7_547_350_597], 21.05, 0.0, 0.0)], // Asphalt
	&[([7_551_992_689, 7_547_351_364, 7_547_351_553], 18.21, 4.0, 0.0), ([7_547_648_825, 7_547_352_096, 7_547_649_793], 21.0, 0.0, 0.0)], // Cobblestone
	&[([7_547_352_634, 7_547_651_999, 7_547_652_934], 16.7, 0.0, 6.0), ([7_547_656_350, 7_547_657_495, 7_546_663_210], 16.84, 4.0, 0.0)], // Ice
	&[([7_546_663_659, 7_546_664_288, 7_546_664_614], 16.84, 0.0, 90.0), ([7_546_665_232, 7_546_666_003, 7_546_666_120], 16.84, 4.0, 0.0)], // LeafyGrass
	&[([7_546_666_647, 7_547_660_879, 7_547_661_939], 18.2, 0.0, 0.0), ([7_547_665_222, 7_547_667_170, 7_547_668_252], 21.0, 0.0, 0.0)], // Salt
	&[([7_547_206_319, 7_547_670_319, 7_547_671_387], 16.8, 0.0, 4.0), ([7_547_206_579, 7_547_674_533, 7_547_206_799], 16.84, 2.0, 0.0)], // Limestone
	&[([7_547_678_151, 7_547_207_799, 7_547_207_869], 9.15, 4.0, 0.0), ([7_547_680_765, 7_547_208_846, 7_547_682_025], 9.15, 4.0, 0.0)], // Pavement
];

/// Which of `shown` is on a face (Enum.TerrainFace's order: top, side, bottom)
fn on_face(shown: &[Picture], face: usize) -> usize {
	match (shown.len(), face) {
		(1, _) | (2, 2) => 0,
		_ => face,
	}
}

fn name(picture: usize) -> String {
	format!("\0pre-2022 terrain {picture}")
}

/// The pictures of default material `index` on its top, sides and bottom, by the name [`variant`] finds them under, and the studs
/// their tiles are across
pub fn faces(index: usize) -> [(String, f32); 3] {
	std::array::from_fn(|face| {
		let picture = on_face(PICTURES[index], face);
		(name(picture), PICTURES[index][picture].1)
	})
}

/// The pictures as MaterialVariants of their base materials, which the renderer draws them as, each with [`laid`]'s numbers
static VARIANTS: LazyLock<Vec<(MaterialVariant, [f32; 2])>> = LazyLock::new(|| {
	let shown = DEFAULT_MATERIALS.iter().zip(PICTURES).filter_map(|(material, pictures)| Some((material_value(material)?, pictures)));
	shown
		.flat_map(|(base_material, pictures)| {
			pictures.iter().enumerate().map(move |(picture, &(ids, studs_per_tile, steps, turned))| {
				let [color_map, normal_map, roughness_map] = ids.map(|id| Some(format!("rbxassetid://{id}")));
				let variant = MaterialVariant {
					name: name(picture),
					base_material,
					color_map,
					normal_map,
					metalness_map: None,
					roughness_map,
					emissive_mask: None,
					texture_pack: None,
					studs_per_tile,
					pattern: 0,
					alpha_mode: 3,
					emissive_strength: 0.0,
					emissive_tint: Vec3::ONE,
				};
				(variant, [steps, turned.to_radians()])
			})
		})
		.collect()
});

fn find(material: u32, name: &str) -> Option<&'static (MaterialVariant, [f32; 2])> {
	name.starts_with("\0pre-2022").then(|| VARIANTS.iter().find(|(variant, _)| variant.base_material == material && variant.name == name)).flatten()
}

/// The picture of base material `material` that [`faces`] calls `name`
pub fn variant(material: u32, name: &str) -> Option<&'static MaterialVariant> {
	find(material, name).map(|(variant, _)| variant)
}

/// How that picture lies at the grid's corners: the steps a tile its shifts take (0: any) and the most it is turned by, in radians
pub fn laid(material: u32, name: &str) -> Option<[f32; 2]> {
	find(material, name).map(|&(_, laid)| laid)
}

/// How much the older texture of base material `material` glows ([`GLOW`]): CrackedLava's alone
pub fn glow(material: u32) -> f32 {
	if material_value("CrackedLava") == Some(material) { GLOW } else { 0.0 }
}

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

/// How the colour `to` (sRGB) moves the texture of base material `material` from its default colour: what its luma is scaled by, and
/// what its chromas are scaled and turned by, as a cosine and a sine
pub fn shift(material: u32, to: Vec3) -> Vec3 {
	let index = DEFAULT_MATERIALS.iter().position(|name| material_value(name) == Some(material));
	let default = index.map_or(to, |index| Vec3::from(Look::default_color(index + 2).map(f32::from)) / 255.0);
	let ((hue, saturation, value), (to_hue, to_saturation, to_value)) = (hsv(default), hsv(to));
	let ratio = |to: f32, from: f32| if from > 0.0 { (to / from).min(MOST) } else { 1.0 };
	let brighter = ratio(to_value, value);
	let richer = brighter * ratio(to_saturation, saturation);
	let (sin, cos) = ((to_hue - hue) * std::f32::consts::TAU).sin_cos();
	Vec3::new(brighter, richer * cos, richer * sin)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The mean colours Studio 0.751 shows six of the materials in when their colour is the default one (of 255)
	const PLAIN: [(&str, [f32; 3]); 6] =
		[("Grass", [80.1, 84.8, 42.0]), ("Slate", [85.6, 93.4, 84.0]), ("Sand", [137.3, 121.8, 88.3]), ("Rock", [68.8, 75.1, 78.7]), ("Mud", [75.7, 67.9, 53.4]), ("Ice", [122.1, 185.7, 213.6])];

	/// What mesh.wgsl `terrain_shifted` makes of a texel (TERRAIN_LIFT is in the means already)
	fn shifted(texel: Vec3, shift: Vec3) -> Vec3 {
		let luma = (texel.x + 2.0 * texel.y + texel.z) * 0.25 * shift.x;
		let (orange, green) = ((texel.x - texel.z) * 0.5, (2.0 * texel.y - texel.x - texel.z) * 0.25);
		let (orange, green) = (orange * shift.y - green * shift.z, orange * shift.z + green * shift.y);
		Vec3::new(luma - green + orange, luma + green, luma - green - orange).clamp(Vec3::ZERO, Vec3::ONE)
	}

	/// The mean colour default material `name` is shown in when its colour is `to`
	fn shown(name: &str, to: [u8; 3]) -> [f32; 3] {
		let plain = Vec3::from(PLAIN.iter().find(|(other, _)| *other == name).unwrap().1) / 255.0;
		(shifted(plain, shift(material_value(name).unwrap(), Vec3::from(to.map(f32::from)) / 255.0)) * 255.0).to_array()
	}

	/// The means of Studio 0.751's pictures (studio-public-api, terrain-tints: MaterialService.Use2022Materials off, white ambient
	/// light alone, quality 21; each read as the colour of the SmoothPlastic plate that shows as light).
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
		for (index, name) in DEFAULT_MATERIALS.iter().enumerate() {
			let own = Vec3::from(Look::default_color(index + 2).map(f32::from)) / 255.0;
			assert!(shift(material_value(name).unwrap(), own).abs_diff_eq(Vec3::X + Vec3::Y, 1e-5), "{name}");
		}
	}

	/// Every face of every material has its picture, and only the ones with a bottom of their own show another there than on top.
	#[test]
	fn each_face_has_its_picture() {
		for (index, name) in DEFAULT_MATERIALS.iter().enumerate() {
			let material = material_value(name).unwrap();
			let [top, side, bottom] = faces(index).map(|(name, studs)| variant(material, &name).filter(|variant| variant.studs_per_tile == studs).expect("a picture").color_map.clone());
			let one = ["Slate", "Brick", "WoodPlanks", "Rock", "Snow", "Mud", "Basalt", "Ground", "CrackedLava"].contains(name);
			assert_eq!((top == side, top == bottom), (one, !["Grass", "Glacier", "Sandstone"].contains(name)), "{name}");
		}
	}
}
