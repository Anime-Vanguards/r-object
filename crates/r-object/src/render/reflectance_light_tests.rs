//! How a part's Reflectance is lit and which sky it shows, r-object's pictures against each other: regression tests, no parity case (no
//! picture here is compared with a recording). The rules they hold were read off an unmodified Studio 0.751.0.7511598 in Edit mode
//! through its public API, graphics quality level 21, two takes a scene in one session, SmoothPlastic balls under Roblox's default sky:
//! black and white ones at Reflectance 0 to 1 (mir-black-*, mir-white-*; those at 0.001, 0.004, 0.01 and 0.02 are JPEG, of a later
//! session that took 0 and 0.05 again), and gray ones beside a PointLight at 0, 0.5 and 1 (lamp-0 b539e6e74c45a1568031cdfc, lamp-0.5
//! 930e0d59f064c3b9dd763514, lamp-1 c5f8e2e97b00edb6ee3e7d91). The scenes here have skies of their own and need no Roblox content.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;

struct Bench {
	renderer: Renderer,
	state: std::path::PathBuf,
}

/// Ambient, the sun's brightness, EnvironmentDiffuseScale and whether a PointLight stands before the ball.
type Light = (f32, f32, f32, bool);

impl Bench {
	fn new(name: &str) -> Self {
		let state = std::env::temp_dir().join(format!("r-object-reflectance-light-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	fn image(&self, name: &str, texels: &[[u8; 4]]) -> String {
		let path = self.state.join(name);
		std::fs::write(&path, docs_material_tests::dds(texels)).unwrap();
		format!("file:///{}", path.display().to_string().replace('\\', "/"))
	}

	/// A ball 6 studs across under a sky whose every side is `sky`: its 320 x 180 picture's red channel. With `metalness`, a map, it is
	/// drawn through a MaterialVariant that has that map alone.
	fn ball(&self, sky: &str, color: u8, reflectance: f32, metalness: Option<&str>, exposure: f32, (ambient, sun, sky_light, lamp): Light) -> Vec<u8> {
		let mut model = ModelBuilder::new("Ball");
		model.part(&PartSpec { name: "Ball".into(), shape: Some(0), size: Vec3::splat(6.0), color: [color; 3], reflectance, cast_shadow: false, ..Default::default() });
		if lamp {
			let carrier = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_translation(Vec3::new(3.0, 3.0, -7.0)), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
			model.child(carrier, InstanceBuilder::new("PointLight").with_property("Range", 30.0f32).with_property("Brightness", 1.0f32));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		if let Some(map) = metalness {
			let base_material = scene.parts[0].material;
			Arc::make_mut(&mut scene.parts[0]).material_variant = "V".into();
			scene.materials.variants.push(crate::scene::MaterialVariant {
				name: "V".into(),
				base_material,
				color_map: None,
				normal_map: None,
				metalness_map: Some(map.to_string()),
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
		let environment = &mut scene.environment;
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| sky.to_string()), celestial_bodies_shown: false, ..Default::default() });
		(environment.ambient, environment.outdoor_ambient, environment.brightness, environment.global_shadows) = (Vec3::splat(ambient), Vec3::ZERO, sun, false);
		(environment.environment_diffuse_scale, environment.environment_specular_scale, environment.exposure_compensation) = (sky_light, 1.0, exposure);
		let request = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -12.0], target: [0.0; 3], fov: 45.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, stats) = self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(stats.missing.iter().all(|reason| reason.contains("rbxasset://")), "missing {:?}", stats.missing);
		images[0].rgba.iter().step_by(4).copied().collect()
	}
}

impl Drop for Bench {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// A mirror image is lit as the surface's own colour is: under a sky of one colour a ball at Reflectance 1 that is as bright as a gray
/// one under Ambient is so under the sun, the sky's light and a PointLight too. r-object gave the image none of the PointLight's light
/// before, and did not take off what the surface reflects of the sun's and the sky's.
#[test]
fn a_mirror_image_is_lit_as_the_surface_s_own_colour_is() {
	let bench = Bench::new("lit");
	let white = bench.image("white.dds", &[[255; 4]; 256]);
	let shown = |color: u8, reflectance: f32, light: Light| {
		let picture = bench.ball(&white, color, reflectance, None, 0.0, light);
		[(160, 90), (130, 60), (190, 60), (160, 130), (195, 90)].map(|(x, y): (usize, usize)| picture[y * 320 + x])
	};
	let ambient = (0.3, 0.0, 0.0, false);
	let reference = shown(0, 1.0, ambient);
	// the darkest gray whose middle is as bright as the mirror's, by halving: 8 pictures
	let (mut low, mut gray) = (0u8, 255u8);
	while low < gray {
		let middle = low + (gray - low) / 2;
		if shown(middle, 0.0, ambient)[0] < reference[0] {
			low = middle + 1;
		} else {
			gray = middle;
		}
	}
	for light in [ambient, (0.0, 1.0, 0.0, false), (0.0, 0.0, 0.5, false), (0.0, 0.0, 0.0, true)] {
		let (mirror, plain) = (if light == ambient { reference } else { shown(0, 1.0, light) }, shown(gray, 0.0, light));
		assert!(plain.iter().any(|&level| level > 60) && mirror.iter().zip(plain).all(|(mirror, plain)| mirror.abs_diff(plain) <= 3), "(Ambient, sun, sky, PointLight) {light:?}: the mirror {mirror:?}, gray {gray} {plain:?}");
	}
}

/// A sky whose sides are half white, half black.
fn halves(bench: &Bench) -> String {
	let texels: Vec<[u8; 4]> = (0..4096).map(|texel| if texel % 64 < 32 { [255; 4] } else { [0, 0, 0, 255] }).collect();
	bench.image("halves.dds", &texels)
}

/// The steepest step over 2 pixels across a ball's middle, where no light but the sky's reflection reaches it.
fn steepest(bench: &Bench, sky: &str, color: u8, reflectance: f32, metalness: Option<&str>, exposure: f32) -> u8 {
	let picture = bench.ball(sky, color, reflectance, metalness, exposure, (0.0, 0.0, 0.0, false));
	(130..190).map(|x| picture[90 * 320 + x].abs_diff(picture[90 * 320 + x + 2])).max().unwrap()
}

/// A Reflectance of 0.01 does nothing and one of 0.02 all it does: in Studio a black ball at 0.01 (mir-black-0.01
/// 4fc077d0f4238de9243a9c64, a JPEG as the next) looks as at 0, its sky blurred and no mirror image on it, and at 0.02 (mir-black-0.02
/// c029588df2fcb054dfb5e70f) shows the sharp sky and the whole image. Nothing between the two was read, so this holds those two
/// alone: where r-object switches between them is an approximation.
#[test]
fn a_part_s_reflectance_shows_from_between_0_01_and_0_02() {
	let bench = Bench::new("sharp");
	let sky = halves(&bench);
	let (none, blurred, sharp) = (steepest(&bench, &sky, 0, 0.0, None, 3.0), steepest(&bench, &sky, 0, 0.01, None, 3.0), steepest(&bench, &sky, 0, 0.02, None, 3.0));
	assert!(sharp > 60 && none < sharp / 2 && blurred == none, "the steepest step over 2 pixels: {none} at Reflectance 0, {blurred} at 0.01, {sharp} at 0.02");
	// the image alone, under Ambient and a sky of one colour, which is as bright blurred as sharp
	let white = bench.image("white.dds", &[[255; 4]; 256]);
	let middle = |reflectance: f32| bench.ball(&white, 0, reflectance, None, 0.0, (1.0, 0.0, 0.0, false))[90 * 320 + 160];
	let (none, hidden, shown) = (middle(0.0), middle(0.01), middle(0.02));
	assert!(hidden == none && shown > none + 5, "the ball's middle: {none} at Reflectance 0, {hidden} at 0.01, {shown} at 0.02");
}

/// A surface that is nine tenths metal reflects the sky about as blurred with a little Reflectance as with none, as 2022 Metal does, which
/// shows no Reflectance in Studio (mat-Metal-0 f69bc29dc05ecc0322956a19, mat-Metal-0.1 2337127d87a2eb27cd6e3c5f, mat-Metal-1
/// 7ae069063ba0be0c551da9f1). How a partly metallic surface looks there is not measured.
#[test]
fn a_surface_that_is_nearly_metal_keeps_its_blurred_reflection() {
	let bench = Bench::new("metal");
	let sky = halves(&bench);
	let map = bench.image("metal.dds", &[[230, 230, 230, 255]; 256]);
	let (none, little) = (steepest(&bench, &sky, 128, 0.0, Some(&map), 0.0), steepest(&bench, &sky, 128, 0.05, Some(&map), 0.0));
	assert!(none > 0 && little <= none + 10, "the steepest step over 2 pixels: {none} at Reflectance 0, {little} at 0.05");
}
