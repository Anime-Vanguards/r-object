// parity-page: measured-rules group="Light on particles, beams and trails"
//! What the sun, the ambient, the sky and lamps give particles, beams and trails of LightInfluence 1, in the open, under a roof and behind
//! a wall, a beam alone and beams moved by a ZOffset, what lamps of Colors out of 0 to 1 give a floor, and what fog leaves of particles and
//! beams with a ZOffset, against an unmodified Studio in Edit mode and a playtest's client, recorded through its documented scripting API and
//! screen captures (studio-public-api soft-lights: shade-sun.luau, shade-out.luau, shade-sky.luau, lone.luau, z-shade.luau, z-lamp.luau,
//! lamp-colors.luau, lamp-edge.luau, z-fog.luau, z-haze.luau, size.luau, grid-lamps.luau and lamp-aside.luau, Studio
//! 0.751.0.7511605, LightingStyle Soft, quality level 21, a 2734 x 1236 view), an Edit take in each of two sessions and a client's in one of
//! them, and against the capture Studio's beams beside a lamp (studio-automation light-particle-field). The levels are means of 4 x 4 pixels. In Studio alone, a trail beside a beam showed the same light along its length, and a Smoke
//! went as dark under a roof as a particle.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ContentId, NumberRange, NumberSequence, NumberSequenceKeypoint, Ref};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::camera::{CameraInstance, FieldOfViewMode, OrthographicMode, ProjectionType};
use crate::scene::environment::{Atmosphere, Sky};
use crate::scene::{Environment, Scene};

const SIZE: (u32, u32) = (2734, 1236);

struct Stage {
	studio: Studio,
	white: ContentId,
	model: ModelBuilder,
	/// The Size of each emitter's one particle, in the order they were placed
	sizes: Vec<f32>,
	/// The Brightness of particles and beams that glow, where the world lights the others
	glow: Option<f32>,
	/// The colour behind it all
	behind: [f32; 3],
}

impl Stage {
	fn new(name: &str) -> Self {
		let studio = Studio::without_an_install(name);
		let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
		Self { studio, white, model: ModelBuilder::new("Docs"), sizes: Vec::new(), glow: None, behind: [0.0; 3] }
	}

	fn block(&mut self, size: [f32; 3], at: [f32; 3], color: [u8; 3]) {
		self.model.part(&PartSpec { size: size.into(), cframe: Affine3A::from_translation(at.into()), color, ..Default::default() });
	}

	fn holder(&mut self, at: Vec3) -> Ref {
		self.model.part(&PartSpec { size: Vec3::splat(0.05), cframe: Affine3A::from_translation(at), transparency: 1.0, cast_shadow: false, ..Default::default() })
	}

	/// A white particle emitter or beam that the world lights, or that glows.
	fn effect(&self, class: &str) -> InstanceBuilder {
		let (influence, brightness) = self.glow.map_or((1.0f32, 1.0f32), |brightness| (0.0, brightness));
		InstanceBuilder::new(class).with_property("LightInfluence", influence).with_property("Brightness", brightness).with_property("Texture", self.white.clone())
	}

	/// One still white particle `across` studs wide.
	fn card(&mut self, at: Vec3, across: f32, offset: f32) -> Ref {
		self.sizes.push(across / 2.0);
		let holder = self.holder(at);
		self.model.child(holder, self.effect("ParticleEmitter").with_property("ZOffset", offset))
	}

