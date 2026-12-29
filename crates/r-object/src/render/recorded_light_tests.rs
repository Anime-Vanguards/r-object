//! Light sources against Studio recordings taken through the public API (studio-harness, Studio 0.751.630, graphics quality
//! level 21): each scene is rebuilt from the recording's own script, and the floor's levels are read at the recording's
//! camera, in the same picture: the whole view Studio drew, with its glow, of which the recording keeps the middle. The
//! expected levels are the means of 4x4 pixels of the recorded picture round the point, 0 to 255, unrounded: graphics adapters
//! draw the same point a tenth of a level apart, so a rounded level can pass on one and fail on another.
//!
//! These hold what is right, and are not on the parity page: r-object's own constants for local lights and the built-in glow
//! were fitted on these recordings (bloom::BUILT_IN_GLOW, lights.wgsl POINT_SHADOW_WARP), so
//! they are no independent match.

use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum, Variant};

use super::docs_light_tests::{Views, lighting};
use super::*;
use super::recorded_pictures::{Picture, Place, one_at_a_time};
use super::recorded_scenes::{MATCH, Shot, VIEW, Verdict};
use crate::scene::build::{ModelBuilder, PartSpec};

struct Light {
	class: &'static str,
	at: Vec3,
	brightness: f32,
	range: f32,
	color: [u8; 3],
	shadows: bool,
	/// A SpotLight's or SurfaceLight's Angle, pointing down.
	angle: Option<f32>,
}

const fn point(x: f32, y: f32, z: f32, brightness: f32, range: f32, color: [u8; 3], shadows: bool) -> Light {
	Light { class: "PointLight", at: Vec3::new(x, y, z), brightness, range, color, shadows, angle: None }
}

const WHITE: [u8; 3] = [255; 3];
const WARM: [u8; 3] = [255, 200, 120];
const BLUE: [u8; 3] = [120, 180, 255];

/// A white floor of SmoothPlastic.
fn floor(at: Vec3, size: Vec3) -> PartSpec {
	PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(at), size, color: WHITE, material: 272, ..Default::default() }
}

/// `parts` at midnight without sun, moon or ambient light, and `lights` over them.
fn night(parts: &[PartSpec], lights: &[Light]) -> Scene {
	night_with(parts, lights, &[])
}

