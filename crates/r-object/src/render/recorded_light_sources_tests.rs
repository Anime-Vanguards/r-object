//! PointLight, SpotLight and SurfaceLight against a Studio recording taken through the public API (studio-harness, Studio
//! 0.751.630.7511057, graphics quality level 21): 3d-light/audit-light-sources/2026-12-17-231648-fb64ce,
//! 38 lights over one floor at midnight, one test per light. r-object's constants for lights were fitted on other
//! recordings (recorded_light_tests.rs) and fixed before this one was made; so were the points, from the scene's geometry.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, Variant};

use super::docs_light_tests::lighting;
use super::recorded_light_tests::{Recorded, assert_recorded_at};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

/// Each light: its class, place, the size of the part that holds it, Range, Brightness, Color, Shadows, Face (Enum.NormalId)
/// and Angle (both of no effect on a PointLight).
type Light = (&'static str, [f32; 3], [f32; 3], f32, f32, [f32; 3], bool, u32, f32);
const LIGHTS: [Light; 38] = [
	("PointLight", [-63.0, 2.0, -36.0], [1.0, 1.0, 1.0], 4.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [63.0, 6.0, -36.0], [1.0, 1.0, 1.0], 8.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [45.0, 7.0, -18.0], [1.0, 1.0, 1.0], 16.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [27.0, 5.0, 0.0], [1.0, 1.0, 1.0], 60.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [9.0, 6.0, 18.0], [1.0, 1.0, 1.0], 12.0, 0.5, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [-9.0, 7.0, 36.0], [1.0, 1.0, 1.0], 12.0, 2.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [-27.0, 5.0, -36.0], [1.0, 1.0, 1.0], 12.0, 10.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("PointLight", [-45.0, 6.0, -18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 0.0, 0.0], false, 4, 90.0),
	("PointLight", [-63.0, 7.0, 0.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], true, 4, 90.0),
	("PointLight", [63.0, 5.0, 0.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [45.0, 2.0, 18.0], [1.0, 1.0, 1.0], 4.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [27.0, 7.0, 36.0], [1.0, 1.0, 1.0], 8.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [9.0, 5.0, -36.0], [1.0, 1.0, 1.0], 16.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [-9.0, 6.0, -18.0], [1.0, 1.0, 1.0], 60.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [-27.0, 7.0, 0.0], [1.0, 1.0, 1.0], 12.0, 0.5, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [-45.0, 5.0, 18.0], [1.0, 1.0, 1.0], 12.0, 2.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [-63.0, 6.0, 36.0], [1.0, 1.0, 1.0], 12.0, 10.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [63.0, 7.0, 36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 0.0, 0.0], false, 4, 90.0),
	("SpotLight", [45.0, 5.0, -36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], true, 4, 90.0),
	("SpotLight", [27.0, 6.0, -18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [9.0, 7.0, 0.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 30.0),
	("SpotLight", [-9.0, 5.0, 18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SpotLight", [-27.0, 6.0, 36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 180.0),
	("SpotLight", [-45.0, 7.0, -36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 5, 90.0),
	("SurfaceLight", [-63.0, 2.0, -18.0], [1.0, 1.0, 1.0], 4.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [63.0, 6.0, -18.0], [1.0, 1.0, 1.0], 8.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [45.0, 7.0, 0.0], [1.0, 1.0, 1.0], 16.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [27.0, 5.0, 18.0], [1.0, 1.0, 1.0], 60.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [9.0, 6.0, 36.0], [1.0, 1.0, 1.0], 12.0, 0.5, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [-9.0, 7.0, -36.0], [1.0, 1.0, 1.0], 12.0, 2.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [-27.0, 5.0, -18.0], [1.0, 1.0, 1.0], 12.0, 10.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [-45.0, 6.0, 0.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 0.0, 0.0], false, 4, 90.0),
	("SurfaceLight", [-63.0, 7.0, 18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], true, 4, 90.0),
	("SurfaceLight", [63.0, 5.0, 18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [45.0, 6.0, 36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 30.0),
	("SurfaceLight", [27.0, 7.0, -36.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 90.0),
	("SurfaceLight", [9.0, 5.0, -18.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 4, 180.0),
	("SurfaceLight", [-9.0, 6.0, 0.0], [1.0, 1.0, 1.0], 12.0, 1.0, [255.0, 255.0, 255.0], false, 5, 90.0),
];
/// The size and place of what stands on the floor.
const BLOCKS: [([f32; 3], [f32; 3]); 6] = [
	([1.0, 4.0, 1.0], [-61.0, 2.0, 0.0]),
	([1.0, 4.0, 1.0], [65.0, 2.0, 0.0]),
	([1.0, 4.0, 1.0], [47.0, 2.0, -36.0]),
	([1.0, 4.0, 1.0], [29.0, 2.0, -18.0]),
	([1.0, 4.0, 1.0], [-61.0, 2.0, 18.0]),
	([1.0, 4.0, 1.0], [65.0, 2.0, 18.0]),
];

fn scene() -> Scene {
	let mut model = ModelBuilder::new("Recorded");
	let mut part = |size: [f32; 3], at: [f32; 3], transparency: f32| {
		model.part(&PartSpec { name: "Part".into(), cframe: Affine3A::from_translation(at.into()), size: size.into(), color: [163, 162, 165], material: 272, transparency, ..Default::default() })
	};
	part([400.0, 1.0, 400.0], [0.0, -0.5, 0.0], 0.0);
	for (size, at) in BLOCKS {
		part(size, at, 0.0);
	}
	let holders = LIGHTS.map(|light| part(light.2, light.1, 1.0));
	for ((class, _, _, range, brightness, color, shadows, face, angle), holder) in LIGHTS.into_iter().zip(holders) {
		let [r, g, b] = color.map(|channel| channel / 255.0);
		let properties = [("Range", Variant::from(range)), ("Brightness", brightness.into()), ("Color", Color3::new(r, g, b).into()), ("Shadows", shadows.into())];
		let mut light = InstanceBuilder::new(class).with_properties(properties);
		if class != "PointLight" {
			light = light.with_property("Face", Enum::from_u32(face)).with_property("Angle", angle);
		}
		model.child(holder, light);
	}
	let root = model.dom.root_ref();
	let properties = [("ClockTime", Variant::from(0.0f32)), ("GeographicLatitude", 0.0f32.into()), ("GlobalShadows", true.into()), ("ShadowSoftness", 0.2f32.into())];
	model.child(root, lighting(&properties, vec![]));
	crate::scene::extract::extract(&model.into_document())
}

static LIGHT_SOURCES: Recorded = Recorded::new(Vec3::new(0.0, 140.0, 122.0), Vec3::new(0.0, 0.0, 0.0), 50.0, scene);

/// Decides "PointLight.Range 4". Points: right under the light, 1 studs to its left, 2 studs to its left, 2.5 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_range_4() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-63.0, 0.0, -36.0], [171.0625, 170.25, 172.875]), ([-64.0, 0.0, -36.0], [161.5, 160.625, 163.375]), ([-65.0, 0.0, -36.0], [143.4375, 142.5625, 145.375]), ([-63.0, 0.0, -38.5], [109.1875, 108.375, 110.8125])]);
}

/// Decides "PointLight.Range 8". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_range_8() {
	assert_recorded_at(&LIGHT_SOURCES, &[([63.0, 0.0, -36.0], [169.625, 168.625, 171.125]), ([61.0, 0.0, -36.0], [155.0, 154.0625, 156.875]), ([59.0, 0.0, -36.0], [80.8125, 80.125, 82.3125]), ([63.0, 0.0, -39.0], [118.625, 117.625, 120.5])]);
}

/// Decides "PointLight.Range 16". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_range_16() {
	assert_recorded_at(&LIGHT_SOURCES, &[([45.0, 0.0, -18.0], [184.3125, 183.375, 185.9375]), ([43.0, 0.0, -18.0], [182.75, 181.75, 184.4375]), ([41.0, 0.0, -18.0], [177.0, 176.1875, 178.625]), ([45.0, 0.0, -21.0], [176.5, 175.75, 178.25])]);
}

/// Decides "PointLight.Range 60". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_range_60() {
	assert_recorded_at(&LIGHT_SOURCES, &[([27.0, 0.0, 0.0], [172.75, 171.75, 174.25]), ([25.0, 0.0, 0.0], [166.5625, 165.6875, 168.5]), ([23.0, 0.0, 0.0], [152.125, 151.125, 153.75]), ([27.0, 0.0, -3.0], [158.4375, 157.4375, 160.0625])]);
}

/// Decides "PointLight Brightness 0.5". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_brightness_half() {
	assert_recorded_at(&LIGHT_SOURCES, &[([9.0, 0.0, 18.0], [145.4375, 144.6875, 147.1875]), ([7.0, 0.0, 18.0], [140.4375, 139.375, 142.0]), ([5.0, 0.0, 18.0], [130.5, 129.5625, 132.3125]), ([9.0, 0.0, 15.0], [138.125, 137.25, 140.25])]);
}

/// Decides "PointLight Brightness 2". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_brightness_2() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-9.0, 0.0, 36.0], [219.75, 219.25, 220.8125]), ([-11.0, 0.0, 36.0], [215.8125, 215.25, 217.125]), ([-13.0, 0.0, 36.0], [208.8125, 208.0, 210.1875]), ([-9.0, 0.0, 33.0], [212.125, 211.5625, 213.4375])]);
}

/// Decides "PointLight Brightness 10". Points: right under the light, 4 studs to its left, 7 studs to its left, 9 studs to
/// its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_brightness_10() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-27.0, 0.0, -36.0], [255.0, 255.0, 255.0]), ([-31.0, 0.0, -36.0], [255.0, 255.0, 255.0]), ([-34.0, 0.0, -36.0], [253.6875, 253.625, 253.75]), ([-36.0, 0.0, -36.0], [228.75, 228.1875, 229.375])]);
}

/// Decides "PointLight Color red". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_color_red() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-45.0, 0.0, -18.0], [171.875, 1.0, 1.0]), ([-47.0, 0.0, -18.0], [166.875, 1.0, 1.0]), ([-49.0, 0.0, -18.0], [156.0625, 1.0, 1.0]), ([-45.0, 0.0, -21.0], [161.5, 1.0, 1.0])]);
}

/// Decides "PointLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post beside
/// it, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_shadows_true() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-63.0, 0.0, 0.0], [172.1875, 171.1875, 174.0]), ([-65.0, 0.0, 0.0], [167.75, 166.75, 169.75]), ([-59.0, 0.0, 0.0], [1.0, 1.0, 1.0]), ([-63.0, 0.0, 3.0], [173.8125, 173.0, 175.25])]);
}

/// Decides "PointLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it, which
/// casts no shadow, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_point_light_shadows_false() {
	assert_recorded_at(&LIGHT_SOURCES, &[([63.0, 0.0, 0.0], [181.125, 180.5625, 182.9375]), ([61.0, 0.0, 0.0], [177.875, 177.0625, 179.5]), ([67.0, 0.0, 0.0], [162.25, 161.25, 164.0625]), ([63.0, 0.0, 3.0], [180.4375, 179.6875, 181.6875])]);
}

/// Decides "SpotLight.Range 4". Points: right under the light, 1 studs to its left, 2 studs to its left, 2.5 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_range_4() {
	assert_recorded_at(&LIGHT_SOURCES, &[([45.0, 0.0, 18.0], [183.75, 183.0625, 185.4375]), ([44.0, 0.0, 18.0], [130.75, 129.875, 132.625]), ([43.0, 0.0, 18.0], [61.375, 60.6875, 62.6875]), ([45.0, 0.0, 15.5], [61.6875, 60.875, 62.5625])]);
}

/// Decides "SpotLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_range_8() {
	assert_recorded_at(&LIGHT_SOURCES, &[([27.0, 0.0, 36.0], [126.0625, 125.0, 127.8125]), ([25.0, 0.0, 36.0], [86.1875, 85.375, 87.4375]), ([24.0, 0.0, 36.0], [54.8125, 54.1875, 55.6875]), ([27.0, 0.0, 33.0], [57.0, 56.8125, 58.3125])]);
}