	/// A white beam along X, as far to either side of `at` as `half`, drawn `offset` studs nearer.
	fn ribbon(&mut self, at: Vec3, half: f32, width: f32, offset: f32) {
		let holder = self.holder(at);
		let ends = [-half, half].map(|x| self.model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * x)))));
		let opaque = NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, 0.0, 0.0), NumberSequenceKeypoint::new(1.0, 0.0, 0.0)] };
		let beam = self.effect("Beam").with_property("Transparency", opaque);
		let beam = self.model.child(holder, beam.with_property("Width0", width).with_property("Width1", width).with_property("FaceCamera", true).with_property("ZOffset", offset));
		self.model.set(beam, "Attachment0", ends[0]);
		self.model.set(beam, "Attachment1", ends[1]);
	}

	fn lamp(&mut self, at: Vec3, range: f32, brightness: f32, color: Color3) {
		let holder = self.holder(at);
		self.model.child(holder, InstanceBuilder::new("PointLight").with_property("Range", range).with_property("Brightness", brightness).with_property("Color", color).with_property("Shadows", false));
	}

	/// A grey floor under a dim lamp of `color`.
	fn lit_floor(&mut self, at: Vec3, color: Color3) {
		self.block([30.0, 1.0, 30.0], [at.x, -0.5, at.z], [163, 162, 165]);
		self.lamp(at + Vec3::Y * 3.0, 10.0, 0.3, color);
	}

	/// The scene under `light`, each emitter's one particle out.
	fn scene(self, light: impl FnOnce(&mut Environment)) -> (Studio, Scene) {
		let mut scene = lit(self.model, |environment| {
			(environment.lighting_style, environment.prioritize_lighting_quality, environment.global_shadows) = (1, true, true);
			light(environment);
		});
		assert_eq!(scene.particles.len(), self.sizes.len());
		for (emitter, &size) in scene.particles.iter_mut().zip(&self.sizes) {
			(emitter.bursts, emitter.rate, emitter.speed, emitter.size_keys) = (vec![(0.5, 1)], 0.0, (0.0, 0.0), vec![(0.0, size, 0.0), (1.0, size, 0.0)]);
		}
		(self.studio, scene)
	}

	/// Compares the picture `eye` has of the scene with the recorded levels at their pixels, each channel within `off`.
	fn shows(self, light: impl FnOnce(&mut Environment), (eye, target, fov): ([f32; 3], [f32; 3], f32), off: f32, recorded: &[(&str, [usize; 2], [f32; 3])]) {
		let background = Background::Color(self.behind);
		let (studio, scene) = self.scene(light);
		let request = ViewRequest { width: SIZE.0, height: SIZE.1, camera: CameraSpec::LookAt { eye, target, fov }, background, bloom: false, ..Default::default() };
		let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let mean = |[x, y]: [usize; 2], channel: usize| (0..16).map(|index| images[0].rgba[((y - 2 + index / 4) * SIZE.0 as usize + x - 2 + index % 4) * 4 + channel] as f32).sum::<f32>() / 16.0;
		let wrong: Vec<String> = recorded
			.iter()
			.map(|&(name, at, studio)| (name, at, studio, [0, 1, 2].map(|channel| mean(at, channel))))
			.filter(|(_, _, studio, shown)| (0..3).any(|channel| (studio[channel] - shown[channel]).abs() > off))
			.map(|(name, at, studio, shown)| format!("{name} at {at:?}: {shown:?}, Studio {studio:?}"))
			.collect();
		assert!(wrong.is_empty(), "{}", wrong.join("\n"));
	}
}

/// A roof and an upright wall over a floor, two rows of cards and two ribbons from the open through both of their shadows.
fn shade(name: &str) -> Stage {
	let mut stage = Stage::new(name);
	stage.block([120.0, 1.0, 60.0], [0.0, -0.5, 0.0], [90; 3]);
	stage.block([32.0, 1.0, 40.0], [-30.0, 20.0, 0.0], [90; 3]);
	stage.block([2.0, 24.0, 40.0], [14.0, 12.0, 0.0], [90; 3]);
	for index in 0..20 {
		let x = -52.0 + index as f32 * 5.5;
		stage.card(Vec3::new(x, 4.0, 14.0), 4.0, 0.0);
		stage.card(Vec3::new(x, 12.0, 0.0), 4.0, 0.0);
	}
	stage.ribbon(Vec3::new(0.0, 8.0, 2.0), 56.0, 2.0, 0.0);
	stage.ribbon(Vec3::new(0.0, 2.0, 18.0), 56.0, 2.0, 0.0);
	stage
}

const SHADE_VIEW: ([f32; 3], [f32; 3], f32) = ([0.0, 14.0, 110.0], [0.0, 10.0, 0.0], 40.0);

/// The sun alone reaches a beam through its shadow maps, sharp where the beam is, and a particle through the light grid, softly and
/// read 6 studs towards the camera (shade-sun). Without shade every one of them reads 167. Two cards past the edge of the roof's shade are
/// from studio-automation shade-scene, the same scene, three takes alike: the last that shows a step of light, read 8 pixels under its middle,
/// and the next, which shows none. In that card's middle Studio shows 13.1 and those takes 14.75, as one texel of the four round it is dark
/// already; here it isn't yet (19): the light there is a tenth of a step too strong.
#[test]
fn the_suns_shade_falls_on_beams_and_particles() {
	let sun = |environment: &mut Environment| (environment.clock_time, environment.geographic_latitude, environment.brightness, environment.shadow_softness) = (14.5, 0.0, 0.8, 0.2);
	let recorded = [
		("card in the open", [450, 733], 165.875),
		("card at the roof's shade", [741, 733], 90.0),
		("card in the roof's shade", [1032, 733], 36.0),
		("card past the roof's shade", [1323, 733], 110.0),
		("card behind the wall", [1808, 733], 91.9375),
		("card further behind the wall", [2099, 733], 157.0),
		("upper card in the open", [564, 587], 163.9375),
		("upper card at the roof's shade", [734, 587], 66.0),
		("upper card in the roof's shade", [904, 595], 20.0),
		("upper card further in the roof's shade", [989, 587], 0.0),
		("upper card past the roof's shade", [1328, 587], 135.4375),
		("upper card behind the wall", [1753, 587], 116.0),
		("ribbon in the open", [708, 651], 167.0),
		("ribbon just in the roof's shade", [802, 651], 0.0),
		("ribbon in the roof's shade", [1084, 651], 0.0),
		("ribbon past the roof's shade", [1367, 651], 167.0),
		("ribbon behind the wall", [1681, 651], 0.0),
		("lower ribbon in the open", [742, 777], 166.0),
		("lower ribbon in the roof's shade", [999, 777], 0.0),
	];
	shade("effect-light-sun").shows(sun, SHADE_VIEW, 3.0, &recorded.map(|(name, at, level)| (name, at, [level; 3])));
}

