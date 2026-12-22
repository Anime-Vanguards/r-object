//! Rules of surfaces as a Roblox client draws them, on a scene each that needs no Roblox content: how far a
//! texture's footprint on a tilted surface is read (notes/materials.md "Texture footprints"), what the ambient
//! occlusion is on (notes/render.md "Ambient occlusion"), how large a classic head is ("Parts") and how opaque a
//! ForceField is ("ForceField"). Held to recordings maintainers made with our own automation tool (studio-automation) of a
//! Roblox Studio 0.751.0.7511587 client at identity 2 and graphics quality level 21, each scene as its test builds it, 320 x
//! 180 under an Ambient of 0.5 alone; two takes in fresh sessions that agree within 1 of 255 at every pixel
//! (automation/rules/surface, 2026-12-19-mxu8bkhj and 2026-12-19-mxu8d64b).

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Content, ContentId, Enum, Vector3};

struct Rules {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Rules {
	fn new(name: &str) -> Self {
		let state = std::env::temp_dir().join(format!("r-object-surface-rules-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	fn file(&self, name: &str, bytes: &[u8]) -> String {
		let path = self.state.join(name);
		std::fs::write(&path, bytes).unwrap();
		format!("file:///{}", path.display().to_string().replace('\\', "/"))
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
		let request = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye, target, fov }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, stats) = self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(stats.missing.iter().all(|reason| reason.contains("rbxasset://")), "missing {:?}", stats.missing);
		images[0].rgba.iter().step_by(4).copied().collect()
	}
}

impl Drop for Rules {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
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


/// Not measured: its view under a black sky is not recorded yet (the first take showed Roblox's default sky round the head).
#[test]
fn a_classic_head_is_0_8_of_its_mesh() {
	let rules = Rules::new("heads");
	let mut model = ModelBuilder::new("Head");
	let part = model.part(&PartSpec { name: "Head".into(), size: Vec3::new(2.0, 1.0, 1.0), color: [255; 3], ..Default::default() });
	model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(0)).with_property("Scale", Vector3::new(1.25, 1.25, 1.25)));
	let picture = rules.flat(model, [0.0, 0.0, -20.0], [0.0; 3], 8.0);
	let lit = |x: usize, y: usize| at(&picture, x, y) > 20;
	let (across, tall) = ((0..320).filter(|&x| lit(x, 90)).count() as f32, (0..180).filter(|&y| lit(160, y)).count() as f32);
	// 1.25 studs of the mesh's 1.198 and 1.202 at 0.8, at the silhouette's distance (the middle across; the front rim tall)
	let stud = |distance: f32| 180.0 / (2.0 * 4f32.to_radians().tan() * distance);
	assert!((across - 1.1975 * stud(20.0)).abs() <= 1.5, "{across} pixels across, {} expected", 1.1975 * stud(20.0));
	assert!((tall - 1.2025 * stud(19.5)).abs() <= 2.5, "{tall} pixels tall, {} expected", 1.2025 * stud(19.5));
}

/// Not measured: no allowed source makes a texture whose mip levels we choose (an EditableImage has none of its own).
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
}