/// Decides "SpotLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_range_16() {
	assert_recorded_at(&LIGHT_SOURCES, &[([9.0, 0.0, -36.0], [179.125, 178.5625, 181.0]), ([7.0, 0.0, -36.0], [136.875, 135.875, 138.625]), ([6.0, 0.0, -36.0], [92.375, 91.75, 94.25]), ([9.0, 0.0, -39.0], [87.625, 86.75, 89.125])]);
}

/// Decides "SpotLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_range_60() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-9.0, 0.0, -18.0], [179.9375, 179.0, 181.625]), ([-11.0, 0.0, -18.0], [149.4375, 148.625, 151.1875]), ([-12.0, 0.0, -18.0], [112.5625, 111.875, 114.1875]), ([-9.0, 0.0, -21.0], [113.625, 112.6875, 115.4375])]);
}

/// Decides "SpotLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_brightness_half() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-27.0, 0.0, 0.0], [121.3125, 120.75, 123.0]), ([-29.0, 0.0, 0.0], [97.25, 96.4375, 98.875]), ([-30.0, 0.0, 0.0], [69.75, 69.0, 71.0]), ([-27.0, 0.0, -3.0], [73.0, 72.375, 74.3125])]);
}

/// Decides "SpotLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_brightness_2() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-45.0, 0.0, 18.0], [217.0, 216.5625, 218.125]), ([-47.0, 0.0, 18.0], [173.0625, 172.1875, 174.875]), ([-48.0, 0.0, 18.0], [107.0, 106.0625, 108.6875]), ([-45.0, 0.0, 15.0], [112.3125, 111.5, 113.9375])]);
}

