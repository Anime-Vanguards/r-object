// parity-page: doc-tests area=terrain
//! Terrain's water against Studio 0.751.0.7511593 at quality 21 (studio-public-api, water-look: macOS, Apple M4 Pro). A flat pool
//! without waves under a black sky, lit by the ambient light or the sun alone, seen from above. Each value is the median of a patch,
//! which leaves out the glints of the ripples. Without an install the water is smooth and has none.

use std::ops::Range;

use glam::{IVec3, Vec3};
use rbx_dom_weak::types::{CFrame, Color3, Content, ContentId, Enum, Matrix3, Variant, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::camera::CameraSpec;
use super::documented_tests::Studio;
use super::recorded_scenes::{Shot, Verdict};
use super::live_gpu::{PartDiff, classify_part_diff};
use super::{Background, ClipKept, ViewRequest};
use crate::scene::{Environment, Scene};
use crate::scene::extract::extract;
use crate::scene::load::Document;
use crate::scene::terrain::{Cell, VOXELS, Voxels};

static POOL: Shot = Shot::installed_at("board/terrain-water.rbxl", [0.0, 110.0, -0.001], [0.0, 0.0, 0.0], 40.0, (2234, 1238), 21);

/// Water of WaterTransparency 0.3 without reflections in the ambient light, over plates and over the open sky.
/// tools/board/places/terrain-water.rbxl holds r-object's voxels; in Studio (Edit mode, an unpublished place) a script filled the same
/// block and made the same plates. Two takes, the scene built anew for each, are alike at every point (studio-public-api water-look,
/// recorded). Needs Roblox's default sky from an install.
#[test]
fn a_pool_over_plates_and_over_the_sky_shows_studios_colours() {
	POOL.shows(&[
		// under 6 studs of water: a white plate, a black one, a red one and a grey one
		([1557, 824], [108.0, 125.0, 128.0]),
		([1264, 824], [2.0, 36.0, 42.375]),
		([970, 824], [108.0, 36.0, 42.0625]),
		([677, 824], [37.125, 66.0, 70.0]),
		// a white one under 18 studs
		([718, 433], [107.0, 124.0, 127.0]),
		// a half-clear one under the water, which doesn't show: the sky under the water does
		([1557, 414], [14.0, 71.0, 92.0]),
		([1117, 186], [13.1875, 67.25, 89.0]),
		// a half-clear one over the water
		([1282, 388], [117.0, 145.0625, 154.0]),
	]);
}

/// The ripples fray the red plate's sides as far as in Studio. Without them it is a rectangle from 856 to 1084 across and from 708 to
/// 940 down. The two takes are alike to the pixel, as the pool's WaterWaveSpeed is 0. Which way a side goes at a spot is Studio's own
/// draw, so its picture is not matched pixel by pixel. Needs Roblox's default sky from an install.
#[test]
fn ripples_fray_a_plates_sides_as_studios() {
	POOL.judged(|picture| {
		let (mut outside, mut gaps, mut left, mut right) = (0, 0, usize::MAX, 0);
		for y in (600..1100).step_by(4) {
			for x in (700..1300).step_by(4) {
				let [red, green, _] = picture.level([x, y]);
				if red - green > 36.0 {
					(left, right) = (left.min(x), right.max(x));
					outside += i32::from(!(852..=1088).contains(&x) || !(704..=944).contains(&y));
				} else {
					gaps += i32::from((864..=1076).contains(&x) && (716..=932).contains(&y));
				}
			}
		}
		let (mut worst, mut misses) = (0.0f32, Vec::new());
		let compared = [("points of red outside the rectangle", outside, 201, 40), ("points without red in it", gaps, 231, 40), ("farthest left", left as i32, 804, 12), ("farthest right", right as i32, 1136, 12)];
		for (name, shown, studio, within) in compared {
			let off = (shown - studio).abs();
			worst = worst.max(off as f32);
			if off > within {
				misses.push(format!("{name}: {shown}, Studio {studio}"));
			}
		}
		Verdict { worst, misses, of: compared.len() }
	});
}

const TEAL: [f32; 3] = [0.05, 0.33, 0.36];
/// Color3.fromRGB(128, 128, 128)
const GREY: [f32; 3] = [128.0 / 255.0; 3];

/// What shows over a white and over a black plate 7 studs under the water, with `extra` over them.
fn seen(studio: &Studio, color: [f32; 3], transparency: f32, reflectance: f32, extra: Option<InstanceBuilder>, light: impl FnOnce(&mut Environment)) -> [[i32; 3]; 2] {
	seen_from(70.0, studio, color, transparency, reflectance, extra, light)
}

/// [`seen`] from `height` studs over the water, the plates about as large in the picture as from 70.
fn seen_from(height: f32, studio: &Studio, color: [f32; 3], transparency: f32, reflectance: f32, extra: Option<InstanceBuilder>, light: impl FnOnce(&mut Environment)) -> [[i32; 3]; 2] {
	let scene = pool(studio, color, transparency, reflectance, extra, light, 0.0);
	patches(&from_above(studio, &scene, height, None))
}

/// The colours at the middle of the picture's left and right halves
fn patches(pixels: &[[u8; 4]]) -> [[i32; 3]; 2] {
	[60, 140].map(|x| {
		let patch: Vec<_> = (90..110).flat_map(|y| (x - 10..x + 10).map(move |x| (x, y))).map(|(x, y)| pixels[y * 200 + x]).collect();
		[0, 1, 2].map(|channel| patch.iter().map(|pixel| i32::from(pixel[channel])).sum::<i32>() / patch.len() as i32)
	})
}

/// A pool over a white and a black plate under a black sky.
fn pool(studio: &Studio, color: [f32; 3], transparency: f32, reflectance: f32, extra: Option<InstanceBuilder>, light: impl FnOnce(&mut Environment), wave_speed: f32) -> Scene {
	let mut voxels = Voxels::default();
	for x in -10..10 {
		for y in -6..0 {
			for z in -6..6 {
				voxels.set(IVec3::new(x, y, z), Cell { slot: 0, solid: 0, liquid: 255 });
			}
		}
	}
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
	let water: [(&str, Variant); 6] = [
		(VOXELS, Variant::BinaryString(voxels.encode().into())),
		("WaterColor", Color3::new(color[0], color[1], color[2]).into()),
		("WaterTransparency", transparency.into()),
		("WaterReflectance", reflectance.into()),
		("WaterWaveSize", 0.0f32.into()),
		("WaterWaveSpeed", wave_speed.into()),
	];
	dom.insert(workspace, water.into_iter().fold(InstanceBuilder::new("Terrain"), |terrain, (name, value)| terrain.with_property(name, value)));
	for (x, shade) in [(-10.0, 1.0), (10.0, 0.0)] {
		dom.insert(workspace, plate(Vec3::new(x, -7.5, 0.0), Color3::new(shade, shade, shade)));
	}
	if let Some(extra) = extra {
		dom.insert(workspace, extra);
	}
	let black = studio.flat("black.png", [0, 0, 0, 255]);
	let sky = ["SkyboxBk", "SkyboxDn", "SkyboxFt", "SkyboxLf", "SkyboxRt", "SkyboxUp"].into_iter().fold(InstanceBuilder::new("Sky").with_property("CelestialBodiesShown", false), |sky, face| {
		sky.with_property(face, ContentId::from(black.as_str()))
	});
	let lighting = dom.insert(root, InstanceBuilder::new("Lighting"));
	dom.insert(lighting, sky);
	let mut scene = extract(&Document::new(dom));
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
	light(environment);
	scene
}

/// The scene's 200 x 200 pixels from `height` studs over the water, at a graphics quality level
fn from_above(studio: &Studio, scene: &Scene, height: f32, quality: Option<u32>) -> Vec<[u8; 4]> {
	let (images, _) = studio.renderer.render(scene, &[above(height, quality)]).unwrap();
	images[0].rgba.as_chunks::<4>().0.to_vec()
}

fn above(height: f32, quality: Option<u32>) -> ViewRequest {
	ViewRequest { width: 200, height: 200, camera: CameraSpec::LookAt { eye: [0.0, height, 0.02], target: [0.0; 3], fov: 2.0 * (70.0 * 10f32.to_radians().tan() / height).atan().to_degrees() }, background: Background::Color([0.0; 3]), bloom: false, quality, ..Default::default() }
}

fn plate(position: Vec3, color: Color3) -> InstanceBuilder {
	InstanceBuilder::new("Part")
		.with_property("Anchored", true)
		.with_property("Size", Vector3::new(20.0, 1.0, 20.0))
		.with_property("CFrame", CFrame::new(Vector3::new(position.x, position.y, position.z), Matrix3::identity()))
		.with_property("Color", color)
		.with_property("Material", Enum::from_u32(272))
}

fn ambient(environment: &mut Environment) {
	(environment.ambient, environment.outdoor_ambient) = (Vec3::ONE, Vec3::ONE);
}

/// A bright sun straight above, whose glint shows the ripples, and some ambient light
fn sunlit(environment: &mut Environment) {
	(environment.ambient, environment.outdoor_ambient) = (Vec3::splat(0.5), Vec3::splat(0.5));
	(environment.brightness, environment.clock_time, environment.geographic_latitude) = (10.0, 12.0, 0.0);
}

fn near(name: &str, shown: [i32; 3], studio: [i32; 3], within: i32) {
	assert!((0..3).all(|channel| (shown[channel] - studio[channel]).abs() <= within), "{name}: {shown:?}, Studio {studio:?}");
}

/// Terrain.WaterTransparency and Terrain.WaterColor: the water and what is behind it mix in linear light.
#[test]
fn water_mixes_with_what_is_behind_it_in_linear_light() {
	let studio = Studio::without_an_install("water-mix");
	for (name, color, transparency, white, black) in [
		("opaque", TEAL, 0.0, [3, 73, 83], [3, 73, 83]),
		("0.1", TEAL, 0.1, [69, 112, 119], [2, 68, 77]),
		("0.3", TEAL, 0.3, [145, 162, 165], [2, 55, 64]),
		("0.5", TEAL, 0.5, [183, 190, 191], [2, 42, 48]),
		("0.8", TEAL, 0.8, [213, 214, 215], [1, 19, 22]),
		("black water", [0.0; 3], 0.3, [145; 3], [1; 3]),
		("grey water", [0.5; 3], 0.3, [179; 3], [104; 3]),
	] {
		let shown = seen(&studio, color, transparency, 0.0, None, ambient);
		near(&format!("{name} over white"), shown[0], white, 4);
		near(&format!("{name} over black"), shown[1], black, 4);
	}
}

/// Terrain.WaterReflectance: from above it takes 0.31 of the water away for the sky, here a black one.
#[test]
fn water_from_above_reflects_a_third_of_its_reflectance() {
	let studio = Studio::without_an_install("water-reflectance");
	for (reflectance, white, black) in [(0.0, [145, 162, 165], [2, 55, 64]), (0.5, [133, 150, 152], [2, 48, 56]), (1.0, [118, 134, 137], [2, 41, 47])] {
		let shown = seen(&studio, TEAL, 0.3, reflectance, None, ambient);
		near(&format!("{reflectance} over white"), shown[0], white, 4);
		near(&format!("{reflectance} over black"), shown[1], black, 4);
	}
}

/// The sun lights water the same from any height in the sky, where a plate's light falls with it.
#[test]
fn the_suns_height_does_not_change_the_waters_light() {
	let studio = Studio::without_an_install("water-sun");
	for clock_time in [12.0, 15.0, 16.5] {
		let shown = seen(&studio, GREY, 0.0, 0.0, None, |environment| (environment.brightness, environment.clock_time) = (2.0, clock_time));
		near(&format!("at {clock_time}"), shown[1], [131; 3], 3);
	}
}

/// A part with Transparency under the water does not show through it, one above the water does.
#[test]
fn a_transparent_part_under_the_water_is_not_seen() {
	let studio = Studio::without_an_install("water-transparent-part");
	let red = |y: f32| plate(Vec3::new(10.0, y, 0.0), Color3::new(1.0, 0.0, 0.0)).with_property("Transparency", 0.5f32);
	let shown = |extra: Option<InstanceBuilder>| seen(&studio, TEAL, 0.6, 0.0, extra, ambient)[1];
	let (none, under, above) = (shown(None), shown(Some(red(-3.0))), shown(Some(red(3.0))));
	near("under the water", under, none, 1);
	assert!(above[0] > none[0] + 40, "above the water: {above:?}, without it {none:?}");
}

/// Water closes from 250 studs away to 500: clear black water over a white plate.
#[test]
fn far_water_hides_what_is_under_it() {
	let studio = Studio::without_an_install("water-far");
	for (height, white) in [(110.0, 197), (200.0, 197), (300.0, 182), (400.0, 130), (500.0, 3)] {
		let shown = seen_from(height, &studio, [0.0; 3], 1.0, 0.0, None, |environment| (environment.ambient, environment.outdoor_ambient) = (Vec3::splat(200.0 / 255.0), Vec3::splat(200.0 / 255.0)));
		near(&format!("{height} studs away"), shown[0], [white; 3], 3);
	}
}

/// Color3.fromRGB(160, 110, 60), the water of the recordings from below and at every level
const BROWN: [f32; 3] = [160.0 / 255.0, 110.0 / 255.0, 60.0 / 255.0];

fn soft_ambient(environment: &mut Environment) {
	(environment.ambient, environment.outdoor_ambient) = (Vec3::splat(0.8), Vec3::splat(0.8));
}

/// From 6 studs under it water shows a white and a black plate over it in the colours it shows those under it in from above, and the
/// farther of two as much weaker (studio-automation water-levels, up).
#[test]
fn water_shows_what_is_over_it_from_below() {
	let studio = Studio::without_an_install("water-below");
	for (transparency, over, white, black) in [
		(0.3, 4.0, [160, 138, 120], [104, 59, 20]),
		(0.6, 4.0, [181, 173, 167], [69, 36, 12]),
		(0.6, 40.0, [180, 171, 165], [71, 38, 12]),
		(1.0, 4.0, [200; 3], [0; 3]),
		(1.0, 40.0, [199; 3], [4, 2, 1]),
	] {
		let plates = [(-10.0, 1.0), (10.0, 0.0)].map(|(x, shade)| plate(Vec3::new(x * over / 4.0, over + 0.5, 0.0), Color3::new(shade, shade, shade)).with_property("Size", Vector3::new(5.0 * over, 1.0, 5.0 * over)));
		let scene = pool(&studio, BROWN, transparency, 0.0, Some(InstanceBuilder::new("Folder").with_children(plates)), soft_ambient, 0.0);
		let up = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, -6.0, 0.02], target: [0.0; 3], fov: 50.0 }, ..above(70.0, None) };
		let (images, _) = studio.renderer.render(&scene, &[up]).unwrap();
		let shown = patches(images[0].rgba.as_chunks::<4>().0);
		near(&format!("{transparency}, white {over} studs over it"), shown[0], white, 3);
		near(&format!("{transparency}, black {over} studs over it"), shown[1], black, 3);
	}
}