/// A Decal takes none of the occlusion of the face under it: in the client a white Decal on the wall reads 130 of 255 3
/// pixels past the block's edge as far from it, where the bare wall reads 106 against 131 (views ao-step-decal, ao-step).
#[test]
fn decals_take_no_ambient_occlusion() {
	let rules = Rules::new("decals");
	let path = rules.state.join("white.png");
	crate::output::write_png(&path, 8, 8, &[255; 8 * 8 * 4], false).unwrap();
	let white = format!("file:///{}", path.display().to_string().replace('\\', "/"));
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
	let white = rules.file("white.dds", &docs_material_tests::dds(&[[255; 4]; 256]));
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

/// A mirror image is lit as the surface's own colour is: under a sky of one colour a part at Reflectance 1 that is as bright as a gray
/// one under Ambient is so under the sun, the sky's light and a PointLight too. Read from Studio 0.751.0.7511598 in Edit mode at quality level 21
/// through its public API: SmoothPlastic balls at Reflectance 0 to 1 under the default sky, a gray one with a PointLight before it;
/// r-object is within 1 to 3 % of their light at 0.5 and 1. It gave the image none of the PointLight's light before, and did not take
/// off what the surface reflects of the sun's and the sky's.
#[test]
fn a_mirror_image_is_lit_as_the_surface_s_own_colour_is() {
	let rules = Rules::new("mirror-lit");
	let white = rules.file("white.dds", &docs_material_tests::dds(&[[255; 4]; 256]));
	let shown = |color: u8, reflectance: f32, (ambient, sun, sky, lamp): (f32, f32, f32, bool)| {
		let mut model = ModelBuilder::new("Mirror");
		model.part(&PartSpec { name: "Ball".into(), shape: Some(0), size: Vec3::splat(6.0), color: [color; 3], reflectance, cast_shadow: false, ..Default::default() });
		if lamp {
			let carrier = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_translation(Vec3::new(3.0, 3.0, -7.0)), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
			model.dom.insert(carrier, InstanceBuilder::new("PointLight").with_property("Range", 30.0f32).with_property("Brightness", 1.0f32));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let environment = &mut scene.environment;
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| white.clone()), celestial_bodies_shown: false, ..Default::default() });
		(environment.ambient, environment.outdoor_ambient, environment.brightness, environment.global_shadows) = (Vec3::splat(ambient), Vec3::ZERO, sun, false);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (sky, 1.0);
		let request = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -12.0], target: [0.0; 3], fov: 45.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		[(160, 90), (130, 60), (190, 60), (160, 130), (195, 90)].map(|(x, y): (usize, usize)| images[0].rgba[(y * 320 + x) * 4])
	};
	let ambient = (0.3, 0.0, 0.0, false);
	let gray = (0..=255u8).step_by(3).min_by_key(|&gray| shown(gray, 0.0, ambient)[0].abs_diff(shown(0, 1.0, ambient)[0])).unwrap();
	for light in [ambient, (0.0, 1.0, 0.0, false), (0.0, 0.0, 0.5, false), (0.0, 0.0, 0.0, true)] {
		let (mirror, plain) = (shown(0, 1.0, light), shown(gray, 0.0, light));
		assert!(plain.iter().any(|&level| level > 60) && mirror.iter().zip(plain).all(|(mirror, plain)| mirror.abs_diff(plain) <= 3), "(Ambient, sun, sky, PointLight) {light:?}: the mirror {mirror:?}, gray {gray} {plain:?}");
	}
}

