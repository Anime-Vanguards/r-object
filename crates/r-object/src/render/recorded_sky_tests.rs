//! Sky and Atmosphere against recordings of Studio 0.751.0.7511587 at graphics quality level 21, one scene a case: through its public API
//! (studio-harness), or by maintainers with our own automation tool (studio-automation). No light from the sky's
//! images reaches a surface that is read. The points were fixed from the scenes' geometry before any of them was recorded;
//! recorded_light_tests.rs says how a level is read.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum};

use super::recorded_light_tests::{Block, Case};

/// Eye, target and vertical field of view
const LAYOUT_1_CAMERA: ([f32; 3], [f32; 3], f32) = ([0.0, 50.0, 0.0], [6.48, 56.48, -3.99], 70.0);
const LAYOUT_1: [Block; 0] = [

];
/// Eye, target and vertical field of view
const LAYOUT_2_CAMERA: ([f32; 3], [f32; 3], f32) = ([0.0, 6.0, 0.0], [-9.05, 7.5, -4.25], 70.0);
const LAYOUT_2: [Block; 7] = [
	([2000.0, 1.0, 2000.0], [0.0, -0.5, 0.0], [163, 162, 165], 272),
	([1.6667, 10.0, 1.6667], [-21.5, 5.0, -1.26], [255, 255, 255], 272),
	([4.1667, 25.0, 4.1667], [-50.35, 12.5, -10.39], [255, 255, 255], 272),
	([8.3333, 50.0, 8.3333], [-93.9, 25.0, -35.26], [255, 255, 255], 272),
	([16.6667, 100.0, 16.6667], [-174.2, 50.0, -99.48], [255, 255, 255], 272),
	([33.3333, 200.0, 33.3333], [-321.2, 100.0, -256.88], [255, 255, 255], 272),
	([58.3333, 350.0, 58.3333], [-514.5, 175.0, -550.9], [255, 255, 255], 272),
];

/// Decides "Sky.SunAngularSize 5". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5, +0); 5
/// degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0, +6.5).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-5/2026-12-18-160853-cf6971 (studio-automation, take 1 read).
#[ignore = "known failing: 7 of 7 points differ: [648.32, 698.32, -399.2]: [237.0, 240.0, 243.0], Studio [247.0, 252.0, 254.0]; [661.82, 698.1, -376.77]: [136.5, 163.4, 194.2], Studio [147.1, 195.3, 222.9]; [662.55, 678.17, -407.96]: [135.0, 161.2"]
#[test]
fn recorded_sky_sunangularsize_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 9.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("SunAngularSize", 5.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [247.0, 252.0, 254.0]),
		([661.82, 698.1, -376.77], [147.0625, 195.3125, 222.875]),
		([662.55, 678.17, -407.96], [166.8125, 207.8125, 229.6875]),
		([691.55, 695.85, -323.46], [79.0, 152.0, 198.0]),
		([597.74, 762.21, -368.05], [79.1875, 148.125, 195.0]),
		([703.51, 694.15, -300.24], [81.0, 151.125, 198.0]),
		([581.66, 780.34, -358.15], [81.625, 150.6875, 195.0]),
	]);
}

/// Decides "Sky.SunAngularSize 21". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 6.3 degrees from the middle (+6.3, +0); 6.3 degrees from the middle (+0, -6.3); 21 degrees from the middle (+21, +0);
/// 27.3 degrees from the middle (+27.3, +0).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-21/2026-12-18-154913-be828d (studio-automation, take 1
/// read).
#[ignore = "known failing: 5 of 5 points differ: [648.32, 698.32, -399.2]: [237.0, 240.0, 243.0], Studio [249.0, 253.0, 254.0]; [701.94, 694.41, -303.35]: [135.4, 162.0, 193.2], Studio [125.3, 181.6, 215.5]; [704.99, 610.86, -434.09]: [139.2, 163."]
#[test]
fn recorded_sky_sunangularsize_21() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 9.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("SunAngularSize", 21.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [249.0, 253.0, 254.0]),
		([701.94, 694.41, -303.35], [125.3125, 181.625, 215.5]),
		([704.99, 610.86, -434.09], [153.875, 203.75, 227.125]),
		([793.16, 655.26, -67.52], [94.0, 166.875, 203.1875]),
		([816.59, 626.11, 35.82], [81.0, 164.0, 205.0]),
	]);
}

