// parity-page: measured-rules group="Parts too far or too small at a graphics quality level"
//! Which parts each graphics quality level leaves out for being too far away or too small, against a Roblox client: ladders of 41
//! parts, each zoomed in on until its limit is known to a hundredth of a percent, and a field of 500 blocks, told by the documented
//! counter `Stats.SceneTriangleCount` (client 0.751.0.7511587 run by our own automation tool: studio-automation
//! inbox-r-object-99/limits.luau, two sessions a level, which agree to the last digit; the level read back). A Part, a MeshPart, a
//! union, a part with a Decal, a Decal on an invisible part and a Brick SpecialMesh have the same limits.

use glam::{Affine3A, Quat, Vec3};

use super::camera::{Camera, CameraSpec};
use super::documented_tests::{Studio, daylight, lit};
use super::{Background, ViewRequest};
use crate::cost::{Analysis, CostOptions, Kind};
use crate::lod::{Lod, box_distance, world_box, world_size};
use crate::scene::build::{ModelBuilder, PartSpec};

const EYE: Vec3 = Vec3::new(0.0, 3000.0, 0.0);

/// What the client did at levels 1 to 21: the distance it drew parts to, in studs, the least it drew of a part's diagonal, in pixels of
/// a view 1,080 pixels tall, and the triangles it counted of the field ([`field`]).
const RECORDED: [(f32, f32, u64); 21] = [
	(500.0, 7.667, 2184),
	(800.0, 7.334, 2484),
	(1200.0, 7.000, 2664),
	(1600.0, 6.666, 2796),
	(1600.0, 6.334, 2880),
	(1600.0, 6.000, 2928),
	(1600.0, 5.666, 3012),
	(1600.0, 5.334, 3060),
	(1600.0, 5.000, 3144),
	(1600.0, 4.666, 3240),
	(1600.0, 4.334, 3312),
	(1600.0, 4.000, 3372),
	(2200.0, 3.666, 3564),
	(3000.0, 3.334, 3828),
	(4000.0, 3.000, 4044),
	(6000.0, 2.667, 4200),
	(10000.0, 2.334, 4368),
	(100000.0, 2.000, 4608),
	(100000.0, 1.666, 4956),
	(100000.0, 1.334, 5208),
	(100000.0, 1.000, 5676),
];

/// The camera of every recording, which looks along -Z.
fn camera(fov: f32) -> Camera {
	CameraSpec::LookAt { eye: EYE.into(), target: (EYE - Vec3::Z * 100.0).into(), fov }.place(None, 1920, 1080)
}

/// Whether `level` draws a part, by the rule itself and by what `--lod` makes of it.
fn drawn(level: u32, camera: &Camera, frame: &Affine3A, size: Vec3) -> bool {
	let (middle, size) = (Vec3::from(frame.translation), world_size(frame, size));
	assert!(Lod { quality: level, cull: false }.drawn(camera, middle, size), "`--lod levels` leaves nothing out");
	let drawn = crate::quality::drawn(level, camera, middle, size);
	assert_eq!(Lod { quality: level, cull: true }.drawn(camera, middle, size), drawn);
	drawn
}

/// The size limit, 0.3 % inside and outside, at every level: by how deep the part's middle lies along the look (a part at the side of the
/// view is 1.5 times as far off in a straight line, and drawn as one ahead), and by the diagonal of its box in world axes (a turned
/// part is drawn smaller).
#[test]
fn a_level_draws_no_part_smaller_than_the_client_does() {
	let every_way = Quat::from_euler(glam::EulerRot::XYZ, 0.5, 0.9, 0.3);
	let quarter = std::f32::consts::FRAC_PI_4;
	let (cube, square, bar) = (Vec3::ONE, Vec3::new(1.0, 1.0, 0.01), Vec3::new(0.01, 0.01, 1.0));
	for (index, &(_, pixels, _)) in RECORDED.iter().enumerate() {
		let level = index as u32 + 1;
		for (what, shape, turn, toward, depth, fov) in [
			("a cube", cube, Quat::IDENTITY, Vec3::ZERO, 120.0, 70.0),
			("a square", square, Quat::IDENTITY, Vec3::ZERO, 120.0, 70.0),
			("a cube at the side", cube, Quat::IDENTITY, Vec3::X * 1.1, 120.0, 70.0),
			("a square in the corner", square, Quat::IDENTITY, Vec3::new(1.1, 0.5, 0.0), 120.0, 70.0),
			("a cube rolled 45 degrees", cube, Quat::from_rotation_z(quarter), Vec3::ZERO, 120.0, 70.0),
			("a cube turned every way at the side", cube, every_way, Vec3::X * 1.1, 120.0, 70.0),
			("a bar along the view", bar, Quat::IDENTITY, Vec3::ZERO, 120.0, 100.0),
			("a cube through a narrow view", cube, Quat::IDENTITY, Vec3::ZERO, 120.0, 40.0),
			("a cube at the side of a wide view", cube, Quat::IDENTITY, Vec3::X * 1.5, 120.0, 100.0),
			("a cube farther off", cube, Quat::IDENTITY, Vec3::ZERO, 400.0, 70.0),
		] {
			let camera = camera(fov);
			let frame = Affine3A::from_rotation_translation(turn, EYE + (toward - Vec3::Z) * depth);
			let diagonal = pixels / 540.0 * depth * (fov.to_radians() * 0.5).tan();
			let shape = shape / world_size(&frame, shape).length();
			assert!(drawn(level, &camera, &frame, shape * diagonal * 1.003), "level {level} draws {what} of {pixels} pixels");
			assert!(!drawn(level, &camera, &frame, shape * diagonal * 0.997), "level {level} leaves out {what} under {pixels} pixels");
		}
	}
}

