//! Rules of surfaces as a Roblox client draws them, on scenes built here: how far a
//! texture's footprint on a tilted surface is read (notes/materials.md "Texture footprints"), what the ambient
//! occlusion is on (notes/render.md "Ambient occlusion"), how large a classic head is ("Parts") and how opaque a
//! ForceField is ("ForceField"). Held to recordings maintainers made with our own automation tool (studio-automation) of a
//! Roblox Studio 0.751.0.7511587 client at identity 2 and graphics quality level 21, each scene as its test builds it, 320 x
//! 180 under an Ambient of 0.5 alone; two takes in fresh sessions that agree within 1 of 255 at every pixel
//! (automation/rules/surface, 2026-12-19-mxu8bkhj and 2026-12-19-mxu8d64b).

use super::fixture_state::{FixtureState, file_uri};
use super::recorded_scenes::Shot;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Content, ContentId, Enum, Vector3};

// SpecialMeshes of the install's own square mesh under its grid16.png, a grid of thin lines: 1 to 2 texels a pixel facing the eye, and 0.7
// tilted by 70 degrees. Two recordings of our own automation tool (studio-automation), a number the mean of both
static MESH_OWN_LEVELS: Shot = Shot::installed("doc-mesh-own-levels", [0.0, 50.0, 40.0], [0.0, 50.0, 0.0], 30.0);

struct Rules {
	renderer: Renderer,
	state: FixtureState,
}

impl Rules {
	fn new(name: &str) -> Self {
		let state = FixtureState::new(name);
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	fn file(&self, name: &str, bytes: &[u8]) -> String {
		let path = self.state.path().join(name);
		std::fs::write(&path, bytes).unwrap();
		file_uri(&path)
	}

	/// `model` under Ambient alone, from `eye` towards `target`: its 320 x 180 picture's red channel.
	fn flat(&self, model: ModelBuilder, eye: [f32; 3], target: [f32; 3], fov: f32) -> Vec<u8> {
		self.flat_at(0.0, model, eye, target, fov)
	}

	/// [`Rules::flat`], `seconds` into play.
	fn flat_at(&self, seconds: f32, model: ModelBuilder, eye: [f32; 3], target: [f32; 3], fov: f32) -> Vec<u8> {
		self.flat_under(0.5, seconds, crate::scene::extract::extract(&model.into_document()), eye, target, fov)
	}

	/// [`Rules::flat_at`] under another Ambient than 0.5.
	fn flat_under(&self, ambient: f32, seconds: f32, mut scene: Scene, eye: [f32; 3], target: [f32; 3], fov: f32) -> Vec<u8> {
		scene.time = seconds;
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::splat(ambient), Vec3::ZERO, 0.0);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
		environment.global_shadows = false;
		self.red(&scene, (320, 180), CameraSpec::LookAt { eye, target, fov })
	}

	/// The red channel of `scene` as it is, `width` x `height` from `camera`.
	fn red(&self, scene: &Scene, (width, height): (u32, u32), camera: CameraSpec) -> Vec<u8> {
		let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, stats) = self.renderer.render(scene, std::slice::from_ref(&request)).unwrap();
		assert!(stats.missing.iter().all(|reason| reason.contains("rbxasset://")), "missing {:?}", stats.missing);
		images[0].rgba.iter().step_by(4).copied().collect()
	}

	/// A picture of a cube of `color` and `material`, with `variant` under a MaterialVariant on that material whose only map is `normal_map`.
	fn variant_cube(&self, color: [u8; 3], material: u32, variant: bool, normal_map: Option<&str>) -> Vec<u8> {
		let mut model = ModelBuilder::new("Variant");
		model.part(&PartSpec { name: "Cube".into(), size: Vec3::splat(3.0), color, material, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		if variant {
			Arc::make_mut(&mut scene.parts[0]).material_variant = "V".into();
			scene.materials.variants.push(crate::scene::MaterialVariant {
				name: "V".into(),
				base_material: material,
				color_map: None,
				normal_map: normal_map.map(str::to_string),
				metalness_map: None,
				roughness_map: None,
				emissive_mask: None,
				texture_pack: None,
				studs_per_tile: 10.0,
				pattern: 0,
				alpha_mode: 3,
				emissive_strength: 1.0,
				emissive_tint: Vec3::ONE,
			});
		}
		let request = ViewRequest { width: 160, height: 90, camera: CameraSpec::LookAt { eye: [3.2, 3.0, 4.2], target: [0.0, 0.0, 0.0], fov: 50.0 }, background: Background::Color([0.4, 0.6, 0.8]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images[0].rgba.clone()
	}
}

fn at(picture: &[u8], x: usize, y: usize) -> i32 {
	picture[y * 320 + x] as i32
}

/// An uncompressed DDS file, 128 texels a side, level 0 white and every other level black.
fn white_then_black() -> Vec<u8> {
	let mut bytes = b"DDS ".to_vec();
	let mut word = |value: u32| bytes.extend_from_slice(&value.to_le_bytes());
	[124, 0x2_100f, 128, 128, 512, 0, 8].into_iter().for_each(&mut word);
	(0..11).for_each(|_| word(0));
	[32, 0x41, 0, 32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000].into_iter().for_each(&mut word);
	[0x40_1008, 0, 0, 0, 0].into_iter().for_each(&mut word);
	for level in 0..8 {
		let side = 128usize >> level;
		let texel = if level == 0 { [255u8; 4] } else { [0, 0, 0, 255] };
		bytes.extend(std::iter::repeat_n(texel, side * side).flatten());
	}
	bytes
}

/// The occlusion darkens a wall beside a block standing before it and leaves the block's own face alone: in the client the
/// wall 3 pixels past the block's edge reads 106 of 255 against 131 far from it, and the block 131 at its edge as in its
/// middle (view ao-step, red channel).
#[test]
fn the_occlusion_keeps_to_its_own_side_of_a_step() {
	let rules = Rules::new("step");
	// a wall facing the eye and a block standing 1.5 studs before it: the wall's pixels beside the block
	let bare = {
		let mut model = ModelBuilder::new("Wall");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 4.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [255; 3], ..Default::default() });
		model.part(&PartSpec { name: "Block".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 2.0)), size: Vec3::new(3.0, 3.0, 1.0), color: [255; 3], ..Default::default() });
		rules.flat(model, [0.0, 0.0, -12.0], [0.0; 3], 50.0)
	};
	// the block's edge: 1.5 studs of 180 / (2 tan 25) / 13.5 pixels from the middle
	let edge = 160 + (1.5 * 180.0 / (2.0 * 25f32.to_radians().tan()) / 13.5f32).ceil() as usize;
	let (near, far) = (edge + 3, 300);
	assert!(at(&bare, near, 90) < at(&bare, far, 90) - 10, "the wall darkens beside the block: {} against {}", at(&bare, near, 90), at(&bare, far, 90));
	// the last pass takes each side's own results: the block is as bright at its edge as in its middle
	assert!((at(&bare, edge - 4, 90) - at(&bare, 160, 90)).abs() <= 1, "the block's own face takes none: {} against {}", at(&bare, edge - 4, 90), at(&bare, 160, 90));
}

