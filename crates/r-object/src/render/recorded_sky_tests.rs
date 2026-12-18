//! Sky and Atmosphere against recordings of Studio 0.751.0.7511587 at graphics quality level 21, one scene a case: through its public API
//! (studio-harness), or by maintainers with our own automation tool (studio-automation). No light from the sky's
//! images reaches a surface that is read. The points were fixed from the scenes' geometry before any of them was recorded;
//! recorded_light_tests.rs says how a level is read.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum};

use super::recorded_light_tests::{Block, Case};

/// Eye, target and vertical field of view
const LAYOUT_1_CAMERA: ([f32; 3], [f32; 3], f32) = ([0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
const LAYOUT_1: [Block; 7] = [
	([2000.0, 1.0, 2000.0], [0.0, -0.5, 0.0], [163, 162, 165], 272),
	([1.6667, 10.0, 1.6667], [-21.5, 5.0, -1.26], [255, 255, 255], 272),
	([4.1667, 25.0, 4.1667], [-50.35, 12.5, -10.39], [255, 255, 255], 272),
	([8.3333, 50.0, 8.3333], [-93.9, 25.0, -35.26], [255, 255, 255], 272),
	([16.6667, 100.0, 16.6667], [-174.2, 50.0, -99.48], [255, 255, 255], 272),
	([33.3333, 200.0, 33.3333], [-321.2, 100.0, -256.88], [255, 255, 255], 272),
	([58.3333, 350.0, 58.3333], [-514.5, 175.0, -550.9], [255, 255, 255], 272),
];

/// Decides "Atmosphere.Density 0". Atmosphere.Density: the amount of particles in the air, which hides far objects and the
/// sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0/2026-12-18-143213-327f64 (studio-automation, take 1
/// read).
#[ignore = "known failing: 3 of 9 points differ: [-1924.5, 191.52, -2958.3]: [140.0, 157.0, 178.0], Studio [143.8, 193.8, 203.7]; [-1924.5, 503.51, -2958.3]: [131.0, 151.0, 177.0], Studio [111.6, 193.0, 211.6]; [-1924.5, 1156.22, -2958.3]: [119.0,"]
#[test]
fn recorded_atmosphere_density_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.0f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [131.0, 131.0, 131.0]),
		([-48.26665, 12.0, -10.39], [131.0, 131.0, 131.0]),
		([-89.73335, 18.0, -35.26], [130.0, 130.0, 130.0]),
		([-165.86665, 30.0, -99.48], [124.0, 124.0, 124.0]),
		([-304.53336, 54.0, -256.88], [125.0, 125.0, 125.0]),
		([-485.33334, 90.0, -550.9], [195.25, 195.25, 195.25]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Density 0.3". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-3/2026-12-18-143213-b48075 (studio-automation, take
/// 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 131.0], Studio [131.0, 132.6, 133.3]; [-48.26665, 12, -10.39]: [130.0, 131.0, 132.0], Studio [130.5, 134.0, 136.2]; [-89.73335, 18, -35.26]: [129.0, 130.0, 13"]
#[test]
fn recorded_atmosphere_density_0_3() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.3f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [131.0, 132.5625, 133.3125]),
		([-48.26665, 12.0, -10.39], [130.5, 134.0, 136.1875]),
		([-89.73335, 18.0, -35.26], [128.1875, 135.1875, 139.75]),
		([-165.86665, 30.0, -99.48], [122.0, 136.0, 143.4375]),
		([-304.53336, 54.0, -256.88], [122.0, 146.3125, 159.0]),
		([-485.33334, 90.0, -550.9], [171.0, 192.0, 201.0]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Density 0.6". Atmosphere.Density: the amount of particles in the air, which hides far objects and
/// the sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-6/2026-12-18-143213-eb3517 (studio-automation, take
/// 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [127.0, 131.0, 137.0], Studio [127.8, 147.2, 158.5]; [-48.26665, 12, -10.39]: [126.0, 135.0, 147.2], Studio [125.2, 164.0, 179.0]; [-89.73335, 18, -35.26]: [130.0, 143.0, 16"]
#[test]
fn recorded_atmosphere_density_0_6() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.6f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [127.75, 147.25, 158.5]),
		([-48.26665, 12.0, -10.39], [125.25, 164.0, 179.0]),
		([-89.73335, 18.0, -35.26], [124.0, 178.1875, 193.0]),
		([-165.86665, 30.0, -99.48], [122.0, 187.9375, 203.0]),
		([-304.53336, 54.0, -256.88], [110.0, 191.0, 207.0]),
		([-485.33334, 90.0, -550.9], [123.5, 193.0625, 207.375]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Density 1". Atmosphere.Density: the amount of particles in the air, which hides far objects and the
/// sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-1/2026-12-18-143213-ad1b5e (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [139.5, 152.0, 169.0], Studio [147.8, 192.0, 201.3]; [-48.26665, 12, -10.39]: [133.0, 152.0, 176.0], Studio [124.5, 191.0, 206.0]; [-89.73335, 18, -35.26]: [133.0, 152.0, 17"]
#[test]
fn recorded_atmosphere_density_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 1.0f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [147.8125, 192.0, 201.3125]),
		([-48.26665, 12.0, -10.39], [124.5, 191.0, 206.0]),
		([-89.73335, 18.0, -35.26], [117.0, 192.0, 207.0]),
		([-165.86665, 30.0, -99.48], [121.4375, 191.0, 207.0]),
		([-304.53336, 54.0, -256.88], [109.6875, 191.0, 207.0]),
		([-485.33334, 90.0, -550.9], [123.5, 193.0625, 207.375]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Glare 0". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-0/2026-12-18-143213-f02d19 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [129.0, 130.0, 131.0], Studio [129.6, 133.0, 135.5]; [-48.26665, 12, -10.39]: [127.0, 129.0, 132.0], Studio [127.0, 135.1, 140.7]; [-89.73335, 18, -35.26]: [123.0, 127.0, 13"]
#[test]
fn recorded_atmosphere_glare_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [129.625, 133.0, 135.5]),
		([-48.26665, 12.0, -10.39], [127.0, 135.0625, 140.6875]),
		([-89.73335, 18.0, -35.26], [122.0, 137.125, 147.0]),
		([-165.86665, 30.0, -99.48], [111.875, 141.0, 156.875]),
		([-304.53336, 54.0, -256.88], [105.5, 155.0, 174.0]),
		([-485.33334, 90.0, -550.9], [124.0, 177.0, 194.0]),
		([-1924.5, 191.52, -2958.3], [94.5625, 158.75, 183.5]),
		([-1924.5, 503.51, -2958.3], [102.25, 181.0, 202.625]),
		([-1924.5, 1156.22, -2958.3], [93.5625, 183.0, 210.0]),
	]);
}