/// A roof 150 studs up shades half a beam 100 studs from the camera, in a part of the view no other thing stands in: the beam alone has the sun's shadow maps drawn there (lone).
#[test]
fn the_suns_shade_falls_on_a_beam_alone() {
	let mut stage = Stage::new("effect-light-lone");
	// along the sun's direction at noon on the equator, (0, 0.91706, -0.39875)
	stage.block([60.0, 1.0, 60.0], [-30.0, 150.0, -150.0 * 0.39875 / 0.91706], [255; 3]);
	stage.ribbon(Vec3::ZERO, 14.0, 2.0, 0.0);
	stage.shows(NOON, ([0.0, 0.0, 100.0], [0.0; 3], 16.0), 3.0, &[("in the shade", [815, 618], [0.0; 3]), ("just in the shade", [1340, 618], [0.0; 3]), ("just out of it", [1410, 618], [166.0; 3]), ("out of it", [1919, 618], [166.0; 3])]);
}

const NOON: fn(&mut Environment) = |environment| (environment.clock_time, environment.geographic_latitude, environment.brightness, environment.shadow_softness) = (12.0, 0.0, 0.8, 0.2);

/// A beam takes the sun's shade where it stands, not where its ZOffset draws it: in a roof's shade at every ZOffset, where one moved as far
/// in the world leaves the shade (z-shade).
#[test]
fn a_beam_stands_in_the_shade_whatever_its_z_offset() {
	let mut stage = Stage::new("effect-light-z-shade");
	stage.block([200.0, 1.0, 60.0], [0.0, 24.0, -30.0], [255; 3]);
	for (index, offset) in [-8.0, -4.0, 0.0, 4.0, 8.0, 12.0, 16.0].into_iter().enumerate() {
		let x = index as f32 * 10.0 - 30.0;
		stage.ribbon(Vec3::new(x, 8.0, -2.0), 3.0, 3.0, offset);
		stage.ribbon(Vec3::new(x, 2.0, -2.0 + offset), 3.0, 3.0, 0.0);
	}
	let recorded = [
		("ZOffset -8", [623, 370], 0.0),
		("ZOffset 0", [1098, 349], 0.0),
		("ZOffset 8", [1662, 323], 0.0),
		("ZOffset 12", [1987, 308], 0.0),
		("ZOffset 16", [2345, 292], 0.0),
		("moved 8", [1662, 500], 0.0),
		("moved 12", [1987, 469], 166.0),
		("moved 16", [2345, 488], 166.0),
	];
	stage.shows(NOON, ([0.0, -2.0, 90.0], [0.0, -2.0, 0.0], 28.0), 3.0, &recorded.map(|(name, at, level)| (name, at, [level; 3])));
}

/// And a lamp's light: beams beside a lamp look alike at every ZOffset, one moved as far in the world is darker (z-lamp).
#[test]
fn a_beam_takes_a_lamps_light_where_it_stands() {
	let mut stage = Stage::new("effect-light-z-lamp");
	for (index, offset) in [0.0, 3.0, 6.0, 9.0, -6.0].into_iter().enumerate() {
		let x = index as f32 * 36.0 - 72.0;
		stage.ribbon(Vec3::new(x, 34.0, 0.0), 4.0, 4.0, offset);
		stage.ribbon(Vec3::new(x, 0.0, offset), 4.0, 4.0, 0.0);
		for y in [34.0, 0.0] {
			stage.lamp(Vec3::new(x - 2.0, y, 1.0), 12.0, 1.5, Color3::new(1.0, 160.0 / 255.0, 90.0 / 255.0));
		}
	}
	stage.shows(
		|_| {},
		([0.0, 0.0, 200.0], [0.0; 3], 30.0),
		5.0,
		&[
			("ZOffset 0", [571, 226], [231.25, 179.8125, 93.8125]),
			("ZOffset 9", [1838, 207], [231.375, 180.125, 94.0]),
			("ZOffset -6", [2207, 237], [231.5, 180.0, 93.875]),
			("moved 9", [1838, 618], [196.25, 129.25, 57.75]),
			("moved -6", [2207, 618], [204.75, 138.75, 59.25]),
		],
	);
}