/// The red levels (644 x 404) of a floor and a wall, its front `wall` studs off, from `up` studs over the floor, turned `yaw` to the left
/// and `pitch` down (degrees), under a white Ambient alone: the open floor reads 160.
fn turned_wall(rules: &Rules, wall: f32, up: f32, yaw: f32, pitch: f32) -> Vec<u8> {
	let mut model = ModelBuilder::new("Turned");
	let mut part = |name: &str, at: Vec3, size: Vec3| {
		model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color: [153; 3], cast_shadow: false, ..Default::default() });
	};
	part("Floor", Vec3::new(0.0, -1.0, 0.0), Vec3::new(400.0, 2.0, 400.0));
	part("Wall", Vec3::new(0.0, 60.0, -wall - 1.0), Vec3::new(400.0, 200.0, 2.0));
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = crate::scene::Environment { ambient: Vec3::ONE, outdoor_ambient: Vec3::ONE, brightness: 0.0, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
	let ((sin, cos), (down, level)) = (yaw.to_radians().sin_cos(), pitch.to_radians().sin_cos());
	let eye = Vec3::new(0.0, up, 0.0);
	let target = eye + 20.0 * Vec3::new(-sin * level, -down, -cos * level);
	rules.red(&scene, (644, 404), CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov: 40.0 })
}

/// A wall that runs away towards the picture's left or top edge darkens along it: the occlusion's samples past those edges stay where
/// they are, at the outermost pixel's depth, and so lie before the wall. Roblox's levels, 160 on the open wall (the simulator's
/// recordings crease1 of 2026-12-24, wall6-yaw30 and high-yaw40, white Ambient alone): medians over 64 rows and 40 columns. They
/// were 160 all along the left edge, and up to 7 too light along the top one, with the samples held inside the picture.
#[test]
fn a_wall_running_away_darkens_along_the_left_and_top_edge_of_the_picture() {
	let rules = Rules::new("picture-edge");
	let width = 644usize;
	let median = |mut levels: Vec<u8>| {
		levels.sort_unstable();
		levels[levels.len() / 2] as i32
	};
	let left = turned_wall(&rules, 6.0, 3.0, 30.0, 20.0);
	for (x, roblox) in [(0, 151), (4, 154), (8, 157), (12, 159), (40, 160)] {
		let ours = median((60..124).map(|y| left[y * width + x]).collect());
		assert!((ours - roblox).abs() <= 2, "{x} pixels from the left edge: {ours}, Roblox {roblox}");
	}
	let top = turned_wall(&rules, 12.0, 10.0, 40.0, 40.0);
	for (y, roblox) in [(0, 142), (4, 144), (6, 147), (8, 149), (12, 153)] {
		let ours = median((24..64).map(|x| top[y * width + x]).collect());
		assert!((ours - roblox).abs() <= 2, "{y} pixels from the top edge: {ours}, Roblox {roblox}");
	}
}

/// Where two surfaces meet along a line that is turned in the picture, the pixels beside it take the direction of their own surface: the
/// steps go along the two diagonals, each to its nearer neighbour in depth (ao.wgsl `direction`). Roblox's levels, 160 on the open floor
/// (the simulator's recording crease1 of 2026-12-24, view high-yaw40, white Ambient alone), across the wall's foot. With a corner of
/// neighbours beside and above the pixels before the foot were up to 6 too dark.
#[test]
fn a_turned_walls_foot_is_shaded_as_recorded() {
	let rules = Rules::new("turned-foot");
	let picture = turned_wall(&rules, 12.0, 10.0, 40.0, 40.0);
	// (row, column, one row and column further)
	let strips: [(usize, usize, usize, [i32; 16]); 4] = [
		(29, 88, 1, [141, 140, 139, 139, 137, 137, 136, 136, 134, 134, 133, 131, 130, 129, 127, 130]),
		(39, 113, 1, [139, 137, 136, 136, 134, 134, 132, 132, 130, 130, 129, 127, 127, 124, 128, 127]),
		(43, 140, 644, [130, 130, 129, 129, 130, 136, 133, 138, 137, 142, 140, 145, 143, 147, 147, 151]),
		(64, 185, 644, [128, 124, 125, 125, 130, 130, 136, 133, 138, 138, 142, 142, 146, 146, 148, 148]),
	];
	for (row, column, step, roblox) in strips {
		let ours: Vec<i32> = (0..roblox.len()).map(|i| picture[row * 644 + column + i * step] as i32).collect();
		assert!(ours.iter().zip(&roblox).all(|(ours, roblox)| (ours - roblox).abs() <= 3), "from row {row}, column {column}: {ours:?}, Roblox {roblox:?}");
	}
}

/// Of equally far pixels among a half-resolution pixel's 2 x 2 the direction is read round the first in a gather's order (lower left, lower
/// right, upper right, upper left). On a level floor the two of a row are equally far and the upper row is the farther, so the right one
/// counts there. 48 pixels along six steps turned by 25 degrees (the simulator's recording crease1 of 2026-12-24, view stairs, white
/// Ambient alone), spread evenly over the 1,495 whose level that decides: Roblox's mean is 140.2, and with the direction read round the
/// first pixel ours was 139.3.
#[test]
fn of_equally_far_pixels_in_the_upper_row_the_right_one_gives_the_direction() {
	let rules = Rules::new("equally-far");
	let mut model = ModelBuilder::new("Turned");
	let mut part = |at: Vec3, turn: f32, size: Vec3| {
		let cframe = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(turn.to_radians()), at);
		model.part(&PartSpec { name: "Part".into(), cframe, size, color: [153; 3], cast_shadow: false, ..Default::default() });
	};
	part(Vec3::new(0.0, -1.0, 0.0), 0.0, Vec3::new(400.0, 2.0, 400.0));
	for step in 1..=6 {
		let step = step as f32;
		part(Vec3::new(0.0, step / 2.0, -11.0 - step), 25.0, Vec3::new(40.0, step, 1.0));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = crate::scene::Environment { ambient: Vec3::ONE, outdoor_ambient: Vec3::ONE, brightness: 0.0, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
	let (down, level) = 15f32.to_radians().sin_cos();
	let eye = Vec3::new(0.0, 6.0, 0.0);
	let target = eye + 20.0 * Vec3::new(0.0, -down, -level);
	let picture = rules.red(&scene, (644, 404), CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov: 40.0 });
	// (row, column)
	let pixels: [(usize, usize); 48] = [
		(81, 506), (87, 372), (89, 442), (92, 374), (94, 243), (96, 117), (98, 44), (104, 47), (156, 563), (164, 482),
		(174, 302), (181, 314), (190, 166), (194, 530), (196, 543), (198, 555), (202, 65), (210, 439), (232, 288), (238, 586),
		(244, 543), (253, 496), (262, 468), (268, 83), (273, 366), (279, 361), (288, 277), (293, 279), (296, 251), (299, 429),
		(304, 229), (307, 404), (311, 410), (314, 374), (318, 149), (321, 367), (325, 313), (328, 79), (329, 322), (332, 287),
		(335, 277), (338, 269), (342, 239), (346, 226), (349, 201), (351, 222), (355, 183), (359, 175),
	];
	let mean = pixels.iter().map(|&(row, column)| picture[row * 644 + column] as f32).sum::<f32>() / 48.0;
	assert!((mean - 140.2).abs() <= 0.5, "the mean of the 48 pixels: {mean}, Roblox 140.2");
}