/// [`night`] with `properties` of Lighting besides.
fn night_with(parts: &[PartSpec], lights: &[Light], properties: &[(&'static str, Variant)]) -> Scene {
	let mut model = ModelBuilder::new("Recorded");
	for part in parts {
		model.part(part);
	}
	for light in lights {
		let holder = model.part(&PartSpec { name: "Holder".into(), cframe: Affine3A::from_translation(light.at), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
		let [r, g, b] = light.color.map(|channel| channel as f32 / 255.0);
		let mut source = InstanceBuilder::new(light.class)
			.with_property("Brightness", light.brightness)
			.with_property("Range", light.range)
			.with_property("Color", Color3::new(r, g, b))
			.with_property("Shadows", light.shadows);
		if let Some(angle) = light.angle {
			// Enum.NormalId.Bottom
			source = source.with_property("Angle", angle).with_property("Face", Enum::from_u32(4));
		}
		model.child(holder, source);
	}
	let root = model.dom.root_ref();
	let mut all = vec![("ClockTime", Variant::from(0.0f32)), ("GeographicLatitude", 0.0f32.into()), ("GlobalShadows", true.into()), ("ShadowSoftness", 0.2f32.into())];
	all.extend(properties.iter().cloned());
	model.child(root, lighting(&all, vec![]));
	crate::scene::extract::extract(&model.into_document())
}

/// A recorded scene as r-object draws it from the recording's camera, drawn once for all the tests that read it.
pub(super) struct Recorded {
	eye: Vec3,
	target: Vec3,
	/// The camera's vertical field of view.
	fov: f32,
	scene: fn() -> Scene,
	picture: Place,
}

impl Recorded {
	pub(super) const fn new(eye: Vec3, target: Vec3, fov: f32, scene: fn() -> Scene) -> Self {
		Self { eye, target, fov, scene, picture: Place::new() }
	}

	fn picture(&'static self) -> Picture {
		self.picture.picture(|| (picture(&(self.scene)(), self.eye, self.target, self.fov, Background::Color([0.0; 3])), VIEW.0, Vec::new()))
	}
}

/// `scene` as the recording's camera saw it.
fn picture(scene: &Scene, eye: Vec3, target: Vec3, fov: f32, background: Background) -> Vec<u8> {
	let camera = CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov };
	let request = ViewRequest { width: VIEW.0, height: VIEW.1, camera, background, ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let (images, _) = views.renderer.render(scene, &[request]).expect("a render");
	images.into_iter().next().unwrap().rgba
}

/// The pixel in the middle of the 4x4 round where `point` shows in such a picture.
fn shows_at(eye: Vec3, target: Vec3, fov: f32, point: Vec3) -> [usize; 2] {
	let (width, height) = (VIEW.0 as f32, VIEW.1 as f32);
	let ahead = (target - eye).normalize();
	let right = ahead.cross(Vec3::Y).normalize();
	let offset = point - eye;
	let scale = height / 2.0 / (fov.to_radians() / 2.0).tan() / offset.dot(ahead);
	[width / 2.0 + scale * offset.dot(right), height / 2.0 - scale * offset.dot(right.cross(ahead))].map(|pixel| pixel.round() as usize)
}

/// Every point shows the level Studio recorded there.
fn assert_levels(picture: &Picture, eye: Vec3, target: Vec3, fov: f32, points: impl Iterator<Item = (Vec3, [f32; 3])>) {
	assert_levels_within(MATCH, picture, eye, target, fov, points);
}

/// [`assert_levels`], each channel within `limit` levels of 255 instead of [`MATCH`].
fn assert_levels_within(limit: f32, picture: &Picture, eye: Vec3, target: Vec3, fov: f32, points: impl Iterator<Item = (Vec3, [f32; 3])>) {
	let points: Vec<(Vec3, [f32; 3])> = points.collect();
	// (a mean of 16 pixels is a whole number of sixteenths)
	let rounded: Vec<f32> = points.iter().flat_map(|&(_, studio)| studio).filter(|level| (level * 16.0).fract() != 0.0).collect();
	assert!(rounded.is_empty(), "rounded off the recording, so they can pass where its own levels would not: {rounded:?}");
	assert_means(limit, picture, 4, eye, target, fov, points);
}

/// Every point shows the level Studio recorded there within `limit` levels of 255, each the mean of the `side` x `side` pixels round it.
fn assert_means(limit: f32, picture: &Picture, side: usize, eye: Vec3, target: Vec3, fov: f32, points: Vec<(Vec3, [f32; 3])>) {
	let count = points.len();
	assert!(count >= 4);
	let mut misses = Vec::new();
	// R_OBJECT_PRINT_LEVELS: every point's level beside Studio's, for fitting (the test decides as before)
	let print = std::env::var_os("R_OBJECT_PRINT_LEVELS").is_some();
	for (point, studio) in points {
		let level = picture.mean(shows_at(eye, target, fov, point), side);
		if print {
			eprintln!("level {point} {level:?} studio {studio:?}");
		}
		if level.iter().zip(studio).any(|(level, studio)| (level - studio).abs() > limit) {
			misses.push(format!("{point}: {level:.1?}, Studio {studio:.1?}"));
		}
	}
	assert!(misses.is_empty(), "{} of {count} points differ: {}", misses.len(), misses.join("; "));
}

/// Every point of the floor (x, z) shows the level Studio recorded there.
pub(super) fn assert_recorded(recorded: &'static Recorded, points: &[([f32; 2], [f32; 3])]) {
	assert_levels(&recorded.picture(), recorded.eye, recorded.target, recorded.fov, points.iter().map(|&([x, z], studio)| (Vec3::new(x, 0.0, z), studio)));
}

/// Every point, of the floor or of what stands on it, shows the level Studio recorded there.
pub(super) fn assert_recorded_at(recorded: &'static Recorded, points: &[([f32; 3], [f32; 3])]) {
	assert_levels(&recorded.picture(), recorded.eye, recorded.target, recorded.fov, points.iter().map(|&(point, studio)| (Vec3::from(point), studio)));
}

/// A part of a recorded scene: its size, place, colour and Enum.Material.
pub(super) type Block = ([f32; 3], [f32; 3], [u8; 3], u32);

/// A recorded scene of blocks that one case is about.
pub(super) struct Case<'a> {
	/// Eye, target and vertical field of view.
	pub(super) camera: ([f32; 3], [f32; 3], f32),
	pub(super) parts: &'a [Block],
	/// What the scene sets of Lighting, over what the harness sets before every scene.
	pub(super) lighting: Vec<(&'static str, Variant)>,
	/// What the scene puts into Lighting.
	pub(super) children: Vec<InstanceBuilder>,
}

impl Case<'_> {
	/// Every point (of a surface, or far off for the sky) shows the level Studio recorded there.
	pub(super) fn shows(self, points: &[([f32; 3], [f32; 3])]) {
		self.shows_within(MATCH, points);
	}

	/// [`Case::shows`], each channel within `limit` levels of 255.
	pub(super) fn shows_within(self, limit: f32, points: &[([f32; 3], [f32; 3])]) {
		let (picture, [eye, target], fov) = self.picture();
		assert_levels_within(limit, &picture, eye, target, fov, points.iter().map(|&(point, studio)| (Vec3::from(point), studio)));
	}

	/// [`Case::shows`] for sun rays, whose noise a client draws once when it starts, another one each time: a point's level is the mean of the
	/// 64 x 64 pixels round it, over which two clients agree.
	pub(super) fn shows_in_patches(self, points: &[([f32; 3], [f32; 3])]) {
		let (picture, [eye, target], fov) = self.picture();
		assert_means(MATCH, &picture, 64, eye, target, fov, points.iter().map(|&(point, studio)| (Vec3::from(point), studio)).collect());
	}

	/// The scene as r-object draws it, and the camera's eye, target and field of view.
	fn picture(self) -> (Picture, [Vec3; 2], f32) {
		let mut model = ModelBuilder::new("Recorded");
		for &(size, at, color, material) in self.parts {
			model.part(&PartSpec { name: "Block".into(), cframe: Affine3A::from_translation(at.into()), size: size.into(), color, material, ..Default::default() });
		}
		let grey = |level: u8| Variant::from(Color3::new(level as f32 / 255.0, level as f32 / 255.0, level as f32 / 255.0));
		// studio-harness's lighting(): the properties every scene starts from
		let before: [(&'static str, Variant); 15] = [
			("Ambient", grey(70)),
			("OutdoorAmbient", grey(128)),
			("Brightness", 2.0f32.into()),
			("ClockTime", 14.0f32.into()),
			("GeographicLatitude", 0.0f32.into()),
			("EnvironmentDiffuseScale", 1.0f32.into()),
			("EnvironmentSpecularScale", 1.0f32.into()),
			("ExposureCompensation", 0.0f32.into()),
			("FogColor", grey(192)),
			("FogStart", 0.0f32.into()),
			("FogEnd", 100_000.0f32.into()),
			("GlobalShadows", true.into()),
			("ShadowSoftness", 0.2f32.into()),
			("ColorShift_Top", grey(0)),
			("ColorShift_Bottom", grey(0)),
		];
		let root = model.dom.root_ref();
		model.child(root, InstanceBuilder::new("Lighting").with_properties(before).with_properties(self.lighting).with_children(self.children));
		let (eye, target, fov) = (Vec3::from(self.camera.0), Vec3::from(self.camera.1), self.camera.2);
		(Picture::of(&picture(&crate::scene::extract::extract(&model.into_document()), eye, target, fov, Background::Sky), VIEW.0), [eye, target], fov)
	}
}

/// 194.0625, the recording's, was once written as 194.1, and a point 2.06 off passed.
#[test]
#[should_panic(expected = "rounded off the recording")]
fn a_level_rounded_off_the_recording_is_refused() {
	assert_recorded(&LOCAL_LIGHTS, &[([0.0, 0.0], [194.0625; 3]), ([1.0, 0.0], [194.0625; 3]), ([2.0, 0.0], [194.0625; 3]), ([3.0, 0.0], [194.1; 3])]);
}

/// Recording 3d-light/local-lights/2026-12-16-175822-88b69e (repeat 3): six lights and two blocks over one floor.
fn local_lights() -> Scene {
	let down = |class: &'static str, at: Vec3, brightness: f32, range: f32, angle: f32, color: [u8; 3], shadows: bool| Light { class, at, brightness, range, color, shadows, angle: Some(angle) };
	let lights = [
		point(-18.0, 3.0, -10.0, 1.0, 10.0, WHITE, false),
		point(0.0, 3.0, -10.0, 4.0, 16.0, WARM, false),
		point(18.0, 4.0, -10.0, 2.0, 20.0, BLUE, true),
		down("SpotLight", Vec3::new(-18.0, 8.0, 10.0), 3.0, 14.0, 45.0, WHITE, false),
		down("SpotLight", Vec3::new(0.0, 8.0, 10.0), 2.0, 14.0, 110.0, [255, 120, 120], true),
		down("SurfaceLight", Vec3::new(18.0, 6.0, 10.0), 2.0, 10.0, 70.0, [140, 255, 140], false),
	];
	let blocker = |x: f32, z: f32| PartSpec { name: "Blocker".into(), cframe: Affine3A::from_translation(Vec3::new(x, 1.5, z)), size: Vec3::new(2.0, 3.0, 2.0), color: [200; 3], ..Default::default() };
	night(&[floor(Vec3::new(0.0, -0.5, 0.0), Vec3::new(80.0, 1.0, 60.0)), blocker(21.0, -8.0), blocker(3.0, 12.0)], &lights)
}

static LOCAL_LIGHTS: Recorded = Recorded::new(Vec3::new(0.0, 26.0, 26.0), Vec3::ZERO, 55.0, local_lights);

/// PointLight.Range 10, PointLight.Brightness 1, white, three studs over the floor. Points: right under the light, 3 studs to
/// the left, 2 to the right, and 4 to the right where the warm light's edge adds to it.
#[test]
fn recorded_point_light_of_range_10() {
	assert_recorded(&LOCAL_LIGHTS, &[([-18.0, -10.0], [224.625; 3]), ([-21.0, -10.0], [206.375; 3]), ([-16.0, -10.0], [215.5625; 3]), ([-14.0, -10.0], [215.375, 209.0, 201.0])]);
}

/// PointLight.Brightness 4 and PointLight.Color (255, 200, 120): the colour goes to white where the light is strongest.
/// Points: right under the light, 4 and 8 studs to its left, 8 studs out on the slant, and 8 and 12 studs towards the camera.
#[test]
fn recorded_bright_warm_point_light() {
	let points = [
		([0.0, -10.0], [255.0, 255.0, 249.0]),
		([-4.0, -10.0], [254.0, 249.0625, 213.25]),
		([-8.0, -10.0], [237.0, 214.9375, 136.75]),
		([-6.0, -4.0], [235.25, 212.125, 133.0]),
		([0.0, -2.0], [242.75, 225.125, 153.125]),
		([0.0, 2.0], [225.5, 192.0, 113.3125]),
	];
	assert_recorded(&LOCAL_LIGHTS, &points);
}

/// PointLight.Shadows true with PointLight.Range 20 and PointLight.Color (120, 180, 255). Points: right under the light, 6 and 10
/// studs towards the camera, and 9 studs out on the slant.
#[test]
fn recorded_blue_point_light_with_shadows() {
	let points = [([18.0, -10.0], [171.0, 225.0, 247.0]), ([18.0, -4.0], [121.25, 188.3125, 230.0]), ([18.0, 0.0], [91.1875, 157.3125, 209.9375]), ([14.0, -2.0], [118.9375, 186.0625, 228.6875])];
	assert_recorded(&LOCAL_LIGHTS, &points);
}

/// SpotLight.Angle 110, SpotLight.Range 14, SpotLight.Brightness 2, SpotLight.Shadows true, eight studs over the floor: how
/// its light falls off towards the cone's edge. Points: the cone's middle, 2, 4, 6 and 8 studs to its left, and 4 studs behind it.
#[test]
fn recorded_wide_spot_light() {
	let points = [
		([0.0, 10.0], [249.75, 181.8125, 181.3125]),
		([-2.0, 10.0], [242.1875, 152.4375, 152.4375]),
		([-4.0, 10.0], [225.1875, 112.625, 112.625]),
		([-6.0, 10.0], [177.0, 62.0, 62.0]),
		([-8.0, 10.0], [69.8125, 15.9375, 15.9375]),
		([0.0, 6.0], [224.8125, 112.25, 112.25]),
	];
	assert_recorded(&LOCAL_LIGHTS, &points);
}

/// Recording 3d-light/point-light-variants/2026-12-16-175910-be90ef (repeat 1): six PointLights over one floor.
fn variants() -> Scene {
	let lights = [
		point(-36.0, 3.0, -18.0, 2.0, 16.0, WHITE, false),
		point(0.0, 3.0, -18.0, 2.0, 16.0, WARM, false),
		point(36.0, 3.0, -18.0, 4.0, 16.0, WHITE, false),
		point(-36.0, 3.0, 18.0, 4.0, 16.0, WARM, false),
		point(0.0, 3.0, 18.0, 2.0, 16.0, WHITE, true),
		point(36.0, 4.0, 18.0, 2.0, 20.0, BLUE, true),
	];
	night(&[floor(Vec3::new(0.0, -0.5, 0.0), Vec3::new(120.0, 1.0, 84.0))], &lights)
}

static VARIANTS: Recorded = Recorded::new(Vec3::new(0.0, 160.0, 40.0), Vec3::ZERO, 55.0, variants);

/// PointLight.Range 16 and PointLight.Brightness 2, white. Points: right under the light, and 4, 8 and 11 studs out.
#[test]
fn recorded_point_light_of_range_16() {
	assert_recorded(&VARIANTS, &[([-36.0, -18.0], [249.5625, 249.5625, 249.5]), ([-32.0, -18.0], [232.0625; 3]), ([-28.0, -18.0], [206.0; 3]), ([-25.0, -18.0], [187.8125; 3])]);
}

/// PointLight.Brightness 4, white: twice the light of the same PointLight at 2. Points: right under it, and 4, 8 and 11 studs out.
#[test]
fn recorded_point_light_of_brightness_4() {
	assert_recorded(&VARIANTS, &[([36.0, -18.0], [255.0; 3]), ([32.0, -18.0], [254.0; 3]), ([28.0, -18.0], [238.0625; 3]), ([25.0, -18.0], [227.0; 3])]);
}

/// PointLight.Color (255, 200, 120) at PointLight.Brightness 2. Points: right under the light, and 4, 8 and 11 studs out.
#[test]
fn recorded_warm_point_light() {
	let points = [([0.0, -18.0], [250.0625, 240.1875, 185.25]), ([4.0, -18.0], [231.9375, 206.5, 125.3125]), ([8.0, -18.0], [205.75, 169.5, 87.0]), ([11.0, -18.0], [187.4375, 147.6875, 70.3125])];
	assert_recorded(&VARIANTS, &points);
}

/// PointLight.Shadows true, white, Range 16, with nothing in the light's way. Points: right under it, and 4, 8 and 11 studs out.
#[test]
fn recorded_point_light_with_shadows() {
	assert_recorded(&VARIANTS, &[([0.0, 18.0], [252.375; 3]), ([4.0, 18.0], [232.0; 3]), ([8.0, 18.0], [204.6875; 3]), ([11.0, 18.0], [182.3125; 3])]);
}

/// Recording 3d-light/point-light-peak/2026-12-16-175858-ddb074 (repeat 2): lights 1, 2, 4 and 7 studs over four floors, two of
/// SmoothPlastic and two of Plastic (which the tests do not read: they have no Plastic texture to draw it with).
fn peaks() -> Scene {
	let row = |z: f32, brightness: f32, range: f32| [(-54.0, 1.0), (-18.0, 2.0), (18.0, 4.0), (54.0, 7.0)].map(|(x, height)| point(x, height, z, brightness, range, WHITE, false));
	let lights: Vec<Light> = [(-44.0, 2.0, 16.0), (-8.0, 2.0, 16.0), (20.0, 1.0, 8.0), (40.0, 1.0, 8.0)].into_iter().flat_map(|(z, brightness, range)| row(z, brightness, range)).collect();
	let floors = [(-44.0, 34.0, 272), (-8.0, 34.0, 256), (20.0, 18.0, 272), (40.0, 18.0, 256)];
	night(&floors.map(|(z, depth, material)| PartSpec { material, ..floor(Vec3::new(0.0, -0.5, z), Vec3::new(144.0, 1.0, depth)) }), &lights)
}

static PEAKS: Recorded = Recorded::new(Vec3::new(0.0, 228.0, 53.0), Vec3::new(0.0, 0.0, -4.0), 55.0, peaks);

/// PointLight.Range 16 at heights of 1, 2, 4 and 7 studs: how bright the floor gets. Points: right under each
/// light, and 8 studs beside the one 1 stud up, 2, 4 and 8 beside the others.
#[test]
fn recorded_floor_under_lights_of_range_16() {
	let points = [
		([-54.0, -44.0], [246.625; 3]),
		([-46.0, -44.0], [130.5; 3]),
		([-18.0, -44.0], [248.375; 3]),
		([-16.0, -44.0], [237.9375; 3]),
		([-14.0, -44.0], [219.25; 3]),
		([-10.0, -44.0], [182.5; 3]),
		([18.0, -44.0], [249.5; 3]),
		([16.0, -44.0], [244.875; 3]),
		([14.0, -44.0], [237.75; 3]),
		([10.0, -44.0], [219.625; 3]),
		([54.0, -44.0], [249.6875; 3]),
		([52.0, -44.0], [248.875, 248.875, 248.8125]),
		([50.0, -44.0], [244.375; 3]),
		([46.0, -44.0], [235.25; 3]),
	];
	assert_recorded(&PEAKS, &points);
}

/// PointLight.Range 8 at heights of 2, 4 and 7 studs. Points: right under each light, 2 studs beside the first two, and 4 beside
/// the second and the third (there past the third's reach).
#[test]
fn recorded_floor_under_lights_of_range_8() {
	let points = [
		([-18.0, 20.0], [231.0; 3]),
		([-16.0, 20.0], [208.1875; 3]),
		([18.0, 20.0], [231.625; 3]),
		([16.0, 20.0], [222.5625; 3]),
		([14.0, 20.0], [207.25; 3]),
		([54.0, 20.0], [174.6875; 3]),
		([50.0, 20.0], [2.0; 3]),
	];
	assert_recorded(&PEAKS, &points);
}

/// Under LightingStyle Soft a shadowed PointLight (Range 12, Brightness 2.5, white) at night lights the floor below it as the client
/// does, out from the lamp (mesh.wgsl VOXEL_LIGHT_SURFACES_SOFT): OBJ-TECH's soft-lamp recordings `corner-none-top` (the lamp on a
/// voxel's corner, (0, 3, 0)) and `middle-none-top` (in a voxel's middle, (2, 2, 2)), automation/obj-board/side/soft-lamp/sim-53d9d2c,
/// the place's Technology Voxel (Soft, false), seen straight down from 30 studs; means of 4x4 pixels of take 1, equal in take 2, 2, 5,
/// 8 and 11 studs out along +X (fixtures/recorded/soft-lamp-*.rbxl, as the board builds the scenes). With VOXEL_LIGHT_SURFACES (0.981)
/// for Soft too the pool was 2-3 of 255 darker at every distance. Needs Roblox's default sky from an install.
#[test]
fn soft_lamp_pool_as_recorded() {
	SOFT_LAMP_CORNER.shows(&[
		([1440, 904], [230.9375, 231.0, 231.0]),
		([1440, 1044], [222.3125, 222.5, 222.625]),
		([1440, 1184], [207.0, 207.375, 207.75]),
		([1440, 1324], [180.5, 180.75, 181.5]),
	]);
	SOFT_LAMP_MIDDLE.shows(&[
		([1346, 997], [229.0, 229.0, 229.0625]),
		([1346, 1137], [222.625, 223.0, 223.0625]),
		([1346, 1278], [206.6875, 207.0, 207.375]),
		([1346, 1418], [179.9375, 180.625, 181.1875]),
	]);
}

static SOFT_LAMP_CORNER: Shot = Shot::installed("soft-lamp-corner", [0.01, 30.0, 0.0], [0.0, 0.0, 0.0], 60.0);
static SOFT_LAMP_MIDDLE: Shot = Shot::installed("soft-lamp-middle", [0.01, 30.0, 0.0], [0.0, 0.0, 0.0], 60.0);

/// Under LightingStyle Soft the foot of a block (2 x 4 x 2, 3 studs off along -X) beside the shadowed lamp of [`soft_lamp_pool_as_recorded`]
/// keeps as much of its light as in the client. A wall reads the voxels 6 studs out from it, so its foot reads the layer under the floor,
/// past the borders of the voxels' chunks at x = 0, y = 0 and z = 0 (voxel_field.wgsl `kept_near`): OBJ-TECH's recording
/// `corner-block-side`, automation/obj-board/side/soft-lamp/sim-53d9d2c; means of 4x4 pixels of take 1, within an eighth of a level of
/// take 2's, three on the face towards the lamp and two on the face beside it. With a voxel's own share past every one of two borders
/// the points were 2.5 to 3.5 of 255 darker. Needs Roblox's default sky from an install.
#[test]
fn soft_lamp_lights_a_blocks_foot_as_recorded() {
	static BLOCK: Shot = Shot::installed_at("soft-lamp-corner-block", [10.0, 8.0, 12.0], [0.0, 1.5, 0.0], 50.0, (640, 360), 21);
	BLOCK.shows(&[
		([290, 196], [216.375, 216.4375, 216.75]),
		([294, 192], [217.8125, 217.875, 218.3125]),
		([276, 202], [217.0625, 217.1875, 217.5]),
		([270, 202], [201.4375, 201.9375, 202.25]),
		([268, 200], [201.125, 201.4375, 201.9375]),
	]);
}

/// Under LightingStyle Soft a ball beside the shadowed lamp of [`soft_lamp_pool_as_recorded`] reads the voxels along its vertices' normals as
/// they interpolate, which are shorter than 1 between two that differ (mesh.wgsl `local_lights`), so a little under 6 studs out from it:
/// 48 pixels of a light grey Ball of 2.5 studs at (1.5, 1.25, 1.5), OBJ-TECH's recording `corner-ball-side`, automation/obj-board/side/
/// soft-lamp/sim-53d9d2c, both takes the same: column, row, red. They are every 16th of the 764 that the place of the reading moves by a
/// level: read a whole 6 studs out they were 0.9 of 255 darker on average. Needs Roblox's default sky from an install.
#[test]
fn a_ball_takes_a_soft_lamps_light_along_its_interpolated_normals_as_recorded() {
	static BALL: Shot = Shot::installed_at("soft-lamp-corner-ball", [10.0, 8.0, 12.0], [0.0, 1.5, 0.0], 50.0, (640, 360), 21);
	let recorded: [(usize, usize, u8); 48] = [
		(328, 177, 239), (313, 179, 238), (325, 180, 238), (339, 181, 236), (338, 183, 235), (311, 185, 235), (331, 186, 233), (336, 187, 233),
		(311, 189, 234), (305, 190, 233), (345, 191, 232), (312, 193, 233), (330, 194, 230), (344, 195, 231), (313, 197, 231), (345, 198, 229),
		(347, 199, 228), (351, 200, 227), (340, 201, 226), (350, 202, 226), (318, 203, 226), (321, 204, 225), (298, 205, 227), (342, 205, 224),
		(333, 206, 223), (300, 207, 226), (350, 207, 224), (319, 208, 223), (352, 208, 224), (323, 209, 222), (307, 210, 225), (346, 210, 223),
		(306, 211, 225), (348, 211, 223), (332, 212, 220), (302, 213, 224), (338, 213, 220), (309, 214, 223), (343, 214, 220), (316, 215, 220),
		(341, 215, 219), (318, 216, 220), (309, 217, 220), (338, 217, 218), (335, 218, 217), (325, 219, 217), (335, 220, 213), (331, 222, 210),
	];
	BALL.judged(|picture| {
		let off: Vec<f32> = recorded.iter().map(|&(x, y, red)| f32::from(picture.at(x, y)[0]) - f32::from(red)).collect();
		let mean = off.iter().sum::<f32>() / off.len() as f32;
		let worst = off.iter().fold(0.0f32, |most, off| most.max(off.abs()));
		let matches = mean.abs() < 0.5 && worst <= MATCH;
		let misses = if matches { Vec::new() } else { vec![format!("red is {mean} of 255 off on average and {worst} at most: {off:?}")] };
		Verdict { worst, misses, of: off.len() }
	});
}

/// Under LightingStyle Soft the light in each 4-stud voxel is rounded to a whole step after the blur (common.wgsl VOXEL_STEPS), which a
/// faint lamp shows: a white SmoothPlastic floor 6 studs under a shadowed white PointLight of Range 16 and Brightness 0.33 with no other
/// light, seen straight down from 291 studs (studio-automation 3d-light/lane-voxel-scales-01, the place's Technology Voxel, Studio
/// 0.751; means of 4x4 pixels over the voxels' centres, `dx` and `dz` studs from the lamp). The voxels hold 14, 12, 11, 8, 7, 4 and 3
/// steps. Without the rounding, and with the fade fitted without it, five of the points were 2.9 to 3.9 of 255 brighter.
#[test]
fn a_soft_lamps_light_comes_in_steps_as_recorded() {
	let lamp = Vec3::new(-30.0, 34.0, -94.0);
	let mut parts = [floor(lamp - Vec3::Y * 7.0, Vec3::new(60.0, 2.0, 60.0))];
	parts[0].cast_shadow = false;
	let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 0.33, 16.0, WHITE, true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target) = (Vec3::new(-126.0, 319.29, 2.01), Vec3::new(-126.0, 32.0, 2.0));
	let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
	let recorded = [(0.0, 0.0, 154.3125), (8.0, 0.0, 141.9375), (8.0, 4.0, 135.6875), (8.0, 8.0, 112.1875), (12.0, 4.0, 102.375), (12.0, 8.0, 69.0), (16.0, 0.0, 53.9375)];
	assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 45.0, recorded.into_iter().map(|(dx, dz, level)| (lamp + Vec3::new(dx, -6.0, dz), [level; 3])));
}

/// Under LightingStyle Soft a white PointLight of Brightness 1 gives a surface 1.9832 of light over its albedo (common.wgsl
/// VOXEL_LIGHT_SURFACES_SOFT): a grey SmoothPlastic floor 6 studs under one of Range 16 and Brightness 0.88 with no other light, seen from
/// 319 studs up through Roblox's default fog (studio-automation 3d-light/lane-voxel-colors, the place's Technology Voxel, Studio 0.751;
/// means of 48x48 pixels round points `dx` and `dz` studs from the lamp). With 1.9753 every point was 0.3 to 0.5 of 255 darker.
#[test]
fn a_soft_lamp_gives_a_floor_as_much_light_as_recorded() {
	let lamp = Vec3::new(-222.0, 34.0, -94.0);
	let parts = [PartSpec { color: [163; 3], cast_shadow: false, ..floor(lamp - Vec3::Y * 7.0, Vec3::new(60.0, 2.0, 60.0)) }];
	let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 0.88, 16.0, WHITE, true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target) = (Vec3::new(-62.0, 319.29, 2.01), Vec3::new(-62.0, 32.0, 2.0));
	let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
	let recorded = [(0.0, 0.0, 159.816), (8.0, 0.0, 143.756), (0.0, 8.0, 144.31), (8.0, 8.0, 113.997), (-8.0, -8.0, 114.214), (12.0, 0.0, 110.173), (12.0, 8.0, 75.777), (16.0, 0.0, 57.546)];
	let points = recorded.into_iter().map(|(dx, dz, level)| (lamp + Vec3::new(dx, -6.0, dz), [level; 3])).collect();
	assert_means(0.25, &Picture::of(&drawn, VIEW.0), 48, eye, target, 45.0, points);
}

/// What a lamp gives the voxels round it to the last recorded step (common.wgsl VOXEL_FADE_START, _END, _LENGTH, VOXEL_STEPS): of the 2,072
/// different voxels read off white and grey floors 6 studs under single white PointLights without parts (studio-automation
/// 3d-light/lane-voxel-fade, -fade-far, -colors, -scales-01, Technology Voxel, Studio 0.751) the ones that leave the constants the least
/// room: Range, Brightness, how far the lamp is from the voxel's middle along X, Y and Z, and the steps. 41.69 with 4.65 gives the voxels
/// marked here a step too many.
#[test]
fn a_lamps_voxels_hold_the_recorded_steps() {
	let common = include_str!("../../shaders/common.wgsl");
	let constant = |name: &str| -> f32 {
		let start = format!("const {name}: f32 = ");
		let value = common.lines().find_map(|line| line.strip_prefix(start.as_str())).expect("common.wgsl's constant");
		value.trim_end_matches(';').split(" / ").map(|number| number.parse::<f32>().expect("a number")).reduce(|a, b| a / b).expect("a number")
	};
	// (VOXEL_STEPS counts a white light of Brightness 1 as 1.98)
	let (start, end, length, steps) = (constant("VOXEL_FADE_START"), constant("VOXEL_FADE_END"), constant("VOXEL_FADE_LENGTH"), constant("VOXEL_STEPS") * 1.98);
	let held = |range: f32, brightness: f32, away: Vec3| -> f32 {
		let fade = |distance: f32| {
			let edge = ((distance - start * range) / ((end - start) * range)).clamp(0.0, 1.0);
			let past = (distance - start * range).max(0.0) / length;
			(1.0 - edge * edge * (3.0 - 2.0 * edge)) / (1.0 + past * past)
		};
		// the voxel and its 26 neighbours
		let sum: f32 = (0..27).map(|cell| fade((away + Vec3::new((cell % 3) as f32, (cell / 3 % 3) as f32, (cell / 9) as f32) * 4.0 - 4.0).length())).sum();
		steps * brightness * sum / 27.0
	};
	for (range, brightness, away, recorded) in [
		(6.0, 4.5, [5.0, 0.0, 4.6], 31.0),
		(8.0, 4.5, [4.8, 0.6, 9.3], 17.0),
		(10.0, 0.88, [4.0, 0.0, 4.0], 21.0),
		(10.0, 3.0, [8.0, 0.0, 8.0], 16.0),
		(12.0, 4.5, [9.5, 1.4, 0.2], 82.0),    // 41.69 with 4.65: 83
		(16.0, 4.506, [0.0, 0.0, 16.0], 42.0), // 43
		(16.0, 4.5, [17.0, 0.0, 3.4], 18.0),   // 19
		(20.0, 4.5, [12.8, 0.6, 6.7], 119.0),  // 120
		(20.0, 4.5, [19.0, 0.0, 11.4], 9.0),
		(24.0, 4.5, [13.0, 0.0, 11.4], 129.0), // 130
		(24.0, 4.5, [15.0, 0.0, 12.6], 86.0),
		(24.0, 4.5, [17.0, 0.0, 15.4], 33.0), // 34
		(32.0, 4.5, [7.0, 0.0, 24.6], 95.0),  // 96
		(32.0, 4.5, [25.0, 0.0, 3.4], 101.0),
		(40.0, 4.5, [3.0, 0.0, 32.6], 82.0),   // 83
		(40.0, 4.5, [11.0, 0.0, 28.6], 114.0), // 115
		(40.0, 4.5, [20.0, 0.0, 24.0], 104.0),
		(60.0, 4.5, [3.0, 0.0, 47.4], 87.0),
		(60.0, 4.5, [8.0, 0.0, 44.0], 125.0),  // 126
		(60.0, 4.5, [15.0, 0.0, 43.4], 108.0), // 109
	] {
		let held = held(range, brightness, Vec3::from(away));
		assert_eq!((held + 0.5).floor(), recorded, "Range {range}, Brightness {brightness}, the lamp {away:?} from the voxel's middle: {held}");
	}
}

/// Under LightingStyle Soft a voxel brighter than 255 steps holds a colour and how many times it, which mix each by itself between two
/// voxels (common.wgsl VOXEL_FULL): a dark grey floor 6 studs under a shadowed white PointLight of Brightness 32.925, up to 1,373 steps
/// (studio-automation 3d-light/lane-voxel-scales-01, as in the test above; means of 4x4 pixels, `dx` and `dz` studs from the lamp). The
/// first two points are the middles of voxels, the others lie between them: with the light itself mixed those were 3.4 to 3.6 of 255
/// brighter.
#[test]
fn a_bright_soft_lamps_light_mixes_between_voxels_as_recorded() {
	let lamp = Vec3::new(-222.0, 34.0, -94.0);
	let parts = [PartSpec { color: [25; 3], cast_shadow: false, ..floor(lamp - Vec3::Y * 7.0, Vec3::new(60.0, 2.0, 60.0)) }];
	let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 32.925, 16.0, WHITE, true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target) = (Vec3::new(-126.0, 319.29, 2.01), Vec3::new(-126.0, 32.0, 2.0));
	let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
	let recorded = [(0.0, 0.0, 149.75), (8.0, 0.0, 140.8125), (7.0, 14.0, 49.625), (14.0, -7.0, 50.6875), (-14.0, -7.0, 52.5625), (-7.0, -14.0, 52.4375), (9.0, 14.0, 37.125)];
	assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 45.0, recorded.into_iter().map(|(dx, dz, level)| (lamp + Vec3::new(dx, -6.0, dz), [level; 3])));
}

