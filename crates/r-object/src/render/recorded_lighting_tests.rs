//! Lighting's properties against recordings of Studio 0.751.0.7511587 and 0.751.630.7511057 at graphics quality level 21, one scene a
//! case: through its public API (studio-harness), or by maintainers with our own automation tool (studio-automation). No light from the sky's
//! images reaches a surface that is read. The points were fixed from the scenes' geometry before any of them was recorded;
//! recorded_light_tests.rs says how a level is read.

use rbx_dom_weak::types::{Color3, Enum};

use super::recorded_light_tests::{Block, Case};
use super::recorded_scenes::Shot;

static LIGHTING_FOGSTART_20: Shot = Shot::installed("audit-lighting-fogstart-lighting-fogstart-20", [0.0, 6.0, 20.0], [0.0, 4.0, -20.0], 70.0);
static LIGHTING_FOGSTART_60: Shot = Shot::installed("audit-lighting-fogstart-lighting-fogstart-60", [0.0, 6.0, 20.0], [0.0, 4.0, -20.0], 70.0);
static LIGHTING_EXTENDLIGHTRANGETO120_TRUE: Shot = Shot::installed("audit-lighting-extendlightrangeto120-lighting-extendlightrangeto120-true", [0.0, 108.747, 129.6], [0.0, 0.0, 0.0], 50.0);
static LIGHTING_ENVIRONMENTDIFFUSESCALE_0_5: Shot = Shot::installed("audit-lighting-environmentdiffusescale-lighting-environmentdiffusescale-0-5", [18.0, 14.0, 18.0], [0.0, 2.0, 0.0], 50.0);
static LIGHTING_ENVIRONMENTSPECULARSCALE_0_5: Shot = Shot::installed("audit-lighting-environmentspecularscale-lighting-environmentspecularscale-0-5", [18.0, 14.0, 18.0], [0.0, 2.0, 0.0], 50.0);

/// Eye, target and vertical field of view
const LAYOUT_1_CAMERA: ([f32; 3], [f32; 3], f32) = ([3.0, 24.0, 30.0], [1.0, 1.0, 0.0], 50.0);
const LAYOUT_1: [Block; 9] = [
	([400.0, 1.0, 400.0], [0.0, -0.5, 0.0], [163, 162, 165], 272),
	([4.0, 4.0, 4.0], [0.0, 2.0, 0.0], [163, 162, 165], 272),
	([6.0, 0.5, 6.0], [-8.0, 6.0, 0.0], [163, 162, 165], 272),
	([8.0, 1.0, 8.0], [11.0, 8.5, -2.0], [163, 162, 165], 272),
	([1.0, 8.0, 8.0], [7.5, 4.0, -2.0], [163, 162, 165], 272),
	([1.0, 8.0, 8.0], [14.5, 4.0, -2.0], [163, 162, 165], 272),
	([6.0, 8.0, 1.0], [11.0, 4.0, -5.5], [163, 162, 165], 272),
	([2.5, 0.2, 2.5], [5.0, 0.1, 8.0], [60, 60, 60], 272),
	([2.5, 0.2, 2.5], [9.0, 0.1, 8.0], [200, 40, 40], 272),
];

/// Decides "Lighting.Ambient (0, 0, 0)". Lighting.Ambient: the hue applied to areas occluded from the sky, such as indoor
/// areas. Points: room, floor; room, back wall; room, right wall; middle of the slab's shadow at 14 o'clock; block, front;
/// open floor, left.
/// Recording: 3d-light/audit-lighting-ambient-lighting-ambient-0-0-0/2026-12-17-233556-a55282 (repeat 3).
#[test]
fn recorded_lighting_ambient_0_0_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Ambient", Color3::new(0.0, 0.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([11.0, 0.0, 0.0], [70.0, 69.3125, 71.375]),
		([11.0, 2.5, -5.0], [66.125, 66.0, 68.0]),
		([14.0, 3.0, -1.0], [65.875, 65.0625, 66.9375]),
		([-4.5, 0.0, 3.0], [70.1875, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.125, 70.0, 72.0]),
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
	]);
}

/// Decides "Lighting.Ambient (255, 0, 0)". Lighting.Ambient: the hue applied to areas occluded from the sky, such as indoor
/// areas. Points: room, floor; room, back wall; room, right wall; middle of the slab's shadow at 14 o'clock; block, front;
/// open floor, left.
/// Recording: 3d-light/audit-lighting-ambient-lighting-ambient-255-0-0/2026-12-17-233645-9b5914 (repeat 2).
#[test]
fn recorded_lighting_ambient_255_0_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Ambient", Color3::new(1.0, 0.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([11.0, 0.0, 0.0], [169.0, 69.3125, 71.375]),
		([11.0, 2.5, -5.0], [169.0, 66.0, 68.0]),
		([14.0, 3.0, -1.0], [169.0, 65.0625, 66.9375]),
		([-4.5, 0.0, 3.0], [169.0, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [169.0, 70.0, 72.0]),
		([-12.0, 0.0, 8.0], [217.4375, 191.0, 193.0]),
	]);
}

/// Decides "Lighting.Ambient (255, 255, 255)". Lighting.Ambient: the hue applied to areas occluded from the sky, such as
/// indoor areas. Points: room, floor; room, back wall; room, right wall; middle of the slab's shadow at 14 o'clock; block,
/// front; open floor, left.
/// Recording: 3d-light/audit-lighting-ambient-lighting-ambient-255-255-255/2026-12-17-233741-1184b8 (repeat 2).
#[test]
fn recorded_lighting_ambient_255_255_255() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Ambient", Color3::new(1.0, 1.0, 1.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([11.0, 0.0, 0.0], [169.0, 168.0, 171.0]),
		([11.0, 2.5, -5.0], [169.0, 168.0, 171.0]),
		([14.0, 3.0, -1.0], [169.0, 168.0, 171.0]),
		([-4.5, 0.0, 3.0], [169.0, 168.0, 171.0]),
		([0.0, 2.5, 2.0], [169.0, 168.0, 171.0]),
		([-12.0, 0.0, 8.0], [217.4375, 217.0, 218.5]),
	]);
}

