// parity-page: measured-rules group="Particles that face the camera upright"
//! Where the corners of `FacingCameraWorldUp` particles lie in an unmodified Studio, recorded through its documented scripting API and
//! screen captures (studio-public-api world-up: world-up.luau, Studio 0.751.0.7511608, graphics quality level 21, a view of 2734 x 1216
//! pixels, field of view 70, three sessions): 9 x 5 white squares of Size 1.5, 5 studs apart, on parts 0.05 studs wide, one or two particles
//! to a square, which start anywhere in their part.

use glam::{Affine3A, Vec2, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Enum, NumberRange};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::particles::{quads, simulate};
use super::vfx_docs_tests::constant;
use super::{Background, ViewRequest};
use crate::scene::Scene;
use crate::scene::build::{ModelBuilder, PartSpec};

/// The recordings' view, pixels.
const VIEW: Vec2 = Vec2::new(2734.0, 1216.0);

/// Each camera's CFrame, and whether its squares lie side by side on the level (else in an upright wall): level, rolled by 0.5, straight
/// down, straight up, and straight down turned by 0.6.
#[rustfmt::skip]
const CAMERAS: [([f32; 12], bool); 5] = [
	([0.0, 100.0, 30.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], false),
	([0.0, 100.0, 30.0, 0.877583, -0.479426, 0.0, 0.479426, 0.877583, 0.0, 0.0, 0.0, 1.0], false),
	([1.0, 122.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0], true),
	([1.0, 78.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0], true),
	([1.0, 122.0, 1.0, 0.825336, -0.564642, 0.0, 0.0, 0.0, 1.0, -0.564642, -0.825336, 0.0], true),
];

/// Camera, row and column of a square, and its corners in Studio's picture: the image's top left, top right, bottom right and bottom
/// left. The mean of three sessions, each within a pixel of it: 20 of the 166 squares whose four edges could be fitted. In others a session
/// lies up to 3.4 pixels from the mean.
#[rustfmt::skip]
const STUDIO: [(usize, usize, usize, [[f32; 2]; 4]); 20] = [
	(0, 0, 0, [[743.3, 854.0], [831.0, 854.0], [831.0, 940.9], [743.3, 940.9]]),
	(0, 2, 0, [[727.5, 620.6], [775.4, 547.1], [848.3, 594.5], [800.5, 667.8]]),
	(0, 4, 8, [[1941.2, 390.2], [1896.4, 267.0], [1951.1, 246.9], [1996.0, 370.3]]),
	(1, 0, 8, [[1713.6, 1101.5], [1801.4, 1101.5], [1759.5, 1178.1], [1671.7, 1178.1]]),
	(1, 1, 8, [[1746.7, 1007.6], [1840.9, 958.1], [1865.1, 1017.4], [1770.9, 1066.8]]),
	(1, 2, 8, [[1808.1, 896.7], [1891.3, 832.2], [1941.9, 874.2], [1858.8, 938.7]]),
	(1, 4, 1, [[1085.4, 208.8], [1099.6, 100.9], [1163.9, 83.5], [1149.8, 191.3]]),
	(2, 0, 7, [[1896.7, 141.9], [2025.8, 141.9], [1940.5, 202.3], [1828.1, 202.3]]),
	(2, 1, 6, [[1639.6, 368.5], [1768.4, 345.0], [1803.8, 373.4], [1684.8, 392.3]]),
	(2, 3, 5, [[1506.5, 786.4], [1586.5, 786.4], [1540.4, 748.9], [1477.2, 748.9]]),
	(2, 4, 8, [[2034.6, 927.3], [2109.8, 995.7], [2221.6, 1009.5], [2123.9, 936.6]]),
	(3, 0, 5, [[1458.4, 1013.9], [1570.5, 1013.9], [1600.9, 1074.7], [1472.1, 1074.7]]),
	(3, 1, 2, [[852.6, 842.5], [976.9, 823.7], [1013.7, 847.1], [878.2, 870.4]]),
	(3, 3, 4, [[1300.2, 466.8], [1363.4, 466.8], [1362.3, 428.7], [1282.1, 428.7]]),
	(3, 4, 1, [[647.0, 207.9], [719.6, 279.7], [804.8, 289.0], [752.9, 221.6]]),
	(4, 0, 4, [[1531.7, 199.4], [1659.4, 199.4], [1621.4, 252.5], [1510.2, 252.5]]),
	(4, 1, 2, [[1055.2, 163.3], [1126.5, 119.5], [1228.6, 171.0], [1155.9, 206.4]]),
	(4, 2, 7, [[1752.9, 882.2], [1877.1, 917.7], [1941.9, 892.9], [1819.7, 862.6]]),
	(4, 3, 6, [[1557.8, 982.5], [1638.3, 982.5], [1581.5, 904.0], [1517.8, 904.0]]),
	(4, 4, 6, [[1444.3, 1051.9], [1393.7, 1145.8], [1479.0, 1164.8], [1515.7, 1064.7]]),
];