/// The view distance, 0.3 % inside and outside, at every level: the straight line to the nearest point of the part's box, at the side of
/// the view as well as ahead, and at any field of view.
#[test]
fn a_level_draws_no_part_farther_than_the_client_does() {
	for (index, &(studs, ..)) in RECORDED.iter().enumerate() {
		let level = index as u32 + 1;
		assert_eq!(crate::quality::view_distance(level), studs);
		for (what, shape, turn, toward, fov) in [
			("a cube", Vec3::ONE, 0.0, Vec3::ZERO, 70.0),
			("a cube at the side", Vec3::ONE, 0.0, Vec3::X * 1.1, 70.0),
			("a square", Vec3::new(1.0, 1.0, 0.001), 0.0, Vec3::ZERO, 70.0),
			("a bar along the view", Vec3::new(0.25, 0.25, 4.0), 0.0, Vec3::ZERO, 70.0),
			("a bar turned 45 degrees", Vec3::new(0.25, 0.25, 4.0), std::f32::consts::FRAC_PI_4, Vec3::ZERO, 70.0),
			("a cube through a narrow view", Vec3::ONE, 0.0, Vec3::ZERO, 40.0),
		] {
			let camera = camera(fov);
			let size = shape * (studs * 0.04).min(500.0);
			// the part along that line whose box's nearest point is as far off as asked
			let at = |wanted: f32| {
				let frame = |along: f32| Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), EYE + (toward - Vec3::Z) * along);
				let (mut near, mut far) = (0.0, wanted * 2.0);
				for _ in 0..40 {
					let middle = (near + far) * 0.5;
					let (low, high) = world_box(&frame(middle), size);
					if box_distance(EYE, low, high) < wanted { near = middle } else { far = middle }
				}
				frame(far)
			};
			assert!(drawn(level, &camera, &at(studs * 0.997), size), "level {level} draws {what} within {studs} studs");
			assert!(!drawn(level, &camera, &at(studs * 1.003), size), "level {level} leaves out {what} beyond {studs} studs");
		}
	}
}

/// The recording's 500 see-through blocks, all in the view: near and far, tiny and large, ahead and to the sides.
fn field() -> ModelBuilder {
	let mut model = ModelBuilder::new("Field");
	for index in 1..=500i32 {
		let [a, b, c, d] = [0.6180339887, 0.7548776662, 0.5698402910, 0.3819660113].map(|step: f64| (f64::from(index) * step).fract());
		let depth = 30.0 * 100f64.powf(a);
		let side = depth * 0.0005 * 60f64.powf((d + 0.37 * b).fract());
		let away = Vec3::new(((b * 2.0 - 1.0) * 1.1 * depth) as f32, ((c * 2.0 - 1.0) * 0.6 * depth) as f32, -depth as f32);
		model.part(&PartSpec {
			name: format!("Block{index}"),
			cframe: Affine3A::from_rotation_translation(Quat::from_rotation_y(index as f32 * 0.7), EYE + away),
			size: Vec3::new(side as f32, (side * (0.5 + c)) as f32, side as f32),
			transparency: 0.5,
			cast_shadow: false,
			..Default::default()
		});
	}
	model
}

/// `r-object cost` counts of the field, at every level, what the client counted.
#[test]
fn cost_counts_the_triangles_a_client_counts_at_each_level() {
	let state = super::fixture_state::FixtureState::new("quality-cull-cost");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let document = field().into_document();
	let scene = crate::scene::extract::extract(&document);
	let counted: Vec<u64> = (1..=21)
		.map(|level| {
			let options = CostOptions { quality: Some(level), ..Default::default() };
			let view = Analysis::new(&scene, &document, &assets, &options).view("field", &camera(70.0), 16.0 / 9.0, &options);
			view.batches.iter().filter(|batch| batch.kind == Kind::Part).map(|batch| batch.triangles).sum()
		})
		.collect();
	assert_eq!(counted, RECORDED.map(|(_, _, triangles)| triangles));
}

/// A render leaves out of the field what the client did, with `--quality N` and with `--lod roblox:N`.
#[test]
fn a_render_leaves_out_the_blocks_a_client_does_at_a_level() {
	let studio = Studio::without_an_install("quality-cull");
	let scene = lit(field(), daylight);
	let levels = [1, 2, 5, 12, 21];
	let requests: Vec<ViewRequest> = levels
		.iter()
		.flat_map(|&level| {
			let view = ViewRequest {
				width: 192,
				height: 108,
				camera: CameraSpec::LookAt { eye: EYE.into(), target: (EYE - Vec3::Z * 100.0).into(), fov: 70.0 },
				background: Background::Color([0.0; 3]),
				bloom: false,
				..Default::default()
			};
			[ViewRequest { quality: Some(level), ..view.clone() }, ViewRequest { lod: Some(Lod { quality: level, cull: true }), ..view }]
		})
		.collect();
	let (views, _) = studio.renderer.render(&scene, &requests).unwrap();
	let left_out: Vec<u64> = views.iter().map(|view| view.lod.as_ref().unwrap().culled as u64).collect();
	let expected: Vec<u64> = levels.iter().flat_map(|&level| [500 - RECORDED[level as usize - 1].2 / 12; 2]).collect();
	assert_eq!(left_out, expected);
}