/// At any Reflectance over 0 the light a smooth part reflects besides its mirror image is the sharp sky's, not a blurred one: a black
/// SmoothPlastic ball at Reflectance 0.05 in Studio (as above) shows the clouds' and the horizon's edges, and at 0 a blur. Here a sky
/// whose sides are half white, half black, on a black ball no diffuse light reaches.
#[test]
fn a_part_with_any_reflectance_reflects_the_sharp_sky() {
	let rules = Rules::new("mirror-sharp");
	let halves: Vec<[u8; 4]> = (0..4096).map(|texel| if texel % 64 < 32 { [255; 4] } else { [0, 0, 0, 255] }).collect();
	let halves = rules.file("halves.dds", &docs_material_tests::dds(&halves));
	let steepest = |reflectance: f32| {
		let mut model = ModelBuilder::new("Sharp");
		model.part(&PartSpec { name: "Ball".into(), shape: Some(0), size: Vec3::splat(6.0), color: [0; 3], reflectance, cast_shadow: false, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let environment = &mut scene.environment;
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| halves.clone()), celestial_bodies_shown: false, ..Default::default() });
		(environment.ambient, environment.outdoor_ambient, environment.brightness, environment.global_shadows) = (Vec3::ZERO, Vec3::ZERO, 0.0, false);
		(environment.environment_diffuse_scale, environment.environment_specular_scale, environment.exposure_compensation) = (0.0, 1.0, 3.0);
		let request = ViewRequest { width: 320, height: 180, camera: CameraSpec::LookAt { eye: [0.0, 0.0, -12.0], target: [0.0; 3], fov: 45.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		(130..190).map(|x| images[0].rgba[(90 * 320 + x) * 4].abs_diff(images[0].rgba[(90 * 320 + x + 2) * 4])).max().unwrap()
	};
	let (none, little) = (steepest(0.0), steepest(0.01));
	assert!(little > 60 && none < little / 2, "the steepest step over 2 pixels: {none} at Reflectance 0, {little} at 0.01");
}

/// A MaterialVariant shades as its maps make it, not as its base material: a Roblox client 0.747 draws a cube of a
/// variant on Metal exactly as one on Plastic, Wood, Brick, Concrete or Fabric, maps or none (the scene board's
/// material-variants, under the sun and the sky). Before, r-object drew the Metal variant as metal. Not measured: its views
/// in a place holding the variants are not recorded yet (a script at identity 2 can't make a MaterialVariant).
#[test]
fn a_material_variant_shades_alike_on_every_base_material() {
	let rules = Rules::new("variant-base");
	let draw = |material: u32, variant: bool| {
		let mut model = ModelBuilder::new("Variant");
		model.part(&PartSpec { name: "Cube".into(), size: Vec3::splat(3.0), color: [163, 162, 165], material, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		if variant {
			Arc::make_mut(&mut scene.parts[0]).material_variant = "V".into();
			scene.materials.variants.push(crate::scene::MaterialVariant {
				name: "V".into(),
				base_material: material,
				color_map: None,
				normal_map: None,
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
		let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images[0].rgba.clone()
	};
	let plastic = draw(256, true);
	assert_eq!(draw(1088, true), plastic, "a variant on Metal shades as one on Plastic");
	assert_eq!(draw(512, true), plastic, "and on Wood");
	assert_ne!(draw(1088, false), plastic, "plain Metal is metal");
}

/// A MaterialVariant with a map a client never loads (a local `rbxasset://` file) draws without its maps at half its
/// colour: a Roblox client 0.747 draws such a variant's cube in its colour times 0.50 (white, red, blue and grey parts,
/// a local ColorMap or NormalMap alike). Before, r-object drew the local map over the part's whole colour. Not measured: its
/// views in a place holding the variant are not recorded yet.
#[test]
fn a_material_variant_with_a_local_map_draws_at_half_its_colour() {
	let rules = Rules::new("variant-local");
	let draw = |color: [u8; 3], map: Option<&str>| {
		let mut model = ModelBuilder::new("Variant");
		model.part(&PartSpec { name: "Cube".into(), size: Vec3::splat(3.0), color, material: 256, ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		Arc::make_mut(&mut scene.parts[0]).material_variant = "V".into();
		scene.materials.variants.push(crate::scene::MaterialVariant {
			name: "V".into(),
			base_material: 256,
			color_map: None,
			normal_map: map.map(str::to_string),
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
		let request = ViewRequest { width: 160, height: 90, camera: CameraSpec::LookAt { eye: [3.2, 3.0, 4.2], target: [0.0, 0.0, 0.0], fov: 50.0 }, background: Background::Color([0.4, 0.6, 0.8]), bloom: false, ..Default::default() };
		let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images[0].rgba.clone()
	};
	let local = draw([200, 100, 40], Some("rbxasset://textures/SurfacesDefault.png"));
	let half = draw([100, 50, 20], None);
	let apart = local.iter().zip(&half).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
	assert!(apart <= 1, "a variant with a local map draws as its colour at half, without maps: {apart} of 255 apart");
	assert_ne!(local, draw([200, 100, 40], None), "and not at its whole colour");
}

/// What a ForceField of `gray` shows over black through layers of these alphas, as the gray of a SmoothPlastic part
/// under `flat`'s Ambient that shows the same: √(a ForceField's radiance) c times what they cover, over √(the ambient's).
fn forcefield_gray(gray: f32, alphas: &[f32]) -> f32 {
	let covered = 1.0 - alphas.iter().map(|alpha| 1.0 - alpha).product::<f32>();
	gray * covered * (materials::FORCEFIELD_RADIANCE / (AMBIENT_SCALE * 0.25)).sqrt()
}

/// Not measured: the slabs far off are not recorded yet under a black sky (the first take showed Roblox's default sky behind
/// them). The slabs before a black wall read 72, 11 and 3 of 255 at gaps 0.1, 0.2 and 0.28 in the client (views ff-contact-*).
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
	for (degrees, n_dot_v) in [(0.0f32, 1.0f32), (70.0, 0.34202), (80.0, 0.17365)] {
		let mut model = ModelBuilder::new("Slab");
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_rotation_y(degrees.to_radians()), size: Vec3::new(8.0, 8.0, 0.05), color: [128; 3], material: 1584, cast_shadow: false, ..Default::default() });
		let alpha = (1.0 - 2.0 * n_dot_v).max(0.0).powi(2).max(0.05);
		let (shown, expected) = (at(&rules.flat(model, [0.0, 0.0, -200.0], [0.0; 3], 4.0), 160, 90), reference(forcefield_gray(128.0, &[alpha; 2])));
		assert!((shown - expected).abs() <= 2, "a slab turned {degrees} degrees shows {shown}, {expected} expected");
	}
	// slabs facing the eye before a black wall on a step of the kept depth (2622 of 131.07 a stud): 1 - 3 gaps, squared
	let wall = 2622.0 / 131.07;
	for gap in [0.1f32, 0.2, 0.28] {
		let mut model = ModelBuilder::new("Contact");
		model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, wall + 0.5)), size: Vec3::new(40.0, 40.0, 1.0), color: [0; 3], material: 288, cast_shadow: false, ..Default::default() });
		model.part(&PartSpec { name: "Slab".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, wall - gap - 0.025)), size: Vec3::new(8.0, 8.0, 0.05), color: [128; 3], material: 1584, cast_shadow: false, ..Default::default() });
		let alphas = [gap + 0.05, gap].map(|gap| (1.0 - 3.0 * gap).max(0.0).powi(2).max(0.05));
		let (shown, expected) = (at(&rules.flat(model, [0.0; 3], [0.0, 0.0, wall], 50.0), 160, 90), reference(forcefield_gray(128.0, &alphas)));
		assert!((shown - expected).abs() <= 2, "a slab {gap} studs before a wall shows {shown}, {expected} expected");
	}
}

/// A ForceField of no finite Transparency shows nothing, however near the wall behind it, where one far below 0 is solid.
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
	assert!(shown(-100.0) > 100, "{}", shown(-100.0));
}