/// Fog takes a beam where it stands, whatever its ZOffset, and a particle at the depth its ZOffset gives it, as much as one moved there
/// in the world, the camera 90 studs off: a black fog from 20 to 160 studs (z-fog) and an Atmosphere of Density 0.6 under a black sky (z-haze).
#[test]
fn fog_takes_a_beam_where_it_stands_and_a_particle_where_its_z_offset_puts_it() {
	let stage = |name| {
		let mut stage = Stage::new(name);
		// Brightness 0.4 of the recording's Color 200
		stage.glow = Some(0.4 * (200.0f32 / 255.0).powi(2));
		for (index, offset) in [-40.0, -20.0, 0.0, 20.0, 40.0].into_iter().enumerate() {
			let x = index as f32 * 9.0 - 18.0;
			stage.ribbon(Vec3::new(x, 8.0, 0.0), 3.0, 3.0, offset);
			stage.ribbon(Vec3::new(x, 2.0, offset), 3.0, 3.0, 0.0);
			stage.card(Vec3::new(x, -4.0, 0.0), 3.0, offset);
			stage.card(Vec3::new(x, -8.0, offset), 3.0, 0.0);
		}
		stage
	};
	let view = ([0.0, 0.0, 90.0], [0.0; 3], 32.0);
	let recorded = [
		("beam of ZOffset -40", [1069, 485], 30.0, 18.0),
		("beam of ZOffset -20", [1191, 461], 32.0, 19.0),
		("beam", [1367, 426], 32.0, 19.0),
		("beam of ZOffset 20", [1644, 372], 32.0, 19.0),
		("beam of ZOffset 40", [2143, 273], 30.0, 18.0),
		("beam moved -40", [1069, 585], 5.0, 7.0),
		("beam moved 20", [1644, 556], 54.0, 31.0),
		("beam moved 40", [2143, 532], 78.0, 45.0),
		("particle of ZOffset -40", [936, 714], 5.0, 7.0),
		("particle of ZOffset -20", [1151, 714], 15.0, 12.0),
		("particle", [1367, 714], 32.0, 19.0),
		("particle of ZOffset 20", [1583, 714], 54.0, 30.0),
		("particle of ZOffset 40", [1798, 714], 78.0, 45.0),
		("particle moved 40", [2143, 963], 78.0, 45.0),
	];
	let fog = |environment: &mut Environment| (environment.fog_color, environment.fog_start, environment.fog_end) = (Vec3::ZERO, 20.0, 160.0);
	stage("effect-light-z-fog").shows(fog, view, 3.0, &recorded.map(|(name, at, level, _)| (name, at, [level; 3])));
	let stage = stage("effect-light-z-haze");
	let black = stage.studio.flat("black", [0, 0, 0, 255]);
	let haze = |environment: &mut Environment| {
		environment.sky = Some(Sky { skybox: std::array::from_fn(|_| black.as_str().to_owned()), celestial_bodies_shown: false, star_count: 0, ..Sky::default() });
		environment.atmosphere = Some(Atmosphere { density: 0.6, offset: 0.0, color: Vec3::ZERO, decay: Vec3::ZERO, glare: 0.0, haze: 0.0 });
	};
	stage.shows(haze, view, 3.0, &recorded.map(|(name, at, _, level)| (name, at, [level; 3])));
}

/// A ZOffset of infinity, or one no number holds the square of, leaves nothing of a particle or a beam in fog, before a camera without a far plane too,
/// which nothing clips it by, and one along the world's axes, whose zeros times infinity are no number.
#[test]
fn fog_leaves_nothing_of_a_particle_an_endless_z_offset_away() {
	let shown = |offsets: &[f32], place: fn(&mut Stage, f32)| {
		let mut stage = Stage::new("effect-light-z-endless");
		stage.glow = Some(1.0);
		stage.block([40.0, 1.0, 40.0], [0.0, -8.0, 0.0], [90; 3]);
		for &offset in offsets {
			place(&mut stage, offset);
		}
		let (studio, scene) = stage.scene(|environment| (environment.fog_color, environment.fog_start, environment.fog_end) = (Vec3::ZERO, 20.0, 160.0));
		let camera = CameraSpec::Orbit { yaw: 0.0, pitch: 0.0, distance: Some(60.0), padding: 0.1, target: Some([0.0; 3]), fov: 40.0 };
		let request = ViewRequest { width: 320, height: 240, camera, background: Background::Color([0.4; 3]), bloom: false, ..Default::default() };
		studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.remove(0).rgba
	};
	let card = |stage: &mut Stage, offset: f32| {
		stage.card(Vec3::ZERO, 12.0, offset);
	};
	let ribbon = |stage: &mut Stage, offset: f32| stage.ribbon(Vec3::ZERO, 6.0, 12.0, offset);
	let bare = shown(&[], card);
	assert!(shown(&[0.0], card) != bare, "a particle where it stands shows");
	for offset in [f32::NEG_INFINITY, f32::MIN, f32::INFINITY, f32::NAN] {
		assert!(shown(&[offset], card) == bare, "a particle's ZOffset {offset}");
	}
	// (a beam's that is no number counts as none: `scene::beams`)
	let stands = shown(&[0.0], ribbon);
	assert!(stands != bare && shown(&[f32::NAN], ribbon) == stands, "a beam where it stands shows");
	for offset in [f32::NEG_INFINITY, f32::MIN, f32::INFINITY] {
		assert!(shown(&[offset], ribbon) == bare, "a beam's ZOffset {offset}");
	}
}

