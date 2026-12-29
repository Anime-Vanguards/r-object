//! Checks of r-object's own drawing against itself: no Roblox recording or docs back them, so they are no parity case (the
//! parity page's Measured rules row leaves them out). They guard the renderer's internals: depth-of-field layers, the sun's
//! cascade atlas, the quality levels' sample counts and switches, the parts' cluster boxes, a sky of images of unlike shapes
//! or alpha, the shadow of a mesh of its own with vertex alpha, and the order of many see-through things kept across live frames.

use super::blend_order::{Listed, Listing, Thing};
use super::camera::CameraSpec;
use super::culling::Frustum;
use super::docs_parts_tests::view;
use super::documented_tests::{Studio, daylight, lit};
use super::fixture_state::FixtureState;
use super::materials::SMOOTH_PLASTIC;
use super::recorded_many_ties_tests::{SIZE, recorded};
use super::texture_alpha_tests::{Kind, Kit, shadow_scene, split};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

/// The sun at ClockTime 16.2, GeographicLatitude 38, alone (no ambient or environment light), for the cascade check.
struct Sun {
	renderer: Renderer,
	_state: FixtureState,
}

impl Sun {
	fn new() -> Self {
		let state = FixtureState::new("internal");
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), _state: state }
	}

	fn lit(mut scene: Scene) -> Scene {
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale, environment.environment_specular_scale) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
		(environment.clock_time, environment.geographic_latitude, environment.shadow_softness, environment.brightness) = (16.2, 38.0, 0.2, 2.0);
		scene
	}
}

/// Each depth-of-field layer draws what it did when every layer looked through all that blends for its step: the
/// same draws, in blend order, under any steps, a draw past the steps' end in the layer of step 0, none of a step
/// with no layer.
#[test]
fn depth_of_field_layers_draw_what_each_step_holds() {
	let mut seed = 0x51f1_5eedu32;
	let mut random = move |below: u32| {
		seed ^= seed << 13;
		seed ^= seed >> 17;
		seed ^= seed << 5;
		seed % below
	};
	for round in 0..200 {
		let count = random(60) as usize;
		let far_steps: Vec<u8> = (0..count.saturating_sub(random(4) as usize)).map(|_| random(super::post::FAR_STEPS + 1) as u8).collect();
		let mut steps: Vec<u8> = (0..random(6)).map(|_| random(super::post::FAR_STEPS + 1) as u8).collect();
		steps.sort_unstable_by(|a, b| b.cmp(a));
		steps.dedup();
		let looked: Vec<Vec<usize>> = steps.iter().map(|&step| (0..count).filter(|&index| far_steps.get(index).copied().unwrap_or(0) == step).collect()).collect();
		assert_eq!(super::layer_draws(&far_steps, count, &steps), looked, "round {round}");
	}
}

