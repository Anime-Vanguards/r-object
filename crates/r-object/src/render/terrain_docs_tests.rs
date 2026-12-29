//! What Roblox's documentation states about the materials of a Terrain, as pictures: TerrainDetail and MaterialVariant
//! (reference/engine/classes), the guides parts/custom-terrain-materials and parts/materials, and Terrain's water. The pages are those of
//! create.roblox.com/docs, from github.com/Roblox/creator-docs at 998990ac.

use glam::{IVec3, Vec3};
use rbx_dom_weak::types::{Color3, Content, ContentId, Enum, Variant};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::camera::CameraSpec;
use super::docs_material_tests::Bench;
use super::documented_tests::Studio;
use super::{Background, ViewRequest};
use crate::scene::extract::extract;
use crate::scene::load::Document;
use crate::scene::terrain::{CHUNK, Cell, SlotEntry, VOXELS, Voxels};
use crate::scene::{Environment, Scene};

#[path = "terrain_borders_tests.rs"]
mod borders;

const SIDE: usize = 160;
const GRASS: u32 = 1280;
/// (a block of it has flat faces: Rock's are jagged)
const SAND: u32 = 1296;
const GRASS_SLOT: u8 = 2;
const CRACKED_LAVA: u32 = 804;
const LAVA_SLOT: u8 = 15;
/// The colour map of the CrackedLava before the 2022 materials (the Materials guide's "Pre-2022 Terrain")
const LAVA_MAP: &str = "7551980711";
/// The slot of a custom material the tests set.
const SLOT: u8 = 40;

/// A block of `slot`, `cells` cells (4 studs) a side, its lowest corner at the world's middle.
fn block(slot: u8, cells: IVec3) -> Voxels {
	let mut voxels = Voxels::default();
	for x in 0..cells.x {
		for y in 0..cells.y {
			for z in 0..cells.z {
				voxels.set(IVec3::new(x, y, z), Cell { slot, solid: 255, liquid: 0 });
			}
		}
	}
	voxels
}

/// A block of a custom material: `variant` on `base`, white.
fn custom(variant: &str, base: u32, color: [u8; 3]) -> Voxels {
	let mut voxels = block(SLOT, IVec3::splat(6));
	voxels.slots.push(SlotEntry { slot: SLOT, base, color, cleared: false, variant: variant.into() });
	voxels
}

/// A place with the 2022 materials, of `voxels`, whose MaterialService has `properties` and holds `variants`, lit by `light` alone.
fn place(voxels: &Voxels, terrain: &[(&str, Variant)], properties: &[(&str, Variant)], variants: Vec<InstanceBuilder>, light: impl FnOnce(&mut Environment)) -> Scene {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
	dom.insert(workspace, terrain.iter().fold(InstanceBuilder::new("Terrain").with_property(VOXELS, Variant::BinaryString(voxels.encode().into())), |terrain, (name, value)| terrain.with_property(*name, value.clone())));
	let service = dom.insert(root, properties.iter().fold(InstanceBuilder::new("MaterialService").with_property("Use2022Materials", true), |service, (name, value)| service.with_property(*name, value.clone())));
	for variant in variants {
		dom.insert(service, variant);
	}
	let mut scene = extract(&Document::new(dom));
	let environment = &mut scene.environment;
	environment.ambient = Vec3::ZERO;
	environment.outdoor_ambient = Vec3::ZERO;
	environment.brightness = 0.0;
	environment.environment_diffuse_scale = 0.0;
	environment.environment_specular_scale = 0.0;
	light(environment);
	scene
}

fn daylight(environment: &mut Environment) {
	environment.ambient = Vec3::splat(0.6);
}

fn shot(studio: &Studio, scene: &Scene, eye: Vec3, target: Vec3, fov: f32) -> Vec<[i32; 3]> {
	drawn(&studio.renderer, scene, eye, target, fov)
}

fn drawn(renderer: &super::Renderer, scene: &Scene, eye: Vec3, target: Vec3, fov: f32) -> Vec<[i32; 3]> {
	let request = ViewRequest { width: SIDE as u32, height: SIDE as u32, camera: CameraSpec::LookAt { eye: eye.into(), target: target.into(), fov }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = renderer.render(scene, std::slice::from_ref(&request)).unwrap();
	images[0].rgba.as_chunks::<4>().0.iter().map(|pixel| [pixel[0] as i32, pixel[1] as i32, pixel[2] as i32]).collect()
}

/// The middle of a [`block`] of 6 cells, whose faces are 14 studs from it: half a cell past its cells.
const MIDDLE: Vec3 = Vec3::splat(12.0);

/// What the middle of each side of a [`block`] shows: up, four sides, down.
fn faces(studio: &Studio, scene: &Scene) -> [[i32; 3]; 6] {
	[Vec3::Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::NEG_Y].map(|side| shot(studio, scene, MIDDLE + (side + Vec3::splat(0.001)) * 100.0, MIDDLE, 4.0)[SIDE * SIDE / 2 + SIDE / 2])
}

/// The block's top, seen from straight above, `studs` studs across.
fn top(studio: &Studio, scene: &Scene, studs: f32) -> Vec<[i32; 3]> {
	let top = Vec3::new(12.0, 26.0, 12.0);
	shot(studio, scene, top + Vec3::new(0.0, 200.0, 0.02), top, 2.0 * (studs * 0.5 / 200.0).atan().to_degrees())
}

fn average(pixels: &[[i32; 3]]) -> [i32; 3] {
	[0, 1, 2].map(|channel| pixels.iter().map(|pixel| pixel[channel]).sum::<i32>() / pixels.len() as i32)
}

/// Which of red, green and blue a colour is, if it is one.
fn hue([r, g, b]: [i32; 3]) -> &'static str {
	match (r > 60, g > 60, b > 60) {
		(true, false, false) => "red",
		(false, true, false) => "green",
		(false, false, true) => "blue",
		(true, true, true) => "white",
		(false, false, false) => "black",
		_ => "mixed",
	}
}

fn variant(name: &str, base: u32) -> InstanceBuilder {
	InstanceBuilder::new("MaterialVariant").with_name(name).with_property("BaseMaterial", Enum::from_u32(base))
}

fn detail(face: u32) -> InstanceBuilder {
	InstanceBuilder::new("TerrainDetail").with_property("Face", Enum::from_u32(face))
}

struct Colors {
	red: ContentId,
	green: ContentId,
	blue: ContentId,
	white: ContentId,
}

fn colors(studio: &Studio) -> Colors {
	Colors { red: studio.flat("red.dds", [255, 0, 0, 255]), green: studio.flat("green.dds", [0, 255, 0, 255]), blue: studio.flat("blue.dds", [0, 0, 255, 255]), white: studio.flat("white.dds", [255; 4]) }
}