/// OutdoorAmbient gives way to Ambient under a roof, by the light grid where a beam is and 6 studs towards the camera from a particle
/// (shade-out: OutdoorAmbient 200, Ambient (80, 40, 0)).
#[test]
fn outdoor_ambient_gives_way_under_a_roof_on_beams_and_particles() {
	let ambient = |environment: &mut Environment| (environment.outdoor_ambient, environment.ambient) = (Vec3::splat(200.0 / 255.0), Vec3::new(80.0, 40.0, 0.0) / 255.0);
	shade("effect-light-ambient").shows(
		ambient,
		SHADE_VIEW,
		3.0,
		&[
			("card before the roof", [1032, 733], [194.0; 3]),
			("card in the open", [564, 587], [194.0; 3]),
			("card at the roof's edge", [734, 587], [134.75, 119.75, 114.0]),
			("card under the roof", [819, 587], [79.0, 37.0, 20.0]),
			("card under the roof's other side", [989, 587], [107.5625, 81.5625, 73.5]),
			("ribbon in the open", [582, 651], [195.0; 3]),
			("ribbon at the roof's edge", [708, 651], [177.5, 174.25, 173.25]),
			("ribbon under the roof", [802, 651], [121.9375, 101.3125, 93.5]),
			("ribbon under the roof's middle", [896, 651], [78.3125, 37.3125, 20.375]),
			("ribbon under the roof's other side", [990, 651], [122.4375, 102.125, 94.25]),
			("ribbon past the roof", [1210, 651], [195.0; 3]),
			("ribbon before the roof", [999, 777], [193.0, 192.0, 192.0]),
		],
	);
}

/// The sky's light gives way under a roof to the mean of the greys a closed grid leaves surfaces by the way they face: read where the
/// ribbon is darkest (shade-sky: EnvironmentDiffuseScale 1, nothing else lit), the sky of a run without an install being up to 6 off
/// Studio's in the open. The one grey of a joint leaves it up to 7 brighter.
#[test]
fn the_skys_light_gives_way_to_a_grey_under_a_roof_on_a_beam() {
	shade("effect-light-sky").shows(|environment| environment.environment_diffuse_scale = 1.0, SHADE_VIEW, 2.0, &[("ribbon under the roof's middle", [896, 651], [38.8125, 44.625, 49.4375])]);
}

/// A lamp's voxels take each channel of its Color no higher than 1, and one from 2^23 on as 0 (`render::voxel_channel`), on a
/// surface under LightingStyle Soft (lamp-colors: PointLights of Range 10, Brightness 0.3 over grey floors).
#[test]
fn a_lamps_voxels_take_no_colour_past_one() {
	let mut stage = Stage::new("effect-light-colors");
	let colors = [[1.0, 0.5, 0.0], [3.0, 0.5, 0.0], [100.0, 0.5, 0.0], [1e10, 0.5, 0.0], [1e25, 0.5, 0.0], [f32::INFINITY, 0.5, 0.0], [0.5; 3], [-1.0, 0.5, 0.5], [-1e25, 0.5, 0.5], [f32::NAN, 0.5, 0.5], [1.0; 3], [2.0; 3]];
	for (index, [r, g, b]) in colors.into_iter().enumerate() {
		let at = Vec3::new((index % 6) as f32 * 34.0 - 85.0, 0.0, (index / 6) as f32 * 34.0 - 17.0);
		stage.lit_floor(at, Color3::new(r, g, b));
	}
	stage.shows(|_| {}, ([0.0, 130.0, 0.1], [0.0; 3], 38.0), 3.0, &LAMP_COLORS);
}

/// The last red that lights is the last below 2^23 (lamp-edge, where 8,000,000 and 8,388,607.5 light too, 8,388,609 and 8,400,000 don't).
#[test]
fn a_lamps_voxels_take_nothing_of_a_colour_from_2_to_the_23_on() {
	let mut stage = Stage::new("effect-light-edge");
	stage.lit_floor(Vec3::new(17.0, 0.0, -17.0), Color3::new(8_388_607.0, 0.5, 0.0));
	stage.lit_floor(Vec3::new(-51.0, 0.0, 17.0), Color3::new(8_388_608.0, 0.5, 0.0));
	stage.shows(|_| {}, ([0.0, 130.0, 0.1], [0.0; 3], 38.0), 3.0, &[("8,388,607", [1602, 383], [66.0, 21.0, 1.0]), ("8,388,608", [663, 853], [1.0, 21.0, 1.0])]);
}