/// A cascade's blurs drawn over its casters' texels alone, into an atlas of those places ([`SunPlace`]),
/// shade every pixel as its whole square drawn does: casters near and far, turned and round, a view whose
/// first cascades hold none of them, one in a scene with no caster at all.
#[test]
fn cascades_drawn_by_their_casters_texels_shade_as_their_whole_squares() {
	use std::sync::atomic::Ordering;
	struct Whole;
	impl Drop for Whole {
		fn drop(&mut self) {
			SUN_ATLAS_WHOLE.store(false, Ordering::Relaxed);
		}
	}
	let sun = Sun::new();
	let scene = |casters: usize, maps: bool| {
		let mut model = ModelBuilder::new("Casters");
		model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(700.0, 1.0, 700.0), color: [255; 3], cast_shadow: false, ..Default::default() });
		let mut seed = 0x2b5e_91d3u32;
		let mut random = move || {
			seed ^= seed << 13;
			seed ^= seed >> 17;
			seed ^= seed << 5;
			seed as f32 / u32::MAX as f32
		};
		for index in 0..casters {
			// most of them within 60 studs of the middle, the rest out to 300
			let spread = if index % 4 == 3 { 300.0 } else { 60.0 };
			let size = Vec3::new(1.0 + random() * 9.0, 1.0 + random() * 14.0, 1.0 + random() * 9.0);
			let at = Vec3::new((random() * 2.0 - 1.0) * spread, size.y / 2.0 + random() * 6.0, (random() * 2.0 - 1.0) * spread);
			let turn = glam::Quat::from_euler(glam::EulerRot::YXZ, random() * 6.0, random() * 0.8, random() * 0.8);
			model.part(&PartSpec { name: format!("Caster{index}"), cframe: Affine3A::from_rotation_translation(turn, at), size, color: [90, 120, 200], shape: (index % 5 == 0).then_some(0), ..Default::default() });
		}
		let mut scene = Sun::lit(crate::scene::extract::extract(&model.into_document()));
		scene.environment.sun_shadow_maps = maps;
		scene
	};
	let look = |eye: [f32; 3], target: [f32; 3], width: u32, height: u32| ViewRequest { width, height, camera: CameraSpec::LookAt { eye, target, fov: 70.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
	let views = [
		look([20.0, 12.0, -30.0], [0.0, 2.0, 0.0], 640, 360),
		look([0.0, 320.0, -10.0], [0.0, 0.0, 0.0], 512, 512),
		// (the casters far behind it or far ahead: none in its first cascades)
		look([-330.0, 6.0, -330.0], [-345.0, 2.0, -345.0], 480, 270),
		look([250.0, 40.0, 250.0], [0.0, 0.0, 0.0], 640, 360),
		ViewRequest { msaa: 1, supersample: 2, ..look([-40.0, 5.0, 10.0], [60.0, 3.0, -20.0], 320, 240) },
	];
	let draw = |scene: &Scene| -> Vec<Vec<u8>> { sun.renderer.render(scene, &views).unwrap().0.into_iter().map(|image| image.rgba).collect() };
	let (some, none) = (scene(48, true), scene(0, true));
	let by_texels = [draw(&some), draw(&none)];
	let whole = {
		let _whole = Whole;
		SUN_ATLAS_WHOLE.store(true, Ordering::Relaxed);
		[draw(&some), draw(&none)]
	};
	for (casters, (texels, whole)) in ["48 casters", "no caster"].into_iter().zip(by_texels.iter().zip(&whole)) {
		for (view, (texels, whole)) in texels.iter().zip(whole).enumerate() {
			let apart = texels.as_chunks::<4>().0.iter().zip(whole.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
			assert_eq!(apart, 0, "{casters}, view {view}: {apart} pixels are not those of the whole squares");
		}
	}
	// (and the maps shade what is seen: without them the views differ)
	let unshaded = draw(&scene(48, false));
	for view in [0, 1, 3, 4] {
		let apart = by_texels[0][view].as_chunks::<4>().0.iter().zip(unshaded[view].as_chunks::<4>().0).filter(|(a, b)| a != b).count();
		assert!(apart > 200, "view {view}: the sun's maps shade {apart} pixels");
	}
}

/// The recorded bars have solid edges at level 16, half coverage at 17 and quarters at 18.
#[test]
fn a_level_draws_its_samples() {
	let at = |quality: Option<u32>, msaa: u32, two: bool| view_samples(&ViewRequest { quality, msaa, ..Default::default() }, two);
	assert_eq!([None, Some(21), Some(18), Some(17), Some(16), Some(1)].map(|quality| at(quality, 4, true)), [4, 4, 4, 2, 1, 1]);
	assert_eq!([1, 2, 3, 4].map(|cap| at(Some(17), cap, true)), [1, 2, 2, 2]);
	assert_eq!([1, 2, 3, 4].map(|cap| at(Some(17), cap, false)), [1, 4, 4, 4]);
	assert_eq!((at(Some(21), 1, true), at(Some(17), 1, true)), (1, 1));
	// a view that asks for 2 itself (a ViewportFrame's picture at level 17)
	assert_eq!((at(None, 2, true), at(None, 2, false), at(Some(16), 2, true)), (2, 4, 1));
}

/// A view without a level draws level 21 under its scene's LightingStyle and PrioritizeLightingQuality, as a Roblox client
/// at 21 does, which is what `--quality 21` draws: with PrioritizeLightingQuality true as before (Realistic's switches are
/// [`Quality::top`]'s); under Realistic with it false local lights per pixel only to 280 studs; under Soft with it false no
/// sun shadow maps.
#[test]
fn a_view_without_a_level_draws_21_under_its_scenes_lighting() {
	use crate::quality::Quality;
	for (soft, prioritize) in [(false, true), (true, true), (false, false), (true, false)] {
		let environment = crate::scene::Environment { lighting_style: if soft { crate::scene::environment::LIGHTING_STYLE_SOFT } else { 0 }, prioritize_lighting_quality: prioritize, ..Default::default() };
		let without = view_quality(&ViewRequest::default(), &environment);
		assert_eq!(without, view_quality(&ViewRequest { quality: Some(21), ..Default::default() }, &environment), "soft {soft}, prioritize {prioritize}");
		assert_eq!(without, Quality::new(21, soft, prioritize));
	}
	let realistic = |prioritize: bool| crate::scene::Environment { prioritize_lighting_quality: prioritize, ..Default::default() };
	assert_eq!(view_quality(&ViewRequest::default(), &realistic(true)), Quality::top());
	assert_eq!(view_quality(&ViewRequest::default(), &realistic(false)).light_reach, [280.0, 300.0]);
}

/// A part's cluster: the box round every part whose middle shares its 128 x 64 x 128-stud cell (`cluster`: a ball's far
/// side follows a part 68 studs off in its cell, of any material, and a bar whose middle is in the cell while it reaches
/// past it; not a part across X = 128 or Y = 64).
#[test]
fn parts_share_the_box_of_their_cell() {
	let instance = |middle: Vec3, size: Vec3| {
		let mut data = InstanceData::zeroed();
		data.part_inverse = Mat4::from(Affine3A::from_scale_rotation_translation(size, glam::Quat::IDENTITY, middle)).inverse().to_cols_array_2d();
		data
	};
	let mut instances = vec![
		instance(Vec3::new(32.0, 32.0, 32.0), Vec3::splat(4.0)),
		instance(Vec3::new(100.0, 32.0, 100.0), Vec3::splat(4.0)),
		// its middle in the cell, reaching past X = 128
		instance(Vec3::new(120.0, 32.0, 32.0), Vec3::new(40.0, 4.0, 4.0)),
		// across X = 128, over Y = 64
		instance(Vec3::new(140.0, 32.0, 32.0), Vec3::splat(4.0)),
		instance(Vec3::new(32.0, 70.0, 32.0), Vec3::splat(4.0)),
	];
	cluster_boxes(&mut instances);
	let cluster = |index: usize| (Vec3::from_slice(&instances[index].cluster_low[..3]), Vec3::from_slice(&instances[index].cluster_high[..3]));
	let shared = (Vec3::new(30.0, 30.0, 30.0), Vec3::new(140.0, 34.0, 102.0));
	for index in 0..3 {
		let (low, high) = cluster(index);
		assert!(low.abs_diff_eq(shared.0, 1e-3) && high.abs_diff_eq(shared.1, 1e-3), "part {index}: {low} {high}");
	}
	assert!(cluster(3).0.abs_diff_eq(Vec3::new(138.0, 30.0, 30.0), 1e-3));
	assert!(cluster(4).1.abs_diff_eq(Vec3::new(34.0, 72.0, 34.0), 1e-3));
}

mod sun_shadow_tests {
	use super::*;
	use glam::DVec3;
	use crate::render::in_draw::{add_outermost, half, SUN_DEPTH_AHEAD, SUN_ROWS, SUN_ROW_FIRST};

	/// Rounding up past a power of two carries into the exponent: 0.99999 is 1, where it came out as 0.5.
	#[test]
	fn a_half_float_rounds_up_to_the_next_power_of_two() {
		for (value, bits) in [(1.0, 0x3c00), (0.5, 0x3800), (0.99999, 0x3c00), (1.9999, 0x4000), (-3.9999, 0xc400), (0.75, 0x3a00)] {
			assert_eq!(half(value), bits, "{value}");
		}
	}

	/// A malformed Lighting can still turn on the sun maps at dusk through EnvironmentDiffuseScale alone.
	#[test]
	fn non_finite_lighting_angles_keep_the_shadow_matrices_finite() {
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 24.0], target: [0.0; 3], fov: 45.0 }.place(None, 640, 360);
		let receiver = culling::Bounds::new((Vec3::splat(-2.0), Vec3::splat(2.0)), Affine3A::IDENTITY);
		let fallback = crate::scene::Environment::default();
		for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
			for (clock, latitude, time, lat) in [
				(19.0, bad, 19.0, fallback.geographic_latitude),
				(bad, 38.0, fallback.clock_time, 38.0),
				(bad, bad, fallback.clock_time, fallback.geographic_latitude),
			] {
				let properties = [("ClockTime", clock.into()), ("GeographicLatitude", latitude.into()), ("EnvironmentDiffuseScale", 1.0f32.into()), ("GlobalShadows", true.into())];
				let part = PartSpec { size: Vec3::splat(4.0), ..Default::default() };
				let lighting = crate::render::docs_light_tests::scene(&[part], &properties, vec![]).environment;
				let light = environment::direct_light(lighting.clock_time, lighting.geographic_latitude, lighting.environment_diffuse_scale);
				assert!(lighting.global_shadows && lighting.sun_shadow_maps && light.strength.max_element() > 0.0);
				let maps = sun_cascades(&camera, 640.0 / 360.0, light.direction, [receiver].into_iter(), lighting.shadow_softness, &SUN_SHADOWS);
				assert!(!maps.is_empty() && maps.iter().all(|map| map.view_proj.is_finite()), "clock {clock}, latitude {latitude}");
				let expected = environment::direct_light(time, lat, 1.0);
				assert_eq!(light.direction, expected.direction);
				assert_eq!(light.strength, expected.strength);
			}
		}
	}

	/// A 256-stud floor with a 4-stud block on it, `posts` 1-stud posts in a ring 40 studs round it, and `far` 1-stud parts
	/// parked (count, height, CastShadow) 2 studs apart along x, as a game parks pooled parts out of sight
	/// (the recorded far-parts places, under the sun alone).
	fn parked_scene(posts: u32, far: Option<(u32, f32, bool)>, block_casts: bool) -> Scene {
		let mut model = ModelBuilder::new("FarParts");
		let block = |name: &str, size: Vec3, at: Vec3, cast_shadow: bool| PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size, color: [163, 162, 165], material: 272, cast_shadow, ..Default::default() };
		model.part(&block("Floor", Vec3::new(256.0, 2.0, 256.0), Vec3::new(0.0, -1.0, 0.0), true));
		model.part(&block("Block", Vec3::splat(4.0), Vec3::new(0.0, 2.0, 0.0), block_casts));
		for index in 1..=posts {
			let angle = index as f32 / posts as f32 * std::f32::consts::TAU;
			model.part(&block("Post", Vec3::ONE, Vec3::new(angle.cos() * 40.0, 0.5, angle.sin() * 40.0), true));
		}
		if let Some((count, height, cast_shadow)) = far {
			for index in 1..=count {
				model.part(&block("Far", Vec3::ONE, Vec3::new(index as f32 * 2.0, height, 0.0), cast_shadow));
			}
		}
		Sun::lit(crate::scene::extract::extract(&model.into_document()))
	}

	/// A single parked part can stay in a small scene's bounds. So can three parked among twenty posts.
	/// Neither should darken the block or cast bands across the floor, with or without CastShadow.
	#[test]
	fn parked_parts_leave_the_suns_shadows_unchanged() {
		let sun = Sun::new();
		let view = ViewRequest { width: 480, height: 270, camera: CameraSpec::LookAt { eye: [0.0, 14.0, -30.0], target: [0.0; 3], fov: 50.0 }, background: Background::Color([0.0, 0.0, 1.0]), bloom: false, ..Default::default() };
		let draw = |scene: &Scene| sun.renderer.render(scene, std::slice::from_ref(&view)).unwrap().0.remove(0);
		for posts in [0, 20] {
			let plain = draw(&parked_scene(posts, None, true));
			let unshadowed = draw(&parked_scene(posts, None, false));
			assert!(plain.rgba != unshadowed.rgba, "the block must cast a visible shadow");
			for far in [(1, 1e9, true), (1, 1e9, false), (3, 1e9, true), (3, 1e9, false), (1, 1e8, true), (1, 1e7, true), (1, 1e6, true)] {
				let parked = draw(&parked_scene(posts, Some(far), true));
				let apart = plain.rgba.as_chunks::<4>().0.iter().zip(parked.rgba.as_chunks::<4>().0).filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 1)).count();
				assert_eq!(apart, 0, "{posts} posts and {far:?} parked (count, height, CastShadow): {apart} pixels differ from the scene without them by more than 1");
			}
		}
	}

	/// The sun's blur as read from the client's shadows (SUN_BLUR_MOST): in the first map ShadowSoftness 0.2 is row 16 of Pascal's triangle, five
	/// texels along the map's rows, the fifth with 0.9787 of its weight there (add_outermost), and four along its columns; from 1 on it is row 48, and eight texels both ways; and in the last map 0.2 draws as 0 does.
	#[test]
	fn the_suns_blur_is_as_wide_along_each_axis_as_measured() {
		let (first, last) = (5.0 / 48.0, 0.5573);
		let (weights, taps) = SunCascade::kernel(first, 0.2);
		let row = [12870.0, 11440.0, 8008.0, 4368.0, 1820.0, 560.0f64];
		assert_eq!(taps, 5);
		for (offset, weight) in weights[0].iter().enumerate() {
			let share = if offset == 5 { 1.0 - 2.0 * 697.0 / 65536.0 } else { 1.0 };
			let expected = row.get(offset).map_or(0.0, |own| share * own / row[0]);
			assert!((f64::from(weight / weights[0][0]) - expected).abs() < 1e-5, "{offset} texels out: {weight}, {expected} expected");
		}
		// (along the columns the middle and two pairs of texels, 64,142 together: each sample's weight as the nearest 32-bit number, and the second texel's share)
		let mut columns = [0.0; 16];
		columns[..3].copy_from_slice(&[12870.0, 11440.0 + 8008.0, 4368.0 + 1820.0].map(|own: f64| (own / 64142.0) as f32));
		columns[9..11].copy_from_slice(&[8008.0f64 / 19448.0, 1820.0 / 6188.0].map(|share| share as f32));
		assert_eq!(weights[1], columns);
		let reach = |softness: f32| {
			let [rows, columns] = SunCascade::kernel(first, softness).0;
			let pairs = columns[1..5].iter().filter(|weight| **weight > 0.0).count();
			(rows.iter().rposition(|weight| *weight > 0.0).unwrap(), 2 * pairs - usize::from(columns[8 + pairs] == 0.0))
		};
		assert_eq!((reach(0.0), reach(0.05), reach(1.0)), ((1, 1), (3, 2), (8, 8)));
		// (a blur of 7 steps: 3,432, 3,003 + 2,002 and 1,001 + 364 of 16,172, the first one last bit more than the nearest 32-bit number and the last one less)
		let seven = SunCascade::kernel(0.784 / 7.0, 0.2).0[1];
		assert_eq!(&seven[..4], &[(3432.0f64 / 16172.0) as f32 + 2.0f32.powi(-26), (5005.0f64 / 16172.0) as f32, (1365.0f64 / 16172.0) as f32 - 2.0f32.powi(-27), 0.0]);
		// (row 2 with its outermost texels as the others' would make the blur under two steps)
		let mut narrow = [2.0, 1.0];
		add_outermost(&mut narrow, 1.0, 1);
		assert_eq!(narrow[0] / narrow[1], f64::from(SUN_BLUR_HARD[0] / SUN_BLUR_HARD[1]));
		assert_eq!(SunCascade::kernel(first, 1.0), SunCascade::kernel(first, 4.0));
		assert_eq!(SunCascade::kernel(last, 0.2), SunCascade::kernel(last, 0.0));
	}

	/// The sun's maps lie side by side in one texture, so four full ones have to fit in the widest the device takes: where that is 4,096
	/// texels the fourth is half as fine, from 8,192 on every map keeps its size.
	#[test]
	fn four_full_sun_maps_fit_the_widest_texture_a_device_takes() {
		let camera = CameraSpec::LookAt { eye: [0.0, 14.0, -30.0], target: [0.0; 3], fov: 50.0 }.place(None, 480, 270);
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let sun = environment::sun_direction(16.2, 38.0);
		let atlas = |limit: u32| {
			let texels = sun_texels_within(SUN_SHADOWS.texels, limit);
			let maps = SunShadowQuality { texels: &texels, ..SUN_SHADOWS };
			let cascades = sun_cascades(&camera, 480.0 / 270.0, sun, [floor].into_iter(), 0.2, &maps);
			let mut places: Vec<SunPlace> = cascades.iter().map(|cascade| SunPlace::whole(cascade.texels)).collect();
			let size = lay_out_sun(&mut places);
			assert!(places.windows(2).all(|pair| pair[1].column == pair[0].column + pair[0].size()[0]), "{places:?}");
			(cascades.iter().map(|cascade| cascade.texels).collect::<Vec<_>>(), size)
		};
		assert_eq!(atlas(4096), (vec![512, 1024, 1024, 1024], (3584, 1024)));
		for limit in [8192, 16384] {
			assert_eq!(atlas(limit), (SUN_SHADOWS.texels.to_vec(), (4608, 2048)));
		}
		let (texels, (width, _)) = atlas(2048);
		assert!(texels.len() == 4 && width <= 2048, "{texels:?} in {width}");
	}

	/// The sun's maps stand and hold depth where the client's do: (the camera's height, looking straight down, its field of view and ShadowSoftness; the map,
	/// its sphere's radius, the studs its depth runs over to either side of 0, and how far towards the sun its sphere's middle lies from the world's origin). Read from the
	/// last bits of the shadows in studio-automation 3d-light/lane-sun-map-1-s020, -1-s100, -2-hard, -3-hard, -4-hard and lane-sun-map-end (its last two).
	#[test]
	fn the_suns_maps_stand_and_hold_depth_as_the_clients() {
		const MAPS: [([f32; 3], usize, [f32; 3]); 7] = [
			([14.0, 50.0, 0.2], 0, [20.0, 52.0, -2.0741]),
			([14.0, 50.0, 1.0], 0, [20.0, 52.0, -1.5682]),
			([60.0, 50.0, 0.0], 1, [42.8014, 74.8014, 10.7003]),
			([150.0, 50.0, 0.0], 2, [133.1598, 165.1598, 0.0]),
			([330.0, 50.0, 0.0], 3, [570.6847, 602.6847, -142.6712]),
			([85.0, 70.0, 0.0], 1, [64.2705, 96.2705, 16.0676]),
			([85.0, 70.0, 0.0], 2, [199.9527, 231.9527, 0.0]),
		];
		let sun = environment::sun_direction(16.5, 38.0);
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		for ([height, fov, softness], index, [radius, span, along]) in MAPS {
			let camera = CameraSpec::LookAt { eye: [0.01, height, 0.0], target: [0.0; 3], fov }.place(None, 2880, 1620);
			let cascades = sun_cascades(&camera, 16.0 / 9.0, sun, [floor].into_iter(), softness, &SUN_SHADOWS);
			let map = cascades.iter().find(|cascade| cascade.index == index).unwrap();
			let found = [map.radius, map.span(), map.center.dot(sun)];
			let near = [2e-4 * radius, 2e-4 * span, 4e-3];
			assert!(found.iter().zip([radius, span, along]).zip(near).all(|((found, expected), near)| (found - expected).abs() <= near), "map {index} from {height} studs up at a field of view of {fov}: {found:?}, {radius}, {span}, {along} expected");
		}
	}

	/// The first map's last 0.3 to 0.4 studs are read from the second one, at ShadowSoftness 0.2: on the floor of studio-automation board/neon-fuzz-00,
	/// -09, -11, -17 and -18 (ClockTime 6.5) the client's step between the two lies there, 30,071 pixels by how far inside the first sphere they are.
	/// The second's is read as far as its end less the same half of the blur's width (recorded_light_tests), 0.05 studs without a softness; the others are taken to be.
	#[test]
	fn a_sun_map_gives_way_just_inside_its_sphere() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let camera = CameraSpec::LookAt { eye: [14.0, 9.0, 18.0], target: [0.0, 3.0, 0.0], fov: 50.0 }.place(None, 640, 360);
		let cascades = sun_cascades(&camera, 16.0 / 9.0, environment::sun_direction(6.5, 38.0), [floor].into_iter(), 0.2, &SUN_SHADOWS);
		assert_eq!(cascades.iter().map(|cascade| cascade.index).collect::<Vec<_>>(), [0, 1, 2, 3]);
		for cascade in &cascades {
			let inside = cascade.radius - cascade.holds;
			assert!((0.37..0.4).contains(&inside), "map {}: {inside}", cascade.index);
		}
		// (so the sphere it is read in goes through the camera)
		assert!((camera.stand().distance(cascades[0].center) - cascades[0].holds).abs() < 1e-4);
	}

	/// The largest atlas a view can take: what surfaces read of four maps wholly covered by casters is 4352 x 2048 at most, looking along
	/// the sun's rays near the floor, which the shadow cache's room holds. Across them the reach cuts the last map's rows, by more or less
	/// as the camera moves within that map's step of 256 texels, 115 studs at this field of view: its middle, 600 studs ahead, goes to
	/// 657 studs ahead of an eye at 80 and to 546 ahead of one at 85.
	#[test]
	fn the_shadow_caches_room_holds_the_largest_sun_atlas() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let atlas = |back: f32, forward: Vec3, sun: Vec3| {
			let eye = Vec3::new(0.0, 5.0, back);
			let camera = CameraSpec::LookAt { eye: eye.to_array(), target: (eye + forward * 10.0).to_array(), fov: 20.0 }.place(None, 512, 512);
			let cascades = sun_cascades(&camera, 1.0, sun, [floor].into_iter(), 0.2, &SUN_SHADOWS);
			assert_eq!(cascades.len(), 4);
			lay_out_sun(&mut cascades.iter().map(|cascade| SunPlace::whole(cascade.texels).within(cascade.read)).collect::<Vec<_>>())
		};
		assert_eq!(atlas(80.0, Vec3::NEG_Z, Vec3::Y), (4352, 1024));
		assert_eq!(atlas(85.0, Vec3::NEG_Z, Vec3::Y), (4352, 1152));
		let sun = environment::sun_direction(16.2, 38.0);
		let (width, height) = atlas(0.0, -sun, sun);
		assert_eq!((width, height), (4352, 2048));
		assert!(u64::from(width) * u64::from(height) * 8 <= 144 << 20);
	}

	/// Even a part in the sun's column cannot stretch its depth range past where a shadow reaches the floor.
	/// Check the matrices themselves so a scene that happens to round to the same colours still exercises the fit.
	#[test]
	fn distant_parts_cannot_move_the_suns_depth_passes() {
		let camera = CameraSpec::LookAt { eye: [0.0, 14.0, -30.0], target: [0.0; 3], fov: 50.0 }.place(None, 480, 270);
		let (low, high) = (Vec3::new(-128.0, -2.0, -128.0), Vec3::new(128.0, 4.0, 128.0));
		let floor = culling::Bounds::new((low, high), Affine3A::IDENTITY);
		let sun = environment::sun_direction(16.2, 38.0);
		let fit = |boxes: &[culling::Bounds]| sun_cascades(&camera, 480.0 / 270.0, sun, boxes.iter().copied(), 0.2, &SUN_SHADOWS);
		let plain = fit(&[floor]);
		assert!(!plain.is_empty());
		for point in [Vec3::Y * 1e9, sun * 1e9] {
			let far = culling::Bounds::new((Vec3::splat(-0.5), Vec3::splat(0.5)), Affine3A::from_translation(point));
			let parked = fit(&[far, floor]);
			assert_eq!(parked.len(), plain.len());
			for cascade in &plain {
				let other = parked.iter().find(|other| other.index == cascade.index).unwrap();
				assert_eq!(cascade.view_proj, other.view_proj);
				assert_eq!((cascade.reach, cascade.far), (other.reach, other.far));
			}
		}
	}

	/// Every map's texels lie at whole texels from the world's origin, to a twentieth of the 256 steps a lookup takes between two of them, whatever the hour
	/// and wherever the camera stands near it. Worked out in 32 bits, from an eye 2,000 studs towards the sun, they lay up to half a step off.
	#[test]
	fn the_suns_maps_keep_their_texels_at_whole_ones_from_the_origin() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		for hour in 0..40 {
			let sun = environment::sun_direction(6.7 + hour as f32 * 0.27, 38.0);
			let eye = Vec3::new((hour * 37 % 97) as f32 - 48.0, 1.0 + (hour * 5 % 23) as f32, (hour * 53 % 89) as f32 - 44.0);
			let camera = CameraSpec::LookAt { eye: eye.to_array(), target: (eye + Vec3::new(0.3, -0.4, 1.0)).to_array(), fov: 50.0 }.place(None, 640, 360);
			let up = if sun.y.abs() > SUN_AXIS_TURN { DVec3::Z } else { DVec3::Y };
			let cascades = sun_cascades(&camera, 640.0 / 360.0, sun, [floor].into_iter(), 0.2, &SUN_SHADOWS);
			assert_eq!(cascades.len(), 4, "hour {hour}");
			for cascade in &cascades {
				let point = (eye + Vec3::new(3.0, -1.0, 7.0)).as_dvec3();
				let texel = cascade.apart();
				let place = cascade.view_proj.as_dmat4().project_point3(point);
				let towards = sun_from(cascade.center, sun, up.as_vec3());
				let across = up.cross(towards).normalize();
				let axes = [across, towards.cross(across)];
				for (axis, clip) in axes.into_iter().zip([place.x, place.y]) {
					let off = clip * 0.5 * f64::from(cascade.texels) - axis.dot(point) / texel;
					let steps = (off - off.round()) * 256.0;
					assert!(steps.abs() <= 0.05, "hour {hour}, map {}: {steps:.3} steps off", cascade.index);
				}
			}
		}
	}

	/// Texels of the client's first sun map whose middle lies within 0.002 texels of a caster's edge: the camera (eye, target, field of view), ClockTime,
	/// latitude, two corners of the edge and one behind it, the texel by its place in whole ones from the world's origin, and whether the caster covers it.
	/// Read from the shadow round it on the scene board's recordings of shadows/fuzz-04 and -26, shapes/wedge-shape-long, coplanar/order-minus-x-red-first,
	/// tricks/surfacesel-in-part-sun, shadows/thin-roof-0.2, highlight/adorn-box-ontop-True-halfwall and shapes/fuzz-20.
	type EdgeTexel = (([f32; 3], [f32; 3], f32), [f32; 2], [[f32; 3]; 3], [f64; 2], bool);
	const EDGE_TEXELS: [EdgeTexel; 8] = [
		(([6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 55.0), [16.02, 38.0], [[3.77164, 3.8900235, -0.6962088], [3.794827, 1.7853483, 0.070214756], [1.0883598, 1.4299766, -0.82379127]], [7.0, 35.0], true),
		(([6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 55.0), [10.28, 38.0], [[1.6480503, 2.9201026, -0.83241624], [3.461254, 3.690466, 1.2956891], [1.7719498, 5.2998977, 2.1524162]], [-13.0, -1.0], true),
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [14.5, 38.0], [[-11.389613, 0.9, -16.4404], [11.553444, 1.1, 16.325684], [11.389613, 0.9, 16.4404]], [-10.0, 3.0], true),
		(([-20.0, 2.0, 10.0], [-20.0, 2.0, 0.0], 33.3985), [14.5, 38.0], [[-17.0, 4.0, 0.0], [-17.0, 0.0, 0.0], [-21.0, 0.0, -0.4]], [124.0, -27.0], false),
		(([5.0, 4.0, 7.0], [0.0, 1.5, 0.0], 50.0), [14.5, 0.0], [[1.5, 0.5, -0.75], [1.5, 1.5, -0.75], [-1.5, 0.5, 0.75]], [-15.0, -9.0], false),
		(([6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 55.0), [14.5, 38.0], [[-3.0, 4.1, -3.0], [3.0, 4.1, -3.0], [-3.0, 3.9, 3.0]], [-43.0, -29.0], true),
		(([5.0, 4.0, 7.0], [0.0, 1.5, 0.0], 50.0), [14.5, 38.0], [[-0.3, 4.0, 2.85], [2.7, 4.0, 2.85], [-0.3, 0.0, 3.15]], [-22.0, 18.0], false),
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [14.5, 38.0], [[4.6783867, 2.261164, 1.5553206], [4.5735884, 4.0073752, 3.6511886], [2.2416131, 1.858836, 5.3246794]], [-52.0, 21.0], true),
	];

	/// Where a caster's corner lies in a sun map along its two axes, in 1/256 of a texel from the world's origin: put on a step as mesh.wgsl `sun_corner` puts it, and before that.
	fn corner_steps(map: &SunCascade, sun: Vec3, up: Vec3, corner: Vec3) -> [[f64; 2]; 2] {
		let towards = sun_from(map.center, sun, up);
		let across = up.as_dvec3().cross(towards).normalize();
		// (added in the shader's order)
		let rows = map.casters;
		let clip = ((rows.w_axis + rows.x_axis * corner.x) + rows.y_axis * corner.y) + rows.z_axis * corner.z;
		let [half, column, row, share] = map.corners();
		[(across, clip.x, column), (towards.cross(across), clip.y, row)].map(|(axis, clip, first)| {
			let exact = axis.dot(corner.as_dvec3()) / map.apart() * 256.0;
			let put = f64::from(((clip * share * half + first) * 256.0).round_ties_even()) - f64::from(first) * 256.0;
			// (the world's origin lies at a whole texel)
			[put + ((exact - put) / 256.0).round() * 256.0, exact]
		})
	}

	/// Corners of casters that lie within 0.03 of the middle between two of the steps a card rounds them to in one of the client's sun maps, and the step each took: the camera (eye,
	/// target, field of view), ClockTime and ShadowSoftness, the map, 0 for its columns and 1 for its rows, the corner, and the step in 1/256 of a texel from the world's origin.
	/// Read from the shadows beside them: the first eight on the scene board's recordings of shapes/fuzz-23 and -17, surfaces/studs-transparent-0.5 (two), neon/fuzz-14,
	/// shadows/fuzz-02, shadows/self-shadow-L and shapes/wedge-shape, then at the poles of studio-automation 3d-light/lane-sun-map-1-s005 (its fourth from
	/// lane-sun-map-1-s020), lane-sun-map-2-hard, lane-cam-2-fov70, -fov35 and -top40, lane-cam-3-fov20 and lane-sun-map-3-hard, and last the floor's far corner under the
	/// close-ups 3d-light/lane-grain-a, -b, -c and -e, 57 studs out, which tilts the whole floor in the map. (The board draws 644 x 404 pixels and keeps the
	/// 640 x 360 in the middle; the poles were drawn 2,880 x 1,620.)
	type CornerStep = (([f32; 3], [f32; 3], f32), [f32; 2], usize, usize, [f32; 3], i32);
	const CORNER_STEPS: [CornerStep; 30] = [
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [14.5, 0.2], 0, 0, [4.353043, 3.1015255, 0.4240743], -13128),
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [14.5, 0.2], 0, 1, [-0.15217826, 2.9742231, 1.2026988], 1352),
		(([3.2, 4.5, 4.2], [0.0, 1.5, 0.0], 50.0), [14.5, 0.2], 0, 0, [2.0, 0.0, -2.0], -3899),
		(([3.2, 4.5, 4.2], [0.0, 1.5, 0.0], 50.0), [14.5, 0.2], 0, 0, [-2.0, 0.0, 2.0], 3899),
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [12.0, 0.2], 0, 0, [1.911421, 1.9628156, 2.185694], -4698),
		(([6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 55.0), [15.5, 0.4], 0, 1, [0.46124077, 1.6272082, 1.2148201], 3020),
		(([6.0, 7.0, 9.0], [0.0, 0.5, 0.0], 55.0), [14.5, 0.2], 0, 0, [-32.0, 0.0, -32.0], 56755),
		(([7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0), [14.5, 0.2], 0, 1, [1.0, 2.0, 1.0], 1778),
		(([0.01, 14.0, 0.0], [0.0; 3], 50.0), [16.5, 0.05], 0, 0, [3.3215, 0.0, -5.685], -11254),
		(([0.01, 14.0, 0.0], [0.0; 3], 50.0), [16.5, 0.05], 0, 1, [-9.5625, 2.25, -0.032000005], -3241),
		(([0.01, 14.0, 0.0], [0.0; 3], 50.0), [16.5, 0.2], 0, 1, [3.208, 2.25, 10.650499], 5334),
		(([0.01, 14.0, 0.0], [0.0; 3], 50.0), [16.5, 0.05], 0, 1, [-3.0585, 2.25, 1.678], 2042),
		(([0.01, 14.0, 0.0], [0.0; 3], 50.0), [16.5, 0.05], 0, 0, [-2.8105001, 0.0, 4.8925], 9717),
		(([0.01, 60.0, 0.0], [0.0; 3], 50.0), [16.5, 0.0], 1, 0, [-22.2185, 0.0, -12.678], -41797),
		(([0.01, 40.0, 0.0], [0.0; 3], 70.0), [16.5, 0.0], 1, 0, [-21.787, 0.0, -23.6435], -43808),
		(([0.01, 42.0, 0.0], [0.0; 3], 35.0), [16.5, 0.0], 1, 1, [-7.171, 5.0, 6.786], 4782),
		(([0.01, 40.0, 0.0], [0.0; 3], 50.0), [16.5, 0.0], 1, 0, [-6.778, 0.0, -11.6605], -29987),
		(([0.01, 42.0, 0.0], [0.0; 3], 35.0), [16.5, 0.0], 1, 0, [8.4335, 0.0, 10.977], 43628),
		(([0.01, 42.0, 0.0], [0.0; 3], 35.0), [16.5, 0.0], 1, 0, [-7.458, 0.0, 16.6415], 47604),
		(([0.01, 110.0, 0.0], [0.0; 3], 20.0), [16.5, 0.0], 2, 0, [-6.778, 0.0, -10.1975], -15842),
		(([0.01, 110.0, 0.0], [0.0; 3], 20.0), [16.5, 0.0], 2, 0, [-7.8315, 0.0, -31.651], -44326),
		(([0.01, 110.0, 0.0], [0.0; 3], 20.0), [16.5, 0.0], 2, 0, [7.6854997, 0.0, 29.0135], 40818),
		(([0.01, 110.0, 0.0], [0.0; 3], 20.0), [16.5, 0.0], 2, 0, [7.297, 0.0, 32.1465], 44780),
		(([0.01, 110.0, 0.0], [0.0; 3], 20.0), [16.5, 0.0], 2, 0, [-6.1795, 0.0, 27.63], 33922),
		(([0.01, 150.0, 0.0], [0.0; 3], 50.0), [16.5, 0.0], 2, 0, [-56.6775, 0.0, -39.7765], -52743),
		(([0.01, 150.0, 0.0], [0.0; 3], 50.0), [16.5, 0.0], 2, 0, [20.272, 0.0, -50.342003], -42338),
		(([1.46, 1.2, 1.0], [1.45, 0.0, 1.0], 50.0), [16.5, 0.0], 0, 1, [40.0, 0.0, 40.0], 25253),
		(([1.46, 1.2, 1.0], [1.45, 0.0, 1.0], 50.0), [16.5, 0.2], 0, 1, [40.0, 0.0, 40.0], 25253),
		(([1.46, 1.6, 1.0], [1.45, 0.0, 1.0], 40.0), [16.5, 0.0], 0, 1, [40.0, 0.0, 40.0], 25253),
		(([1.46, 1.7, 1.0], [1.45, 0.0, 1.0], 50.0), [16.5, 0.0], 0, 1, [40.0, 0.0, 40.0], 25253),
	];

	/// A caster's corner next to the middle between two steps goes to the one it goes to in the client's map ([`CORNER_STEPS`]), which hangs on where that map lies in its
	/// texture and on the last bits of the client's own matrix ([`sun_casters`], [`SunCascade::corners`]). With the first map at column and row 0 five of
	/// its corners go the other way, at 1,024 four others; with axes in 64 bits two of the second map's do, and with the map's radius in 32 bits the seventh. The last four
	/// tell the order of the sums and the size of the first map ([`sun_caster_side`]): with the shift added last the last but one goes the other way.
	#[test]
	fn a_casters_corner_takes_the_step_it_takes_in_the_clients_sun_map() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		for (index, ((eye, target, fov), [hour, softness], map, side, corner, step)) in CORNER_STEPS.into_iter().enumerate() {
			let (fov, width, height) = if index < 8 { (2.0 * ((fov * 0.5).to_radians().tan() * 404.0 / 360.0).atan().to_degrees(), 644, 404) } else { (fov, 2880, 1620) };
			let camera = CameraSpec::LookAt { eye, target, fov }.place(None, width, height);
			let sun = environment::sun_direction(hour, 38.0);
			let up = if sun.y.abs() > SUN_AXIS_TURN { Vec3::Z } else { Vec3::Y };
			let cascades = sun_cascades(&camera, width as f32 / height as f32, sun, [floor].into_iter(), softness, &SUN_SHADOWS);
			// (a map that no receiver reads isn't among them)
			let map = cascades.iter().find(|cascade| cascade.index == map).expect("the floor reads this map");
			let [put, exact] = corner_steps(map, sun, up, corner.into())[side];
			let past = exact - exact.floor() - 0.5;
			assert!(past.abs() < 0.04, "corner {index} lies {past:.4} of a step past the middle");
			assert_eq!(put, f64::from(step), "corner {index}, {past:.4} of a step past the middle");
		}
	}

	/// A caster's edge falls on the same side of a texel's middle in the sun's first map as in the client's once its corners are put at the nearest 1/256 of a
	/// texel, as the client's graphics card does before it fills a triangle ([`EDGE_TEXELS`], [`SunCascade::corners`]). With the corners where they are, six of the eight come out the other way.
	/// (The scene board draws 644 x 404 pixels and keeps the 640 x 360 in the middle.)
	#[test]
	fn a_casters_edge_covers_the_texels_the_clients_sun_map_does() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		for (index, ((eye, target, fov), [hour, latitude], corners, texel, covered)) in EDGE_TEXELS.into_iter().enumerate() {
			let fov = 2.0 * ((fov * 0.5).to_radians().tan() * 404.0 / 360.0).atan().to_degrees();
			let camera = CameraSpec::LookAt { eye, target, fov }.place(None, 644, 404);
			let sun = environment::sun_direction(hour, latitude);
			let up = if sun.y.abs() > SUN_AXIS_TURN { Vec3::Z } else { Vec3::Y };
			let cascades = sun_cascades(&camera, 644.0 / 404.0, sun, [floor].into_iter(), 0.2, &SUN_SHADOWS);
			let map = &cascades[0];
			let [a, b, behind] = corners.map(|corner| glam::DVec2::from_array(corner_steps(map, sun, up, corner.into()).map(|[put, _]| put / 256.0)));
			let middle = glam::DVec2::from_array(texel) + 0.5;
			let side = |point: glam::DVec2| (b - a).normalize().perp_dot(point - a);
			let inside = side(middle) * side(behind).signum();
			assert!(inside.abs() < 0.003, "texel {index} lies {inside:.4} from the edge");
			assert_eq!(inside > 0.0, covered, "texel {index} lies {inside:.5} inside the edge");
		}
	}

	/// On a floor under a camera that looks straight down, one map gives way to the next on a circle, and the shadows of posts get wider there. (camera's height,
	/// which map ends, how far the circle's middle is from below the camera towards the sun, its radius) from studio-automation 3d-light/lane-sun-map-end and
	/// lane-sun-map-end3, in studs; the last two to 0.3. With the maps' middles not rounded to a quarter of their radius the circles stand round the camera.
	#[test]
	fn the_suns_maps_give_way_where_the_clients_do() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -1.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let sun = environment::sun_direction(16.5, 38.0);
		for (height, index, towards, wide) in [(85.0, 1, 3.0, 53.3), (230.0, 2, 9.5, 165.5)] {
			let camera = CameraSpec::LookAt { eye: [0.01, height, 0.0], target: [0.0; 3], fov: 70.0 }.place(None, 2880, 1620);
			let cascades = sun_cascades(&camera, 2880.0 / 1620.0, sun, [floor].into_iter(), 0.0, &SUN_SHADOWS);
			let map = cascades.iter().find(|cascade| cascade.index == index).unwrap();
			let (flat, middle) = (Vec2::new(sun.x, sun.z).normalize(), Vec2::new(map.center.x, map.center.z));
			let radius = (map.holds * map.holds - map.center.y * map.center.y).sqrt();
			let off = [middle.dot(flat) - towards, middle.perp_dot(flat), radius - wide];
			assert!(off.iter().all(|off| off.abs() <= 1.0), "map {index}, off towards the sun, beside it and in the radius: {off:.2?}");
		}
	}

	/// The client reads its four maps' rows in one texture of 7,680 (SUN_ROW_FIRST), at places worked out in 32 bits. A point's place there is that of the
	/// middle row of its map, a whole number, less the point's rows, over 7,680: the first of the two rounded once and the sum once more, which is what a
	/// recorded edge shows (SUN_ROWS). Maps of another size are read at the filter's own 256 steps a row.
	#[test]
	fn a_point_is_read_on_the_clients_row_of_each_sun_map() {
		// (ground 2,000 studs deep: the camera looks straight down at it from 1.2 studs, so the second map's sphere begins 5 studs under its top, the last's 65, and a
		// map that no surface reaches isn't made)
		let ground = culling::Bounds::new((Vec3::new(-2000.0, -2000.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let sun = environment::sun_direction(16.5, 38.0);
		let camera = CameraSpec::LookAt { eye: [1.46, 1.2, 1.0], target: [1.45, 0.0, 1.0], fov: 50.0 }.place(None, 640, 360);
		let smaller = SunShadowQuality { texels: &[256, 512, 512, 1024], ..SUN_SHADOWS };
		for quality in [&SUN_SHADOWS, &smaller] {
			let cascades = sun_cascades(&camera, 640.0 / 360.0, sun, [ground].into_iter(), 0.2, quality);
			assert_eq!(cascades.len(), 4);
			for (cascade, (first, rows)) in cascades.iter().zip(SUN_ROW_FIRST) {
				let texel = cascade.apart();
				let towards = sun_from(cascade.center, sun, Vec3::Y);
				let up = towards.cross(DVec3::Y.cross(towards).normalize());
				let middle = (up.dot(cascade.center.as_dvec3()) / texel).round();
				for point in [Vec3::new(1.4, 0.0, 1.0), Vec3::new(-3.0, 0.0, 6.5)] {
					let at = cascade.lookup * point.extend(1.0);
					let down = middle - up.dot(point.as_dvec3()) / texel;
					if cascade.texels == SUN_SHADOWS.texels[cascade.index] {
						// (the same 32-bit number: the last digits of the 64-bit sums, 1e-16, are left where it is 0, and two such numbers that differ are 1e-11 apart or more)
						let start = ((first + 0.5 * rows + middle) / SUN_ROWS) as f32;
						assert!((cascade.lookup.w_axis.y - start).abs() <= 1e-12, "map {}: {} for {start}", cascade.index, cascade.lookup.w_axis.y);
						let cells = (f64::from(at.y) - (first + 0.5 * rows + down) / SUN_ROWS) * 2f64.powi(21);
						assert!(cells.abs() <= 0.15, "map {}: {cells:.3} cells off", cascade.index);
						assert_eq!([f64::from(at.z), f64::from(at.w)], [first - 0.5 * (f64::from(cascade.texels) - rows), 15.0], "map {}", cascade.index);
					} else {
						let step = (at.y * 2_097_152.0).floor() * at.w / 16.0;
						let exact = (0.5 * f64::from(cascade.texels) + down) * 256.0;
						assert!((f64::from(step) - exact).abs() <= 0.6 && at.w == 16.0 && at.z == 0.0, "map {}: step {step} for {exact:.2}", cascade.index);
					}
				}
			}
		}
	}

	/// The blur along a map's columns goes by the client's rows (SUN_BLUR_ROWS): the first of them in each of the client's maps falls where 25 falls on its grid, which is
	/// the same every 65 rows, with our wider maps' rows above it counted from more than 0. Maps of another size take the nearest of the filter's 256 steps.
	#[test]
	fn the_suns_blur_reads_columns_on_the_clients_grid_of_rows() {
		// (deep ground, as in the test above: all four maps reach it)
		let ground = culling::Bounds::new((Vec3::new(-2000.0, -2000.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		let sun = environment::sun_direction(16.5, 38.0);
		let camera = CameraSpec::LookAt { eye: [1.46, 1.2, 1.0], target: [1.45, 0.0, 1.0], fov: 50.0 }.place(None, 640, 360);
		let smaller = SunShadowQuality { texels: &[256, 512, 512, 1024], ..SUN_SHADOWS };
		for quality in [&SUN_SHADOWS, &smaller] {
			let cascades = sun_cascades(&camera, 640.0 / 360.0, sun, [ground].into_iter(), 0.2, quality);
			assert_eq!(cascades.len(), 4);
			for (cascade, (_, rows)) in cascades.iter().zip(SUN_ROW_FIRST) {
				let [step, first] = cascade.blur_rows();
				if cascade.texels == SUN_SHADOWS.texels[cascade.index] {
					let above = 0.5 * (cascade.texels as f32 - rows as f32);
					assert!(step == 65.0 && first >= 0.0 && (first + above) % 65.0 == 25.0, "map {}: a step of {step} from {first}", cascade.index);
				} else {
					assert_eq!([step, first.fract() * 65536.0], [256.0, 128.0], "map {}", cascade.index);
				}
			}
		}
	}

	/// Where the texel lines of the client's first map lie round a point far from the world's origin, as shares of a texel along the map's two axes, by ClockTime,
	/// latitude and the side the camera stands on: read from the hard shadow of a tilted square plate over the point (studio-automation fleet-1224
	/// camera/sungrid, most of them good to 0.005).
	type FarLines = [([f32; 3], [f64; 2])];
	const FAR_LINES: [([f32; 3], &FarLines); 3] = [
		([14.5, 38.0, 4.0], &[
			([1e3, 0.0, 0.0], [0.254, 0.633]), ([0.0, 1e3, 0.0], [0.173, 0.109]), ([0.0, 0.0, 1e3], [0.000, 0.891]), ([1e3, 1e3, 1e3], [0.305, 0.687]), ([1e3, 0.0, -1e3], [0.251, 0.599]),
			([-1e3, 0.0, 0.0], [0.746, 0.365]), ([0.0, 0.0, -1e3], [0.999, 0.104]), ([2e3, 0.0, 0.0], [0.509, 0.266]), ([0.0, 2e3, 0.0], [0.345, 0.225]), ([0.0, 0.0, 2e3], [0.000, 0.495]),
			([4e3, 0.0, 0.0], [0.016, 0.535]), ([0.0, 4e3, 0.0], [0.694, 0.451]), ([0.0, 0.0, 4e3], [0.001, 0.128]), ([-4e3, 0.0, 0.0], [0.988, 0.464]), ([0.0, 0.0, -4e3], [0.999, 0.867]),
			([8e3, 0.0, 0.0], [0.029, 0.068]), ([0.0, 8e3, 0.0], [0.388, 0.902]), ([0.0, 0.0, 8e3], [0.003, 0.271]), ([1e4, 0.0, -1e4], [0.158, 0.687]),
			([16e3, 0.0, 0.0], [0.661, 0.682]), ([0.0, 16e3, 0.0], [0.365, 0.542]), ([0.0, 0.0, 16e3], [0.003, 0.352]), ([5e4, 0.0, 0.0], [0.763, 0.630]), ([0.0, 5e4, 0.0], [0.221, 0.617]),
			([0.0, 0.0, 5e4], [0.010, 0.892]), ([1e5, 0.0, 0.0], [0.684, 0.587]), ([0.0, 1e5, 0.0], [0.202, 0.587]), ([0.0, 0.0, 1e5], [0.025, 0.783]),
		]),
		([16.5, 38.0, 4.0], &[
			([1e3, 0.0, 0.0], [0.973, 0.035]), ([0.0, 1e3, 0.0], [0.000, 0.141]), ([0.0, 0.0, 1e3], [0.493, 0.931]), ([0.0, 4e3, 0.0], [0.000, 0.178]), ([0.0, 0.0, 4e3], [0.632, 0.525]),
		]),
		([9.25, 10.0, -4.0], &[
			([1e3, 0.0, 0.0], [0.745, 0.414]), ([0.0, 1e3, 0.0], [0.333, 0.134]), ([0.0, 0.0, 1e3], [0.003, 0.273]), ([4e3, 0.0, 0.0], [0.977, 0.665]), ([0.0, 4e3, 0.0], [0.938, 0.427]),
			([0.0, 0.0, 4e3], [0.005, 0.562]),
		]),
	];

	/// The first map stands where the client's does up to 100,000 studs from the world's origin, in the 39 recorded views above: to 0.03 texels, and as much
	/// more as 32 bits are coarse that far out. With the sun's own direction for the map's axes its lines are up to half a texel off from 1,000 studs on.
	#[test]
	fn the_suns_first_map_keeps_the_clients_texels_far_from_the_origin() {
		for ([clock, latitude, side], views) in FAR_LINES {
			let sun = environment::sun_direction(clock, latitude);
			for (origin, lines) in views {
				let middle = Vec3::from(*origin);
				let floor = culling::Bounds::new((middle - Vec3::new(32.0, 1.0, 32.0), middle + Vec3::new(32.0, 0.0, 32.0)), Affine3A::IDENTITY);
				let camera = CameraSpec::LookAt { eye: (middle + Vec3::new(side, 8.0, -1.5)).to_array(), target: *origin, fov: 26.0 }.place(None, 1288, 808);
				let cascades = sun_cascades(&camera, 1288.0 / 808.0, sun, [floor].into_iter(), 0.0, &SUN_SHADOWS);
				let first = cascades.iter().find(|cascade| cascade.index == 0).unwrap();
				let place = first.view_proj.as_dmat4().project_point3(middle.as_dvec3());
				let within = 0.03 + f64::from(middle.abs().max_element()) * 1.5e-6;
				for (axis, (clip, line)) in [place.x, place.y].into_iter().zip(lines).enumerate() {
					let off = -clip * 0.5 * f64::from(first.texels) - line;
					let off = off - off.round();
					assert!(off.abs() <= within, "{origin:?} at {clock} o'clock, axis {axis}: {off:.3} texels off");
				}
			}
		}
	}

	/// A point's depth in a map goes by the map's own way to the sun ([`sun_from`]), so an open floor far from the world's origin lies at the depth the map holds
	/// of it, to a tenth of what light leaks by (SUN_LEAK). By the sun's direction it lay up to 0.16 studs behind at a million studs up in the first map, which
	/// takes a fifth of the sun there; the client's floor is within 0.4 levels of the one near the origin (scene board camera/far-y-1000000 and far-y-1000).
	#[test]
	fn the_suns_maps_hold_an_open_floor_at_its_own_depth_far_from_the_origin() {
		let sun = environment::sun_direction(14.5, 38.0);
		for middle in [Vec3::ZERO, Vec3::new(1e5, 0.0, 0.0), Vec3::new(0.0, 1e5, 0.0), Vec3::new(-3.3e4, 0.0, 3.3e4)] {
			let floor = culling::Bounds::new((middle - Vec3::new(2000.0, 1.0, 2000.0), middle + Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
			let camera = CameraSpec::LookAt { eye: (middle + Vec3::new(6.0, 8.0, 8.0)).to_array(), target: (middle + Vec3::Y).to_array(), fov: 50.0 }.place(None, 640, 360);
			let cascades = sun_cascades(&camera, 640.0 / 360.0, sun, [floor].into_iter(), 0.2, &SUN_SHADOWS);
			assert_eq!(cascades.len(), 4);
			for cascade in cascades {
				for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
					let point = (cascade.center + side * cascade.radius * 0.9).with_y(middle.y);
					let drawn = f64::from(cascade.drawn(true).0.project_point3(point).z) * 2.0 - 1.0;
					let read = f64::from((SUN_DEPTH_AHEAD - (point - cascade.center).dot(cascade.towards)) / cascade.span());
					assert!((read - drawn).abs() <= 0.1 * 0.0075, "{middle:?}, map {}: {:.3} studs behind", cascade.index, (read - drawn) * f64::from(cascade.span()));
				}
			}
		}
	}

	/// A caster's depth reaches the client's 16 bits (65,535 steps) to a fiftieth of a step, in every map and wherever in its sphere the caster stands: a soft
	/// shadow's edge changes on 5 to 11 % of its pixels when a depth is that little off and falls to the next step. With 1 at the maps' far side they were 0.03 off at the
	/// median in the first map and 0.18 at most.
	#[test]
	fn a_casters_depth_takes_its_step_of_the_suns_maps() {
		let floor = culling::Bounds::new((Vec3::new(-2000.0, -2.0, -2000.0), Vec3::new(2000.0, 0.0, 2000.0)), Affine3A::IDENTITY);
		for hour in 0..40 {
			let sun = environment::sun_direction(6.7 + hour as f32 * 0.27, 38.0);
			let eye = Vec3::new((hour * 37 % 97) as f32 - 48.0, 1.0 + (hour * 5 % 23) as f32, (hour * 53 % 89) as f32 - 44.0);
			let camera = CameraSpec::LookAt { eye: eye.to_array(), target: (eye + Vec3::new(0.3, -0.4, 1.0)).to_array(), fov: 50.0 }.place(None, 640, 360);
			for cascade in sun_cascades(&camera, 640.0 / 360.0, sun, [floor].into_iter(), 0.2, &SUN_SHADOWS) {
				let towards = cascade.towards.as_dvec3().normalize();
				for corner in 0..8 {
					let side = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
					let caster = cascade.center + Vec3::new(side(1), side(2), side(4)) * cascade.radius;
					let exact = (towards.dot(cascade.center.as_dvec3() - caster.as_dvec3()) + f64::from(SUN_DEPTH_AHEAD)) / f64::from(cascade.span());
					// (on a card that leaves the clipping out, and on one that can't)
					for unclipped in [true, false] {
						let (through, [part, more]) = cascade.drawn(unclipped);
						let drawn = (through * caster.extend(1.0)).z * part + more;
						let steps = (f64::from(drawn * 2.0 - 1.0) - exact) * 32767.5;
						assert!(steps.abs() <= 0.02, "hour {hour}, map {}, unclipped {unclipped}: {steps:.3} steps off", cascade.index);
					}
				}
			}
		}
	}
}

/// The moon's weight follows the clock and EnvironmentDiffuseScale, as recorded in a session the rule was not made from.
mod moon_weight_tests {
	use super::*;

	/// (ClockTime, the disc's weight at EnvironmentDiffuseScale 1, and at 0) over a black sky, a Roblox 0.751 client recorded with
	/// our own automation tool (studio-automation ro-sky-1224/takeC), read after the rule was written.
	const RECORDED: [(f32, f32, f32); 18] = [
		(5.6, 1.1838, 1.323), (6.0, 1.1838, 1.323), (6.1, 0.9742, 1.086), (6.2, 0.765, 0.8485), (6.3, 0.557, 0.6124), (6.4, 0.347, 0.3748),
		(6.45, 0.2465, 0.2586), (6.5, 0.1405, 0.1405), (7.0, 0.1405, 0.1405), (10.567, 0.1405, 0.1405), (12.0, 0.1405, 0.1405), (17.4, 0.1405, 0.1405),
		(17.5, 0.1405, 0.1405), (17.55, 0.2394, 0.2522), (17.65, 0.4307, 0.4727), (17.75, 0.6264, 0.6958), (18.0, 1.114, 1.2534), (18.1, 1.1977, 1.3369),
	];

	fn lighting(clock_time: f32, geographic_latitude: f32, environment_diffuse_scale: f32) -> crate::scene::Environment {
		crate::scene::Environment { clock_time, geographic_latitude, environment_diffuse_scale, ..Default::default() }
	}

	#[test]
	fn the_moon_weighs_what_an_unseen_session_recorded() {
		for (clock, whole, none) in RECORDED {
			for (scale, recorded) in [(1.0, whole), (0.0, none)] {
				let weight = moon_weight(&lighting(clock, 41.733, scale));
				assert!((weight - recorded).abs() < 0.003, "{clock} o'clock at EnvironmentDiffuseScale {scale}: {weight}, recorded {recorded}");
			}
		}
	}

	/// At 17:00 the sun is up just short of latitude -66.5 and down past it, where the hour read off its direction is 12 hours
	/// out; the moon's weight is the day's on both sides.
	#[test]
	fn the_moons_hour_is_the_clocks_at_every_latitude() {
		let up = |latitude| environment::sun_direction(17.0, latitude).y > 0.0;
		assert!(up(-66.0) && !up(-90.0));
		for scale in [1.0, 0.5, 0.0] {
			for clock in [17.0, 5.0, 0.0] {
				let north = moon_weight(&lighting(clock, 41.733, scale));
				for latitude in [-66.0, -90.0] {
					assert_eq!(moon_weight(&lighting(clock, latitude, scale)), north, "{clock} o'clock at latitude {latitude}");
				}
			}
			assert!((moon_weight(&lighting(17.0, -90.0, scale)) - 0.1392).abs() < 1e-4);
		}
	}
}

/// One see-through image among five solid ones darkens its own side of the sky alone, whichever it is, with the full sky shader and the
/// lean one.
/// What Roblox shows is held by recorded_sky_alpha_tests' `a_see_through_image_in_front_darkens_its_side_and_its_part_of_a_mirror` and
/// `a_see_through_image_above_darkens_its_side_and_its_part_of_a_mirror`; this checks the sides they don't turn to, and the lean shader.
#[test]
fn one_see_through_image_darkens_its_own_side_alone() {
	let sky = super::recorded_sky_alpha_tests::SkyAlphaTest::new();
	let [solid, half] = [("solid", 255), ("half", 128)].map(|(name, alpha)| sky.image(name, 8, |_| [200, 200, 200, alpha]));
	let look = |target: [f32; 3]| ViewRequest { width: 16, height: 16, camera: CameraSpec::LookAt { eye: [0.0; 3], target, fov: 40.0 }, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() };
	let views = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.01, 1.0, 0.0], [0.01, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]].map(look);
	for lean in [false, true] {
		let renderer = sky.renderer.with_mobile_fast(lean);
		let mut dark_sides = Vec::new();
		for face in 0..6 {
			let mut scene = super::recorded_sky_alpha_tests::under(Scene::default(), &solid);
			scene.environment.sky.as_mut().expect("a sky").skybox[face] = half.clone();
			let (pictures, _) = renderer.render(&scene, &views).unwrap();
			let shown: Vec<u8> = pictures.iter().map(|picture| picture.rgba[(8 * 16 + 8) * 4]).collect();
			let dark: Vec<usize> = (0..6).filter(|&side| shown[side].abs_diff(100) <= 1).collect();
			assert!(dark.len() == 1 && shown.iter().filter(|shown| shown.abs_diff(200) <= 1).count() == 5, "lean {lean}, image {face}: {shown:?}");
			dark_sides.extend(dark);
		}
		dark_sides.sort_unstable();
		assert_eq!(dark_sides, [0, 1, 2, 3, 4, 5], "lean {lean}: a side of its own for each");
	}
}

/// What a solid image's file holds in the place of an alpha dims no mirror, beside a see-through image either.
/// What Roblox shows is held by the mirror balls of the same two tests.
#[test]
fn a_solid_images_fourth_channel_dims_no_mirror() {
	let face = |alpha: u8, has_alpha: bool| environment::SkyFace {
		width: 2,
		height: 2,
		pixels: environment::SkyPixels::Texels { rgba: [200, 200, 200, alpha].repeat(4), radiance: Box::new([1.0; 256]) },
		has_alpha,
	};
	let images = [face(51, true), face(0, false), face(90, false), face(255, false), face(0, false), face(0, false)];
	let alpha = environment::sky_alpha(&images, 8, Vec3::ZERO).expect("one is see-through");
	let mut sides: Vec<f32> = alpha.faces.iter().map(|side| side[4 * 8 + 4].x).collect();
	sides.sort_unstable_by(f32::total_cmp);
	assert!((sides[0] - 0.2).abs() < 1e-3 && sides[1..].iter().all(|&side| side == 1.0), "{sides:?}");
	assert!(environment::sky_alpha(&[(); 6].map(|()| face(0, false)), 8, Vec3::ZERO).is_none(), "six solid ones have none");
}

/// A skybox's images share the widest one's width and the tallest one's height, and a size that holds no more than it has to where
/// their shapes lie far apart.
/// What Roblox shows of such images is held by sky_image_tests' `a_wide_and_a_tall_image_fill_their_sides_of_the_sky` and
/// `the_widest_and_the_tallest_image_fill_their_sides_of_the_sky`; the size r-object keeps them at is its own.
#[test]
fn a_skys_images_share_one_size_within_a_limit() {
	for sizes in [
		[(256, 128), (128, 256), (2, 7), (7, 2), (256, 256), (64, 64)],
		[(17, 5), (300, 40), (1024, 512), (512, 1024), (1, 1), (640, 480)],
		[(4096, 2048), (2048, 4096), (1024, 1024), (512, 512), (256, 256), (4096, 4096)],
	] {
		let widest = sizes.iter().map(|size| size.0).max().unwrap();
		let tallest = sizes.iter().map(|size| size.1).max().unwrap();
		assert_eq!(shared_sky_size(&sizes), (widest, tallest), "{sizes:?}");
	}
	assert_eq!(shared_sky_size(&[(8192, 8192); 6]), (8192, 8192), "images of one size keep it");
	assert_eq!(shared_sky_size(&[(8192, 4096), (64, 64), (1, 1), (1, 1), (1, 1), (8192, 4096)]), (8192, 4096), "as large as the largest");
	for (wide, tall) in [((16384, 1), (1, 16384)), ((65536, 1), (1, 65536)), ((1 << 24, 1), (1, 1 << 24)), ((16384, 3), (2, 5000))] {
		let (width, height) = shared_sky_size(&[wide, tall, (8, 8), (8, 8), (8, 8), (8, 8)]);
		assert!(width >= 1 && height >= 1 && u64::from(width) * u64::from(height) <= SKY_SHARED_TEXELS, "{wide:?} and {tall:?}: {width} x {height}");
	}
	let (width, height) = shared_sky_size(&[(u32::MAX, 1), (1, u32::MAX), (8, 8), (8, 8), (8, 8), (8, 8)]);
	assert!(u64::from(width) * u64::from(height) <= u64::from(u32::MAX), "no more than the largest: {width} x {height}");
}

/// A sky of a very wide and a very tall image draws both over their faces, made in the renderer or ahead of it.
/// What Roblox shows of such images is held by the same two tests of sky_image_tests; these are far past any image of its own.
#[test]
fn a_sky_of_a_wide_and_a_tall_image_draws() {
	let sky = super::sky_image_tests::SkyTest::new();
	let mut scene = super::sky_image_tests::night(sky.solid_at("textures/plain.png", 8, 8, 60), 0, 12.0);
	let images = &mut scene.environment.sky.as_mut().expect("a sky").skybox;
	(images[0], images[1]) = (sky.solid_at("textures/wide.png", 16384, 1, 200), sky.solid_at("textures/tall.png", 1, 16384, 120));
	let look = |target: [f32; 3]| ViewRequest { width: 16, height: 16, camera: CameraSpec::LookAt { eye: [0.0; 3], target, fov: 40.0 }, background: Background::Sky, bloom: false, linear_scale: Some(1.0 / SKY_RADIANCE), ..Default::default() };
	let views = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.01, 1.0, 0.0], [0.01, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]].map(look);
	let assets = || r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, studio_content: Some(sky.content.clone()), ..r_object_assets::AssetConfig::new(sky._state.path()) });
	let gpu = crate::render::test_gpu();
	let prewarm = prewarm::CpuPrewarm::build(&scene, &views, &assets(), gpu.supports_bc());
	assert!(prewarm.stats().has_environment, "the sky is prewarmed");
	let ahead = Renderer::new_with_prewarm(gpu, assets(), Some(prewarm)).expect("a renderer");
	for renderer in [&sky.renderer, &ahead] {
		let (pictures, stats) = renderer.render(&scene, &views).unwrap();
		assert!(stats.missing.is_empty(), "{:?}", stats.missing);
		let mut shown: Vec<u8> = pictures.iter().map(|picture| picture.rgba[(8 * 16 + 8) * 4]).collect();
		shown.sort_unstable();
		assert!(shown.iter().zip([60, 60, 60, 60, 120, 200]).all(|(shown, wanted)| shown.abs_diff(wanted) <= 1), "each image fills its face: {shown:?}");
	}
}

