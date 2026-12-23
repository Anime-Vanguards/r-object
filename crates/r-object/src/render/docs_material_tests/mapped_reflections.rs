// parity-page: doc-tests area=materials
//! https://create.roblox.com/docs/reference/engine/classes/MaterialVariant (Creator Docs 998990ac).

use super::*;

fn painted_tile(property: &str, mask: &str, paint: &str, reflectance: f32) -> Place {
	let mut place = Place::new().variant("Paint", "Plastic", |builder| {
		let builder = map(builder.with_property("StudsPerTile", 4.0f32), "ColorMap", paint);
		map(map(builder, "RoughnessMap", BLACK), property, mask)
	});
	let part = place.block("Plastic", "Paint", Vec3::ZERO, Vec3::new(4.0, 4.0, 1.0), [255; 3], 0.0);
	place
		.dom
		.get_by_ref_mut(part)
		.unwrap()
		.properties
		.insert(rbx_dom_weak::ustr("Reflectance"), reflectance.into());
	place
}

/// A smooth painted tile. Reverse the mask without changing the paint, sky or geometry.
fn tile(property: &str, mask: &str, paint: &str, reflectance: f32, diffuse: f32, specular: f32) -> [Pixel; 2] {
	let place = painted_tile(property, mask, paint, reflectance);
	let scene = place.scene(|environment| {
		white_sky(environment);
		environment.environment_diffuse_scale = diffuse;
		environment.environment_specular_scale = specular;
	});
	halves(&bench().picture(&scene, 0.0))
}

fn white_texels() -> [bool; 2] {
	// Read the two positions of the mask as paint so the test is independent of the tile's orientation.
	let marks = halves(&worn(&[("ColorMap", BLACK_WHITE)], flat_light));
	assert_ne!(marks[0][1] > 100, marks[1][1] > 100, "{marks:?}");
	marks.map(|p| p[1] > 100)
}

#[track_caller]
fn binary_mask(property: &str, paint: &str, channel: usize) {
	// With the sky's diffuse light off, only the metal takes the paint's hue in the reflection.
	let coloured = |p: Pixel| p[channel] > p[1] + 30;
	let neutral = |p: Pixel| p[1] > 4 && (p[channel] - p[1]).abs() <= 2;
	let white = white_texels();
	for (mask, invert) in [(BLACK_WHITE, false), (STRIPES, true)] {
		let specular = tile(property, mask, paint, 0.0, 0.0, 1.0);
		let mirror = tile(property, mask, paint, 1.0, 1.0, 1.0);
		for i in 0..2 {
			let metal = white[i] != invert;
			assert_eq!(coloured(specular[i]), metal, "{property}: {specular:?}");
			assert_eq!(neutral(specular[i]), !metal, "{property}: {specular:?}");
			assert_eq!(coloured(mirror[i]), metal, "{property}: {mirror:?}");
			assert_eq!(neutral(mirror[i]), !metal, "{property}: {mirror:?}");
		}
	}

	// A neutral fill could look like a reflected white sky. Switch the sky to the opposite colour.
	let other = 2 - channel;
	let scene = painted_tile(property, BLACK_WHITE, paint, 1.0).scene(|environment| {
		flat_light(environment);
		environment.sky = Some(sky(if other == 0 { RED } else { BLUE }));
	});
	for p in halves(&bench().picture(&scene, 0.0)) {
		assert!(p[other] > p[channel] + 30, "both halves reflect the sky at zero specular scale: {p:?}");
	}

	// "When Lighting.EnvironmentSpecularScale is 0, metalness has no effect." A separate mirror
	// still shows the white sky on both halves. Without it only the paint's diffuse colour remains.
	let bare = tile(property, BLACK_WHITE, paint, 0.0, 1.0, 0.0);
	let mirror = tile(property, BLACK_WHITE, paint, 1.0, 1.0, 0.0);
	for (painted, reflected) in bare.into_iter().zip(mirror) {
		assert!(coloured(painted) && neutral(reflected), "{property}: {painted:?} to {reflected:?}");
		assert!(reflected[1] > painted[1] + 20, "{property}: {painted:?} to {reflected:?}");
	}
}

/// MaterialVariant.MetalnessMap: "For this reason, most pixels in a metalness map will be either pure black or pure white."
/// Black is non-metal, white is metal. Only the white half should reflect red, and only with environment reflections enabled.
/// "When Lighting.EnvironmentSpecularScale is 0, metalness has no effect." With BasePart.Reflectance at 1,
/// both halves reflect the sky. At 0, both show the paint.
#[test]
fn the_binary_metalness_map_colours_only_the_metals_reflection() {
	binary_mask("MetalnessMap", RED, 0);
}

/// MaterialVariant.MetalnessMapContent: "For this reason, most pixels in a metalness map will be either pure black or pure white."
/// The same two endpoints in a Content image on blue paint.
/// "When Lighting.EnvironmentSpecularScale is 0, metalness has no effect." With BasePart.Reflectance at 1,
/// both halves reflect the sky. At 0, both show the paint.
#[test]
fn the_binary_metalness_content_keeps_the_non_metals_mirror() {
	binary_mask("MetalnessMapContent", BLUE, 2);
}

#[track_caller]
fn recommended_scales(property: &str, paint: &str, channel: usize) {
	// Separate the diffuse light from the reflection using the same two points on one tile.
	let sample = |diffuse, specular| tile(property, BLACK_WHITE, paint, 0.0, diffuse, specular);
	let combined = sample(1.0, 1.0);
	let specular = sample(0.0, 1.0);
	let diffuse = sample(1.0, 0.0);
	let dark = sample(0.0, 0.0);
	let metal = usize::from(white_texels()[1]);
	let plain = 1 - metal;
	assert!(
		diffuse[plain][channel] > diffuse[plain][1] + 30,
		"the paint in diffuse light alone: {diffuse:?}"
	);
	assert!(
		(specular[plain][channel] - specular[plain][1]).abs() <= 2 && specular[plain][1] > 4,
		"white sky alone: {specular:?}"
	);
	assert!(specular[metal][channel] > specular[plain][channel] + 30, "{specular:?}");
	assert!(
		combined[plain][channel] > specular[plain][channel] + 30,
		"diffuse on the non-metal: {combined:?}, {specular:?}"
	);
	assert!(
		combined[plain][1] > diffuse[plain][1],
		"the non-metal also reflects white: {combined:?}, {diffuse:?}"
	);
	assert!(
		combined[metal][channel] > combined[metal][1] + 30,
		"the metal reflects its own colour: {combined:?}"
	);
	alike("without specular the two halves take the same diffuse light", diffuse[0], diffuse[1], 2);
	assert!(dark.into_iter().flatten().all(|c| c < 6), "no ambient light: {dark:?}");
}

/// MaterialVariant.MetalnessMap: "For the most realistic reflections, setting EnvironmentSpecularScale and Lighting.EnvironmentDiffuseScale
/// to 1, and Lighting.Ambient and Lighting.OutdoorAmbient to (0,0,0) is recommended."
#[test]
fn a_mapped_variant_separates_diffuse_light_and_reflection_under_the_recommended_sky() {
	recommended_scales("MetalnessMap", RED, 0);
}

/// MaterialVariant.MetalnessMapContent: "For the most realistic reflections, setting EnvironmentSpecularScale and Lighting.EnvironmentDiffuseScale
/// to 1, and Lighting.Ambient and Lighting.OutdoorAmbient to (0,0,0) is recommended."
#[test]
fn a_content_variant_separates_diffuse_light_and_reflection_under_the_recommended_sky() {
	recommended_scales("MetalnessMapContent", BLUE, 2);
}