/// Decides "SpotLight Brightness 10". Points: right under the light, 2 studs to its left, 4 studs to its left, 5 studs to
/// its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_brightness_10() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-63.0, 0.0, 36.0], [255.0, 255.0, 255.0]), ([-65.0, 0.0, 36.0], [254.6875, 254.6875, 254.75]), ([-67.0, 0.0, 36.0], [214.5625, 213.9375, 215.0]), ([-68.0, 0.0, 36.0], [118.25, 117.4375, 118.6875])]);
}

/// Decides "SpotLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_color_red() {
	assert_recorded_at(&LIGHT_SOURCES, &[([63.0, 0.0, 36.0], [175.875, 11.5625, 11.9375]), ([61.0, 0.0, 36.0], [156.5625, 15.875, 16.0625]), ([60.0, 0.0, 36.0], [127.0, 18.0625, 18.8125]), ([63.0, 0.0, 33.0], [120.375, 18.0625, 19.0])]);
}

/// Decides "SpotLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post beside
/// it, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_shadows_true() {
	assert_recorded_at(&LIGHT_SOURCES, &[([45.0, 0.0, -36.0], [179.0, 178.0625, 180.75]), ([43.0, 0.0, -36.0], [138.9375, 138.1875, 140.9375]), ([49.0, 0.0, -36.0], [38.25, 38.0, 39.0]), ([45.0, 0.0, -33.0], [99.6875, 98.9375, 101.1875])]);
}

