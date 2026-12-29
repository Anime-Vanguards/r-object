//! The lean mobile shaders (render::mobile_fast_from_env) against the full ones: which draws and views they take, how far
//! a scene they draw strays from the full path's picture, and that what they don't cover falls back to the full shaders.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

/// An opaque instance of standard shading with nothing on it: what `fs_opaque_simple` draws
fn plain() -> InstanceData {
	InstanceData::zeroed()
}

#[test]
fn the_lean_shader_takes_only_what_it_draws() {
	assert!(is_simple_opaque(&plain()));
	let shaded = |shading: u32| is_simple_opaque(&InstanceData { flags: [shading, 0, 0, 0], ..plain() });
	assert!(shaded(materials::SHADING_NEON), "Neon without maps");
	for other in [materials::SHADING_GLASS, materials::SHADING_FORCEFIELD, materials::SHADING_UNLIT, materials::SHADING_JOINT, materials::SHADING_ADORN] {
		assert!(!shaded(other), "shading {other}");
	}
	for map in [TEX_COLOR, TEX_NORMAL, TEX_METALNESS, TEX_ROUGHNESS] {
		assert!(!is_simple_opaque(&InstanceData { flags: [materials::SHADING_NEON, map, 0, 0], ..plain() }), "Neon with map {map}: the full shader applies it before its Neon branch");
		assert!(is_simple_opaque(&InstanceData { flags: [materials::SHADING_STANDARD, map, 0, 0], ..plain() }), "map {map}");
	}
	// every texture flag but those it draws as fs_opaque does, one added later too
	for bit in 0..32 {
		let flag = 1u32 << bit;
		let taken = is_simple_opaque(&InstanceData { flags: [materials::SHADING_STANDARD, flag, 0, 0], ..plain() });
		assert_eq!(taken, SIMPLE_OPAQUE_FLAGS & flag != 0, "texture flag {flag}");
	}
	assert!(!is_simple_opaque(&InstanceData { flags: [materials::SHADING_STANDARD, TEX_COLOR | TEX_ALPHA_TINTMASK, 0, 0], ..plain() }), "TintMask");
	assert!(!is_simple_opaque(&InstanceData { flags: [materials::SHADING_STANDARD, TEX_COLOR | TEX_MATERIAL | TEX_ALPHA_TINTMASK, 0, 0], ..plain() }), "a material's TintMask");
	assert!(!is_simple_opaque(&InstanceData { flags: [materials::SHADING_STANDARD, 0, 1, 0], ..plain() }), "a surface type on a face (studs)");
	assert!(!is_simple_opaque(&InstanceData { params: [0.0, 0.0, 0.5, 0.0], ..plain() }), "Reflectance");
	assert!(!is_simple_opaque(&InstanceData { texture: [1.0, 0.0, 0.0, 0.0], ..plain() }), "far tiling");
	assert!(!is_simple_opaque(&InstanceData { lobe: [0.0, 0.0, 4.0, 0.5], ..plain() }), "detail normals");
}

/// A view takes the lean shader only where it shades every simple part as `fs_opaque_simple` does: inside each radius.
#[test]
fn the_lean_shader_takes_only_views_it_shades() {
	let mut frame = FrameUniform::zeroed();
	frame.quality_shading = quality_shading(&crate::quality::Quality::top());
	frame.quality_focus = [0.0, 0.0, 0.0, crate::quality::Quality::top().back_light_radius];
	let near = [(Vec3::new(10.0, 0.0, 0.0), 2.0)];
	assert!(lean_opaque_view(&frame, near));
	assert!(lean_opaque_view(&frame, []), "nothing simple in view");
	assert!(!lean_opaque_view(&FrameUniform { counts: [1, 0, 0, 0], ..frame }, near), "a local light");
	assert!(!lean_opaque_view(&FrameUniform { atmosphere: [0.0, 0.0, 0.0, 1.0], ..frame }, near), "an Atmosphere");
	assert!(!lean_opaque_view(&FrameUniform { counts: [0, 0, 0, 8], ..frame }, near), "a ViewportFrame's world");
	// at 21: per pixel within 1,200 studs, the faces turned from the sun dark within 599.5 of the focus
	assert!(!lean_opaque_view(&frame, [(Vec3::new(598.0, 0.0, 0.0), 2.0)]), "a part reaching past the back-light radius");
	assert!(!lean_opaque_view(&FrameUniform { camera_position: [-1300.0, 0.0, 0.0, 1.0], ..frame }, near), "a part past the per-pixel radius from the camera");
	let mut low = frame;
	low.quality_shading = quality_shading(&crate::quality::Quality::for_environment(10, &crate::scene::environment::Environment::default()));
	assert!(!lean_opaque_view(&FrameUniform { camera_position: [400.0, 0.0, 0.0, 1.0], ..low }, near), "level 10: a part past the high quality's radius");
	assert!(lean_opaque_view(&low, near), "level 10: a part near the camera");
}