/// Under LightingStyle Soft a lamp's light spreads outward from the lamp's own chunk of 32 x 16 x 32 voxels (`Visibility`,
/// voxel_field.wgsl `kept_near`): a closed room round the corner of eight chunks, its shadowed warm PointLight 3 studs below the
/// border along Z, with no other light (studio-automation 3d-light/lane-voxel-room-lamp, the place's Technology Voxel, Studio
/// 0.751). On the walls and the ceiling 1.5 studs or more from their corners and from the window. With the light starting whole
/// past the border too, and with the neighbour's share past every upper side, the first two were 3.2 to 7.5 of 255 brighter, the
/// others by 2.4 to 5.2 in their worst channel.
#[test]
fn a_soft_lamps_light_spreads_from_its_own_chunk_as_recorded() {
	let (grey, plaster) = ([163; 3], [217, 209, 199]);
	let parts = [
		(Vec3::new(0.0, -0.5, 0.0), Vec3::new(64.0, 1.0, 64.0), grey),
		(Vec3::new(0.0, 6.25, 0.0), Vec3::new(12.0, 0.5, 12.0), plaster),
		(Vec3::new(-6.0, 3.0, 0.0), Vec3::new(0.5, 6.0, 12.0), plaster),
		(Vec3::new(6.0, 3.0, 0.0), Vec3::new(0.5, 6.0, 12.0), plaster),
		(Vec3::new(0.0, 3.0, -6.0), Vec3::new(12.0, 6.0, 0.5), plaster),
		(Vec3::new(-4.0, 3.0, 6.0), Vec3::new(4.0, 6.0, 0.5), plaster),
		(Vec3::new(4.0, 3.0, 6.0), Vec3::new(4.0, 6.0, 0.5), plaster),
		(Vec3::new(0.0, 1.25, 6.0), Vec3::new(4.0, 2.5, 0.5), plaster),
		(Vec3::new(0.0, 5.25, 6.0), Vec3::new(4.0, 1.5, 0.5), plaster),
		(Vec3::new(-2.0, 1.0, -2.0), Vec3::splat(2.0), [76, 102, 204]),
	]
	.map(|(at, size, color)| PartSpec { color, ..floor(at, size) });
	let mut scene = night_with(&parts, &[point(2.5, 4.5, -3.0, 1.5, 10.0, [255, 192, 128], true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target) = (Vec3::new(4.5, 4.5, 4.0), Vec3::new(-1.0, 2.0, -3.0));
	let drawn = picture(&scene, eye, target, 70.0, Background::Color([0.0; 3]));
	let recorded = [
		(Vec3::new(-5.75, 3.2, 2.4), [179.0, 131.0, 67.25]),
		(Vec3::new(-5.75, 2.4, 0.6), [187.0, 140.0, 74.1875]),
		(Vec3::new(-5.75, 3.6, -1.0), [196.4375, 151.0, 84.5625]),
		(Vec3::new(-0.8, 2.6, -5.75), [179.0, 130.875, 68.4375]),
		(Vec3::new(-1.2, 6.0, -1.4), [137.75, 91.5625, 44.875]),
		(Vec3::new(5.75, 2.6, -1.6), [190.0, 143.0, 80.0]),
	];
	let shown = Picture::of(&drawn, VIEW.0);
	assert_levels(&shown, eye, target, 70.0, recorded.into_iter());
	// where the voxel at the corner of the eight chunks lights the ceiling and a wall's foot, means of 16 x 16 pixels: with a third
	// for each side it is past, its green came out a whole step short, 1.2 to 1.7 of 255 here
	let corner = vec![
		(Vec3::new(0.0, 6.0, 2.0), [142.18, 97.26, 44.01]),
		(Vec3::new(0.0, 6.0, 1.0), [145.82, 100.14, 46.96]),
		(Vec3::new(1.0, 6.0, 1.0), [154.94, 108.29, 52.04]),
		(Vec3::new(-5.75, 0.5, 2.0), [155.46, 108.87, 50.91]),
		(Vec3::new(-5.75, 0.5, 3.0), [144.26, 98.53, 45.24]),
	];
	assert_means(0.9, &shown, 16, eye, target, 70.0, corner);
}

/// Under LightingStyle Soft a voxel past the end of the lamp's chunk weighs its nearer neighbours' light by its own distance
/// (voxel_field.rs `upper_face`): a floor 6 studs under a shadowed white PointLight and a 4-stud block beside it, the block across the
/// borders along X and Z, two voxels past the lamp's across the one along X, and below the one along X and above the one along Z
/// (studio-automation 3d-light/lane-voxel-lamps, the place's Technology Voxel, Studio 0.751; its picture `below`, whose other floors are 60
/// studs of dark away). By the weight used within a chunk these were 4 to 19 of 255 off, brighter behind the corners and darker on the
/// straight way.
#[test]
fn a_soft_lamps_light_past_its_chunk_is_weighed_as_recorded() {
	let (eye, target) = (Vec3::new(0.0, 336.19, 1056.01), Vec3::new(0.0, 32.0, 1056.0));
	let grey = |level: f32| [level; 3];
	let floors = [
		(
			Vec3::new(0.0, 32.0, 1024.0),
			Vec3::new(-2.0, 2.0, -2.0),
			Vec3::splat(2.0),
			vec![
				(Vec3::new(2.0, 28.0, 1030.0), grey(115.875)),
				(Vec3::new(2.0, 28.0, 1034.0), grey(84.1875)),
				(Vec3::new(2.0, 28.0, 1038.0), grey(38.375)),
				(Vec3::new(6.0, 28.0, 1038.0), grey(13.0625)),
				(Vec3::new(10.0, 28.0, 1026.0), grey(84.25)),
				(Vec3::new(10.0, 28.0, 1034.0), grey(19.0625)),
			],
		),
		(
			Vec3::new(128.0, 32.0, 1088.0),
			Vec3::new(-6.0, 2.0, 2.0),
			Vec3::splat(2.0),
			vec![
				(Vec3::new(130.0, 28.0, 1078.0), grey(76.0625)),
				(Vec3::new(130.0, 28.0, 1082.0), grey(114.5625)),
				(Vec3::new(138.0, 28.0, 1082.0), grey(18.625)),
				(Vec3::new(138.0, 28.0, 1086.0), [29.75, 29.75, 29.6875]),
				(Vec3::new(138.0, 28.0, 1090.0), grey(45.25)),
			],
		),
		(
			Vec3::new(128.0, 32.0, 1152.0),
			Vec3::new(2.0, 2.0, -2.0),
			Vec3::new(-2.0, 2.0, 2.0),
			vec![
				(Vec3::new(118.0, 28.0, 1162.0), grey(28.25)),
				(Vec3::new(122.0, 28.0, 1154.0), grey(126.8125)),
				(Vec3::new(122.0, 28.0, 1158.0), grey(90.4375)),
				(Vec3::new(122.0, 28.0, 1162.0), grey(61.0625)),
			],
		),
	];
	for (corner, lamp, block, recorded) in floors {
		let parts = [
			PartSpec { color: [53; 3], cast_shadow: false, ..floor(corner + Vec3::new(0.0, -4.5, 0.0), Vec3::new(60.0, 1.0, 60.0)) },
			PartSpec { color: [127; 3], ..floor(corner + block, Vec3::splat(4.0)) },
		];
		let lamp = corner + lamp;
		let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 9.0, 16.0, WHITE, true)], &[]);
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
		environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
		let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
		assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 45.0, recorded.into_iter());
	}
}

/// Under LightingStyle Soft a ball holds back a lamp's light by its shape, as it does the sun's (lightgrid.rs `Filler::shape_seen`): a floor
/// 6 studs under a shadowed white PointLight with a 12-stud Ball beside it, along the row 10 studs past the ball's middle (studio-automation
/// 3d-light/lane-voxel-depth-x, the place's Technology Voxel, Studio 0.751). By the ball's box these are 10 to 16 of 255 darker. Over the
/// whole floor, read a stud apart, the light is 7.5 off by the box and 0.8 by the shape (rms).
#[test]
fn a_ball_holds_back_a_soft_lamps_light_by_its_shape_as_recorded() {
	let (eye, target) = (Vec3::new(-30.0, 319.29, 2.01), Vec3::new(-30.0, 32.0, 2.0));
	let corner = Vec3::new(160.0, 32.0, 96.0);
	let parts = [
		PartSpec { color: [76; 3], cast_shadow: false, ..floor(corner + Vec3::new(2.0, -5.0, 2.0), Vec3::new(60.0, 2.0, 60.0)) },
		// Enum.PartType.Ball
		PartSpec { color: [76; 3], shape: Some(0), ..floor(corner + Vec3::new(-8.0, 2.0, 2.0), Vec3::splat(12.0)) },
	];
	let lamp = corner + Vec3::splat(2.0);
	let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 4.5, 16.0, WHITE, true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
	let recorded = [(-12.0, 33.25), (-10.0, 52.6875), (-8.0, 78.6875), (-6.0, 99.75), (-4.0, 117.625)];
	assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 45.0, recorded.into_iter().map(|(dx, level)| (corner + Vec3::new(dx, -4.0, 12.0), [level; 3])));
}

/// Under LightingStyle Soft a voxel takes a lamp's light from its nearer neighbours less what it covers, held at none once they are summed
/// (voxel_field.rs `propagate`): the floor behind a wall 2 studs thick and turned by 45 degrees, 6 studs under a shadowed white PointLight
/// (studio-automation 3d-light/lane-voxel-turned, the place's Technology Voxel, Studio 0.751, two takes alike). With each neighbour's light
/// held at none before the sum these are 7 to 8.5 of 255 lighter, and with the wall's cover by columns through it 12 to 15.
#[test]
fn a_turned_wall_holds_back_a_soft_lamps_light_as_recorded() {
	let (eye, target) = (Vec3::new(-30.0, 319.29, 2.01), Vec3::new(-30.0, 32.0, 2.0));
	let corner = Vec3::new(-224.0, 32.0, 96.0);
	let turned = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_4), corner + Vec3::new(-2.0, 2.0, 2.0));
	let parts = [
		PartSpec { color: [53; 3], cast_shadow: false, ..floor(corner + Vec3::new(2.0, -4.5, 2.0), Vec3::new(60.0, 1.0, 60.0)) },
		PartSpec { color: [127; 3], cframe: turned, ..floor(corner, Vec3::new(2.0, 12.0, 24.0)) },
	];
	let lamp = corner + Vec3::splat(2.0);
	let mut scene = night_with(&parts, &[point(lamp.x, lamp.y, lamp.z, 9.0, 16.0, WHITE, true)], &[]);
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
	environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let drawn = picture(&scene, eye, target, 45.0, Background::Color([0.0; 3]));
	let recorded = [(-6.0, -10.0, 30.0625), (-4.0, -10.0, 56.0625), (-4.0, -8.0, 65.5), (-2.0, -6.0, 101.625)];
	assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 45.0, recorded.into_iter().map(|(dx, dz, level)| (corner + Vec3::new(dx, -4.0, dz), [level; 3])));
}

/// Under LightingStyle Soft contact shade goes by the light as ExposureCompensation leaves it (common.wgsl `soft_left`): a light grey
/// corner with two blocks under an even Ambient of (255, 180, 128), at three exposures (studio-automation 3d-light/lane-voxel-lamps, its
/// pictures `exposure-minus2`, `exposure-minus1` and `exposure-plus1`, the place's Technology Voxel, Studio 0.751). Behind the top of the
/// larger block, at the back wall's foot and at the left wall's. By the light before the exposure the first point was 6.6 and 5.1 of 255 too
/// light at -2 and -1 and 6.3 too dark at 1.
#[test]
fn soft_contact_shade_goes_by_the_exposed_light_as_recorded() {
	let grey = [204; 3];
	let parts = [
		(Vec3::new(0.0, -1.0, 0.0), Vec3::new(40.0, 2.0, 40.0)),
		(Vec3::new(0.0, 10.0, -11.0), Vec3::new(40.0, 20.0, 2.0)),
		(Vec3::new(-11.0, 10.0, 0.0), Vec3::new(2.0, 20.0, 40.0)),
		(Vec3::new(-3.0, 2.0, -7.5), Vec3::splat(4.0)),
		(Vec3::new(3.0, 1.0, -4.0), Vec3::splat(2.0)),
	]
	.map(|(at, size)| PartSpec { color: grey, cast_shadow: false, ..floor(at, size) });
	let (eye, target) = (Vec3::new(9.0, 7.0, 8.0), Vec3::new(-3.0, 1.5, -6.0));
	let points = [Vec3::new(-3.0, 4.0, -10.0), Vec3::new(-5.5, 4.0, -10.0), Vec3::new(3.0, 0.15, -10.0), Vec3::new(-9.8, 0.0, -4.0)];
	let recorded: [(f32, [[f32; 3]; 4]); 3] = [
		(-2.0, [[65.5625, 35.0, 18.0625], [74.3125, 40.6875, 21.5], [83.75, 47.25, 25.1875], [84.6875, 47.6875, 25.625]]),
		(-1.0, [[113.25, 65.375, 35.375], [123.875, 74.125, 41.125], [134.5625, 83.5, 47.5625], [135.625, 84.375, 48.125]]),
		(1.0, [[221.4375, 171.5625, 114.0], [225.1875, 180.125, 124.6875], [228.6875, 188.375, 135.25], [229.125, 189.0625, 136.3125]]),
	];
	let even = Color3::new(1.0, 180.0 / 255.0, 128.0 / 255.0);
	for (exposure, levels) in recorded {
		let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into()), ("ExposureCompensation", exposure.into())]);
		scene.environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
		let drawn = picture(&scene, eye, target, 50.0, Background::Color([0.0; 3]));
		assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, 50.0, points.into_iter().zip(levels));
	}
}

/// What LightingStyle Soft's contact shade leaves where Realistic's leaves more or less (common.wgsl `soft_left`): four greys behind black bars
/// under an Ambient of 1, both styles (studio-public-api 3d-surface/ao-greys-white-realistic and ao-greys-white-soft, Studio 0.751).
/// `recorded` is, for each grey, the last of Realistic's levels that is deep shade, 0.4 to 0.65 of the plain light, and the level Soft shows
/// where Realistic shows the first of each pair. The two pictures drawn here are held against each other, so the shade's own shape
/// doesn't enter. In the deep shade of the two middle greys the law before this one, a power of `seen`, is 0.4 to 1.0 of a level too dark, this one
/// at most 0.3 off (worked out on Roblox's own Realistic picture; drawn here, 0.2, and one column 0.6).
#[test]
fn soft_contact_shade_beside_realistics_as_recorded() {
	type Curve = [(f32, f32); 8];
	let recorded: [(f32, f32, Curve); 4] = [
		(0.3, 44.0, [(29.0, 31.1), (33.0, 35.2), (37.0, 39.1), (41.0, 42.9), (46.0, 47.6), (50.0, 51.4), (54.0, 55.1), (58.0, 58.6)]),
		(0.55, 113.0, [(81.0, 94.7), (89.0, 101.3), (97.0, 107.6), (105.0, 114.1), (113.0, 120.5), (121.0, 126.5), (129.0, 132.8), (137.0, 139.0)]),
		(0.8, 170.0, [(133.0, 158.8), (142.0, 164.4), (150.0, 169.2), (159.0, 174.7), (167.0, 179.3), (176.0, 184.9), (184.0, 189.7), (193.0, 195.3)]),
		(1.0, 201.0, [(168.0, 197.2), (175.0, 200.6), (183.0, 204.1), (190.0, 207.3), (197.0, 210.5), (204.0, 213.6), (212.0, 217.4), (219.0, 221.1)]),
	];
	let bars = |i: usize| Vec3::new(4.0 * i as f32 - 6.0, 2.0, 0.0);
	let parts: Vec<PartSpec> = (0..4)
		.flat_map(|i| {
			let grey = [(recorded[i].0 * 255.0).round() as u8; 3];
			let boxes = [(grey, bars(i) - Vec3::Z * 2.0, Vec3::new(4.0, 30.0, 1.0)), ([0; 3], bars(i) - Vec3::Z * 0.25, Vec3::new(0.5, 30.0, 0.5))];
			boxes.map(|(color, at, size)| PartSpec { color, cast_shadow: false, ..floor(at, size) })
		})
		.collect();
	let even = Color3::new(1.0, 1.0, 1.0);
	let (eye, target, fov) = (Vec3::new(0.0, 2.0, 7.0), Vec3::new(0.0, 2.0, 0.0), 70.0f32);
	let drawn = [0, crate::scene::environment::LIGHTING_STYLE_SOFT].map(|style| {
		let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into())]);
		scene.environment.lighting_style = style;
		picture(&scene, eye, target, fov, Background::Color([0.0; 3]))
	});
	let (width, height) = (VIEW.0 as usize, VIEW.1 as usize);
	// the mean of 32 rows, along which nothing changes
	let level = |picture: &[u8], x: usize| (height / 2 - 16..height / 2 + 16).map(|y| picture[(y * width + x) * 4 + 1] as f32).sum::<f32>() / 32.0;
	// pixels a stud on the greys, 8.5 studs away
	let stud = height as f32 / (2.0 * 8.5 * (fov.to_radians() / 2.0).tan());
	let mean = |off: &[f32]| off.iter().sum::<f32>() / off.len() as f32;
	let mut middle_deep: Vec<f32> = Vec::new();
	for (i, (grey, deep_to, curve)) in recorded.iter().enumerate() {
		let middle = width as f32 / 2.0 + bars(i).x * stud;
		let (mut deep, mut faint) = (Vec::new(), Vec::new());
		for x in (middle - 1.9 * stud) as usize..(middle + 1.9 * stud) as usize {
			// (a column the bar's outline crosses is part black)
			if level(&drawn[0], x - 2).min(level(&drawn[0], x + 2)) < curve[0].0 * 0.8 {
				continue;
			}
			let (realistic, soft) = (level(&drawn[0], x), level(&drawn[1], x));
			let Some(pair) = curve.windows(2).find(|pair| pair[0].0 <= realistic && realistic <= pair[1].0) else { continue };
			let expected = pair[0].1 + (pair[1].1 - pair[0].1) * (realistic - pair[0].0) / (pair[1].0 - pair[0].0);
			assert!((soft - expected).abs() < 1.5, "grey {grey}, column {x}: Realistic {realistic}, Soft {soft}, recorded {expected}");
			if realistic <= *deep_to { deep.push(soft - expected) } else { faint.push(soft - expected) }
		}
		assert!(deep.len() > 8 && faint.len() > 8, "grey {grey}: only {} and {} columns in the shade", deep.len(), faint.len());
		for (which, off) in [("deep", &deep), ("faint", &faint)] {
			assert!(mean(off).abs() < 0.45, "grey {grey}: Soft {} off the recording over {} columns of {which} shade", mean(off), off.len());
		}
		if i == 1 || i == 2 {
			middle_deep.extend(deep);
		}
	}
	assert!(mean(&middle_deep).abs() < 0.35, "Soft {} off the recording in the deep shade of the two middle greys", mean(&middle_deep));
}

/// Which colour LightingStyle Soft's contact shade goes by: not the pixel's own but the picture's at half its size (soft_shade.wgsl), so a black bar
/// deepens the shade on the grey beside it. The scene of [`soft_contact_shade_beside_realistics_as_recorded`] and its recordings (studio-public-api
/// 3d-surface/ao-greys-white-realistic and ao-greys-white-soft, Studio 0.751), in the recording's own pixels: the two or three columns of
/// grey next to a bar's edges, and how much lighter Soft is there than Realistic. By the pixel's own colour Soft was up to 12 of 255 too light.
#[test]
fn soft_contact_shade_goes_by_the_picture_at_half_its_size_as_recorded() {
	let parts: Vec<PartSpec> = [77, 140, 204, 255]
		.into_iter()
		.enumerate()
		.flat_map(|(i, grey)| {
			let at = Vec3::new(4.0 * i as f32 - 6.0, 2.0, 0.0);
			let boxes = [([grey; 3], at - Vec3::Z * 2.0, Vec3::new(4.0, 30.0, 1.0)), ([0; 3], at - Vec3::Z * 0.25, Vec3::new(0.5, 30.0, 0.5))];
			boxes.map(|(color, at, size)| PartSpec { color, cast_shadow: false, ..floor(at, size) })
		})
		.collect();
	let even = Color3::new(1.0, 1.0, 1.0);
	// (the recording is 2880 x 1620 at a field of view of 40; this is its middle, an even number of pixels in from each side, so that the
	// same pixels make one of the half-size picture's)
	let (width, height) = (1200, 360);
	let fov = 2.0 * (20.0f32.to_radians().tan() * height as f32 / 1620.0).atan().to_degrees();
	let camera = CameraSpec::LookAt { eye: [0.0, 2.0, 15.0], target: [0.0, 2.0, 0.0], fov };
	let view = ViewRequest { width: width as u32, height: height as u32, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let [realistic, soft] = [0, crate::scene::environment::LIGHTING_STYLE_SOFT].map(|style| {
		let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into())]);
		scene.environment.lighting_style = style;
		views.draw(&scene, &view)
	});
	// the recording's column, and Soft's level there less Realistic's
	let recorded = [(1104, 15.1), (1105, 11.9), (1189, 10.0), (1190, 14.0), (1191, 15.2), (1688, 31.0), (1689, 28.5), (1690, 23.9), (1774, 25.0), (1775, 30.7), (1776, 28.0)];
	// the mean of 32 rows, along which nothing changes
	let level = |pixels: &[[f32; 3]], x: usize| (height / 2 - 16..height / 2 + 16).map(|y| pixels[y * width + x][1]).sum::<f32>() / 32.0;
	let off = recorded.map(|(x, lighter): (usize, f32)| level(&soft, x - 840) - level(&realistic, x - 840) - lighter);
	let mean = off.iter().sum::<f32>() / off.len() as f32;
	assert!(off.iter().all(|off| off.abs() < 2.5) && mean.abs() < 0.8, "Soft less Realistic is {off:?} of 255 off the recording's, {mean} in the mean");
	// and beside the two bars, over the 3rd to the 14th pixel from each edge: a client's Soft reads the shade an eighth of a pixel to the right,
	// so what lies to the right of a bar is lighter for it and what lies to the left darker. Read at the pixel itself, the right sides come out
	// 0.8 too dark against the left ones
	let beside = [(1104, -1, 10.12), (1189, 1, 10.07), (1689, -1, 15.99), (1774, 1, 15.80)];
	let [left, right, next_left, next_right] = beside.map(|(edge, way, lighter): (i32, i32, f32)| {
		let columns = (3..15).map(|i| (edge + way * i - 840) as usize);
		columns.map(|x| level(&soft, x) - level(&realistic, x)).sum::<f32>() / 12.0 - lighter
	});
	let apart = (right - left + next_right - next_left) / 2.0;
	assert!(apart.abs() < 0.4, "Soft less Realistic is {apart} of 255 more off to the right of the bars than to the left: {left} {right} {next_left} {next_right}");
}