/// Decides "Lighting.OutdoorAmbient (0, 0, 0)". Lighting.OutdoorAmbient: the hue applied to outdoor areas. Points: open
/// floor, left; open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top; block, front.
/// Recording: automation/3d-light/audit-lighting-outdoorambient-lighting-outdoorambient-0-0-0/2026-12-18-143213-70ec12 and
/// 2026-12-18-160533-306296 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_outdoorambient_0_0_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("OutdoorAmbient", Color3::new(0.0, 0.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [182.75, 181.9375, 183.9375]),
		([-3.0, 0.0, 10.0], [171.0, 170.625, 173.0]),
		([3.0, 0.0, -9.0], [162.0, 161.0, 163.6875]),
		([-4.5, 0.0, 3.0], [25.0, 24.5625, 25.25]),
		([0.5, 4.0, 0.3], [162.875, 161.9375, 164.5]),
		([0.0, 2.5, 2.0], [25.0, 24.5, 25.1875]),
	]);
}

/// Decides "Lighting.OutdoorAmbient (0, 0, 255)". Lighting.OutdoorAmbient: the hue applied to outdoor areas. Points: open
/// floor, left; open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top; block, front.
/// Recording: automation/3d-light/audit-lighting-outdoorambient-lighting-outdoorambient-0-0-255/2026-12-18-143213-143b13
/// and 2026-12-18-160524-9c2def (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_outdoorambient_0_0_255() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("OutdoorAmbient", Color3::new(0.0, 0.0, 1.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [182.75, 181.9375, 218.0]),
		([-3.0, 0.0, 10.0], [171.0, 170.625, 214.0]),
		([3.0, 0.0, -9.0], [162.0, 161.0, 210.5625]),
		([-4.5, 0.0, 3.0], [25.0, 24.5625, 170.0]),
		([0.5, 4.0, 0.3], [162.875, 161.9375, 211.0]),
		([0.0, 2.5, 2.0], [25.0, 24.5, 170.0]),
	]);
}

/// Decides "Lighting.OutdoorAmbient (255, 255, 255)". Lighting.OutdoorAmbient: the hue applied to outdoor areas. Points:
/// open floor, left; open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top; block,
/// front.
/// Recording:
/// automation/3d-light/audit-lighting-outdoorambient-lighting-outdoorambient-255-255-255/2026-12-18-143213-3c1732 and
/// 2026-12-18-160516-b58b99 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_outdoorambient_255_255_255() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("OutdoorAmbient", Color3::new(1.0, 1.0, 1.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [217.0, 217.0, 218.0]),
		([-3.0, 0.0, 10.0], [212.9375, 212.0, 214.0]),
		([3.0, 0.0, -9.0], [209.0, 208.5625, 210.5625]),
		([-4.5, 0.0, 3.0], [168.0, 167.0, 170.0]),
		([0.5, 4.0, 0.3], [209.5625, 209.0, 211.0]),
		([0.0, 2.5, 2.0], [168.0, 167.0, 170.0]),
	]);
}

/// Decides "Lighting.AmbientOcclusionIntensity 0". Lighting.AmbientOcclusionIntensity: scales the darkening in creases,
/// corners and where objects meet. Points: floor 0.3 studs before the block; floor 0.6 studs before the block; floor 1
/// studs before the block; floor 1.6 studs before the block; room's floor 0.3 studs before its back wall; room's floor 0.6
/// studs before its back wall; room's floor 1 studs before its back wall; room's floor 1.6 studs before its back wall.
/// Recording:
/// 3d-light/audit-lighting-ambientocclusionintensity-lighting-ambientocclusionintensity-0/2026-12-17-233825-693c79 (repeat
/// 1).
#[ignore = "known failing: 1 of 8 points differ: [0, 0, 3.6]: [95.2, 94.3, 96.7], Studio [92.5, 91.8, 94.1]"]
#[test]
fn recorded_lighting_ambientocclusionintensity_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([0.0, 0.0, 2.3], [70.4375, 70.0, 72.0]),
		([0.0, 0.0, 2.6], [70.5625, 70.0, 72.0]),
		([0.0, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.0, 0.0, 3.6], [92.5, 91.75, 94.125]),
		([11.0, 0.0, -4.7], [70.0, 70.0, 72.0]),
		([11.0, 0.0, -4.4], [70.0, 70.0, 72.0]),
		([11.0, 0.0, -4.0], [70.0, 69.9375, 71.9375]),
		([11.0, 0.0, -3.4], [70.0, 69.8125, 71.8125]),
	]);
}

/// Decides "Lighting.AmbientOcclusionIntensity 0.5". Lighting.AmbientOcclusionIntensity: scales the darkening in creases,
/// corners and where objects meet. Points: floor 0.3 studs before the block; floor 0.6 studs before the block; floor 1
/// studs before the block; floor 1.6 studs before the block; room's floor 0.3 studs before its back wall; room's floor 0.6
/// studs before its back wall; room's floor 1 studs before its back wall; room's floor 1.6 studs before its back wall.
/// Recording:
/// 3d-light/audit-lighting-ambientocclusionintensity-lighting-ambientocclusionintensity-0-5/2026-12-17-233912-f43c0f
/// (repeat 3).
#[ignore = "known failing: 1 of 8 points differ: [0, 0, 3.6]: [95.2, 94.3, 96.7], Studio [92.5, 91.8, 94.1]"]
#[test]
fn recorded_lighting_ambientocclusionintensity_0_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 0.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([0.0, 0.0, 2.3], [64.5625, 63.8125, 65.6875]),
		([0.0, 0.0, 2.6], [68.9375, 68.125, 70.1875]),
		([0.0, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.0, 0.0, 3.6], [92.5, 91.75, 94.125]),
		([11.0, 0.0, -4.7], [63.6875, 63.0625, 64.9375]),
		([11.0, 0.0, -4.4], [67.875, 67.25, 69.1875]),
		([11.0, 0.0, -4.0], [70.0, 69.4375, 71.4375]),
		([11.0, 0.0, -3.4], [70.0, 69.8125, 71.8125]),
	]);
}

