// parity-page: measured-rules group="The sun through the light grid"
//! The sun's shade in the light grid far under a caster and beside it, against an unmodified Studio, recorded through its documented
//! scripting API and screen captures (studio-public-api light-grid-reach: high75.luau and high45.luau, two takes each in Edit mode from
//! separate sessions and one on a play test's client, equal to 2 levels of 255; Studio 0.751.0.7511605, graphics quality level 1, whose sun
//! has no shadow maps).

use super::docs_light_tests::scene;
use super::fixture_state::FixtureState;
use super::*;
use crate::scene::{Scene, build::PartSpec};
use glam::{Affine3A, Vec3};

/// A block 64 studs wide and 4 high, alone but for a white screen that fills no voxel: it leans back by 30 degrees, so its point (x, y)
/// reads the grid at (x, y + 3). With a grid that ended 8 studs under the block and 16 beside it the shade stayed black (3 to 4 levels)
/// under the whole block and ended at its edge, and under the lower sun everything from 16 studs beside it on stood at 82, Studio's
/// open screen at 109.
#[test]
fn a_casters_shade_in_the_light_grid_goes_on_far_under_it() {
	let state = FixtureState::new("grid-sun-reach");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let lean = Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(-30.0f32.to_radians()), Vec3::new(72.0, 64.0, 64.0));
	let parts = [
		PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, 122.0, 64.0)), size: Vec3::new(64.0, 4.0, 512.0), color: [90; 3], ..Default::default() },
		PartSpec { cframe: lean, size: Vec3::new(340.0, 160.0 / 30.0f32.to_radians().cos(), 0.05), color: [255; 3], cast_shadow: false, ..Default::default() },
	];
	let view = ViewRequest { width: 1367, height: 618, camera: CameraSpec::LookAt { eye: [72.0, 64.0, 364.0], target: [72.0, 64.0, 64.0], fov: 28.0 }, background: Background::Color([0.0; 3]), bloom: false, quality: Some(1), ..Default::default() };
	// where the screen reads the grid (rows: how high; the caster's underside is at 120) and what Studio shows there
	type Rows<'a> = [(f32, &'a [f32])];
	let high: &Rows = &[(100.0, &[139.0, 8.0, 7.0, 7.0, 122.0, 135.0]), (72.0, &[138.0, 29.0, 13.0, 13.0, 93.0, 135.0]), (44.0, &[136.0, 60.0, 18.0, 18.0, 66.0, 131.0]), (20.0, &[133.0, 82.0, 25.0, 22.0, 49.0, 123.0])];
	let low: &Rows = &[(100.0, &[114.0, 34.0, 7.0, 89.0, 109.0, 108.0]), (72.0, &[113.0, 99.0, 38.0, 30.0, 89.0, 106.0]), (44.0, &[112.0, 111.0, 89.0, 41.0, 47.0, 87.0]), (20.0, &[111.0, 110.0, 106.0, 76.0, 42.0, 58.0])];
	for (name, clock, across, rows) in [("the sun 75 degrees up", 13.0f32, [28.0, 56.0, 72.0, 96.0, 112.0, 128.0], high), ("the sun 45 degrees up", 15.0, [28.0, 72.0, 104.0, 136.0, 168.0, 196.0], low)] {
		let scene = scene(&parts, &[("Brightness", 1.0f32.into()), ("GlobalShadows", true.into()), ("ClockTime", clock.into()), ("GeographicLatitude", 23.5f32.into())], Vec::new());
		let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).unwrap();
		let mut misses = Vec::new();
		for &(height, studio) in rows {
			for (x, &studio) in across.iter().zip(studio) {
				let up = height - 3.0 - 64.0;
				let depth = 300.0 + up * 30.0f32.to_radians().tan() - 0.025 / 30.0f32.to_radians().cos();
				let scale = 309.0 / 14.0f32.to_radians().tan() / depth;
				let (column, row) = ((683.5 + (x - 72.0) * scale) as usize, (309.0 - up * scale) as usize);
				let drawn = f32::from(images[0].rgba[(row * 1367 + column) * 4 + 1]);
				if (drawn - studio).abs() > 5.0 {
					misses.push(format!("({x}, {height}): {drawn}, Studio {studio}"));
				}
			}
		}
		assert!(misses.is_empty(), "{name}: {}", misses.join("; "));
	}
}