/// A MeshPart's vertex alpha cuts its shadow as its texture's does: whole up to Transparency 0.01, cut past it
/// (fixtures/texture-alpha.luau in a Roblox 0.747 client). r-object cast the full shadow at any vertex alpha.
/// What Roblox shows is held by texture_alpha_tests' `a_file_meshs_vertex_alpha_cuts_its_shadow_under_the_sun` and
/// `a_file_meshs_vertex_alpha_cuts_its_shadow_under_a_lamp`; this checks the same on a mesh of r-object's own.
#[test]
fn a_meshparts_vertex_alpha_cuts_its_shadow_past_opaque_transparency() {
	let kit = Kit::new("shadow-vertex-alpha");
	for lamp in [false, true] {
		let by = if lamp { "a PointLight" } else { "the sun" };
		let draw = |card: Option<(Kind, Option<&str>, f32, bool)>| {
			let (scene, request) = shadow_scene(&kit, card, lamp);
			kit.render(&scene, &request)
		};
		let none = draw(None);
		let opaque = draw(Some((Kind::MeshPart, None, 0.0, false)));
		let (dark, _) = split(&none, &opaque, &draw(Some((Kind::Clear, None, 0.0, false))));
		assert!(dark > 0.95, "{by}, vertex alpha 0 at Transparency 0: {dark} of the card's shadow dark; all of it expected");
		let (_, lit) = split(&none, &opaque, &draw(Some((Kind::Clear, None, 0.3, false))));
		assert!(lit > 0.95, "{by}, vertex alpha 0 at Transparency 0.3: {lit} of the card's shadow lit; all of it expected");
	}
}