/// Decides "Lighting.AmbientOcclusionIntensity 1". Lighting.AmbientOcclusionIntensity: scales the darkening in creases,
/// corners and where objects meet. Points: floor 0.3 studs before the block; floor 0.6 studs before the block; floor 1
/// studs before the block; floor 1.6 studs before the block; room's floor 0.3 studs before its back wall; room's floor 0.6
/// studs before its back wall; room's floor 1 studs before its back wall; room's floor 1.6 studs before its back wall.
/// Recording:
/// 3d-light/audit-lighting-ambientocclusionintensity-lighting-ambientocclusionintensity-1/2026-12-17-233953-0b92eb (repeat
/// 1).
#[ignore = "known failing: 1 of 8 points differ: [0, 0, 3.6]: [95.2, 94.3, 96.7], Studio [92.5, 91.8, 94.1]"]
#[test]
fn recorded_lighting_ambientocclusionintensity_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([0.0, 0.0, 2.3], [58.625, 58.0625, 59.8125]),
		([0.0, 0.0, 2.6], [67.375, 66.6875, 68.625]),
		([0.0, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.0, 0.0, 3.6], [92.5, 91.75, 94.125]),
		([11.0, 0.0, -4.7], [57.0625, 56.6875, 58.5]),
		([11.0, 0.0, -4.4], [65.5, 65.0, 66.875]),
		([11.0, 0.0, -4.0], [69.8125, 69.0, 71.0]),
		([11.0, 0.0, -3.4], [70.0, 69.8125, 71.8125]),
	]);
}

/// Decides "Lighting.Brightness 0". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-0/2026-12-17-234039-72c381 (repeat 1).
#[test]
fn recorded_lighting_brightness_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.5, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [70.4375, 70.0, 72.0]),
		([3.0, 0.0, -9.0], [70.5625, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [70.5, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [12.0, 12.0, 12.0]),
		([9.0, 0.2, 8.0], [95.9375, 5.375, 5.375]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.Brightness 0.5". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-0-5/2026-12-17-234122-9a8400 (repeat 1).
#[test]
fn recorded_lighting_brightness_0_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 0.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [121.0, 120.0, 122.0]),
		([-3.0, 0.0, 10.0], [114.125, 113.875, 115.75]),
		([3.0, 0.0, -9.0], [109.9375, 108.5625, 111.5625]),
		([0.5, 4.0, 0.3], [110.0, 109.25, 112.0]),
		([5.0, 0.2, 8.0], [24.0, 24.0, 24.0]),
		([9.0, 0.2, 8.0], [140.0, 12.0, 12.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.Brightness 1". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-1/2026-12-17-234219-dd0bba (repeat 2).
#[test]
fn recorded_lighting_brightness_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [153.375, 152.9375, 155.0]),
		([-3.0, 0.0, 10.0], [144.9375, 143.375, 146.0]),
		([3.0, 0.0, -9.0], [137.875, 137.0, 140.0]),
		([0.5, 4.0, 0.3], [138.0, 137.3125, 140.25]),
		([5.0, 0.2, 8.0], [35.0625, 35.0625, 35.0625]),
		([9.0, 0.2, 8.0], [169.0, 18.0, 18.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.Brightness 3". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-3/2026-12-17-234340-2c6eb4 (repeat 2).
#[test]
fn recorded_lighting_brightness_3() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 3.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [212.75, 212.0, 213.9375]),
		([-3.0, 0.0, 10.0], [204.625, 204.0, 206.0]),
		([3.0, 0.0, -9.0], [197.0, 196.125, 199.0]),
		([0.5, 4.0, 0.3], [198.0, 197.0, 199.625]),
		([5.0, 0.2, 8.0], [73.6875, 73.6875, 73.6875]),
		([9.0, 0.2, 8.0], [220.0, 41.0, 41.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.Brightness 5". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-5/2026-12-17-234411-ca90c2 (repeat 2).
#[test]
fn recorded_lighting_brightness_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 5.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [233.0, 233.0, 234.0]),
		([-3.0, 0.0, 10.0], [227.0, 227.0, 228.0]),
		([3.0, 0.0, -9.0], [222.0, 221.0, 223.0]),
		([0.5, 4.0, 0.3], [222.0, 222.0, 223.5]),
		([5.0, 0.2, 8.0], [103.0, 103.0, 103.0]),
		([9.0, 0.2, 8.0], [237.0, 60.25, 60.25]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.Brightness 10". Lighting.Brightness: the intensity of illumination in the place. Points: open floor,
/// left; open floor, front; open floor, behind; block, top; dark tile; red tile; middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-brightness-lighting-brightness-10/2026-12-17-234306-6d1791 (repeat 2).
#[test]
fn recorded_lighting_brightness_10() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("Brightness", 10.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [254.0, 254.0, 254.0]),
		([-3.0, 0.0, 10.0], [250.0, 250.0, 250.0]),
		([3.0, 0.0, -9.0], [243.0, 243.0, 244.0]),
		([0.5, 4.0, 0.3], [244.0, 243.0, 244.0]),
		([5.0, 0.2, 8.0], [152.0, 152.0, 152.0]),
		([9.0, 0.2, 8.0], [255.0, 156.5625, 155.5625]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.ClockTime 0". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points: open
/// floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-0/2026-12-17-234436-520ec0 (repeat 1).
#[test]
fn recorded_lighting_clocktime_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [86.0, 84.9375, 87.3125]),
		([-3.0, 0.0, 10.0], [88.25, 87.0625, 89.375]),
		([3.0, 0.0, -9.0], [86.0, 84.9375, 87.25]),
		([0.5, 4.0, 0.3], [86.0, 85.125, 87.4375]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [21.0, 21.0, 21.0]),
		([9.0, 0.2, 8.0], [114.8125, 12.0, 12.0]),
	]);
}

/// Decides "Lighting.ClockTime 5.5". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-5-5/2026-12-17-234649-f6abe6 (repeat 1).
#[test]
fn recorded_lighting_clocktime_5_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 5.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.5, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [70.4375, 70.0, 72.0]),
		([3.0, 0.0, -9.0], [70.5625, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [70.5, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [12.0, 12.0, 12.0]),
		([9.0, 0.2, 8.0], [95.9375, 5.375, 5.375]),
	]);
}

/// Decides "Lighting.ClockTime 6.2". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-6-2/2026-12-17-234715-4d2d78 (repeat 1).
#[test]
fn recorded_lighting_clocktime_6_2() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 6.2f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.5, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [75.5625, 74.625, 72.0]),
		([3.0, 0.0, -9.0], [78.0, 77.25, 72.25]),
		([0.5, 4.0, 0.3], [70.5, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [13.625, 13.625, 12.0]),
		([9.0, 0.2, 8.0], [104.625, 6.0, 5.625]),
	]);
}