/// The grid goes on away from the sun as far as a drawn part reads it, so a panel that falls out of the casters' box in a clip or a
/// live view stands in the same shade as in a picture of that moment alone.
#[test]
fn a_part_that_falls_through_a_casters_shade_takes_the_grid_along() {
	let state = FixtureState::new("grid-sun-falling");
	let renderer = || {
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Renderer::new(crate::render::test_gpu(), assets).expect("a renderer")
	};
	let kept_by = renderer();
	let clips = [("a live view", ClipKept::live(), true), ("a clip", ClipKept::new(), false)];
	for (name, kept, live) in clips {
		let mut greens = Vec::new();
		for (frame, height) in [100.0f32, 60.0, 20.0, 60.0, 100.0].into_iter().enumerate() {
			let parts = [
				PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, 122.0, 64.0)), size: Vec3::new(64.0, 4.0, 64.0), color: [90; 3], ..Default::default() },
				PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, height, 64.0)), size: Vec3::new(24.0, 1.0, 24.0), color: [255; 3], cast_shadow: false, ..Default::default() },
			];
			let mut scene = scene(&parts, &[("Brightness", 1.0f32.into()), ("GlobalShadows", true.into()), ("ClockTime", 13.0f32.into()), ("GeographicLatitude", 23.5f32.into())], Vec::new());
			scene.live = live;
			let view = ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [72.0, height + 15.0, 104.0], target: [72.0, height, 64.0], fov: 28.0 }, background: Background::Color([0.0; 3]), bloom: false, quality: Some(1), ..Default::default() };
			let (mut images, _) = kept_by.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			// (a live view's next grid is built beside its frames)
			let next = kept.live_cache.lock().as_mut().and_then(|cache| cache.grid_next.as_mut()).map(|next| next.wait());
			if next.is_some() {
				(images, _) = kept_by.render_kept(&scene, std::slice::from_ref(&view), &kept).unwrap();
			}
			scene.live = false;
			let (alone, _) = renderer().render(&scene, &[view]).unwrap();
			// (a graphics card rounds a voxel's share by the grid's size, and the live view's is larger: a level apart at most)
			let most = images[0].rgba.iter().zip(&alone[0].rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
			assert!(most <= 1, "{name}, frame {frame}: the panel at {height} is up to {most} levels from a picture of its own");
			greens.push(images[0].rgba[(32 * 64 + 32) * 4 + 1]);
		}
		if live {
			// (the panel gone, the grid stays as it is: nothing else changed)
			let view = ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [72.0, 35.0, 104.0], target: [72.0, 20.0, 64.0], fov: 28.0 }, background: Background::Color([0.0; 3]), bloom: false, quality: Some(1), ..Default::default() };
			let part = |height: f32, size: [f32; 3], cast_shadow: bool| PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, height, 64.0)), size: size.into(), cast_shadow, ..Default::default() };
			let mut scene = scene(&[part(122.0, [64.0, 4.0, 64.0], true), part(20.0, [24.0, 1.0, 24.0], false)], &[("GlobalShadows", true.into()), ("ClockTime", 13.0f32.into())], Vec::new());
			scene.live = true;
			let kept = ClipKept::live();
			let bottom = |scene: &Scene| {
				kept_by.render_kept(scene, std::slice::from_ref(&view), &kept).unwrap();
				kept.live_cache.lock().as_ref().unwrap().geometry.grid_place.unwrap().origin.y
			};
			let with = [bottom(&scene), bottom(&scene)];
			scene.parts.pop();
			assert_eq!((with, bottom(&scene)), ([0.0; 2], 0.0));
		}
		assert!(greens[2] > greens[0] + 5, "{name}: the shade grows lighter on its way down: {greens:?}");
	}
}