/// Under a SurfaceAppearance in AlphaMode Transparency a MeshPart's vertex alpha cuts its shadow at Transparency 0
/// too, though its colour takes it only past scene::OPAQUE_TRANSPARENCY; in Overlay it casts whole there
/// (fixtures/character-transparency.luau "vs" in a Roblox 0.747 client: the quad's cells at vertex alpha 64 and 0
/// under an opaque map cast nothing at 0 and 0.005 in Transparency, all four in Overlay). What Roblox shows is held by
/// texture_alpha_tests' `a_file_meshs_vertex_alpha_cuts_its_shadow_under_a_surface_appearance`; this checks the same on a mesh of
/// r-object's own.
#[test]
fn a_surface_appearances_transparency_cuts_its_shadow_by_the_vertex_alpha_at_0() {
	let kit = Kit::new("sa-vertex-alpha");
	let opaque_map = kit.map(255, 255);
	let draw = |card: Option<(Kind, Option<u32>)>| {
		let (mut scene, request) = shadow_scene(&kit, card.map(|(kind, _)| (kind, None, 0.0, false)), false);
		if let Some((_, Some(mode))) = card {
			let card = scene.parts.iter().position(|part| part.path.ends_with("Card")).unwrap();
			let part = Arc::make_mut(&mut scene.parts[card]);
			part.surface_appearance = Some(crate::scene::SurfaceAppearance {
				pixelated: false,
				color_map: Some(opaque_map.clone()),
				normal_map: None,
				metalness_map: None,
				roughness_map: None,
				texture_pack: None,
				alpha_mode: mode,
				color: Vec3::ONE,
				emissive_mask: None,
				emissive_strength: 1.0,
				emissive_tint: Vec3::ONE,
			});
		}
		kit.render(&scene, &request)
	};
	let none = draw(None);
	let opaque = draw(Some((Kind::MeshPart, None)));
	let (_, lit) = split(&none, &opaque, &draw(Some((Kind::Clear, Some(1)))));
	assert!(lit > 0.95, "vertex alpha 0 under an opaque map in AlphaMode Transparency, Transparency 0: {lit} of the card's shadow lit; all of it expected");
	let (dark, _) = split(&none, &opaque, &draw(Some((Kind::Clear, Some(0)))));
	assert!(dark > 0.95, "vertex alpha 0 under an opaque map in AlphaMode Overlay, Transparency 0: {dark} of the card's shadow dark; all of it expected");
}