/// Under LightingStyle Soft a Neon block's own light takes contact shade at its foot, as any light does; under Realistic it takes none. Its light is
/// just over what the glow starts at, so the glow on the floor before it shows the shade several times enlarged (studio-public-api
/// 3d-surface/ao-foot-neon-soft, Studio 0.751). Under the law before this one, a power of `seen`, the floor before the foot was up to 8.8 of 255 too
/// light.
#[test]
fn soft_contact_shade_dims_a_neon_blocks_foot_and_its_glow_as_recorded() {
	let grey = [163, 162, 165];
	let parts = [
		PartSpec { color: grey, ..floor(Vec3::new(0.0, -0.5, 0.0), Vec3::new(80.0, 1.0, 80.0)) },
		PartSpec { color: grey, material: 288, ..floor(Vec3::new(0.0, 5.0, -2.0), Vec3::new(6.0, 10.0, 4.0)) },
	];
	let even = Color3::new(0.5, 0.5, 0.5);
	let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into())]);
	scene.environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target, fov) = (Vec3::new(0.0, 10.0, 24.0), Vec3::new(0.0, 3.0, 0.0), 40.0);
	let drawn = picture(&scene, eye, target, fov, Background::Color([0.0; 3]));
	let recorded: [([f32; 3], [f32; 3]); 9] = [
		([0.0, 0.4, 0.0], [252.0, 252.0, 252.375]),
		([0.0, 0.2, 0.0], [249.5, 249.25, 250.25]),
		([0.0, 0.1, 0.0], [246.0, 245.5, 247.0]),
		([0.0, 0.0, 0.1], [96.4375, 95.125, 97.6875]),
		([0.0, 0.0, 0.2], [92.8125, 91.4375, 93.8125]),
		([1.5, 0.0, 0.2], [96.3125, 95.0625, 97.8125]),
		([0.0, 0.0, 0.4], [87.0, 85.625, 88.125]),
		([0.0, 0.0, 0.7], [80.875, 80.125, 82.1875]),
		([0.0, 0.0, 1.2], [74.1875, 73.5, 75.6875]),
	];
	assert_levels(&Picture::of(&drawn, VIEW.0), eye, target, fov, recorded.into_iter().map(|(point, level)| (Vec3::from(point), level)));
}

/// Under LightingStyle Soft contact shade acts on a surface's light as the scene stores it, at most 7.75 (soft_shade.wgsl): a Neon ball gives
/// off 25, and by that it would take no shade at its foot and its glow on the floor before it none either. The ball of the scene board's
/// lighting-style/shiny-Compatibility-Soft-quality (our own automation tool, both takes the same), down its middle: the green of the ball, then
/// the red its glow gives the floor. The floor here is an even Ambient's, as light as that scene's in red but not in green and blue, so those
/// aren't compared. With the shade before the cap the floor was 6 to 10 of 255 too red.
#[test]
fn soft_contact_shade_acts_on_neon_as_the_scene_stores_it_as_recorded() {
	let parts = [
		PartSpec { color: [63, 77, 92], cast_shadow: false, ..floor(Vec3::Y * -0.5, Vec3::new(60.0, 1.0, 60.0)) },
		PartSpec { shape: Some(0), color: [255, 102, 26], material: 288, cast_shadow: false, ..floor(Vec3::Y * 0.9, Vec3::splat(1.8)) },
	];
	let even = Color3::new(1.0, 1.0, 1.0);
	let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into())]);
	scene.environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	// (the recording is the middle 640 x 360 of a window of 644 x 404, whose size the glow goes by)
	let (width, aside, above) = (644, 2, 22);
	let camera = CameraSpec::LookAt { eye: [0.0, 3.0, 7.0], target: [0.0, 0.9, 0.0], fov: 49.861_748 };
	let view = ViewRequest { width: width as u32, height: 404, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	// the recording's row, the channel and its mean over columns 316 to 323
	let recorded: [(usize, usize, f32); 9] = [
		(216, 1, 203.25), (222, 1, 198.0), (228, 1, 183.375), (231, 1, 166.125),
		(234, 0, 200.25), (237, 0, 140.75), (240, 0, 85.875), (243, 0, 62.875), (246, 0, 52.5),
	];
	let off = recorded.map(|(row, channel, level)| (316..324).map(|x| pixels[(row + above) * width + x + aside][channel]).sum::<f32>() / 8.0 - level);
	assert!(off.iter().all(|off| off.abs() <= MATCH), "the ball's green and the floor's red are {off:?} of 255 off");
}

/// In an Atmosphere's haze LightingStyle Soft's contact shade draws no edge into bright Neon: the shaded foot of the Neon ball of
/// [`soft_contact_shade_acts_on_neon_as_the_scene_stores_it_as_recorded`] is as red as the rest of it. (No recording shows
/// the two together. With the ball's light cut to what the scene stores before the haze where the shade lies, and after it elsewhere, the foot
/// was 11 of 255 darker.)
#[test]
fn soft_contact_shade_draws_no_edge_into_neon_in_an_atmosphere() {
	let parts = [
		PartSpec { color: [63, 77, 92], cast_shadow: false, ..floor(Vec3::Y * -0.5, Vec3::new(60.0, 1.0, 60.0)) },
		PartSpec { shape: Some(0), color: [255, 102, 26], material: 288, cast_shadow: false, ..floor(Vec3::Y * 0.9, Vec3::splat(1.8)) },
	];
	let even = Color3::new(1.0, 1.0, 1.0);
	let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into())]);
	scene.environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	// (an Atmosphere shows beside a Sky alone)
	scene.environment.sky = Some(crate::scene::environment::Sky { celestial_bodies_shown: false, ..Default::default() });
	let haze = Vec3::splat(0.78);
	scene.environment.atmosphere = Some(crate::scene::environment::Atmosphere { density: 1.0, offset: 0.0, color: haze, decay: haze * 0.5, glare: 0.0, haze: 0.0 });
	let width = 644;
	let camera = CameraSpec::LookAt { eye: [0.0, 3.0, 7.0], target: [0.0, 0.9, 0.0], fov: 49.861_748 };
	let view = ViewRequest { width: width as u32, height: 404, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	// (from the ball's upper part down to its last rows)
	let red = [182, 222, 232, 242, 250].map(|y| (318..326).map(|x| pixels[y * width + x][0]).sum::<f32>() / 8.0);
	let (least, most) = red.into_iter().fold((255.0f32, 0.0f32), |(least, most), red| (least.min(red), most.max(red)));
	assert!(least > 200.0 && most - least < 1.5, "the ball's red goes from {least} to {most} of 255");
}

/// Under LightingStyle Soft contact shade darkens a surface and the fog before it alike, as far as the fog at the pixel's depth leaves the
/// surface to be seen (mesh.wgsl `fogged`): a floor in strips of six colours, a wall behind it and a row of blocks between them, under an even
/// Ambient, in a black, a white and an orange fog that ends 44 studs off (studio-automation 3d-light/lane-fog-shade, the place's Technology
/// ShadowMap, Roblox 0.751). Four points of the floor in the blocks' shade. With the shade on the surface alone, before the fog, the first was
/// 9.1 and 8.1 of 255 off in the white and the orange one, and the others 3.9 to 6.4.
#[test]
fn soft_contact_shade_lies_on_the_fog_as_recorded() {
	let points = [Vec3::new(3.51, 0.0, -0.66), Vec3::new(-12.85, 0.0, 1.2), Vec3::new(-2.58, 0.0, -1.44), Vec3::new(-9.58, 0.0, 0.16)];
	let recorded: [(f32, [f32; 3], [[f32; 3]; 4]); 3] = [
		(0.7, [0.0; 3], [[93.0, 17.0, 2.0], [62.125; 3], [29.5625; 3], [2.0, 29.3125, 93.0625]]),
		(0.7, [1.0; 3], [[190.625, 171.3125, 167.6875], [191.5; 3], [178.125; 3], [178.5, 183.5, 197.375]]),
		(0.35, [1.0, 0.5, 0.1], [[174.0625, 70.875, 4.0], [182.75, 88.6875, 21.0625], [173.5625, 76.625, 11.1875], [178.25, 81.6875, 32.3125]]),
	];
	for (ambient, [r, g, b], levels) in recorded {
		let (drawn, [eye, target]) = strips_in_fog(ambient, Color3::new(r, g, b));
		assert_levels(&drawn, eye, target, 62.0, points.into_iter().zip(levels));
	}
}

/// The scene of studio-automation 3d-light/lane-fog-shade under Soft and an even `ambient`, in a fog that ends 44 studs off, as r-object draws
/// it, and the camera's eye and target: a floor in strips of six colours, a wall behind it and a row of blocks between them.
fn strips_in_fog(ambient: f32, fog: Color3) -> (Picture, [Vec3; 2]) {
	let colors = [[102; 3], [230; 3], [204, 77, 26], [38; 3], [166; 3], [26, 102, 204]];
	let parts: Vec<PartSpec> = (0..15)
		.flat_map(|strip| {
			let x = 4.0 * strip as f32 - 28.0;
			let boxes = [(Vec3::new(x, -0.5, 10.0), Vec3::new(4.0, 1.0, 60.0)), (Vec3::new(x, 19.0, -4.5), Vec3::new(4.0, 40.0, 1.0)), (Vec3::new(x + 0.5, 1.0, 0.5), Vec3::splat(2.0))];
			boxes.map(|(at, size)| PartSpec { color: colors[strip % 6], cast_shadow: false, ..floor(at, size) })
		})
		.collect();
	let even = Color3::new(ambient, ambient, ambient);
	let mut scene = night_with(&parts, &[], &[("Ambient", even.into()), ("OutdoorAmbient", even.into()), ("FogColor", fog.into()), ("FogStart", 0.0f32.into()), ("FogEnd", 44.0f32.into())]);
	scene.environment.lighting_style = crate::scene::environment::LIGHTING_STYLE_SOFT;
	let (eye, target) = (Vec3::new(0.0, 7.0, 14.0), Vec3::new(0.0, 2.6, -4.0));
	let drawn = picture(&scene, eye, target, 62.0, Background::Color([0.0; 3]));
	(Picture::of(&drawn, VIEW.0), [eye, target])
}

/// Lighting's fog takes 2 (1 - 2^-u) of a surface's light at u of the way from FogStart to FogEnd (common.wgsl `linear_fog_share`): points of the
/// floor and the wall without contact shade, a dark strip in a white fog at u 0.27 to 0.55 and a light one in a black fog at 0.27 to 0.41
/// (studio-automation 3d-light/lane-fog-shade, Roblox 0.751; means of 24x24 pixels, the same in all four takes, Soft and Realistic). With
/// u (1 + 0.325 (1 - u)), fitted before on rows of tiles, they were 0.7 to 1.6 of 255 off.
#[test]
fn fog_thickens_with_the_distance_as_recorded() {
	let recorded = [
		(1.0, vec![(Vec3::new(6.4, 0.0, 6.7), 155.762), (Vec3::new(7.4, 0.0, 5.4), 163.128), (Vec3::new(9.1, 0.0, 3.7), 172.444), (Vec3::new(8.7, 4.8, -4.0), 188.661), (Vec3::new(-15.7, 11.5, -4.0), 198.941)]),
		(0.0, vec![(Vec3::new(-0.5, 0.0, 4.4), 135.08), (Vec3::new(0.3, 0.0, 2.7), 130.573), (Vec3::new(-1.3, 0.0, -0.1), 122.575), (Vec3::new(0.6, 4.3, -4.0), 114.295)]),
	];
	for (fog, points) in recorded {
		let (drawn, [eye, target]) = strips_in_fog(0.7, Color3::new(fog, fog, fog));
		assert_means(0.6, &drawn, 24, eye, target, 62.0, points.into_iter().map(|(at, level): (Vec3, f32)| (at, [level; 3])).collect());
	}
}

/// A part parked a billion studs above the floor or along the sun leaves only the block's shadow. The 4x4 means
/// at the shadow, block, open floor and the distant cube's projected centre agree in both views. Studio 0.751.0.7511587,
/// ClockTime 14, GeographicLatitude 0, quality 21, studio-automation far-parts/20261221-213644 (far-1e9) and
/// far-parts/20261221-213909 (distant), take 1 of two independent takes. Needs Roblox's default sky from an install.
#[test]
fn far_parts_shadow_the_floor_as_recorded() {
	static ABOVE: Shot = Shot::installed_at("far-parts-far-1e9", [0.0, 14.0, -30.0], [0.0; 3], 50.0, (960, 540), 21);
	static ALONG: Shot = Shot::installed_at("far-parts-distant", [0.0, 14.0, -30.0], [0.0; 3], 50.0, (960, 540), 21);
	let points = [
		([429, 263], [68.125, 67.6875, 69.625]),
		([480, 252], [168.0, 30.0, 30.0]),
		([652, 221], [173.125, 172.125, 175.0]),
		([308, 221], [173.125, 172.0, 175.0]),
		([480, 372], [173.375, 172.3125, 175.0]),
		([600, 232], [173.1875, 172.125, 175.0]),
	];
	ABOVE.shows(&points);
	ALONG.shows(&points);
}

/// The third cascade, held out from the first two that set SUN_CASTER_REACH. A grid of 5-stud cubes at different
/// distances up the sun from their spots on the floor. The spots 12 and 24 studs either side of the projected
/// limit, in order from near to far. Studio 0.751.0.7511587, quality 21, studio-automation far-parts/20261221-214051
/// (plane3), two takes identical. Needs Roblox's default sky from an install.
#[test]
fn the_third_map_stops_casting_from_distant_cubes_as_recorded() {
	static GRID: Shot = Shot::installed_at("far-parts-plane3", [0.0, 155.0, -0.01], [0.0; 3], 50.0, (960, 540), 21);
	GRID.shows(&[
		([346, 203], [71.125, 70.125, 72.1875]),
		([547, 304], [71.125, 70.0625, 72.125]),
		([346, 337], [175.0, 174.0, 177.0]),
		([547, 203], [176.625, 175.5625, 178.0]),
	]);
}

/// The brighter side of both objects switches at dusk. Studio 0.751.0.7511587, level 21, studio-automation
/// light-measure (lm-07 and lm-11, 2026-12-21). Both takes gave the same +X minus -X mean RGB levels
/// on the box and ball respectively: -42.93 and -36.56 at 19.14, +38.65 and +38.84 at 19.32.
/// With the offline sky check only the side, using the recording's three-level minimum contrast.
#[test]
fn the_box_and_ball_change_lit_sides_at_dusk() {
	let parts = [
		PartSpec { shape: Some(0), cframe: Affine3A::from_translation(Vec3::Y * 4.0), size: Vec3::splat(6.0), color: [204; 3], ..Default::default() },
		PartSpec { cframe: Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_4), -Vec3::Y * 4.0), size: Vec3::new(5.0, 4.0, 5.0), color: [204; 3], ..Default::default() },
	];
	// The client kept the centre 640 x 360 of a 644 x 404 view, with 45 degrees across the kept height.
	let focal = 180.0 / std::f64::consts::FRAC_PI_8.tan();
	let fov = (2.0 * (202.0 / focal).atan()).to_degrees() as f32;
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 24.0], target: [0.0; 3], fov };
	let view = ViewRequest { width: 644, height: 404, camera, quality: Some(21), gui_scale: Some(1.5), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	for (clock, sign) in [(19.14f32, -1.0), (19.32, 1.0)] {
		let properties: [(&str, Variant); 9] = [
			("ClockTime", clock.into()),
			("GeographicLatitude", 38.0f32.into()),
			("Brightness", 2.0f32.into()),
			("Ambient", Color3::new(0.25, 0.25, 0.25).into()),
			("OutdoorAmbient", Color3::new(0.5, 0.5, 0.5).into()),
			("EnvironmentDiffuseScale", 1.0f32.into()),
			("EnvironmentSpecularScale", 1.0f32.into()),
			("GlobalShadows", true.into()),
			("ShadowSoftness", 0.2f32.into()),
		];
		let scene = super::docs_light_tests::scene(&parts, &properties, vec![]);
		let pixels = views.draw(&scene, &view);
		let level = |x: usize, y: usize| f64::from(pixels[y * 644 + x].iter().sum::<f32>()) / 3.0;
		let mut sums = [0.0f64; 2];
		let mut counts = [0; 2];
		// From +Z, the right half looks towards +X. Pair each pixel centre with its reflection about x = 322.
		for y in 22..382 {
			let v = (202.0 - (y as f64 + 0.5)) / focal;
			for x in 322..642 {
				let u = (x as f64 + 0.5 - 322.0) / focal;
				let delta = || level(x, y) - level(643 - x, y);
				// Ray (u,v,-1) meets the turned box at x + z = 2.5 sqrt(2). Stay inside the face.
				let depth = (24.0 - 2.5 * std::f64::consts::SQRT_2) / (1.0 - u);
				if u * depth > 0.5 && u * depth < 2.8 && (v * depth + 4.0).abs() < 1.4 {
					sums[0] += delta();
					counts[0] += 1;
				}
				// Near intersection with the ball. Read the same band of normals on either side.
				let a = 1.0 + u * u + v * v;
				let b = 24.0 + 4.0 * v;
				let disc = b * b - a * (24.0 * 24.0 + 4.0 * 4.0 - 3.0 * 3.0);
				if disc > 0.0 {
					let depth = (b - disc.sqrt()) / a;
					let nx = u * depth / 3.0;
					let ny = (v * depth - 4.0) / 3.0;
					if nx > 0.4 && nx < 0.75 && ny.abs() < 0.25 {
						sums[1] += delta();
						counts[1] += 1;
					}
				}
			}
		}
		assert_eq!(counts, [2320, 584]);
		for (i, object) in ["box", "ball"].iter().enumerate() {
			let contrast = sums[i] / f64::from(counts[i]);
			assert!(sign * contrast >= 3.0, "{clock} o'clock, {object}: +X minus -X was {contrast}, expected sign {sign}");
		}
	}
}