/// Decides "Sky.SunAngularSize 60". Sky.SunAngularSize: the perceived angular size of the sun in degrees. Points: middle;
/// 18 degrees from the middle (+18, +0); 18 degrees from the middle (+0, -18); 33 degrees from the middle (+33, +0).
/// Recording: automation/3d-light/audit-sky-sky-sunangularsize-60/2026-12-18-160901-694fd9 (studio-automation, take 1
/// read).
#[ignore = "known failing: 4 of 4 points differ: [648.32, 698.32, -399.2]: [237.0, 240.0, 243.0], Studio [249.0, 253.0, 254.0]; [778.61, 666.59, -116.52]: [142.5, 167.2, 196.0], Studio [148.8, 200.6, 222.4]; [787.19, 431.31, -484.7]: [154.0, 173.2"]
#[test]
fn recorded_sky_sunangularsize_60() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 9.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("SunAngularSize", 60.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [249.0, 253.0, 254.0]),
		([778.61, 666.59, -116.52], [148.75, 200.625, 222.375]),
		([787.19, 431.31, -484.7], [172.0625, 218.5, 234.3125]),
		([829.29, 593.73, 128.98], [87.4375, 168.3125, 208.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 5". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points: middle;
/// 1.5 degrees from the middle (+1.5, +0); 1.5 degrees from the middle (+0, -1.5); 5 degrees from the middle (+5, +0); 5
/// degrees from the middle (+0, +5); 6.5 degrees from the middle (+6.5, +0); 6.5 degrees from the middle (+0, +6.5).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-5/2026-12-18-154824-d5666d (studio-automation, take 1
/// read).
#[ignore = "known failing: 3 of 7 points differ: [648.32, 698.32, -399.2]: [193.0, 196.0, 202.0], Studio [181.2, 181.2, 181.2]; [661.82, 698.1, -376.77]: [168.0, 171.6, 178.0], Studio [119.8, 119.8, 119.8]; [662.55, 678.17, -407.96]: [166.7, 170.3"]
#[test]
fn recorded_sky_moonangularsize_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 21.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 0i32).with_property("MoonAngularSize", 5.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [181.25, 181.25, 181.25]),
		([661.82, 698.1, -376.77], [119.8125, 119.8125, 119.8125]),
		([662.55, 678.17, -407.96], [190.875, 190.875, 190.875]),
		([691.55, 695.85, -323.46], [0.0, 0.0, 0.0]),
		([597.74, 762.21, -368.05], [0.0, 0.0, 0.0]),
		([703.51, 694.15, -300.24], [0.0, 0.0, 0.0]),
		([581.66, 780.34, -358.15], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 11". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points:
/// middle; 3.3 degrees from the middle (+3.3, +0); 3.3 degrees from the middle (+0, -3.3); 11 degrees from the middle (+11,
/// +0); 11 degrees from the middle (+0, +11); 14.3 degrees from the middle (+14.3, +0); 14.3 degrees from the middle (+0,
/// +14.3).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-11/2026-12-18-154808-063df7 (studio-automation, take 1
/// read).
#[ignore = "known failing: 3 of 7 points differ: [648.32, 698.32, -399.2]: [193.0, 196.0, 202.0], Studio [182.9, 182.9, 182.9]; [677.43, 697.25, -349.52]: [167.0, 170.5, 177.2], Studio [120.4, 120.4, 120.4]; [679.03, 653.42, -418.1]: [166.2, 169.6"]
#[test]
fn recorded_sky_moonangularsize_11() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 21.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 0i32).with_property("MoonAngularSize", 11.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [182.9375, 182.9375, 182.9375]),
		([677.43, 697.25, -349.52], [120.4375, 120.4375, 120.4375]),
		([679.03, 653.42, -418.1], [186.4375, 186.4375, 186.4375]),
		([736.45, 686.41, -229.39], [0.0, 0.0, 0.0]),
		([531.07, 831.69, -327.0], [0.0, 0.0, 0.0]),
		([757.74, 678.23, -176.5], [0.0, 0.0, 0.0]),
		([491.88, 866.29, -302.87], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.MoonAngularSize 40". Sky.MoonAngularSize: the perceived angular size of the moon in degrees. Points:
/// middle; 12 degrees from the middle (+12, +0); 12 degrees from the middle (+0, -12); 33 degrees from the middle (+33,
/// +0).
/// Recording: automation/3d-light/audit-sky-sky-moonangularsize-40/2026-12-18-154816-b0888f (studio-automation, take 1
/// read).
#[ignore = "known failing: 3 of 4 points differ: [648.32, 698.32, -399.2]: [193.0, 196.0, 202.0], Studio [184.9, 184.9, 184.9]; [743.17, 684.15, -213.43]: [168.0, 172.2, 178.5], Studio [117.0, 117.0, 117.0]; [748.93, 525.86, -461.15]: [167.8, 172."]
#[test]
fn recorded_sky_moonangularsize_40() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 21.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 0i32).with_property("MoonAngularSize", 40.0f32)] }.shows(&[
		([648.32, 698.32, -399.2], [184.9375, 184.9375, 184.9375]),
		([743.17, 684.15, -213.43], [117.0, 117.0, 117.0]),
		([748.93, 525.86, -461.15], [181.1875, 181.1875, 181.1875]),
		([829.29, 593.73, 128.98], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 0". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-0/2026-12-18-154849-ceffcd (studio-automation, take 1 read).
#[test]
fn recorded_sky_starcount_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 0i32)] }.shows(&[
		([648.32, 698.32, -399.2], [0.0, 0.0, 0.0]),
		([465.93, 758.69, -529.78], [0.0, 0.0, 0.0]),
		([823.57, 570.42, -225.6], [0.0, 0.0, 0.0]),
		([573.99, 828.82, -252.94], [0.0, 0.0, 0.0]),
		([529.7, 498.29, -720.03], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 3000". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-3000/2026-12-18-154857-801a07 (studio-automation, take 1 read).
#[test]
fn recorded_sky_starcount_3000() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 3000i32)] }.shows(&[
		([648.32, 698.32, -399.2], [0.0, 0.0, 0.0]),
		([465.93, 758.69, -529.78], [0.0, 0.0, 0.0]),
		([823.57, 570.42, -225.6], [0.0, 0.0, 0.0]),
		([573.99, 828.82, -252.94], [0.0, 0.0, 0.0]),
		([529.7, 498.29, -720.03], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.StarCount 5000". Sky.StarCount: the number of stars shown. Points: middle; 13.4164 degrees from the middle
/// (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the middle (+5, +11); 23.3238 degrees from the
/// middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-starcount-5000/2026-12-18-154905-e0521b (studio-automation, take 1 read).
#[test]
fn recorded_sky_starcount_5000() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 0.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("StarCount", 5000i32)] }.shows(&[
		([648.32, 698.32, -399.2], [0.0, 0.0, 0.0]),
		([465.93, 758.69, -529.78], [0.0, 0.0, 0.0]),
		([823.57, 570.42, -225.6], [0.0, 0.0, 0.0]),
		([573.99, 828.82, -252.94], [0.0, 0.0, 0.0]),
		([529.7, 498.29, -720.03], [0.0, 0.0, 0.0]),
	]);
}