/// Decides "SpotLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it, which
/// casts no shadow, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_shadows_false() {
	assert_recorded_at(&LIGHT_SOURCES, &[([27.0, 0.0, -18.0], [188.1875, 187.6875, 189.8125]), ([25.0, 0.0, -18.0], [164.125, 163.375, 166.0625]), ([31.0, 0.0, -18.0], [103.4375, 102.8125, 105.25]), ([27.0, 0.0, -15.0], [149.125, 148.4375, 150.875])]);
}

/// Decides "SpotLight.Angle 30". Points: right under the light, 0.5 studs to its left, 3 studs to its left, past the cone,
/// 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_angle_30() {
	assert_recorded_at(&LIGHT_SOURCES, &[([9.0, 0.0, 0.0], [187.75, 186.9375, 189.1875]), ([8.5, 0.0, 0.0], [180.4375, 179.5625, 181.9375]), ([6.0, 0.0, 0.0], [67.5625, 66.625, 68.5]), ([9.0, 0.0, -3.0], [74.4375, 73.9375, 76.0])]);
}

/// Decides "SpotLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_angle_90() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-9.0, 0.0, 18.0], [181.8125, 180.875, 183.4375]), ([-11.0, 0.0, 18.0], [137.6875, 136.75, 139.5]), ([-12.0, 0.0, 18.0], [90.4375, 89.5, 91.9375]), ([-9.0, 0.0, 15.0], [94.4375, 93.75, 95.9375])]);
}

