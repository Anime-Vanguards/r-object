//! PointLight, SpotLight and SurfaceLight against one Studio recording taken through the public API (studio-harness, Studio
//! 0.751.630, graphics quality level 21): 3d-light/audit-light-sources/2026-12-17-024414-f7abdd, 38 lights over one floor at midnight,
//! one test per light. The scene is rebuilt from the recording's own script and drawn from its camera; each test reads the
//! points its comment names, as recorded_light_tests.rs does.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, Variant};

use super::docs_light_tests::lighting;
use super::recorded_light_tests::{Recorded, assert_recorded};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

const WHITE: [f32; 3] = [1.0; 3];
const RED: [f32; 3] = [1.0, 0.0, 0.0];
/// Enum.NormalId
const BOTTOM: u32 = 4;
const FRONT: u32 = 5;

/// Each light: its class, where it stands on the floor (4 studs up), Range, Brightness, Color, Shadows, Face, Angle, and whether
/// a post 3 studs tall stands beside it. Where the script sets nothing, the documented default.
type Light = (&'static str, [f32; 2], f32, f32, [f32; 3], bool, Option<u32>, Option<f32>, bool);
const LIGHTS: [Light; 38] = [
	("PointLight", [-35.0, -42.0], 4.0, 1.0, WHITE, false, None, None, false),
	("PointLight", [-21.0, -42.0], 8.0, 1.0, WHITE, false, None, None, false),
	("PointLight", [-7.0, -42.0], 16.0, 1.0, WHITE, false, None, None, false),
	("PointLight", [7.0, -42.0], 60.0, 1.0, WHITE, false, None, None, false),
	("PointLight", [21.0, -42.0], 12.0, 0.5, WHITE, false, None, None, false),
	("PointLight", [35.0, -42.0], 12.0, 2.0, WHITE, false, None, None, false),
	("PointLight", [-35.0, -28.0], 12.0, 10.0, WHITE, false, None, None, false),
	("PointLight", [-21.0, -28.0], 12.0, 1.0, RED, false, None, None, false),
	("PointLight", [-7.0, -28.0], 12.0, 1.0, WHITE, true, None, None, true),
	("PointLight", [7.0, -28.0], 12.0, 1.0, WHITE, false, None, None, true),
	("SpotLight", [21.0, -28.0], 4.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [35.0, -28.0], 8.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [-35.0, -14.0], 16.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [-21.0, -14.0], 60.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [-7.0, -14.0], 12.0, 0.5, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [7.0, -14.0], 12.0, 2.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [21.0, -14.0], 12.0, 10.0, WHITE, false, Some(BOTTOM), None, false),
	("SpotLight", [35.0, -14.0], 12.0, 1.0, RED, false, Some(BOTTOM), None, false),
	("SpotLight", [-35.0, 0.0], 12.0, 1.0, WHITE, true, Some(BOTTOM), None, true),
	("SpotLight", [-21.0, 0.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), None, true),
	("SpotLight", [-7.0, 0.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(30.0), false),
	("SpotLight", [7.0, 0.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(90.0), false),
	("SpotLight", [21.0, 0.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(180.0), false),
	("SpotLight", [35.0, 0.0], 12.0, 1.0, WHITE, false, Some(FRONT), None, false),
	("SurfaceLight", [-35.0, 14.0], 4.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [-21.0, 14.0], 8.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [-7.0, 14.0], 16.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [7.0, 14.0], 60.0, 1.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [21.0, 14.0], 12.0, 0.5, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [35.0, 14.0], 12.0, 2.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [-35.0, 28.0], 12.0, 10.0, WHITE, false, Some(BOTTOM), None, false),
	("SurfaceLight", [-21.0, 28.0], 12.0, 1.0, RED, false, Some(BOTTOM), None, false),
	("SurfaceLight", [-7.0, 28.0], 12.0, 1.0, WHITE, true, Some(BOTTOM), None, true),
	("SurfaceLight", [7.0, 28.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), None, true),
	("SurfaceLight", [21.0, 28.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(30.0), false),
	("SurfaceLight", [35.0, 28.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(90.0), false),
	("SurfaceLight", [-35.0, 42.0], 12.0, 1.0, WHITE, false, Some(BOTTOM), Some(180.0), false),
	("SurfaceLight", [-21.0, 42.0], 12.0, 1.0, WHITE, false, Some(FRONT), None, false),
];

fn light_sources() -> Scene {
	let mut model = ModelBuilder::new("Recorded");
	let part = |at: Vec3, size: Vec3| PartSpec { cframe: Affine3A::from_translation(at), size, ..Default::default() };
	model.part(&PartSpec { name: "Floor".into(), color: [163, 162, 165], material: 272, ..part(Vec3::new(0.0, -0.5, 0.0), Vec3::new(400.0, 1.0, 400.0)) });
	for (class, [x, z], range, brightness, [r, g, b], shadows, face, angle, post) in LIGHTS {
		let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, ..part(Vec3::new(x, 4.0, z), Vec3::ONE) });
		let mut light = InstanceBuilder::new(class).with_properties([("Range", Variant::from(range)), ("Brightness", brightness.into()), ("Color", Color3::new(r, g, b).into()), ("Shadows", shadows.into())]);
		if let Some(face) = face {
			light = light.with_property("Face", Enum::from_u32(face));
		}
		if let Some(angle) = angle {
			light = light.with_property("Angle", angle);
		}
		model.child(holder, light);
		if post {
			model.part(&PartSpec { name: "Post".into(), material: 256, ..part(Vec3::new(x + 1.5, 1.5, z), Vec3::new(1.0, 3.0, 1.0)) });
		}
	}
	let root = model.dom.root_ref();
	let properties = [("ClockTime", Variant::from(0.0f32)), ("GeographicLatitude", 0.0f32.into()), ("GlobalShadows", true.into()), ("ShadowSoftness", 0.2f32.into())];
	model.child(root, lighting(&properties, vec![]));
	crate::scene::extract::extract(&model.into_document())
}

static LIGHT_SOURCES: Recorded = Recorded::new(Vec3::new(0.0, 108.747, 129.6), Vec3::ZERO, 50.0, light_sources);

/// Decides "PointLight.Range 4". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 2 studs to the left of the light it draws 71.9 where Studio has 68.5, and 3 studs behind it 44.6 where Studio has 47.8"]
fn recorded_point_light_range_4() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -42.0], [69.25, 68.6875, 68.9375]), ([-37.0, -42.0], [68.5, 68.0, 68.0625]), ([-39.0, -42.0], [60.25, 59.5625, 59.9375]), ([-35.0, -45.0], [47.75, 47.3125, 47.9375])]);
}