/// Decides "Sky.CelestialBodiesShown false". Sky.CelestialBodiesShown: whether the sun, moon and stars show. Points:
/// middle; 13.4164 degrees from the middle (-12, +6); 16.1245 degrees from the middle (+14, -8); 12.083 degrees from the
/// middle (+5, +11); 23.3238 degrees from the middle (-20, -12).
/// Recording: automation/3d-light/audit-sky-sky-celestialbodiesshown-false/2026-12-18-154800-bfe355 (studio-automation,
/// take 1 read).
#[ignore = "known failing: 5 of 5 points differ: [648.32, 698.32, -399.2]: [97.0, 131.0, 174.0], Studio [81.0, 151.4, 196.8]; [465.93, 758.69, -529.78]: [93.7, 129.0, 173.0], Studio [85.0, 152.1, 196.0]; [823.57, 570.42, -225.6]: [105.1, 136.0, 17"]
#[test]
fn recorded_sky_celestialbodiesshown_false() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 9.0f32.into())];
	Case { camera: LAYOUT_1_CAMERA, parts: &LAYOUT_1, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false)] }.shows(&[
		([648.32, 698.32, -399.2], [81.0, 151.375, 196.8125]),
		([465.93, 758.69, -529.78], [85.0, 152.0625, 196.0]),
		([823.57, 570.42, -225.6], [85.6875, 165.75, 205.75]),
		([573.99, 828.82, -252.94], [78.0, 143.0, 191.0]),
		([529.7, 498.29, -720.03], [85.0, 168.0, 208.0]),
	]);
}