/// The other half of the rule above: where a ball hangs over the floor the upper row shows the ball, the floor's two pixels are the lower
/// row, and the left one counts. The parts of the scene board's camera/far-x-1000 at the origin, in one grey under white Ambient alone. The
/// nine pixels at the ball's foot that this decides by 3.5 % of their shade or more: Roblox's level here is 110.5 on average, to about half
/// a level (160 on the open floor); round the right one it was 120.0 with the shade of 2026-12-26.
///
/// The 110.5 is read from Roblox's pictures of that scene, far-xz-1000 and far-y-1000 at these pixels, against ours of 2026-12-29 by two
/// shades: one gives 111.4 here and is 1.6, 0.0 and 0.2 of 255 lighter there on average in green, the other 112.1 and 2.1, 0.4 and 0.7. A level
/// there is about 1.5 here, by the step between the two. Still open: one pixel of far-x-1000 (row 249, column 327) is 11 of 255 lighter than
/// Roblox's, the other eight 1 at most. Before that the three scenes were taken to leave 0.474, 0.506 and 0.511 of the flat and the sky's light,
/// from ours drawn with the shade of 2026-12-27 and with none: 104.7, 109.4 and 110.1 here, 108.1 on average. Why that is too low isn't known.
#[test]
fn of_equally_far_pixels_in_the_lower_row_the_left_one_gives_the_direction() {
	let rules = Rules::new("equally-far-foot");
	let mut model = ModelBuilder::new("Foot");
	let mut part = |shape: u32, at: Vec3, turn: f32, size: Vec3| {
		let cframe = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(turn.to_radians()), at);
		model.part(&PartSpec { name: "Part".into(), shape: Some(shape), cframe, size, color: [153; 3], cast_shadow: false, ..Default::default() });
	};
	const BALL: u32 = 0;
	const BLOCK: u32 = 1;
	part(BLOCK, Vec3::new(0.0, -0.5, 0.0), 0.0, Vec3::new(64.0, 1.0, 64.0));
	part(BLOCK, Vec3::new(-2.0, 1.5, 0.0), 20.0, Vec3::new(2.0, 3.0, 2.0));
	part(BALL, Vec3::new(1.5, 1.0, 1.0), 0.0, Vec3::splat(2.0));
	part(BLOCK, Vec3::new(0.5, 2.0, -1.0), 0.0, Vec3::new(0.1, 4.0, 0.1));
	part(BLOCK, Vec3::new(0.0, 0.025, 3.0), 0.0, Vec3::new(3.0, 0.05, 3.0));
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = crate::scene::Environment { ambient: Vec3::ONE, outdoor_ambient: Vec3::ONE, brightness: 0.0, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
	let picture = rules.red(&scene, (640, 360), CameraSpec::LookAt { eye: [6.0, 4.0, 8.0], target: [0.0, 1.2, 0.0], fov: 50.0 });
	// (row, column)
	let pixels: [(usize, usize); 9] = [(246, 325), (247, 325), (247, 326), (248, 325), (248, 326), (248, 327), (248, 328), (249, 326), (249, 327)];
	let mean = pixels.iter().map(|&(row, column)| picture[row * 640 + column] as f32).sum::<f32>() / 9.0;
	assert!((mean - 110.5).abs() <= 2.5, "the mean of the nine pixels: {mean}, Roblox 110.5");
}

/// No dark spots along the foot of a face that runs steeply through the picture: both steps of a surface's direction stay on the
/// pixel's own surface. Roblox's levels, 160 on the open floor (the simulator's recording crease1 of 2026-12-24, view box, white Ambient
/// alone): of the 702 pixels within 6 rows of the block's left foot the darkest fiftieth reads 127 at most, the median 133. The darkest
/// fiftieth read 122 with the shorter step of each way by itself.
#[test]
fn the_foot_of_a_slanted_face_has_no_dark_spots() {
	let rules = Rules::new("slanted-foot");
	let mut model = ModelBuilder::new("Turned");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -1.0, 0.0)), size: Vec3::new(400.0, 2.0, 400.0), color: [153; 3], cast_shadow: false, ..Default::default() });
	let block = Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(30f32.to_radians()), Vec3::new(0.0, 2.0, -14.0));
	model.part(&PartSpec { name: "Block".into(), cframe: block, size: Vec3::splat(4.0), color: [153; 3], cast_shadow: false, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	scene.environment = crate::scene::Environment { ambient: Vec3::ONE, outdoor_ambient: Vec3::ONE, brightness: 0.0, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
	let (down, level) = 18f32.to_radians().sin_cos();
	let eye = Vec3::new(0.0, 6.0, 0.0);
	let target = eye + 20.0 * Vec3::new(0.0, -down, -level);
	let picture = rules.red(&scene, (644, 404), CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov: 40.0 });
	// the foot runs from row 241 in column 226 to row 289 in column 279
	let mut levels: Vec<i32> = (226..280usize).flat_map(|x| (0..13).map(move |row| (x, 235 + (x - 226) * 48 / 53 + row))).map(|(x, y)| picture[y * 644 + x] as i32).collect();
	levels.sort_unstable();
	let (dark, median) = (levels[levels.len() / 50], levels[levels.len() / 2]);
	assert!((126..=128).contains(&dark), "the darkest fiftieth along the foot: {dark}, Roblox 127");
	assert!((median - 133).abs() <= 2, "the median along the foot: {median}, Roblox 133");
}

/// Against black, both centre lines of the white head have 78 pixels above 20 in red. Two fresh client sessions
/// with our automation tool (studio-automation, 2026-12-22, Studio 0.751.0.7511587, identity 2, level 21) agree at
/// every pixel. The size check below also holds the projection of the scaled mesh to the same bounds.
#[test]
fn a_classic_head_is_0_8_of_its_mesh() {
	let rules = Rules::new("heads");
	let mut model = ModelBuilder::new("Head");
	let part = model.part(&PartSpec { name: "Head".into(), size: Vec3::new(2.0, 1.0, 1.0), color: [255; 3], ..Default::default() });
	model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(0)).with_property("Scale", Vector3::new(1.25, 1.25, 1.25)));
	let picture = rules.flat(model, [0.0, 0.0, -20.0], [0.0; 3], 8.0);
	let lit = |x: usize, y: usize| at(&picture, x, y) > 20;
	let (across, tall) = ((0..320).filter(|&x| lit(x, 90)).count() as f32, (0..180).filter(|&y| lit(160, y)).count() as f32);
	assert!((across - 78.0).abs() <= 1.5, "{across} pixels across, the client shows 78");
	assert!((tall - 78.0).abs() <= 2.5, "{tall} pixels tall, the client shows 78");
	// 1.25 studs of the mesh's 1.198 and 1.202 at 0.8, at the silhouette's distance (the middle across; the front rim tall)
	let stud = |distance: f32| 180.0 / (2.0 * 4f32.to_radians().tan() * distance);
	assert!((across - 1.1975 * stud(20.0)).abs() <= 1.5, "{across} pixels across, {} expected", 1.1975 * stud(20.0));
	assert!((tall - 1.2025 * stud(19.5)).abs() <= 2.5, "{tall} pixels tall, {} expected", 1.2025 * stud(19.5));
}