/// Decides "Lighting.ClockTime 7". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points: open
/// floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-7/2026-12-17-234747-d213a3 (repeat 3).
#[ignore = "known failing: 1 of 7 points differ: [-3, 0, 10]: [78.6, 77.8, 80.1], Studio [74.4, 73.8, 75.9]"]
#[test]
fn recorded_lighting_clocktime_7() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 7.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.5, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [74.375, 73.8125, 75.875]),
		([3.0, 0.0, -9.0], [115.0, 114.0, 117.0]),
		([0.5, 4.0, 0.3], [70.5, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [23.0, 23.0, 23.0]),
		([9.0, 0.2, 8.0], [146.0, 11.875, 11.875]),
	]);
}

/// Decides "Lighting.ClockTime 12". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-12/2026-12-17-234508-ee9589 (repeat 3).
#[test]
fn recorded_lighting_clocktime_12() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 12.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [186.3125, 186.0, 188.0]),
		([-3.0, 0.0, 10.0], [194.0, 193.6875, 195.6875]),
		([3.0, 0.0, -9.0], [186.0, 185.5, 188.0]),
		([0.5, 4.0, 0.3], [187.0, 186.0, 188.75]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [104.4375, 104.4375, 104.4375]),
		([9.0, 0.2, 8.0], [214.0, 78.125, 78.125]),
	]);
}

/// Decides "Lighting.ClockTime 17.8". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-17-8/2026-12-17-234532-f3b493 (repeat 2).
#[test]
fn recorded_lighting_clocktime_17_8() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 17.8f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.875, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [70.6875, 70.0, 72.0]),
		([3.0, 0.0, -9.0], [70.875, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [70.875, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [12.0, 12.0, 12.0]),
		([9.0, 0.2, 8.0], [96.3125, 5.4375, 5.375]),
	]);
}

/// Decides "Lighting.ClockTime 18.5". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-18-5/2026-12-17-234556-ae86b2 (repeat 3).
#[test]
fn recorded_lighting_clocktime_18_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 18.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [70.5, 70.0, 72.0]),
		([-3.0, 0.0, 10.0], [70.4375, 70.0, 72.0]),
		([3.0, 0.0, -9.0], [70.5625, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [70.5, 70.0, 72.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [12.0, 12.0, 12.0]),
		([9.0, 0.2, 8.0], [95.9375, 5.375, 5.375]),
	]);
}

/// Decides "Lighting.ClockTime 21". Lighting.ClockTime: the time of day in hours; the sun and moon stand by it. Points:
/// open floor, left; open floor, front; open floor, behind; block, top; block, front; dark tile; red tile.
/// Recording: 3d-light/audit-lighting-clocktime-lighting-clocktime-21/2026-12-17-234624-29b904 (repeat 3).
#[test]
fn recorded_lighting_clocktime_21() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 21.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [76.0, 75.5, 77.75]),
		([-3.0, 0.0, 10.0], [76.0, 75.4375, 77.625]),
		([3.0, 0.0, -9.0], [76.0, 75.5625, 77.8125]),
		([0.5, 4.0, 0.3], [76.0, 75.5, 77.75]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [13.0, 13.0, 13.0]),
		([9.0, 0.2, 8.0], [103.0, 6.125, 6.125]),
	]);
}

/// Decides "Lighting.GeographicLatitude 0". Lighting.GeographicLatitude: the latitude, which moves the sun and moon.
/// Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's shadow
/// at 14 o'clock; dark tile; red tile.
/// Recording: automation/3d-light/audit-lighting-geographiclatitude-lighting-geographiclatitude-0/2026-12-18-131034-4decfe
/// and 2026-12-18-142718-934470 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_geographiclatitude_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GeographicLatitude", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [56.0, 56.0, 56.0]),
		([9.0, 0.2, 8.0], [202.0, 30.0, 30.0]),
	]);
}

/// Decides "Lighting.GeographicLatitude 23.5". Lighting.GeographicLatitude: the latitude, which moves the sun and moon.
/// Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's shadow
/// at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-geographiclatitude-lighting-geographiclatitude-23-5/2026-12-18-131034-67c033 and
/// 2026-12-18-142718-24ff73 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 8 points differ: [-4.5, 0, 3]: [128.1, 127.2, 129.9], Studio [120.2, 119.5, 122.4]"]
#[test]
fn recorded_lighting_geographiclatitude_23_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GeographicLatitude", 23.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [180.625, 179.5, 182.0]),
		([-3.0, 0.0, 10.0], [180.0, 179.0, 181.4375]),
		([3.0, 0.0, -9.0], [178.8125, 177.625, 180.0625]),
		([0.5, 4.0, 0.3], [179.0, 177.9375, 180.4375]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([-4.5, 0.0, 3.0], [120.1875, 119.5, 122.375]),
		([5.0, 0.2, 8.0], [51.75, 51.75, 51.75]),
		([9.0, 0.2, 8.0], [205.625, 27.1875, 27.1875]),
	]);
}

/// Decides "Lighting.GeographicLatitude 45". Lighting.GeographicLatitude: the latitude, which moves the sun and moon.
/// Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's shadow
/// at 14 o'clock; dark tile; red tile.
/// Recording: automation/3d-light/audit-lighting-geographiclatitude-lighting-geographiclatitude-45/2026-12-18-131034-4f6c44
/// and 2026-12-18-142718-846d6e (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_geographiclatitude_45() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GeographicLatitude", 45.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [174.25, 174.0, 176.4375]),
		([-3.0, 0.0, 10.0], [174.0, 174.0, 176.3125]),
		([3.0, 0.0, -9.0], [174.0, 173.1875, 176.0]),
		([0.5, 4.0, 0.3], [174.0, 173.3125, 176.0]),
		([0.0, 2.5, 2.0], [133.0, 131.4375, 134.1875]),
		([-4.5, 0.0, 3.0], [174.0, 173.625, 176.0]),
		([5.0, 0.2, 8.0], [47.0, 47.0, 47.0]),
		([9.0, 0.2, 8.0], [202.0, 23.625, 23.625]),
	]);
}