/// A camera in the water sees no sky over it, no clouds and no sun, but one flat colour: the linear WaterColor as Studio's scene target
/// holds it. It shows as what is behind the water does, by WaterTransparency and quality level (studio-automation water-levels, up, both takes).
#[test]
fn the_sky_from_under_water_is_the_waters_colour() {
	let studio = Studio::without_an_install("water-overhead");
	for (transparency, quality, shows) in [
		(0.3, 21, [136, 78, 26]),
		(0.6, 21, [162, 81, 21]),
		(1.0, 21, [186, 85, 15]),
		(0.3, 10, [144, 80, 24]),
		(0.6, 10, [156, 81, 21]),
		(1.0, 10, [171, 83, 17]),
		(1.0, 1, [171, 83, 17]),
	] {
		let scene = pool(&studio, BROWN, transparency, 0.0, None, soft_ambient, 0.0);
		let up = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, -6.0, 0.02], target: [0.0; 3], fov: 50.0 }, ..above(70.0, Some(quality)) };
		let (images, _) = studio.renderer.render(&scene, &[up]).unwrap();
		for shown in patches(images[0].rgba.as_chunks::<4>().0) {
			near(&format!("WaterTransparency {transparency} at level {quality}"), shown, shows, 2);
		}
	}
}

/// Neither the light on the water nor the exposure changes that colour, only the water in front of it (studio-automation water-levels, over, both takes: ClockTime 14,
/// WaterTransparency 1, no GlobalShadows).
#[test]
fn the_light_does_not_change_the_colour_over_the_water() {
	let studio = Studio::without_an_install("water-overhead-light");
	for (color, ambient, brightness, exposure, shows) in [
		(BROWN, 0.8, 0.0, 0.0, [186, 85, 15]),
		(BROWN, 0.4, 0.0, 0.0, [179, 74, 10]),
		(BROWN, 0.0, 0.0, 0.0, [177, 70, 8]),
		(BROWN, 0.8, 0.0, 1.0, [193, 98, 21]),
		(BROWN, 0.8, 0.0, -1.0, [182, 78, 11]),
		(BROWN, 0.8, 3.0, 0.0, [202, 114, 30]),
		([12.0 / 255.0, 84.0 / 255.0, 92.0 / 255.0], 0.8, 0.0, 0.0, [0, 39, 52]),
		([12.0 / 255.0, 84.0 / 255.0, 92.0 / 255.0], 0.0, 0.0, 0.0, [0, 28, 38]),
	] {
		let light = |environment: &mut Environment| {
			(environment.ambient, environment.outdoor_ambient) = (Vec3::splat(ambient), Vec3::splat(ambient));
			(environment.brightness, environment.exposure_compensation, environment.clock_time, environment.global_shadows) = (brightness, exposure, 14.0, false);
		};
		let scene = pool(&studio, color, 1.0, 0.0, None, light, 0.0);
		let up = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, -6.0, 0.02], target: [0.0; 3], fov: 50.0 }, ..above(70.0, Some(21)) };
		let (images, _) = studio.renderer.render(&scene, &[up]).unwrap();
		for shown in patches(images[0].rgba.as_chunks::<4>().0) {
			near(&format!("Ambient {ambient}, Brightness {brightness}, ExposureCompensation {exposure}, WaterColor {color:?}"), shown, shows, 2);
		}
	}
}