/// A cell with something see-through in it that no recording has settles nothing where the view meets it, and changes nothing where it doesn't.
#[test]
fn a_cell_with_what_no_recording_has_leaves_the_order_as_it_was() {
	let camera = CameraSpec::LookAt { eye: [400.0, 2.5, -10.0], target: [400.0, 2.5, 0.0], fov: 50.0 }.place(None, SIZE.0, SIZE.1);
	let frustum = Frustum::new(camera.view_projection(SIZE.0 as f32 / SIZE.1 as f32));
	let thing = |part: u32, place: Vec3, listing: Listing| (place, [place - 0.5, place + 0.5], Thing { draw: part, part, decal: false, middle: place, listing });
	let places = |unknown: Vec3| {
		let parts = [thing(0, Vec3::new(400.0, 2.5, 0.0), Listing::In), thing(1, unknown, Listing::Unknown), thing(2, Vec3::new(400.0, 2.5, 0.0), Listing::In)];
		Listed::of(parts.into_iter()).places(&camera, &frustum, true, 3, Vec::new())
	};
	assert_eq!(places(Vec3::new(400.0, 2.5, 5.0)), None);
	assert_eq!(places(Vec3::new(400.0, 2.5, -200.0)), Some(vec![0, usize::MAX, 1]));
}