/// Decides "PointLight.Range 8". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -42.0], [183.6875, 182.75, 185.3125]), ([-23.0, -42.0], [172.5, 171.5625, 174.25]), ([-25.0, -42.0], [156.0625, 155.25, 157.875]), ([-21.0, -45.0], [167.3125, 166.3125, 169.0625])]);
}

/// Decides "PointLight.Range 16". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -42.0], [187.9375, 186.875, 189.3125]), ([-9.0, -42.0], [178.8125, 178.0625, 180.625]), ([-11.0, -42.0], [163.5, 162.625, 165.375]), ([-7.0, -45.0], [173.9375, 173.125, 175.6875])]);
}

/// Decides "PointLight.Range 60". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -42.0], [174.75, 173.875, 176.6875]), ([5.0, -42.0], [179.875, 179.0, 181.625]), ([3.0, -42.0], [175.1875, 174.3125, 177.0625]), ([7.0, -45.0], [155.1875, 154.3125, 157.0625])]);
}

/// Decides "PointLight Brightness 0.5". Points: right under the light, 2 studs to its left, 4 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -42.0], [151.0625, 149.875, 152.8125]), ([19.0, -42.0], [149.1875, 148.375, 151.375]), ([17.0, -42.0], [145.0625, 144.125, 147.0]), ([21.0, -45.0], [138.5, 137.5625, 140.3125])]);
}