/// A small red ball at the edge of a spot light's cone, 48 pixels of it where two of its facets meet: the light there is what the
/// facets' covered parts take, not what each takes at the pixel's middle (mesh.wgsl `covered_position`), which is 4 to 6 of 255 more.
/// The scene board's lights/spot-shadows-False (our own automation tool, both takes the same): red, column, row.
#[test]
fn a_facet_takes_a_spot_light_where_it_covers_the_pixel_as_recorded() {
	let grey = [163; 3];
	let parts = [
		PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::Y * -0.5), size: Vec3::new(64.0, 1.0, 64.0), color: [204; 3], ..Default::default() },
		PartSpec { cframe: Affine3A::from_translation(Vec3::new(1.5, 1.5, -1.0)), size: Vec3::new(1.0, 3.0, 1.0), color: grey, ..Default::default() },
		PartSpec { shape: Some(0), cframe: Affine3A::from_translation(Vec3::new(-2.0, 0.75, 1.0)), size: Vec3::splat(1.5), color: [230, 77, 51], ..Default::default() },
		PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 2.0, -4.0)), size: Vec3::new(8.0, 4.0, 0.5), color: [128, 153, 230], ..Default::default() },
	];
	let light = Light { class: "SpotLight", at: Vec3::new(0.0, 5.0, 2.0), brightness: 3.0, range: 14.0, color: WHITE, shadows: false, angle: Some(60.0) };
	// (at the cone's edge the recording's faint light from round about is up to 5 of 255)
	let around: [(&str, Variant); 5] = [
		("Ambient", Color3::new(0.02, 0.02, 0.02).into()),
		("OutdoorAmbient", Color3::new(0.05, 0.05, 0.06).into()),
		("Brightness", 0.0f32.into()),
		("EnvironmentDiffuseScale", 1.0f32.into()),
		("EnvironmentSpecularScale", 1.0f32.into()),
	];
	let scene = night_with(&parts, &[light], &around);
	let camera = CameraSpec::LookAt { eye: [7.0, 6.0, 9.0], target: [0.0, 1.0, 0.0], fov: 55.0 };
	let view = ViewRequest { width: 640, height: 360, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	let recorded: [(usize, usize, u8); 48] = [
		(264, 167, 27), (268, 167, 25), (260, 168, 34), (261, 168, 37), (264, 168, 45), (268, 168, 48), (269, 168, 42), (272, 168, 25),
		(262, 169, 62), (265, 169, 68), (266, 169, 68), (269, 169, 62), (271, 169, 48), (273, 169, 36), (275, 169, 16), (267, 170, 82),
		(269, 170, 78), (273, 170, 56), (256, 171, 54), (257, 171, 61), (262, 171, 103), (263, 171, 104), (264, 171, 106), (267, 171, 101),
		(271, 171, 86), (252, 172, 29), (256, 172, 67), (260, 172, 108), (263, 172, 124), (266, 172, 119), (251, 173, 30), (256, 173, 80),
		(271, 173, 114), (278, 173, 34), (254, 174, 72), (256, 174, 92), (261, 174, 144), (274, 174, 102), (276, 174, 80), (254, 175, 80),
		(251, 176, 56), (277, 176, 85), (250, 177, 54), (252, 177, 77), (255, 177, 106), (249, 179, 52), (253, 179, 97), (250, 181, 71),
	];
	let off: Vec<f32> = recorded.iter().map(|&(x, y, red)| pixels[y * 640 + x][0] - f32::from(red)).collect();
	let mean = off.iter().sum::<f32>() / off.len() as f32;
	let most = off.iter().fold(0.0f32, |most, off| most.max(off.abs()));
	assert!(mean.abs() < 1.0 && most <= 2.0, "red is {mean} of 255 off on average and {most} at most: {off:?}");
}

/// A lamp before a grey wall at z = 0, with a row of four black boards between them, and the levels recorded along the row.
struct EdgeRow {
	/// The camera's distance from the wall, straight before its middle, and its vertical field of view.
	camera: (f32, f32),
	/// None for a PointLight.
	angle: Option<f32>,
	range: f32,
	at: Vec3,
	/// The boards' distance from the lamp.
	near: f32,
	/// Whether the row runs upwards, instead of to the right.
	upright: bool,
	/// The row's place and the boards' width across it: tangents seen from the lamp, as `boards` are along it.
	row: f32,
	width: f32,
	boards: [[f32; 2]; 4],
	/// The picture's column of an upright row, or the picture's row of a level one.
	line: usize,
	/// Pixels along the row, and the mean level of the eight pixels across the row there.
	levels: &'static [(usize, f32)],
}

/// The shadow edges of lamps on a wall lie where the texels of their shadow maps put them, as wide as recorded: faces of 128, 256
/// or 384 texels by the lamp's size on the picture, over 93 degrees of a PointLight's face or the whole Angle of a SpotLight, from
/// a place rounded to whole texels, blurred by a Gaussian of a set number of texels (mod.rs `ShadowLight`). Recordings (our own
/// automation tool): 3d-light/lane-point-shadow-texels-020/2026-12-23-144703-1625c3, lane-point-shadow-texels-035/
/// 2026-12-23-150407-1c514a, lane-point-shadow-texels-080/2026-12-23-170430-e0ff29 and lane-spot-shadow-texels-160/
/// 2026-12-23-145635-ffb235.
#[test]
fn a_lamps_shadow_edges_lie_on_its_maps_texels_as_recorded() {
	let rows = [
		// 128 texels
		EdgeRow {
			camera: (227.279, 45.0),
			angle: None,
			range: 18.0,
			at: Vec3::new(80.0, 40.0, 10.0),
			near: 2.0,
			upright: true,
			row: 0.0,
			width: 0.34,
			boards: [[-0.90249, -0.67146], [-0.47087, -0.25935], [0.25835, 0.45046], [0.66703, 0.8694]],
			line: 2128,
			levels: &[
				(388, 134.0), (389, 117.5), (390, 93.0), (391, 56.0), (408, 60.0), (409, 101.2), (410, 129.0), (411, 148.0), (423, 157.4), (424, 144.8),
				(425, 122.4), (426, 86.0), (442, 70.0), (443, 114.5), (444, 142.9), (445, 162.1), (484, 171.6), (485, 157.6), (486, 133.9), (487, 94.0),
				(504, 52.9), (506, 132.1), (508, 163.6), (519, 158.5), (521, 127.1), (523, 52.2), (543, 70.0), (544, 102.5), (545, 122.2), (546, 134.0),
			],
		},
		// 256 texels
		EdgeRow {
			camera: (134.16, 45.0),
			angle: None,
			range: 18.0,
			at: Vec3::new(64.0, 24.0, 10.0),
			near: 2.0,
			upright: true,
			row: 0.0,
			width: 0.34,
			boards: [[-0.85635, -0.66066], [-0.42534, -0.24268], [0.2598, 0.47731], [0.64461, 0.86908]],
			line: 2372,
			levels: &[
				(329, 140.6), (331, 117.5), (333, 66.5), (365, 51.2), (367, 116.4), (369, 149.8), (387, 156.2), (389, 127.0), (391, 64.0), (420, 49.5),
				(422, 124.0), (424, 160.1), (491, 171.2), (493, 146.6), (495, 87.4), (521, 58.0), (523, 126.4), (525, 159.1), (552, 157.4), (554, 135.0),
				(556, 82.0), (584, 68.0), (586, 120.1), (588, 143.0),
			],
		},
		// 384 texels
		EdgeRow {
			camera: (64.32, 45.0),
			angle: None,
			range: 18.0,
			at: Vec3::new(19.0, 0.0, 10.0),
			near: 2.0,
			upright: true,
			row: 0.0,
			width: 0.34,
			boards: [[-0.88446, -0.63876], [-0.43312, -0.28277], [0.28091, 0.43416], [0.64272, 0.90795]],
			line: 2016,
			levels: &[
				(529, 134.4), (531, 121.0), (533, 98.5), (535, 64.1), (613, 65.1), (615, 105.4), (617, 133.0), (619, 149.9), (672, 163.0), (674, 150.1),
				(676, 128.0), (678, 93.0), (723, 73.2), (725, 118.2), (727, 147.8), (729, 165.0), (889, 171.0), (891, 157.8), (893, 134.6), (895, 97.8),
				(940, 70.0), (942, 112.8), (944, 140.6), (946, 157.0), (997, 157.1), (999, 146.0), (1001, 125.1), (1003, 93.4), (1077, 60.0), (1079, 95.9),
				(1081, 120.9), (1083, 136.0),
			],
		},
		// 384 texels of a wide cone
		EdgeRow {
			camera: (90.741, 20.0),
			angle: Some(120.0),
			range: 33.7583,
			at: Vec3::new(-17.7778, 6.716, 4.7262),
			near: 0.9452,
			upright: false,
			row: 0.34641,
			width: 0.519_615,
			boards: [[-1.329199, -0.931623], [-0.622403, -0.232318], [0.167904, 0.586108], [0.917157, 1.302356]],
			line: 385,
			levels: &[
				(318, 13.9), (321, 25.1), (324, 35.8), (327, 44.0), (382, 79.5), (385, 72.8), (388, 58.4), (391, 37.8), (483, 43.5), (486, 85.8),
				(489, 116.6), (492, 135.2), (572, 149.2), (575, 136.4), (578, 112.8), (581, 75.5), (677, 23.4), (680, 50.1), (683, 71.1), (686, 83.5),
				(749, 47.2), (752, 39.9), (755, 29.2), (758, 16.6),
			],
		},
		// 384 texels of a narrow one
		EdgeRow {
			camera: (90.741, 20.0),
			angle: Some(30.0),
			range: 59.5605,
			at: Vec3::new(18.963, -8.6914, 19.655),
			near: 3.931,
			upright: true,
			row: 0.05359,
			width: 0.080_385,
			boards: [[-0.201136, -0.148287], [-0.095316, -0.033691], [0.030661, 0.081181], [0.13966, 0.213604]],
			line: 2453,
			levels: &[
				(1031, 27.9), (1034, 24.4), (1037, 16.2), (1109, 38.6), (1112, 83.8), (1115, 114.2), (1163, 154.8), (1166, 135.4), (1169, 94.2), (1217, 60.4),
				(1220, 126.0), (1223, 160.4), (1277, 169.6), (1280, 147.5), (1283, 102.2), (1342, 47.8), (1345, 102.5), (1348, 133.4), (1391, 111.0),
				(1394, 88.6), (1397, 52.4), (1447, 9.0), (1450, 24.5), (1453, 36.0), (1456, 40.5),
			],
		},
	];
	let views = Views::new();
	for EdgeRow { camera: (eye, fov), angle, range, at, near, upright, row, width, boards, line, levels } in rows {
		let mut model = ModelBuilder::new("Recorded");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Z * -0.5), size: Vec3::new(400.0, 240.0, 1.0), color: [204; 3], material: 272, ..Default::default() });
		// from along and across the row to the wall's X and Y
		let turn = |along: f32, across: f32, depth: f32| if upright { Vec3::new(across, along, depth) } else { Vec3::new(along, across, depth) };
		for [from, to] in boards {
			let size = turn((to - from) * near, width * near, 0.01);
			let place = at + turn((from + to) / 2.0 * near, row * near, -near - 0.005);
			model.part(&PartSpec { name: "Board".into(), cframe: Affine3A::from_translation(place), size, color: [0; 3], material: 272, ..Default::default() });
		}
		let holder = model.part(&PartSpec { name: "Holder".into(), cframe: Affine3A::from_translation(at), size: Vec3::splat(0.05), transparency: 1.0, cast_shadow: false, ..Default::default() });
		let mut light = InstanceBuilder::new(if angle.is_some() { "SpotLight" } else { "PointLight" }).with_property("Range", range).with_property("Brightness", 0.7f32).with_property("Shadows", true);
		if let Some(angle) = angle {
			// Enum.NormalId.Front
			light = light.with_property("Angle", angle).with_property("Face", Enum::from_u32(5));
		}
		model.child(holder, light);
		let root = model.dom.root_ref();
		model.child(root, lighting(&[("ClockTime", 0.0f32.into()), ("GlobalShadows", true.into())], vec![]));
		let scene = crate::scene::extract::extract(&model.into_document());
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, eye], target: [0.0; 3], fov };
		let view = ViewRequest { width: VIEW.0, height: VIEW.1, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
		let one = one_at_a_time();
		let pixels = views.draw(&scene, &view);
		drop(one);
		let across = |along: usize| {
			let pixel = |other: usize| if upright { along * VIEW.0 as usize + other } else { other * VIEW.0 as usize + along };
			(line - 3..line + 5).map(|other| pixels[pixel(other)][0]).sum::<f32>() / 8.0
		};
		let off: Vec<f32> = levels.iter().map(|&(along, level)| across(along) - level).collect();
		let mean = off.iter().map(|off| off.abs()).sum::<f32>() / off.len() as f32;
		let most = off.iter().fold(0.0f32, |most, off| most.max(off.abs()));
		// (an edge a tenth of a pixel off is 4 levels off)
		assert!(mean <= 1.5 && most <= 4.0, "{angle:?}, {range}: {mean} of 255 off on average and {most} at most: {off:?}");
	}
}

/// A wall the setting sun shines nearly along (ClockTime 18.2) shows no shadow of its own: the blur of its sun shadow map takes
/// texels past the map's far side, and with those left empty a dark streak of up to 3.5 levels ran down the wall. The scene
/// board's banding/fuzz-03 (our own automation tool, both takes): the wall's level, the mean of its three channels, is the same
/// all along each of three rows of the picture. (The level itself hangs on the sky, which a test has no pictures of.)
#[test]
fn a_wall_along_the_suns_rays_shows_no_streak_as_recorded() {
	let mut model = ModelBuilder::new("Recorded");
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 6.0, -3.0)), size: Vec3::new(80.0, 40.0, 1.0), color: [135, 163, 168], material: 272, ..Default::default() });
	let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(-1.07, 9.13, 5.0)), size: Vec3::splat(0.2), transparency: 1.0, ..Default::default() });
	// Enum.NormalId.Front
	let light = InstanceBuilder::new("SurfaceLight").with_property("Range", 36.8f32).with_property("Brightness", 1.0f32).with_property("Color", Color3::new(0.43, 0.76, 0.94)).with_property("Angle", 45.4f32).with_property("Face", Enum::from_u32(5));
	model.child(holder, light);
	let root = model.dom.root_ref();
	// (what the board sets before every scene, then this one's own two)
	let grey = |share: f32| Variant::from(Color3::new(share, share, share));
	let sunset: [(&str, Variant); 9] = [
		("Ambient", grey(0.25)),
		("OutdoorAmbient", grey(0.5)),
		("Brightness", 2.0f32.into()),
		("GeographicLatitude", 38.0f32.into()),
		("EnvironmentDiffuseScale", 1.0f32.into()),
		("EnvironmentSpecularScale", 1.0f32.into()),
		("GlobalShadows", true.into()),
		("ClockTime", 18.2f32.into()),
		("ExposureCompensation", 0.66f32.into()),
	];
	model.child(root, lighting(&sunset, vec![]));
	let scene = crate::scene::extract::extract(&model.into_document());
	// the board's picture is the middle 640 x 360 of this one, 70 degrees high
	let camera = CameraSpec::LookAt { eye: [0.0, 6.0, 25.0], target: [0.0, 6.0, -3.0], fov: 76.3197 };
	let view = ViewRequest { width: 644, height: 404, camera, quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	for (row, recorded) in [(120, 110.1f32), (150, 109.2), (180, 108.6)] {
		let levels: Vec<f32> = (540..600).map(|column| pixels[(row + 22) * 644 + column + 2].iter().take(3).sum::<f32>() / 3.0).collect();
		let mean = levels.iter().sum::<f32>() / levels.len() as f32;
		assert!((mean - recorded).abs() < 5.0, "row {row}: {mean} of 255, recorded {recorded}");
		assert!(levels.iter().all(|level| (level - mean).abs() < 1.2), "row {row} is not even: {levels:?}");
	}
}

/// The rim of a plate under its own SurfaceLight on top: where a side of the plate covers most of a pixel, its first 0.01 studs
/// are lit as whole as the face is, and the pixel reads the face's own level. The scene board's lights/surface-face-Top
/// (our own automation tool, both takes the same): column and row, 227 to 231 of 255 each, where r-object had left them dark.
#[test]
fn a_surface_light_lights_the_rim_round_its_face_as_recorded() {
	let mut model = ModelBuilder::new("Recorded");
	let plate = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::Y * 3.0), size: Vec3::new(3.0, 0.4, 3.0), color: [163; 3], ..Default::default() });
	// Enum.NormalId.Top
	let light = InstanceBuilder::new("SurfaceLight").with_property("Range", 12.0f32).with_property("Brightness", 3.0f32).with_property("Angle", 90.0f32).with_property("Face", Enum::from_u32(1));
	model.child(plate, light);
	let root = model.dom.root_ref();
	model.child(root, lighting(&[("ClockTime", 0.0f32.into()), ("Brightness", 0.0f32.into())], vec![]));
	let scene = crate::scene::extract::extract(&model.into_document());
	let camera = CameraSpec::LookAt { eye: [7.0, 6.0, 9.0], target: [0.0, 1.0, 0.0], fov: 55.0 };
	let view = ViewRequest { width: 640, height: 360, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	let rim = [(262, 123), (271, 125), (280, 127), (289, 129), (298, 131), (307, 133), (316, 135), (325, 137), (333, 136), (341, 133), (349, 130), (354, 128), (362, 125), (367, 123)];
	let dark: Vec<_> = rim.iter().map(|&(x, y)| (x, y, pixels[y * 640 + x][0])).filter(|&(_, _, red)| (red - 231.0).abs() > 2.0).collect();
	assert!(dark.is_empty(), "not lit as the face is: {dark:?}");
}

/// A plate 0.4 studs thick with a SurfaceLight on the face that looks `ahead` from `at`, `size` studs wide and high, on the plane z = 0.
struct OwnFace {
	at: [f32; 2],
	ahead: [f32; 3],
	size: [f32; 2],
	grey: u8,
	brightness: f32,
	/// The face's middle in Studio at EnvironmentSpecularScale 0 and 1.
	shows: [[f32; 3]; 2],
}

/// Seen 10 degrees from straight ahead but for the second (0), the third (20) and the last (25).
const OWN_FACES: [OwnFace; 7] = [
	OwnFace { at: [-12.5, 0.5], ahead: [0.469419, -0.018777, 0.882776], size: [6.0, 4.0], grey: 180, brightness: 0.5, shows: [[151.0; 3], [99.875; 3]] },
	OwnFace { at: [-2.7, -0.8], ahead: [0.166196, 0.049243, 0.984863], size: [0.3, 0.3], grey: 180, brightness: 0.5, shows: [[171.0; 3], [104.5; 3]] },
	OwnFace { at: [-2.7, 1.8], ahead: [-0.123491, 0.082327, 0.988925], size: [0.3, 0.3], grey: 180, brightness: 0.5, shows: [[141.0; 3], [108.0; 3]] },
	OwnFace { at: [6.0, 0.5], ahead: [-0.18368, -0.015307, 0.982867], size: [3.0, 3.0], grey: 0, brightness: 4.0, shows: [[194.1875; 3]; 2] },
	OwnFace { at: [-13.0, -6.3], ahead: [0.477915, 0.231605, 0.847323], size: [3.0, 3.0], grey: 255, brightness: 0.5, shows: [[193.0; 3], [132.3125; 3]] },
	OwnFace { at: [-6.5, -6.3], ahead: [0.239687, 0.232312, 0.942646], size: [3.0, 3.0], grey: 180, brightness: 2.0, shows: [[234.0; 3], [201.0; 3]] },
	OwnFace { at: [13.0, -6.3], ahead: [-0.26428, 0.128074, 0.955904], size: [3.0, 3.0], grey: 180, brightness: 0.5, shows: [[138.0; 3], [112.0; 3]] },
];