fn content(id: &ContentId) -> Content {
	Content::from_uri(id.as_str())
}

/// TerrainDetail: "Terrain renders with different textures for it's top(+y), bottom(-y), and side(horizontal to y axis) faces.", "At most 3
/// TerrainDetail objects can be added to MaterialVariant, one for each face."; TerrainDetail.Face "The face this TerrainDetail overrides.";
/// TerrainDetail.ColorMap and TerrainDetail.ColorMapContent "Determines the color of the surface."
#[test]
fn terrain_details_color_the_top_the_sides_and_the_bottom() {
	let studio = Studio::without_an_install("terrain-details");
	let colors = colors(&studio);
	for with_content in [false, true] {
		let detail = |face: u32, map: &ContentId| if with_content { detail(face).with_property("ColorMapContent", content(map)) } else { detail(face).with_property("ColorMap", map.clone()) };
		let material = variant("Layers", SAND).with_property("ColorMap", colors.white.clone()).with_child(detail(0, &colors.red)).with_child(detail(1, &colors.green)).with_child(detail(2, &colors.blue));
		let scene = place(&custom("Layers", SAND, [255; 3]), &[], &[], vec![material], daylight);
		assert_eq!(faces(&studio, &scene).map(hue), ["red", "green", "green", "green", "green", "blue"], "top, sides, bottom");
	}
}

/// TerrainDetail: "TerrainDetail overrides the terrain appearance of a certain face.": the faces without one keep the variant's. "When more
/// than one TerrainDetail objects with the same face exist under a MaterialVariant, only one of them works."
#[test]
fn a_terrain_detail_overrides_its_face_alone() {
	let studio = Studio::without_an_install("terrain-detail-one");
	let colors = colors(&studio);
	let material = variant("Cap", SAND).with_property("ColorMap", colors.green.clone()).with_child(detail(0).with_property("ColorMap", colors.red.clone()));
	let scene = place(&custom("Cap", SAND, [255; 3]), &[], &[], vec![material], daylight);
	assert_eq!(faces(&studio, &scene).map(hue), ["red", "green", "green", "green", "green", "green"]);
	let twice = variant("Cap", SAND).with_property("ColorMap", colors.white.clone()).with_child(detail(0).with_property("ColorMap", colors.red.clone())).with_child(detail(0).with_property("ColorMap", colors.blue.clone()));
	let shown = hue(faces(&studio, &place(&custom("Cap", SAND, [255; 3]), &[], &[], vec![twice], daylight))[0]);
	assert!(shown == "red" || shown == "blue", "one of the two: {shown}");
}

/// TerrainDetail: "If a MaterialVariant has no TerrainDetail children, all faces are rendered as MaterialVariant specified."
#[test]
fn a_variant_without_details_is_on_every_face() {
	let studio = Studio::without_an_install("terrain-variant");
	let colors = colors(&studio);
	let scene = place(&custom("Plain", SAND, [255; 3]), &[], &[], vec![variant("Plain", SAND).with_property("ColorMap", colors.green.clone())], daylight);
	assert_eq!(faces(&studio, &scene).map(hue), ["green"; 6]);
}

/// Custom terrain materials: "You can choose a Material Variant to apply custom textures, or adjust the Color to tint the material."
#[test]
fn a_custom_materials_color_tints_its_variant() {
	let studio = Studio::without_an_install("terrain-variant-tint");
	let white = colors(&studio).white;
	for (color, want) in [([255, 0, 0], "red"), ([0, 0, 255], "blue"), ([255, 255, 255], "white")] {
		for material in [Some("Tinted"), None] {
			let scene = place(&custom(material.unwrap_or(""), SAND, color), &[], &[], vec![variant("Tinted", SAND).with_property("ColorMap", white.clone())], daylight);
			assert_eq!(hue(faces(&studio, &scene)[0]), want, "{color:?} on {material:?}");
		}
	}
}

/// Custom terrain materials: "To create a custom material, call SetMaterialSlot() with a free slot, a base material, the name of a
/// MaterialVariant in MaterialService whose BaseMaterial matches or an empty string": one of another base material is not it.
#[test]
fn a_custom_materials_variant_is_one_of_its_base_material() {
	let studio = Studio::without_an_install("terrain-variant-base");
	let colors = colors(&studio);
	let variants = || vec![variant("Same", GRASS).with_property("ColorMap", colors.red.clone()), variant("Same", SAND).with_property("ColorMap", colors.green.clone())];
	for (base, want) in [(GRASS, "red"), (SAND, "green"), (1328, "white")] {
		let scene = place(&custom("Same", base, [255; 3]), &[], &[], variants(), daylight);
		assert_eq!(hue(faces(&studio, &scene)[0]), want, "on base material {base}");
	}
}

/// Custom terrain materials: "If you delete a MaterialVariant that a slot uses, the slot keeps its base material and tint but loses the
/// variant."
#[test]
fn a_slot_whose_variant_is_gone_keeps_its_tint() {
	let studio = Studio::without_an_install("terrain-variant-gone");
	let map = colors(&studio).green;
	let shown = |variants: Vec<InstanceBuilder>, name: &str| faces(&studio, &place(&custom(name, SAND, [255, 0, 0]), &[], &[], variants, daylight));
	let gone = shown(Vec::new(), "Mossy");
	assert_eq!(gone.map(hue), ["red"; 6]);
	assert_eq!(gone, shown(Vec::new(), ""), "as a slot that has none");
	assert_ne!(gone, shown(vec![variant("Mossy", SAND).with_property("ColorMap", map)], "Mossy"), "and not as with it");
}

/// Materials: "Material overrides apply one custom material to every instance of a base material in a place, including terrain that uses that
/// base material."
#[test]
fn a_material_override_is_on_the_terrain_too() {
	let studio = Studio::without_an_install("terrain-override");
	let colors = colors(&studio);
	let scene = |slot: u8| place(&block(slot, IVec3::splat(6)), &[], &[("GrassName", "Lawn".into())], vec![variant("Lawn", GRASS).with_property("ColorMap", colors.red.clone())], daylight);
	assert_eq!(faces(&studio, &scene(GRASS_SLOT)).map(hue), ["red"; 6], "Grass");
	assert_ne!(hue(faces(&studio, &scene(8))[0]), "red", "Rock is not overridden");
}

/// The top of a block of a variant with a TerrainDetail there of these properties.
fn topped(properties: &[(&str, Variant)], light: impl FnOnce(&mut Environment)) -> Scene {
	let top = properties.iter().fold(detail(0), |detail, (name, value)| detail.with_property(*name, value.clone()));
	place(&custom("Top", SAND, [255; 3]), &[], &[], vec![variant("Top", SAND).with_child(top)], light)
}

