// parity-page: measured-rules group="Light on particles, beams and trails"
//! What the sun, the ambient, the sky and lamps give particles, beams and trails of LightInfluence 1, in the open, under a roof and behind
//! a wall, a beam alone and beams moved by a ZOffset, what lamps of Colors out of 0 to 1 give a floor, and what fog leaves of particles and
//! beams with a ZOffset, against an unmodified Studio in Edit mode and a playtest's client, recorded through its documented scripting API and
//! screen captures (studio-public-api soft-lights: shade-sun.luau, shade-out.luau, shade-sky.luau, lone.luau, z-shade.luau, z-lamp.luau,
//! lamp-colors.luau, lamp-edge.luau, z-fog.luau, z-haze.luau, size.luau, grid-lamps.luau and lamp-aside.luau, Studio
//! 0.751.0.7511605, LightingStyle Soft, quality level 21, a 2734 x 1236 view), an Edit take in each of two sessions and a client's in one of
//! them, and against the capture Studio's beams beside a lamp (studio-automation light-particle-field). What particles take of light past 11.877, a lamp's or a sun's, is from three sessions of Studio
//! 0.751.0.7511608 in Edit mode (studio-public-api bright-lamp: steps.luau, most.luau, fine.luau, large.luau, over.luau, soft.luau and smoke.luau, LightingStyle Soft, quality level 21, a
//! 2734 x 1216 view), each channel the median of the three. The levels are means of 4 x 4 pixels. In Studio alone, a trail beside a beam showed the same light along its length, and a Smoke
//! went as dark under a roof as a particle.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, ContentId, NumberRange, NumberSequence, NumberSequenceKeypoint, Ref};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use crate::scene::camera::{CameraInstance, FieldOfViewMode, OrthographicMode, ProjectionType};
use crate::scene::environment::{Atmosphere, Sky};
use crate::scene::{Environment, Scene};

const SIZE: (u32, u32) = (2734, 1236);
/// The view of the bright-lamp recordings.
const BRIGHT_SIZE: (u32, u32) = (2734, 1216);

struct Stage {
	studio: Studio,
	white: ContentId,
	model: ModelBuilder,
	/// The Size of each emitter's particles and how many they are, in the order they were placed
	sizes: Vec<(f32, u32)>,
	/// The Brightness of particles and beams that glow, where the world lights the others
	glow: Option<f32>,
	/// The colour behind it all
	behind: [f32; 3],
	/// The recorded view's width and height
	size: (u32, u32),
}

impl Stage {
	fn new(name: &str) -> Self {
		let studio = Studio::without_an_install(name);
		let white = ContentId::from(studio.flat("white", [255; 4]).as_str());
		Self { studio, white, model: ModelBuilder::new("Docs"), sizes: Vec::new(), glow: None, behind: [0.0; 3], size: SIZE }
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
		self.sizes.push((across / 2.0, 1));
		let holder = self.holder(at);
		self.model.child(holder, self.effect("ParticleEmitter").with_property("ZOffset", offset))
	}

	/// One still particle of `color` across `across` studs.
	fn colored_card(&mut self, at: Vec3, across: f32, color: [u8; 3]) -> Ref {
		let card = self.card(at, across, 0.0);
		let [red, green, blue] = color.map(|channel| channel as f32 / 255.0);
		self.model.set(card, "Color", ColorSequence { keypoints: [0.0, 1.0].map(|time| ColorSequenceKeypoint::new(time, Color3::new(red, green, blue))).to_vec() });
		card
	}