/// A live scene with many tied pairs matches a fresh render byte-for-byte across camera moves and moving parts,
/// and a scene with no ties leaves the list unbuilt.
#[test]
fn live_many_ties_matches_fresh_render_byte_for_byte_and_skips_when_nothing_ties() {
	let studio = Studio::without_an_install("many-ties-live");
	let forty = recorded().into_iter().find(|scene| scene.name == "forty").expect("forty scene");
	let mut model = ModelBuilder::new("ManyLive");
	for thing in &forty.things {
		let red = forty.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
		model.part(&PartSpec {
			cframe: thing.frame(),
			size: thing.size,
			color: if red { [255, 13, 13] } else { [13, 26, 255] },
			material: SMOOTH_PLASTIC,
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	let mut scene = lit(model, daylight);
	scene.live = true;
	let kept = super::ClipKept::live();
	for (step, picture) in forty.pictures.iter().enumerate() {
		if step > 0 {
			// Move a non-tied or tied part between frames to exercise incremental live updates.
			let last = scene.parts.len() - 1;
			Arc::make_mut(&mut scene.parts[last]).cframe.translation.z += 0.5;
		}
		let views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: picture.camera(), ..view(Vec3::NEG_Z, 0.0) }];
		let (live_imgs, _) = studio.renderer.render_kept(&scene, &views, &kept).unwrap();
		let (fresh_imgs, _) = studio.renderer.render_kept(&scene, &views, &super::ClipKept::new()).unwrap();
		assert_eq!(live_imgs[0].rgba, fresh_imgs[0].rgba, "step {step}: live render diverged from fresh render");
	}

	// Exercise live_gpu full-edit, cell-crossing, spawn, removal, and post-rebuild move paths against fresh renders.
	let check_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: forty.pictures[0].camera(), ..view(Vec3::NEG_Z, 0.0) }];
	let check_fresh = |scene: &crate::scene::Scene, label: &str| {
		let (live_imgs, _) = studio.renderer.render_kept(scene, &check_views, &kept).unwrap();
		let (fresh_imgs, _) = studio.renderer.render_kept(scene, &check_views, &super::ClipKept::new()).unwrap();
		assert_eq!(live_imgs[0].rgba, fresh_imgs[0].rgba, "{label}: live render diverged from fresh render");
	};
	// Recolour a tied part (full edit in live_gpu).
	Arc::make_mut(&mut scene.parts[0]).color = Vec3::new(0.1, 0.9, 0.2);
	check_fresh(&scene, "live recolour");
	// Resize a tied part (full edit + cell box update in live_gpu).
	Arc::make_mut(&mut scene.parts[1]).size = Vec3::splat(3.5);
	check_fresh(&scene, "live resize");
	// Move a part across a 128-stud CLUSTER_CELL boundary (cell crossing in live_gpu).
	let cross_idx = scene.parts.len() - 1;
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.x += 140.0;
	check_fresh(&scene, "live cell crossing");
	// Spawn a new see-through part at a tied place (layout resize in live_gpu).
	let mut spawned = (*scene.parts[0]).clone();
	spawned.color = Vec3::new(0.9, 0.8, 0.1);
	scene.parts.push(Arc::new(spawned));
	check_fresh(&scene, "live spawn");
	// Remove the spawned part (despawn in live_gpu).
	scene.parts.pop();
	check_fresh(&scene, "live remove");
	// Move after layout rebuild to confirm incremental path remains synced.
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.x -= 140.0;
	check_fresh(&scene, "live move after remove");
	// Toggle a part to a character's see-through part (`drawn_last` via `in_character`), then back.
	Arc::make_mut(&mut scene.parts[cross_idx]).in_character = true;
	check_fresh(&scene, "live drawn_last on");
	Arc::make_mut(&mut scene.parts[cross_idx]).in_character = false;
	check_fresh(&scene, "live drawn_last off");
	// Toggle a part to an untextured ForceField FileMesh (`blends_opaque` at Transparency 0), move it out of view, then restore.
	{
		let p = Arc::make_mut(&mut scene.parts[cross_idx]);
		p.blends_opaque = true;
		p.own_material = Some(crate::cost::FORCEFIELD);
		p.transparency = 0.0;
	}
	check_fresh(&scene, "live blends_opaque in view");
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.z -= 400.0;
	check_fresh(&scene, "live blends_opaque out of view");
	{
		let p = Arc::make_mut(&mut scene.parts[cross_idx]);
		p.cframe.translation.z += 400.0;
		p.blends_opaque = false;
		p.own_material = None;
		p.transparency = 0.4;
	}
	check_fresh(&scene, "live blends_opaque restored");

	// Scene with no ties at all: `listed` must stay completely uninitialized.
	let mut untied = ModelBuilder::new("Untied");
	for i in 0..40usize {
		untied.part(&PartSpec {
			cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, i as f32 * 2.0)),
			size: Vec3::ONE,
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	let mut untied_scene = lit(untied, daylight);
	untied_scene.live = true;
	let untied_kept = super::ClipKept::live();
	let untied_view = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 2.0, -20.0], target: [0.0, 0.0, 40.0], fov: 50.0 }, bloom: false, ..Default::default() }];
	studio.renderer.render_kept(&untied_scene, &untied_view, &untied_kept).unwrap();
	let cache = untied_kept.live_cache.lock();
	assert!(cache.as_ref().expect("live layout").geometry.listed.get().is_none(), "no ties -> list must not be built");
}