/// Decides "Lighting.GeographicLatitude 66.5". Lighting.GeographicLatitude: the latitude, which moves the sun and moon.
/// Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's shadow
/// at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-geographiclatitude-lighting-geographiclatitude-66-5/2026-12-18-131034-9af27d and
/// 2026-12-18-142718-9e9e70 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_geographiclatitude_66_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GeographicLatitude", 66.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [161.0, 160.0, 162.875]),
		([-3.0, 0.0, 10.0], [161.0, 160.0, 162.75]),
		([3.0, 0.0, -9.0], [160.6875, 159.875, 162.5625]),
		([0.5, 4.0, 0.3], [160.8125, 159.875, 162.5]),
		([0.0, 2.5, 2.0], [165.0, 164.0, 166.4375]),
		([-4.5, 0.0, 3.0], [160.75, 159.9375, 162.6875]),
		([5.0, 0.2, 8.0], [39.0, 39.0, 39.0]),
		([9.0, 0.2, 8.0], [190.0, 19.3125, 19.3125]),
	]);
}

/// Decides "Lighting.GeographicLatitude 90". Lighting.GeographicLatitude: the latitude, which moves the sun and moon.
/// Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's shadow
/// at 14 o'clock; dark tile; red tile.
/// Recording: automation/3d-light/audit-lighting-geographiclatitude-lighting-geographiclatitude-90/2026-12-18-143213-036be1
/// and 2026-12-18-160605-fab2b4 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_geographiclatitude_90() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GeographicLatitude", 90.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [130.0, 128.875, 131.5625]),
		([-3.0, 0.0, 10.0], [130.0, 128.875, 131.5625]),
		([3.0, 0.0, -9.0], [70.5625, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [130.0, 128.875, 131.5]),
		([0.0, 2.5, 2.0], [182.0, 181.0, 183.9375]),
		([-4.5, 0.0, 3.0], [130.0, 128.75, 131.4375]),
		([5.0, 0.2, 8.0], [27.3125, 27.3125, 27.3125]),
		([9.0, 0.2, 8.0], [161.5625, 13.0, 13.0]),
	]);
}

/// Decides "Lighting.ColorShift_Top (255, 0, 0)". Lighting.ColorShift_Top: the hue of light reflected from surfaces facing
/// the sun or moon. Points: open floor, left; open floor, front; open floor, behind; block, top; dark tile; red tile;
/// middle of the slab's shadow at 14 o'clock.
/// Recording: automation/3d-light/audit-lighting-colorshift-top-lighting-colorshift-top-255-0-0/2026-12-18-131034-c1d64b
/// and 2026-12-18-142718-eacdbb (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_colorshift_top_255_0_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ColorShift_Top", Color3::new(1.0, 0.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [228.0, 143.5625, 146.0]),
		([-3.0, 0.0, 10.0], [221.0, 135.75, 138.0]),
		([3.0, 0.0, -9.0], [215.0, 129.0625, 131.5625]),
		([0.5, 4.0, 0.3], [216.0, 129.9375, 132.5]),
		([5.0, 0.2, 8.0], [93.1875, 32.0, 32.0]),
		([9.0, 0.2, 8.0], [233.0, 16.0, 16.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.ColorShift_Top (0, 255, 0)". Lighting.ColorShift_Top: the hue of light reflected from surfaces facing
/// the sun or moon. Points: open floor, left; open floor, front; open floor, behind; block, top; dark tile; red tile;
/// middle of the slab's shadow at 14 o'clock.
/// Recording: 3d-light/audit-lighting-colorshift-top-lighting-colorshift-top-0-255-0/2026-12-17-234959-269cfa (repeat 1).
#[test]
fn recorded_lighting_colorshift_top_0_255_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ColorShift_Top", Color3::new(0.0, 1.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [144.9375, 227.75, 146.0]),
		([-3.0, 0.0, 10.0], [136.25, 221.0, 138.0]),
		([3.0, 0.0, -9.0], [130.0, 215.0, 131.5625]),
		([0.5, 4.0, 0.3], [130.5, 215.0, 132.5]),
		([5.0, 0.2, 8.0], [32.0, 93.1875, 32.0]),
		([9.0, 0.2, 8.0], [161.0, 54.0, 16.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.ColorShift_Bottom (255, 0, 0)". Lighting.ColorShift_Bottom: the hue of light reflected from surfaces
/// opposite to those facing the sun or moon. Points: block, front; room, back wall; room, left wall's front edge; open
/// floor, left; block, top.
/// Recording: 3d-light/audit-lighting-colorshift-bottom-lighting-colorshift-bottom-255-0-0/2026-12-17-234907-aa5715 (repeat
/// 1).
#[test]
fn recorded_lighting_colorshift_bottom_255_0_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ColorShift_Bottom", Color3::new(1.0, 0.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([11.0, 2.5, -5.0], [68.0, 67.3125, 69.3125]),
		([7.5, 4.0, 2.0], [70.5, 70.0, 72.0]),
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
	]);
}

/// Decides "Lighting.ColorShift_Bottom (0, 255, 0)". Lighting.ColorShift_Bottom: the hue of light reflected from surfaces
/// opposite to those facing the sun or moon. Points: block, front; room, back wall; room, left wall's front edge; open
/// floor, left; block, top.
/// Recording: 3d-light/audit-lighting-colorshift-bottom-lighting-colorshift-bottom-0-255-0/2026-12-17-234829-03ff12 (repeat
/// 3).
#[test]
fn recorded_lighting_colorshift_bottom_0_255_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ColorShift_Bottom", Color3::new(0.0, 1.0, 0.0).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([11.0, 2.5, -5.0], [68.0, 67.3125, 69.3125]),
		([7.5, 4.0, 2.0], [70.5, 70.0, 72.0]),
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
	]);
}