/// A picture of `size` by `size` pixels, `left` in its left half and `right` in its right.
fn halves(studio: &Studio, name: &str, left: [u8; 4], right: [u8; 4]) -> ContentId {
	let size = 16;
	let pixels: Vec<[u8; 4]> = (0..size * size).map(|index| if index % size < size / 2 { left } else { right }).collect();
	studio.image(name, size, &pixels)
}

/// Where a triangle's corners lay a map differently, each corner's texel takes the material's colour by the map's alpha before the three are
/// mixed. So a map painted in the colour beforehand draws the same bumpy ground as one that leaves the tint to its alpha. Roblox's own Pavement
/// shows the order (studio-automation sim-53d9d2c, terrain-Pavement at 0.544 of the stored colour): its joints, dark and hardly tinted, over
/// its stones, light and tinted, in even shares, come out at 0.933 of the mix that is tinted last (1,961 pixels), where this order alone gives 0.918.
#[test]
fn a_masks_tint_comes_before_the_corners_mix() {
	const WIDTH: usize = 64;
	let (masked, painted) = ("7000100", "7000101");
	// (dark stripes that the colour leaves alone between light ones that take it. A map is sRGB and a colour's light its square, so 82, 120 and
	// 191 have the light of 237 times that of the colour 80, 120 and 200)
	let stripes = |light: [u8; 4], dark: [u8; 4]| (0..WIDTH * WIDTH).map(|index| if index % WIDTH < WIDTH / 2 { dark } else { light }).collect::<Vec<_>>();
	let images = [(masked, stripes([237, 237, 237, 255], [128, 128, 128, 0])), (painted, stripes([82, 120, 191, 255], [128, 128, 128, 255]))];
	let bench = Bench::new(&images.map(|(id, pixels)| (id.to_string(), pixels)), &[]);
	let ground = |map: &str, alpha_mode: u32, color: [u8; 3]| {
		let mut voxels = Voxels::default();
		voxels.slots.push(SlotEntry { slot: SLOT, base: SAND, color, cleared: false, variant: "Stripes".into() });
		// (steps of a cell, two cells wide: tops and slopes of all four ways within a triangle or two)
		for (x, z) in (0..8).flat_map(|x| (0..8).map(move |z| (x, z))) {
			for y in 0..=4 + (x / 2 + z / 2) % 2 {
				voxels.set(IVec3::new(x, y, z), Cell { slot: SLOT, solid: 255, liquid: 0 });
			}
		}
		let material = variant("Stripes", SAND).with_property("ColorMap", ContentId::from(format!("rbxassetid://{map}"))).with_property("StudsPerTile", 8.0f32).with_property("AlphaMode", Enum::from_u32(alpha_mode));
		let middle = Vec3::new(16.0, 24.0, 16.0);
		drawn(&bench.renderer, &place(&voxels, &[], &[], vec![material], daylight), middle + Vec3::new(60.0, 160.0, 80.0), middle, 7.0)
	};
	let (tinted, ready) = (ground(masked, 2, [80, 120, 200]), ground(painted, 3, [255; 3]));
	let off: Vec<i32> = tinted.iter().zip(&ready).map(|(a, b)| (0..3).map(|channel| (a[channel] - b[channel]).abs()).max().unwrap()).collect();
	let alike = off.iter().filter(|&&off| off <= 3).count();
	// (a texel's width between two stripes is mixed by the card before any tint, in both orders. Tinted after the mix, half the picture has a
	// light and a dark stripe over each other in another colour)
	assert!(alike * 100 >= off.len() * 80, "{alike} of {} pixels alike, {} the furthest", off.len(), off.iter().max().unwrap());
}

mod mapped_reflections;
mod projection;

/// How many times the middle row turns from dark to light and back.
fn edges(pixels: &[[i32; 3]]) -> usize {
	let row: Vec<bool> = pixels[SIDE * (SIDE / 2)..SIDE * (SIDE / 2 + 1)].iter().map(|pixel| pixel[0] > 60).collect();
	let column: Vec<bool> = (0..SIDE).map(|y| pixels[y * SIDE + SIDE / 2][0] > 60).collect();
	[row, column].iter().map(|line| line.windows(2).filter(|pair| pair[0] != pair[1]).count()).max().unwrap()
}

/// TerrainDetail.StudsPerTile: "Determines the scale of textures. Larger values for this property will lead to the textures appearing
/// larger, and repeating less frequently."
#[test]
fn a_terrain_details_tiles_are_studs_per_tile_across() {
	let studio = Studio::without_an_install("terrain-studs-per-tile");
	let map = halves(&studio, "stripes.dds", [0, 0, 0, 255], [255; 4]);
	for (studs, want) in [(2.0f32, 16), (4.0, 8), (8.0, 4)] {
		let scene = topped(&[("ColorMap", map.clone().into()), ("StudsPerTile", studs.into())], daylight);
		let got = edges(&top(&studio, &scene, 16.0));
		assert!(got.abs_diff(want) <= 1, "{studs} studs a tile: {got} edges over 16 studs, not {want}");
	}
}

/// How much of a picture of a TerrainDetail's top, 4 tiles across, differs from itself one tile on, with this MaterialPattern. The tile
/// is dark with a bright corner. No Roblox install is read: the Organic pattern tiles by r-object's own noise (render::organic_noise).
fn apart_a_tile_on(name: &str, pattern: u32) -> f32 {
	let studio = Studio::without_an_install(name);
	let pixels: Vec<[u8; 4]> = (0..256).map(|index| if index % 16 < 6 && index / 16 < 6 { [255; 4] } else { [0, 0, 0, 255] }).collect();
	let map = studio.image("corner.dds", 16, &pixels);
	let picture = top(&studio, &topped(&[("ColorMap", map.into()), ("StudsPerTile", 4.0f32.into()), ("MaterialPattern", Enum::from_u32(pattern).into())], daylight), 16.0);
	// (a tile is 40 pixels)
	let moved = (0..SIDE * (SIDE - 40)).filter(|index| (picture[*index][0] - picture[index + SIDE * 40][0]).abs() > 60).count();
	moved as f32 / (SIDE * (SIDE - 40)) as f32
}

/// TerrainDetail.MaterialPattern: "Determines texture tiling method.": Regular repeats its tile, Organic does not.
#[test]
fn a_terrain_details_pattern_repeats_or_not() {
	let (regular, organic) = (apart_a_tile_on("terrain-pattern-regular", 0), apart_a_tile_on("terrain-pattern-organic", 1));
	assert!(regular < 0.02, "Regular: a tile on, the same: {regular}");
	assert!(organic > 0.05, "Organic: not: {organic}");
}