/// A Texture on a classic head tiles by the head as it is drawn, 0.8 of its part, and by StudsPerTileU only along X, StudsPerTileV only
/// along Y: over 1.6 studs of a 2-stud head, 0.5-stud tiles end twice across its front and three times down it, once across on the Right
/// and Left faces and once down on the Top and Bottom ones, whose tiles are a stud there (our automation tool, studio-automation
/// ro-issues-1223/heads head-2-2-2, two takes in fresh sessions).
#[test]
fn a_heads_texture_tiles_by_the_drawn_head_along_its_faces_own_axes() {
	let rules = Rules::new("head-tiles");
	let ramp = |name: &str, down: bool| {
		let path = rules.state.path().join(name);
		let rgba: Vec<u8> = (0..64u32 * 64).flat_map(|index| [(if down { index / 64 } else { index % 64 } * 4) as u8, 0, 0, 255]).collect();
		crate::output::write_png(&path, 64, 64, &rgba, false).unwrap();
		file_uri(&path)
	};
	let images = [ramp("across.png", false), ramp("down.png", true)];
	let installed = super::fixture_state::compare_installed(&rules.renderer.assets, "avatar/heads/head.mesh", "the recorded Decal edge");
	// the tiles' ends along the picture's middle row or column, inside the silhouette's rim
	let ends = |face: u32, down: bool, tiled: bool| {
		let mut model = ModelBuilder::new("Head");
		let part = model.part(&PartSpec { name: "Head".into(), size: Vec3::splat(2.0), color: [0; 3], ..Default::default() });
		model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(0)));
		let mut texture = InstanceBuilder::new(if tiled { "Texture" } else { "Decal" }).with_property("Texture", ContentId::from(images[down as usize].as_str())).with_property("Face", Enum::from_u32(face));
		if tiled {
			texture = texture.with_property("StudsPerTileU", 0.5f32).with_property("StudsPerTileV", 0.5f32);
		}
		model.child(part, texture);
		let picture = rules.flat(model, [0.0, 0.0, -20.0], [0.0; 3], 6.0);
		// (0.8 x 1.198 x 2 studs across at 180 / (2 x tan(3 degrees) x 20) pixels a stud)
		let reach = (0.94 * 0.958 * 180.0 / (2.0 * 3f32.to_radians().tan() * 20.0)) as usize;
		let line: Vec<i32> = (0..=2 * reach).map(|step| if down { at(&picture, 160, 90 - reach + step) } else { at(&picture, 160 - reach + step, 90) }).collect();
		// Our head wraps the image across the whole front half. Inside the rim the ramp must still rise, with no seam.
		if !tiled && !installed {
			assert!(line[2 * reach] - line[0] > 90, "the Decal ramp should span the front on face {face}: {line:?}");
		}
		let (mut count, mut from) = (0, 0);
		while from + 3 < line.len() {
			let end = (line[from + 3] - line[from]).abs() > 45;
			count += end as i32;
			from += if end { 6 } else { 1 };
		}
		count
	};
	for (face, across, down) in [(5, 2, 3), (2, 2, 3), (0, 1, 3), (3, 1, 3), (1, 2, 1), (4, 2, 1)] {
		assert_eq!((ends(face, false, true), ends(face, true, true)), (across, down), "tiles ending across and down on face {face}");
		// The installed head has the right edge of the Decal's image just inside the silhouette.
		assert_eq!(ends(face, false, false), i32::from(installed), "a Decal shows its image once on face {face}");
	}
}

/// The offsets count in tiles of the Texture's own size on every face, those of the axis whose tiles are a stud too, and a head's
/// extents follow Scale: the smaller of X and Z times each one's, and Y.
#[test]
fn a_heads_texture_offsets_count_in_its_own_tiles() {
	let mut model = ModelBuilder::new("Head");
	let part = model.part(&PartSpec { name: "Head".into(), size: Vec3::new(4.0, 1.5, 2.0), ..Default::default() });
	model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(0)).with_property("Scale", Vector3::new(1.0, 2.0, 1.5)));
	let scene = crate::scene::extract::extract(&model.into_document());
	let tiles = crate::scene::Tiling { studs_per_tile_u: 0.5, studs_per_tile_v: 0.8, offset_studs_u: 0.2, offset_studs_v: 0.3 };
	// the drawn head is 0.8 x min(4, 3) across and 0.8 x 3 tall
	let (across, tall) = (2.4, 2.4);
	for (face, studs) in [(5, [0.5, 0.8]), (2, [0.5, 0.8]), (0, [1.0, 0.8]), (3, [1.0, 0.8]), (1, [0.5, 1.0]), (4, [0.5, 1.0])] {
		let tiling = decal_tiling(&scene.parts[0], face, &tiles, true);
		for uv in [[0.0f32, 0.0f32], [0.25, 0.75], [1.0, 1.0]] {
			let drawn = [(uv[0] + tiling[2]) / tiling[0], (uv[1] + tiling[3]) / tiling[1]];
			let recorded = [uv[0] * across / studs[0] + 0.2 / 0.5, uv[1] * tall / studs[1] + 0.3 / 0.8];
			assert!((drawn[0] - recorded[0]).abs() < 1e-4 && (drawn[1] - recorded[1]).abs() < 1e-4, "face {face} at {uv:?}: {drawn:?}, {recorded:?} recorded");
		}
	}
	assert_eq!(decal_tiling(&scene.parts[0], 0, &tiles, false), [0.5, 0.8, 0.2, 0.3], "a box face's in studs");
}

/// A texture's footprint on a tilted surface is an ellipse. A Decal reads it along its long axis (the scene board's
/// grazing/texture-*), and a part's own texture reads the level of that axis: on `MESH_OWN_LEVELS`' cards tilted about 0, 45 and
/// 20 degrees the client's lines have that level's strength, where the short axis' level would show 1.6 to 3.7 more and, about
/// 45, the longer derivative's 1.1 more. Recording:
/// automation/3d-surface/doc-mesh-own-levels/2026-12-25-024819-9dd74a and 2026-12-25-040030-d68f82.
/// Needs Roblox's default sky from an install.
#[test]
fn a_footprint_is_its_ellipse_and_a_part_s_own_texture_reads_its_long_axis() {
	let rules = Rules::new("footprints");
	let texture = rules.file("levels.dds", &white_then_black());
	let quad = rules.file("quad.mesh", &vertex_colour_tests::quad_mesh([255; 4]));
	// 4 studs of 128 texels from where a stud is 45 pixels, 0.7 texels a pixel facing on, tilted 70 degrees about an
	// axis: the footprint is an ellipse of 0.7 by 2.1 texels, its axes along the screen's (`0`) or the diagonals' (`45`)
	let distance = 180.0 / (2.0 * 10f32.to_radians().tan() * 45.25);
	let tilted = |about: f32| {
		let (sin, cos) = about.to_radians().sin_cos();
		Affine3A::from_axis_angle(Vec3::new(cos, sin, 0.0), 70f32.to_radians())
	};
	let middle = |model: ModelBuilder| at(&rules.flat(model, [0.0, 0.0, -distance], [0.0; 3], 20.0), 160, 90);
	for about in [0.0, 45.0, 20.0, 70.0] {
		// a Decal reads along the long axis: level 0
		let mut model = ModelBuilder::new("Decal");
		let part = model.part(&PartSpec { cframe: tilted(about), size: Vec3::new(4.0, 4.0, 0.05), color: [0; 3], cast_shadow: false, ..Default::default() });
		model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(texture.as_str())).with_property("Face", Enum::from_u32(5)));
		let decal = middle(model);
		assert!(decal > 110, "a Decal tilted about {about} degrees reads level 0: {decal}");
		// a MeshPart's TextureContent reads the long axis' level, 1, as near as the adapter's own level goes: on the
		// diagonals some take the longer derivative's, 0.65 (a software adapter 26 of 255, a GPU under 20)
		let mut model = ModelBuilder::new("TextureContent");
		let part = model.part(&PartSpec { class: "MeshPart", cframe: tilted(about), size: Vec3::new(4.0, 4.0, 0.05), cast_shadow: false, ..Default::default() });
		model.set(part, "MeshContent", Content::from_uri(quad.as_str()));
		model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
		model.set(part, "TextureContent", Content::from_uri(texture.as_str()));
		let own = middle(model);
		assert!(own < if about == 0.0 { 20 } else { 64 }, "a MeshPart's own texture tilted about {about} degrees reads level 1: {own}");
	}
	MESH_OWN_LEVELS.shows_lines(&[
		([420, 1112], 50, [128.78, 3.13]), // 0.7 texels a pixel, tilted 70 degrees about 0
		([1100, 1112], 35, [127.14, 3.78]), // 0.7 texels a pixel, tilted 70 degrees about 45
		([1780, 1112], 47, [130.81, 3.66]), // 0.7 texels a pixel, tilted 70 degrees about 20
		([2460, 1112], 73, [131.67, 4.0]), // 0.7 texels a pixel, tilted 70 degrees about 70
	]);
}