/// Below graphics quality level 16 water lets about half as much through, less with every stud to the camera, and is mixed as a
/// see-through part is (studio-automation water-levels, down, far and h80 to h300). How deep a plate lies makes no difference there.
#[test]
fn water_hides_more_below_level_16() {
	let studio = Studio::without_an_install("water-levels");
	for (qualities, height, transparency, white, black) in [
		(&[1, 10, 15][..], 40.0, 0.3, [143, 101, 54], [109, 63, 22]),
		(&[1, 10, 15], 40.0, 0.6, [155, 122, 84], [86, 48, 16]),
		(&[1, 10, 15], 40.0, 1.0, [169, 147, 122], [56, 30, 10]),
		(&[1, 10, 15], 160.0, 0.6, [141, 97, 51], [112, 66, 23]),
		(&[10], 80.0, 1.0, [162, 136, 104], [71, 39, 14]),
		(&[10], 120.0, 1.0, [155, 123, 86], [86, 48, 17]),
		(&[10], 200.0, 1.0, [140, 96, 49], [114, 67, 24]),
		(&[10], 240.0, 1.0, [133, 82, 33], [127, 76, 28]),
		(&[10], 300.0, 1.0, [130, 79, 29], [130, 79, 29]),
	] {
		let scene = pool(&studio, BROWN, transparency, 0.0, None, soft_ambient, 0.0);
		for &quality in qualities {
			let shown = patches(&from_above(&studio, &scene, height, Some(quality)));
			near(&format!("level {quality}, {height} studs over it, {transparency} over white"), shown[0], white, 2);
			near(&format!("level {quality}, {height} studs over it, {transparency} over black"), shown[1], black, 2);
		}
	}
}