/// Decides "Atmosphere.Density 0". Atmosphere.Density: the amount of particles in the air, which hides far objects and the
/// sky behind them. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0/2026-12-18-143213-327f64 and
/// 2026-12-18-160419-0c8be1 (studio-automation, take 1 read).
#[ignore = "known failing: 3 of 9 points differ: [-1924.5, 191.52, -2958.3]: [140.0, 157.0, 178.0], Studio [143.8, 193.8, 203.7]; [-1924.5, 503.51, -2958.3]: [131.0, 151.0, 177.0], Studio [111.6, 193.0, 211.6]; [-1924.5, 1156.22, -2958.3]: [119.0,"]
#[test]
fn recorded_atmosphere_density_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.0f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-3/2026-12-18-143213-b48075 and
/// 2026-12-18-160411-e22d5e (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 131.0], Studio [131.0, 132.6, 133.3]; [-48.26665, 12, -10.39]: [130.0, 131.0, 132.0], Studio [130.5, 134.0, 136.2]; [-89.73335, 18, -35.26]: [129.0, 130.0, 13"]
#[test]
fn recorded_atmosphere_density_0_3() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.3f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-0-6/2026-12-18-143213-eb3517 and
/// 2026-12-18-160403-fae8ef (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [127.0, 131.0, 137.0], Studio [127.8, 147.2, 158.5]; [-48.26665, 12, -10.39]: [126.0, 135.0, 147.2], Studio [125.2, 164.0, 179.0]; [-89.73335, 18, -35.26]: [130.0, 143.0, 16"]
#[test]
fn recorded_atmosphere_density_0_6() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.6f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-density-1/2026-12-18-143213-ad1b5e and
/// 2026-12-18-160355-9f8ed9 (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [139.5, 152.0, 169.0], Studio [147.8, 192.0, 201.3]; [-48.26665, 12, -10.39]: [133.0, 152.0, 176.0], Studio [124.5, 191.0, 206.0]; [-89.73335, 18, -35.26]: [133.0, 152.0, 17"]
#[test]
fn recorded_atmosphere_density_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 1.0f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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