/// A renderer offline in a folder of its own, its pictures compared the full way and the lean
struct Bench {
	renderer: Renderer,
	state: FixtureState,
}

impl Bench {
	fn new(name: &str) -> Self {
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), state }
	}

	/// The view's pixels drawn the full way and the lean way
	fn both(&self, scene: &Scene, view: &ViewRequest) -> (Vec<u8>, Vec<u8>) {
		let draw = |mobile: bool| {
			let (images, _) = self.renderer.with_mobile_fast(mobile).render(scene, std::slice::from_ref(view)).unwrap();
			images.into_iter().next().unwrap().rgba
		};
		(draw(false), draw(true))
	}
}

/// The share of pixels whose every channel lies within `levels` of the other picture's
fn share_within(full: &[u8], lean: &[u8], levels: u8) -> f64 {
	let close = full.chunks(4).zip(lean.chunks(4)).filter(|(full, lean)| full[..3].iter().zip(&lean[..3]).all(|(full, lean)| full.abs_diff(*lean) <= levels)).count();
	close as f64 / (full.len() / 4) as f64
}

fn look(eye: Vec3, target: Vec3) -> ViewRequest {
	ViewRequest { width: 160, height: 120, camera: CameraSpec::LookAt { eye: eye.to_array(), target: target.to_array(), fov: 50.0 }, background: Background::Sky, ..Default::default() }
}

/// A row of parts the lean shader draws (Plastic and SmoothPlastic, 2022 materials, metal, Neon) on a floor, under the sun
/// and fog, drawn both ways: the lean path's approximations (the sky's top level, the bloom's 2x2
/// taps, the occlusion at one sample) keep 97 % of the pixels within 2 levels and all within 8 (2026-12-20, an RTX 5080): bounded at 95 % and 99.8 %.
#[test]
fn the_lean_shaders_draw_close_to_the_full_ones() {
	let bench = Bench::new("close");
	let mut model = ModelBuilder::new("Row");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(60.0, 1.0, 60.0), material: 816, ..Default::default() });
	// SmoothPlastic, Plastic, Wood, Slate, Brick, Grass, Metal, DiamondPlate, Neon
	let materials = [(272, [200, 60, 50]), (256, [60, 140, 220]), (512, [160, 110, 60]), (800, [90, 95, 100]), (848, [170, 80, 60]), (1280, [70, 150, 60]), (1088, [180, 180, 190]), (1040, [150, 150, 150]), (288, [255, 80, 200])];
	for (index, (material, color)) in materials.into_iter().enumerate() {
		let x = (index as f32 - 4.0) * 3.0;
		model.part(&PartSpec { name: format!("Part{index}"), cframe: Affine3A::from_translation(Vec3::new(x, 1.0, 0.0)), size: Vec3::new(2.0, 2.0, 2.0), color, material, ..Default::default() });
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	(scene.environment.fog_start, scene.environment.fog_end, scene.environment.fog_color) = (10.0, 80.0, Vec3::new(0.6, 0.7, 0.8));
	let view = look(Vec3::new(4.0, 8.0, 18.0), Vec3::new(0.0, 1.0, 0.0));
	let (full, lean) = bench.both(&scene, &view);
	assert!(bench.renderer.pipelines.is_made(Key::OpaqueSimple(view_samples(&view, bench.renderer.two_samples), false)), "the lean opaque shader drew");
	let (within_2, within_8) = (share_within(&full, &lean, 2), share_within(&full, &lean, 8));
	assert!(within_2 >= 0.95 && within_8 >= 0.998, "within 2/255: {within_2:.4}, within 8/255: {within_8:.4}");
}

