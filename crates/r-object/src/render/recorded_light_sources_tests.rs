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
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -42.0], [69.2, 68.7, 68.9]), ([-37.0, -42.0], [68.5, 68.0, 68.1]), ([-39.0, -42.0], [60.2, 59.6, 59.9]), ([-35.0, -45.0], [47.8, 47.3, 47.9])]);
}

/// Decides "PointLight.Range 8". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -42.0], [183.7, 182.8, 185.3]), ([-23.0, -42.0], [172.5, 171.6, 174.2]), ([-25.0, -42.0], [156.1, 155.2, 157.9]), ([-21.0, -45.0], [167.3, 166.3, 169.1])]);
}

/// Decides "PointLight.Range 16". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -42.0], [187.9, 186.9, 189.3]), ([-9.0, -42.0], [178.8, 178.1, 180.6]), ([-11.0, -42.0], [163.5, 162.6, 165.4]), ([-7.0, -45.0], [173.9, 173.1, 175.7])]);
}

/// Decides "PointLight.Range 60". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -42.0], [174.8, 173.9, 176.7]), ([5.0, -42.0], [179.9, 179.0, 181.6]), ([3.0, -42.0], [175.2, 174.3, 177.1]), ([7.0, -45.0], [155.2, 154.3, 157.1])]);
}

/// Decides "PointLight Brightness 0.5". Points: right under the light, 2 studs to its left, 4 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -42.0], [151.1, 149.9, 152.8]), ([19.0, -42.0], [149.2, 148.4, 151.4]), ([17.0, -42.0], [145.1, 144.1, 147.0]), ([21.0, -45.0], [138.5, 137.6, 140.3])]);
}

/// Decides "PointLight Brightness 2". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -42.0], [218.7, 218.0, 219.9]), ([33.0, -42.0], [213.6, 213.0, 215.0]), ([31.0, -42.0], [203.1, 202.2, 204.5]), ([35.0, -45.0], [206.4, 205.5, 207.9])]);
}

/// Decides "PointLight Brightness 10". Points: right under the light, 4 studs to its left, 8 studs to its left, 9.5
/// studs to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -28.0], [255.0, 255.0, 255.0]), ([-39.0, -28.0], [255.0, 255.0, 255.0]), ([-43.0, -28.0], [245.1, 244.9, 245.5]), ([-44.5, -28.0], [215.9, 215.1, 216.9])]);
}

/// Decides "PointLight Color red". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "pending Studio recording audit-light-sources on its new layout: within 2 of 255 only since the constants were refitted, after a discarded trial had seen this recording"]
fn recorded_point_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -28.0], [180.0, 43.5, 44.8]), ([-23.0, -28.0], [173.9, 50.1, 51.0]), ([-25.0, -28.0], [215.2, 187.9, 190.0]), ([-21.0, -31.0], [165.6, 44.3, 45.6])]);
}

/// Decides "PointLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -28.0], [190.6, 189.9, 192.0]), ([-9.0, -28.0], [180.2, 179.5, 182.0]), ([-4.0, -28.0], [79.9, 79.1, 81.1]), ([-7.0, -31.0], [209.5, 209.0, 210.5])]);
}

/// Decides "PointLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_point_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -28.0], [202.7, 202.2, 203.8]), ([5.0, -28.0], [194.6, 194.1, 196.1]), ([10.0, -28.0], [179.5, 178.7, 181.4]), ([7.0, -31.0], [202.9, 202.4, 204.1])]);
}

/// Decides "SpotLight.Range 4". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_range_4() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -28.0], [61.4, 60.7, 62.3]), ([19.0, -28.0], [64.6, 63.9, 65.5]), ([18.0, -28.0], [67.7, 66.9, 68.9]), ([21.0, -31.0], [66.4, 65.8, 67.7])]);
}

/// Decides "SpotLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -28.0], [178.5, 177.5, 180.1]), ([33.0, -28.0], [118.7, 117.8, 120.4]), ([32.0, -28.0], [66.4, 65.8, 67.7]), ([35.0, -31.0], [71.8, 71.1, 73.0])]);
}

/// Decides "SpotLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs behind the light it draws 185.1 where Studio has 175.2"]
fn recorded_spot_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, -14.0], [185.9, 185.0, 186.9]), ([-37.0, -14.0], [119.9, 119.1, 120.6]), ([-38.0, -14.0], [56.4, 56.0, 56.5]), ([-35.0, -17.0], [175.2, 174.2, 173.5])]);
}

/// Decides "SpotLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs to the left of the light it draws 55.1 where Studio has 58.6"]
fn recorded_spot_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, -14.0], [177.4, 176.4, 179.1]), ([-23.0, -14.0], [113.7, 112.7, 115.1]), ([-24.0, -14.0], [58.6, 57.9, 59.2]), ([-21.0, -17.0], [63.6, 59.8, 61.5])]);
}