fn own_faces(specular_scale: f32) -> Scene {
	let mut model = ModelBuilder::new("Recorded");
	for &OwnFace { at: [x, y], ahead, size: [width, height], grey, brightness, .. } in &OWN_FACES {
		let ahead = Vec3::from(ahead).normalize();
		let right = ahead.cross(Vec3::Y).normalize();
		// (a part's Front looks along its -Z)
		let axes = glam::Mat3::from_cols(right, right.cross(ahead), -ahead);
		let cframe = Affine3A::from_mat3_translation(axes, Vec3::new(x, y, 0.0) - ahead * 0.2);
		let plate = model.part(&PartSpec { cframe, size: Vec3::new(width, height, 0.4), color: [grey; 3], cast_shadow: false, ..Default::default() });
		// Enum.NormalId.Front
		let light = InstanceBuilder::new("SurfaceLight").with_property("Range", 6.0f32).with_property("Brightness", brightness).with_property("Angle", 60.0f32).with_property("Face", Enum::from_u32(5));
		model.child(plate, light);
	}
	let black = Variant::from(Color3::new(0.0, 0.0, 0.0));
	let night: [(&str, Variant); 6] = [("ClockTime", 0.0f32.into()), ("Brightness", 0.0f32.into()), ("Ambient", black.clone()), ("OutdoorAmbient", black), ("EnvironmentDiffuseScale", 0.0f32.into()), ("EnvironmentSpecularScale", specular_scale.into())];
	let root = model.dom.root_ref();
	model.child(root, lighting(&night, vec![]));
	crate::scene::extract::extract(&model.into_document())
}

/// A SurfaceLight lights its own face from straight behind: with a highlight that the angle of view alone sets, on a black plate as on a
/// white one, and at EnvironmentSpecularScale 1 with a diffuse part that loses that much more to Fresnel the more squarely the face is
/// seen (mesh.wgsl `behind_lobe`). With no highlight there the first would show 131 of 255 at scale 0, the one
/// before the last 224 and the black one 0.
#[test]
fn a_surface_light_shines_on_its_own_face_as_recorded() {
	const EYE: Vec3 = Vec3::new(0.0, 0.0, 16.0);
	static SCALE_0: Recorded = Recorded::new(EYE, Vec3::ZERO, 64.0, || own_faces(0.0));
	static SCALE_1: Recorded = Recorded::new(EYE, Vec3::ZERO, 64.0, || own_faces(1.0));
	for (recorded, scale) in [(&SCALE_0, 0), (&SCALE_1, 1)] {
		let points: Vec<_> = OWN_FACES.iter().map(|face| ([face.at[0], face.at[1], 0.0], face.shows[scale])).collect();
		assert_recorded_at(recorded, &points);
	}
}

/// The shadow edges of a block under a SurfaceLight lie where a map of 384 texels over the light's own cone puts them, seen from
/// the cone's apex behind the face, that place rounded to whole texels, and are as wide as recorded (mod.rs `ShadowLight`). The
/// scene board's pairs/single-light-night-surface (our own automation tool, sim-53d9d2c, both takes the same): column, row and green level of
/// 64 pixels of the floor, evenly among those where a tenth to nine tenths of the light are left.
#[test]
fn a_surface_lights_shadow_edges_lie_on_its_maps_texels_as_recorded() {
	let mut model = ModelBuilder::new("Recorded");
	let turned = Affine3A::from_translation(Vec3::Y * 1.5) * Affine3A::from_rotation_y(20.0f32.to_radians());
	for part in [
		PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::Y * -0.5), size: Vec3::new(256.0, 1.0, 256.0), color: [163; 3], material: 272, ..Default::default() },
		PartSpec { cframe: turned, size: Vec3::splat(3.0), color: [217, 89, 38], material: 272, ..Default::default() },
		PartSpec { cframe: Affine3A::from_translation(Vec3::new(-4.2, 1.5, -1.8)), size: Vec3::splat(3.0), color: [242; 3], material: 272, ..Default::default() },
	] {
		model.part(&part);
	}
	let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(1.8, 6.6, 2.4)), size: Vec3::new(1.8, 0.2, 1.8), transparency: 1.0, ..Default::default() });
	let light = InstanceBuilder::new("SurfaceLight")
		.with_property("Range", 15.0f32)
		.with_property("Brightness", 2.0f32)
		.with_property("Shadows", true)
		.with_property("Angle", 90.0f32)
		// Enum.NormalId.Bottom
		.with_property("Face", Enum::from_u32(4));
	model.child(holder, light);
	let around: [(&str, Variant); 6] = [
		("ClockTime", 0.0f32.into()),
		("Brightness", 0.0f32.into()),
		("Ambient", Color3::new(0.03, 0.03, 0.04).into()),
		("OutdoorAmbient", Color3::new(0.05, 0.05, 0.07).into()),
		("EnvironmentDiffuseScale", 1.0f32.into()),
		("EnvironmentSpecularScale", 1.0f32.into()),
	];
	let root = model.dom.root_ref();
	model.child(root, lighting(&around, vec![]));
	let scene = crate::scene::extract::extract(&model.into_document());
	let camera = CameraSpec::LookAt { eye: [4.8, 3.9, 6.6], target: [-0.9, 1.35, 0.0], fov: 50.0 };
	let view = ViewRequest { width: 640, height: 360, camera, background: Background::Color([0.0; 3]), quality: Some(21), ..Default::default() };
	let views = Views::new();
	let _one = one_at_a_time();
	let pixels = views.draw(&scene, &view);
	let recorded: [(usize, usize, u8); 64] = [
		(255, 209, 67), (250, 213, 47), (444, 215, 46), (444, 217, 58), (443, 219, 41), (444, 221, 90), (233, 224, 55), (230, 226, 48),
		(227, 228, 55), (222, 231, 89), (442, 232, 133), (441, 234, 127), (226, 236, 57), (226, 238, 138), (439, 239, 70), (440, 241, 137),
		(234, 243, 100), (236, 245, 158), (438, 246, 137), (240, 248, 163), (438, 249, 121), (245, 251, 131), (437, 252, 137), (247, 254, 179),
		(435, 255, 64), (253, 257, 168), (437, 258, 166), (257, 260, 184), (268, 260, 30), (269, 261, 31), (273, 262, 27), (276, 263, 28),
		(435, 263, 137), (291, 264, 31), (292, 265, 27), (295, 266, 30), (298, 267, 26), (302, 268, 25), (313, 268, 29), (433, 269, 117),
		(323, 270, 30), (321, 271, 28), (322, 272, 26), (429, 272, 71), (339, 273, 30), (336, 274, 30), (339, 275, 26), (427, 275, 172),
		(350, 276, 29), (350, 277, 27), (422, 277, 169), (359, 278, 31), (361, 279, 29), (364, 280, 29), (417, 280, 68), (375, 281, 32),
		(376, 282, 33), (386, 282, 35), (385, 283, 32), (388, 284, 35), (391, 285, 32), (411, 285, 101), (408, 286, 138), (408, 287, 192),
	];
	let off: Vec<f32> = recorded.iter().map(|&(x, y, green)| pixels[y * 640 + x][1] - f32::from(green)).collect();
	let mean = off.iter().map(|off| off.abs()).sum::<f32>() / off.len() as f32;
	let most = off.iter().fold(0.0f32, |most, off| most.max(off.abs()));
	// (where most is lost the next pixels are 70 to 80 apart: 12 is a sixth of a pixel; the old map, wider and softer, was 11
	// off on average and 53 at most)
	assert!(mean < 2.5 && most < 12.0, "{mean} of 255 off on average and {most} at most: {off:?}");
}

/// A black SmoothPlastic ball in a closed black box, 96 x 48 x 96 studs inside, with no light but what it reflects, 16 times as bright.
/// (The recording has five more balls beside it, of materials with textures, which no reflection shows.)
fn ball_indoors() -> Scene {
	let mut model = ModelBuilder::new("Recorded");
	let walls: [([f32; 3], [f32; 3]); 6] = [
		([112.0, 8.0, 112.0], [0.0, -4.0, 0.0]),
		([112.0, 8.0, 112.0], [0.0, 52.0, 0.0]),
		([8.0, 48.0, 112.0], [-52.0, 24.0, 0.0]),
		([8.0, 48.0, 112.0], [52.0, 24.0, 0.0]),
		([96.0, 48.0, 8.0], [0.0, 24.0, -52.0]),
		([96.0, 48.0, 8.0], [0.0, 24.0, 52.0]),
	];
	for (size, at) in walls {
		model.part(&PartSpec { cframe: Affine3A::from_translation(at.into()), size: size.into(), color: [0; 3], ..Default::default() });
	}
	model.part(&PartSpec { shape: Some(0), cframe: Affine3A::from_translation(Vec3::new(11.5, 29.75, 0.0)), size: Vec3::splat(11.0), color: [0; 3], ..Default::default() });
	let black = || Variant::from(Color3::new(0.0, 0.0, 0.0));
	let properties = [
		("ClockTime", Variant::from(0.0f32)),
		("GeographicLatitude", 0.0f32.into()),
		("Brightness", 0.0f32.into()),
		("Ambient", black()),
		("OutdoorAmbient", black()),
		("EnvironmentDiffuseScale", 0.0f32.into()),
		("EnvironmentSpecularScale", 1.0f32.into()),
		("ExposureCompensation", 4.0f32.into()),
		("GlobalShadows", true.into()),
		("ShadowSoftness", 0.2f32.into()),
	];
	let root = model.dom.root_ref();
	model.child(root, lighting(&properties, vec![]));
	crate::scene::extract::extract(&model.into_document())
}

static BALL_INDOORS: Recorded = Recorded::new(Vec3::new(0.0, 24.0, 44.0), Vec3::new(0.0, 24.0, 0.0), 50.0, ball_indoors);

/// What a closed-off place shows in a black SmoothPlastic ball: a room of its own by the direction mirrored
/// (mesh.wgsl `closed_room`), where one grey drew every point of the ball alike. Points: three rows of three, 0.45 of the
/// radius apart. Recording: 3d-light/lane-indoor-reflection-materials/2026-12-23-121907-cdf2d4 (studio-automation).
#[test]
fn a_smooth_plastic_ball_indoors_mirrors_a_room_as_recorded() {
	assert_recorded_at(
		&BALL_INDOORS,
		&[
			([9.02, 32.22, 4.24], [31.4375, 31.125, 29.1875]),
			([11.5, 32.22, 4.91], [33.6875, 33.1875, 31.0625]),
			([13.98, 32.22, 4.24], [38.9375, 37.375, 33.625]),
			([9.02, 29.75, 4.91], [23.5, 22.5, 20.9375]),
			([11.5, 29.75, 5.5], [28.875, 28.0, 26.0]),
			([13.98, 29.75, 4.91], [22.0, 21.0, 19.0]),
			([9.02, 27.28, 4.24], [13.8125, 12.25, 11.0]),
			([11.5, 27.28, 4.91], [14.875, 14.0, 12.0]),
			([13.98, 27.28, 4.24], [22.5, 21.0625, 19.5]),
		],
	);
}

/// A recorded pole: its place (x, z), its size (x, z), and its shadow's two edges across the shadow, from the pole's middle (studs), at
/// ShadowSoftness 0.
type Pole = ([f32; 2], [f32; 2], [f32; 2]);

/// Eight of a field of poles under the sun alone (ClockTime 16.5), seen straight down from so high that their shadows lie in one of the sun's maps.
struct PoleField {
	map: usize,
	/// The camera's height, the poles', the floor's side and the map's texel (studs)
	height: f32,
	tall: f32,
	floor: f32,
	texel: f32,
	poles: [Pole; 8],
}

/// The fields in the client's second, third and fourth map (studio-automation 3d-light/lane-sun-map-2-hard, -3-hard and -4-hard). Each edge is
/// where the floor half way along the shadow shows half the open floor's level.
const POLE_FIELDS: [PoleField; 3] = [
	PoleField {
		map: 2,
		height: 60.0,
		tall: 5.0,
		floor: 200.0,
		texel: 0.1115,
		poles: [
			([-21.938, -30.42], [0.629, 0.666], [-0.477, 0.415]),
			([-21.671, -6.002], [0.607, 1.376], [-0.772, 0.678]),
			([-21.883, 18.008], [0.587, 1.213], [-0.652, 0.686]),
			([-6.597, -25.56], [0.634, 0.875], [-0.489, 0.514]),
			([-7.034, -1.618], [0.429, 0.586], [-0.356, 0.313]),
			([-7.007, 22.496], [0.639, 0.946], [-0.513, 0.490]),
			([7.765, -25.586], [0.667, 1.122], [-0.657, 0.569]),
			([8.118, -1.41], [0.77, 0.602], [-0.404, 0.371]),
		],
	},
	PoleField {
		map: 3,
		height: 150.0,
		tall: 13.0,
		floor: 420.0,
		texel: 0.2601,
		poles: [
			([-56.417, -93.344], [1.088, 1.166], [-0.798, 0.750]),
			([-56.622, -24.278], [1.744, 1.802], [-1.205, 1.136]),
			([-58.359, 46.392], [1.807, 3.263], [-1.943, 1.698]),
			([-17.135, -75.734], [1.275, 2.072], [-1.298, 1.043]),
			([-19.118, -5.887], [1.097, 3.696], [-1.966, 1.922]),
			([-18.346, 66.163], [0.988, 2.454], [-1.353, 1.261]),
			([20.203, -57.567], [1.301, 3.583], [-2.069, 1.819]),
			([20.629, 14.318], [1.217, 2.44], [-1.455, 1.393]),
		],
	},
	PoleField {
		map: 4,
		height: 330.0,
		tall: 32.5,
		floor: 900.0,
		texel: 0.5573,
		poles: [
			([-140.386, -195.178], [3.718, 8.79], [-5.066, 4.408]),
			([-145.01, -39.313], [4.455, 7.452], [-4.519, 3.813]),
			([-144.706, 117.046], [3.971, 8.163], [-4.686, 4.175]),
			([-43.41, -167.977], [4.591, 9.056], [-4.976, 5.028]),
			([-44.163, -10.389], [5.16, 8.49], [-4.946, 4.500]),
			([-42.26, 142.911], [4.152, 2.423], [-2.083, 1.818]),
			([50.206, -162.745], [4.619, 4.46], [-2.932, 2.613]),
			([49.857, -8.444], [4.603, 3.485], [-2.627, 2.333]),
		],
	},
];

impl PoleField {
	/// The field drawn with a ShadowSoftness: the level across the shadow of a pole, half way along it, so many studs from the pole's middle.
	fn draw(&self, views: &Views, softness: f32) -> impl Fn(&Pole, f32) -> f32 {
		let mut model = ModelBuilder::new("Recorded");
		model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::Y * -0.5), size: Vec3::new(self.floor, 1.0, self.floor), color: [180; 3], material: 272, ..Default::default() });
		for ([x, z], [deep, wide], _) in self.poles {
			model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(x, self.tall / 2.0, z)), size: Vec3::new(deep, self.tall, wide), color: [180; 3], material: 272, ..Default::default() });
		}
		let root = model.dom.root_ref();
		let sun: [(&str, Variant); 5] = [("Brightness", 3.0f32.into()), ("GeographicLatitude", 38.0f32.into()), ("GlobalShadows", true.into()), ("ClockTime", 16.5f32.into()), ("ShadowSoftness", softness.into())];
		model.child(root, lighting(&sun, vec![]));
		let scene = crate::scene::extract::extract(&model.into_document());
		let camera = CameraSpec::LookAt { eye: [0.01, self.height, 0.0], target: [0.0; 3], fov: 50.0 };
		let view = ViewRequest { width: 1440, height: 810, camera, quality: Some(21), ..Default::default() };
		let one = one_at_a_time();
		let pixels = views.draw(&scene, &view);
		drop(one);
		let matrix = view.camera.place(None, view.width, view.height).view_projection(1440.0 / 810.0);
		// where the shadows of a stud's height end in the recordings
		let shadow = Vec2::new(2.2436, -0.6198) * self.tall;
		move |pole, across| {
			let at = Vec2::from(pole.0) + shadow * 0.5 + shadow.perp().normalize() * across;
			let clip = matrix * Vec4::new(at.x, 0.0, at.y, 1.0);
			let (x, y) = ((clip.x / clip.w * 0.5 + 0.5) * 1440.0 - 0.5, (0.5 - clip.y / clip.w * 0.5) * 810.0 - 0.5);
			// (between the four pixels round the point)
			let pixel = |x: f32, y: f32| pixels[y as usize * 1440 + x as usize].iter().take(3).sum::<f32>() / 3.0;
			let row = |y: f32| pixel(x.floor(), y) + (pixel(x.floor() + 1.0, y) - pixel(x.floor(), y)) * x.fract();
			row(y.floor()) + (row(y.floor() + 1.0) - row(y.floor())) * y.fract()
		}
	}
}

/// The poles' shadows end on the texels of the client's second, third and fourth sun shadow map (SUN_SHADOWS): an edge lies
/// within 0.15 of a texel of the recorded one, where maps 1 to 3 % larger put most edges a third of a texel to a whole one off.
#[test]
fn far_shadows_end_on_the_texels_of_the_clients_maps() {
	let views = Views::new();
	let mut off = Vec::new();
	for field in &POLE_FIELDS {
		let level = field.draw(&views, 0.0);
		for pole in &field.poles {
			let step = field.texel / 20.0;
			let half = level(pole, pole.2[1] + 4.0 * field.texel) * 0.5;
			for (edge, way) in [(pole.2[0], -1.0f32), (pole.2[1], 1.0)] {
				// from three texels inside the recorded edge out to three beyond it
				let found = (-60..60).map(|index| edge + way * step * index as f32).find(|&at| level(pole, at) >= half).unwrap_or(f32::NAN);
				off.push((field.map, pole.0, way, (found - edge) / field.texel));
			}
		}
	}
	let worst: Vec<_> = off.iter().filter(|edge| edge.3.is_nan() || edge.3.abs() > 0.15).collect();
	assert!(off.len() == 48 && worst.is_empty(), "edges over 0.15 of a texel off the recorded ones (the map, the pole, which side, texels): {worst:?}; all: {off:.2?}");
}

/// ShadowSoftness widens the edges in the second to fourth map as recorded, the fourth's only past 0.2 (SUN_BLUR_MOST): how many texels lie
/// between 10 and 90 % of the open floor's level, the median of a field's sixteen edges, by ShadowSoftness.
/// (studio-automation 3d-light/lane-sun-map-2-hard, -s005, -soft and -s050, -3-hard, -soft and -s050, -4-hard, -soft, -s030 and -soft1; the fourth
/// map's pictures at 0 and 0.2 are the same to the bit.)
#[test]
fn shadow_softness_widens_each_maps_edges_as_recorded() {
	const WIDTHS: [&[(f32, f32)]; 3] =
		[&[(0.0, 1.375), (0.05, 2.1), (0.2, 3.45), (0.5, 4.975)], &[(0.0, 1.3), (0.2, 2.45), (0.5, 3.45)], &[(0.0, 1.325), (0.2, 1.325), (0.3, 2.15), (1.0, 3.225)]];
	let views = Views::new();
	let mut found = Vec::new();
	for (field, widths) in POLE_FIELDS.iter().zip(WIDTHS) {
		for &(softness, recorded) in widths {
			let level = field.draw(&views, softness);
			let mut texels = Vec::new();
			for pole in &field.poles {
				for (edge, way) in [(pole.2[0], -1.0f32), (pole.2[1], 1.0)] {
					let open = level(pole, edge + way * 6.0 * field.texel);
					let past = |share: f32| (-60..=120).find(|&index| level(pole, edge + way * field.texel / 20.0 * index as f32) >= share * open).map_or(f32::NAN, |index| index as f32 / 20.0);
					texels.push(past(0.9) - past(0.1));
				}
			}
			texels.sort_by(f32::total_cmp);
			found.push((field.map, softness, (texels[7] + texels[8]) * 0.5, recorded));
		}
	}
	assert!(found.iter().all(|&(_, _, ours, recorded)| (ours - recorded).abs() <= 0.15), "edges' widths in texels (the map, ShadowSoftness, ours, the recorded): {found:.2?}");
}