/// A non-live clip (`ClipKept::new()`) keeps its list across frames, stays structurally identical to a
/// fresh `Listed` and byte-identical in pixels across moves, cell crossings, solid/see-through flips,
/// decals, character/ForceField unknowns, resizes, material changes, emitters, part swaps, additions,
/// removals, crossing 32 through deltas, older shared geometries, failed frames, >64 untied frames,
/// and ahead-prepared frames.
#[test]
fn clip_many_ties_matches_fresh_render_byte_for_byte_across_mutations_and_32_boundary() {
	let studio = Studio::without_an_install("many-ties-clip");
	let tex_state = FixtureState::new("many-ties-clip-tex");
	let decal_png = tex_state.path().join("decal.png");
	crate::output::write_png(&decal_png, 8, 8, &[255, 220, 40, 200].repeat(64), false).unwrap();
	let decal_uri = super::fixture_state::file_uri(&decal_png);

	let forty = recorded().into_iter().find(|scene| scene.name == "forty").expect("forty scene");
	let mut model = ModelBuilder::new("ManyClip");
	// Parts 0..30 are SmoothPlastic; parts 30..40 are Wood so toggling 30..40 crosses 32 in both
	// directions while keeping `draw_group` (exercising incremental deltas rather than layout rebuilds).
	for (idx, thing) in forty.things.iter().enumerate() {
		let red = forty.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
		model.part(&PartSpec {
			cframe: thing.frame(),
			size: thing.size,
			color: if red { [255, 13, 13] } else { [13, 26, 255] },
			material: if idx < 30 { SMOOTH_PLASTIC } else { 512 },
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	// Extra parts in the same X cell (384..512) for targeted mutation cases.
	let wood_idx = forty.things.len();
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(395.0, -3.0, 2.0)),
		size: Vec3::splat(0.6),
		color: [200, 140, 40],
		material: 512,
		transparency: 0.0,
		cast_shadow: false,
		..Default::default()
	});
	let sp_idx = wood_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(397.0, -3.0, 2.0)),
		size: Vec3::splat(0.6),
		color: [40, 200, 140],
		material: SMOOTH_PLASTIC,
		transparency: 0.0,
		cast_shadow: false,
		..Default::default()
	});
	let decal_idx = sp_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(396.0, 1.5, 1.5)),
		size: Vec3::splat(0.7),
		color: [40, 180, 220],
		material: 512,
		transparency: 0.4,
		cast_shadow: false,
		..Default::default()
	});
	let decal_gain_idx = decal_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(398.0, 1.5, 1.5)),
		size: Vec3::splat(0.7),
		color: [220, 80, 180],
		material: 512,
		transparency: 0.4,
		cast_shadow: false,
		..Default::default()
	});
	// Starts far outside view in Z (same X cell) so moving it into/out of view keeps `draw_group`.
	let unknown_idx = decal_gain_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(396.0, 0.0, -300.0)),
		size: Vec3::splat(0.8),
		color: [180, 40, 220],
		material: 512,
		transparency: 0.4,
		cast_shadow: false,
		..Default::default()
	});
	let mat_idx = unknown_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(394.0, 1.5, 1.5)),
		size: Vec3::splat(0.6),
		color: [160, 220, 60],
		material: 512,
		transparency: 0.4,
		cast_shadow: false,
		..Default::default()
	});
	let swap_a = mat_idx + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(393.0, -2.0, 1.5)),
		size: Vec3::splat(0.6),
		color: [240, 100, 40],
		material: 512,
		transparency: 0.4,
		cast_shadow: false,
		..Default::default()
	});
	let swap_b = swap_a + 1;
	model.part(&PartSpec {
		cframe: Affine3A::from_translation(Vec3::new(399.0, -2.0, 1.5)),
		size: Vec3::splat(0.6),
		color: [60, 120, 240],
		material: 512,
		transparency: 0.0,
		cast_shadow: false,
		..Default::default()
	});

	let mut scene = lit(model, daylight);
	let make_decal = || crate::scene::Decal {
		surface: Default::default(),
		face: 5,
		texture: decal_uri.clone(),
		color: Vec3::ONE,
		transparency: 0.0,
		z_index: 1,
		tiling: None,
		uv_offset: [0.0; 2],
		uv_scale: [1.0; 2],
	};
	Arc::make_mut(&mut scene.parts[decal_idx]).decals.push(make_decal());
	Arc::make_mut(&mut scene.parts[unknown_idx]).in_character = true;

	let side_cam = forty.pictures[1].camera();
	let front_cam = forty.pictures[0].camera();
	let away_cam = CameraSpec::LookAt { eye: [396.0, 20.0, 200.0], target: [396.0, 20.0, 400.0], fov: 50.0 };
	let side_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: side_cam, ..view(Vec3::NEG_Z, 0.0) }];
	let front_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: front_cam, ..view(Vec3::NEG_Z, 0.0) }];
	let away_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: away_cam, ..view(Vec3::NEG_Z, 0.0) }];
	let kept = super::ClipKept::new();

	// Renders one clip frame via `prepare_frame` + `finish_frame` so we inspect the exact `PreparedGeometry`,
	// verify structural equality against a fresh `Listed`, assert rebuild/edit counters, and check pixel parity.
	let check_frame = |scene: &crate::scene::Scene, views: &[ViewRequest], want_rebuilds: u64, want_edits: u64, check_list: bool, label: &str| {
		let before = kept.blend_listed.clip_stats();
		let sky = studio.renderer.prepare_environment(scene);
		let ahead = studio.renderer.prepare_frame(scene, views, sky, &kept).unwrap();
		let casters = ahead.prepared.casters().clone();
		let (pending, mut stats) = studio.renderer.finish_frame(ahead, scene, views, None, Default::default(), (&kept, true), &mut || {}).unwrap();
		let img = pending.into_iter().next().expect("clip view").finish(&mut stats).unwrap();
		let (fresh_imgs, _) = studio.renderer.render_kept(scene, views, &super::ClipKept::new()).unwrap();
		assert_eq!(img.rgba, fresh_imgs[0].rgba, "{label}: clip render diverged from fresh render");
		let after = kept.blend_listed.clip_stats();
		assert_eq!(
			after.rebuilds - before.rebuilds,
			want_rebuilds,
			"{label}: rebuild count delta {} != expected {want_rebuilds} (before={before:?}, after={after:?})",
			after.rebuilds - before.rebuilds
		);
		assert_eq!(
			after.applied_edits - before.applied_edits,
			want_edits,
			"{label}: applied_edits delta {} != expected {want_edits} (before={before:?}, after={after:?})",
			after.applied_edits - before.applied_edits
		);
		if check_list {
			assert_eq!(
				kept.blend_listed.diff_against_fresh(scene, &casters),
				Ok(()),
				"{label}: kept list drifted from fresh Listed"
			);
		}
		(casters, stats)
	};

	// Frame 0: initial 40+ see-through parts (> 32, side camera turns pairs).
	let (casters_0, _) = check_frame(&scene, &side_views, 0, 0, true, "clip frame 0 initial");
	assert_ne!(casters_0.clip_geom_id, 0);
	assert_eq!(kept.blend_listed.clip_stats().builds, 1);

	// Frame 1: solid part slides inside its X cell (`patched = Some`, `Auto -> Move`).
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.x += 0.5;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 1 solid slide");

	// Frame 2: see-through part slides inside its cell (`patched = Some`, `Auto -> Move`).
	Arc::make_mut(&mut scene.parts[0]).cframe.translation.z += 0.2;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 2 trans slide");
	Arc::make_mut(&mut scene.parts[0]).cframe.translation.z -= 0.2;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 2b trans slide back");

	// Frame 3: solid part crosses Y cell boundary (`patched = Some`, `Auto -> Move -> cross`).
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.y += 70.0;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 3 Y cell cross");
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.y -= 70.0;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 3b Y cell cross back");

	// Frame 4: solid part crosses X cell boundary (`patched = None` -> `Rebuild`).
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.x -= 140.0;
	check_frame(&scene, &side_views, 1, 0, true, "clip frame 4 X cell cross");
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.x += 140.0;
	check_frame(&scene, &side_views, 1, 0, true, "clip frame 4b X cell cross back");

	// Frame 5-6: Wood part flips solid -> see-through -> solid (`patched = Some`, `Auto -> Full`).
	Arc::make_mut(&mut scene.parts[wood_idx]).transparency = 0.4;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 5 wood solid->trans");
	Arc::make_mut(&mut scene.parts[wood_idx]).transparency = 0.0;
	check_frame(&scene, &side_views, 0, 1, true, "clip frame 6 wood trans->solid");

	// Frame 7-8: SmoothPlastic part flips solid -> see-through -> solid (`patched = None` -> `Rebuild`).
	Arc::make_mut(&mut scene.parts[sp_idx]).transparency = 0.4;
	check_frame(&scene, &side_views, 1, 0, true, "clip frame 7 sp solid->trans");
	Arc::make_mut(&mut scene.parts[sp_idx]).transparency = 0.0;
	check_frame(&scene, &side_views, 1, 0, true, "clip frame 8 sp trans->solid");

	// Case 1: see-through part with listed Decal moves inside cell (F4: O(1) Auto->Move delta, zero rebuilds),
	// and another see-through part gains a listed Decal (draw count 1 -> 2 rebuild, then moves via Auto->Move delta).
	let decal_before = kept.blend_listed.clip_stats();
	Arc::make_mut(&mut scene.parts[decal_idx]).cframe.translation.z += 0.6;
	check_frame(&scene, &side_views, 0, 1, true, "case 1a decal part moves");
	let decal_after = kept.blend_listed.clip_stats();
	assert_eq!(decal_after.auto_move_edits - decal_before.auto_move_edits, 1, "case 1a decal move must use Auto->Move");
	assert_eq!(decal_after.auto_full_edits - decal_before.auto_full_edits, 0, "case 1a decal move must not use Auto->Full");
	Arc::make_mut(&mut scene.parts[decal_gain_idx]).decals.push(make_decal());
	check_frame(&scene, &side_views, 1, 0, true, "case 1b part gains listed decal");
	let gain_move_before = kept.blend_listed.clip_stats();
	Arc::make_mut(&mut scene.parts[decal_gain_idx]).cframe.translation.z += 0.4;
	check_frame(&scene, &side_views, 0, 1, true, "case 1c gained-decal part moves");
	let gain_move_after = kept.blend_listed.clip_stats();
	assert_eq!(gain_move_after.auto_move_edits - gain_move_before.auto_move_edits, 1, "case 1c gained-decal move must use Auto->Move");

	// Case 2: character's see-through part and ForceField enter a cell in view and leave it (Z cell crossing -> delta).
	Arc::make_mut(&mut scene.parts[unknown_idx]).cframe.translation.z = 1.0;
	check_frame(&scene, &side_views, 0, 1, true, "case 2a character enters view");
	Arc::make_mut(&mut scene.parts[unknown_idx]).cframe.translation.z = -300.0;
	check_frame(&scene, &side_views, 0, 1, true, "case 2a character leaves view");
	{
		let p = Arc::make_mut(&mut scene.parts[unknown_idx]);
		p.in_character = false;
		p.material = crate::cost::FORCEFIELD;
		p.cframe.translation.z = 1.0;
	}
	check_frame(&scene, &side_views, 0, 1, true, "case 2b ForceField enters view");
	Arc::make_mut(&mut scene.parts[unknown_idx]).cframe.translation.z = -300.0;
	check_frame(&scene, &side_views, 0, 1, true, "case 2b ForceField leaves view");

	// Case 3: resize and layout-preserving material change (Wood 512 -> Slate 800) via deltas.
	Arc::make_mut(&mut scene.parts[mat_idx]).size = Vec3::new(1.8, 1.2, 0.9);
	check_frame(&scene, &side_views, 0, 1, true, "case 3a resize");
	Arc::make_mut(&mut scene.parts[mat_idx]).material = 800; // Slate
	check_frame(&scene, &side_views, 0, 1, true, "case 3b layout-preserving material change");

	// Case 4: particle emitter in view, then gone (must bypass cached full rank table while emitter is in view).
	{
		let mut em_model = ModelBuilder::new("Em");
		let holder = em_model.part(&PartSpec { transparency: 1.0, ..Default::default() });
		let att = em_model.child(
			holder,
			rbx_dom_weak::InstanceBuilder::new("Attachment")
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::new(396.0, 0.0, 0.0)))),
		);
		em_model.child(
			att,
			rbx_dom_weak::InstanceBuilder::new("ParticleEmitter")
				.with_property("Texture", rbx_dom_weak::types::ContentId::from(decal_uri.clone()))
				.with_property("Speed", rbx_dom_weak::types::NumberRange::new(0.0, 0.0))
				.with_property("Lifetime", rbx_dom_weak::types::NumberRange::new(20.0, 20.0))
				.with_property("Rate", 0.0f32),
		);
		let mut emitter = crate::scene::extract::extract(&em_model.into_document()).particles.remove(0);
		emitter.bursts = vec![(0.0, 1)];
		scene.particles.push(emitter);
	}
	check_frame(&scene, &side_views, 0, 0, true, "case 4a emitter in view");
	scene.particles.clear();
	check_frame(&scene, &side_views, 0, 0, true, "case 4b emitter gone");

	// Case 7: two parts swap places in the list at the same part count (both Wood in same X cell -> delta of 2 edits).
	scene.parts.swap(swap_a, swap_b);
	check_frame(&scene, &side_views, 0, 2, true, "case 7 swap two parts at same count");

	// Cross 32 downward (30..40 Wood parts -> 10 delta edits, zero rebuilds) and back upward (4 delta edits, zero rebuilds).
	// Also toggle the extra see-through parts off so total see-through parts genuinely drop from >32 to <=32.
	for idx in [decal_idx, decal_gain_idx, mat_idx, swap_b] {
		Arc::make_mut(&mut scene.parts[idx]).transparency = 0.0;
	}
	for part in &mut scene.parts[30..40] {
		Arc::make_mut(part).transparency = 0.0;
	}
	check_frame(&scene, &side_views, 0, 14, true, "clip cross below 32 via delta");
	Arc::make_mut(&mut scene.parts[sp_idx]).cframe.translation.x += 0.25;
	check_frame(&scene, &side_views, 0, 1, true, "clip slide while <= 32");
	for part in &mut scene.parts[30..34] {
		Arc::make_mut(part).transparency = 0.4;
	}
	check_frame(&scene, &side_views, 0, 4, true, "clip cross above 32 via delta");

	// Add/remove parts (changes part count -> layout rebuilds).
	for part in &mut scene.parts[34..40] {
		Arc::make_mut(part).transparency = 0.4;
	}
	let mut added = (*scene.parts[0]).clone();
	added.cframe.translation.x += 1.5;
	scene.parts.push(Arc::new(added));
	check_frame(&scene, &side_views, 1, 0, true, "clip part added");
	scene.parts.pop();
	let removed: Vec<_> = scene.parts.drain(30..40).collect();
	check_frame(&scene, &side_views, 1, 0, true, "clip parts removed below 32");
	scene.parts.splice(30..30, removed);
	check_frame(&scene, &side_views, 1, 0, true, "clip parts restored above 32");

	// Intermediate front view + move, then back to side view.
	Arc::make_mut(&mut scene.parts[wood_idx]).cframe.translation.z += 0.5;
	check_frame(&scene, &front_views, 0, 1, true, "clip front view delta");
	Arc::make_mut(&mut scene.parts[wood_idx]).cframe.translation.z -= 0.5;
	check_frame(&scene, &side_views, 0, 1, true, "clip back to side view delta");

	// Case 5: return to an earlier SmoothPlastic scene whose geometry lives in `Renderer.preparations`
	// with an older non-zero `clip_geom_id` (kept inside KEPT_SCENES=8 with no offline texture misses).
	{
		let mut c5_model = ModelBuilder::new("Case5");
		for thing in &forty.things {
			let red = forty.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
			c5_model.part(&PartSpec {
				cframe: thing.frame(),
				size: thing.size,
				color: if red { [255, 13, 13] } else { [13, 26, 255] },
				material: SMOOTH_PLASTIC,
				transparency: 0.4,
				cast_shadow: false,
				..Default::default()
			});
		}
		let c5_a = lit(c5_model, daylight);
		let mut c5_b = c5_a.clone();
		Arc::make_mut(&mut c5_b.parts[0]).cframe.translation.z += 0.3;
		let c5_kept = super::ClipKept::new();
		let run_c5 = |sc: &crate::scene::Scene, want_rebuilds: u64, want_edits: u64, label: &str| {
			let before = c5_kept.blend_listed.clip_stats();
			let sky = studio.renderer.prepare_environment(sc);
			let ahead = studio.renderer.prepare_frame(sc, &side_views, sky, &c5_kept).unwrap();
			let casters = ahead.prepared.casters().clone();
			let (pending, mut stats) = studio.renderer.finish_frame(ahead, sc, &side_views, None, Default::default(), (&c5_kept, true), &mut || {}).unwrap();
			let img = pending.into_iter().next().expect("c5 view").finish(&mut stats).unwrap();
			let (fresh_imgs, _) = studio.renderer.render_kept(sc, &side_views, &super::ClipKept::new()).unwrap();
			assert_eq!(img.rgba, fresh_imgs[0].rgba, "{label}: diverged from fresh render");
			let after = c5_kept.blend_listed.clip_stats();
			assert_eq!(after.rebuilds - before.rebuilds, want_rebuilds, "{label}: rebuilds delta mismatch");
			assert_eq!(after.applied_edits - before.applied_edits, want_edits, "{label}: edits delta mismatch");
			assert_eq!(c5_kept.blend_listed.diff_against_fresh(sc, &casters), Ok(()), "{label}: drifted from fresh");
			(casters, stats)
		};
		// Frame A: initial build (cached in `Renderer.preparations` with `id_a != 0`).
		let (casters_a, _) = run_c5(&c5_a, 0, 0, "case 5 frame A initial");
		let id_a = casters_a.clip_geom_id;
		assert_ne!(id_a, 0);
		// Frame B1 (delta move, `moving = true`), then B2 (repeat B so `last.moving` becomes false).
		run_c5(&c5_b, 0, 1, "case 5 frame B1 move");
		run_c5(&c5_b, 0, 0, "case 5 frame B2 settle static");
		let prev_synced = c5_kept.blend_listed.clip_stats().synced_id;
		// Frame C: return to exact scene A -> hits shared table with older `id_a < prev_synced` -> clean rebuild.
		let (casters_old, stats_old) = run_c5(&c5_a, 1, 0, "case 5 return to older shared geometry");
		assert!(stats_old.geometry_reused, "case 5 must reuse earlier scene from shared table");
		assert_eq!(casters_old.clip_geom_id, id_a);
		assert!(casters_old.clip_geom_id < prev_synced);
		// Frame D: move from B (`last` still held B2 != id_a -> rebuild), then Frame E resumes incremental delta.
		Arc::make_mut(&mut c5_b.parts[0]).cframe.translation.z += 0.25;
		run_c5(&c5_b, 1, 0, "case 5 recover after older id");
		Arc::make_mut(&mut c5_b.parts[0]).cframe.translation.z += 0.25;
		run_c5(&c5_b, 0, 1, "case 5 delta resumes cleanly");
	}

	// Case 6a: a frame fails after its delta was recorded (`prepare_frame` recorded a delta, `last` was taken/dropped
	// without rendering -> next frame has no `last` and cleanly rebuilds).
	{
		let mut failed_scene = scene.clone();
		Arc::make_mut(&mut failed_scene.parts[wood_idx]).cframe.translation.z += 0.5;
		let sky_fail = studio.renderer.prepare_environment(&failed_scene);
		let _dropped_ahead = studio.renderer.prepare_frame(&failed_scene, &side_views, sky_fail, &kept).unwrap();
		// Drop without calling `finish_frame` and clear `last` as a mid-clip preparation failure does.
		*kept.geometry.last.lock() = None;
	}
	Arc::make_mut(&mut scene.parts[wood_idx]).cframe.translation.z += 0.25;
	check_frame(&scene, &side_views, 1, 0, true, "case 6a recover after failed frame");

	// Case 6b: more than 64 frames without a tie (camera looking away so `tied_runs` is empty), then return to ties.
	let edit_cap = (scene.parts.len() / 2) + 16;
	for _ in 0..66 {
		Arc::make_mut(&mut scene.parts[wood_idx]).cframe.translation.z += 0.02;
		let sky = studio.renderer.prepare_environment(&scene);
		let ahead = studio.renderer.prepare_frame(&scene, &away_views, sky, &kept).unwrap();
		let (pending, mut stats) = studio.renderer.finish_frame(ahead, &scene, &away_views, None, Default::default(), (&kept, true), &mut || {}).unwrap();
		let _ = pending.into_iter().next().expect("away view").finish(&mut stats).unwrap();
		let q = kept.blend_listed.clip_stats();
		assert!(q.queued_edits <= edit_cap, "untied frames must respect edit cap {edit_cap}, got {}", q.queued_edits);
		assert!(q.queued_entries <= 64, "untied frames must stay <= 64 entries, got {}", q.queued_entries);
	}
	check_frame(&scene, &side_views, 1, 0, true, "case 6b rebuild cleanly after >64 untied frames");

	// Ahead-prepared next frame (`prepare_frame(N+1)` inside `finish_frame(N)`'s ahead callback, as `video.rs` does).
	let mut next_scene = scene.clone();
	Arc::make_mut(&mut next_scene.parts[sp_idx]).cframe.translation.x += 0.5;
	let before_ahead = kept.blend_listed.clip_stats();
	let sky0 = studio.renderer.prepare_environment(&scene);
	let mut sky1 = Some(studio.renderer.prepare_environment(&next_scene));
	let ahead0 = studio.renderer.prepare_frame(&scene, &side_views, sky0, &kept).unwrap();
	let casters0 = ahead0.prepared.casters().clone();
	let mut ahead1 = None;
	let (pending0, mut stats0) = studio
		.renderer
		.finish_frame(ahead0, &scene, &side_views, None, Default::default(), (&kept, true), &mut || {
			ahead1 = Some(studio.renderer.prepare_frame(&next_scene, &side_views, sky1.take().expect("sky1"), &kept).unwrap());
		})
		.unwrap();
	let img0 = pending0.into_iter().next().expect("frame 0 view").finish(&mut stats0).unwrap();
	let (fresh0, _) = studio.renderer.render_kept(&scene, &side_views, &super::ClipKept::new()).unwrap();
	assert_eq!(img0.rgba, fresh0[0].rgba, "clip ahead-overlap frame 0 diverged");
	assert_eq!(kept.blend_listed.diff_against_fresh(&scene, &casters0), Ok(()));
	let ahead1 = ahead1.expect("prepared ahead");
	let casters1 = ahead1.prepared.casters().clone();
	let (pending1, mut stats1) = studio
		.renderer
		.finish_frame(ahead1, &next_scene, &side_views, None, Default::default(), (&kept, true), &mut || {})
		.unwrap();
	let img1 = pending1.into_iter().next().expect("frame 1 view").finish(&mut stats1).unwrap();
	let (fresh1, _) = studio.renderer.render_kept(&next_scene, &side_views, &super::ClipKept::new()).unwrap();
	assert_eq!(img1.rgba, fresh1[0].rgba, "clip ahead-overlap frame 1 diverged");
	assert_eq!(kept.blend_listed.diff_against_fresh(&next_scene, &casters1), Ok(()));
	let after_ahead = kept.blend_listed.clip_stats();
	assert_eq!(after_ahead.rebuilds, before_ahead.rebuilds, "ahead overlap must not trigger rebuilds");
	assert_eq!(after_ahead.applied_edits, before_ahead.applied_edits + 1, "ahead overlap must apply 1 delta edit");
}