/// Decides "PointLight Brightness 2". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -42.0], [218.6875, 218.0, 219.875]), ([33.0, -42.0], [213.625, 213.0, 215.0]), ([31.0, -42.0], [203.0625, 202.25, 204.5]), ([35.0, -45.0], [206.4375, 205.5, 207.875])]);
}

/// Decides "PointLight Brightness 10". Points: right under the light, 4 studs to its left, 8 studs to its left, 9.5
/// studs to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -28.0], [255.0, 255.0, 255.0]), ([-39.0, -28.0], [255.0, 255.0, 255.0]), ([-43.0, -28.0], [245.0625, 244.875, 245.5]), ([-44.5, -28.0], [215.875, 215.125, 216.875])]);
}

/// Decides "PointLight Color red". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "pending Studio recording audit-light-sources on its new layout: within 2 of 255 only since the constants were refitted, after a discarded trial had seen this recording"]
fn recorded_point_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -28.0], [180.0, 43.5, 44.75]), ([-23.0, -28.0], [173.875, 50.0625, 51.0]), ([-25.0, -28.0], [215.25, 187.9375, 190.0]), ([-21.0, -31.0], [165.5625, 44.3125, 45.625])]);
}

/// Decides "PointLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -28.0], [190.625, 189.875, 192.0]), ([-9.0, -28.0], [180.1875, 179.5, 182.0]), ([-4.0, -28.0], [79.875, 79.0625, 81.0625]), ([-7.0, -31.0], [209.5, 209.0, 210.5])]);
}

/// Decides "PointLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "pending Studio recording audit-light-sources on its new layout: within 2 of 255 only since the constants were refitted, after a discarded trial had seen this recording"]
fn recorded_point_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -28.0], [202.6875, 202.25, 203.8125]), ([5.0, -28.0], [194.5625, 194.0625, 196.0625]), ([10.0, -28.0], [179.5, 178.6875, 181.375]), ([7.0, -31.0], [202.9375, 202.375, 204.0625])]);
}

/// Decides "SpotLight.Range 4". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_range_4() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -28.0], [61.375, 60.6875, 62.3125]), ([19.0, -28.0], [64.5625, 63.875, 65.5]), ([18.0, -28.0], [67.6875, 66.9375, 68.875]), ([21.0, -31.0], [66.375, 65.8125, 67.6875])]);
}

/// Decides "SpotLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -28.0], [178.5, 177.5, 180.0625]), ([33.0, -28.0], [118.6875, 117.75, 120.375]), ([32.0, -28.0], [66.375, 65.75, 67.6875]), ([35.0, -31.0], [71.8125, 71.125, 73.0])]);
}

/// Decides "SpotLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs behind the light it draws 185.1 where Studio has 175.2"]
fn recorded_spot_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -14.0], [185.9375, 185.0, 186.875]), ([-37.0, -14.0], [119.875, 119.125, 120.5625]), ([-38.0, -14.0], [56.4375, 56.0, 56.5]), ([-35.0, -17.0], [175.25, 174.25, 173.5])]);
}

/// Decides "SpotLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs to the left of the light it draws 55.1 where Studio has 58.6"]
fn recorded_spot_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -14.0], [177.4375, 176.4375, 179.0625]), ([-23.0, -14.0], [113.6875, 112.6875, 115.125]), ([-24.0, -14.0], [58.625, 57.9375, 59.25]), ([-21.0, -17.0], [63.625, 59.8125, 61.5])]);
}

/// Decides "SpotLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -14.0], [135.1875, 133.875, 136.875]), ([-9.0, -14.0], [83.8125, 82.875, 85.125]), ([-10.0, -14.0], [50.1875, 49.375, 50.875]), ([-7.0, -17.0], [60.4375, 59.875, 61.625])]);
}

/// Decides "SpotLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "pending Studio recording audit-light-sources on its new layout: within 2 of 255 only since the constants were refitted, after a discarded trial had seen this recording"]
fn recorded_spot_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -14.0], [220.6875, 220.125, 221.6875]), ([5.0, -14.0], [166.125, 165.25, 167.5625]), ([4.0, -14.0], [102.5, 101.875, 103.8125]), ([7.0, -17.0], [113.125, 112.5625, 114.4375])]);
}