const LAMP_COLORS: [(&str, [usize; 2], [f32; 3]); 12] = [
	("(1, 0.5, 0)", [194, 383], [66.0, 21.0, 1.0]),
	("(3, 0.5, 0)", [663, 383], [66.0, 21.0, 1.0]),
	("(100, 0.5, 0)", [1132, 383], [66.0, 21.0, 1.0]),
	("(1e10, 0.5, 0)", [1602, 383], [1.0, 21.0, 1.0]),
	("(1e25, 0.5, 0)", [2071, 383], [1.0, 21.0, 1.0]),
	("(inf, 0.5, 0)", [2540, 383], [1.0, 21.0, 1.0]),
	("(0.5, 0.5, 0.5)", [193, 853], [21.0, 21.0, 21.3125]),
	("(-1, 0.5, 0.5)", [663, 853], [1.0, 21.0, 21.4375]),
	("(-1e25, 0.5, 0.5)", [1132, 853], [1.0, 21.0, 21.375]),
	("(nan, 0.5, 0.5)", [1602, 853], [1.0, 21.0, 21.375]),
	("(1, 1, 1)", [2071, 853], [66.0, 65.5, 67.375]),
	("(2, 2, 2)", [2541, 853], [66.0, 65.3125, 67.3125]),
];

/// A beam takes as much of a lamp's light as of any other, 0.98 of what a white part takes (common.wgsl `EVEN_LIT_SCALE`): two white beams level with a
/// lamp of Range 16 and 2 studs over it show these levels at -2 EV, each the same on every pixel round it (studio-automation light-particle-field,
/// beams-front). With 0.966 of it each was a level or more darker.
#[test]
fn a_beam_takes_as_much_of_a_lamps_light_as_of_any_other() {
	let mut stage = Stage::new("effect-light-lamp-share");
	for y in [2.0, 4.0] {
		stage.ribbon(Vec3::new(7.0, y, 2.0), 17.0, 0.5, 0.0);
	}
	stage.lamp(Vec3::splat(2.0), 16.0, 2.0, Color3::new(1.0, 1.0, 1.0));
	let recorded = [
		("over the lamp", [1452, 618], 182.0),
		("5 studs beside it", [1664, 618], 179.0),
		("8 studs beside it", [1791, 618], 171.0),
		("8 studs to its other side", [1113, 618], 171.0),
		("level with it, 11 studs beside", [1919, 703], 149.0),
	];
	let dark = |environment: &mut Environment| (environment.lighting_style, environment.global_shadows, environment.exposure_compensation) = (0, false, -2.0);
	stage.shows(dark, ([4.0, 4.0, -38.0], [4.0, 4.0, 2.0], 40.0), 0.5, &recorded.map(|(name, at, level)| (name, at, [level; 3])));
}

/// A particle draws with a picture of 8 x 8 texels of the light on it, its outermost texels' middles at its edges (particle.wgsl `carried_light`), so
/// it takes a lamp's light a little nearer its centre than it draws: cards 10 and 18 studs wide 120 studs off, a lamp 8 studs to the side or above
/// and 6 before each (size). Read where they draw, the 18-stud card's far side was 41 darker.
#[test]
fn a_large_particle_reads_a_lamps_light_nearer_its_centre() {
	let mut stage = Stage::new("effect-light-size");
	let color = Color3::new(1.0, 160.0 / 255.0, 90.0 / 255.0);
	for (x, across, lamp) in [(-55.5, 10.0, Vec3::new(8.0, 0.0, 6.0)), (-18.5, 18.0, Vec3::new(8.0, 0.0, 6.0)), (55.5, 10.0, Vec3::new(0.0, 8.0, 6.0))] {
		let at = Vec3::new(x, 0.0, 0.0);
		stage.card(at, across, 0.0);
		stage.lamp(at + lamp, 12.0, 2.0, color);
	}
	stage.shows(
		|_| {},
		([0.0, 18.0, 120.0], [0.0, 18.0, 0.0], 42.0),
		6.0,
		&[
			("small card's far side", [566, 859], [217.0, 156.0, 73.25]),
			("small card's near side", [679, 859], [244.0, 209.0, 127.0]),
			("large card's far side", [1017, 859], [138.25, 76.0, 29.5]),
			("large card's middle", [1119, 859], [233.25, 182.75, 90.25]),
			("large card's near side", [1220, 859], [245.0, 210.25, 127.0]),
			("large card's foot", [1119, 961], [218.75, 156.4375, 73.4375]),
			("small card's foot under a lamp", [2112, 916], [191.5, 123.1875, 52.625]),
			("small card's top under a lamp", [2112, 803], [240.0625, 199.125, 109.125]),
		],
	);
}