/// Decides "Lighting.ExposureCompensation -3". Lighting.ExposureCompensation: the exposure bias in stops, before tone
/// mapping. Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's
/// shadow at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-exposurecompensation-lighting-exposurecompensation-minus3/2026-12-18-131034-d99624
/// and 2026-12-18-142718-914246 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_exposurecompensation_minus_3() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ExposureCompensation", (-3.0f32).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [52.0, 51.5, 52.5]),
		([-3.0, 0.0, 10.0], [46.1875, 45.5625, 47.0]),
		([3.0, 0.0, -9.0], [42.0, 41.875, 43.0625]),
		([0.5, 4.0, 0.3], [42.25, 42.0, 43.625]),
		([0.0, 2.5, 2.0], [11.0, 11.0, 11.0]),
		([-4.5, 0.0, 3.0], [11.0, 11.0, 11.0]),
		([5.0, 0.2, 8.0], [8.0, 8.0, 8.0]),
		([9.0, 0.2, 8.0], [59.625, 4.0, 4.0]),
	]);
}

/// Decides "Lighting.ExposureCompensation -1". Lighting.ExposureCompensation: the exposure bias in stops, before tone
/// mapping. Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's
/// shadow at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-exposurecompensation-lighting-exposurecompensation-minus1/2026-12-18-131034-9f0d20
/// and 2026-12-18-142718-f49260 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_exposurecompensation_minus_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ExposureCompensation", (-1.0f32).into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [140.5, 140.0, 141.9375]),
		([-3.0, 0.0, 10.0], [130.0, 129.125, 131.25]),
		([3.0, 0.0, -9.0], [122.0, 121.0, 124.0]),
		([0.5, 4.0, 0.3], [122.4375, 121.9375, 124.3125]),
		([0.0, 2.5, 2.0], [39.0, 39.0, 40.4375]),
		([-4.5, 0.0, 3.0], [39.0, 39.0, 40.375]),
		([5.0, 0.2, 8.0], [30.125, 30.125, 30.125]),
		([9.0, 0.2, 8.0], [153.0, 15.875, 15.875]),
	]);
}

/// Decides "Lighting.ExposureCompensation 1". Lighting.ExposureCompensation: the exposure bias in stops, before tone
/// mapping. Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's
/// shadow at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-exposurecompensation-lighting-exposurecompensation-1/2026-12-18-131034-dee00a and
/// 2026-12-18-142718-a9f2c4 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_exposurecompensation_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ExposureCompensation", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [229.0, 229.0, 230.0]),
		([-3.0, 0.0, 10.0], [223.0625, 223.0, 224.0]),
		([3.0, 0.0, -9.0], [218.0, 218.0, 219.125]),
		([0.5, 4.0, 0.3], [219.0, 218.0, 220.0]),
		([0.0, 2.5, 2.0], [116.0, 115.0, 117.875]),
		([-4.5, 0.0, 3.0], [116.0625, 115.0, 117.9375]),
		([5.0, 0.2, 8.0], [95.1875, 95.1875, 95.1875]),
		([9.0, 0.2, 8.0], [235.0, 54.875, 54.875]),
	]);
}

/// Decides "Lighting.ExposureCompensation 3". Lighting.ExposureCompensation: the exposure bias in stops, before tone
/// mapping. Points: open floor, left; open floor, front; open floor, behind; block, top; block, front; middle of the slab's
/// shadow at 14 o'clock; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-exposurecompensation-lighting-exposurecompensation-3/2026-12-18-131034-1a3041 and
/// 2026-12-18-142718-579079 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_exposurecompensation_3() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ExposureCompensation", 3.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [255.0, 255.0, 255.0]),
		([-3.0, 0.0, 10.0], [255.0, 255.0, 255.0]),
		([3.0, 0.0, -9.0], [255.0, 255.0, 255.0]),
		([0.5, 4.0, 0.3], [255.0, 255.0, 255.0]),
		([0.0, 2.5, 2.0], [216.3125, 216.0, 217.625]),
		([-4.5, 0.0, 3.0], [215.0, 214.0, 216.0]),
		([5.0, 0.2, 8.0], [208.0, 207.9375, 207.8125]),
		([9.0, 0.2, 8.0], [255.0, 225.75, 225.0]),
	]);
}

/// Decides "Lighting.ShadowSoftness 0". Lighting.ShadowSoftness: how blurry the shadows are, 0 to 1. Points: floor inside
/// the slab's shadow, 0.9 studs from its front edge; floor inside the slab's shadow, 0.45 studs from its front edge; floor
/// inside the slab's shadow, 0.2 studs from its front edge; floor outside the slab's shadow, 0.2 studs from its front edge;
/// floor outside the slab's shadow, 0.45 studs from its front edge; floor outside the slab's shadow, 0.9 studs from its
/// front edge; middle of the slab's shadow at 14 o'clock.
/// Recording: automation/3d-light/audit-lighting-shadowsoftness-lighting-shadowsoftness-0/2026-12-18-143213-3c19e7 and
/// 2026-12-18-160500-4f2cd1 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 7 points differ: [-4.5, 0, 6.1]: [107.9, 107.1, 109.5], Studio [96.8, 96.2, 98.6]"]
#[test]
fn recorded_lighting_shadowsoftness_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ShadowSoftness", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-4.5, 0.0, 5.0], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 5.45], [70.5625, 70.0, 72.0]),
		([-4.5, 0.0, 5.7], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 6.1], [96.75, 96.25, 98.5625]),
		([-4.5, 0.0, 6.35], [180.4375, 179.9375, 182.1875]),
		([-4.5, 0.0, 6.8], [181.375, 181.0, 183.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.ShadowSoftness 0.5". Lighting.ShadowSoftness: how blurry the shadows are, 0 to 1. Points: floor inside
/// the slab's shadow, 0.9 studs from its front edge; floor inside the slab's shadow, 0.45 studs from its front edge; floor
/// inside the slab's shadow, 0.2 studs from its front edge; floor outside the slab's shadow, 0.2 studs from its front edge;
/// floor outside the slab's shadow, 0.45 studs from its front edge; floor outside the slab's shadow, 0.9 studs from its
/// front edge; middle of the slab's shadow at 14 o'clock.
/// Recording: automation/3d-light/audit-lighting-shadowsoftness-lighting-shadowsoftness-0-5/2026-12-18-143213-bf2ca0 and
/// 2026-12-18-160452-0391a7 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[ignore = "known failing: 1 of 7 points differ: [-4.5, 0, 6.1]: [124.6, 123.7, 126.1], Studio [126.5, 125.8, 128.2]"]
#[test]
fn recorded_lighting_shadowsoftness_0_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ShadowSoftness", 0.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-4.5, 0.0, 5.0], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 5.45], [70.5625, 70.0, 72.0]),
		([-4.5, 0.0, 5.7], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 6.1], [126.5, 125.8125, 128.25]),
		([-4.5, 0.0, 6.35], [160.625, 159.875, 162.25]),
		([-4.5, 0.0, 6.8], [180.5625, 179.625, 181.9375]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.ShadowSoftness 1". Lighting.ShadowSoftness: how blurry the shadows are, 0 to 1. Points: floor inside
/// the slab's shadow, 0.9 studs from its front edge; floor inside the slab's shadow, 0.45 studs from its front edge; floor
/// inside the slab's shadow, 0.2 studs from its front edge; floor outside the slab's shadow, 0.2 studs from its front edge;
/// floor outside the slab's shadow, 0.45 studs from its front edge; floor outside the slab's shadow, 0.9 studs from its
/// front edge; middle of the slab's shadow at 14 o'clock.
/// Recording: automation/3d-light/audit-lighting-shadowsoftness-lighting-shadowsoftness-1/2026-12-18-143213-164fc6 and
/// 2026-12-18-160444-41ff7c (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_shadowsoftness_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ShadowSoftness", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-4.5, 0.0, 5.0], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 5.45], [70.5625, 70.0, 72.0]),
		([-4.5, 0.0, 5.7], [70.5, 70.0, 72.0]),
		([-4.5, 0.0, 6.1], [127.3125, 126.375, 129.0625]),
		([-4.5, 0.0, 6.35], [156.9375, 156.125, 158.6875]),
		([-4.5, 0.0, 6.8], [178.3125, 177.6875, 179.875]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
	]);
}