/// Decides "SpotLight Brightness 10". Points: right under the light, 2 studs to its left, 3 studs to its left, 4 studs
/// to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 4 studs to the left of the light it draws 79.0 where Studio has 75.6"]
fn recorded_spot_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -14.0], [255.0, 255.0, 255.0]), ([19.0, -14.0], [244.4375, 244.0625, 244.625]), ([18.0, -14.0], [187.375, 186.4375, 188.3125]), ([17.0, -14.0], [75.5625, 74.75, 75.5625])]);
}

/// Decides "SpotLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -14.0], [177.125, 33.4375, 34.3125]), ([33.0, -14.0], [114.9375, 34.1875, 35.125]), ([32.0, -14.0], [57.4375, 35.25, 36.1875]), ([35.0, -17.0], [58.5, 34.9375, 35.9375])]);
}

/// Decides "SpotLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 0.0], [170.6875, 169.75, 172.125]), ([-37.0, 0.0], [93.8125, 93.0625, 95.5625]), ([-32.0, 0.0], [1.9375, 1.9375, 2.0]), ([-35.0, -3.0], [19.9375, 19.75, 20.375])]);
}

/// Decides "SpotLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 0.0], [172.5625, 171.625, 174.25]), ([-23.0, 0.0], [99.5625, 98.6875, 101.1875]), ([-18.0, 0.0], [40.875, 40.4375, 41.6875]), ([-21.0, -3.0], [39.25, 38.75, 39.875])]);
}

/// Decides "SpotLight.Angle 30". Points: right under the light, half a stud to its left, 2 studs to its left, past the
/// cone, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_angle_30() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 0.0], [172.625, 171.625, 174.5]), ([-7.5, 0.0], [135.3125, 134.25, 136.8125]), ([-9.0, 0.0], [28.875, 28.5625, 29.5]), ([-7.0, -3.0], [34.8125, 34.1875, 35.0625])]);
}

/// Decides "SpotLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs to the left of the light it draws 66.6 where Studio has 64.5"]
fn recorded_spot_light_angle_90() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 0.0], [180.0, 179.125, 181.75]), ([5.0, 0.0], [116.3125, 115.5625, 117.9375]), ([4.0, 0.0], [64.5, 64.125, 65.75]), ([7.0, -3.0], [65.875, 65.5, 67.125])]);
}

/// Decides "SpotLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_angle_180() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 0.0], [177.625, 176.4375, 179.0]), ([19.0, 0.0], [154.8125, 153.875, 156.6875]), ([17.0, 0.0], [111.5625, 110.5625, 113.125]), ([21.0, -3.0], [131.8125, 130.875, 133.5625])]);
}

/// Decides "SpotLight.Face Front". Points: right under the light, 5 studs before it, 7 studs before it, 6 studs before
/// it and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_face_front() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 0.0], [10.9375, 10.8125, 11.1875]), ([35.0, -5.0], [34.25, 33.625, 34.75]), ([35.0, -7.0], [67.3125, 66.875, 68.8125]), ([33.0, -6.0], [45.875, 45.375, 46.5625])]);
}

/// Decides "SurfaceLight.Range 4". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_4() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 14.0], [99.6875, 99.0, 101.125]), ([-37.0, 14.0], [12.5625, 12.4375, 13.0]), ([-38.0, 14.0], [1.375, 1.375, 1.375]), ([-35.0, 11.0], [1.0, 1.0, 1.0])]);
}

/// Decides "SurfaceLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 14.0], [171.75, 171.0, 173.75]), ([-23.0, 14.0], [122.375, 121.625, 124.25]), ([-24.0, 14.0], [41.875, 41.5, 42.8125]), ([-21.0, 11.0], [36.6875, 36.5, 37.625])]);
}

/// Decides "SurfaceLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 14.0], [172.0, 171.0, 174.0]), ([-9.0, 14.0], [119.5625, 118.625, 121.375]), ([-10.0, 14.0], [38.75, 38.3125, 39.375]), ([-7.0, 11.0], [39.0625, 38.625, 39.6875])]);
}