/// A SurfaceSelection's bars are lit from the camera alone: their colour as shown times 0.5 + 0.5 n·v, whatever the scene's light (the
/// scene board's tricks/surfacesel-*). An unlit BoxHandleAdornment of the same Color gives the colour as it would be square on.
#[test]
fn a_surface_selections_bars_darken_as_they_turn_from_the_camera() {
	let rules = Rules::new("selection-facing");
	let shown = |class: &str, grey: f32, turn: f32| {
		let mut model = ModelBuilder::new("Selected");
		let frame = Affine3A::from_rotation_y(turn.to_radians());
		let part = model.part(&PartSpec { name: "Part".into(), cframe: frame, size: Vec3::new(8.0, 8.0, 1.0), color: [0; 3], material: 272, cast_shadow: false, ..Default::default() });
		let root = model.model;
		let mut selection = InstanceBuilder::new(class).with_property("Color3", Color3::new(grey, grey, grey));
		selection = if class == "SurfaceSelection" { selection.with_property("TargetSurface", Enum::from_u32(5)) } else { selection.with_property("Size", Vector3::new(8.4, 8.4, 1.4)) };
		let selection = model.child(root, selection);
		model.set(selection, "Adornee", part);
		// the middle of the upper bar's face, on the turned part's axis
		let eye = Vec3::new(0.0, 4.0, -40.0);
		at(&rules.flat(model, eye.to_array(), [0.0, 4.0, 0.0], 10.0), 160, 90)
	};
	for turn in [0.0f32, 40.0, 70.0] {
		let share = 0.5 + 0.5 * turn.to_radians().cos();
		let (bar, expected) = (shown("SurfaceSelection", 0.6, turn), shown("BoxHandleAdornment", 0.6 * share, 0.0));
		assert!((bar - expected).abs() <= 2, "turned {turn} degrees a bar shows {bar}, {expected} expected");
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
		shades_of(texel.map(|texel| rules.file(&format!("{texel:?}.dds").replace([' ', '[', ']', ','], "-"), &docs_material_tests::dds(&[texel; 256]))))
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

/// Not measured: no allowed source makes a texture whose mip levels we choose (an EditableImage has none of its own).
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
}