/// The client keeps the sun's moments in 16-bit floats and cuts off what lies past their last bit (shadow_blur.wgsl `stored_moments`), which leaves a
/// fine grain in its shadows' edges, a level or a few from texel to texel. r-object draws that grain where the client does: (x, y, level) are 48 of
/// the 2880 x 1620 pixels of studio-automation 3d-light/lane-sun-map-1-s020, drawn at random from those in these eight poles' shadows that the last bits move
/// by 2 to 9 levels, 40 or brighter and none within half a stud of another. Two thirds come out within 1.5 levels. Without the cut-off half of them are 2.8 off or
/// more. The rest are where one last bit, which the depths' own rounding decides, is worth several levels.
#[test]
fn shadow_edges_have_the_grain_of_the_clients_16_bit_moments() {
	const PIXELS: [(usize, usize, f32); 48] = [
		(1203, 445, 64.0), (1769, 451, 87.0), (1602, 477, 100.0), (1398, 480, 50.0), (1296, 491, 131.0), (1510, 496, 99.0), (1206, 510, 58.0), (1764, 546, 68.0),
		(1625, 564, 74.0), (1309, 565, 119.0), (1388, 585, 56.0), (1464, 590, 68.0), (1556, 613, 47.0), (1233, 614, 54.0), (1766, 630, 106.0), (1400, 654, 68.0),
		(1481, 657, 49.0), (1664, 659, 104.0), (1315, 660, 71.0), (1561, 693, 93.0), (1776, 717, 126.0), (1401, 738, 116.0), (1533, 765, 101.0), (1816, 792, 96.0),
		(1351, 814, 48.0), (1688, 821, 45.0), (1293, 1235, 136.0), (1421, 1264, 131.0), (1611, 1291, 134.0), (1244, 1300, 124.0), (1440, 1350, 80.0), (1604, 1368, 104.0),
		(1173, 1386, 41.0), (1532, 1387, 91.0), (1724, 1387, 88.0), (1261, 1388, 103.0), (1347, 1413, 64.0), (1458, 1427, 64.0), (1605, 1445, 46.0), (1713, 1471, 44.0),
		(1273, 1476, 66.0), (1351, 1490, 103.0), (1168, 1494, 120.0), (1580, 1529, 60.0), (1742, 1534, 41.0), (1491, 1541, 62.0), (1206, 1558, 76.0), (1379, 1588, 99.0),
	];
	let (off, sorted) = eight_poles_levels_off(&PIXELS);
	assert!(sorted[23] <= 1.2 && sorted[31] <= 1.6, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// The client reads the pairs of its sun shadow blur's columns on a grid of places 65/65536 of a row apart, cut off towards the map's top (render::SUN_BLUR_ROWS), so
/// that which 1/256 its filter takes changes from row to row. (x, y, level) are 22 of the 2880 x 1620 pixels of studio-automation 3d-light/lane-sun-map-1-s020, drawn
/// at random from those in the eight poles' shadows that this moves by 2 to 12 levels, 40 or brighter and none within 40 pixels of another. In a calculation of the
/// map with the grid half are within 0.4 levels and all within 1.5; with every pair at its nearest 1/256 three are, and half are 2.7 off or more.
#[test]
fn a_soft_shadow_edge_reads_the_blurs_columns_on_the_clients_grid_of_rows() {
	const PIXELS: [(usize, usize, f32); 22] = [
		(1165, 445, 127.0), (1605, 458, 119.0), (1182, 498, 111.0), (1615, 505, 106.0), (1295, 540, 106.0), (1751, 541, 97.0), (1367, 560, 99.0), (1783, 609, 64.0),
		(1521, 630, 121.0), (1570, 1087, 42.0), (1579, 1282, 127.0), (1435, 1284, 127.0), (1639, 1320, 120.0), (1599, 1321, 119.0), (1247, 1340, 104.0), (1163, 1377, 68.0),
		(1646, 1383, 117.0), (1469, 1423, 96.0), (1480, 1462, 94.0), (1693, 1472, 76.0), (1188, 1484, 73.0), (1195, 1525, 82.0),
	];
	let (off, sorted) = eight_poles_levels_off(&PIXELS);
	assert!(sorted[10] <= 1.0 && sorted[14] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// Where the two triangles of a floor meet, each is lit at the first of a pixel's samples that it covers, not at the pixel's middle (mesh.wgsl
/// `covered_position`), so a shadow's edge has a thin seam there. (x, y, level) are 24 of the 2880 x 1620 pixels of studio-automation
/// 3d-light/lane-sun-map-2-s010 on the floor's diagonal, drawn at random from those that moves by 3 levels and more, 40 or brighter. In a calculation of the
/// map with it half are within 0.4 levels and 23 within 1.5; with both triangles lit at the pixel's middle none are, and half are 3.6 off or more.
#[test]
fn a_shadow_edge_shows_where_the_floors_two_triangles_meet() {
	const POLES: [([f32; 2], [f32; 2]); 18] = [
		([-21.609, -20.669], [0.556, 0.748]), ([-22.029, -17.767], [0.762, 0.716]), ([-22.298, -14.539], [0.352, 0.473]),
		([-21.856, -12.112], [0.725, 1.132]), ([-21.638, -9.074], [0.597, 0.944]), ([-21.671, -6.002], [0.607, 1.376]),
		([-6.593, -4.795], [0.302, 0.471]), ([-7.034, -1.618], [0.429, 0.586]), ([-6.556, 0.694], [0.784, 0.485]),
		([-6.803, 3.504], [0.48, 1.087]), ([-6.874, 7.231], [0.594, 0.89]), ([-7.347, 9.869], [0.421, 1.375]),
		([7.559, 7.747], [0.667, 0.658]), ([8.238, 10.616], [0.391, 0.722]), ([8.256, 13.837], [0.328, 0.696]),
		([7.522, 16.787], [0.409, 1.104]), ([7.849, 20.416], [0.719, 1.246]), ([7.757, 22.927], [0.561, 0.408]),
	];
	const PIXELS: [(usize, usize, f32); 24] = [
		(2035, 214, 51.0), (2031, 218, 123.0), (1904, 345, 45.0), (1865, 384, 49.0), (1795, 454, 66.0), (1770, 479, 56.0), (1596, 653, 70.0), (1584, 665, 55.0),
		(1580, 669, 125.0), (1529, 720, 85.0), (1514, 735, 43.0), (1459, 790, 44.0), (1391, 858, 43.0), (1331, 918, 50.0), (1309, 940, 62.0), (1160, 1089, 128.0),
		(1155, 1094, 44.0), (1138, 1111, 80.0), (1084, 1165, 87.0), (1066, 1183, 50.0), (1026, 1223, 80.0), (999, 1250, 82.0), (911, 1338, 62.0), (867, 1382, 68.0),
	];
	let parts = POLES.map(|([x, z], [deep, wide])| (Vec3::new(x, 2.5, z), Vec3::new(deep, 5.0, wide)));
	let (off, sorted) = levels_off(&parts, 0.1, CameraSpec::LookAt { eye: [0.01, 60.0, 0.0], target: [0.0; 3], fov: 50.0 }, &PIXELS);
	assert!(sorted[11] <= 1.0 && sorted[17] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// [`levels_off`] of the shadows of eight of the poles of studio-automation 3d-light/lane-sun-map-1-s020, seen from above.
fn eight_poles_levels_off(pixels: &[(usize, usize, f32)]) -> (Vec<f32>, Vec<f32>) {
	const POLES: [([f32; 2], [f32; 2]); 8] = [
		([-2.941, 0.397], [0.27, 0.687]),
		([-3.242, -0.755], [0.499, 0.671]),
		([3.505, -0.667], [0.311, 0.468]),
		([3.648, 0.648], [0.45, 0.866]),
		([3.417, -1.746], [0.346, 0.35]),
		([-3.319, 1.926], [0.521, 0.496]),
		([3.445, 2.188], [0.463, 0.608]),
		([-3.279, -2.448], [0.392, 0.316]),
	];
	let parts = POLES.map(|([x, z], [deep, wide])| (Vec3::new(x, 1.125, z), Vec3::new(deep, 2.25, wide)));
	levels_off(&parts, 0.2, CameraSpec::LookAt { eye: [0.01, 14.0, 0.0], target: [0.0; 3], fov: 50.0 }, pixels)
}

/// How many levels each of `pixels` (x, y, the recorded level) is off in a 2880 x 1620 view of `parts` (middle, size) on a grey floor at half past four, and the
/// same without signs, sorted.
fn levels_off(parts: &[(Vec3, Vec3)], softness: f32, camera: CameraSpec, pixels: &[(usize, usize, f32)]) -> (Vec<f32>, Vec<f32>) {
	levels_off_on_a_floor(80.0, parts, softness, camera, pixels)
}

/// [`levels_off`] with a floor `wide` studs wide: its corners' places in the sun's shadow map, rounded, set the depth of all of it to a few 1/65536ths.
fn levels_off_on_a_floor(wide: f32, parts: &[(Vec3, Vec3)], softness: f32, camera: CameraSpec, pixels: &[(usize, usize, f32)]) -> (Vec<f32>, Vec<f32>) {
	let mut model = ModelBuilder::new("Recorded");
	for &(middle, size) in [(Vec3::Y * -0.5, Vec3::new(wide, 1.0, wide))].iter().chain(parts) {
		model.part(&PartSpec { cframe: Affine3A::from_translation(middle), size, color: [180; 3], material: 272, ..Default::default() });
	}
	let root = model.dom.root_ref();
	let sun: [(&str, Variant); 5] = [("Brightness", 3.0f32.into()), ("GeographicLatitude", 38.0f32.into()), ("GlobalShadows", true.into()), ("ClockTime", 16.5f32.into()), ("ShadowSoftness", softness.into())];
	model.child(root, lighting(&sun, vec![]));
	let scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest { width: 2880, height: 1620, camera, quality: Some(21), ..Default::default() };
	let views = Views::new();
	let one = one_at_a_time();
	let picture = views.draw(&scene, &view);
	drop(one);
	let off: Vec<f32> = pixels.iter().map(|&(x, y, level)| picture[y * 2880 + x].iter().take(3).sum::<f32>() / 3.0 - level).collect();
	let mut sorted: Vec<f32> = off.iter().map(|off| off.abs()).collect();
	sorted.sort_by(f32::total_cmp);
	(off, sorted)
}

/// [`levels_off`] of the shadow edges of four thin blocks, seen from `height` studs above the floor.
fn close_up_levels_off(softness: f32, height: f32, fov: f32, pixels: &[(usize, usize, f32)]) -> (Vec<f32>, Vec<f32>) {
	const BLOCKS: [(f32, f32, f32); 4] = [(0.5, 0.35, 0.5), (0.3, 1.0, 0.4), (0.0, 1.62, 0.5), (-0.4, 2.2, 0.35)];
	let parts = BLOCKS.map(|(x, z, side)| (Vec3::new(x, 1.0, z), Vec3::new(side, 2.0, side)));
	levels_off(&parts, softness, CameraSpec::LookAt { eye: [1.46, height, 1.0], target: [1.45, 0.0, 1.0], fov }, pixels)
}

/// The client's sun shadow map keeps its depth in 16 bits (shadow_blur.wgsl `warped_moments`). On a hard edge seen from close above, where one texel of the map is
/// 100 pixels and more, a step of that depth (0.0016 studs) shows as whole levels: (x, y, level) are 48 of the 2880 x 1620 pixels of studio-automation
/// 3d-light/lane-grain-a, drawn at random from those the 16 bits move by 3 to 20 levels, 40 or brighter and none within 60 pixels of another. In a calculation of the
/// map with them half are within 0.4 levels and two thirds within 0.5; with an exact depth half are 5.9 off or more and a third 10. The rest hang on one last bit.
#[test]
fn a_hard_shadow_edge_has_the_steps_of_the_clients_16_bit_depth() {
	const PIXELS: [(usize, usize, f32); 48] = [
		(3, 12, 41.0), (2019, 18, 82.0), (1983, 84, 45.0), (2145, 84, 86.0), (27, 99, 42.0), (2073, 111, 99.0), (2199, 138, 66.0), (39, 180, 49.0),
		(2076, 186, 76.0), (2148, 198, 104.0), (2037, 258, 42.0), (2184, 264, 97.0), (66, 288, 49.0), (2121, 312, 92.0), (2181, 327, 106.0), (2277, 336, 49.0),
		(2055, 342, 42.0), (75, 348, 62.0), (2226, 375, 89.0), (2100, 387, 61.0), (2295, 396, 46.0), (96, 405, 52.0), (2166, 411, 101.0), (2238, 435, 92.0),
		(2319, 456, 52.0), (2118, 468, 57.0), (2202, 486, 106.0), (108, 495, 66.0), (2142, 525, 64.0), (2289, 534, 78.0), (2286, 612, 89.0), (2184, 624, 70.0),
		(2343, 663, 53.0), (2247, 678, 95.0), (2172, 708, 47.0), (2181, 777, 40.0), (2277, 777, 97.0), (2229, 816, 61.0), (2283, 885, 83.0), (2280, 993, 64.0),
		(2343, 1020, 95.0), (2274, 1080, 41.0), (2304, 1155, 49.0), (2358, 1224, 72.0), (2403, 1341, 76.0), (2412, 1461, 57.0), (2406, 1533, 41.0), (2595, 1593, 64.0),
	];
	let (off, sorted) = close_up_levels_off(0.0, 1.2, 50.0, &PIXELS);
	assert!(sorted[23] <= 1.0 && sorted[31] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// The client's card cuts a depth to 20 bits before it takes the nearest of the map's 65,535 steps, so a depth a little past the middle between two still goes down
/// (shadow_blur.wgsl `warped_moments`). (x, y, level) are 30 of the 2880 x 1620 pixels of studio-automation 3d-light/lane-grain-b, a soft edge from close above, drawn
/// at random from those the cut moves by 3 to 20 levels, 40 or brighter and none within 60 pixels of another. In a calculation of the map with it half are within 0.3
/// levels and all within 1.5; with each depth at its nearest step none are, and half are 4.5 off or more.
#[test]
fn a_soft_shadow_edge_has_the_steps_of_a_depth_cut_to_20_bits_first() {
	const PIXELS: [(usize, usize, f32); 30] = [
		(132, 0, 45.0), (9, 12, 72.0), (2727, 21, 48.0), (2877, 27, 91.0), (78, 33, 60.0), (2817, 48, 80.0), (2766, 90, 62.0), (51, 102, 67.0),
		(135, 117, 49.0), (2832, 117, 78.0), (42, 165, 73.0), (2760, 165, 46.0), (102, 174, 59.0), (171, 183, 43.0), (2838, 189, 65.0), (123, 243, 57.0),
		(2802, 246, 50.0), (171, 282, 50.0), (2859, 294, 60.0), (2790, 306, 54.0), (135, 333, 58.0), (222, 357, 42.0), (2877, 366, 58.0), (135, 399, 63.0),
		(2871, 426, 52.0), (204, 432, 51.0), (237, 486, 44.0), (177, 510, 57.0), (255, 564, 42.0), (282, 624, 41.0),
	];
	let (off, sorted) = close_up_levels_off(0.2, 1.2, 50.0, &PIXELS);
	assert!(sorted[14] <= 1.0 && sorted[19] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// What the blur of the sun's shadow map stores is cut to 16-bit floats, and nothing may be added before the cut (shadow_blur.wgsl `cut_moments`) that lifts a number
/// over its next bit. (x, y, level) are 16 of the 2880 x 1620 pixels of studio-automation 3d-light/lane-grain-b that hang on one such number, drawn at
/// random from those it moves by 2.5 levels and more, none within 24 pixels of another. In a calculation of the map 15 are within 1.5 levels; with 1.5e-6 added one is.
/// (Seven of them, the first, fourth, fifth, ninth, eleventh, twelfth and thirteenth, come out 13 to 18 levels brighter where the floor's far corner goes to the next step in the map,
/// `the_floors_far_corner_goes_the_clients_way`.)
#[test]
fn a_blurred_shadow_map_keeps_the_last_bit_the_client_cuts_to() {
	const PIXELS: [(usize, usize, f32); 16] = [
		(2775, 0, 62.0), (2820, 12, 79.0), (2841, 27, 86.0), (2742, 30, 57.0), (2766, 36, 62.0), (2817, 39, 81.0), (2862, 63, 86.0), (2775, 69, 62.0),
		(2730, 90, 61.0), (2835, 117, 73.0), (2772, 123, 51.0), (2751, 138, 44.0), (2802, 147, 58.0), (2862, 177, 78.0), (2865, 225, 74.0), (2844, 285, 60.0),
	];
	let (off, sorted) = close_up_levels_off(0.2, 1.2, 50.0, &PIXELS);
	assert!(sorted[7] <= 1.0 && sorted[11] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// Where one face fills a whole column of the sun's blur, the 32-bit rounding of its sum decides the last bit of the 16-bit number it stores, so the samples are added
/// in the client's order and with its weights (shadow_blur.wgsl `fs_sun_blur`, render::SUN_BLUR_SEVEN). (x, y, level) are pixels of two recordings of 2880 x 1620 that
/// hang on such a bit, drawn at random from those the order and the weights move by 2.5 to 20 levels, 40 or brighter, none within 6 pixels of another: 24 of
/// studio-automation 3d-light/lane-sun-map-1-s005, whose blur takes 3 steps, and 12 of lane-sun-map-2-soft, whose blur takes 7. In a calculation of the map half are within
/// 0.3 and 0.4 levels, and 23 and 10 within 1.5; with the middle added first, the nearest weights and 5e-7 before the cut none are, and half are 3.8 and 5 off or more.
/// (Three more of the second recording lie in the shadow of its pole at (-7.217, 36.985), which hangs on where a card rounds its corner to, not on the blur, and has a test of its own,
/// `a_poles_corner_next_to_a_rounding_boundary_goes_the_clients_way`.)
#[test]
fn the_suns_blur_adds_its_columns_as_the_client_does() {
	const THREE_STEPS: [(usize, usize, f32); 24] = [
		(210, 505, 121.0), (345, 515, 106.0), (1745, 515, 97.0), (215, 525, 117.0), (215, 535, 122.0), (345, 535, 117.0), (1760, 540, 55.0), (1760, 550, 64.0),
		(2830, 600, 119.0), (2825, 610, 98.0), (2835, 615, 122.0), (2830, 635, 92.0), (800, 650, 56.0), (2835, 650, 93.0), (2210, 1315, 82.0), (2205, 1330, 42.0),
		(2215, 1355, 50.0), (2195, 1420, 48.0), (80, 1425, 119.0), (2200, 1445, 52.0), (2195, 1455, 87.0), (2205, 1460, 50.0), (1480, 1485, 73.0), (2270, 1535, 59.0),
	];
	const NEAR_POLES: [([f32; 2], [f32; 2]); 10] = [
		([-3.076, -10.374], [0.368, 0.564]), ([-3.279, -2.448], [0.392, 0.316]), ([-3.197, 6.088], [0.327, 0.684]), ([-3.203, 8.552], [0.353, 0.783]),
		([-2.938, 9.784], [0.394, 0.266]), ([3.461, -5.83], [0.279, 0.29]), ([3.648, 0.648], [0.45, 0.866]), ([3.417, 6.55], [0.238, 0.936]),
		([3.434, 7.589], [0.338, 0.876]), ([3.659, 11.763], [0.249, 0.638]),
	];
	const SEVEN_STEPS: [(usize, usize, f32); 12] = [
		(1954, 202, 44.0), (1316, 204, 136.0), (594, 242, 47.0), (1006, 624, 49.0), (1948, 632, 86.0), (1508, 654, 54.0),
		(2202, 658, 44.0), (1750, 692, 123.0), (946, 1050, 78.0), (950, 1064, 58.0), (956, 1092, 69.0), (540, 1142, 42.0),
	];
	const FAR_POLES: [([f32; 2], [f32; 2]); 13] = [
		([-22.029, -17.767], [0.762, 0.716]), ([-22.115, 3.568], [0.718, 1.382]), ([-22.093, 5.635], [0.683, 1.031]), ([-21.518, 29.935], [0.329, 0.477]),
		([-6.597, -25.56], [0.634, 0.875]), ([-6.676, -16.944], [0.702, 0.864]), ([-6.617, -10.929], [0.322, 1.463]), ([-6.951, -8.253], [0.396, 1.171]),
		([-7.034, -1.618], [0.429, 0.586]), ([-6.789, 13.286], [0.78, 1.004]), ([-7.241, 15.907], [0.434, 1.469]), ([7.522, 16.787], [0.409, 1.104]),
		([7.57, 31.773], [0.546, 0.747]),
	];
	let poles = |poles: &[([f32; 2], [f32; 2])], tall: f32| -> Vec<(Vec3, Vec3)> { poles.iter().map(|&([x, z], [deep, wide])| (Vec3::new(x, tall / 2.0, z), Vec3::new(deep, tall, wide))).collect() };
	let above = |height: f32| CameraSpec::LookAt { eye: [0.01, height, 0.0], target: [0.0; 3], fov: 50.0 };
	let (off, sorted) = levels_off(&poles(&NEAR_POLES, 2.25), 0.05, above(14.0), &THREE_STEPS);
	assert!(sorted[11] <= 1.0 && sorted[17] <= 1.5, "3 steps, levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
	let (off, sorted) = levels_off_on_a_floor(200.0, &poles(&FAR_POLES, 5.0), 0.2, above(60.0), &SEVEN_STEPS);
	assert!(sorted[5] <= 1.0 && sorted[9] <= 1.5, "7 steps, levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// A card rounds the place of a caster's corner in the sun's shadow map to 1/256 of a texel, and which way a corner next to the middle between two such steps goes hangs on
/// where the map lies in the client's texture (render::SUN_DEPTH_PLACE) and on the last bits of its matrix (render::sun_casters). (x, y, level) are pixels in the shadows of
/// three poles, each with a corner next to that middle, drawn at random from those the rule moves by 2.5 to 20 levels, none within 6 pixels of another. In the first map 24 of
/// studio-automation 3d-light/lane-sun-map-1-s005, whose corner is 0.007 of a step past it and goes back to the even one, for the map's column; and 11 of
/// lane-sun-map-1-s020, whose corner is 0.016 past it, counted up the map, and goes back too, for its row. In the second three of lane-sun-map-2-soft, whose corner is 0.04
/// short of it and stays back; with the first map's share of a texel and a map's radius in 32 bits it went on. In r-object's pictures with this rule all are within a level;
/// with the card's rounding in our own wider maps none of the 24 is, and with row 0 none of the 11. (render::internal_tests has more such corners, by their steps.)
#[test]
fn a_poles_corner_next_to_a_rounding_boundary_goes_the_clients_way() {
	const COLUMN: [(usize, usize, f32); 24] = [
		(2154, 1267, 110.0), (2159, 1277, 91.0), (2168, 1291, 55.0), (2153, 1336, 125.0), (2157, 1353, 123.0), (2167, 1360, 105.0), (2176, 1360, 60.0), (2176, 1373, 80.0),
		(2186, 1393, 52.0), (2169, 1398, 121.0), (2189, 1402, 51.0), (2165, 1406, 133.0), (2157, 1407, 138.0), (2175, 1413, 115.0), (2194, 1414, 42.0), (2178, 1420, 112.0),
		(2166, 1421, 134.0), (2197, 1432, 49.0), (2181, 1440, 117.0), (2202, 1443, 44.0), (2192, 1461, 105.0), (2199, 1496, 111.0), (2209, 1530, 108.0), (2210, 1546, 117.0),
	];
	const ROW: [(usize, usize, f32); 11] = [
		(189, 1436, 3.0), (191, 1443, 1.0), (193, 1450, 6.0), (195, 1458, 5.0), (197, 1465, 3.0), (196, 1472, 12.0), (202, 1482, 2.0), (204, 1489, 0.0),
		(227, 1583, 5.0), (232, 1596, 1.0), (236, 1610, 1.0),
	];
	const SECOND_MAP: [(usize, usize, f32); 3] = [(384, 626, 105.0), (386, 634, 93.0), (400, 682, 93.0)];
	let above = |height: f32| CameraSpec::LookAt { eye: [0.01, height, 0.0], target: [0.0; 3], fov: 50.0 };
	let pole = |[x, z]: [f32; 2], [deep, wide]: [f32; 2], tall: f32| [(Vec3::new(x, tall / 2.0, z), Vec3::new(deep, tall, wide))];
	let column = levels_off(&pole([3.461, -5.83], [0.279, 0.29], 2.25), 0.05, above(14.0), &COLUMN);
	let row = levels_off(&pole([3.428, 10.141], [0.44, 1.019], 2.25), 0.2, above(14.0), &ROW);
	let second = levels_off_on_a_floor(200.0, &pole([-7.217, 36.985], [0.65, 0.399], 5.0), 0.2, above(60.0), &SECOND_MAP);
	for (what, (off, sorted)) in [("column", column), ("row", row), ("second map", second)] {
		assert!(sorted[sorted.len() - 1] <= 1.5, "{what}, levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
	}
}

/// The floor's far corner decides how the floor lies in the sun's map: at the next 1/256 of a texel it lies 0.6 of a 16-bit step of its depth higher there and 0.3 in its middle, and single texels change all over it.
/// The corner of this one, 57 studs out, lies 0.02 of a step short of the middle between two; the client's stays back in four close-ups (studio-automation 3d-light/lane-grain-a, -b,
/// -c and -e), which the order of the 32-bit sums and the last bits of the map's size decide (mesh.wgsl `sun_corner`, render::in_draw `sun_caster_side`). (x, y, level) are 16 of the
/// 2880 x 1620 pixels of lane-grain-c, drawn at random from those the corner moves by 2.5 to 20 levels, 40 or brighter and none within 24 pixels of another. In a calculation of the map
/// all are within 0.6 levels; with the corner a step on none is within 3.
#[test]
fn the_floors_far_corner_goes_the_clients_way() {
	const PIXELS: [(usize, usize, f32); 16] = [
		(2011, 52, 95.0), (2108, 53, 92.0), (2007, 93, 80.0), (2057, 96, 111.0), (2090, 106, 100.0), (2071, 137, 112.0), (2096, 149, 103.0), (2027, 158, 82.0),
		(2125, 171, 101.0), (2089, 216, 110.0), (2147, 225, 91.0), (2104, 255, 104.0), (2181, 260, 70.0), (2175, 308, 80.0), (2105, 310, 102.0), (2046, 353, 62.0),
	];
	let (off, sorted) = close_up_levels_off(0.0, 1.6, 40.0, &PIXELS);
	assert!(sorted[sorted.len() - 1] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// The client reads the sun's second shadow map only as far as half the blur's width inside its sphere's rim (render::sun_cascades), 0.39 studs at ShadowSoftness 0.2, and then the third,
/// whose blur is wider. (x, y, level) are pixels of studio-automation 3d-light/lane-sun-map-2-soft in the shadows of four poles that cross that end, none within 6 pixels of another: 14 at
/// random in the last 0.36 studs before the rim, of those that a map read to its rim leaves 5 to 60 levels off, and 6 from 0.42 to 0.5 studs before it, which the second map still has.
/// (A fifth pole stands by: its shadow, wide in the third map, takes 4 levels from the seventh pixel.)
#[test]
fn the_suns_second_map_gives_way_before_its_sphere_ends() {
	const PIXELS: [(usize, usize, f32); 20] = [
		(2543, 820, 109.0), (2535, 835, 20.0), (2545, 843, 84.0), (2476, 1054, 111.0), (2446, 1142, 26.0), (2442, 1157, 89.0), (2306, 1367, 131.0), (2292, 1388, 93.0), (2267, 1401, 122.0), (2282, 1404, 99.0),
		(343, 1151, 125.0), (351, 1158, 115.0), (359, 1166, 44.0), (355, 1174, 114.0), (363, 1174, 20.0), (365, 1196, 93.0), (382, 1215, 68.0), (397, 1232, 119.0), (403, 1252, 104.0), (404, 1263, 97.0),
	];
	const POLES: [([f32; 2], [f32; 2]); 5] =
		[([-6.887, -35.257], [0.451, 0.857]), ([7.968, -34.174], [0.422, 1.375]), ([8.473, -28.186], [0.442, 1.057]), ([7.765, -25.586], [0.667, 1.122]), ([8.314, 38.224], [0.361, 0.54])];
	let poles = POLES.map(|([x, z], [deep, wide])| (Vec3::new(x, 2.5, z), Vec3::new(deep, 5.0, wide)));
	let (off, sorted) = levels_off_on_a_floor(200.0, &poles, 0.2, CameraSpec::LookAt { eye: [0.01, 60.0, 0.0], target: [0.0; 3], fov: 50.0 }, &PIXELS);
	assert!(sorted[sorted.len() - 1] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// Where the blur of the sun's shadow map reaches an odd number of texels along the rows, the outermost weighs a little less than its row of Pascal's triangle
/// says (render::add_outermost). (x, y, level) are 30 of the 2880 x 1620 pixels of studio-automation 3d-light/lane-grain-b, whose blur reaches 5, drawn at random from
/// those that moves by 2.5 to 20 levels, 40 or brighter and none within 40 pixels of another. In a calculation of the map with it half are within 0.4 levels and 28
/// within 1.5; with the row's own weight none are, and half are 3.8 off or more.
#[test]
fn a_soft_shadow_edge_weighs_the_blurs_outermost_texels_as_the_client_does() {
	const PIXELS: [(usize, usize, f32); 30] = [
		(2823, 9, 87.0), (2757, 21, 76.0), (111, 33, 54.0), (132, 69, 50.0), (2796, 69, 81.0), (84, 75, 61.0), (2859, 75, 89.0), (2811, 111, 70.0),
		(165, 150, 45.0), (2862, 165, 80.0), (2787, 171, 70.0), (147, 189, 49.0), (2847, 249, 67.0), (2868, 297, 70.0), (2826, 312, 58.0), (216, 324, 45.0),
		(165, 336, 53.0), (2877, 336, 63.0), (2865, 456, 54.0), (363, 936, 44.0), (312, 972, 60.0), (387, 1221, 56.0), (342, 1251, 70.0), (438, 1251, 46.0),
		(393, 1263, 59.0), (420, 1308, 55.0), (468, 1308, 43.0), (465, 1407, 49.0), (501, 1467, 45.0), (510, 1521, 45.0),
	];
	let (off, sorted) = close_up_levels_off(0.2, 1.2, 50.0, &PIXELS);
	assert!(sorted[14] <= 1.0 && sorted[19] <= 1.5, "levels off the recorded ones, sorted: {sorted:.1?}; by pixel: {off:.1?}");
}

/// The client reads the rows of its sun shadow map on a grid of 15/4096 of a row (shadow.wgsl `sun_row`), a little finer than the 256 steps its filter takes between two
/// rows, so the light goes on to the next step up to a step later than by the filter alone, and that shows as whole levels. (x, y, level) are 24 of the 2880 x 1620 pixels of each of
/// studio-automation 3d-light/lane-grain-c and lane-grain-d, drawn at random from those the grid moves by 3 to 20 levels, 40 or brighter and none within 60 pixels
/// of another. In a calculation of the map with the grid half are within 0.4 levels in both and two thirds within 0.5; without it half are 5.2 and 3.6 off or more.
/// It takes the sun where `Lighting:GetSunDirection()` has it: 0.003 degrees off is most of a step here.
#[test]
fn a_hard_shadow_edge_is_read_on_the_clients_grid_of_rows() {
	const NARROW: [(usize, usize, f32); 24] = [
		(18, 108, 90.0), (2172, 171, 61.0), (2088, 201, 95.0), (2121, 252, 94.0), (6, 261, 125.0), (2019, 318, 42.0), (2193, 357, 63.0), (2061, 375, 46.0),
		(2145, 444, 84.0), (117, 516, 101.0), (2175, 528, 92.0), (2286, 543, 48.0), (2181, 621, 78.0), (2310, 636, 45.0), (2274, 735, 86.0), (2217, 855, 66.0),
		(2370, 903, 49.0), (2301, 942, 99.0), (174, 951, 127.0), (2283, 1020, 77.0), (2376, 1428, 64.0), (2391, 1563, 45.0), (2496, 1566, 91.0), (2556, 1617, 64.0),
	];
	const WIDE: [(usize, usize, f32); 24] = [
		(3, 162, 43.0), (12, 318, 59.0), (66, 474, 50.0), (0, 492, 93.0), (105, 546, 44.0), (63, 612, 75.0), (27, 672, 104.0), (78, 729, 86.0),
		(120, 780, 74.0), (57, 801, 108.0), (84, 861, 101.0), (162, 894, 66.0), (144, 1038, 97.0), (66, 1041, 125.0), (243, 1152, 58.0), (132, 1194, 119.0),
		(222, 1224, 82.0), (189, 1335, 111.0), (297, 1440, 71.0), (165, 1515, 127.0), (225, 1527, 115.0), (288, 1545, 90.0), (366, 1602, 56.0), (135, 1614, 131.0),
	];
	for (height, fov, pixels) in [(1.6, 40.0, &NARROW), (0.8, 70.0, &WIDE)] {
		let (off, sorted) = close_up_levels_off(0.0, height, fov, pixels);
		assert!(sorted[11] <= 1.0 && sorted[15] <= 1.5, "levels off the recorded ones from {height} studs, sorted: {sorted:.1?}; by pixel: {off:.1?}");
	}
}

/// A shadow that falls on a cylinder has the grain of the depths the sun's map keeps on its facets, which hang on the way each is cut into
/// two triangles (geometry::cylinder): 28 pixels of a cylinder close under another, studio-automation board/sim-53d9d2c shadows/fuzz-39, both
/// takes the same: column, row, red. They are all that lie 2 levels and more off there with the facets cut the other way; cut as the Ball's
/// none is more than 1 off. Needs Roblox's default sky from an install.
#[test]
fn a_shadow_on_a_cylinder_has_the_recorded_grain() {
	static CYLINDERS: Shot = Shot::installed_at("board/cylinder-shadow.rbxlx", [6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 60.586_254, (644, 404), 21);
	let recorded: [(usize, usize, u8); 28] = [
		(375, 133, 171), (377, 133, 174), (374, 134, 161), (374, 137, 169), (368, 138, 131), (371, 138, 147), (375, 138, 164), (356, 144, 134),
		(357, 144, 136), (353, 145, 144), (354, 145, 144), (355, 145, 144), (358, 145, 147), (359, 145, 153), (350, 146, 152), (356, 146, 155),
		(357, 146, 161), (350, 147, 163), (354, 147, 164), (356, 147, 173), (350, 148, 169), (353, 148, 175), (358, 148, 157), (347, 149, 174),
		(352, 149, 188), (343, 150, 165), (353, 150, 182), (355, 151, 156),
	];
	CYLINDERS.judged(|picture| each_within_a_level(picture, &recorded));
}

/// `recorded` without its pixels `aside` where the software renderer draws. It reads single pixels of a shadow's grain a step beside where a graphics
/// card reads them: 337 of the 260,176 of `a_wedges_slope_is_cut_as_recorded`'s picture are 2 levels and more apart, and 336 with the wedge's faces cut the
/// other way. A graphics card is held to every pixel.
fn as_a_card_reads_them(recorded: &[(usize, usize, u8)], aside: &[(usize, usize)]) -> Vec<(usize, usize, u8)> {
	let software = crate::render::test_gpu().adapter_info.device_type == wgpu::DeviceType::Cpu;
	assert!(aside.iter().all(|pixel| recorded.iter().any(|&(x, y, _)| (x, y) == *pixel)), "recorded pixels all: {aside:?}");
	recorded.iter().copied().filter(|&(x, y, _)| !software || !aside.contains(&(x, y))).collect()
}

/// Whether the red of each of `recorded` (column, row, red) is at most a level off.
fn each_within_a_level(picture: &Picture, recorded: &[(usize, usize, u8)]) -> Verdict {
	let off: Vec<f32> = recorded.iter().map(|&(x, y, red)| f32::from(picture.at(x, y)[0]) - f32::from(red)).collect();
	let worst = off.iter().fold(0.0f32, |most, off| most.max(off.abs()));
	let misses = if worst < 1.5 { Vec::new() } else { vec![format!("red is {worst} of 255 off at most: {off:?}")] };
	Verdict { worst, misses, of: off.len() }
}

/// A wedge's shadow hangs on the way its back and its slope are cut into two triangles each, as the corners of both are rounded in the sun's
/// map (geometry::wedge). The slope: 46 pixels of the shadow of a long thin wedge, studio-automation board/sim-53d9d2c shapes/wedge-shape-long, all
/// that the slope's cut moves by 4 levels and more and that are the same in both takes: column, row, red. Cut from the top left to the bottom
/// right as a box's faces none is more than 1 off, cut the other way all are 3 to 12 off. Needs Roblox's default sky from an install.
#[test]
fn a_wedges_slope_is_cut_as_recorded() {
	static WEDGE: Shot = Shot::installed_at("board/wedge-slope-shadow.rbxlx", [7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 55.246_198, (644, 404), 21);
	let recorded: [(usize, usize, u8); 46] = [
		(334, 273, 161), (334, 274, 161), (329, 345, 162), (333, 345, 151), (327, 346, 166), (331, 346, 157), (334, 346, 157), (329, 347, 162),
		(330, 347, 164), (331, 347, 157), (332, 347, 154), (335, 347, 154), (331, 348, 162), (333, 349, 157), (328, 353, 164), (329, 353, 161),
		(331, 355, 156), (335, 355, 152), (332, 356, 153), (333, 356, 150), (335, 356, 152), (337, 356, 148), (333, 357, 155), (334, 357, 147),
		(338, 357, 147), (342, 357, 153), (334, 358, 153), (335, 358, 151), (336, 358, 150), (342, 358, 153), (332, 359, 157), (333, 359, 149),
		(334, 359, 147), (338, 359, 146), (339, 359, 152), (340, 359, 150), (341, 359, 154), (343, 359, 152), (338, 360, 153), (340, 360, 155),
		(341, 360, 148), (342, 360, 153), (343, 360, 155), (341, 361, 157), (344, 362, 151), (345, 362, 154),
	];
	// (8 levels off on the software renderer)
	let recorded = as_a_card_reads_them(&recorded, &[(333, 356)]);
	WEDGE.judged(|picture| each_within_a_level(picture, &recorded));
}

/// [`a_wedges_slope_is_cut_as_recorded`] for a wedge's back: 17 pixels beside a wedge between round parts, studio-automation board/sim-53d9d2c
/// shadows/fuzz-27, all that the back's cut moves by 3 levels and more and that are the same in both takes. Cut the other way all are 2 to 10 off.
#[test]
fn a_wedges_back_is_cut_as_recorded() {
	static WEDGE: Shot = Shot::installed_at("board/wedge-back-shadow.rbxlx", [6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 60.586_254, (644, 404), 21);
	let recorded: [(usize, usize, u8); 17] = [
		(260, 198, 143), (261, 200, 140), (259, 203, 196), (260, 203, 189), (263, 204, 154), (262, 205, 193), (261, 206, 200), (263, 206, 191),
		(264, 206, 146), (260, 207, 205), (261, 207, 203), (262, 207, 201), (263, 207, 196), (265, 208, 140), (266, 211, 179), (265, 212, 200),
		(273, 213, 174),
	];
	// (2 and 4 levels off on the software renderer)
	let recorded = as_a_card_reads_them(&recorded, &[(264, 206), (260, 207)]);
	WEDGE.judged(|picture| each_within_a_level(picture, &recorded));
}