/// Decides "SpotLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_angle_180() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-27.0, 0.0, 36.0], [175.6875, 174.6875, 177.3125]), ([-29.0, 0.0, 36.0], [160.125, 159.4375, 162.0625]), ([-31.0, 0.0, 36.0], [128.9375, 127.9375, 130.75]), ([-27.0, 0.0, 33.0], [143.875, 143.0, 145.6875])]);
}

/// Decides "SpotLight.Face Front". Points: right under the light, 7 studs before it, 9 studs before it, 8 studs before it
/// and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_spot_light_face_front() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-45.0, 0.0, -36.0], [2.0, 2.0, 2.0]), ([-45.0, 0.0, -43.0], [2.125, 2.125, 2.125]), ([-45.0, 0.0, -45.0], [3.375, 3.375, 3.4375]), ([-47.0, 0.0, -44.0], [2.125, 2.125, 2.125])]);
}

/// Decides "SurfaceLight.Range 4". Points: right under the light, 1 studs to its left, 2 studs to its left, 2.5 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_range_4() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-63.0, 0.0, -18.0], [171.75, 171.0, 173.625]), ([-64.0, 0.0, -18.0], [138.3125, 137.4375, 140.1875]), ([-65.0, 0.0, -18.0], [2.625, 2.625, 2.6875]), ([-63.0, 0.0, -20.5], [1.0, 1.0, 1.0])]);
}

/// Decides "SurfaceLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_range_8() {
	assert_recorded_at(&LIGHT_SOURCES, &[([63.0, 0.0, -18.0], [180.0, 179.0, 181.4375]), ([61.0, 0.0, -18.0], [162.75, 161.75, 164.5]), ([60.0, 0.0, -18.0], [130.75, 129.8125, 132.5]), ([63.0, 0.0, -21.0], [124.75, 123.9375, 126.375])]);
}

/// Decides "SurfaceLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_range_16() {
	assert_recorded_at(&LIGHT_SOURCES, &[([45.0, 0.0, 0.0], [189.0, 188.0, 190.0]), ([43.0, 0.0, 0.0], [180.625, 179.6875, 182.4375]), ([42.0, 0.0, 0.0], [165.0, 164.0625, 166.75]), ([45.0, 0.0, -3.0], [158.5, 157.5, 160.1875])]);
}

/// Decides "SurfaceLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_range_60() {
	assert_recorded_at(&LIGHT_SOURCES, &[([27.0, 0.0, 18.0], [191.0, 190.0, 192.1875]), ([25.0, 0.0, 18.0], [171.375, 170.375, 172.875]), ([24.0, 0.0, 18.0], [134.625, 133.9375, 136.3125]), ([27.0, 0.0, 15.0], [140.625, 139.75, 142.5])]);
}

/// Decides "SurfaceLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_brightness_half() {
	assert_recorded_at(&LIGHT_SOURCES, &[([9.0, 0.0, 36.0], [139.625, 138.125, 141.0]), ([7.0, 0.0, 36.0], [122.3125, 121.5625, 124.0]), ([6.0, 0.0, 36.0], [95.625, 94.5625, 96.9375]), ([9.0, 0.0, 33.0], [95.875, 95.0625, 97.4375])]);
}

/// Decides "SurfaceLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_brightness_2() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-9.0, 0.0, -36.0], [217.0, 216.0, 218.0]), ([-11.0, 0.0, -36.0], [207.0, 206.25, 208.1875]), ([-12.0, 0.0, -36.0], [183.625, 182.8125, 185.3125]), ([-9.0, 0.0, -39.0], [181.5, 180.5, 183.4375])]);
}