/// A Decal takes none of the occlusion of the face under it: in the client a white Decal on the wall reads 130 of 255 3
/// pixels past the block's edge as far from it, where the bare wall reads 106 against 131 (views ao-step-decal, ao-step).
#[test]
fn decals_take_no_ambient_occlusion() {
	let rules = Rules::new("decals");
	let path = rules.state.path().join("white.png");
	crate::output::write_png(&path, 8, 8, &[255; 8 * 8 * 4], false).unwrap();
	let white = file_uri(&path);
	// a wall facing the eye and a block standing 1.5 studs before it: the wall's pixels beside the block
	let wall = |decal: bool| {
		let mut model = ModelBuilder::new("Wall");
		let part = model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 4.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [255; 3], ..Default::default() });
		if decal {
			model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(white.as_str())).with_property("Face", Enum::from_u32(5)));
		}
		model.part(&PartSpec { name: "Block".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 2.0)), size: Vec3::new(3.0, 3.0, 1.0), color: [255; 3], ..Default::default() });
		rules.flat(model, [0.0, 0.0, -12.0], [0.0; 3], 50.0)
	};
	let (bare, covered) = (wall(false), wall(true));
	// the block's edge: 1.5 studs of 180 / (2 tan 25) / 13.5 pixels from the middle
	let edge = 160 + (1.5 * 180.0 / (2.0 * 25f32.to_radians().tan()) / 13.5f32).ceil() as usize;
	let (near, far) = (edge + 3, 300);
	assert!(at(&bare, near, 90) < at(&bare, far, 90) - 10, "the wall darkens beside the block: {} against {}", at(&bare, near, 90), at(&bare, far, 90));
	assert!((at(&covered, near, 90) - at(&covered, far, 90)).abs() <= 1, "the Decal on it does not: {} against {}", at(&covered, near, 90), at(&covered, far, 90));
}

/// The mirror image a Reflectance shows takes the ambient occlusion as the ambient light does: in Studio a ball and a block of
/// Reflectance 0.5 on a floor, under Ambient alone, keep the same share of both at every distance from the floor, 0.48 to 1.00
/// within 0.01 (studio-public-api 3d-surface/ao-ball-mirror-ball-realistic and -mirror-block-realistic beside their
/// partners without Reflectance, 2026-12-20). Here a wall beside a block: the Ambient under which the open wall would be as
/// dark is the same for a wall that only mirrors and for a plain one.
#[test]
fn a_mirror_image_takes_the_ambient_occlusion() {
	let rules = Rules::new("mirror");
	// The mirror reflects the sky even under Ambient alone. Give it the same bright image with or without a Roblox install.
	let white = rules.file("white.dds", &documented_tests::dds(16, &[[255; 4]; 256]));
	let wall = |reflectance: f32, block: bool, ambient: f32| {
		let mut model = ModelBuilder::new("Wall");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 4.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [200; 3], reflectance, ..Default::default() });
		if block {
			model.part(&PartSpec { name: "Block".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 2.0)), size: Vec3::new(3.0, 3.0, 1.0), color: [0; 3], ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| white.clone()), celestial_bodies_shown: false, ..Default::default() });
		rules.flat_under(ambient, 0.0, scene, [0.0, 0.0, -12.0], [0.0; 3], 50.0)
	};
	// 3 pixels past the block's edge (decals_take_no_ambient_occlusion)
	let near = 160 + (1.5 * 180.0 / (2.0 * 25f32.to_radians().tan()) / 13.5f32).ceil() as usize + 3;
	let as_dark_as = |reflectance: f32| {
		let (open, beside) = (at(&wall(reflectance, false, 0.5), near, 90), at(&wall(reflectance, true, 0.5), near, 90));
		assert!(open > 60 && beside < open - 5, "Reflectance {reflectance}: the wall shows {open}, beside the block {beside}");
		(20..=50).map(|percent| percent as f32 / 100.0).min_by_key(|&ambient| (at(&wall(reflectance, false, ambient), near, 90) - beside).abs()).unwrap()
	};
	let (plain, mirror) = (as_dark_as(0.0), as_dark_as(1.0));
	assert!((plain - mirror).abs() <= 0.02, "beside the block the plain wall is as dark as under Ambient {plain}, the mirror as under {mirror}");
}

/// A MaterialVariant shades as its maps make it, not as its base material: a Roblox client 0.747 draws a cube of a
/// variant on Metal exactly as one on Plastic, Wood, Brick, Concrete or Fabric, maps or none (the scene board's
/// material-variants, under the sun and the sky). The client's views of this cube with a variant without maps on Plastic, Metal
/// and Wood are the same at every pixel (views variant-*, in a place file that holds the variants, since a script at identity 2
/// can't make one; automation/rules/variants, 2026-12-21, two takes the same at every pixel).
#[test]
fn a_material_variant_shades_alike_on_every_base_material() {
	let rules = Rules::new("variant-base");
	let draw = |material: u32, variant: bool| rules.variant_cube([163, 162, 165], material, variant, None);
	let plastic = draw(256, true);
	assert_eq!(draw(1088, true), plastic, "a variant on Metal shades as one on Plastic");
	assert_eq!(draw(512, true), plastic, "and on Wood");
	assert_ne!(draw(1088, false), plastic, "plain Metal is metal");
}

/// A MaterialVariant with a map a client never loads (a local `rbxasset://` file) draws without its maps at half its
/// colour: a Roblox client 0.747 draws such a variant's cube in its colour times 0.50 (white, red, blue and grey parts,
/// a local ColorMap or NormalMap alike). The client's view of this cube with such a variant is at most 1 of 255 from its view with a
/// variant without maps at half the colour, and 97 from that at the whole colour; a grey cube agrees too (views local-map,
/// half-colour and whole-colour, local-map-grey and half-grey, in a place file that holds the variants, since a script at identity 2
/// can't make one; automation/rules/variant-halves, 2026-12-24, two takes the same at every pixel).
#[test]
fn a_material_variant_with_a_local_map_draws_at_half_its_colour() {
	let rules = Rules::new("variant-local");
	let draw = |color: [u8; 3], map: Option<&str>| rules.variant_cube(color, 256, true, map);
	let local = draw([200, 100, 40], Some("rbxasset://textures/SurfacesDefault.png"));
	let half = draw([100, 50, 20], None);
	let apart = local.iter().zip(&half).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
	assert!(apart <= 1, "a variant with a local map draws as its colour at half, without maps: {apart} of 255 apart");
	assert_ne!(local, draw([200, 100, 40], None), "and not at its whole colour");
}

