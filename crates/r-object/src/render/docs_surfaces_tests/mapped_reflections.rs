// parity-page: doc-tests area=surfaces
//! https://create.roblox.com/docs/reference/engine/classes/SurfaceAppearance and https://create.roblox.com/docs/parts/meshes (Creator Docs 998990ac).

use super::*;

/// SurfaceAppearance.MetalnessMap: "For the most realistic reflections, it's recommended to set Lighting.EnvironmentSpecularScale and
/// Lighting.EnvironmentDiffuseScale to 1, as well as Lighting.Ambient and Lighting.OutdoorAmbient to (0,0,0)."
/// "When EnvironmentSpecularScale is 0, metalness has no effect." This includes the part's own Reflectance.
#[test]
fn the_sky_lights_the_paint_and_the_metal_differently_until_specular_is_off() {
	let studio = Studio::without_an_install("appearance-sky-mirror");
	let mask = halves(&studio, "metal.dds", true, [BLACK, WHITE]);
	let paint = studio.flat("paint.dds", RED);
	let builder = appearance()
		.with_property("ColorMap", paint)
		.with_property("RoughnessMap", grey(&studio, 0))
		.with_property("MetalnessMap", mask);
	let draw = |reflectance: f32, diffuse, specular| {
		let mut scene = lit(with(card(&studio, builder.clone()), "Reflectance", reflectance), |_| {});
		under_sky(&studio, &mut scene, [200; 3]);
		scene.environment.environment_diffuse_scale = diffuse;
		scene.environment.environment_specular_scale = specular;
		let shot = shoot(&studio, &scene, &view(FRONT, 0.0));
		[1.0, -1.0].map(|y| shot.at(0.5, y))
	};
	let [plain, metal] = draw(0.0, 1.0, 1.0);
	let dark = draw(0.0, 0.0, 0.0);
	assert!(dark.into_iter().flatten().all(|c| c < 6), "no ambient light: {dark:?}");
	let [glint, reflected] = draw(0.0, 0.0, 1.0);
	assert!(glint[1] > 4 && (glint[0] - glint[1]).abs() <= 2, "white sky on the non-metal: {glint:?}");
	assert_eq!(hue(reflected), 0, "red sky reflection on the metal");
	assert!(
		plain[0] > glint[0] + 30 && plain[1] > 4,
		"red diffuse and a white reflection: {plain:?}, {glint:?}"
	);
	assert!(
		metal[0] > 100 && metal[1] < 8 && reflected[0] > glint[0] + 30,
		"metal reflects red: {metal:?}, {reflected:?}"
	);
	let [silver, red] = draw(1.0, 1.0, 1.0);
	assert!(silver[1] > red[1] + 30 && hue(red) == 0, "metal masks the part's mirror: {silver:?}, {red:?}");
	let [top, bottom] = draw(1.0, 1.0, 0.0);
	assert!(top[1] > 30 && (top[0] - top[1]).abs() <= 2, "the sky in the mirror: {top:?}");
	assert_eq!(top, bottom, "the white texels must no longer mask the mirror");
	let paint = draw(0.0, 1.0, 0.0);
	assert_eq!(paint.map(hue), [0, 0], "the paint without either reflection");
	assert_eq!(paint[0], paint[1], "the map cannot change the diffuse paint at zero specular scale");

	let mut scene = lit(with(card(&studio, builder), "Reflectance", 1.0f32), daylight);
	under_sky(&studio, &mut scene, [0, 0, 220]);
	scene.environment.environment_specular_scale = 0.0;
	let blue = shoot(&studio, &scene, &view(FRONT, 0.0));
	for y in [1.0, -1.0] {
		assert_eq!(hue(blue.at(0.5, y)), 2, "both halves reflect the blue sky");
	}
}

/// G:parts/meshes: "Combining multiple texture maps can more accurately simulate color, roughness, and reflectivity in any lighting
/// environment". Cross two rows of paint with two columns of metalness on the same MeshPart.
#[test]
fn a_mesh_keeps_the_colour_and_metalness_maps_on_their_own_axes() {
	let studio = Studio::without_an_install("mesh-crossed-maps");
	let paint = halves(&studio, "paint.dds", true, [RED, BLUE]);
	let draw = |name, colors| {
		let mask = halves(&studio, name, false, colors);
		let builder = appearance()
			.with_property("ColorMapContent", content(&paint))
			.with_property("MetalnessMapContent", content(&mask))
			.with_property("RoughnessMapContent", content(&grey(&studio, 0)));
		let mut scene = lit(card(&studio, builder), |_| {});
		under_sky(&studio, &mut scene, [200; 3]);
		shoot(&studio, &scene, &view(FRONT, 0.0))
	};
	for (shot, side) in [(draw("right.dds", [BLACK, WHITE]), 1.0), (draw("left.dds", [WHITE, BLACK]), -1.0)] {
		for (y, channel) in [(1.0, 0), (-1.0, 2)] {
			let metal = shot.at(side, y);
			let plain = shot.at(-side, y);
			assert_eq!(hue(metal), channel);
			assert!(metal[channel] > plain[channel] + 30, "{metal:?}, {plain:?}");
			assert!(
				plain[1] > 4 && (plain[channel] - plain[1]).abs() <= 2,
				"the non-metal reflects white: {plain:?}"
			);
		}
	}
}

/// SurfaceAppearance: "Combining multiple texture maps can more accurately simulate color, roughness, and reflectivity in any lighting
/// environment and can enhance the visual elements of your assets and environment." The same sky edge is sharp and blurred on one card.
#[test]
fn reversing_the_roughness_map_moves_the_blur_without_moving_the_paint() {
	let studio = Studio::without_an_install("appearance-painted-gloss");
	let paint = halves(&studio, "paint.dds", true, [RED, BLUE]);
	let draw = |name, colors, metal| {
		let roughness = halves(&studio, name, true, colors);
		reflection(&studio, &appearance(), |builder| {
			builder
				.with_property("ColorMap", paint.clone())
				.with_property("MetalnessMap", grey(&studio, metal))
				.with_property("RoughnessMap", roughness)
		})
	};
	let smooth_top = draw("smooth-top.dds", [BLACK, WHITE], 255);
	let smooth_bottom = draw("smooth-bottom.dds", [WHITE, BLACK], 255);
	let plain_top = draw("smooth-top.dds", [BLACK, WHITE], 0);
	let plain_bottom = draw("smooth-bottom.dds", [WHITE, BLACK], 0);
	for (y, channel, sharp, blurred) in [(32, 0, &smooth_top, &smooth_bottom), (63, 2, &smooth_bottom, &smooth_top)] {
		let row = |shot: &Shot| std::array::from_fn::<_, 88, _>(|i| shot.pixel(i + 4, y)[channel]);
		let transition = |shot: &Shot| row(shot).into_iter().filter(|value| (21..200).contains(value)).count();
		assert!(
			transition(blurred) > 2 * transition(sharp),
			"row {y}: sharp {}, rough {}",
			transition(sharp),
			transition(blurred)
		);
		let peak = |shot: &Shot| row(shot).into_iter().max().unwrap();
		// Hold roughness fixed when removing metalness on either row.
		let dielectric = if channel == 0 { &plain_top } else { &plain_bottom };
		assert!(peak(sharp) > peak(dielectric) + 30, "the metal reflects more light in row {y}");
		for shot in [sharp, blurred] {
			let brightest = (4..92).map(|x| shot.pixel(x, y)).max_by_key(|p| p[channel]).unwrap();
			assert_eq!(hue(brightest), channel);
		}
	}
}