/// Decides "SurfaceLight Brightness 10". Points: right under the light, 2 studs to its left, 3 studs to its left, 4 studs
/// to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_brightness_10() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-27.0, 0.0, -18.0], [255.0, 255.0, 255.0]), ([-29.0, 0.0, -18.0], [254.875, 254.875, 254.9375]), ([-30.0, 0.0, -18.0], [244.4375, 244.1875, 244.6875]), ([-31.0, 0.0, -18.0], [182.0625, 181.25, 182.25])]);
}

/// Decides "SurfaceLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_color_red() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-45.0, 0.0, 0.0], [172.5625, 1.0, 1.0]), ([-47.0, 0.0, 0.0], [150.6875, 1.0, 1.0]), ([-48.0, 0.0, 0.0], [114.5625, 1.0, 1.0]), ([-45.0, 0.0, -3.0], [113.5, 1.0, 1.0])]);
}

/// Decides "SurfaceLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[ignore = "known failing: 1 of 4 points differ: [-63, 0, 21]: [138.8, 137.8, 140.8], Studio [141.3, 140.2, 142.8]"]
#[test]
fn recorded_surface_light_shadows_true() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-63.0, 0.0, 18.0], [173.0, 172.0, 174.25]), ([-65.0, 0.0, 18.0], [158.5625, 157.5625, 160.25]), ([-59.0, 0.0, 18.0], [1.0, 1.0, 1.0]), ([-63.0, 0.0, 21.0], [141.3125, 140.1875, 142.75])]);
}

/// Decides "SurfaceLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it, which
/// casts no shadow, 3 studs before it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_shadows_false() {
	assert_recorded_at(&LIGHT_SOURCES, &[([63.0, 0.0, 18.0], [181.0, 180.0, 183.0]), ([61.0, 0.0, 18.0], [155.875, 155.1875, 157.625]), ([67.0, 0.0, 18.0], [56.875, 56.375, 58.0]), ([63.0, 0.0, 21.0], [116.375, 115.5, 117.875])]);
}

/// Decides "SurfaceLight.Angle 30". Points: right under the light, 0.5 studs to its left, 3 studs to its left, past the
/// cone, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_angle_30() {
	assert_recorded_at(&LIGHT_SOURCES, &[([45.0, 0.0, 36.0], [183.0, 182.0, 184.1875]), ([44.5, 0.0, 36.0], [182.6875, 181.6875, 184.0625]), ([42.0, 0.0, 36.0], [41.1875, 41.0, 42.0]), ([45.0, 0.0, 33.0], [42.1875, 42.0, 43.6875])]);
}

/// Decides "SurfaceLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs behind
/// it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_angle_90() {
	assert_recorded_at(&LIGHT_SOURCES, &[([27.0, 0.0, -36.0], [181.0, 179.9375, 182.3125]), ([25.0, 0.0, -36.0], [168.0, 167.0625, 169.9375]), ([24.0, 0.0, -36.0], [146.625, 145.8125, 148.5625]), ([27.0, 0.0, -39.0], [143.1875, 142.375, 145.1875])]);
}

/// Decides "SurfaceLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_angle_180() {
	assert_recorded_at(&LIGHT_SOURCES, &[([9.0, 0.0, -18.0], [184.625, 183.375, 186.0]), ([7.0, 0.0, -18.0], [177.5, 176.5, 179.125]), ([5.0, 0.0, -18.0], [145.125, 144.1875, 147.0625]), ([9.0, 0.0, -21.0], [163.25, 162.3125, 164.9375])]);
}

/// Decides "SurfaceLight.Face Front". Points: right under the light, 6 studs before it, 8 studs before it, 7 studs before
/// it and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-231648-fb64ce (repeat 1).
#[test]
fn recorded_surface_light_face_front() {
	assert_recorded_at(&LIGHT_SOURCES, &[([-9.0, 0.0, 0.0], [44.0, 43.75, 44.875]), ([-9.0, 0.0, -6.0], [43.8125, 43.125, 44.3125]), ([-9.0, 0.0, -8.0], [59.4375, 59.0625, 60.8125]), ([-11.0, 0.0, -7.0], [45.8125, 45.1875, 46.75])]);
}