/// Two Studio 0.751 client recordings (studio-automation): a local map in any slot leaves the panel at half
/// the appearance's tint. The same picture on the mesh itself still draws.
#[test]
fn local_appearance_maps_reject_the_whole_pack() {
	use super::documented_tests::{Studio, daylight, lit};
	use super::docs_meshes_tests::{GREEN, WHITE, mesh_file, mesh_part, square};
	use super::docs_parts_tests::body;

	let studio = Studio::without_an_install("local-appearance");
	studio.installed_flat("textures/green.dds", GREEN);
	let local = "rbxasset://textures/green.dds";
	let mesh = studio.file("panel.mesh", &mesh_file(&[vec![square(WHITE)]], false));
	let mut panel = mesh_part(&mesh);
	panel.set(body(&panel), "TextureID", ContentId::from(local));
	let textured = lit(panel, daylight);
	let picture = studio.picture(&textured, 1.0);
	assert!(picture.chunks_exact(4).any(|p| p[1] > 80 && p[0] < 5 && p[2] < 5));

	for (index, slot) in ["ColorMap", "NormalMap", "MetalnessMap", "RoughnessMap", "EmissiveMask"].into_iter().enumerate() {
		let mut model = mesh_part(&mesh);
		let part = body(&model);
		model.set(part, "TextureID", ContentId::from(local));
		let mut appearance = InstanceBuilder::new("SurfaceAppearance")
			.with_property(format!("{slot}Content"), Content::from_uri(local))
			.with_property("Color", Color3::new(0.6, 0.5, 0.4))
			.with_property("AlphaMode", Enum::from_u32(index as u32 % 3));
		if slot == "NormalMap" {
			appearance = appearance.with_property("ColorMap", ContentId::from("rbxassetid://2")).with_property("TexturePackContent", Content::from_uri("rbxassetid://1"));
		} else if slot != "ColorMap" {
			appearance = appearance.with_property("ColorMap", studio.flat("red.dds", [255, 0, 0, 255]));
		}
		model.child(part, appearance);
		let mut scene = lit(model, daylight);
		scene.play = true;
		assert!(texture_packs(&scene).is_empty());
		assert_eq!(view_downloads(&scene), view_downloads(&textured));
		let panel = Arc::make_mut(&mut scene.parts[0]);
		panel.material = materials::NEON;
		panel.transparency = if slot == "RoughnessMap" { 0.5 } else { 0.0 };
		let mut reference = lit(mesh_part(&mesh), daylight);
		let plain = Arc::make_mut(&mut reference.parts[0]);
		plain.material = materials::SMOOTH_PLASTIC;
		plain.transparency = panel.transparency;
		plain.color = Vec3::new(0.3, 0.25, 0.2);
		plain.surface_appearance = Some(Default::default());
		let material = studio.renderer.part_material(&scene.parts[0], &scene.materials, &mut Vec::new(), None, None);
		assert_eq!(material.params.roughness, materials::SA_DEFAULT_ROUGHNESS);
		let missing = studio.missing(&scene);
		assert!(missing.iter().any(|message| message.contains("SurfaceAppearance") && message.contains(slot) && message.contains(local)), "{slot}: {missing:?}");
		let actual = studio.picture(&scene, 1.0);
		let expected = studio.picture(&reference, 1.0);
		let apart = actual.iter().zip(expected).map(|(a, b)| a.abs_diff(b)).max().unwrap();
		assert!(apart <= 1, "{slot}: {apart} levels apart");
	}
}

/// What a ForceField of `gray` shows over black through layers of these alphas, as the gray of a SmoothPlastic part
/// under `flat`'s Ambient that shows the same: √(a ForceField's radiance) c times what they cover, over √(the ambient's).
fn forcefield_gray(gray: f32, alphas: &[f32]) -> f32 {
	let covered = 1.0 - alphas.iter().map(|alpha| 1.0 - alpha).product::<f32>();
	gray * covered * (materials::FORCEFIELD_RADIANCE / (AMBIENT_SCALE * 0.25)).sqrt()
}

/// The distant grey slabs against black read 2, 8 and 75 at the centre at 0, 70 and 80 degrees. Each view repeats
/// exactly in two fresh client sessions with our automation tool (studio-automation, 2026-12-22, Studio
/// 0.751.0.7511587, identity 2, level 21). The contact views (ff-contact-*, studio-automation, 2026-12-19)
/// read 72, 11 and 3 of 255 at gaps 0.1, 0.2 and 0.28, alike in two sessions.
/// The white slabs before the black wall read 11 at 0 and at 67 degrees
/// (automation/3d-surface/doc-forcefield-white-0/2026-12-24-064436-c3efc8 and 2026-12-24-080758-0efb08,
/// doc-forcefield-white-67/2026-12-24-064450-86705e and 2026-12-24-080746-5e1365, the same at every pixel in both).
#[test]
fn a_forcefield_is_as_opaque_as_its_rim_and_its_contact_squared() {
	let rules = Rules::new("forcefield");
	let reference = |gray: f32| {
		let mut model = ModelBuilder::new("Reference");
		let channel = gray.round().clamp(0.0, 255.0) as u8;
		model.part(&PartSpec { name: "Tile".into(), size: Vec3::new(40.0, 40.0, 1.0), color: [channel; 3], material: 272, ..Default::default() });
		at(&rules.flat(model, [0.0, 0.0, -20.0], [0.0; 3], 50.0), 160, 90)
	};
	// a slab far off, turned from the view: both faces at 1 - 2 n·v, squared, 0.05 at the least
	for (degrees, n_dot_v, recorded) in [(0.0f32, 1.0f32, 2), (70.0, 0.34202, 8), (80.0, 0.17365, 75)] {
		let mut model = ModelBuilder::new("Slab");
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_rotation_y(degrees.to_radians()), size: Vec3::new(8.0, 8.0, 0.05), color: [128; 3], material: 1584, cast_shadow: false, ..Default::default() });
		let alpha = (1.0 - 2.0 * n_dot_v).max(0.0).powi(2).max(0.05);
		let (shown, expected) = (at(&rules.flat(model, [0.0, 0.0, -200.0], [0.0; 3], 4.0), 160, 90), reference(forcefield_gray(128.0, &[alpha; 2])));
		assert!((shown - recorded).abs() <= 2, "a slab turned {degrees} degrees shows {shown}, the client shows {recorded}");
		assert!((shown - expected).abs() <= 2, "a slab turned {degrees} degrees shows {shown}, {expected} expected");
	}
	// At 67 degrees (n·v 0.391) the rim has reached the same 0.05 as a face seen square on.
	// White over black separates that from the contact curve's 0.060 on each of the two faces.
	let white_slab = |degrees: f32| {
		let mut model = ModelBuilder::new("Rim");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0)), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_rotation_y(degrees.to_radians()), size: Vec3::new(8.0, 8.0, 0.05), color: [255; 3], material: 1584, cast_shadow: false, ..Default::default() });
		at(&rules.flat(model, [0.0, 0.0, -40.0], [0.0; 3], 4.0), 160, 90)
	};
	let (turned, straight) = (white_slab(67.0), white_slab(0.0));
	assert!(straight > 0 && (turned - straight).abs() <= 1, "a white slab shows {turned} at 67 degrees and {straight} straight on");
	assert!([turned, straight].iter().all(|shown| (shown - 11).abs() <= 2), "a white slab shows {turned} at 67 degrees and {straight} straight on, the client 11 at both");
	// slabs facing the eye before a black wall on a step of the kept depth (2622 of 131.07 a stud): 1 - 3 gaps, squared
	let wall = 2622.0 / 131.07;
	for (gap, recorded) in [(0.1f32, 72), (0.2, 11), (0.28, 3)] {
		let mut model = ModelBuilder::new("Contact");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, wall + 0.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, wall - gap - 0.025)), size: Vec3::new(8.0, 8.0, 0.05), color: [128; 3], material: 1584, cast_shadow: false, ..Default::default() });
		let alphas = [gap + 0.05, gap].map(|gap| (1.0 - 3.0 * gap).max(0.0).powi(2).max(0.05));
		let (shown, expected) = (at(&rules.flat(model, [0.0; 3], [0.0, 0.0, wall], 50.0), 160, 90), reference(forcefield_gray(128.0, &alphas)));
		assert!((shown - recorded).abs() <= 1, "a slab {gap} studs before a wall shows {shown}, the client shows {recorded}");
		assert!((shown - expected).abs() <= 2, "a slab {gap} studs before a wall shows {shown}, {expected} expected");
	}
}