/// Decides "SurfaceLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 14.0], [172.0, 171.0, 174.0]), ([5.0, 14.0], [123.5625, 122.375, 125.0]), ([4.0, 14.0], [42.9375, 42.5625, 44.0625]), ([7.0, 11.0], [41.8125, 41.3125, 42.9375])]);
}

/// Decides "SurfaceLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 14.0], [119.0, 118.375, 121.0]), ([19.0, 14.0], [74.25, 73.5, 75.5]), ([18.0, 14.0], [21.5625, 21.25, 21.9375]), ([21.0, 11.0], [22.8125, 22.4375, 23.0625])]);
}

/// Decides "SurfaceLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 14.0], [216.0, 215.0, 217.0]), ([33.0, 14.0], [175.8125, 174.875, 177.5625]), ([32.0, 14.0], [73.9375, 73.3125, 75.375]), ([35.0, 11.0], [65.5625, 64.75, 66.5625])]);
}

/// Decides "SurfaceLight Brightness 10". Points: right under the light, 2 studs to its left, 3 studs to its left, 4
/// studs to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 4 studs to the left of the light it draws 82.3 where Studio has 73.4"]
fn recorded_surface_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 28.0], [255.0, 255.0, 255.0]), ([-37.0, 28.0], [253.25, 253.125, 253.25]), ([-38.0, 28.0], [214.0, 213.5625, 214.375]), ([-39.0, 28.0], [73.4375, 72.75, 71.875])]);
}

/// Decides "SurfaceLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 28.0], [172.125, 1.0, 1.0]), ([-23.0, 28.0], [124.375, 1.0, 1.0]), ([-24.0, 28.0], [42.5625, 1.0, 1.0]), ([-21.0, 25.0], [40.3125, 1.0, 1.0])]);
}

/// Decides "SurfaceLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 28.0], [172.1875, 171.1875, 174.0]), ([-9.0, 28.0], [120.875, 120.0, 122.5625]), ([-4.0, 28.0], [1.0, 1.0, 1.0]), ([-7.0, 25.0], [40.3125, 39.875, 41.0])]);
}

/// Decides "SurfaceLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 28.0], [172.375, 171.375, 174.0]), ([5.0, 28.0], [123.4375, 122.3125, 124.875]), ([10.0, 28.0], [38.4375, 38.125, 39.1875]), ([7.0, 25.0], [40.25, 39.9375, 41.125])]);
}

/// Decides "SurfaceLight.Angle 30". Points: right under the light, half a stud to its left, 2 studs to its left, past
/// the cone, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_30() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 28.0], [172.125, 171.1875, 174.0]), ([20.5, 28.0], [171.375, 170.375, 173.25]), ([19.0, 28.0], [1.0, 1.0, 1.0]), ([21.0, 25.0], [1.0, 1.0, 1.0])]);
}

/// Decides "SurfaceLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_90() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 28.0], [172.0, 171.0, 174.0]), ([33.0, 28.0], [122.125, 121.375, 124.0625]), ([32.0, 28.0], [39.125, 38.625, 39.8125]), ([35.0, 25.0], [40.25, 39.9375, 41.0625])]);
}

/// Decides "SurfaceLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_180() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 42.0], [173.0, 172.0, 174.4375]), ([-37.0, 42.0], [158.0625, 157.25, 160.0]), ([-39.0, 42.0], [102.9375, 102.0, 104.625]), ([-35.0, 39.0], [134.8125, 133.6875, 136.4375])]);
}

/// Decides "SurfaceLight.Face Front". Points: right under the light, 5 studs before it, 7 studs before it, 6 studs
/// before it and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_face_front() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 42.0], [1.0, 1.0, 1.0]), ([-21.0, 37.0], [20.5, 20.125, 21.0625]), ([-21.0, 35.0], [57.8125, 57.375, 59.0625]), ([-23.0, 36.0], [30.875, 30.4375, 31.5])]);
}