/// The sky's shade shares that grid, and a grid that goes on for the sun gives it as Roblox does: the block and the screen above under
/// OutdoorAmbient (128, 128, 128) alone, in a Roblox 0.751 client at graphics quality level 21, whose light under the block
/// is 2 of 255 right under it and 86 a hundred studs down (studio-automation light-grid-sky, two takes). A lit emitter out of the picture
/// has the grid carry the sun.
#[test]
fn the_skys_shade_in_a_grid_that_carries_the_sun_fades_far_under_a_block() {
	let state = FixtureState::new("grid-sky-reach");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let mut model = crate::scene::build::ModelBuilder::new("Docs");
	let lean = Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(-30.0f32.to_radians()), Vec3::new(72.0, 64.0, 64.0));
	model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, 122.0, 64.0)), size: Vec3::new(64.0, 4.0, 512.0), color: [90; 3], ..Default::default() });
	model.part(&PartSpec { cframe: lean, size: Vec3::new(340.0, 160.0 / 30.0f32.to_radians().cos(), 0.05), color: [255; 3], cast_shadow: false, ..Default::default() });
	let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(72.0, 64.0, 32.0)), size: Vec3::ONE, transparency: 1.0, cast_shadow: false, ..Default::default() });
	model.child(holder, rbx_dom_weak::InstanceBuilder::new("ParticleEmitter").with_property("LightInfluence", 1.0f32).with_property("Rate", 0.0f32));
	let root = model.dom.root_ref();
	let grey = rbx_dom_weak::types::Color3::new(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0);
	model.child(root, super::docs_light_tests::lighting(&[("LightingStyle", rbx_dom_weak::types::Enum::from_u32(1).into()), ("GlobalShadows", true.into()), ("OutdoorAmbient", grey.into()), ("ClockTime", 13.0f32.into()), ("GeographicLatitude", 23.5f32.into())], Vec::new()));
	let scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest { width: 1920, height: 1080, camera: CameraSpec::LookAt { eye: [72.0, 64.0, 364.0], target: [72.0, 64.0, 64.0], fov: 28.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).unwrap();
	let across = [32.0f32, 40.0, 48.0, 56.0, 64.0, 72.0, 80.0, 88.0, 96.0, 104.0, 112.0];
	let recorded: [(f32, [f32; 11]); 6] = [
		(100.0, [131.0, 126.0, 87.0, 26.0, 4.0, 2.0, 4.0, 27.0, 88.0, 126.0, 131.0]),
		(84.0, [131.0, 127.0, 103.0, 55.0, 21.0, 10.0, 21.0, 56.0, 103.0, 127.0, 131.0]),
		(68.0, [131.0, 127.0, 110.0, 74.0, 39.0, 25.0, 40.0, 75.0, 110.0, 128.0, 131.0]),
		(52.0, [131.0, 128.0, 114.0, 87.0, 56.0, 43.0, 56.0, 88.0, 115.0, 128.0, 131.0]),
		(28.0, [131.0, 128.0, 119.0, 99.0, 77.0, 66.0, 77.0, 100.0, 119.0, 128.0, 131.0]),
		(12.0, [131.0, 128.0, 121.0, 105.0, 88.0, 80.0, 88.0, 106.0, 121.0, 128.0, 131.0]),
	];
	let mut misses = Vec::new();
	for (height, row) in recorded {
		for (x, studio) in across.into_iter().zip(row) {
			let up = height - 3.0 - 64.0;
			let depth = 300.0 + up * 30.0f32.to_radians().tan() - 0.025 / 30.0f32.to_radians().cos();
			let scale = 540.0 / 14.0f32.to_radians().tan() / depth;
			let (column, line) = ((960.0 + (x - 72.0) * scale) as usize, (540.0 - up * scale) as usize);
			let drawn = f32::from(images[0].rgba[(line * 1920 + column) * 4 + 1]);
			if (drawn - studio).abs() > 5.0 {
				misses.push(format!("({x}, {height}): {drawn}, Studio {studio}"));
			}
		}
	}
	assert!(misses.is_empty(), "{}", misses.join("; "));
}