/// The recorded squares, rows from the bottom up (`level`: from the back to the front): as made, Rotation 40, RotSpeed 3 with nearly all
/// of a Lifetime of 19 to go, Squash 0.7, and Rotation 110 with Squash -0.5.
fn squares(studio: &Studio, level: bool) -> Scene {
	let mut model = ModelBuilder::new("Squares");
	let still = |value: f32| NumberRange::new(value, value);
	for (row, (rotation, speed, squash)) in [(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (0.0, 3.0, 0.0), (0.0, 0.0, 0.7), (110.0, 0.0, -0.5)].into_iter().enumerate() {
		for column in 0..9 {
			let (x, across) = ((column as f32 - 4.0) * 5.0, (row as f32 - 2.0) * 5.0);
			let place = if level { Vec3::new(x, 100.0, across) } else { Vec3::new(x, 100.0 + across, 0.0) };
			let holder = model.part(&PartSpec { name: "Holder".into(), cframe: Affine3A::from_translation(place), transparency: 1.0, ..Default::default() });
			let anchor = model.child(holder, InstanceBuilder::new("Attachment"));
			model.child(
				anchor,
				InstanceBuilder::new("ParticleEmitter")
					.with_property("Texture", studio.flat("white", [255; 4]))
					.with_property("Orientation", Enum::from_u32(1))
					.with_property("Size", constant(1.5))
					.with_property("Squash", constant(squash))
					.with_property("Rotation", still(rotation))
					.with_property("RotSpeed", still(speed))
					.with_property("Lifetime", still(19.0))
					.with_property("Speed", still(0.0))
					.with_property("LightInfluence", 0.0f32)
					.with_property("Rate", 0.0f32),
			);
		}
	}
	let mut scene = lit(model, |_| ());
	scene.particles.iter_mut().for_each(|emitter| emitter.bursts = vec![(0.05, 1)]);
	scene
}

/// The camera nearly on its side, a leaning square's two axes point nearly the same way, and one of its corners is nearly 2 Sizes from its
/// middle, not √2 as a square's: the view shows that corner with the middle well beside it.
#[test]
fn a_leaning_square_shows_as_far_as_its_corner_reaches() {
	let studio = Studio::without_an_install("world-up-corner");
	let mut scene = squares(&studio, false);
	// one as made, Size 1.5 at (0, 90, 0)
	scene.particles = vec![scene.particles.swap_remove(4)];
	let (sin, cos) = 80f32.to_radians().sin_cos();
	// 60 studs off with a FieldOfView of 6 a square view reaches 3.14 studs either way: 5.8 less the corner's 2.98 is in it. A box that
	// reaches √2 Sizes along each axis comes 2.46 near, and its far side sees 0.11 more of the view: 5.72 is as far as that would show it
	let request = |aside: f32| {
		let eye = Vec3::new(0.0, 90.0, 60.0) - Vec3::new(cos, sin, 0.0) * aside;
		let components = [eye.x, eye.y, eye.z, cos, -sin, 0.0, sin, cos, 0.0, 0.0, 0.0, 1.0];
		ViewRequest { width: 512, height: 512, camera: CameraSpec::CFrame { components, fov: 6.0, near: None }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() }
	};
	let pictures = studio.renderer.render(&scene, &[request(5.8), request(6.3)]).unwrap().0;
	let lit = pictures.iter().map(|picture| picture.rgba.chunks_exact(4).filter(|pixel| pixel[0] > 128).count()).collect::<Vec<_>>();
	assert!(lit[0] > 30 && lit[1] == 0, "{lit:?} pixels of it");
}

/// Three emitters of 4,000 squares each, their middles well beside the view, that lean over all of it: the view thins them to what it draws
/// at most, as it does with squares that face it.
#[test]
fn leaning_squares_from_beside_the_view_are_thinned() {
	let studio = Studio::without_an_install("world-up-crowded");
	let mut scene = squares(&studio, false);
	scene.particles.truncate(3);
	for emitter in &mut scene.particles {
		emitter.cframe = Affine3A::from_translation(Vec3::new(1.228, 8.496, -6.0));
		emitter.size_keys = vec![(0.0, 5.0, 0.0), (1.0, 5.0, 0.0)];
		emitter.bursts = vec![(0.05, 4000)];
	}
	let components = [0.0, 0.0, 0.0, 0.28, -0.96, 0.0, 0.96, 0.28, 0.0, 0.0, 0.0, 1.0];
	let request = ViewRequest { width: 64, height: 64, camera: CameraSpec::CFrame { components, fov: 2.0, near: None }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let missing = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap().1.missing;
	assert!(missing.iter().any(|note| note.contains("cover the view 12000 times over; drawing 34.1 %")), "{missing:?}");
}

/// A square whose ZOffset leaves it at the near plane, 0.09999514 studs ahead with its depth's products and sums rounded one by one and
/// 0.10000277 as the shader rounds them: it fills the picture, and 12,000 of them are thinned to what a view draws at most. So does one 2^-21
/// studs before the eye with a ZOffset away from it, and in the eye it shows nothing.
#[test]
fn squares_a_zoffset_leaves_at_the_near_plane_are_thinned() {
	let studio = Studio::without_an_install("world-up-near");
	let mut scene = squares(&studio, false);
	scene.particles.truncate(3);
	for emitter in &mut scene.particles {
		emitter.cframe = Affine3A::from_translation(Vec3::new(17.999_992, 0.0, 82.5));
		emitter.size_keys = vec![(0.0, 2.5, 0.0), (1.0, 2.5, 0.0)];
		(emitter.rotation, emitter.z_offset) = ((0.0, 0.0), 4.900005);
	}
	let components = [21.0, 0.0, 86.5, 0.8, 0.0, 0.6, 0.0, 1.0, 0.0, -0.6, 0.0, 0.8];
	let request = ViewRequest { width: 64, height: 64, camera: CameraSpec::CFrame { components, fov: 30.0, near: None }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (pictures, notes) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	let lit = pictures[0].rgba.chunks_exact(4).filter(|pixel| pixel[0] > 128).count();
	assert!(lit == 64 * 64 && !notes.missing.iter().any(|note| note.contains("cover the view")), "{lit} pixels, {:?}", notes.missing);
	scene.particles.iter_mut().for_each(|emitter| emitter.bursts = vec![(0.05, 4000)]);
	let missing = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap().1.missing;
	assert!(missing.iter().any(|note| note.contains("cover the view 12000 times over; drawing 34.1 %")), "{missing:?}");

	let components = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
	let request = ViewRequest { camera: CameraSpec::CFrame { components, fov: 90.0, near: None }, ..request };
	for (ahead, pixels) in [(2f32.powi(-21), 64 * 64), (0.0, 0)] {
		for emitter in &mut scene.particles {
			(emitter.cframe, emitter.z_offset, emitter.size_keys) = (Affine3A::from_translation(Vec3::NEG_Z * ahead), -1.0, vec![(0.0, 0.125, 0.0), (1.0, 0.125, 0.0)]);
		}
		let (pictures, notes) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let lit = pictures[0].rgba.chunks_exact(4).filter(|pixel| pixel[0] > 128).count();
		let thinned = notes.missing.iter().any(|note| note.contains("cover the view 12000 times over; drawing 34.1 %"));
		assert!(lit == pixels && thinned == (pixels > 0), "{ahead} ahead: {lit} pixels, {:?}", notes.missing);
	}
}

/// A square of Size 1 standing upright 4 studs ahead of a camera that looks down by 45 degrees, its near plane at 10: with a ZOffset of about 4
/// its lower corners lie behind the eye and its upper ones less than a stud ahead, and the card draws the strip between them. So it does 0.2
/// studs ahead, where the lower corners are behind the eye without one, with a ZOffset that leaves the upper ones before the near plane. That
/// is so for each Orientation that lets it stand there, and not for one that faces the camera.
#[test]
fn a_zoffset_across_the_eye_leaves_a_strip_of_a_tilted_square() {
	let studio = Studio::without_an_install("world-up-strip");
	let mut scene = squares(&studio, false);
	scene.particles.truncate(1);
	let half = std::f32::consts::FRAC_1_SQRT_2;
	let components = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, half, half, 0.0, -half, half];
	let request = ViewRequest { width: 640, height: 360, camera: CameraSpec::CFrame { components, fov: 70.0, near: Some(10.0) }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let mut lit = |orientation: u32, ahead: f32, z_offset: f32| {
		let emitter = &mut scene.particles[0];
		emitter.cframe = Affine3A::from_translation(Vec3::new(0.0, -half, -half) * ahead);
		emitter.size_keys = vec![(0.0, 1.0, 0.0), (1.0, 1.0, 0.0)];
		// (moving just enough to have a direction: up for VelocityParallel, away for VelocityPerpendicular)
		(emitter.speed, emitter.emission_direction) = ((0.01, 0.01), if orientation == 3 { 5 } else { 1 });
		(emitter.orientation, emitter.z_offset) = (orientation, z_offset);
		studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap().0[0].rgba.chunks_exact(4).filter(|pixel| pixel[0] > 128).count()
	};
	// (of 230,400 pixels)
	for orientation in 1..4 {
		let strips = [3.5, 4.0, 4.5].map(|z_offset| lit(orientation, 4.0, z_offset));
		assert!(strips.iter().all(|strip| (100..800).contains(strip)), "Orientation {orientation}: {strips:?} pixels");
		let close = [-3.0, -4.0, -6.0].map(|z_offset| lit(orientation, 0.2, z_offset));
		assert!(close.iter().all(|strip| *strip > 50_000), "Orientation {orientation}, 0.2 studs ahead: {close:?} pixels");
		assert_eq!([0.0, 12.0].map(|z_offset| lit(orientation, 4.0, z_offset)), [0; 2], "Orientation {orientation}, before the near plane and behind the eye");
	}
	assert_eq!([lit(0, 4.0, 4.0), lit(0, 0.2, -4.0)], [0; 2], "one that faces the camera");
}

fn camera(components: [f32; 12]) -> CameraSpec {
	CameraSpec::CFrame { components, fov: 70.0, near: None }
}

/// All of them face the same way, wherever they are in the view: the image's right along the camera's right and its up along the world's
/// Y, which a rolled camera doesn't see at right angles, so that the squares lean. Each turned to the camera's place by itself, as
/// r-object had them, they had a corner 13 to 148 pixels off. A level camera rolled by 90 degrees sees them edge-on, and Studio shows it none.
#[test]
fn world_up_particles_lie_along_the_cameras_right() {
	let studio = Studio::without_an_install("world-up");
	let (width, height) = (VIEW.x as u32 / 2, VIEW.y as u32 / 2);
	let request = |components| ViewRequest { width, height, camera: camera(components), background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let rolled_by_90 = [0.0, 100.0, 30.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	let draw = |level: bool, cameras: Vec<[f32; 12]>| studio.renderer.render(&squares(&studio, level), &cameras.into_iter().map(request).collect::<Vec<_>>()).unwrap().0;
	let of = |level: bool| CAMERAS.into_iter().filter(move |camera| camera.1 == level).map(|camera| camera.0);
	let mut pictures = draw(false, of(false).chain([rolled_by_90]).collect());
	let side = pictures.pop().unwrap();
	assert!(side.rgba.chunks_exact(4).all(|pixel| pixel[0] < 10), "something shows to a camera rolled by 90 degrees");
	pictures.extend(draw(true, of(true).collect()));
	let mut wrong = Vec::new();
	for (view, row, column, corners) in STUDIO {
		let corners = corners.map(Vec2::from);
		let middle = corners.iter().sum::<Vec2>() / 4.0;
		for (index, &from) in corners.iter().enumerate() {
			let to = corners[(index + 1) % 4];
			let normal = (to - from).perp().normalize();
			let out = normal * (from - middle).dot(normal).signum();
			for share in [0.35, 0.5, 0.65] {
				// 4 of the recordings' pixels on either side of the edge (each of the points is so in all three sessions' pictures)
				for (side, lit) in [(-4.0, true), (4.0, false)] {
					let point = (from.lerp(to, share) + out * side) / 2.0;
					let red = pictures[view].rgba[(point.y as usize * width as usize + point.x as usize) * 4];
					if (red > 128) != lit {
						wrong.push(format!("camera {view}, row {row}, column {column}: {red} at {}, where Studio's is {}", point * 2.0, if lit { "white" } else { "black" }));
					}
				}
			}
		}
	}
	assert!(wrong.is_empty(), "{} points of {}:\n{}", wrong.len(), STUDIO.len() * 24, wrong.join("\n"));
}

/// The same corners in the quads as `particles::quads` makes them.
#[test]
fn world_up_quads_have_studios_corners() {
	let studio = Studio::without_an_install("world-up-quads");
	let scenes = [false, true].map(|level| squares(&studio, level));
	for (view, row, column, corners) in STUDIO {
		let (components, level) = CAMERAS[view];
		let seen = camera(components).place(None, VIEW.x as u32, VIEW.y as u32);
		let emitter = &scenes[usize::from(level)].particles[row * 9 + column];
		let mut quad = Vec::new();
		quads(emitter, &simulate(emitter), &seen, 1.0, None, &mut quad);
		assert_eq!(quad.len(), 6, "camera {view}, row {row}, column {column}: one particle");
		// (top left, bottom left, bottom right, top left, bottom right, top right)
		for (vertex, corner) in [0, 5, 2, 1].into_iter().zip(corners) {
			let clip = seen.view_projection(VIEW.x / VIEW.y) * Vec3::from(quad[vertex].position).extend(1.0);
			let point = (Vec2::new(clip.x, -clip.y) / clip.w + 1.0) / 2.0 * VIEW;
			assert!(point.distance(corner.into()) < 4.0, "camera {view}, row {row}, column {column}: a corner at {point}, Studio's at {corner:?}");
		}
	}
}