/// Decides "SpotLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, -14.0], [135.2, 133.9, 136.9]), ([-9.0, -14.0], [83.8, 82.9, 85.1]), ([-10.0, -14.0], [50.2, 49.4, 50.9]), ([-7.0, -17.0], [60.4, 59.9, 61.6])]);
}

/// Decides "SpotLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "pending Studio recording audit-light-sources on its new layout: within 2 of 255 only since the constants were refitted, after a discarded trial had seen this recording"]
fn recorded_spot_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, -14.0], [220.7, 220.1, 221.7]), ([5.0, -14.0], [166.1, 165.2, 167.6]), ([4.0, -14.0], [102.5, 101.9, 103.8]), ([7.0, -17.0], [113.1, 112.6, 114.4])]);
}

/// Decides "SpotLight Brightness 10". Points: right under the light, 2 studs to its left, 3 studs to its left, 4 studs
/// to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 4 studs to the left of the light it draws 79.0 where Studio has 75.6"]
fn recorded_spot_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, -14.0], [255.0, 255.0, 255.0]), ([19.0, -14.0], [244.4, 244.1, 244.6]), ([18.0, -14.0], [187.4, 186.4, 188.3]), ([17.0, -14.0], [75.6, 74.8, 75.6])]);
}

/// Decides "SpotLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, -14.0], [177.1, 33.4, 34.3]), ([33.0, -14.0], [114.9, 34.2, 35.1]), ([32.0, -14.0], [57.4, 35.2, 36.2]), ([35.0, -17.0], [58.5, 34.9, 35.9])]);
}

/// Decides "SpotLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 0.0], [170.7, 169.8, 172.1]), ([-37.0, 0.0], [93.8, 93.1, 95.6]), ([-32.0, 0.0], [1.9, 1.9, 2.0]), ([-35.0, -3.0], [19.9, 19.8, 20.4])]);
}

/// Decides "SpotLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 0.0], [172.6, 171.6, 174.2]), ([-23.0, 0.0], [99.6, 98.7, 101.2]), ([-18.0, 0.0], [40.9, 40.4, 41.7]), ([-21.0, -3.0], [39.2, 38.8, 39.9])]);
}

/// Decides "SpotLight.Angle 30". Points: right under the light, half a stud to its left, 2 studs to its left, past the
/// cone, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_angle_30() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 0.0], [172.6, 171.6, 174.5]), ([-7.5, 0.0], [135.3, 134.2, 136.8]), ([-9.0, 0.0], [28.9, 28.6, 29.5]), ([-7.0, -3.0], [34.8, 34.2, 35.1])]);
}

/// Decides "SpotLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 3 studs to the left of the light it draws 66.6 where Studio has 64.5"]
fn recorded_spot_light_angle_90() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 0.0], [180.0, 179.1, 181.8]), ([5.0, 0.0], [116.3, 115.6, 117.9]), ([4.0, 0.0], [64.5, 64.1, 65.8]), ([7.0, -3.0], [65.9, 65.5, 67.1])]);
}

/// Decides "SpotLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_angle_180() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 0.0], [177.6, 176.4, 179.0]), ([19.0, 0.0], [154.8, 153.9, 156.7]), ([17.0, 0.0], [111.6, 110.6, 113.1]), ([21.0, -3.0], [131.8, 130.9, 133.6])]);
}

/// Decides "SpotLight.Face Front". Points: right under the light, 5 studs before it, 7 studs before it, 6 studs before
/// it and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_spot_light_face_front() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 0.0], [10.9, 10.8, 11.2]), ([35.0, -5.0], [34.2, 33.6, 34.8]), ([35.0, -7.0], [67.3, 66.9, 68.8]), ([33.0, -6.0], [45.9, 45.4, 46.6])]);
}

/// Decides "SurfaceLight.Range 4". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_4() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 14.0], [99.7, 99.0, 101.1]), ([-37.0, 14.0], [12.6, 12.4, 13.0]), ([-38.0, 14.0], [1.4, 1.4, 1.4]), ([-35.0, 11.0], [1.0, 1.0, 1.0])]);
}

/// Decides "SurfaceLight.Range 8". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_8() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 14.0], [171.8, 171.0, 173.8]), ([-23.0, 14.0], [122.4, 121.6, 124.2]), ([-24.0, 14.0], [41.9, 41.5, 42.8]), ([-21.0, 11.0], [36.7, 36.5, 37.6])]);
}

/// Decides "SurfaceLight.Range 16". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_16() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 14.0], [172.0, 171.0, 174.0]), ([-9.0, 14.0], [119.6, 118.6, 121.4]), ([-10.0, 14.0], [38.8, 38.3, 39.4]), ([-7.0, 11.0], [39.1, 38.6, 39.7])]);
}

/// Decides "SurfaceLight.Range 60". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_range_60() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 14.0], [172.0, 171.0, 174.0]), ([5.0, 14.0], [123.6, 122.4, 125.0]), ([4.0, 14.0], [42.9, 42.6, 44.1]), ([7.0, 11.0], [41.8, 41.3, 42.9])]);
}