/// A block whose MaterialVariant has an opaque ColorMap of grey noise, lit by the sun alone, draws the same both ways but for
/// rounding: as bright, its grain as sharp. (The lean shader draws a variant's map so; a built-in material's is a TintMask and
/// goes to the full one, so the row above holds nothing about them.)
#[test]
fn a_variant_in_the_sun_draws_the_same_both_ways() {
	let bench = Bench::new("variant");
	let uri = "rbxassetid://7070720";
	let mut seed = 1u32;
	let mut greys: Vec<u8> = (0..256 * 256)
		.map(|_| {
			seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
			96 + (seed >> 25) as u8
		})
		.collect();
	let rgba = |greys: &[u8]| greys.iter().flat_map(|&grey| [grey, grey, grey, 255]).collect::<Vec<u8>>();
	let mut image = r_object_image::Image::from_rgba8(256, 256, rgba(&greys));
	let mut side = 256;
	while side > 1 {
		side /= 2;
		let texel = |x: usize, y: usize| u32::from(greys[y * side * 2 + x]);
		greys = (0..side * side)
			.map(|at| {
				let (x, y) = (at % side * 2, at / side * 2);
				((texel(x, y) + texel(x + 1, y) + texel(x, y + 1) + texel(x + 1, y + 1) + 2) / 4) as u8
			})
			.collect();
		image.levels.push(rgba(&greys));
	}
	let key = texels::material_key(uri);
	let map = GpuTexture::upload(&bench.renderer.gpu, &key, &image, TextureUse::Color).unwrap();
	bench.renderer.textures.insert_cached((key, TextureUse::Color), map);
	let mut model = ModelBuilder::new("Variant");
	model.part(&PartSpec { size: Vec3::splat(8.0), color: [255, 255, 255], material: 256, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	Arc::make_mut(&mut scene.parts[0]).material_variant = "Noise".into();
	scene.materials.variants.push(crate::scene::MaterialVariant {
		name: "Noise".into(),
		base_material: 256,
		color_map: Some(uri.into()),
		normal_map: None,
		metalness_map: None,
		roughness_map: None,
		emissive_mask: None,
		texture_pack: None,
		studs_per_tile: 16.0,
		pattern: 0,
		alpha_mode: 3,
		emissive_strength: 0.0,
		emissive_tint: Vec3::ONE,
	});
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	environment.environment_specular_scale = 1.0;
	let view = ViewRequest { background: Background::Color([0.0; 3]), bloom: false, ..look(Vec3::new(-7.0, 9.0, -7.5), Vec3::ZERO) };
	let (full, lean) = bench.both(&scene, &view);
	assert!(bench.renderer.pipelines.is_made(Key::OpaqueSimple(view_samples(&view, bench.renderer.two_samples), false)), "the lean opaque shader drew");
	let lit: Vec<_> = full.chunks(4).zip(lean.chunks(4)).filter(|(full, _)| full[1] > 0).collect();
	let sums = lit.iter().fold([0.0f64; 2], |[a, b], (full, lean)| [a + f64::from(full[1]), b + f64::from(lean[1])]);
	let [full_mean, lean_mean] = sums.map(|sum| sum / lit.len() as f64);
	assert!(lit.len() > 4000 && full_mean > 80.0, "the block is in the sun: {} pixels, mean {full_mean:.2}", lit.len());
	assert!((full_mean - lean_mean).abs() < 0.2, "the means: {full_mean:.2} the full way, {lean_mean:.2} the lean");
	let within_1 = share_within(&full, &lean, 1);
	assert!(within_1 >= 0.99, "within 1/255: {within_1:.4}");
}

/// Under a black sky and no light a block whose MaterialVariant is all metal and smooth (built-in Metal goes to the full shader)
/// still shows the faint light surfaces mirror at every hour (mesh.wgsl MIRROR_GLOW), bright at ExposureCompensation 5, and the
/// same both ways.
#[test]
fn a_metal_mirrors_the_faint_light_of_the_night_the_same_both_ways() {
	let bench = Bench::new("night");
	let image = |name: &str, level: u8| {
		let path = bench.state.path().join(name);
		crate::output::write_png(&path, 8, 8, &[level, level, level, 255].repeat(64), true).unwrap();
		file_uri(&path)
	};
	let (black, white) = (image("black.png", 0), image("white.png", 255));
	let mut model = ModelBuilder::new("Night");
	model.part(&PartSpec { size: Vec3::splat(8.0), color: [255, 255, 255], material: 1088, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	Arc::make_mut(&mut scene.parts[0]).material_variant = "Mirror".into();
	scene.materials.variants.push(crate::scene::MaterialVariant {
		name: "Mirror".into(),
		base_material: 1088,
		color_map: Some(white.clone()),
		normal_map: None,
		metalness_map: Some(white),
		roughness_map: Some(black.clone()),
		emissive_mask: None,
		texture_pack: None,
		studs_per_tile: 16.0,
		pattern: 0,
		alpha_mode: 3,
		emissive_strength: 0.0,
		emissive_tint: Vec3::ONE,
	});
	let environment = &mut scene.environment;
	(environment.brightness, environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale) = (0.0, Vec3::ZERO, Vec3::ZERO, 0.0);
	(environment.environment_specular_scale, environment.exposure_compensation) = (1.0, 5.0);
	environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| black.clone()), celestial_bodies_shown: false, star_count: 0, ..Default::default() });
	let view = ViewRequest { background: Background::Color([0.0; 3]), bloom: false, ..look(Vec3::new(-7.0, 9.0, -7.5), Vec3::ZERO) };
	let (full, lean) = bench.both(&scene, &view);
	assert!(bench.renderer.pipelines.is_made(Key::OpaqueSimple(view_samples(&view, bench.renderer.two_samples), false)), "the lean opaque shader drew");
	let middle = (60 * 160 + 80) * 4;
	assert!(full[middle + 1] >= 6, "the block mirrors the faint light: {:?}", &full[middle..middle + 3]);
	let within_1 = share_within(&full, &lean, 1);
	assert!(within_1 >= 0.99, "within 1/255: {within_1:.4}; the middle {:?} the full way, {:?} the lean", &full[middle..middle + 3], &lean[middle..middle + 3]);
}

/// What the lean shader leaves to the full one draws as the full path draws it: studded Plastic (its surface types) and a
/// SurfaceAppearance in TintMask, lit where the occlusion adds nothing, come out the same both ways.
#[test]
fn what_the_lean_shader_leaves_draws_as_the_full_path_does() {
	let bench = Bench::new("fallback");
	let path = bench.state.path().join("mask.png");
	let texels: Vec<u8> = (0..64).flat_map(|index| [204, 128, 77, if index % 2 == 0 { 0 } else { 255 }]).collect();
	crate::output::write_png(&path, 8, 8, &texels, false).unwrap();
	let mut model = ModelBuilder::new("Fallback");
	model.part(&PartSpec { name: "Studs".into(), cframe: Affine3A::from_translation(Vec3::new(-3.0, 0.0, 0.0)), size: Vec3::new(4.0, 1.0, 4.0), material: 256, smooth: false, cast_shadow: false, ..Default::default() });
	model.part(&PartSpec { name: "Mask".into(), cframe: Affine3A::from_translation(Vec3::new(3.0, 0.0, 0.0)), size: Vec3::new(4.0, 1.0, 4.0), cast_shadow: false, ..Default::default() });
	let mut scene = crate::scene::extract::extract(&model.into_document());
	// lit by the sun alone: the occlusion, one sample a pixel on the mobile path, darkens no light here
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.environment_diffuse_scale) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	let mask = scene.parts.iter().position(|part| part.path.ends_with("Mask")).unwrap();
	Arc::make_mut(&mut scene.parts[mask]).surface_appearance = Some(crate::scene::SurfaceAppearance {
		pixelated: false,
		color_map: Some(file_uri(&path)),
		normal_map: None,
		metalness_map: None,
		roughness_map: None,
		texture_pack: None,
		alpha_mode: 2,
		color: Vec3::new(0.3, 0.6, 0.9),
		emissive_mask: None,
		emissive_strength: 1.0,
		emissive_tint: Vec3::ONE,
	});
	let view = ViewRequest { background: Background::Color([0.0; 3]), bloom: false, ..look(Vec3::new(0.0, 12.0, 0.01), Vec3::ZERO) };
	let (full, lean) = bench.both(&scene, &view);
	let differ = full.chunks(4).zip(lean.chunks(4)).filter(|(full, lean)| full != lean).count();
	assert_eq!(differ, 0, "{differ} pixels differ");
}