/// Decides "Lighting.GlobalShadows false". Lighting.GlobalShadows: whether the sun's and moon's shadows are drawn. Points:
/// middle of the slab's shadow at 14 o'clock; room, floor; floor 1 studs before the block; open floor, left; block, front.
/// Recording: automation/3d-light/audit-lighting-globalshadows-lighting-globalshadows-false/2026-12-18-143213-d7120f and
/// 2026-12-18-160557-0e6c5f (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_globalshadows_false() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("GlobalShadows", false.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-4.5, 0.0, 3.0], [179.0, 178.8125, 181.0]),
		([11.0, 0.0, 0.0], [174.0, 174.0, 176.1875]),
		([0.0, 0.0, 3.0], [177.0, 176.25, 179.0]),
		([-12.0, 0.0, 8.0], [192.0, 191.0, 193.0]),
		([0.0, 2.5, 2.0], [71.125, 70.125, 72.1875]),
	]);
}

/// Decides "Lighting.PrioritizeLightingQuality false". Lighting.PrioritizeLightingQuality: which scales down first as the
/// quality level falls; at the top level nothing should. Points: open floor, left; open floor, front; open floor, behind;
/// middle of the slab's shadow at 14 o'clock; block, top; block, front; dark tile; red tile.
/// Recording:
/// automation/3d-light/audit-lighting-prioritizelightingquality-lighting-prioritizelightingquality-false/2026-12-18-143213-0192cf
/// and 2026-12-18-160508-3ae821 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_prioritizelightingquality_false() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", false.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [56.0, 56.0, 56.0]),
		([9.0, 0.2, 8.0], [202.0, 30.0, 30.0]),
	]);
}

/// Decides "Lighting.LightingStyle Soft". Lighting.LightingStyle: the style of the lighting. Points: open floor, left; open
/// floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top; block, front; dark tile; red
/// tile.
/// Recording: automation/3d-light/audit-lighting-lightingstyle-lighting-lightingstyle-soft/2026-12-18-143213-5e3930 and
/// 2026-12-18-160541-576c7a (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_lightingstyle_soft() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(1).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [56.0, 56.0, 56.0]),
		([9.0, 0.2, 8.0], [202.0, 30.0, 30.0]),
	]);
}

/// Decides "Lighting.LightingStyle Realistic". Lighting.LightingStyle: the style of the lighting. Points: open floor, left;
/// open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top; block, front; dark tile;
/// red tile.
/// Recording: automation/3d-light/audit-lighting-lightingstyle-lighting-lightingstyle-realistic/2026-12-18-143213-8356db
/// and 2026-12-18-160549-abb40e (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_lightingstyle_realistic() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([5.0, 0.2, 8.0], [56.0, 56.0, 56.0]),
		([9.0, 0.2, 8.0], [202.0, 30.0, 30.0]),
	]);
}

/// Decides "Lighting.EnvironmentDiffuseScale 0". Lighting.EnvironmentDiffuseScale 0: no ambient light from the environment.
/// Points: open floor, left; open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock; block, top;
/// block, front; room, floor; room, back wall; room, right wall.
/// Recording:
/// automation/3d-light/audit-lighting-environmentdiffusescale-lighting-environmentdiffusescale-0/2026-12-18-131034-4e9eae
/// and 2026-12-18-142718-eacbc7 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_environmentdiffusescale_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([11.0, 0.0, 0.0], [70.0, 69.875, 71.9375]),
		([11.0, 2.5, -5.0], [68.0, 67.3125, 69.3125]),
		([14.0, 3.0, -1.0], [67.5, 66.5, 68.5]),
	]);
}

/// Decides "Lighting.EnvironmentSpecularScale 0". Lighting.EnvironmentSpecularScale 0: no specular light from the
/// environment. Points: open floor, left; open floor, front; open floor, behind; middle of the slab's shadow at 14 o'clock;
/// block, top; block, front; room, floor; room, back wall; room, right wall.
/// Recording:
/// automation/3d-light/audit-lighting-environmentspecularscale-lighting-environmentspecularscale-0/2026-12-18-131034-4bb089
/// and 2026-12-18-142718-18d0c7 (studio-automation, take 1 read).
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_environmentspecularscale_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![] }.shows(&[
		([-12.0, 0.0, 8.0], [191.9375, 191.0, 193.0]),
		([-3.0, 0.0, 10.0], [182.875, 181.875, 184.0]),
		([3.0, 0.0, -9.0], [174.9375, 174.0, 177.0]),
		([-4.5, 0.0, 3.0], [70.4375, 70.0, 72.0]),
		([0.5, 4.0, 0.3], [175.625, 174.5625, 177.0]),
		([0.0, 2.5, 2.0], [70.4375, 70.0, 72.0]),
		([11.0, 0.0, 0.0], [70.0, 69.875, 71.9375]),
		([11.0, 2.5, -5.0], [68.0, 67.3125, 69.3125]),
		([14.0, 3.0, -1.0], [67.5, 66.5, 68.5]),
	]);
}