/// Decides "SurfaceLight Brightness 0.5". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_brightness_half() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 14.0], [119.0, 118.4, 121.0]), ([19.0, 14.0], [74.2, 73.5, 75.5]), ([18.0, 14.0], [21.6, 21.2, 21.9]), ([21.0, 11.0], [22.8, 22.4, 23.1])]);
}

/// Decides "SurfaceLight Brightness 2". Points: right under the light, 2 studs to its left, 3 studs to its left, 3
/// studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_brightness_2() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 14.0], [216.0, 215.0, 217.0]), ([33.0, 14.0], [175.8, 174.9, 177.6]), ([32.0, 14.0], [73.9, 73.3, 75.4]), ([35.0, 11.0], [65.6, 64.8, 66.6])]);
}

/// Decides "SurfaceLight Brightness 10". Points: right under the light, 2 studs to its left, 3 studs to its left, 4
/// studs to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
#[ignore = "known failing: 4 studs to the left of the light it draws 82.3 where Studio has 73.4"]
fn recorded_surface_light_brightness_10() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 28.0], [255.0, 255.0, 255.0]), ([-37.0, 28.0], [253.2, 253.1, 253.2]), ([-38.0, 28.0], [214.0, 213.6, 214.4]), ([-39.0, 28.0], [73.4, 72.8, 71.9])]);
}

/// Decides "SurfaceLight Color red". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_color_red() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 28.0], [172.1, 1.0, 1.0]), ([-23.0, 28.0], [124.4, 1.0, 1.0]), ([-24.0, 28.0], [42.6, 1.0, 1.0]), ([-21.0, 25.0], [40.3, 1.0, 1.0])]);
}

/// Decides "SurfaceLight Shadows true". Points: right under the light, 2 studs to its left, in the shadow of the post
/// beside it, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_shadows_true() {
	assert_recorded(&LIGHT_SOURCES, &[([-7.0, 28.0], [172.2, 171.2, 174.0]), ([-9.0, 28.0], [120.9, 120.0, 122.6]), ([-4.0, 28.0], [1.0, 1.0, 1.0]), ([-7.0, 25.0], [40.3, 39.9, 41.0])]);
}

/// Decides "SurfaceLight Shadows false". Points: right under the light, 2 studs to its left, past the post beside it,
/// which casts no shadow, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_shadows_false() {
	assert_recorded(&LIGHT_SOURCES, &[([7.0, 28.0], [172.4, 171.4, 174.0]), ([5.0, 28.0], [123.4, 122.3, 124.9]), ([10.0, 28.0], [38.4, 38.1, 39.2]), ([7.0, 25.0], [40.2, 39.9, 41.1])]);
}

/// Decides "SurfaceLight.Angle 30". Points: right under the light, half a stud to its left, 2 studs to its left, past
/// the cone, 3 studs behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_30() {
	assert_recorded(&LIGHT_SOURCES, &[([21.0, 28.0], [172.1, 171.2, 174.0]), ([20.5, 28.0], [171.4, 170.4, 173.2]), ([19.0, 28.0], [1.0, 1.0, 1.0]), ([21.0, 25.0], [1.0, 1.0, 1.0])]);
}

/// Decides "SurfaceLight.Angle 90". Points: right under the light, 2 studs to its left, 3 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_90() {
	assert_recorded(&LIGHT_SOURCES, &[([35.0, 28.0], [172.0, 171.0, 174.0]), ([33.0, 28.0], [122.1, 121.4, 124.1]), ([32.0, 28.0], [39.1, 38.6, 39.8]), ([35.0, 25.0], [40.2, 39.9, 41.1])]);
}

/// Decides "SurfaceLight.Angle 180". Points: right under the light, 2 studs to its left, 4 studs to its left, 3 studs
/// behind it.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_angle_180() {
	assert_recorded(&LIGHT_SOURCES, &[([-35.0, 42.0], [173.0, 172.0, 174.4]), ([-37.0, 42.0], [158.1, 157.2, 160.0]), ([-39.0, 42.0], [102.9, 102.0, 104.6]), ([-35.0, 39.0], [134.8, 133.7, 136.4])]);
}

/// Decides "SurfaceLight.Face Front". Points: right under the light, 5 studs before it, 7 studs before it, 6 studs
/// before it and 2 to its left.
/// Recording: 3d-light/audit-light-sources/2026-12-17-024414-f7abdd (repeat 1).
#[test]
fn recorded_surface_light_face_front() {
	assert_recorded(&LIGHT_SOURCES, &[([-21.0, 42.0], [1.0, 1.0, 1.0]), ([-21.0, 37.0], [20.5, 20.1, 21.1]), ([-21.0, 35.0], [57.8, 57.4, 59.1]), ([-23.0, 36.0], [30.9, 30.4, 31.5])]);
}