/// A ForceField of no finite Transparency shows nothing, however near the wall behind it, where one far below 0 is solid
/// (NaN: board tricks/caster-forcefield-t-nan, whose shadow render::mod's transparency_cuts_a_parts_shadows holds).
#[test]
fn a_forcefield_of_infinite_transparency_shows_nothing() {
	let rules = Rules::new("forcefield-infinite");
	let shown = |transparency: f32| {
		let mut model = ModelBuilder::new("Heart");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 20.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, 19.9)), size: Vec3::new(8.0, 8.0, 0.05), color: [128; 3], material: 1584, transparency, cast_shadow: false, ..Default::default() });
		at(&rules.flat(model, [0.0; 3], [0.0, 0.0, 20.0], 50.0), 160, 90)
	};
	assert_eq!(shown(f32::NEG_INFINITY), 0);
	assert_eq!(shown(f32::INFINITY), 0);
	assert_eq!(shown(f32::NAN), 0);
	assert!(shown(-100.0) > 100, "{}", shown(-100.0));
}

/// A SurfaceSelection's bars are lit from the camera alone, whatever the scene's light: their colour as shown times 0.5 + 0.5 n·v, and a
/// white highlight over it, (n·v)⁶⁴, which black bars show alone. The levels are the client's (studio-automation 3d-light/sky-bars-black,
/// -grey and -white, Roblox 0.751: slabs like this one, 60 studs away, turned -75 to 75 degrees, the median of the pixels at that angle;
/// without grey and white nearest the eye, which that place's own glow brightens).
#[test]
fn a_surface_selections_bars_are_lit_from_the_camera() {
	let rules = Rules::new("selection-facing");
	let shown = |grey: f32, turn: f32| {
		let mut model = ModelBuilder::new("Selected");
		let frame = Affine3A::from_rotation_y(turn.to_radians());
		let part = model.part(&PartSpec { name: "Part".into(), cframe: frame, size: Vec3::new(1.6, 1.6, 0.4), color: [0; 3], material: 272, cast_shadow: false, ..Default::default() });
		let root = model.model;
		let selection = model.child(root, InstanceBuilder::new("SurfaceSelection").with_property("Color3", Color3::new(grey, grey, grey)).with_property("TargetSurface", Enum::from_u32(2)));
		model.set(selection, "Adornee", part);
		// the middle of the upper bar's face, which lies 0.4 studs in front of the axis the part turns on, so the turn moves it aside
		let x = 0.4 * turn.to_radians().sin();
		at(&rules.flat(model, [x, 0.8, 60.0], [x, 0.8, 0.0], 1.0), 160, 90)
	};
	// n·v; black, grey 0.5 and white
	for (n_dot_v, black, grey, white) in [
		(0.9994f32, 219, None, None),
		(0.9983, 211, Some(244), None),
		(0.992, 157, Some(231), None),
		(0.966, 10, Some(158), Some(231)),
		(0.944, 1, Some(133), Some(223)),
		(0.922, 0, Some(125), Some(220)),
		(0.884, 0, Some(121), Some(217)),
		(0.7868, 0, Some(113), Some(212)),
		(0.669, 0, Some(103), Some(204)),
		(0.4546, 0, Some(84), Some(186)),
		(0.208, 0, Some(64), Some(159)),
	] {
		let turn = n_dot_v.acos().to_degrees();
		for (color, recorded) in [(0.0, Some(black)), (0.5, grey), (1.0, white)] {
			let Some(recorded) = recorded else { continue };
			let bar = shown(color, turn);
			assert!((bar - recorded).abs() <= 2, "a bar of {color} turned {turn} degrees shows {bar}, {recorded} in the client");
		}
	}
}

/// A SurfaceSelection's bars are lit at their corners and blend between them, each face cut from its lower left to its upper right: along a
/// bar 3.4 studs long and 10 away the highlight falls off evenly, where one worked out for each pixel is 15 to 20 brighter in its middle.
/// The levels are a client's (studio-automation, the scene board's tricks/surfacesel-sphere-turned).
#[test]
fn a_surface_selections_bars_are_lit_at_their_corners() {
	let rules = Rules::new("selection-corners");
	let mut model = ModelBuilder::new("Selected");
	let frame = Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_y(40f32.to_radians());
	let part = model.part(&PartSpec { name: "Part".into(), cframe: frame, size: Vec3::new(3.0, 1.0, 1.5), color: [217; 3], material: 256, cast_shadow: false, ..Default::default() });
	let root = model.model;
	let selection = model.child(root, InstanceBuilder::new("SurfaceSelection").with_property("Color3", Color3::new(0.05, 0.4, 0.75)).with_property("TargetSurface", Enum::from_u32(5)));
	model.set(selection, "Adornee", part);
	let scene = crate::scene::extract::extract(&model.into_document());
	let camera = CameraSpec::LookAt { eye: [5.0, 4.0, 7.0], target: [0.0, 1.5, 0.0], fov: 50.0 };
	let request = ViewRequest { width: 640, height: 360, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	for ((x, y), recorded) in [
		((285, 168), [11, 117, 199]),
		((309, 168), [9, 112, 196]),
		((333, 168), [7, 107, 194]),
		((357, 168), [5, 102, 191]),
		((290, 172), [9, 112, 196]),
		((330, 172), [5, 104, 192]),
	] {
		let pixel = &images[0].rgba[(y * 640 + x) * 4..][..3];
		assert!(pixel.iter().zip(recorded).all(|(&shown, level)| (i32::from(shown) - level).abs() <= 1), "({x}, {y}) shows {pixel:?}, {recorded:?} in the client");
	}
}

/// "The ‘r’ channel of texture is used to calculate visibility of force field parts over time [...]. The alpha channel controls
/// how visible the texture pattern is." (https://devforum.roblox.com/t/297785)
#[test]
fn a_forcefield_shows_its_texture_by_its_red_and_its_alpha() {
	let rules = Rules::new("forcefield-texture");
	let quad = rules.file("quad.mesh", &vertex_colour_tests::quad_mesh([255; 4]));
	let shades_of = |texture: Option<String>| -> Vec<i32> {
		let picture = |seconds: f32| {
			let mut model = ModelBuilder::new("Shield");
			let part = model.part(&PartSpec { class: "MeshPart", size: Vec3::new(4.0, 4.0, 0.05), color: [128; 3], material: 1584, cast_shadow: false, ..Default::default() });
			model.set(part, "MeshContent", Content::from_uri(quad.as_str()));
			model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
			if let Some(texture) = &texture {
				model.set(part, "TextureContent", Content::from_uri(texture.as_str()));
			}
			at(&rules.flat_at(seconds, model, [0.0, 0.0, -20.0], [0.0; 3], 20.0), 160, 90)
		};
		(0..60).map(|index| picture(index as f32 / 20.0)).collect()
	};
	let shades = |texel: Option<[u8; 4]>| {
		shades_of(texel.map(|texel| rules.file(&format!("{texel:?}.dds").replace([' ', '[', ']', ','], "-"), &documented_tests::dds(16, &[texel; 256]))))
	};
	let most = |shades: &[i32]| shades.iter().copied().max().unwrap();
	let (bare, red, white) = (shades(None), shades(Some([128, 0, 0, 255])), shades(Some([128, 255, 255, 255])));
	assert!(bare.iter().all(|shade| *shade == bare[0]), "without a texture nothing moves: {bare:?}");
	assert_eq!(red[0], bare[0], "at time 0 nothing of the texture shows");
	assert!(most(&red) > bare[0] + 60, "{red:?} over {}", bare[0]);
	assert_eq!(red, white, "green and blue change nothing");
	assert_eq!(shades(Some([128, 128, 128, 0])), bare, "nor does a clear texture");
	assert_eq!(shades_of(Some("rbxasset://textures/no-such-image.png".into())), bare, "nor one that cannot be loaded");
	let half = most(&shades(Some([128, 128, 128, 128])));
	assert!(half > bare[0] + 15 && half < most(&red) - 15, "half clear it shows {half}, between {} and {}", bare[0], most(&red));
}

/// A part's own texture blends the two levels its footprint falls between: on `MESH_OWN_LEVELS`' cards that face the eye the
/// client's lines have the blend's strength, where the nearest level's would be 0.6 to 1.4 off. Recording:
/// automation/3d-surface/doc-mesh-own-levels/2026-12-25-024819-9dd74a and 2026-12-25-040030-d68f82.
/// Needs Roblox's default sky from an install.
#[test]
fn a_part_s_own_texture_blends_its_levels() {
	let rules = Rules::new("own");
	let texture = rules.file("levels.dds", &white_then_black());
	let quad = rules.file("quad.mesh", &vertex_colour_tests::quad_mesh([255; 4]));
	// 4 studs of 128 texels facing the eye from where a pixel is `texels` of them: between level 0 (white) and level
	// 1 (black) by the base-2 logarithm
	for texels in [1.0f32, 1.19, 1.41, 1.68, 2.0] {
		let distance = 180.0 / (2.0 * 10f32.to_radians().tan() * 32.0 / texels);
		let mut model = ModelBuilder::new("TextureContent");
		let part = model.part(&PartSpec { class: "MeshPart", size: Vec3::new(4.0, 4.0, 0.05), cast_shadow: false, ..Default::default() });
		model.set(part, "MeshContent", Content::from_uri(quad.as_str()));
		model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
		model.set(part, "TextureContent", Content::from_uri(texture.as_str()));
		let shown = at(&rules.flat(model, [0.0, 0.0, -distance], [0.0; 3], 20.0), 160, 90);
		let mut model = ModelBuilder::new("Reference");
		let channel = (255.0 * (1.0 - texels.log2())).round().clamp(0.0, 255.0) as u8;
		model.part(&PartSpec { name: "Tile".into(), size: Vec3::new(4.0, 4.0, 0.05), color: [channel; 3], material: 272, cast_shadow: false, ..Default::default() });
		let expected = at(&rules.flat(model, [0.0, 0.0, -distance], [0.0; 3], 20.0), 160, 90);
		assert!((shown - expected).abs() <= 2, "{texels} texels a pixel: {shown}, {expected} expected");
	}
	MESH_OWN_LEVELS.shows_lines(&[
		([382, 508], 85, [133.67, 4.37]), // 1 texels a pixel
		([911, 508], 72, [133.9, 4.49]), // 1.19 texels a pixel
		([1440, 508], 61, [134.14, 4.37]), // 1.41 texels a pixel
		([1969, 508], 51, [134.21, 4.32]), // 1.68 texels a pixel
		([2498, 508], 43, [134.35, 4.25]), // 2 texels a pixel
	]);
}

/// Studio Edit 0.751.0.7511587, surfaces/Inlet-on-cornerwedge, Studs-on-cornerwedge
/// and fuzz-17. Look straight at each slope with our own atlas. The two triangular faces
/// show five centres down the column nearest the apex. A 1.53 by 2 slope
/// has three. Compare the centres with the gaps, in studs above the face centre.
#[test]
fn surface_rows_on_wedge_slopes() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::types::Enum;

	let studio = Studio::without_an_install("surface-rows");
	let cube = Vec3::splat(3.0);
	let corner_rows = [1.05, 0.34, -0.38, -1.09, -1.81];
	for (class, size, property, from, right, rows) in [
		("CornerWedgePart", cube, "BackSurface", Vec3::Y + Vec3::Z, 1.0, &corner_rows[..]),
		("CornerWedgePart", cube, "LeftSurface", Vec3::Y - Vec3::X, -1.0, &corner_rows[..]),
		("WedgePart", Vec3::new(2.91, 1.53, 2.0), "FrontSurface", Vec3::new(0.0, 2.0, -1.53), 0.0, &[0.90, 0.18, -0.54][..]),
		("Part", cube, "BackSurface", Vec3::Z, 0.0, &[1.0, 0.0, -1.0][..]),
	] {
		for (surface, sign) in [(3, 1), (4, -1)] {
			let mut model = one(|part| {
				part.class = class;
				part.size = size;
				part.material = 256;
			});
			let part = body(&model);
			model.set(part, property, Enum::from_u32(surface));
			let shot = look(&studio, model, from.normalize());
			let value = |up| sign * shot.at(right, up)[1];
			for pair in rows.windows(2) {
				let gap = value((pair[0] + pair[1]) * 0.5);
				assert!(value(pair[0]).min(value(pair[1])) > gap + 6, "{class} {property} surface {surface} at {pair:?}");
			}
		}
	}
}