/// A card 60 studs wide beside five small lamps shows the texels: straight steps from one to the next, 8.6 studs apart, that turn with its
/// Rotation (grid-lamps: the first card, and the second of Rotation 30).
#[test]
fn a_large_particle_shows_the_eight_by_eight_texels_of_its_light() {
	let mut stage = Stage::new("effect-light-grid");
	let colors = [[90, 160, 255], [160, 255, 90], [255, 160, 90]].map(|[r, g, b]| Color3::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0));
	for (x, turn) in [(-90.0, 0.0), (0.0, 30.0)] {
		let at = Vec3::new(x, 36.0, 0.0);
		let card = stage.card(at, 60.0, 0.0);
		stage.model.set(card, "Rotation", NumberRange::new(turn, turn));
		for (index, offset) in [[14.0, 12.0, 6.0], [-9.0, 15.0, 5.0], [-16.0, -8.0, 7.0], [4.0, -17.0, 6.0], [1.0, 1.0, 8.0]].into_iter().enumerate() {
			stage.lamp(at + Vec3::from(offset), 9.0, 2.0, colors[index % 3]);
		}
	}
	stage.shows(
		|_| {},
		([0.0, 0.0, 200.0], [0.0; 3], 40.0),
		7.0,
		&[
			("between green and blue", [616, 109], [53.5625, 114.9375, 115.3125]),
			("below blue", [794, 287], [14.3125, 39.625, 87.9375]),
			("between green and orange", [399, 249], [105.1875, 112.9375, 31.0625]),
			("beside the lower blue", [730, 389], [14.75, 41.625, 66.375]),
			("under the lower blue", [730, 478], [25.0, 67.8125, 127.5]),
			("turned, between green and orange", [1176, 249], [104.0, 96.625, 26.125]),
			("turned, between green and blue", [1494, 325], [50.5625, 113.8125, 87.0]),
			("turned, beside the lower blue", [1533, 452], [22.0, 56.875, 114.3125]),
			("turned, between orange and blue", [1278, 452], [167.5, 124.8125, 123.0]),
			("turned, green's far side", [1380, 185], [110.5625, 180.375, 117.1875]),
		],
	);
}

/// Each texel's light lies on a whole step of the picture's 8 bits (particle.wgsl `MOST_LIGHT`), and between texels of different steps it goes
/// straight, whatever the particle's size: squares 4 studs across in a roof's and a wall's shade. Light on a step at each pixel is 2 to 4
/// levels off here. The points were chosen by the light alone: the middle between four texels that lie .1 of a step or more from where theirs
/// goes up. Three more, at the dark edge of the thirteenth lower card, have .2 of a step too much sun (studio-automation shade-scene, the
/// scene of shade-sun.luau by the sun alone, three takes alike).
#[test]
fn a_particles_light_lies_on_steps_at_its_texels() {
	let sun = |environment: &mut Environment| (environment.clock_time, environment.geographic_latitude, environment.brightness, environment.shadow_softness) = (14.5, 0.0, 0.8, 0.2);
	let recorded = [
		("upper card 2", [640, 578], 130.75),
		("upper card 2, lower", [649, 596], 130.75),
		("upper card 3, top", [734, 578], 62.875),
		("upper card 3, top right", [743, 578], 55.75),
		("upper card 3, left", [725, 587], 69.75),
		("upper card 3, lower left", [725, 596], 76.25),
		("upper card 3, lower", [734, 596], 69.8125),
		("upper card 9", [1235, 596], 87.875),
		("upper card 15", [1744, 587], 112.5),
		("upper card 15, right", [1753, 587], 116.75),
		("lower card 2", [537, 743], 155.5),
		("lower card 3", [654, 743], 120.625),
		("lower card 4", [751, 733], 87.125),
	];
	shade("effect-light-texels").shows(sun, SHADE_VIEW, 1.5, &recorded.map(|(name, at, level)| (name, at, [level; 3])));
}

/// It takes the light of lamps out of the picture too, where its texels lie: what shows of a card 1,000 studs wide that reaches 20 studs into the
/// picture from the left is lit 33 studs out of it, beside a lamp of Range 12 at each of two texels (lamp-aside).
#[test]
fn a_large_particle_takes_a_lamps_light_from_out_of_the_picture() {
	let mut stage = Stage::new("effect-light-lamp-aside");
	// the recording's sky, which lifts these levels by up to 5 through the particle
	stage.behind = [0.52, 0.78, 0.84];
	let slope = 20f32.to_radians().tan() * SIZE.0 as f32 / SIZE.1 as f32;
	let edge = -120.0 * slope;
	stage.card(Vec3::new(edge - 480.0, 0.0, 0.0), 1000.0, 0.0);
	for (up, color) in [(62.5, Color3::new(1.0, 160.0 / 255.0, 90.0 / 255.0)), (-62.5, Color3::new(90.0 / 255.0, 160.0 / 255.0, 1.0))] {
		stage.lamp(Vec3::new(edge - 42.5, up, 0.0) + Vec3::new(-1.0, 0.0, slope).normalize() * 2.0, 12.0, 1.0, color);
	}
	let recorded = [
		("beside the upper lamp", [60, 220], [197.0, 154.0, 153.0]),
		("nearer the upper lamp", [60, 420], [189.0, 154.0, 167.0]),
		("between the lamps", [60, 618], [179.0, 154.0, 179.0]),
		("nearer the lower lamp", [60, 820], [166.25, 154.0, 190.0]),
		("beside the lower lamp", [60, 1020], [152.0, 154.0, 198.0]),
	];
	stage.shows(|_| {}, ([0.0, 0.0, 120.0], [0.0; 3], 40.0), 3.0, &recorded);
}

