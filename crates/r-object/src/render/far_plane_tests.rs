//! A client's far plane at 100,000 studs (camera.rs `CLIENT_FAR`): which of two faces in one plane shows at each pixel, and what is that far off.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

const SMOOTH_PLASTIC: u32 = 272;

fn plate(model: &mut ModelBuilder, name: &str, at: Vec3, size: Vec3, color: [u8; 3]) {
	model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color, material: SMOOTH_PLASTIC, cast_shadow: false, ..Default::default() });
}

/// How bright each pixel (red, 0 to 255) of a model is from `camera` under Ambient alone
fn drawn(name: &str, model: ModelBuilder, camera: CameraSpec, (width, height): (u32, u32)) -> Vec<f32> {
	let state = super::fixture_state::FixtureState::new(name);
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let env = &mut scene.environment;
	(env.ambient, env.outdoor_ambient, env.brightness, env.environment_diffuse_scale, env.environment_specular_scale, env.global_shadows) = (Vec3::splat(0.7), Vec3::ZERO, 0.0, 0.0, 0.0, false);
	let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	images.into_iter().next().unwrap().rgba.chunks_exact(4).map(|pixel| pixel[0] as f32).collect()
}

/// Nine rows of the scene board's coplanar/plate-flush-top as a client draws them (studio-automation, sim-53d9d2c, two takes alike), from x 232 of a
/// 644 x 404 view on: (row, runs of (how many of a pixel's four samples show the plate, pixels)).
const FLUSH_PLATE: [(usize, &[(usize, usize)]); 9] = [
	(112, &[(1, 16), (0, 164)]),
	(126, &[(0, 4), (1, 12), (2, 2), (1, 2), (2, 2), (1, 26), (0, 132)]),
	(140, &[(0, 24), (1, 68), (0, 88)]),
	(154, &[(1, 40), (2, 40), (1, 44), (0, 56)]),
	(172, &[(2, 64), (3, 28), (2, 24), (1, 64)]),
	(186, &[(2, 16), (3, 16), (2, 43), (3, 11), (2, 2), (4, 2), (3, 2), (4, 2), (3, 2), (4, 2), (3, 2), (4, 2), (3, 22), (2, 44), (1, 12)]),
	(200, &[(2, 36), (3, 40), (2, 12), (3, 16), (2, 8), (3, 56), (2, 12)]),
	(214, &[(3, 52), (4, 32), (3, 18), (4, 14), (3, 20), (4, 24), (3, 20)]),
	(228, &[(2, 4), (3, 68), (4, 88), (3, 4), (4, 16)]),
];

/// A plate let flush into a floor shows through it in the pixels, and in as many of their four samples, where a client shows it: the depths of
/// the two faces differ by their 32 bits' rounding alone. Before, with no far plane, 1,163 of these 1,620 pixels showed another share of it.
#[test]
fn a_plate_flush_in_a_floor_shows_in_the_pixels_recorded() {
	const WIDTH: u32 = 644;
	let mut model = ModelBuilder::new("Flush");
	plate(&mut model, "Floor", Vec3::new(0.0, -0.5, 0.0), Vec3::new(64.0, 1.0, 64.0), [0; 3]);
	plate(&mut model, "Plate", Vec3::new(0.0, -0.1, 0.0), Vec3::new(6.0, 0.2, 6.0), [255; 3]);
	let light = drawn("flush-plate", model, CameraSpec::LookAt { eye: [0.01, 12.0, 2.0], target: [0.0; 3], fov: 55.246_2 }, (WIDTH, 404));
	// (the software renderer gives both faces one depth, so the one drawn later, the floor, shows whole: which of two faces in one plane shows is a card's rounding)
	if crate::render::test_gpu().adapter_info.device_type == wgpu::DeviceType::Cpu {
		let mut levels = std::collections::BTreeMap::new();
		(104..236).flat_map(|row| (232..412).map(move |x| row * WIDTH as usize + x)).for_each(|pixel| *levels.entry(light[pixel] as u8).or_insert(0) += 1);
		assert!(levels.len() == 1, "pixels of the two faces by their level: {levels:?}");
		return;
	}
	// the brightness of each share of the plate, the middle of the pixels that should show it; a pixel of another share lies far from it
	let wanted = || FLUSH_PLATE.iter().flat_map(|(row, runs)| runs.iter().flat_map(|(share, count)| std::iter::repeat_n(*share, *count)).enumerate().map(move |(x, share)| (share, row * WIDTH as usize + 232 + x)));
	let of_share: [f32; 5] = std::array::from_fn(|share| {
		let mut levels: Vec<f32> = wanted().filter(|(wanted, _)| *wanted == share).map(|(_, pixel)| light[pixel]).collect();
		levels.sort_by(f32::total_cmp);
		levels[levels.len() / 2]
	});
	assert!(of_share.windows(2).all(|pair| pair[1] > pair[0] + 10.0), "the plate brightens with its share: {of_share:?}");
	let wrong = wanted().filter(|(share, pixel)| (light[*pixel] - of_share[*share]).abs() > 5.0).count();
	assert!(wrong <= 16, "{wrong} of 1,620 pixels show another share of the plate than recorded");
}