/// Decides "Atmosphere.Offset 0". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects a
/// silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-0/2026-12-18-154735-8c8fb3 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 132.0], Studio [130.1, 134.7, 137.9]; [-48.26665, 12, -10.39]: [129.0, 131.0, 134.0], Studio [129.2, 139.7, 146.0]; [-89.73335, 18, -35.26]: [127.0, 130.6, 13"]
#[test]
fn recorded_atmosphere_offset_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [130.125, 134.6875, 137.9375]),
		([-48.26665, 12.0, -10.39], [129.1875, 139.6875, 146.0]),
		([-89.73335, 18.0, -35.26], [126.375, 145.0625, 155.875]),
		([-165.86665, 30.0, -99.48], [121.0, 155.0, 170.0]),
		([-304.53336, 54.0, -256.88], [122.0, 173.0, 189.0]),
		([-485.33334, 90.0, -550.9], [140.5625, 192.75, 205.0]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Offset 0.5". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects
/// a silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs
/// away; pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-0-5/2026-12-18-154744-84cce4 (studio-automation, take
/// 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 132.0], Studio [130.1, 134.7, 137.9]; [-48.26665, 12, -10.39]: [129.0, 131.0, 134.0], Studio [129.2, 139.7, 146.0]; [-89.73335, 18, -35.26]: [127.0, 130.6, 13"]
#[test]
fn recorded_atmosphere_offset_0_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.5f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [130.125, 134.6875, 137.9375]),
		([-48.26665, 12.0, -10.39], [129.1875, 139.6875, 146.0]),
		([-89.73335, 18.0, -35.26], [126.375, 145.0625, 155.875]),
		([-165.86665, 30.0, -99.48], [121.0, 155.0, 170.0]),
		([-304.53336, 54.0, -256.88], [121.0, 171.0, 189.0]),
		([-485.33334, 90.0, -550.9], [137.0, 189.0, 205.0]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Offset 1". Atmosphere.Offset: how light passes between camera and sky: more gives distant objects a
/// silhouette against it. Points: pillar 20 studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away;
/// pillar 400 studs away; pillar 700 studs away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-offset-1/2026-12-18-154752-5c2324 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 132.0], Studio [130.1, 134.6, 137.8]; [-48.26665, 12, -10.39]: [129.0, 131.0, 134.0], Studio [129.1, 139.1, 145.8]; [-89.73335, 18, -35.26]: [126.0, 130.0, 13"]
#[test]
fn recorded_atmosphere_offset_1() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 1.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [130.0625, 134.625, 137.8125]),
		([-48.26665, 12.0, -10.39], [129.125, 139.125, 145.75]),
		([-89.73335, 18.0, -35.26], [126.0, 144.1875, 155.0]),
		([-165.86665, 30.0, -99.48], [119.0, 151.3125, 168.0]),
		([-304.53336, 54.0, -256.88], [115.75, 165.0, 186.0]),
		([-485.33334, 90.0, -550.9], [131.25, 182.375, 202.3125]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Haze 0". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-0/2026-12-18-154711-6db006 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 131.0, 132.0], Studio [130.1, 134.7, 137.9]; [-48.26665, 12, -10.39]: [129.0, 131.0, 134.0], Studio [129.2, 139.7, 146.0]; [-89.73335, 18, -35.26]: [127.0, 130.6, 13"]
#[test]
fn recorded_atmosphere_haze_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 0.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [130.125, 134.6875, 137.9375]),
		([-48.26665, 12.0, -10.39], [129.1875, 139.6875, 146.0]),
		([-89.73335, 18.0, -35.26], [126.375, 145.0625, 155.875]),
		([-165.86665, 30.0, -99.48], [121.0, 155.0, 170.0]),
		([-304.53336, 54.0, -256.88], [122.0, 173.0, 189.0]),
		([-485.33334, 90.0, -550.9], [140.5625, 192.75, 205.0]),
		([-1924.5, 191.52, -2958.3], [143.75, 193.75, 203.6875]),
		([-1924.5, 503.51, -2958.3], [111.625, 193.0, 211.625]),
		([-1924.5, 1156.22, -2958.3], [95.3125, 186.0, 213.0]),
	]);
}

/// Decides "Atmosphere.Haze 2.5". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-2-5/2026-12-18-154727-f9a8e8 (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [129.0, 129.0, 130.0], Studio [129.2, 132.0, 134.0]; [-48.26665, 12, -10.39]: [126.0, 127.0, 130.0], Studio [126.7, 133.0, 138.0]; [-89.73335, 18, -35.26]: [121.0, 124.0, 12"]
#[test]
fn recorded_atmosphere_haze_2_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.5f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [129.1875, 132.0, 134.0]),
		([-48.26665, 12.0, -10.39], [126.6875, 133.0, 138.0]),
		([-89.73335, 18.0, -35.26], [121.0, 134.0, 142.8125]),
		([-165.86665, 30.0, -99.48], [109.0625, 134.0, 149.0]),
		([-304.53336, 54.0, -256.88], [99.0, 140.3125, 162.0]),
		([-485.33334, 90.0, -550.9], [113.1875, 159.0, 180.6875]),
		([-1924.5, 191.52, -2958.3], [84.0, 151.0, 179.0]),
		([-1924.5, 503.51, -2958.3], [84.0, 151.0, 179.0]),
		([-1924.5, 1156.22, -2958.3], [83.0, 149.0, 179.0]),
	]);
}