/// Decides "Lighting.FogStart 20". Lighting.FogStart 20 with FogEnd 100: how much FogColor do blocks at 10 to 110 studs
/// take? Points: block 20 studs away, front; block 30 studs away, front; block 40 studs away, front; block 60 studs away,
/// front; block 80 studs away, front; block 110 studs away, front. Recording:
/// automation/3d-light/audit-lighting-fogstart-lighting-fogstart-20/2026-12-18-131034-9e1398 and 2026-12-18-142718-f8b758
/// (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_fogstart_20() {
	LIGHTING_FOGSTART_20.shows(&[
		([772, 868], [83.1875, 82.4375, 84.0625]),
		([1001, 829], [111.9375, 111.4375, 112.125]),
		([1168, 810], [132.4375, 132.0, 133.0]),
		([1440, 791], [161.0, 161.0, 161.0]),
		([1680, 781], [180.1875, 180.0625, 180.3125]),
		([2019, 773], [191.0, 191.0, 191.0]),
	]);
}

/// Decides "Lighting.FogStart 60". Lighting.FogStart 60 with FogEnd 100: how much FogColor do blocks at 10 to 110 studs
/// take? Points: block 20 studs away, front; block 30 studs away, front; block 40 studs away, front; block 60 studs away,
/// front; block 80 studs away, front; block 110 studs away, front. Recording:
/// automation/3d-light/audit-lighting-fogstart-lighting-fogstart-60/2026-12-18-131034-f7e4d5 and 2026-12-18-142718-882af8
/// (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_fogstart_60() {
	LIGHTING_FOGSTART_60.shows(&[
		([772, 868], [70.25, 70.0, 72.0]),
		([1001, 829], [70.375, 70.0, 72.0]),
		([1168, 810], [70.375, 70.0, 72.0]),
		([1440, 791], [70.8125, 70.0, 72.0]),
		([1680, 781], [165.0, 165.0, 165.0]),
		([2019, 773], [191.0, 191.0, 191.0]),
	]);
}

/// Decides "Lighting.ExtendLightRangeTo120 true". A PointLight of Range 120, alone in the dark, with
/// Lighting.ExtendLightRangeTo120 left alone: how far does it reach? Points: floor 0 studs from under the light, aside;
/// floor 20 studs from under the light, aside; floor 40 studs from under the light, aside; floor 60 studs from under the
/// light, aside; floor 80 studs from under the light, beyond. Recording:
/// automation/3d-light/audit-lighting-extendlightrangeto120-lighting-extendlightrangeto120-true/2026-12-18-131034-c05e72
/// and 2026-12-18-142718-1e3d2a (studio-automation, take 1 read). Needs Roblox's default sky from an install.
/// Not measured: both recordings lack measured frame times and need independent replacements.
#[test]
fn recorded_lighting_extendlightrangeto120_true() {
	LIGHTING_EXTENDLIGHTRANGETO120_TRUE.shows(&[
		([1440, 810], [171.25, 170.625, 173.25]),
		([1645, 810], [58.9375, 58.1875, 60.0625]),
		([1851, 810], [33.0625, 32.375, 34.0]),
		([2056, 810], [23.0, 23.0, 23.5625]),
		([1440, 422], [18.0625, 18.0, 18.875]),
	]);
}

/// Decides "Lighting.EnvironmentDiffuseScale 0.5". Lighting.EnvironmentDiffuseScale on a grey floor, a grey block, a Metal
/// ball and a white Neon cube, everything else at the harness's baseline. This scene: Lighting.EnvironmentDiffuseScale 0.5.
/// Points: open floor, left; block, top; block, right face; block, front face; Neon cube, front; Neon cube, top. Recording:
/// 3d-light/audit-lighting-environmentdiffusescale-lighting-environmentdiffusescale-0-5/2026-12-17-025114-948165
/// (studio-public-api, take 2 read). Needs Roblox's default sky from an install.
#[test]
fn recorded_lighting_environmentdiffusescale_0_5() {
	LIGHTING_ENVIRONMENTDIFFUSESCALE_0_5.shows(&[
		([710, 879], [183.0625, 192.0, 201.0]),
		([1440, 705], [185.6875, 195.4375, 204.5]),
		([1509, 859], [99.0, 125.0, 145.0625]),
		([1371, 859], [99.0, 125.0, 145.0]),
		([1077, 810], [255.0, 255.0, 255.0]),
		([1120, 742], [255.0, 255.0, 255.0]),
	]);
}

/// Decides "Lighting.EnvironmentSpecularScale 0.5". Lighting.EnvironmentSpecularScale on a grey floor, a grey block, a
/// Metal ball and a white Neon cube, everything else at the harness's baseline. This scene:
/// Lighting.EnvironmentSpecularScale 0.5. Points: open floor, left; block, top; block, right face; block, front face; Neon
/// cube, front; Neon cube, top. Recording:
/// 3d-light/audit-lighting-environmentspecularscale-lighting-environmentspecularscale-0-5/2026-12-17-025141-0b0db0
/// (studio-public-api, take 3 read). Needs Roblox's default sky from an install.
#[test]
fn recorded_lighting_environmentspecularscale_0_5() {
	LIGHTING_ENVIRONMENTSPECULARSCALE_0_5.shows(&[
		([710, 879], [188.0, 200.0, 211.0]),
		([1440, 705], [189.8125, 201.9375, 212.625]),
		([1509, 859], [116.4375, 152.6875, 176.0]),
		([1371, 859], [116.6875, 152.125, 176.0]),
		([1077, 810], [255.0, 255.0, 255.0]),
		([1120, 742], [255.0, 255.0, 255.0]),
	]);
}