/// Eight rows of the scene board's camera/far-y-1000000 as a client draws them (studio-automation, sim-53d9d2c, two takes alike): (row of a 644 x 404
/// view, the first and the last pixel in which the plate shows).
const HIGH_PLATE: [(usize, usize, usize); 8] = [(276, 274, 330), (284, 263, 323), (292, 251, 311), (300, 240, 299), (308, 228, 286), (316, 217, 274), (324, 205, 261), (332, 210, 249)];

/// A plate 0.05 studs thick on a floor a million studs up: both tops round to one height, and the rounding of the corners' clip positions leaves the
/// strip of the plate that a client shows (common.wgsl `clip_position`). Summed with two roundings a term, another strip showed, 75 pixels to the left.
#[test]
fn a_plate_a_million_studs_up_shows_in_the_strip_recorded() {
	const WIDTH: usize = 644;
	let mut model = ModelBuilder::new("High");
	plate(&mut model, "Floor", Vec3::new(0.0, 999_999.5, 0.0), Vec3::new(64.0, 1.0, 64.0), [0; 3]);
	plate(&mut model, "Plate", Vec3::new(0.0, 1_000_000.025, 3.0), Vec3::new(3.0, 0.05, 3.0), [255; 3]);
	let light = drawn("high-plate", model, CameraSpec::LookAt { eye: [6.0, 1_000_004.0, 8.0], target: [0.0, 1_000_001.2, 0.0], fov: 55.246_2 }, (WIDTH as u32, 404));
	// (the two pixels at either end of the strip hold a part of it)
	let wrong = |(row, first, last): (usize, usize, usize)| {
		let shows = |x: usize| light[row * WIDTH + x] > 60.0;
		(first + 2..=last - 2).filter(|x| !shows(*x)).count() + (120..first - 1).chain(last + 2..345).filter(|x| shows(*x)).count()
	};
	let wrong = HIGH_PLATE.map(wrong);
	assert!(wrong.iter().sum::<usize>() <= 8, "{wrong:?} pixels of the rows show the other face than recorded");
}

/// The far plane is a client's camera's alone, and depth turns back into distance with it: a buffer's depth is 1 at the near plane and 0 at the
/// far one, and [`Camera::nearness`] is near over distance for either kind of camera.
#[test]
fn a_clients_camera_ends_at_its_far_plane() {
	let client = CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 200, 100);
	let own = CameraSpec::CFrame { components: client.cframe_components(), fov: 70.0, near: Some(0.012) }.place(None, 200, 100);
	assert_eq!((client.far(), own.far()), (Some(camera::CLIENT_FAR), None));
	for camera in [client, own] {
		let stored = |distance: f32| {
			let clip = camera.view_projection(2.0) * Vec3::new(0.0, 0.0, -distance).extend(1.0);
			clip.z / clip.w
		};
		assert!((stored(camera.near) - 1.0).abs() < 1e-5);
		for distance in [1.0f32, 40.0, 700.0, 20_000.0] {
			let near = camera.nearness(vec![stored(distance), 0.0]);
			assert!((camera.near / near[0] / distance - 1.0).abs() < 2e-3, "{distance} studs read back as {}", camera.near / near[0]);
			assert_eq!(near[1], 0.0, "nothing drawn stays nothing");
		}
	}
	let clip = client.view_projection(2.0) * Vec3::new(0.0, 0.0, -100_010.0).extend(1.0);
	assert!(clip.z < 0.0, "past the far plane a point is clipped");
	// an orbit frames a model of any size, and so does the camera its view is written out as
	for distance in [2.0, 50.0, 1_000.0, 2_000_000.0] {
		let orbit = CameraSpec::Orbit { yaw: 0.0, pitch: 0.0, distance: Some(distance), padding: 0.08, target: None, fov: 70.0 }.place(None, 200, 100);
		assert_eq!((orbit.far(), orbit.spec().place(None, 200, 100).far()), (None, None), "{distance} studs off");
	}
}

/// An orbit draws a model whichever its size: two blocks 120,000 studs apart, 90,000 and 210,000 studs from the camera, both show. A client's far
/// plane would leave the second out, and did while an orbit from more than 50 studs off passed for a client's camera.
#[test]
fn an_orbit_draws_what_lies_past_a_clients_far_plane() {
	const SIDE: u32 = 96;
	let mut model = ModelBuilder::new("Wide");
	let blocks = [Vec3::new(-400.0, 0.0, 60_000.0), Vec3::new(400.0, 0.0, -60_000.0)];
	for (name, at) in ["One", "Other"].into_iter().zip(blocks) {
		plate(&mut model, name, at, Vec3::splat(600.0), [255; 3]);
	}
	let orbit = CameraSpec::Orbit { yaw: 0.0, pitch: 0.0, distance: Some(150_000.0), padding: 0.08, target: Some([0.0; 3]), fov: 1.0 };
	let clip = orbit.place(None, SIDE, SIDE).view_projection(1.0);
	let light = drawn("wide-orbit", model, orbit, (SIDE, SIDE));
	for at in blocks {
		let on = clip.project_point3(at);
		let (x, y) = (((on.x * 0.5 + 0.5) * SIDE as f32) as usize, ((0.5 - on.y * 0.5) * SIDE as f32) as usize);
		assert!(light[y * SIDE as usize + x] > 60.0, "the block at {at} shows at ({x}, {y})");
	}
	assert!(light[SIDE as usize * 4 + 4] < 5.0, "beside them there is nothing");
}