/// F3 regression test: drawing a still first caches the geometry with `clip_geom_id == 0` and builds
/// `casters.listed`; a subsequent clip of the same unmoving scene with a moving camera on the same
/// `Renderer` must reuse `casters.listed` without rebuilding it on every tied frame.
#[test]
fn clip_reuses_still_listed_when_shared_geometry_has_id_zero() {
	let studio = Studio::without_an_install("many-ties-clip-f3");
	let forty = recorded().into_iter().find(|scene| scene.name == "forty").expect("forty scene");
	let mut model = ModelBuilder::new("ManyClipF3");
	for thing in &forty.things {
		let red = forty.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
		model.part(&PartSpec {
			cframe: thing.frame(),
			size: thing.size,
			color: if red { [255, 13, 13] } else { [13, 26, 255] },
			material: SMOOTH_PLASTIC,
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	let scene = lit(model, daylight);
	let side_cam = forty.pictures[1].camera();
	let (base_eye, base_target) = match &side_cam {
		CameraSpec::LookAt { eye, target, .. } => (*eye, *target),
		_ => ([396.0, 2.0, -30.0], [396.0, 0.0, 0.0]),
	};
	let side_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: side_cam, ..view(Vec3::NEG_Z, 0.0) }];

	// 1. Draw a still first on this Renderer -> populates `preparations` with `clip_geom_id == 0` and builds `casters.listed`.
	let _ = studio.renderer.render(&scene, &side_views).unwrap();

	// 2. Draw 5 clip frames of the same unmoving scene with moving cameras on the SAME Renderer.
	let kept = super::ClipKept::new();
	for frame in 0..5usize {
		let cam = CameraSpec::LookAt {
			eye: [base_eye[0] + frame as f32 * 0.6, base_eye[1] + frame as f32 * 0.2, base_eye[2]],
			target: base_target,
			fov: 50.0,
		};
		let views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: cam, ..view(Vec3::NEG_Z, 0.0) }];
		let sky = studio.renderer.prepare_environment(&scene);
		let ahead = studio.renderer.prepare_frame(&scene, &views, sky, &kept).unwrap();
		let casters = ahead.prepared.casters().clone();
		let (pending, mut stats) = studio.renderer.finish_frame(ahead, &scene, &views, None, Default::default(), (&kept, true), &mut || {}).unwrap();
		let img = pending.into_iter().next().expect("f3 view").finish(&mut stats).unwrap();
		let (fresh, _) = studio.renderer.render_kept(&scene, &views, &super::ClipKept::new()).unwrap();
		assert_eq!(img.rgba, fresh[0].rgba, "f3 frame {frame}: diverged from fresh render");
		assert!(stats.geometry_reused, "f3 frame {frame}: expected shared still geometry reuse");
		assert_eq!(casters.clip_geom_id, 0, "f3 frame {frame}: shared still geometry must have id 0");
		let clip_stats = kept.blend_listed.clip_stats();
		assert_eq!((clip_stats.builds, clip_stats.rebuilds), (0, 0), "f3 frame {frame}: ClipListed must not build or rebuild for id 0");
		let shared_listed = casters.listed.get().expect("still geometry must keep its Listed").lock();
		assert_eq!(shared_listed.rebuilds(), 0, "f3 frame {frame}: shared Listed must not rebuild");
		assert_eq!(shared_listed.diff_against_fresh(&scene, &casters), Ok(()));
	}
}