/// The first map of the ripples' loop level and the thirteenth leaning along X all over, half the loop on: what is behind the water
/// moves by 0.05 of the picture's width then, and by half of it half way between two maps. The same scene at the same time is the same
/// picture, and a WaterWaveSpeed of 0 holds it still. Below graphics quality level 16 nothing moves, as with Glass: Studio's ripples
/// bend from 16 and not at 1 to 15 (studio-public-api water-ripples, levels). The maps are the test's own.
#[test]
fn ripples_shift_what_is_behind_the_water_with_time() {
	let studio = Studio::without_an_install("water-ripples");
	for map in 1..=24 {
		studio.installed_flat(&format!("textures/water/normal_{map:02}.dds"), [128, 128, 128, if map == 13 { 255 } else { 128 }]);
	}
	let edge_at = |quality: Option<u32>, speed: f32, time: f32| {
		let mut scene = pool(&studio, [0.0; 3], 1.0, 0.0, None, ambient, speed);
		crate::scene::terrain::advance(&mut scene, time);
		let pixels = from_above(&studio, &scene, 70.0, quality);
		// where the white plate on the left ends on the middle row (dim below level 16: 0.4 of it shows through there, in the root of light)
		let end = (0..200).rfind(|x| pixels[100 * 200 + x][0] > 40).expect("the white plate") as i32;
		(end, pixels)
	};
	let edge = |speed: f32, time: f32| edge_at(None, speed, time);
	let (start, still) = edge(10.0, 0.0);
	assert!((start - 99).abs() <= 1, "{start}");
	assert_eq!(edge(0.0, 1.0).1, still, "a WaterWaveSpeed of 0");
	let (leaning, first) = edge(10.0, 1.0);
	assert!((leaning - start - 10).abs() <= 1, "{start}, then {leaning}");
	assert_eq!(edge(10.0, 1.0).1, first, "the same time again");
	assert_eq!(edge(10.0, 3.0).1, first, "a loop on");
	let (between, _) = edge(10.0, 1.0 + 0.5 / 12.0);
	assert!((between - start - 5).abs() <= 1, "{start}, then {between}");
	for (quality, moved) in [(1, 0), (10, 0), (15, 0), (16, 10), (18, 10)] {
		let (end, _) = edge_at(Some(quality), 10.0, 1.0);
		assert!((end - start - moved).abs() <= 1, "level {quality}: {start}, then {end}");
	}
}

/// The sun's glint on the ripples fades with the view depth, to none at the level's per-pixel radius: 73 studs at graphics quality
/// level 7, 257 at 10 and 1,200 from 19; under PrioritizeLightingQuality false 30 at 10 and 57 at 11. So water 40 studs away has none
/// through level 6, or 10. Studio's black sea under the sun alone, at every level (studio-public-api water-ripples, levels). The maps
/// are the test's own, and flat.
#[test]
fn glints_reach_as_far_as_the_quality_level_lights_per_pixel() {
	let studio = Studio::without_an_install("water-glints");
	for map in 1..=24 {
		studio.installed_flat(&format!("textures/water/normal_{map:02}.dds"), [128, 128, 128, 128]);
	}
	let glint = |quality: u32, prioritize: bool, brightness: f32| {
		let scene = pool(&studio, [0.0; 3], 0.0, 0.0, None, |environment| {
			(environment.brightness, environment.clock_time, environment.geographic_latitude) = (brightness, 12.0, 0.0);
			environment.prioritize_lighting_quality = prioritize;
		}, 0.0);
		i32::from(from_above(&studio, &scene, 40.0, Some(quality))[100 * 200 + 100][0])
	};
	// as bright as at level 21 under a sun dimmed as much as the glint fades
	for (quality, prioritize, radius) in [(1, true, 0.0), (6, true, 34.0), (7, true, 73.0), (10, true, 257.0), (16, true, 775.0), (10, false, 30.0), (11, false, 57.0), (14, false, 240.0), (18, false, 910.0)] {
		let left = if radius > 40.0 { 1.0 - 40.0 / radius } else { 0.0 };
		let (shown, faded) = (glint(quality, prioritize, 10.0), glint(21, true, 10.0 * left / (1.0 - 40.0 / 1200.0)));
		assert!((shown - faded).abs() <= 1, "level {quality}, PrioritizeLightingQuality {prioritize}: {shown}, not {faded}");
	}
	assert!(glint(21, true, 10.0) > 30, "too dark to tell");
}