/// Before an orthographic camera, whose eye is drawn 131,072 studs behind it, a particle turned from the world's axes shows the light it shows
/// before a perspective camera as far off as the light reaches and as wide as the particle there. (The lamp is bright and the particle dark, so
/// that a step of its light, which may fall to either side, is less than a level or two.)
#[test]
fn an_orthographic_camera_shows_a_particles_light_as_smoothly() {
	let mut stage = Stage::new("effect-light-orthographic");
	stage.card(Vec3::ZERO, 40.0, 0.0);
	let toward = Vec3::new(1.0, 0.7, 1.3).normalize();
	stage.lamp(toward * 8.0 + Vec3::new(3.0, 4.0, -5.0), 30.0, 4.0, Color3::new(1.0, 1.0, 1.0));
	let (studio, mut scene) = stage.scene(|_| {});
	// (an eighth of white's light: a colour counts squared)
	scene.particles[0].color = vec![(0.0, Vec3::splat(90.0 / 255.0))];
	let from = |distance: f32| glam::Mat4::look_at_rh(toward * distance, Vec3::ZERO, Vec3::Y).inverse();
	let at = from(60.0);
	let [x, y, z, w] = [at.x_axis, at.y_axis, at.z_axis, at.w_axis];
	let orthographic = CameraInstance {
		components: [w.x, w.y, w.z, x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z],
		field_of_view: 70.0,
		field_of_view_mode: FieldOfViewMode::Vertical,
		projection_type: ProjectionType::Orthographic,
		orthographic_mode: OrthographicMode::Vertical,
		orthographic_size: 30.0,
		focus: None,
	};
	let far = CameraSpec::LookAt { eye: (toward * 480.0).into(), target: [0.0; 3], fov: 2.0 * (15.0f32 / 480.0).atan().to_degrees() };
	let views = [CameraSpec::Instance(orthographic), far].map(|camera| ViewRequest { width: 900, height: 900, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() });
	let (images, _) = studio.renderer.render(&scene, &views).unwrap();
	let levels = |index: usize| images[index].rgba.iter().step_by(4).copied().collect::<Vec<u8>>();
	let (shown, wanted) = (levels(0), levels(1));
	let most = shown.iter().zip(&wanted).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
	let (low, high) = (wanted.iter().min().unwrap(), wanted.iter().max().unwrap());
	assert!(high - low > 60, "a lamp's light over the particle: {low} to {high}");
	assert!(most <= 4, "up to {most} from the perspective camera's");
}

/// Each of a view's large particles shows its own light, whatever the many before it take: one beside a lamp as alone, after 299 dark ones
/// round it.
#[test]
fn a_large_particle_shows_its_own_light_among_many() {
	let shown = |others: usize| {
		let mut stage = Stage::new("effect-light-many");
		for index in 0..others {
			// (20 a row, the middle left out)
			let (across, down) = ((index % 20) as f32 - 9.5, (index / 20) as f32 - 7.0);
			stage.card(Vec3::new(across * 12.0, (down + 8.0 * down.signum()) * 12.0, 0.0), 10.0, 0.0);
		}
		stage.card(Vec3::ZERO, 40.0, 0.0);
		stage.lamp(Vec3::new(10.0, 5.0, 6.0), 14.0, 2.0, Color3::new(1.0, 160.0 / 255.0, 90.0 / 255.0));
		let (studio, scene) = stage.scene(|_| {});
		let request = ViewRequest { width: 400, height: 400, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 400.0], target: [0.0; 3], fov: 55.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0.remove(0).rgba
	};
	let (alone, among) = (shown(0), shown(299));
	// (the card's middle 32 of 39 pixels)
	let middle = |levels: &[u8]| (184..216).flat_map(|y| (184..216).map(move |x| (y * 400 + x) * 4)).map(|at| levels[at]).collect::<Vec<u8>>();
	let (alone, among) = (middle(&alone), middle(&among));
	assert!(alone.iter().max().unwrap() - alone.iter().min().unwrap() > 60, "a lamp's light over the particle");
	assert!(alone.iter().zip(&among).all(|(a, b)| a.abs_diff(*b) <= 1), "{alone:?}\n{among:?}");
}