/// Decides "Atmosphere.Haze 10". Atmosphere.Haze: the haziness above the horizon and into the distance. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-haze-10/2026-12-18-154719-a87fab (studio-automation, take 1
/// read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [129.0, 129.0, 130.0], Studio [129.1, 131.7, 134.0]; [-48.26665, 12, -10.39]: [126.0, 127.0, 129.0], Studio [126.6, 133.0, 137.7]; [-89.73335, 18, -35.26]: [121.0, 123.0, 12"]
#[test]
fn recorded_atmosphere_haze_10() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 10.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [129.125, 131.6875, 134.0]),
		([-48.26665, 12.0, -10.39], [126.5625, 133.0, 137.6875]),
		([-89.73335, 18.0, -35.26], [121.0, 133.0, 142.0]),
		([-165.86665, 30.0, -99.48], [108.5625, 133.0, 148.0]),
		([-304.53336, 54.0, -256.88], [99.0, 140.0, 162.0]),
		([-485.33334, 90.0, -550.9], [113.1875, 159.0, 180.0]),
		([-1924.5, 191.52, -2958.3], [84.0, 151.0, 179.0]),
		([-1924.5, 503.51, -2958.3], [84.0, 151.0, 179.0]),
		([-1924.5, 1156.22, -2958.3], [82.0, 149.0, 179.0]),
	]);
}

/// Decides "Atmosphere.Glare 0". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-0/2026-12-18-143213-f02d19 and 2026-12-18-160347-cbf95b
/// (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [129.0, 130.0, 131.0], Studio [129.6, 133.0, 135.5]; [-48.26665, 12, -10.39]: [127.0, 129.0, 132.0], Studio [127.0, 135.1, 140.7]; [-89.73335, 18, -35.26]: [123.0, 127.0, 13"]
#[test]
fn recorded_atmosphere_glare_0() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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

/// Decides "Atmosphere.Glare 5". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-5/2026-12-18-154703-fd6cff (studio-automation, take 1
/// read).
#[ignore = "known failing: 8 of 9 points differ: [-20.66665, 6.2, -1.26]: [152.6, 154.2, 156.4], Studio [153.2, 157.4, 159.7]; [-48.26665, 12, -10.39]: [146.8, 149.8, 155.2], Studio [147.9, 155.2, 161.6]; [-89.73335, 18, -35.26]: [162.0, 167.0, 17"]
#[test]
fn recorded_atmosphere_glare_5() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 5.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [153.25, 157.4375, 159.6875]),
		([-48.26665, 12.0, -10.39], [147.875, 155.25, 161.625]),
		([-89.73335, 18.0, -35.26], [163.0, 174.0, 183.0]),
		([-165.86665, 30.0, -99.48], [193.0, 204.875, 212.5625]),
		([-304.53336, 54.0, -256.88], [225.5, 232.25, 236.0]),
		([-485.33334, 90.0, -550.9], [231.125, 238.0, 240.75]),
		([-1924.5, 191.52, -2958.3], [255.0, 255.0, 255.0]),
		([-1924.5, 503.51, -2958.3], [195.0625, 220.3125, 229.75]),
		([-1924.5, 1156.22, -2958.3], [114.125, 190.0, 214.0]),
	]);
}