/// The ripples move over a mesh that stays: a clip and a live view, which keep the scene from frame to frame, draw the picture of
/// the moment, and no two moments share one. Clear water bends the plates under it, opaque water shows them in the sun's glint alone.
#[test]
fn a_kept_scene_draws_the_ripples_of_the_moment() {
	let studio = Studio::without_an_install("water-kept");
	for map in 1..=24 {
		studio.installed_flat(&format!("textures/water/normal_{map:02}.dds"), [128, 128, 128, 128 + 5 * map]);
	}
	let water = |scene: &Scene| scene.parts.iter().find(|part| part.ripples.is_some()).expect("water").clone();
	for (kind, transparency) in [("clear", 1.0), ("opaque", 0.0)] {
		let scene_at = |step: u32| {
			let mut scene = pool(&studio, [0.0; 3], transparency, 0.0, None, sunlit, 10.0);
			crate::scene::terrain::advance(&mut scene, step as f32 / 96.0);
			scene
		};
		// (eight steps from a map to the next: 7 to 8 takes other maps, and so does 9 to 40)
		let steps = [4u32, 5, 7, 8, 9, 40, 4];
		let fresh = steps.map(|step| from_above(&studio, &scene_at(step), 70.0, None));
		assert_eq!(fresh[0], fresh[6]);
		assert!((0..5).all(|index| fresh[index] != fresh[index + 1]), "{kind}: two moments share a picture");
		for (name, kept) in [("a clip", ClipKept::new()), ("a live view", ClipKept::live())] {
			for (step, fresh) in steps.iter().zip(&fresh) {
				let (images, _) = studio.renderer.render_kept(&scene_at(*step), &[above(70.0, None)], &kept).unwrap();
				assert!(images[0].rgba.as_chunks::<4>().0 == &fresh[..], "{kind}, {name}, step {step}");
			}
		}
		let diff = |a: u32, b: u32| classify_part_diff(&water(&scene_at(a)), &water(&scene_at(b)));
		assert!(diff(4, 4) == PartDiff::Same);
		assert!(diff(4, 5) == PartDiff::Same, "{kind}: between the same two maps only the frame changes");
		assert!(diff(7, 8) == PartDiff::Full, "{kind}: other maps");
		// (the key a clip's frame finds what an earlier one prepared by)
		let key = |step: u32| super::scene_key(&scene_at(step)).unwrap();
		assert!(key(4).same(&key(5)), "{kind}: a clip prepares its water again between the same two maps");
		assert!(!key(7).same(&key(8)), "{kind}: other maps share a preparation");
	}
}

/// Opaque water draws by itself between the other opaque parts and the cut-outs, which are drawn with other maps bound: a pool with two
/// parts standing out of it and a cut-out over it is the same picture in a view that keeps its scene as drawn anew, with one, two and
/// four samples a pixel, while the ripples run and WaterTransparency goes from 0 to 0.5 and back, and so is water that mirrors them.
#[test]
fn opaque_water_leaves_the_parts_around_it_as_they_are_in_a_kept_view() {
	let studio = Studio::without_an_install("water-among-parts");
	for map in 1..=24 {
		studio.installed_flat(&format!("textures/water/normal_{map:02}.dds"), [128, 128, 128, 128 + map % 2 * 20]);
	}
	let holes: Vec<[u8; 4]> = (0..256).map(|pixel| [0, 200, 0, if pixel % 16 / 4 % 2 == 0 { 255 } else { 0 }]).collect();
	let holes = studio.image("holes.dds", 16, &holes);
	let mesh = studio.file("quad.mesh", &super::vertex_colour_tests::quad_mesh([255; 4]));
	let scene_at = |step: u32, transparency: f32, reflectance: f32| {
		let block = |at: Vec3, size: Vector3, color: Color3| plate(at, color).with_property("Size", size);
		// (the quad faces -Z: turned to face up)
		let up = Matrix3::new(Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.0, 0.0, -1.0), Vector3::new(0.0, 1.0, 0.0));
		let cut_out = InstanceBuilder::new("MeshPart")
			.with_property("Anchored", true)
			.with_property("MeshContent", Content::from_uri(mesh.as_str()))
			.with_property("InitialSize", Vector3::new(4.0, 4.0, 0.05))
			.with_property("Size", Vector3::new(12.0, 12.0, 0.05))
			.with_property("CFrame", CFrame::new(Vector3::new(-6.0, 3.0, 0.0), up))
			.with_child(InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", holes.clone()).with_property("AlphaMode", Enum::from_u32(1)));
		let parts = InstanceBuilder::new("Model")
			.with_child(block(Vec3::new(8.0, 0.0, 2.0), Vector3::new(4.0, 12.0, 4.0), Color3::new(0.9, 0.0, 0.0)))
			.with_child(block(Vec3::new(0.0, 0.0, 10.0), Vector3::new(24.0, 1.0, 2.0), Color3::new(0.0, 0.0, 0.9)))
			.with_child(cut_out);
		// (all that moves on opaque water is the glint: lost in a lighter colour, and out of reach from here at level 10 without
		// PrioritizeLightingQuality)
		let bright = |environment: &mut Environment| {
			sunlit(environment);
			environment.prioritize_lighting_quality = true;
		};
		let mut scene = pool(&studio, [0.0; 3], transparency, reflectance, Some(parts), bright, 10.0);
		crate::scene::terrain::advance(&mut scene, step as f32 / 96.0);
		scene
	};
	for (quality, reflectance) in [(10, 0.0), (17, 0.0), (21, 0.0), (10, 1.0), (21, 1.0)] {
		let view = [above(70.0, Some(quality))];
		// (the fresh still's contact shade takes 24 frames)
		let kept = ClipKept { one_frame_shade: false, ..ClipKept::live() };
		let mut before = Vec::new();
		for (step, transparency) in [(4u32, 0.0f32), (5, 0.0), (8, 0.0), (9, 0.5), (10, 0.5), (11, 0.0), (40, 0.0)] {
			let scene = scene_at(step, transparency, reflectance);
			let fresh = from_above(&studio, &scene, 70.0, Some(quality));
			let (images, stats) = studio.renderer.render_kept(&scene, &view, &kept).unwrap();
			assert!(stats.missing.is_empty(), "{:?}", stats.missing);
			let off = images[0].rgba.as_chunks::<4>().0.iter().zip(&fresh).filter(|(kept, fresh)| kept != fresh).count();
			assert_eq!(off, 0, "level {quality}, WaterReflectance {reflectance}, step {step}, WaterTransparency {transparency}: pixels other than drawn anew");
			assert!(before != fresh, "level {quality}, WaterReflectance {reflectance}, step {step}: nothing moved");
			before = fresh;
		}
		// each of the three parts shows: how many pixels are mostly red, green and blue
		let mostly = |channel: usize| before.iter().filter(|pixel| (0..3).all(|other| other == channel || i32::from(pixel[channel]) > i32::from(pixel[other]) + 40)).count();
		let shares = [0, 1, 2].map(mostly);
		assert!(shares.iter().all(|&share| share > 100), "level {quality}: {shares:?} pixels mostly red, green and blue");
	}
}