/// The top of a block in the dark with a white TerrainDetail there whose emissive mask is black on its left and white on its right; its
/// darkest and lightest pixel.
fn glowing(studio: &Studio, properties: &[(&str, Variant)]) -> [[i32; 3]; 2] {
	let mask = halves(studio, "mask.dds", [0, 0, 0, 255], [255; 4]);
	let mut all: Vec<(&str, Variant)> = vec![("EmissiveMaskContent", content(&mask).into()), ("StudsPerTile", 8.0f32.into())];
	all.extend(properties.iter().cloned());
	let pixels = top(studio, &topped(&all, |_| {}), 16.0);
	let sum = |pixel: &&[i32; 3]| pixel.iter().sum::<i32>();
	[*pixels.iter().min_by_key(sum).unwrap(), *pixels.iter().max_by_key(sum).unwrap()]
}

/// TerrainDetail.EmissiveMaskContent: "An emissive mask is a grayscale image where black pixels correspond to no emissivity, and white
/// pixels correspond to full emissivity."; TerrainDetail.EmissiveStrength: "This value is a multiplier to control how strong the emissive
/// contribution is across the surface."
#[test]
fn a_terrain_detail_glows_where_its_mask_is_white() {
	let studio = Studio::without_an_install("terrain-emissive");
	let white = ("ColorMap", Variant::from(colors(&studio).white));
	let glow = |strength: f32| glowing(&studio, &[white.clone(), ("EmissiveStrength", strength.into())]);
	let levels = [0.0f32, 0.1, 0.3, 1.0].map(|strength| {
		let [dark, light] = glow(strength);
		assert!(dark.iter().all(|&channel| channel < 8), "black in the mask: no glow at {strength}: {dark:?}");
		light[0]
	});
	assert!(levels[0] < 8 && levels.windows(2).all(|pair| pair[1] > pair[0] + 10), "white in the mask glows by the strength: {levels:?}");
}

/// TerrainDetail.EmissiveTint: "Determines the tinting color for emissive contribution.", "This value is an RGB color for tinting emissive
/// contribution."
#[test]
fn a_terrain_details_glow_is_tinted() {
	let studio = Studio::without_an_install("terrain-emissive-tint");
	let white = ("ColorMap", Variant::from(colors(&studio).white));
	for (tint, want) in [(Color3::new(1.0, 0.0, 0.0), "red"), (Color3::new(0.0, 0.0, 1.0), "blue"), (Color3::new(1.0, 1.0, 1.0), "white"), (Color3::new(0.0, 0.0, 0.0), "black")] {
		let [_, light] = glowing(&studio, &[white.clone(), ("EmissiveStrength", 1.0f32.into()), ("EmissiveTint", tint.into())]);
		assert_eq!(hue(light), want, "{tint:?}: {light:?}");
	}
}

/// TerrainDetail.EmissiveStrength: "If the final contribution of emissives goes beyond supported dynamic range, it will get clamped; this
/// could result in emissive contribution appearing all white when using large emissive strength values.", "Since this value is a multiplier,
/// the maximum value to prevent clamping depends on all of the other contributing values, including EmissiveTint, ColorMap and combined
/// lighting contribution."
#[test]
fn a_strong_glow_is_clamped_to_white() {
	let studio = Studio::without_an_install("terrain-emissive-clamp");
	let map = studio.flat("pale.dds", [255, 190, 160, 255]);
	let glow = |strength: f32, tint: f32| glowing(&studio, &[("ColorMap", map.clone().into()), ("EmissiveStrength", strength.into()), ("EmissiveTint", Color3::new(tint, tint, tint).into())])[1];
	let weak = glow(0.3, 1.0);
	assert!(weak[0] > weak[2] + 10 && weak[0] < 250, "a weak glow keeps its colour: {weak:?}");
	let strong = glow(1000.0, 1.0);
	assert!(strong.iter().all(|&channel| channel >= 250), "a strong one is all white: {strong:?}");
	let faint = glow(10.0, 0.1);
	assert!(faint.iter().min() < glow(10.0, 1.0).iter().min(), "a darker tint is clamped later: {faint:?}");
}

/// A sky and a sun over the terrain, its reflections at this EnvironmentSpecularScale.
fn outdoors(specular: f32) -> impl FnOnce(&mut Environment) {
	move |environment| {
		*environment = Environment { environment_specular_scale: specular, environment_diffuse_scale: 1.0, ..Environment::default() };
		environment.ambient = Vec3::ZERO;
		environment.outdoor_ambient = Vec3::ZERO;
	}
}

/// TerrainDetail.MetalnessMap and TerrainDetail.MetalnessMapContent: "A metalness map is a grayscale image where black pixels correspond to
/// non-metals and white pixels correspond to metals.", "Metals only reflect light the same color as the metal, and they reflect much more
/// light than non-metals."
#[test]
fn a_metal_terrain_detail_reflects_in_its_own_color() {
	let studio = Studio::without_an_install("terrain-metalness");
	let colors = colors(&studio);
	let smooth = studio.flat("smooth.dds", [0, 0, 0, 255]);
	let black = studio.flat("black.dds", [0, 0, 0, 255]);
	for name in ["MetalnessMap", "MetalnessMapContent"] {
		// the terrain under a sky, lit by nothing but its reflections
		let shown = |map: &ContentId| {
			let map: Variant = if name == "MetalnessMap" { map.clone().into() } else { content(map).into() };
			let sky = |environment: &mut Environment| {
				outdoors(1.0)(environment);
				(environment.environment_diffuse_scale, environment.brightness) = (0.0, 0.0);
			};
			average(&top(&studio, &topped(&[("ColorMap", colors.red.clone().into()), ("RoughnessMap", smooth.clone().into()), (name, map)], sky), 8.0))
		};
		let (metal, other) = (shown(&colors.white), shown(&black));
		assert!(metal[0] > 40 && metal[1] < 12 && metal[2] < 12, "{name}: a red metal reflects red alone: {metal:?}");
		assert!(metal[0] > 2 * other[0], "{name}: and much more than what is no metal: {metal:?}, {other:?}");
	}
}

/// TerrainDetail.MetalnessMap and TerrainDetail.MetalnessMapContent: "When Lighting.EnvironmentSpecularScale is 0, metalness has no
/// effect."
#[test]
fn metalness_does_nothing_without_environment_reflections() {
	let studio = Studio::without_an_install("terrain-metalness-off");
	let colors = colors(&studio);
	let black = studio.flat("black.dds", [0, 0, 0, 255]);
	for name in ["MetalnessMap", "MetalnessMapContent"] {
		let shown = |map: &ContentId, specular: f32| {
			let map: Variant = if name == "MetalnessMap" { map.clone().into() } else { content(map).into() };
			average(&top(&studio, &topped(&[("ColorMap", colors.red.clone().into()), (name, map)], outdoors(specular)), 8.0))
		};
		let apart = |specular: f32| {
			let (metal, other) = (shown(&colors.white, specular), shown(&black, specular));
			[0, 1, 2].map(|channel: usize| (metal[channel] - other[channel]).abs()).into_iter().max().unwrap()
		};
		assert!(apart(0.0) <= 2, "{name} at 0: {}", apart(0.0));
		assert!(apart(1.0) > 5, "{name} at 1: {}", apart(1.0));
	}
}

