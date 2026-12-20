//! The sun's shadow maps far from the camera and under cut-outs, and their edges by ShadowSoftness (notes/render.md
//! "Shadows"), against recordings maintainers made with our own automation tool (studio-automation) of a Roblox Studio
//! 0.751.0.7511587 client at identity 2 and graphics quality level 21, the sun alone (ClockTime 16.2, GeographicLatitude 38,
//! Brightness 2, no ambient or environment light), two takes in fresh sessions that agree at every pixel
//! (automation/rules/sun, 2026-12-19-mxu70i24 and 2026-12-19-mxu72ucb): how far the shadow maps reach and what leaks under
//! a plate 3 studs over a floor in the last cascade, and how wide a shadow's edge is.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::types::{Content, Vector3};

/// The sun at ClockTime 16.2, GeographicLatitude 38 (the fixture's)
const SUN: Vec3 = Vec3::new(-0.862626, 0.439530, 0.250380);

struct Sun {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Sun {
	fn new() -> Self {
		static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
		let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		let state = std::env::temp_dir().join(format!("r-object-sun-shadow-test-{}-{id}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	fn uri(path: &std::path::Path) -> String {
		format!("file:///{}", path.display().to_string().replace('\\', "/"))
	}

	/// The fixture's Lighting: the sun alone (no ambient or environment light).
	fn lit(mut scene: Scene) -> Scene {
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
		(environment.clock_time, environment.geographic_latitude, environment.shadow_softness, environment.brightness) = (16.2, 38.0, 0.2, 2.0);
		scene
	}

	/// A Sky of the test's own black images with no sun or moon drawn. The sky lights nothing under
	/// [`Sun::lit`], and the views draw a background colour.
	fn black_sky(&self) -> crate::scene::environment::Sky {
		let path = self.state.join("black-sky.png");
		crate::output::write_png(&path, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
		crate::scene::environment::Sky { skybox: std::array::from_fn(|_| Self::uri(&path)), celestial_bodies_shown: false, ..Default::default() }
	}

	/// The mean level (0-255) of the `side` x `side` pixels round `at` in `image` seen by `view`.
	fn level(image: &ViewImage, view: &ViewRequest, at: Vec3, side: i32) -> f32 {
		let camera = view.camera.place(None, view.width, view.height);
		let clip = camera.view_projection(view.width as f32 / view.height as f32) * at.extend(1.0);
		let (x, y) = (((clip.x / clip.w) * 0.5 + 0.5) * view.width as f32, (0.5 - (clip.y / clip.w) * 0.5) * view.height as f32);
		let mut sum = 0.0;
		for dy in -(side / 2)..=side / 2 {
			for dx in -(side / 2)..=side / 2 {
				let index = ((y as i32 + dy) as u32 * view.width + (x as i32 + dx) as u32) as usize * 4;
				sum += image.rgba[index..index + 3].iter().map(|&channel| channel as f32).sum::<f32>() / 3.0;
			}
		}
		sum / ((side / 2 * 2 + 1) * (side / 2 * 2 + 1)) as f32
	}
}

impl Drop for Sun {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// A 2,000-stud floor and, when `height` is given, a 60 x 0.4 x 60 plate that far over it whose shadow
/// falls on `target` in the band it throws beside itself (+X, across the sun), where a camera looking
/// along +Z sees the floor past the plate; `maps` off draws it without the sun's shadow maps
/// (`RObjectNoSunShadowMaps`: the light grid's sun alone).
fn far_scene(target: Vec3, height: Option<f32>, maps: bool) -> Scene {
	let mut model = ModelBuilder::new("Far");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(2000.0, 1.0, 2000.0), color: [255; 3], material: 272, ..Default::default() });
	if let Some(height) = height {
		let offset = -SUN * (height / SUN.y);
		// the shadow's band beside the plate (as wide as offset.x) centred on the target
		let middle = target - offset + Vec3::new(offset.x / 2.0 - 30.0, 0.2, 0.0);
		model.part(&PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(middle), size: Vec3::new(60.0, 0.4, 60.0), color: [40; 3], material: 272, ..Default::default() });
	}
	let mut scene = Sun::lit(crate::scene::extract::extract(&model.into_document()));
	scene.environment.sun_shadow_maps = maps;
	scene
}

/// The engine: a plate 3 studs over the floor (Δ 6.8 studs along the sun) takes 0.85 of the level a plate 30 studs up takes
/// in the last cascade, 443 studs from the camera (the client: open floor 176 of 255, under the 30-stud plate 3, in the
/// 3-stud plate's band 29; views far-near-*), and none 670 studs away, beyond the shadow maps' reach of 587.5 (a field of
/// view of 70, its last sphere reaching 796 studs), where only the light grid's sun shades the floor: there the client reads
/// the band beside the 3-stud plate as open floor (176) and the 30-stud plate's as 0.545 of it (96; views far-far-*). r-object
/// let 0.2-0.6 of the light under such plates there and shadowed to the sphere's end.
#[test]
#[ignore = "known failing: 443 studs out a plate 3 studs up takes all (1.0) of the display level a plate 30 studs up takes, where the client leaves 0.15 of it under the 3-stud plate (open 176, under the 30-stud plate 3, in the 3-stud plate's band 29). For OBJ-SHADOW (sun shadows)"]
fn the_suns_shadow_ends_at_its_reach_and_leaks_nothing_far_out() {
	let sun = Sun::new();
	let mut wrong = Vec::new();
	for (target, back, shadowed) in [(Vec3::ZERO, 395.0, true), (Vec3::new(0.0, 0.0, 300.0), 640.0, false)] {
		let eye = target + Vec3::new(0.0, 200.0, -back);
		let view = ViewRequest { width: 512, height: 512, camera: CameraSpec::LookAt { eye: eye.into(), target: target.into(), fov: 70.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
		let level = |height: Option<f32>| {
			let (images, _) = sun.renderer.render(&far_scene(target, height, true), std::slice::from_ref(&view)).unwrap();
			// (the band beside a plate 3 studs up is 5.9 studs wide: 5 pixels here 443 studs out, 3 at 670)
			Sun::level(&images[0], &view, target, 1)
		};
		// what a plate 30 studs up takes off, and one 3 studs up
		let (open, deep, near) = (level(None), level(Some(30.0)), level(Some(3.0)));
		let distance = eye.distance(target);
		if shadowed {
			let share = (open - near) / (open - deep);
			if open - deep <= 0.5 * open || (share - 0.85).abs() >= 0.05 {
				wrong.push(format!("{distance:.0} studs out: open {open}, under the 30-stud plate {deep}, the 3-stud plate takes {share} of its level; the client 176, 3, 0.85"));
			}
		} else if (near / open - 1.0).abs() >= 0.03 || (deep / open - 0.545).abs() >= 0.03 {
			wrong.push(format!("{distance:.0} studs out: open {open}, under plates 3 and 30 studs up {} and {} of it; the client 1.0 and 0.545", near / open, deep / open));
		}
	}
	assert!(wrong.is_empty(), "{wrong:?}");
}

/// The engine (fixtures/sun-shadows.luau "patterns", the cascade 150 studs from the camera): a card 3
/// studs over the floor cut into squares by its colour map's alpha shadows the floor as the same squares
/// built from parts do: 1.5-stud squares' holes 134.5 of 153 against 135, 0.75-stud squares a mean of
/// 84 against 95. r-object read the alpha at the shadow texels' own level, whose blur shrank the holes: 121
/// against its parts' 132.5, and 65 against 91.5. Not measured: its card of Studio's built-in quad mesh is not recorded yet (an
/// EditableMesh's card, which casts no shadow, can't stand in).
#[test]
fn a_cut_out_checkerboard_shadows_as_one_built_from_parts() {
	let sun = Sun::new();
	let mesh_path = sun.state.join("card.mesh");
	std::fs::write(&mesh_path, super::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
	let mesh = Sun::uri(&mesh_path);
	let card = Vec3::new(0.0, 3.0, 0.0);
	let sky = sun.black_sky();
	// `count` x `count` squares on a 6-stud card, the opaque ones where (column + row) is even
	let square = |count: u32, index: u32| card + Vec3::new(((index % count) as f32 + 0.5) * 6.0 / count as f32 - 3.0, 0.0, ((index / count) as f32 + 0.5) * 6.0 / count as f32 - 3.0);
	let scene = |count: u32, alpha: bool| {
		let mut model = ModelBuilder::new("Checker");
		model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(200.0, 1.0, 200.0), color: [200; 3], material: 272, ..Default::default() });
		if alpha {
			let cframe = Affine3A::from_translation(card) * Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2);
			let part = model.part(&PartSpec { class: "MeshPart", name: "Card".into(), cframe, size: Vec3::new(6.0, 6.0, 0.001), material: 272, ..Default::default() });
			model.set(part, "MeshContent", Content::from_uri(mesh.as_str()));
			model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
		} else {
			let side = 6.0 / count as f32;
			for index in (0..count * count).filter(|index| (index % count + index / count).is_multiple_of(2)) {
				model.part(&PartSpec { name: "Square".into(), cframe: Affine3A::from_translation(square(count, index)), size: Vec3::new(side, 0.05, side), material: 272, ..Default::default() });
			}
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		if let Some(part) = scene.parts.iter_mut().find(|part| matches!(part.geometry, crate::scene::Geometry::MeshPart { .. })) {
			let map_path = sun.state.join(format!("checker-{count}.png"));
			let cell = 64 / count;
			let rgba: Vec<u8> = (0..64u32 * 64).flat_map(|index| [60, 140, 60, if (index % 64 / cell + index / 64 / cell).is_multiple_of(2) { 255 } else { 0 }]).collect();
			crate::output::write_png(&map_path, 64, 64, &rgba, false).unwrap();
			Arc::make_mut(part).surface_appearance = Some(crate::scene::SurfaceAppearance {
				pixelated: false,
				color_map: Some(Sun::uri(&map_path)),
				normal_map: None,
				metalness_map: None,
				roughness_map: None,
				texture_pack: None,
				alpha_mode: 1,
				color: Vec3::ONE,
				emissive_mask: None,
				emissive_strength: 1.0,
				emissive_tint: Vec3::ONE,
			});
		}
		let mut scene = Sun::lit(scene);
		scene.environment.sky = Some(sky.clone());
		scene
	};
	// straight down from 150 studs over the shadow's middle: the third cascade (texels of 0.14 studs)
	let middle = card - SUN * (card.y / SUN.y);
	let view = ViewRequest { width: 256, height: 256, camera: CameraSpec::LookAt { eye: [middle.x, 150.0, middle.z - 0.05], target: middle.into(), fov: 40.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
	// the floor under each square's middle: its shadow's lighter half the holes (whichever way the card's
	// texture runs), and the mean of all; the open floor beside the shadow
	let read = |count: u32, alpha: bool| {
		let (images, stats) = sun.renderer.render(&scene(count, alpha), std::slice::from_ref(&view)).unwrap();
		assert!(stats.missing.is_empty(), "missing {:?}", stats.missing);
		let mut levels: Vec<f32> = (0..count * count).map(|index| Sun::level(&images[0], &view, square(count, index) - SUN * (card.y / SUN.y), 1)).collect();
		levels.sort_by(f32::total_cmp);
		let half = levels.len() / 2;
		let holes = levels[half..].iter().sum::<f32>() / half as f32;
		let mean = levels.iter().sum::<f32>() / levels.len() as f32;
		(holes, mean, Sun::level(&images[0], &view, middle + Vec3::new(0.0, 0.0, 9.0), 3))
	};
	for count in [4, 8] {
		let (parts_holes, parts_mean, open) = read(count, false);
		let (alpha_holes, alpha_mean, _) = read(count, true);
		assert!(open - parts_mean > 0.2 * open, "{count} x {count}: the parts shadow the floor ({parts_mean} under them, {open} open)");
		let (holes, mean) = ((alpha_holes - parts_holes) / open, (alpha_mean - parts_mean) / open);
		assert!(holes.abs() < 0.03 && mean.abs() < 0.05, "{count} x {count} squares: the alpha checkerboard's holes {alpha_holes} and mean {alpha_mean} as the parts' {parts_holes} and {parts_mean} ({holes}, {mean} of the open floor apart)");
	}
}

/// A map's blur widens with ShadowSoftness and stops at the filter's widest, as the client's edges do: the 10-90 % width
/// of the edge of a 20-stud plate's shadow, the plate 3 studs up, seen straight down from 40 studs, is 0.45, 0.60, 0.825 and
/// 0.85 studs at ShadowSoftness 0.1, 0.2, 0.4 and 0.8 in the client (views edge-soft-*).
#[test]
fn the_blur_widens_past_softness_0_2_as_studios_edges_do() {
	let sun = Sun::new();
	let mut model = ModelBuilder::new("Edge");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(200.0, 1.0, 200.0), color: [255; 3], material: 272, ..Default::default() });
	model.part(&PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 3.2, 0.0)), size: Vec3::new(20.0, 0.4, 20.0), color: [40; 3], material: 272, ..Default::default() });
	let base = Sun::lit(crate::scene::extract::extract(&model.into_document()));
	// the shadow's +X edge: the plate's underside middle 3 studs along -SUN, 10 studs on along X
	let edge = -SUN * (3.0 / SUN.y) * Vec3::new(1.0, 0.0, 1.0) + Vec3::X * 10.0;
	let view = ViewRequest { width: 512, height: 512, camera: CameraSpec::LookAt { eye: [edge.x, 40.0, edge.z - 0.05], target: edge.into(), fov: 10.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
	let width = |softness: f32| {
		let mut scene = base.clone();
		scene.environment.shadow_softness = softness;
		let (images, _) = sun.renderer.render(&scene, std::slice::from_ref(&view)).unwrap();
		let profile: Vec<(f32, f32)> = (0..241).map(|step| edge.x - 3.0 + step as f32 * 0.025).map(|x| (x, Sun::level(&images[0], &view, Vec3::new(x, 0.0, edge.z), 1))).collect();
		let (low, high) = profile.iter().fold((f32::MAX, f32::MIN), |(low, high), &(_, level)| (low.min(level), high.max(level)));
		let at = |share: f32| profile.iter().find(|&&(_, level)| (level - low) / (high - low) > share).map(|&(x, _)| x).unwrap();
		(at(0.9) - at(0.1)).abs()
	};
	let widths: Vec<(f32, f32, f32)> = [(0.1f32, 0.45f32), (0.2, 0.6), (0.4, 0.825), (0.8, 0.85)].into_iter().map(|(softness, client)| (softness, width(softness), client)).collect();
	assert!(widths.iter().all(|&(_, ours, client)| (ours - client).abs() <= 0.1), "the edge's 10-90 % width by ShadowSoftness (softness, ours, the client's): {widths:?}");
}

/// The client draws the sun's first map one sample a texel along the world's Z here (SUN_FIRST_SQUARE), so a shadow's edge steps
/// over the floor as that grid's texels fall: 6 x 0.2 x 6 plates 6 studs over a floor, turned 0, 30 and 45 degrees, ClockTime
/// 14.5, Brightness 2, the sun alone. (turn, x, z, the client's level) at 1/4, 1/2 and 3/4 along each edge of the shadow, 0.1
/// studs inside and outside where the geometry puts it, the mean of 3 x 3 pixels; the points were set by that rule alone.
/// Recording: studio-automation obj-board/side/shadow-probe, plate-h6-yaw0, -yaw30 and -yaw45. With four samples a texel along
/// another axis r-object was 4.2 levels off on average and 19 at most, with the client's grid 0.7 and 6.2.
#[test]
fn a_plates_shadow_edges_lie_where_the_clients_first_map_puts_them() {
	const EDGES: [(f32, f32, f32, f32); 72] = [
		(0.0, 1.704, -0.456, 47.7), (0.0, 1.504, -0.456, 127.3), (0.0, 1.704, -1.956, 54.3), (0.0, 1.504, -1.956, 128.3),
		(0.0, 1.704, -3.456, 48.3), (0.0, 1.504, -3.456, 131.0), (0.0, 3.257, -4.921, 58.9), (0.0, 3.257, -5.121, 144.1),
		(0.0, 4.757, -4.921, 70.1), (0.0, 4.757, -5.121, 144.2), (0.0, 6.257, -4.921, 55.7), (0.0, 6.257, -5.121, 138.1),
		(0.0, 7.657, -3.521, 70.3), (0.0, 7.857, -3.521, 143.7), (0.0, 7.657, -2.021, 70.1), (0.0, 7.857, -2.021, 140.4),
		(0.0, 7.657, -0.521, 82.7), (0.0, 7.857, -0.521, 140.6), (0.0, 6.104, 0.944, 52.0), (0.0, 6.104, 1.144, 141.9),
		(0.0, 4.604, 0.944, 38.0), (0.0, 4.604, 1.144, 133.4), (0.0, 3.104, 0.944, 54.3), (0.0, 3.104, 1.144, 136.6),
		(30.0, 6.519, -4.77, 76.6), (30.0, 6.692, -4.87, 142.1), (30.0, 7.269, -3.471, 75.8), (30.0, 7.442, -3.571, 136.6),
		(30.0, 8.019, -2.172, 75.6), (30.0, 8.192, -2.272, 138.9), (30.0, 7.506, -0.26, 75.3), (30.0, 7.606, -0.086, 150.1),
		(30.0, 6.207, 0.49, 55.2), (30.0, 6.307, 0.664, 139.9), (30.0, 4.908, 1.24, 59.0), (30.0, 5.008, 1.414, 143.8),
		(30.0, 2.842, 0.793, 62.8), (30.0, 2.669, 0.893, 133.4), (30.0, 2.092, -0.506, 64.1), (30.0, 1.919, -0.406, 131.7),
		(30.0, 1.342, -1.805, 63.8), (30.0, 1.169, -1.705, 140.4), (30.0, 1.855, -3.717, 35.1), (30.0, 1.755, -3.891, 136.4),
		(30.0, 3.154, -4.467, 51.0), (30.0, 3.054, -4.641, 142.4), (30.0, 4.453, -5.217, 65.0), (30.0, 4.353, -5.391, 147.2),
		(45.0, 5.747, -5.132, 63.9), (45.0, 5.889, -5.274, 139.0), (45.0, 6.808, -4.072, 75.8), (45.0, 6.949, -4.213, 137.0),
		(45.0, 7.869, -3.011, 68.7), (45.0, 8.01, -3.152, 139.3), (45.0, 7.869, -1.031, 45.4), (45.0, 8.01, -0.89, 133.4),
		(45.0, 6.808, 0.03, 64.0), (45.0, 6.949, 0.171, 147.4), (45.0, 5.747, 1.09, 66.6), (45.0, 5.889, 1.232, 149.2),
		(45.0, 3.614, 1.155, 65.8), (45.0, 3.473, 1.297, 132.2), (45.0, 2.553, 0.095, 63.6), (45.0, 2.412, 0.236, 128.6),
		(45.0, 1.493, -0.966, 50.6), (45.0, 1.351, -0.825, 134.4), (45.0, 1.493, -2.946, 31.3), (45.0, 1.351, -3.087, 139.7),
		(45.0, 2.553, -4.006, 39.2), (45.0, 2.412, -4.148, 141.8), (45.0, 3.614, -5.067, 62.0), (45.0, 3.473, -5.209, 146.9),
	];
	let sun = Sun::new();
	let view = ViewRequest { width: 640, height: 360, camera: CameraSpec::LookAt { eye: [-0.088_096_43, 13.0, -13.000_545], target: [4.603_962, 0.0, -1.955_882], fov: 40.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
	let mut off = Vec::new();
	for turn in [0.0f32, 30.0, 45.0] {
		let mut model = ModelBuilder::new("Plate");
		model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(300.0, 1.0, 300.0), color: [204; 3], material: 272, ..Default::default() });
		model.part(&PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 6.1, 0.0)) * Affine3A::from_rotation_y(turn.to_radians()), size: Vec3::new(6.0, 0.2, 6.0), color: [128; 3], material: 272, ..Default::default() });
		let mut scene = Sun::lit(crate::scene::extract::extract(&model.into_document()));
		scene.environment.clock_time = 14.5;
		let (images, _) = sun.renderer.render(&scene, std::slice::from_ref(&view)).unwrap();
		off.extend(EDGES.iter().filter(|edge| edge.0 == turn).map(|&(_, x, z, client)| (turn, x, z, Sun::level(&images[0], &view, Vec3::new(x, 0.0, z), 3) - client)));
	}
	let mean = off.iter().map(|edge| edge.3.abs()).sum::<f32>() / off.len() as f32;
	let worst: Vec<_> = off.iter().filter(|edge| edge.3.abs() > 8.0).collect();
	assert!(off.len() == 72 && mean <= 1.5 && worst.is_empty(), "{mean:.2} levels off the client's on average; over 8 (turn, x, z, levels): {worst:?}");
}