/// Decides "Atmosphere.Glare 10". Atmosphere.Glare: the glow around the sun; needs Haze over 0. Points: pillar 20 studs
/// away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs away;
/// sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-glare-10/2026-12-18-154655-a588ec (studio-automation, take 1
/// read).
#[ignore = "known failing: 6 of 9 points differ: [-48.26665, 12, -10.39]: [165.9, 169.4, 175.7], Studio [167.2, 174.2, 180.4]; [-89.73335, 18, -35.26]: [189.0, 193.6, 200.9], Studio [190.2, 198.4, 205.1]; [-165.86665, 30, -99.48]: [222.0, 225.0, 2"]
#[test]
fn recorded_atmosphere_glare_10() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 10.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
		([-20.66665, 6.2, -1.26], [162.9375, 166.125, 168.8125]),
		([-48.26665, 12.0, -10.39], [167.25, 174.25, 180.4375]),
		([-89.73335, 18.0, -35.26], [190.1875, 198.375, 205.125]),
		([-165.86665, 30.0, -99.48], [223.0, 229.0, 233.0]),
		([-304.53336, 54.0, -256.88], [251.5, 252.5, 253.0]),
		([-485.33334, 90.0, -550.9], [254.0, 254.75, 255.0]),
		([-1924.5, 191.52, -2958.3], [255.0, 255.0, 255.0]),
		([-1924.5, 503.51, -2958.3], [226.1875, 236.8125, 241.75]),
		([-1924.5, 1156.22, -2958.3], [130.9375, 196.0, 217.875]),
	]);
}

/// Decides "Atmosphere.Color red". Atmosphere.Color: the hue of the atmosphere; more visible with Haze. Points: pillar 20
/// studs away; pillar 50 studs away; pillar 100 studs away; pillar 200 studs away; pillar 400 studs away; pillar 700 studs
/// away; sky 3 degrees up; sky 8 degrees up; sky 18 degrees up.
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-color-red/2026-12-18-143213-5b9775 and
/// 2026-12-18-160436-dd027b (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [130.0, 128.0, 129.0], Studio [130.0, 130.0, 131.1]; [-48.26665, 12, -10.39]: [128.0, 126.0, 128.0], Studio [128.4, 129.1, 133.0]; [-89.73335, 18, -35.26]: [126.0, 121.0, 12"]
#[test]
fn recorded_atmosphere_color_red() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 0.0f32).with_property("Color", Color3::new(1.0, 0.0, 0.0)).with_property("Decay", Color3::new(0.41568628, 0.4392157, 0.49019608))] }.shows(&[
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
/// Recording: automation/3d-light/audit-atmosphere-atmosphere-decay-blue/2026-12-18-143213-32e4d7 and
/// 2026-12-18-160427-078d9a (studio-automation, take 1 read).
#[ignore = "known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [135.0, 136.0, 177.0], Studio [135.0, 139.4, 177.8]; [-48.26665, 12, -10.39]: [130.0, 132.0, 189.0], Studio [130.6, 138.2, 191.0]; [-89.73335, 18, -35.26]: [130.1, 134.0, 21"]
#[test]
fn recorded_atmosphere_decay_blue() {
	let lighting = vec![("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", 0.0f32.into()), ("LightingStyle", Enum::from_u32(0).into()), ("PrioritizeLightingQuality", true.into()), ("AmbientOcclusionIntensity", 1.0f32.into()), ("ClockTime", 16.5f32.into())];
	Case { camera: LAYOUT_2_CAMERA, parts: &LAYOUT_2, lighting, children: vec![InstanceBuilder::new("Sky").with_property("SkyboxBk", String::new()).with_property("SkyboxDn", String::new()).with_property("SkyboxFt", String::new()).with_property("SkyboxLf", String::new()).with_property("SkyboxRt", String::new()).with_property("SkyboxUp", String::new()).with_property("CelestialBodiesShown", false), InstanceBuilder::new("Atmosphere").with_property("Density", 0.4f32).with_property("Offset", 0.0f32).with_property("Haze", 2.0f32).with_property("Glare", 5.0f32).with_property("Color", Color3::new(0.78039217, 0.78039217, 0.78039217)).with_property("Decay", Color3::new(0.0, 0.0, 1.0))] }.shows(&[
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