/// How bright the sun's reflection on the top is at its brightest over the top's least bright pixel, and the share of the picture at least
/// half as bright as that.
fn highlight(studio: &Studio, name: &str, roughness: u8) -> [f32; 2] {
	let map = studio.flat("roughness.dds", [roughness, roughness, roughness, 255]);
	let black = studio.flat("ground.dds", [10, 10, 10, 255]);
	let map: Variant = if name == "RoughnessMap" { map.into() } else { content(&map).into() };
	let scene = topped(&[("ColorMap", black.into()), (name, map)], |environment| {
		environment.brightness = 3.0;
		(environment.clock_time, environment.geographic_latitude) = (12.0, 0.0);
	});
	let top = Vec3::new(12.0, 26.0, 12.0);
	// (7.6 studs to each side: the top is level for 8, and then goes down to the sides, which have the material's own white)
	let pixels = shot(studio, &scene, top + Vec3::new(0.0, 9.0, 0.02), top, 80.0);
	let levels: Vec<i32> = pixels.iter().map(|pixel| pixel[1]).collect();
	let (low, high) = (*levels.iter().min().unwrap(), *levels.iter().max().unwrap());
	let half = levels.iter().filter(|&&level| (level - low) * 2 >= high - low).count();
	[(high - low) as f32, half as f32 / levels.len() as f32]
}

/// TerrainDetail.RoughnessMap and TerrainDetail.RoughnessMapContent: "A roughness map is a grayscale image where black pixels correspond to a
/// maximally smooth surface, and white pixels correspond to a maximally rough surface.", "Reflections on smooth surfaces are sharp and
/// concentrated.", "Reflections on rough surfaces are more blurry and dispersed."
#[test]
fn a_terrain_details_reflections_are_sharp_when_smooth_and_wide_when_rough() {
	let studio = Studio::without_an_install("terrain-roughness");
	for name in ["RoughnessMap", "RoughnessMapContent"] {
		let [[smooth, smooth_share], [middling, middling_share], [rough, _]] = [30, 110, 255].map(|roughness| highlight(&studio, name, roughness));
		assert!(smooth > middling + 10.0 && middling > rough, "{name}: brighter the smoother: {smooth} {middling} {rough}");
		assert!(smooth_share < middling_share * 0.6, "{name}: smaller the smoother: {smooth_share} {middling_share}");
	}
}

/// TerrainDetail.NormalMap and TerrainDetail.NormalMapContent: "This range is stretched slightly from -1 to 1 so that a byte value of 127 maps
/// to exactly 0.", "A uniform (127,127,255) image translates to a completely flat normal map where the normal is everywhere perpendicular to
/// the mesh surface."; "Modifies the lighting of the surface by adding bumps, dents, cracks, and curves without adding more polygons."
#[test]
fn a_flat_normal_map_changes_nothing_and_a_tilted_one_the_light() {
	let studio = Studio::without_an_install("terrain-normal-map");
	let white = colors(&studio).white;
	for name in ["NormalMap", "NormalMapContent"] {
		let shown = |normal: Option<[u8; 3]>| {
			let mut properties: Vec<(&str, Variant)> = vec![("ColorMap", white.clone().into())];
			if let Some([x, y, z]) = normal {
				let map = studio.flat(&format!("normal-{x}-{y}.dds"), [x, y, z, 255]);
				properties.push((name, if name == "NormalMap" { map.into() } else { content(&map).into() }));
			}
			let scene = topped(&properties, |environment| {
				environment.brightness = 1.0;
				(environment.clock_time, environment.geographic_latitude) = (9.0, 0.0);
			});
			average(&top(&studio, &scene, 8.0))[1]
		};
		let (none, flat) = (shown(None), shown(Some([127, 127, 255])));
		assert!(none > 60 && (none - flat).abs() <= 1, "{name}: flat {flat}, none {none}");
		let tilted = [shown(Some([215, 127, 215])), shown(Some([39, 127, 215])), shown(Some([127, 215, 215])), shown(Some([127, 39, 215]))];
		assert!(tilted.iter().max().unwrap() > &(none + 5) && tilted.iter().min().unwrap() < &(none - 5), "{name}: towards the sun and away from it: {tilted:?} round {none}");
	}
}

/// A pool of water 4 studs deep over a floor of `floor`, seen from above.
fn pool(studio: &Studio, floor: [u8; 3], properties: &[(&str, Variant)], light: impl FnOnce(&mut Environment)) -> [i32; 3] {
	let mut voxels = Voxels::default();
	for x in 0..10 {
		for z in 0..10 {
			voxels.set(IVec3::new(x, 0, z), Cell { slot: SLOT, solid: 255, liquid: 0 });
			voxels.set(IVec3::new(x, 1, z), Cell { slot: 0, solid: 0, liquid: 255 });
		}
	}
	voxels.slots.push(SlotEntry { slot: SLOT, base: SAND, color: floor, cleared: false, variant: String::new() });
	let scene = place(&voxels, properties, &[], Vec::new(), light);
	let middle = Vec3::new(20.0, 8.0, 20.0);
	average(&shot(studio, &scene, middle + Vec3::new(0.0, 100.0, 0.02), middle, 5.0))
}

/// Terrain.WaterColor: "This Color3 value is blended with the water's base appearance to shift its overall hue."
#[test]
fn water_shows_the_hue_of_its_color() {
	let studio = Studio::without_an_install("terrain-water-color");
	let shown = |color: Color3| pool(&studio, [128; 3], &[("WaterColor", color.into()), ("WaterReflectance", 0.0f32.into())], daylight);
	let (red, blue) = (shown(Color3::new(1.0, 0.0, 0.0)), shown(Color3::new(0.0, 0.0, 1.0)));
	assert!(red[0] > red[2] + 20 && blue[2] > blue[0] + 20, "{red:?} {blue:?}");
}