/// Studio Edit 0.751.0.7511587, surfaces/Studs-on-ball and Inlet-on-ball. Enlarge the
/// ball to separate the two mappings in our own atlas. In the Back face's cell (22, 22)
/// the two pixels sample (0.35, 0.64) and (0.65, 0.92). Projecting per pixel instead
/// gives (0.10, 0.38) and (0.39, 0.66), exchanging the mark and the gap.
#[test]
fn ball_marks_follow_the_cube_uvs_across_each_triangle() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::types::Enum;

	let studio = Studio::without_an_install("ball-surface-uv");
	for (surface, sign) in [(3, 1), (4, -1)] {
		let mut model = one(|part| {
			part.shape = Some(0);
			part.size = Vec3::splat(30.0);
			part.material = 256;
		});
		let part = body(&model);
		model.set(part, "BackSurface", Enum::from_u32(surface));
		let shot = look(&studio, model, Vec3::new(1.0, -1.0, 2.0).normalize());
		let mark = shot.pixel(42, 47)[1];
		let gap = shot.pixel(46, 50)[1];
		assert!(sign * (mark - gap) > 6, "surface {surface}: mark {mark}, gap {gap}");
	}
}

/// The scaled Sphere in Studio Edit 0.751, audit-special-mesh, has two studs across its top
/// and four along it. Enlarge it to separate the mappings. Both points fall in cell (11, 23)
/// of a 15 by 30 top. Universal and Weld take the coordinates that Studs, Inlet and the materials
/// take: on Balls and Sphere SpecialMeshes recorded in Studio 0.751 (studio-automation sim-385b170, ro-surf-1223
/// ballmarks, three views) their marks lie closer to the client's so than projected onto the cube.
/// A SurfaceAppearance's image changes colour between the points, independently of the green channel used to see the marks (a
/// Sphere shows no TextureId).
#[test]
fn scaled_sphere_marks_use_the_drawn_top_face() {
	use super::docs_parts_tests::{body, look, one};
	use super::documented_tests::Studio;
	use glam::Vec3;
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Enum, Vector3};

	let studio = Studio::without_an_install("sphere-top-marks");
	let mut pixels = vec![[255, 255, 0, 255]; 256 * 256];
	pixels[201 * 256..].fill([0, 255, 255, 255]);
	let image = studio.image("bands.dds", 256, &pixels);
	for (surface, sign) in [(3, 1), (4, -1), (5, 1)] {
		let mut model = one(|part| {
			part.size = Vec3::splat(30.0);
			part.material = 256;
		});
		let part = body(&model);
		model.set(part, "TopSurface", Enum::from_u32(surface));
		model.set(part, "BackSurface", Enum::from_u32(2));
		let mesh = InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(3)).with_property("Scale", Vector3::new(0.5, 2.0, 1.0));
		model.child(part, mesh);
		if surface == 4 {
			model.child(part, InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", image.clone()));
		}
		let shot = look(&studio, model, Vec3::new(-1.0, 8.0, -2.0).normalize());
		let a = shot.pixel(45, 57);
		let b = shot.pixel(42, 66);
		assert!(surface != 4 || a[0] > a[2] + 40 && b[2] > b[0] + 40, "surface {surface}: image {a:?}, {b:?}");
		assert!(sign * (a[1] - b[1]) > 6, "surface {surface}: marks {a:?}, {b:?}");
	}
}