/// What smooth black water shows of a 40-stud post, 8 studs wide, whose front stands 20 studs past the middle of the pool, from a camera 12 studs over
/// the water and `back` studs before the pool's middle: the picture's colour where the ray off the water meets the post `ratio` times as far from the water as the water is from the camera, for each
/// of `ratios`. The sky is black, and the middle of the picture looks at the water.
fn mirrored(studio: &Studio, post: InstanceBuilder, transparency: f32, reflectance: f32, quality: u32, back: f32, ratios: &[f32]) -> Vec<[u8; 4]> {
	let scene = pool(studio, [0.0; 3], transparency, reflectance, Some(post), ambient, 0.0);
	let fov = 60.0 * 30.0 / back;
	let view = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, 12.0, back], target: [0.0; 3], fov }, ..above(70.0, Some(quality)) };
	let (images, _) = studio.renderer.render(&scene, &[view]).unwrap();
	let (eye, ahead) = (Vec3::new(0.0, 12.0, back), Vec3::new(0.0, -12.0, -back).normalize());
	ratios
		.iter()
		.map(|ratio| {
			let there = Vec3::new(0.0, 0.0, back - (back + 20.0) / (1.0 + ratio)) - eye;
			let row = 100.0 - 100.0 / (0.5 * fov).to_radians().tan() * there.dot(Vec3::X.cross(ahead)) / there.dot(ahead);
			images[0].rgba.as_chunks::<4>().0[row as usize * 200 + 100]
		})
		.collect()
}

/// A green post for [`mirrored`]: Neon, whose light is its own
fn green_post() -> InstanceBuilder {
	plate(Vec3::new(0.0, 20.0, -22.0), Color3::new(0.0, 1.0, 0.0)).with_property("Size", Vector3::new(8.0, 40.0, 4.0)).with_property("Material", Enum::from_u32(288))
}

/// One of the recording's pictures: smooth black water seen from `height` studs over it, looking along -Z and `drop` studs down in 80, at a field of
/// view of 60, with the pool's middle `middle` studs to the right of the camera and ahead of it, and `parts`, whose places are told from the pool's
/// middle. Gives the picture's colour where a point of the water shows, told as the pool's middle is.
fn recorded_view(studio: &Studio, [height, drop]: [f32; 2], middle: [f32; 2], parts: InstanceBuilder) -> impl Fn([f32; 2]) -> [u8; 4] {
	let scene = pool(studio, [0.0; 3], 0.0, 1.0, Some(parts), ambient, 0.0);
	let eye = Vec3::new(-middle[0], height, middle[1]);
	let ahead = Vec3::new(0.0, -drop, -80.0);
	let camera = CameraSpec::LookAt { eye: eye.to_array(), target: (eye + ahead).to_array(), fov: 60.0 };
	let (images, _) = studio.renderer.render(&scene, &[ViewRequest { width: 1200, height: 900, camera, ..above(70.0, Some(21)) }]).unwrap();
	let ahead = ahead.normalize();
	let to_pixels = 450.0 / 30f32.to_radians().tan();
	move |[right, far]| {
		let there = Vec3::new(right, -height, -far);
		let (x, y) = (600.0 + to_pixels * right / there.dot(ahead), 450.0 - to_pixels * there.dot(Vec3::X.cross(ahead)) / there.dot(ahead));
		images[0].rgba.as_chunks::<4>().0[y as usize * 1200 + x as usize]
	}
}

/// Water mirrors the parts the picture shows as far up as Studio's: posts 81, 173 and 338 studs from the camera, seen from 16 studs over the water at
/// two angles and from 3, end in it where the ray off the water is so many times as long over the ground as the water's way to the camera. Studio's
/// water shows them in 0.78 and more of the pixels at the first number and in 0.05 and less at the second (studio-automation water-mirror, level, low
/// and down, two takes; of the farthest post the first number is r-object's own from 16 studs up, where a nearer one hides it).
#[test]
fn water_mirrors_a_post_as_far_up_as_studios() {
	let studio = Studio::without_an_install("water-mirror");
	const LEVEL: [f32; 2] = [16.0, 12.0];
	const LOW: [f32; 2] = [3.0, 2.0];
	const DOWN: [f32; 2] = [16.0, 39.0];
	let (near, middle, far) = (([-40.0, 70.0], 6.0), ([-66.0, 160.0], 12.0), ([134.0, 310.0], 24.0));
	for (camera, (post, wide), shown, gone) in
		[(LEVEL, near, 1.45, 1.72), (LEVEL, middle, 1.38, 1.53), (LEVEL, far, 1.1, 1.37), (LOW, middle, 1.37, 1.53), (LOW, far, 1.12, 1.4), (DOWN, middle, 1.36, 1.5)]
	{
		let water = |ratio: f32| [post[0] / (1.0 + ratio), post[1] / (1.0 + ratio)];
		let centre = water(0.5 * (shown + gone));
		let part = green_post()
			.with_property("Size", Vector3::new(wide, 8.0 * wide, 4.0))
			.with_property("CFrame", CFrame::new(Vector3::new(post[0] - centre[0], 4.0 * wide, centre[1] - post[1] - 2.0), Matrix3::identity()));
		let colour = recorded_view(&studio, camera, centre, part);
		let (shows, past) = (colour(water(shown)), colour(water(gone)));
		assert!(shows[1] > 60 && shows[0] < 40 && shows[2] < 40, "a post {post:?} from {camera:?} at {shown}: {shows:?}");
		assert!(past[..3].iter().all(|&value| value < 8), "the sky past a post {post:?} from {camera:?} at {gone}: {past:?}");
	}
}

/// The rows of a [`recorded_view`] from 16 studs over the water that show it `water` studs ahead, before a thing `back` studs ahead and `across` to the
/// right: how high over the water the ray off a flat mirror comes to it there, and whether the water shows green.
fn rows_before(colour: impl Fn([f32; 2]) -> [u8; 4], drop: f32, water: Range<f32>, [across, back]: [f32; 2]) -> Vec<(f32, bool)> {
	let ahead = Vec3::new(0.0, -drop, -80.0).normalize();
	(0..900)
		.filter_map(|row| {
			let to = ahead + 30f32.to_radians().tan() / 450.0 * (449.5 - row as f32) * Vec3::X.cross(ahead);
			let far = 16.0 * to.z / to.y;
			(to.y < 0.0 && water.contains(&far)).then(|| (16.0 * (back - far) / far, colour([across * far / back, far])[1] > 30))
		})
		.collect()
}