/// Terrain.WaterTransparency: "The transparency of Terrain water, on a scale of 0 (fully opaque) to 1 (fully transparent)."
#[test]
fn water_hides_or_shows_its_floor_by_its_transparency() {
	let studio = Studio::without_an_install("terrain-water-transparency");
	let seen = |transparency: f32| {
		let [light, dark] = [[255; 3], [0; 3]].map(|floor| pool(&studio, floor, &[("WaterTransparency", transparency.into()), ("WaterReflectance", 0.0f32.into())], daylight));
		light[0] - dark[0]
	};
	let floor = [0.0f32, 0.3, 0.7, 1.0].map(seen);
	assert!(floor[0] <= 1, "at 0 nothing of the floor shows: {floor:?}");
	assert!(floor.windows(2).all(|pair| pair[1] > pair[0] + 10), "more the more transparent: {floor:?}");
}

/// Terrain.WaterReflectance: "Controls how opaque Terrain water reflections are."
#[test]
fn water_reflects_by_its_reflectance() {
	let studio = Studio::without_an_install("terrain-water-reflectance");
	let shown = |reflectance: f32| pool(&studio, [60; 3], &[("WaterReflectance", reflectance.into()), ("WaterTransparency", 0.5f32.into())], outdoors(1.0));
	let levels = [0.0f32, 0.5, 1.0].map(shown);
	let apart = |a: [i32; 3], b: [i32; 3]| (0..3).map(|channel| (a[channel] - b[channel]).abs()).max().unwrap();
	assert!(apart(levels[0], levels[2]) > 10, "the sky's reflection covers the water: {levels:?}");
	assert!(apart(levels[0], levels[1]) < apart(levels[0], levels[2]) && apart(levels[1], levels[2]) < apart(levels[0], levels[2]), "half of it at 0.5: {levels:?}");
}

/// The materials guide's "Pre-2022 Terrain" table: Grass has a colour map for its top, 7547307376, one for its sides, 7547621556, and one
/// for its bottom, 7551927733. A place without the 2022 materials shows them. Stand-ins of our own are under those ids.
#[test]
fn without_the_2022_materials_the_terrain_shows_its_older_maps() {
	let flat = |id: &str, color: [u8; 4]| (id.to_owned(), vec![color; 256]);
	let maps = [flat("7547307376", [200, 0, 0, 255]), flat("7547621556", [0, 200, 0, 255]), flat("7551927733", [0, 0, 200, 255])];
	let bench = Bench::new(&maps, &[]);
	let scene = place(&block(GRASS_SLOT, IVec3::splat(6)), &[], &[("Use2022Materials", false.into())], vec![], daylight);
	let sides = [Vec3::Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::NEG_Y].map(|side| drawn(&bench.renderer, &scene, MIDDLE + (side + Vec3::splat(0.001)) * 100.0, MIDDLE, 4.0)[SIDE * SIDE / 2 + SIDE / 2]);
	assert_eq!(sides.map(hue), ["red", "green", "green", "green", "green", "blue"], "top, sides, bottom");
}

/// Terrain:SetMaterialColor there: "Terrain material will shift its base color toward specified color". It moves the map's own colours:
/// red Grass of the default one's brightness turns a green map red and leaves a grey one as it is, which a tint would redden.
/// (Studio's rule, measured: scene::terrain::old_materials.)
#[test]
fn a_material_color_moves_the_colors_of_the_older_maps() {
	let shown = |map: [u8; 4], color: [u8; 3]| {
		let bench = Bench::new(&[("7547307376".to_owned(), vec![map; 256])], &[]);
		let mut voxels = block(GRASS_SLOT, IVec3::splat(6));
		voxels.slots.push(SlotEntry { slot: GRASS_SLOT, base: GRASS, color, cleared: false, variant: String::new() });
		let scene = place(&voxels, &[], &[("Use2022Materials", false.into())], vec![], daylight);
		drawn(&bench.renderer, &scene, Vec3::new(12.0, 224.0, 12.02), Vec3::new(12.0, 24.0, 12.0), 0.5)[SIDE * SIDE / 2 + SIDE / 2]
	};
	let (green, grey) = ([90, 130, 50, 255], [110, 110, 110, 255]);
	let (own, red) = (shown(green, [106, 127, 63]), shown(green, [127, 0, 0]));
	assert!(own[1] > own[0] + 15 && own[0] > own[2] + 15, "a green map: {own:?}");
	assert!(red[0] > red[1] + 40 && red[0] > red[2] + 20, "a green map in red: {red:?}");
	let (own, red) = (shown(grey, [106, 127, 63]), shown(grey, [127, 0, 0]));
	assert!((0..3).all(|channel| own[channel].abs_diff(red[channel]) <= 4) && own[0].abs_diff(own[1]) <= 2, "a grey map: {own:?}, in red {red:?}");
}

/// An older map runs on from one chunk of the terrain to the next, whatever each of them holds: a hill further along changes the size
/// of its chunk's part and not a pixel at the border.
#[test]
fn an_older_map_runs_on_from_one_chunk_to_the_next() {
	let noise: Vec<[u8; 4]> = (0..256u32).map(|index| [(index * 97 % 251) as u8, (index * 57 % 241) as u8, (index * 31 % 239) as u8, 255]).collect();
	let bench = Bench::new(&[("7547307376".to_owned(), noise)], &[]);
	let border = Vec3::new(CHUNK as f32 * 4.0, 8.0, 32.0);
	let shown = |hills: &[i32]| {
		let mut voxels = block(GRASS_SLOT, IVec3::new(2 * CHUNK, 2, CHUNK));
		for (x, y) in hills.iter().flat_map(|x| (2..6).map(move |y| (*x, y))) {
			voxels.set(IVec3::new(x, y, 1), Cell { slot: GRASS_SLOT, solid: 255, liquid: 0 });
		}
		let scene = place(&voxels, &[], &[("Use2022Materials", false.into())], vec![], |environment| (environment.brightness, environment.ambient) = (0.0, Vec3::ONE));
		drawn(&bench.renderer, &scene, border + Vec3::new(0.0, 100.0, 0.01), border, 10.0)
	};
	let flat = shown(&[]);
	for hills in [&[CHUNK + 9][..], &[4], &[4, CHUNK + 9]] {
		let moved = shown(hills).iter().zip(&flat).filter(|(one, other)| (0..3).any(|channel| one[channel].abs_diff(other[channel]) > 2)).count();
		assert_eq!(moved, 0, "pixels differ with hills at {hills:?}");
	}
}