	/// Lets the world behind through `card`: its Transparency is 1 - `opacity`.
	fn thin(&mut self, card: Ref, opacity: f32) {
		self.model.set(card, "Transparency", NumberSequence { keypoints: [0.0, 1.0].map(|time| NumberSequenceKeypoint::new(time, 1.0 - opacity, 0.0)).to_vec() });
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

	/// The scene under `light`, each emitter's particles out.
	fn scene(self, light: impl FnOnce(&mut Environment)) -> (Studio, Scene) {
		let mut scene = lit(self.model, |environment| {
			(environment.lighting_style, environment.prioritize_lighting_quality, environment.global_shadows) = (1, true, true);
			light(environment);
		});
		assert_eq!(scene.particles.len(), self.sizes.len());
		for (emitter, &(size, count)) in scene.particles.iter_mut().zip(&self.sizes) {
			(emitter.bursts, emitter.rate, emitter.speed, emitter.size_keys) = (vec![(0.5, count)], 0.0, (0.0, 0.0), vec![(0.0, size, 0.0), (1.0, size, 0.0)]);
		}
		(self.studio, scene)
	}

	/// The levels at `places` in the picture `eye` has of the scene, each a mean of 4 x 4 pixels.
	fn levels(self, light: impl FnOnce(&mut Environment), (eye, target, fov): ([f32; 3], [f32; 3], f32), places: &[[usize; 2]]) -> Vec<[f32; 3]> {
		let background = Background::Color(self.behind);
		let (width, height) = self.size;
		let (studio, scene) = self.scene(light);
		let request = ViewRequest { width, height, camera: CameraSpec::LookAt { eye, target, fov }, background, bloom: false, ..Default::default() };
		let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let mean = |[x, y]: [usize; 2], channel: usize| (0..16).map(|index| images[0].rgba[((y - 2 + index / 4) * width as usize + x - 2 + index % 4) * 4 + channel] as f32).sum::<f32>() / 16.0;
		places.iter().map(|&at| [0, 1, 2].map(|channel| mean(at, channel))).collect()
	}

	/// Compares the picture `view` has of the scene with the recorded levels at their pixels, each channel within `off`.
	fn shows(self, light: impl FnOnce(&mut Environment), view: ([f32; 3], [f32; 3], f32), off: f32, recorded: &[(&str, [usize; 2], [f32; 3])]) {
		let shown = self.levels(light, view, &recorded.iter().map(|&(_, at, _)| at).collect::<Vec<_>>());
		let wrong: Vec<String> = recorded
			.iter()
			.zip(shown)
			.map(|(&(name, at, studio), shown)| (name, at, studio, shown))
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

const BRIGHT_VIEW: ([f32; 3], [f32; 3], f32) = ([0.0, 100.0, 130.0], [0.0, 100.0, 0.0], 21.5);

/// The middle of cell `index` of twelve a row, 8 studs apart, in front of `BRIGHT_VIEW`.
fn bright_cell(index: usize) -> Vec3 {
	Vec3::new(((index % 12) as f32 - 5.5) * 8.0, (2.5 - (index / 12) as f32) * 8.0 + 100.0, 0.0)
}

/// The sun of the bright-lamp recordings, `brightness` strong, under an ExposureCompensation of `exposure`.
fn bright_sun(brightness: f32, exposure: f32) -> impl FnOnce(&mut Environment) {
	move |environment| {
		(environment.clock_time, environment.geographic_latitude, environment.shadow_softness) = (14.5, 0.0, 0.2);
		(environment.brightness, environment.exposure_compensation) = (brightness, exposure);
	}
}

/// Particles beside ever brighter red lamps go on getting brighter past a light of 11.877, and the more red there is, the coarser are the steps
/// that the sun's little green and blue lies on: under a sun of 0.5 they come out between 17.75 and 31.25 where a dim lamp leaves them at 26
/// (steps). Of the 49 lamps from 2 to 119 this reads 15 under the sun of 0.5, and 7 and a particle without a lamp under the sun of 2. The sessions
/// agree within 0.25 at these places. Two that were read before lie on the edge between two steps and are left out: a lamp of 33.2 under the sun
/// of 0.5, which a software graphics adapter puts on the other step, and one of 60.2 under the sun of 2, which 0.6 % more or less light does.
/// (The 19 lamps of 129 and brighter are left out too: there r-object's
/// red is more and more brighter, 172.75 for 168.5 at 129.6, and from about 182 on Studio's stays at 179, r-object's at 192. By these scenes a lamp
/// by itself gives no more than a light of about 194 in Studio, where r-object's has no such limit.)
#[test]
fn a_particle_beside_a_bright_lamp_goes_on_getting_brighter() {
	let steps = |name: &str| {
		let mut stage = Stage::new(name);
		stage.size = BRIGHT_SIZE;
		for index in 0..72 {
			stage.colored_card(bright_cell(index), 2.0, [50, 255, 255]);
			if index >= 4 {
				stage.lamp(bright_cell(index) + Vec3::Z * 3.0, 5.5, 2.0 * 300f32.powf((index - 4) as f32 / 67.0), Color3::new(1.0, 0.0, 0.0));
			}
		}
		stage
	};
	let dim_sun = [
		("a lamp of 2.0", [1071, 115], 8.0, 26.0),
		("a lamp of 5.6", [1071, 312], 19.0, 26.0),
		("a lamp of 12.0", [480, 509], 36.0, 23.0),
		("a lamp of 14.2", [874, 509], 41.75, 23.0),
		("a lamp of 21.7", [1860, 509], 58.25, 27.0),
		("a lamp of 25.7", [2254, 509], 66.0, 23.0),
		("a lamp of 39.4", [874, 707], 90.25, 23.0),
		("a lamp of 46.7", [1268, 707], 100.75, 27.0),
		("a lamp of 50.8", [1466, 707], 106.188, 29.0),
		("a lamp of 60.2", [1860, 707], 117.938, 17.75),
		("a lamp of 65.6", [2057, 707], 123.75, 19.0),
		("a lamp of 77.8", [2451, 707], 136.062, 22.0),
		("a lamp of 84.7", [283, 904], 142.0, 23.312),
		("a lamp of 100.4", [677, 904], 155.0, 28.0),
		("a lamp of 119.0", [1071, 904], 165.25, 31.25),
	];
	steps("effect-light-bright-steps").shows(bright_sun(0.5, -3.0), BRIGHT_VIEW, 3.0, &dim_sun.map(|(name, at, red, other)| (name, at, [red, other, other])));
	let sun = [
		("no lamp", [283, 115], 6.0, 81.0),
		("a lamp of 18.3", [1466, 509], 53.25, 82.0),
		("a lamp of 39.4", [874, 707], 91.938, 79.5),
		("a lamp of 65.6", [2057, 707], 124.75, 79.0),
		("a lamp of 71.4", [2254, 707], 131.562, 83.75),
		("a lamp of 92.2", [480, 904], 149.5, 84.25),
		("a lamp of 109.3", [874, 904], 161.812, 76.25),
		("a lamp of 119.0", [1071, 904], 166.0, 79.812),
	];
	steps("effect-light-bright-steps-sun").shows(bright_sun(2.0, -3.0), BRIGHT_VIEW, 3.0, &sun.map(|(name, at, red, other)| (name, at, [red, other, other])));
}

/// The most light a particle takes is 232.97 here, about 233 by Studio's greys: grey ones under a sun of Brightness 200, whose light of 196 is still
/// below it, and under one of 400, which would give more than that (most). The three sessions show the same levels. The 19 greys under the sun of 400 are
/// 0.16 brighter than Studio's on average. By the tone curve that mean would move by -1.2 with 250 for the 255 times at most, and by 1.2 with
/// 260; it can't tell 254 or 256 from 255.
#[test]
fn a_particle_takes_no_more_light_than_its_picture_holds() {
	let greys = |name: &str| {
		let mut stage = Stage::new(name);
		stage.size = BRIGHT_SIZE;
		for grey in 1..=72 {
			stage.colored_card(bright_cell(grey - 1), 2.0, [grey as u8; 3]);
		}
		stage
	};
	let below = [("grey 6", [1268, 115], 42.0), ("grey 8", [1663, 115], 68.0), ("grey 10", [2057, 115], 95.0), ("grey 12", [2451, 115], 121.0), ("grey 14", [480, 312], 145.0), ("grey 16", [874, 312], 165.0), ("grey 18", [1268, 312], 183.0), ("grey 20", [1663, 312], 197.0), ("grey 24", [2451, 312], 218.0)];
	greys("effect-light-most-200").shows(bright_sun(200.0, 0.0), BRIGHT_VIEW, 3.0, &below.map(|(name, at, level)| (name, at, [level; 3])));
	let most = [
		("grey 6", [1268, 115], 49.0), ("grey 7", [1466, 115], 62.0), ("grey 8", [1663, 115], 77.0), ("grey 9", [1860, 115], 92.0),
		("grey 10", [2057, 115], 106.0), ("grey 11", [2254, 115], 121.0), ("grey 12", [2451, 115], 134.0), ("grey 13", [283, 312], 147.0),
		("grey 14", [480, 312], 158.0), ("grey 15", [677, 312], 169.0), ("grey 16", [874, 312], 178.0), ("grey 17", [1071, 312], 187.0),
		("grey 18", [1268, 312], 194.0), ("grey 19", [1466, 312], 201.0), ("grey 20", [1663, 312], 207.0), ("grey 21", [1860, 312], 213.0),
		("grey 22", [2057, 312], 218.0), ("grey 23", [2254, 312], 222.0), ("grey 24", [2451, 312], 226.0),
	];
	greys("effect-light-most-400").shows(bright_sun(400.0, 0.0), BRIGHT_VIEW, 3.0, &most.map(|(name, at, level)| (name, at, [level; 3])));
	let shown = greys("effect-light-most-mean").levels(bright_sun(400.0, 0.0), BRIGHT_VIEW, &most.map(|(_, at, _)| at));
	let brighter = shown.iter().zip(&most).map(|(shown, (_, _, studio))| shown[0] - studio).sum::<f32>() / most.len() as f32;
	assert!(brighter.abs() < 0.6, "{brighter} brighter than Studio's on average");
}

/// Which steps a bright light lies on: small particles over the edge of a red lamp's light, a dim sun's green and blue beside it (fine). The number
/// of times a texel holds its colour is rounded up. Rounded to the nearest, the green and blue lie on other steps. The places are 48 of the 89
/// where the red light is 13 to 60 by Studio's own levels, its 4 x 4 pixels are even and its three sessions within 0.5 of each other, sorted
/// by the red and evenly spread.
#[test]
fn a_bright_light_lies_on_the_steps_of_a_number_rounded_up() {
	let mut stage = Stage::new("effect-light-bright-fine");
	stage.size = BRIGHT_SIZE;
	for index in 0..56 * 24 {
		let (column, row) = ((index % 56) as f32, (index / 56) as f32);
		stage.colored_card(Vec3::new((column - 27.5) * 0.55, 100.0 + (row - 11.5) * 0.55, 0.0), 0.12, [24, 255, 200]);
	}
	stage.lamp(Vec3::new(-53.0, 125.0, 5.0), 60.0, 150.0, Color3::new(1.0, 0.0, 0.0));
	let recorded: [([usize; 2], [f32; 3]); 48] = [
		([1032, 675], [45.0, 144.812, 211.938]), ([809, 1032], [46.375, 142.062, 212.0]), ([1211, 184], [48.938, 146.812, 212.562]), ([1166, 318], [49.062, 147.0, 212.625]),
		([854, 898], [49.875, 147.0, 212.938]), ([1211, 140], [51.688, 143.0, 212.0]), ([899, 809], [52.0, 143.0, 212.0]), ([1032, 586], [52.875, 143.0, 211.938]),
		([1211, 95], [54.0, 147.625, 212.0]), ([1032, 541], [56.938, 141.938, 211.875]), ([1166, 184], [59.562, 146.0, 212.75]), ([943, 630], [63.938, 142.562, 212.0]),
		([676, 1076], [64.375, 142.875, 212.0]), ([631, 1121], [65.312, 142.938, 212.0]), ([720, 987], [68.5, 149.0, 211.812]), ([765, 898], [70.375, 140.75, 212.0]),
		([943, 541], [72.5, 142.812, 212.0]), ([1077, 273], [74.0, 143.062, 212.0]), ([809, 764], [75.875, 146.0, 211.938]), ([542, 1121], [79.812, 137.75, 213.0]),
		([765, 809], [81.375, 140.0, 212.0]), ([809, 720], [81.875, 140.0, 212.0]), ([676, 943], [83.375, 142.0, 211.938]), ([1032, 273], [84.0, 142.0, 212.0]),
		([720, 853], [86.0, 145.0, 211.0]), ([542, 1076], [87.375, 147.0, 212.875]), ([497, 1121], [89.25, 148.938, 211.875]), ([497, 1076], [97.375, 141.125, 212.188]),
		([720, 764], [97.625, 141.25, 212.312]), ([631, 898], [98.75, 142.0, 213.0]), ([1032, 95], [101.688, 145.938, 212.625]), ([943, 273], [102.562, 146.0, 212.688]),
		([720, 720], [104.0, 148.125, 211.0]), ([586, 898], [106.75, 151.75, 213.0]), ([720, 675], [110.188, 132.875, 212.0]), ([943, 184], [111.812, 134.0, 213.0]),
		([497, 987], [112.0, 134.125, 212.688]), ([899, 229], [115.0, 137.75, 211.812]), ([943, 140], [115.875, 138.625, 212.625]), ([854, 273], [118.75, 141.75, 211.062]),
		([943, 95], [120.625, 142.938, 211.938]), ([720, 586], [121.5, 144.438, 212.312]), ([676, 630], [125.875, 148.688, 211.0]), ([899, 95], [128.125, 151.625, 212.938]),
		([631, 675], [129.125, 152.375, 213.375]), ([586, 720], [131.375, 154.0, 210.0]), ([720, 496], [132.312, 155.062, 210.562]), ([452, 898], [136.125, 126.875, 213.0]),
	];
	let light = |environment: &mut Environment| {
		bright_sun(0.6, 0.0)(environment);
		(environment.ambient, environment.outdoor_ambient) = (Vec3::Z, Vec3::Z);
	};
	let shown = stage.levels(light, (BRIGHT_VIEW.0, BRIGHT_VIEW.1, 6.6), &recorded.map(|(at, _)| at));
	let off: Vec<f32> = recorded.iter().zip(&shown).map(|((_, studio), shown)| (0..3).map(|channel| (studio[channel] - shown[channel]).abs()).fold(0.0, f32::max)).collect();
	let (mean, far) = (off.iter().sum::<f32>() / 48.0, off.iter().filter(|&&off| off > 2.0).count());
	assert!(mean < 1.25 && far <= 4, "{mean} off on average, {far} of 48 more than 2: {off:?}");
}

/// However bright the lamp, a particle gives the picture no more light than one that glows can: the cap comes before its Transparency and before what
/// lies over it, at LightEmission 0 and 1 and at LightInfluence 0.1, 0.5 and 1 (over). So a black one of Transparency 0.2 over it leaves 98 beside
/// lamps of 66 and 3 alike, and at an ExposureCompensation of -2, where the light is below the cap beside the lamp of 3, 98 and 68.5. The three
/// sessions agree within 0.25 at these places. All of the recording's lamps are here, as a little of their light reaches the next cells. A single
/// particle of opacity 0.2 beside the lamp of 66 isn't among the cells: the recording's five are 2 to 4 levels brighter here than in Studio at each
/// ExposureCompensation, one of 0.1 or 0.25 within about 1. Why is not known. Two with the glow's texture are 3.4 and 3.9 off at -2.
#[test]
fn a_particle_beside_a_bright_lamp_gives_no_more_light_than_one_that_glows() {
	// (which of the recording's 72 cells, the lit particles' LightInfluence, opacity, LightEmission and number, the opacity of a black one
	// over them, the red at an ExposureCompensation of 0 and of -2)
	let cases = [
		(1, 1.0f32, 1.0, 0.0f32, 1, 0.5, [223.0, 223.0]),
		(3, 1.0, 1.0, 0.0, 1, 0.8, [98.0, 98.0]),
		(4, 1.0, 1.0, 0.0, 1, 0.9, [33.0, 33.0]),
		(9, 1.0, 1.0, 0.0, 1, 0.8, [98.0, 68.5]),
		(13, 1.0, 0.25, 0.0, 1, 0.0, [135.0, 131.0]),
		(14, 1.0, 0.5, 0.0, 1, 0.0, [224.0, 223.0]),
		(22, 1.0, 0.5, 1.0, 1, 0.0, [226.0, 224.0]),
		(24, 1.0, 0.5, 0.0, 2, 0.0, [247.0, 247.0]),
		(29, 1.0, 0.2, 0.0, 2, 0.0, [186.0, 184.0]),
		(34, 1.0, 0.1, 1.0, 4, 0.0, [201.0, 198.125]),
		(37, 1.0, 1.0, 1.0, 1, 0.8, [98.0, 98.0]),
		(48, 0.1, 1.0, 0.0, 1, 0.8, [98.0, 81.875]),
		(50, 0.5, 1.0, 0.0, 1, 0.8, [98.0, 98.0]),
	];
	for (index, exposure) in [0.0, -2.0].into_iter().enumerate() {
		let mut stage = Stage::new(&format!("effect-light-bright-over-{index}"));
		stage.size = BRIGHT_SIZE;
		// (three cells have none, and the last six, too far from these, are left out)
		for cell in (0..42).chain(45..66) {
			let brightness = match cell {
				6..12 => 3.0,
				60.. => [4.0, 5.0, 6.0, 7.0, 12.0, 30.0][cell - 60],
				_ => 66.0,
			};
			stage.lamp(bright_cell(cell) + Vec3::Z * 3.0, 5.5, brightness, Color3::new(1.0, 0.0, 0.0));
		}
		for (cell, influence, opacity, emission, count, over, _) in cases {
			let at = bright_cell(cell);
			let lit = stage.colored_card(at, 2.0, if influence < 1.0 { [255, 0, 0] } else { [255; 3] });
			stage.sizes.last_mut().unwrap().1 = count;
			stage.thin(lit, opacity);
			stage.model.set(lit, "LightInfluence", influence);
			stage.model.set(lit, "LightEmission", emission);
			if over > 0.0 {
				let black = stage.colored_card(at + Vec3::Z * 0.5, 3.0, [0; 3]);
				stage.thin(black, over);
				stage.model.set(black, "ZOffset", 0.5f32);
			}
		}
		stage.model.part(&PartSpec { size: Vec3::new(220.0, 120.0, 1.0), cframe: Affine3A::from_translation(Vec3::new(0.0, 100.0, -12.0)), color: [0; 3], cast_shadow: false, ..Default::default() });
		let across = [283, 480, 677, 874, 1071, 1268, 1466, 1663, 1860, 2057, 2254, 2451];
		let recorded = cases.map(|(cell, .., red)| (format!("cell {cell}, exposure {exposure}"), [across[cell % 12], [115, 312, 509, 707, 904][cell / 12]], [red[index], 0.0, 0.0]));
		stage.shows(bright_sun(0.0, exposure), BRIGHT_VIEW, 3.0, &recorded.each_ref().map(|(name, at, levels)| (name.as_str(), *at, *levels)));
	}
}

/// The limit is a particle's once the alpha of its texture is in, as for one that glows (soft): lit by the lamp of 66, one with a texture of alpha
/// 160 shows what an opaque one does, and what an unlit red one of Brightness 100 with that texture does. This compares r-object with itself.
/// Not measured (no-recording): The recorded particles' texture has soft edges, this one is the same all over.
#[test]
fn a_see_through_texture_beside_a_bright_lamp_shows_what_a_glowing_one_does() {
	let mut stage = Stage::new("effect-light-bright-texture");
	stage.size = BRIGHT_SIZE;
	let thin = ContentId::from(stage.studio.flat("thin", [255, 255, 255, 160]).as_str());
	for (cell, glows, opaque) in [(13, false, false), (16, true, false), (19, false, true)] {
		let at = bright_cell(cell);
		let card = stage.colored_card(at, 2.0, if glows { [255, 0, 0] } else { [255; 3] });
		if glows {
			stage.model.set(card, "LightInfluence", 0.0f32);
			stage.model.set(card, "Brightness", 100.0f32);
		} else {
			stage.lamp(at + Vec3::Z * 3.0, 5.5, 66.0, Color3::new(1.0, 0.0, 0.0));
		}
		if !opaque {
			stage.model.set(card, "Texture", thin.clone());
		}
		let black = stage.colored_card(at + Vec3::Z * 0.5, 3.0, [0; 3]);
		stage.thin(black, 0.8);
		stage.model.set(black, "ZOffset", 0.5f32);
	}
	let [lit, glowing, opaque] = stage.levels(bright_sun(0.0, 0.0), BRIGHT_VIEW, &[[480, 312], [1071, 312], [1663, 312]])[..] else { unreachable!() };
	assert!((lit[0] - glowing[0]).abs() <= 1.0 && (lit[0] - opaque[0]).abs() <= 1.0 && (lit[0] - 98.0).abs() <= 3.0, "{lit:?} lit, {glowing:?} glowing, {opaque:?} opaque");
}

/// A Smoke's light has that limit before the alpha of its picture is in: at an ExposureCompensation of 0 it is as bright beside a lamp of 66 as
/// beside one of 12 (smoke: over 300 x 300 pixels of a Smoke of Opacity 0.2 the red is 171.3 to 174.3 on average for the one and 172.5 to 172.7 for
/// the other in three sessions). At -3 the light of the lamp of 12 is below it: there the two are 77.9 to 79.0 and 156.8 to 158.1. The Smoke's
/// picture comes from a Studio install, so an even, thin one stands in for it here, an Opacity at which the light has room to grow, and one pixel.
/// Not measured (no-recording): The recorded Smoke has Studio's own picture and an Opacity of 0.2, and its levels are means of 300 x 300 pixels.
#[test]
fn a_smoke_beside_a_bright_lamp_gives_no_more_light_either() {
	let [dim, bright, dim_dark, bright_dark] = [(12.0f32, 0.0f32), (66.0, 0.0), (12.0, -3.0), (66.0, -3.0)].map(|(brightness, exposure)| {
		let mut stage = Stage::new(&format!("effect-light-bright-smoke-{brightness}-{exposure}"));
		let holder = stage.holder(Vec3::ZERO);
		stage.model.child(holder, InstanceBuilder::new("Smoke").with_property("Color", Color3::new(1.0, 1.0, 1.0)).with_property("Opacity", 0.05f32).with_property("RiseVelocity", 0.0f32).with_property("Size", 0.5f32));
		stage.lamp(Vec3::Z * 4.0, 9.0, brightness, Color3::new(1.0, 0.0, 0.0));
		let white = stage.studio.flat("puff", [255, 255, 255, 80]);
		let (studio, mut scene) = (stage.studio, lit(stage.model, |environment| (environment.lighting_style, environment.prioritize_lighting_quality, environment.exposure_compensation) = (1, true, exposure)));
		scene.particles[0].texture = Some(white.as_str().to_string());
		let request = ViewRequest { width: 200, height: 200, camera: CameraSpec::LookAt { eye: [0.0, 0.0, 130.0], target: [0.0; 3], fov: 5.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images[0].rgba[(100 * 200 + 100) * 4]
	});
	assert!((60..240).contains(&dim) && dim.abs_diff(bright) <= 1, "{dim} and {bright} beside lamps of 12 and 66");
	assert!(dim_dark + 20 < bright_dark && bright_dark <= bright + 1, "{dim_dark} and {bright_dark} beside lamps of 12 and 66 at -3, {bright} at 0");
}

/// Large dark particles beside bright lamps of several colours: between two texels the colour and how many times it the light is are each mixed
/// by themselves (large). As recorded, two of them lie
/// in each place, 11.5 studs before a black wall, before which those 36 studs wide fade. The sessions agree within 0.75.
#[test]
fn bright_lamps_light_a_large_particle_smoothly() {
	let mut stage = Stage::new("effect-light-bright-large");
	stage.size = BRIGHT_SIZE;
	let [orange, blue, green, white] = [[255, 160, 90], [90, 160, 255], [160, 255, 90], [255; 3]].map(|color: [u8; 3]| Color3::new(color[0] as f32 / 255.0, color[1] as f32 / 255.0, color[2] as f32 / 255.0));
	let [two, high, low, five] = [[-34.0, 100.0], [0.0, 111.0], [0.0, 89.0], [34.0, 100.0]].map(|[x, y]| Vec3::new(x, y, 0.0));
	for (at, across) in [(two, 36.0), (high, 18.0), (low, 18.0), (five, 36.0)] {
		stage.colored_card(at, across, [40; 3]);
		stage.colored_card(at, across, [40; 3]);
	}
	for (at, offset, brightness, range, color) in [
		(two, [8.0, 6.0, 6.0], 40.0, 14.0, white),
		(two, [-9.0, -8.0, 5.0], 60.0, 12.0, orange),
		(high, [5.0, 3.0, 5.0], 100.0, 10.0, blue),
		(low, [5.0, 0.0, 6.0], 15.0, 12.0, orange),
		(five, [8.0, 7.0, 6.0], 10.0, 9.0, blue),
		(five, [-5.0, 9.0, 5.0], 20.0, 9.0, green),
		(five, [-10.0, -5.0, 7.0], 30.0, 9.0, orange),
		(five, [2.0, -10.0, 6.0], 20.0, 9.0, blue),
		(five, [1.0, 1.0, 8.0], 15.0, 9.0, green),
	] {
		stage.lamp(at + Vec3::from(offset), range, brightness, color);
	}
	stage.model.part(&PartSpec { size: Vec3::new(220.0, 120.0, 1.0), cframe: Affine3A::from_translation(Vec3::new(0.0, 100.0, -12.0)), color: [0; 3], cast_shadow: false, ..Default::default() });
	let recorded = [
		("a white and an orange lamp, texel 1.0 across and 2.5 up", [213, 481], [76.688, 43.0, 24.438]),
		("a white and an orange lamp, texel 1.5 across and 2.0 up", [276, 418], [57.562, 44.5, 38.562]),
		("a white and an orange lamp, texel 1.5 across and 4.5 up", [276, 735], [176.0, 110.0, 53.5]),
		("a white and an orange lamp, texel 2.5 across and 3.0 up", [403, 545], [137.375, 113.75, 100.625]),
		("a white and an orange lamp, texel 3.0 across and 6.5 up", [466, 988], [120.688, 61.75, 23.0]),
		("a white and an orange lamp, texel 3.5 across and 4.5 up", [529, 735], [142.0, 112.25, 95.688]),
		("a white and an orange lamp, texel 4.5 across and 2.5 up", [656, 481], [159.0, 158.75, 158.0]),
		("a white and an orange lamp, texel 4.5 across and 5.0 up", [656, 798], [98.875, 88.0, 82.75]),
		("a blue lamp, texel 4.5 across and 1.0 up", [1430, 179], [74.125, 156.062, 217.938]),
		("five lamps, texel 1.5 across and 4.0 up", [1951, 671], [110.0, 65.5, 24.0]),
		("five lamps, texel 2.5 across and 2.5 up", [2078, 481], [68.5, 94.625, 20.0]),
		("five lamps, texel 3.5 across and 3.5 up", [2205, 608], [69.688, 92.75, 41.438]),
		("five lamps, texel 3.5 across and 6.0 up", [2205, 925], [49.938, 53.0, 81.0]),
		("five lamps, texel 4.5 across and 7.0 up", [2331, 1034], [12.0, 30.062, 65.625]),
	];
	stage.shows(bright_sun(0.0, -1.0), BRIGHT_VIEW, 3.0, &recorded);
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