/// With the sun low the client's map turns to the world's Y (SUN_AXIS_TURN): the plate of the test above 2 studs over the floor at
/// ClockTime 16.5, (x, z, the client's level) by the same rule, from the recording plate-h2-yaw0-clock16.5. The client's
/// sunlit floor is a few levels darker than r-object's at that hour, so the points' common difference is taken out.
#[test]
fn a_low_suns_shadow_edges_lie_where_the_clients_turned_map_puts_them() {
	const EDGES: [(f32, f32, f32); 24] = [
		(1.928, 0.148, 79.3), (1.728, 0.148, 140.6), (1.928, -1.352, 90.4), (1.728, -1.352, 142.1),
		(1.928, -2.852, 52.1), (1.728, -2.852, 86.7), (3.811, -4.387, 42.6), (3.811, -4.587, 98.0),
		(5.311, -4.387, 48.7), (5.311, -4.587, 100.2), (6.811, -4.387, 48.3), (6.811, -4.587, 99.4),
		(8.211, -2.987, 77.6), (8.411, -2.987, 101.9), (8.211, -1.487, 70.8), (8.411, -1.487, 95.7),
		(8.211, 0.013, 67.7), (8.411, 0.013, 91.1), (6.328, 1.548, 27.1), (6.328, 1.748, 90.4),
		(4.828, 1.548, 33.3), (4.828, 1.748, 94.9), (3.328, 1.548, 33.6), (3.328, 1.748, 101.8),
	];
	let sun = Sun::new();
	let view = ViewRequest { width: 640, height: 360, camera: CameraSpec::LookAt { eye: [13.495_271, 5.0, -3.777_672_5], target: [4.828_427_3, 0.0, -1.351_600_6], fov: 40.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
	let mut model = ModelBuilder::new("Plate");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(300.0, 1.0, 300.0), color: [204; 3], material: 272, ..Default::default() });
	model.part(&PartSpec { name: "Plate".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 2.1, 0.0)), size: Vec3::new(6.0, 0.2, 6.0), color: [128; 3], material: 272, ..Default::default() });
	let mut scene = Sun::lit(crate::scene::extract::extract(&model.into_document()));
	scene.environment.clock_time = 16.5;
	let (images, _) = sun.renderer.render(&scene, std::slice::from_ref(&view)).unwrap();
	let off: Vec<f32> = EDGES.iter().map(|&(x, z, client)| Sun::level(&images[0], &view, Vec3::new(x, 0.0, z), 3) - client).collect();
	let common = off.iter().sum::<f32>() / off.len() as f32;
	let spread = off.iter().map(|level| (level - common).abs()).sum::<f32>() / off.len() as f32;
	assert!(common.abs() <= 8.0 && spread <= 4.3, "{spread:.2} levels off the client's on average beside the {common:.2} they share: {off:.1?}");
}