/// The older CrackedLava glows (Studio 0.751, studio-public-api: without any light a block of it shows its cracks and not its rock, and
/// Pavement nothing: scene::terrain::old_materials GLOW).
#[test]
fn the_older_cracked_lava_glows_without_light() {
	let shown = |slot: u8, map: &str, texel: [u8; 4], color: Option<[u8; 3]>| {
		let bench = Bench::new(&[(map.to_owned(), vec![texel; 256])], &[]);
		let dark = |environment: &mut Environment| {
			(environment.brightness, environment.ambient, environment.outdoor_ambient) = (0.0, Vec3::ZERO, Vec3::ZERO);
			(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
		};
		let mut voxels = block(slot, IVec3::splat(6));
		voxels.slots.extend(color.map(|color| SlotEntry { slot, base: CRACKED_LAVA, color, cleared: false, variant: String::new() }));
		let scene = place(&voxels, &[], &[("Use2022Materials", false.into())], vec![], dark);
		drawn(&bench.renderer, &scene, Vec3::new(12.0, 224.0, 12.02), Vec3::new(12.0, 24.0, 12.0), 0.5)[SIDE * SIDE / 2 + SIDE / 2]
	};
	assert!(shown(22, "7547678151", [184, 89, 36, 255], None).iter().all(|channel| *channel <= 3), "Pavement does not glow");
	// from rock to the brightest cracks: a texel, by the light it reflects in white ambient light (less 1 of 255), and how Studio shows it in the dark
	let measured = [([37, 16, 15, 255], [2.6, 1.0, 1.0]), ([114, 35, 23, 255], [78.9, 11.0, 4.6]), ([146, 48, 27, 255], [137.7, 24.9, 8.1]), ([165, 65, 32, 255], [170.4, 47.8, 13.0]), ([183, 87, 37, 255], [195.5, 84.9, 19.1])];
	for (texel, studio) in measured {
		let lava = shown(LAVA_SLOT, LAVA_MAP, texel, None);
		assert!((0..3).all(|channel| (lava[channel] as f32 - studio[channel]).abs() <= 10.0), "{texel:?}: {lava:?}, Studio {studio:?}");
	}
	// The same in a slot of another colour. In the bright blue one a strength that goes by the slot's colour would pass as well; in the
	// dark brown one it would leave the cracks all but black
	let (blue, brown) = ([31, 63, 213], [58, 39, 18]);
	let measured = [(blue, [146, 50, 24, 255], [6.7, 38.4, 126.8], 10.0), (blue, [183, 88, 35, 255], [13.2, 74.1, 200.0], 10.0), (brown, [146, 50, 24, 255], [15.5, 1.9, 0.9], 3.0), (brown, [165, 66, 30, 255], [23.8, 3.7, 1.1], 3.0), (brown, [183, 88, 35, 255], [32.9, 7.3, 1.4], 3.0)];
	for (color, texel, studio, within) in measured {
		let lava = shown(LAVA_SLOT, LAVA_MAP, texel, Some(color));
		assert!((0..3).all(|channel| (lava[channel] as f32 - studio[channel]).abs() <= within), "{texel:?} in {color:?}: {lava:?}, Studio {studio:?}");
	}
}

/// An older map that is not here (offline before it is in the store, or a failed download) leaves the slot's colour, not the white that
/// stands in for a missing map, and CrackedLava without it does not glow. The picture's other maps change neither.
#[test]
fn the_older_terrain_shows_its_slots_color_until_its_map_is_here() {
	let map = |id: &str, texel: [u8; 4]| (id.to_owned(), vec![texel; 256]);
	let relief = [map("7547336606", [127, 127, 255, 255]), map("7547308019", [255; 4]), map("7547320674", [127, 127, 255, 255]), map("7551982079", [255; 4])];
	let shown = |bench: &Bench, slot: u8, light: f32| {
		let ambient = |environment: &mut Environment| {
			(environment.brightness, environment.ambient, environment.outdoor_ambient) = (0.0, Vec3::splat(light), Vec3::ZERO);
			(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
		};
		let scene = place(&block(slot, IVec3::splat(6)), &[], &[("Use2022Materials", false.into())], vec![], ambient);
		drawn(&bench.renderer, &scene, Vec3::new(12.0, 224.0, 12.02), Vec3::new(12.0, 24.0, 12.0), 0.5)[SIDE * SIDE / 2 + SIDE / 2]
	};
	// no map at all, then all but the colour maps
	for (name, maps) in [("older-terrain-no-maps", &[][..]), ("older-terrain-relief-alone", &relief)] {
		let bench = Bench::new(maps, &[]);
		// (white light shows the dark channels up to 16 darker)
		for (slot, color) in [(GRASS_SLOT, [106, 127, 63]), (LAVA_SLOT, [232, 156, 74])] {
			let (lit, dark) = (shown(&bench, slot, 1.0), shown(&bench, slot, 0.0));
			assert!((0..3).all(|channel| lit[channel].abs_diff(color[channel]) <= 20), "{name}, slot {slot}: {lit:?} for {color:?}");
			assert!(dark.iter().all(|channel| *channel <= 1), "{name}, slot {slot} without light: {dark:?}");
		}
	}
	// its colour map alone is here: it shows as with all three, the glow too
	let color = map(LAVA_MAP, [146, 48, 27, 255]);
	let (alone, whole) = (Bench::new(std::slice::from_ref(&color), &[]), Bench::new(&[&[color], &relief[..]].concat(), &[]));
	for light in [0.0, 1.0] {
		let (one, all) = (shown(&alone, LAVA_SLOT, light), shown(&whole, LAVA_SLOT, light));
		assert!((0..3).all(|channel| one[channel].abs_diff(all[channel]) <= 2) && one[0] > 100, "in ambient light {light}: {one:?}, with all its maps {all:?}");
	}
}

/// In a window the slot's colour shows while the older map is on its way, without a glow, and the map as in a still once it is here.
#[test]
fn an_older_map_replaces_the_slots_color_once_it_is_here() {
	if std::env::var("R_OBJECT_STREAM_MAPS").as_deref() == Ok("0") {
		return;
	}
	let bench = Bench::new(&[], &[]);
	let uri = format!("rbxassetid://{LAVA_MAP}");
	let renderer = &bench.renderer;
	let image = r_object_image::Image::from_rgba8(16, 16, [146, 48, 27, 255].repeat(256));
	let color = super::resources::GpuTexture::upload(&renderer.gpu, &uri, &image, super::texels::TextureUse::Color).unwrap();
	let key = (super::texels::material_key(&uri), super::texels::TextureUse::Color);
	let dark = |environment: &mut Environment| {
		(environment.brightness, environment.ambient, environment.outdoor_ambient) = (0.0, Vec3::ZERO, Vec3::ZERO);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
	};
	let scenes = [place(&block(LAVA_SLOT, IVec3::splat(6)), &[], &[("Use2022Materials", false.into())], vec![], dark), place(&block(LAVA_SLOT, IVec3::splat(6)), &[], &[("Use2022Materials", false.into())], vec![], |environment| (environment.brightness, environment.ambient) = (0.0, Vec3::ONE))];
	let request = ViewRequest { width: SIDE as u32, height: SIDE as u32, camera: CameraSpec::LookAt { eye: [12.0, 224.0, 12.02], target: [12.0, 24.0, 12.0], fov: 0.5 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let mut kept = super::ClipKept::live();
	let mut frame = |scene: &Scene| {
		let picture = renderer.render_interactive(scene, std::slice::from_ref(&request), &mut kept).unwrap().0.remove(0).rgba;
		let middle = (SIDE * SIDE / 2 + SIDE / 2) * 4;
		[0, 1, 2].map(|channel| picture[middle + channel] as i32)
	};
	let (started, ready) = std::sync::mpsc::channel();
	let (release, wait) = std::sync::mpsc::channel::<()>();
	let loader = renderer.with_assets(renderer.assets.clone());
	let load = std::thread::spawn(move || {
		loader.textures.get_or_load_checked(&key, &loader.assets, || {
			started.send(()).unwrap();
			let _ = wait.recv();
			Ok(super::resources::LoadOutcome { value: color, keep: true })
		}).unwrap();
	});
	ready.recv().unwrap();
	let (black, plain) = (frame(&scenes[0]), frame(&scenes[1]));
	assert!(black.iter().all(|channel| *channel <= 1), "no glow of a map that is not here: {black:?}");
	assert!((0..3).all(|channel| plain[channel].abs_diff([232, 156, 74][channel]) <= 20), "the slot's colour meanwhile: {plain:?}");
	release.send(()).unwrap();
	load.join().unwrap();
	let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
	for scene in &scenes {
		let still = drawn(renderer, scene, Vec3::new(12.0, 224.0, 12.02), Vec3::new(12.0, 24.0, 12.0), 0.5)[SIDE * SIDE / 2 + SIDE / 2];
		while frame(scene) != still {
			assert!(std::time::Instant::now() < until, "the map never came");
			std::thread::sleep(std::time::Duration::from_millis(10));
		}
		assert!(still[0] > 100, "{still:?}");
	}
}

/// An older map that is turned takes its relief with it: one that leans to its right all over leans another way at each vertex of Grass,
/// which turns by up to 90 degrees either way, and the same everywhere on Sand, which doesn't turn (the tables of
/// scene::terrain::old_materials; the lean lit from the side is our own).
#[test]
fn an_older_map_turns_its_relief_with_it() {
	let apart = |slot: u8, color: &str, normal: &str| {
		let bench = Bench::new(&[(color.to_owned(), vec![[128, 128, 128, 255]; 256]), (normal.to_owned(), vec![[191, 127, 238, 255]; 256])], &[]);
		let scene = place(&block(slot, IVec3::new(10, 6, 10)), &[], &[("Use2022Materials", false.into())], vec![], |environment| (environment.brightness, environment.clock_time) = (3.0, 9.0));
		// (10 studs of its top, which are more than two vertices across, and none of them within a vertex of its rounded edges)
		let greens: Vec<i32> = drawn(&bench.renderer, &scene, Vec3::new(20.0, 226.0, 20.02), Vec3::new(20.0, 26.0, 20.0), 2.0 * (5.0f32 / 200.0).atan().to_degrees()).iter().map(|pixel| pixel[1]).collect();
		greens.iter().max().unwrap() - greens.iter().min().unwrap()
	};
	// (Sand's surface is smooth: one with rough corners, as Slate's, is lit unevenly without any turn)
	let (sand, grass) = (apart(6, "7547635114", "7547311493"), apart(GRASS_SLOT, "7547307376", "7547336606"));
	assert!(sand <= 3 && grass > 20, "Sand's lightest and darkest pixel are {sand} of 255 apart, Grass's {grass}");
}

/// Two of the older materials mix where they meet, as the 2022 ones do (scene::terrain::layers), and don't end at a line.
#[test]
fn two_older_materials_mix_where_they_meet() {
	const SAND_SLOT: u8 = 6;
	let flat = |id: &str, texel: [u8; 4]| (id.to_owned(), vec![texel; 256]);
	let bench = Bench::new(&[flat("7547307376", [30, 160, 30, 255]), flat("7547635114", [160, 30, 30, 255])], &[]);
	let mut voxels = block(GRASS_SLOT, IVec3::splat(6));
	for (x, y, z) in (3..6).flat_map(|x| (0..6).flat_map(move |y| (0..6).map(move |z| (x, y, z)))) {
		voxels.set(IVec3::new(x, y, z), Cell { slot: SAND_SLOT, solid: 255, liquid: 0 });
	}
	let scene = place(&voxels, &[], &[("Use2022Materials", false.into())], vec![], daylight);
	let picture = drawn(&bench.renderer, &scene, Vec3::new(12.0, 226.0, 12.02), Vec3::new(12.0, 26.0, 12.0), 2.0 * (8.0f32 / 200.0).atan().to_degrees());
	let row = &picture[SIDE * SIDE / 2..SIDE * (SIDE / 2 + 1)];
	let count = |wanted: fn(&[i32; 3]) -> bool| row.iter().filter(|pixel| wanted(pixel)).count();
	let (grass, sand) = (count(|pixel| pixel[1] > pixel[0] + 60), count(|pixel| pixel[0] > pixel[1] + 60));
	let mixed = SIDE - grass - sand;
	assert!(grass > 20 && sand > 20 && mixed > 5, "of {SIDE} pixels across the border {grass} are Grass, {sand} Sand and {mixed} between them");
}

/// The older maps are shifted at each corner of the 4-stud grid, so no tile looks like the next one, and always alike in the same place
/// (as in Studio, measured: scene::terrain::old_materials).
#[test]
fn an_older_map_is_shifted_from_corner_to_corner_and_stays_so() {
	// (a tile of Brick is 5 studs: 40 of the picture's pixels at 20 studs)
	let spot: Vec<[u8; 4]> = (0..256).map(|index| if index % 16 < 6 && index / 16 < 6 { [255; 4] } else { [0, 0, 0, 255] }).collect();
	let seen = || {
		let bench = Bench::new(&[("7547631333".to_owned(), spot.clone())], &[]);
		let scene = place(&block(5, IVec3::splat(6)), &[], &[("Use2022Materials", false.into())], vec![], daylight);
		let top = Vec3::new(12.0, 24.0, 12.0);
		drawn(&bench.renderer, &scene, top + Vec3::new(0.0, 200.0, 0.02), top, 2.0 * (10.0f32 / 200.0).atan().to_degrees())
	};
	let picture = seen();
	let count = SIDE * (SIDE - 40);
	let moved = (0..count).filter(|index| (picture[*index][0] - picture[index + SIDE * 40][0]).abs() > 30).count();
	assert!(moved * 5 > count, "{moved} of {count} pixels differ a tile on");
	assert!(picture == seen(), "drawn again");
}