/// The ray off the water looks at few places, as Studio's does, so a thin thing is missed by most of the rays that would meet it: Studio's water shows
/// bars 0.25 studs high, 100 studs from the camera and 6.4 over one another, in 0.04 of them, bars of 1 stud in 0.27, of 2 in 0.55 and of 4 in all
/// (studio-automation water-ladder, two takes, over the rays its ripples send up and down). Here the water is smooth, where a bar shows whole or not at
/// all, so the bars stand at 28 heights instead. The water nearest the pool's rim, where its surface bends down, is left out.
#[test]
fn water_misses_thin_things_as_studios_does() {
	const AHEAD: f32 = 66.0;
	let studio = Studio::without_an_install("water-ladder");
	for (thick, studios) in [(0.25f32, 0.04), (1.0, 0.27), (2.0, 0.55), (4.0, 1.0)] {
		let mut shows = Vec::new();
		for picture in 0..4 {
			// seven columns side by side, each 0.92 studs higher than the one before
			let columns: Vec<(f32, Vec<f32>)> = (0..7)
				.map(|column| {
					let low = 4.3 + 0.23 * (4 * column + picture) as f32;
					(12.0 * (column as f32 - 3.0), [low, low + 6.4].into_iter().filter(|low| low + thick < 14.7).collect())
				})
				.collect();
			let bars = columns.iter().flat_map(|(across, lows)| lows.iter().map(move |low| Vector3::new(*across, low + 0.5 * thick, AHEAD - 100.25))).fold(InstanceBuilder::new("Model"), |model, at| {
				model.with_child(green_post().with_property("Size", Vector3::new(8.0, thick, 0.5)).with_property("CFrame", CFrame::new(at, Matrix3::identity())))
			});
			let colour = recorded_view(&studio, [16.0, 12.0], [0.0, AHEAD], bars);
			for (across, lows) in &columns {
				let rows = rows_before(&colour, 12.0, 52.0..80.0, [*across, 100.0]);
				shows.extend(rows.into_iter().filter(|(height, _)| lows.iter().any(|low| (*low..low + thick).contains(height))).map(|(_, shows)| shows));
			}
		}
		let share = shows.iter().filter(|shows| **shows).count() as f32 / shows.len() as f32;
		assert!(shows.len() >= 60 && (share - studios).abs() < 0.08, "bars {thick} studs high show in {share} of {} rows, in Studio in {studios}", shows.len());
	}
}

/// Seen steeply, 40 studs from the camera, a post that goes on under the water shows in it whole, and one whose foot is at the water's top only as far
/// up as the first place the ray looks at still sees it: the rows of a picture 900 high in which Studio's water shows each, past its height too, as
/// the ripples move its end both ways (studio-automation water-steep, steep, the mean of two takes at two picture sizes). Here the water is smooth;
/// r-object's own ripples add 1 to 4 rows to each.
#[test]
fn water_mirrors_near_things_from_the_foot_up_as_studios() {
	const AHEAD: f32 = 30.0;
	let studio = Studio::without_an_install("water-steep");
	// (foot and top over the water, in studs, and Studio's rows)
	let posts = [(-7.0f32, 1.0f32, 16.8), (-7.0, 2.0, 34.2), (-7.0, 3.0, 50.4), (-7.0, 4.0, 62.8), (0.0, 3.0, 17.2)];
	let across = |post: usize| 5.0 * (post as f32 - 2.0);
	let all = posts.iter().enumerate().fold(InstanceBuilder::new("Model"), |model, (post, (foot, top, _))| {
		let at = Vector3::new(across(post), 0.5 * (foot + top), AHEAD - 41.0);
		model.with_child(green_post().with_property("Size", Vector3::new(3.0, top - foot, 2.0)).with_property("CFrame", CFrame::new(at, Matrix3::identity())))
	});
	let colour = recorded_view(&studio, [16.0, 36.0], [0.0, AHEAD], all);
	let shown: Vec<f32> = (0..posts.len()).map(|post| rows_before(&colour, 36.0, 26.0..40.0, [across(post), 40.0]).iter().filter(|(_, shows)| *shows).count() as f32).collect();
	assert!(shown.iter().zip(posts).all(|(rows, (_, _, studios))| (rows - studios).abs() < 5.0), "rows that show each: {shown:?}");
}

/// The side of a post, seen slantwise, shows in the water without specks: 40 studs from the camera Studio's water shows the sides of six posts in 0.70 to
/// 0.95 of the pixels in which a flat mirror would, 0.83 in all (studio-automation water-steep, steep, two takes at two picture sizes; its water has
/// ripples, here it is smooth).
#[test]
fn water_mirrors_a_posts_side_without_specks() {
	const AHEAD: f32 = 30.0;
	const SIDE: f32 = 15.0;
	let studio = Studio::without_an_install("water-steep-side");
	let post = green_post().with_property("Size", Vector3::new(3.0, 10.0, 2.0)).with_property("CFrame", CFrame::new(Vector3::new(SIDE + 1.5, -2.0, AHEAD - 41.0), Matrix3::identity()));
	let colour = recorded_view(&studio, [16.0, 36.0], [0.0, AHEAD], post);
	// the water that mirrors the side at a height, so far ahead of the camera
	let seen = (0..30).flat_map(|up| (0..30).map(move |along| (0.1 + 2.8 * up as f32 / 29.0, 40.1 + 1.8 * along as f32 / 29.0)));
	let shown = seen.filter(|(height, back)| colour([SIDE, *back].map(|to| to * 16.0 / (16.0 + height)))[1] > 30).count();
	assert!(shown > 720, "{shown} of 900 places on the side");
}

/// It does so from graphics quality level 16, not at 15 or 10, and at a WaterTransparency of 0 as at 0.3; without WaterReflectance not at
/// all (studio-automation water-mirror, levels 10, 15, 16, 17, 18, 19 and 21, trans and half).
#[test]
fn water_mirrors_parts_from_level_16() {
	let studio = Studio::without_an_install("water-mirror-levels");
	let green = |transparency: f32, reflectance: f32, quality: u32| i32::from(mirrored(&studio, green_post(), transparency, reflectance, quality, 30.0, &[0.5])[0][1]);
	for transparency in [0.0, 0.3] {
		for quality in [16, 17, 18, 19, 21] {
			assert!(green(transparency, 1.0, quality) > 60, "WaterTransparency {transparency}, level {quality}");
		}
		for quality in [10, 15] {
			assert!(green(transparency, 1.0, quality) < 8, "WaterTransparency {transparency}, level {quality}");
		}
		let (whole, half, none) = (green(transparency, 1.0, 21), green(transparency, 0.5, 21), green(transparency, 0.0, 21));
		assert!(none < 8 && half > 40 && half < whole - 20, "WaterTransparency {transparency}: {whole}, {half} at a WaterReflectance of 0.5, {none} at 0");
	}
}