/// Decides "Atmosphere.Color red". Atmosphere.Color: the hue of the atmosphere; more visible with Haze. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-color-red/2026-12-18-143213-5b9775 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 128.0, 129.0], Studio [130.0, 130.0, 131.1]; [-48.26665, 12, -10.39]: [128.0, 126.0, 128.0], Studio [128.4, 129.1, 133.0]; [-89.73335, 18, -35.26]: [126.0, 121.0, 12"]
#[test]
fn recorded_atmosphere_color_red() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(1.0, 0.0, 0.0)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [130.0, 130.0, 131.0625]),
		([-48.26665, 12.0, -10.39], [128.375, 129.125, 133.0]),
		([-89.73335, 18.0, -35.26], [125.0, 126.625, 133.0]),
		([-165.86665, 30.0, -99.48], [117.875, 121.5625, 133.125]),
		([-304.53336, 54.0, -256.88], [116.0, 125.3125, 141.9375]),
		([-485.33334, 90.0, -550.9], [135.0625, 149.9375, 164.625]),
		([-1924.5, 191.52, -2958.3], [122.0, 56.5, 64.5]),
		([-1924.5, 503.51, -2958.3], [114.1875, 160.125, 182.4375]),
		([-1924.5, 1156.22, -2958.3], [98.125, 177.0, 206.0]),
	]);
}

/// Decides "Atmosphere.Decay blue". Atmosphere.Decay: the hue away from the sun; needs Haze and Glare over 0. Points:
/// pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar
/// 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-decay-blue/2026-12-18-143213-32e4d7 (studio-automation, take
/// 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [135.0, 136.0, 177.0], Studio [135.0, 139.4, 177.8]; [-48.26665, 12, -10.39]: [130.0, 132.0, 189.0], Studio [130.6, 138.2, 191.0]; [-89.73335, 18, -35.26]: [130.1, 134.0, 21"]
#[test]
fn recorded_atmosphere_decay_blue() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 5.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.0, 0.0, 1.0))] }.shows(&[
		([-20.66665, 6.2, -1.26], [135.0, 139.375, 177.75]),
		([-48.26665, 12.0, -10.39], [130.5625, 138.25, 191.0]),
		([-89.73335, 18.0, -35.26], [129.3125, 143.6875, 213.0]),
		([-165.86665, 30.0, -99.48], [132.8125, 157.0, 232.0]),
		([-304.53336, 54.0, -256.88], [166.125, 191.0, 243.0]),
		([-485.33334, 90.0, -550.9], [176.8125, 205.4375, 246.25]),
		([-1924.5, 191.52, -2958.3], [224.0, 241.0, 255.0]),
		([-1924.5, 503.51, -2958.3], [120.8125, 188.0, 235.125]),
		([-1924.5, 1156.22, -2958.3], [97.4375, 184.0, 215.0]),
	]);
}