/// A see-through part and a Glass one are not mirrored (studio-automation water-mirror, level).
#[test]
fn water_does_not_mirror_see_through_parts() {
	let studio = Studio::without_an_install("water-mirror-clear");
	for (name, material) in [("see-through", 272), ("Glass", 1568)] {
		let post = green_post().with_property("Material", Enum::from_u32(material)).with_property("Transparency", 0.5f32);
		let shown = mirrored(&studio, post, 0.0, 1.0, 21, 30.0, &[0.1, 0.5, 1.0]);
		assert!(shown.iter().all(|pixel| pixel[1] < 8), "{name}: {shown:?}");
	}
}

/// How far ahead the water mirrors goes by the quality level: at 17 to 250 studs, where Studio's mirror of a post stops on a straight row of the picture, at 16
/// nearer than 222 and not nearer than 150, at 18 to 21 farther than 290 (studio-automation water-mirror, levels 16 to 21, both takes).
#[test]
fn far_water_mirrors_by_the_quality_level() {
	let studio = Studio::without_an_install("water-mirror-far");
	// (the ray meets the post 20 studs past where the water lies)
	let green = |quality: u32, ahead: f32| mirrored(&studio, green_post(), 0.0, 1.0, quality, ahead, &[20.0 / ahead])[0][1] > 60;
	for (quality, ahead, mirrors) in [(16, 150.0, true), (16, 225.0, false), (17, 240.0, true), (17, 260.0, false), (18, 290.0, true), (21, 305.0, true), (21, 400.0, false)] {
		assert_eq!(green(quality, ahead), mirrors, "level {quality}, {ahead} studs ahead");
	}
}

/// Where a green post 40 studs behind the middle of the pool shows on the picture's middle row, as smooth water or water with the ripple maps
/// installed mirrors it, from 12 studs over the water and 30 before the pool's middle.
fn mirrored_row(studio: &Studio) -> Vec<bool> {
	let post = green_post().with_property("CFrame", CFrame::new(Vector3::new(0.0, 20.0, -42.0), Matrix3::identity()));
	let scene = pool(studio, [0.0; 3], 0.0, 1.0, Some(post), ambient, 0.0);
	let view = ViewRequest { camera: CameraSpec::LookAt { eye: [0.0, 12.0, 30.0], target: [0.0; 3], fov: 60.0 }, ..above(70.0, Some(21)) };
	let (images, _) = studio.renderer.render(&scene, &[view]).unwrap();
	images[0].rgba.as_chunks::<4>().0[100 * 200..101 * 200].iter().map(|pixel| pixel[1] > 60).collect()
}

/// The ripples turn what the water mirrors by 0.195 to 0.22 of their lean: posts mirrored in Studio's water, 25 to 170 studs away in six states of its
/// ripples, spread as far to the side as that (studio-automation water-mirror, first camera, levels 16 to 21, two takes). With maps that lean 0.7
/// along X all over, the test's own, the post's image moves to the side as a whole.
#[test]
fn ripples_turn_the_mirror_by_a_fifth_of_their_lean() {
	const LEAN: f32 = 0.7;
	let studio = Studio::without_an_install("water-mirror-lean");
	for map in 1..=24 {
		studio.installed_flat(&format!("textures/water/normal_{map:02}.dds"), [128, 128, 128, 216]);
	}
	let middle = |row: &[bool]| {
		let shown: Vec<f32> = row.iter().enumerate().filter(|(_, green)| **green).map(|(x, _)| x as f32 + 0.5).collect();
		assert!(shown.len() > 12, "no post in the water: {shown:?}");
		(shown.iter().sum::<f32>() / shown.len() as f32 - 100.0).abs()
	};
	let shown = middle(&mirrored_row(&studio));
	// the same row by the mirror's law, for a `share` of the lean
	let eye = Vec3::new(0.0, 12.0, 30.0);
	let ahead = -eye.normalize();
	let up = Vec3::X.cross(ahead);
	let by_law = |share: f32| {
		let mirror = Vec3::new(share * LEAN, (1.0 - LEAN * LEAN).sqrt(), 0.0).normalize();
		let row: Vec<bool> = (0..200)
			.map(|x| {
				let to = ahead + 30.0f32.to_radians().tan() / 100.0 * ((x as f32 + 0.5 - 100.0) * Vec3::X - 0.5 * up);
				let (water, ray) = (eye - to * (eye.y / to.y), to - 2.0 * to.dot(mirror) * mirror);
				(water.x - ray.x / ray.z * (water.z + 40.0)).abs() < 4.0
			})
			.collect();
		middle(&row)
	};
	let (least, most) = (by_law(0.195), by_law(0.22));
	assert!(shown > least - 0.5 && shown < most + 0.5, "{shown} pixels to the side, not {least} to {most}");
}

/// Water at a flat angle reads its ripples as wide across the view as along it, so stripes that run along the view are gone there, where a map
/// read along the view alone would show them and tear what the water mirrors: Studio's far posts spread 4.8 pixels to the side in the water, 10.6 with
/// maps read that way and 4.7 without (studio-automation water-mirror, first camera, levels 16 to 21, two takes). The maps are the test's own: stripes
/// 0.16 studs wide, on water that shows 0.19 studs to a pixel across the view and 0.5 along it.
#[test]
fn far_ripples_are_read_as_wide_as_they_are_long() {
	let studio = Studio::without_an_install("water-mirror-wide");
	let stripes: Vec<[u8; 4]> = (0..256 * 256).map(|texel| [128, 128, 128, if texel % 4 < 2 { 32 } else { 224 }]).collect();
	for map in 1..=24 {
		studio.installed(&format!("textures/water/normal_{map:02}.dds"), 256, &stripes);
	}
	let striped = mirrored_row(&studio);
	let smooth = mirrored_row(&Studio::without_an_install("water-mirror-smooth"));
	assert!(smooth.iter().filter(|green| **green).count() > 12, "no post in the water");
	let off = striped.iter().zip(&smooth).filter(|(striped, smooth)| striped != smooth).count();
	assert!(off <= 2, "{off} pixels of the row torn");
}
