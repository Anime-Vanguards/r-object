//! Regression tests for the renderer's choice of material when a mesh carries a texture.
//! The recorded alpha tests use SmoothPlastic. These comparisons with Neon have no recording.

use super::fixture_state::file_uri;
use super::texture_alpha_tests::{Kind, Kit};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Content, Enum};

fn card_view(background: Background) -> ViewRequest {
	ViewRequest {
		width: 128,
		height: 128,
		camera: CameraSpec::LookAt { eye: [0.0, 0.0, -10.0], target: [0.0; 3], fov: 2.0 * 0.4f32.atan().to_degrees() },
		background,
		bloom: true,
		..Default::default()
	}
}

fn card_scene(kit: &Kit, material: u32, texture: Option<&str>, transparency: f32, ambient: f32, wall: bool) -> Scene {
	let mut model = ModelBuilder::new("Model");
	kit.card(&mut model, Kind::MeshPart, texture, transparency, Affine3A::IDENTITY, false);
	if wall {
		Kit::wall(&mut model);
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let card = scene.parts.iter().position(|part| part.path.ends_with("Card")).unwrap();
	Arc::make_mut(&mut scene.parts[card]).material = material;
	let env = &mut scene.environment;
	(env.brightness, env.ambient, env.outdoor_ambient) = (0.0, Vec3::splat(ambient), Vec3::ZERO);
	(env.environment_diffuse_scale, env.environment_specular_scale, env.global_shadows) = (0.0, 0.0, false);
	scene
}

/// Compare the whole picture, including the glow outside the middle 64 x 64 card.
#[test]
fn a_neon_meshparts_own_texture_lights_and_blooms_like_textured_smooth_plastic() {
	let kit = Kit::new("neon-texture");
	let request = card_view(Background::Color([0.0; 3]));
	let draw = |material, texture: Option<&str>, transparency, ambient| {
		let scene = card_scene(&kit, material, texture, transparency, ambient, true);
		kit.render(&scene, &request)
	};
	let opaque = kit.map(255, 255);
	let split = kit.map(0, 128);
	let red = |pixels: &[f32], x: usize| pixels[(64 * 128 + x) * 3];
	let bare = draw(materials::NEON, None, 0.0, 0.0);
	for (map, transparency, ambient) in [(&opaque, 0.0, 0.0), (&opaque, 0.0, 0.7), (&split, 0.01, 0.7), (&split, 0.0101, 0.7), (&split, 0.5, 0.7)] {
		let smooth = draw(272, Some(map), transparency, ambient);
		let neon = draw(materials::NEON, Some(map), transparency, ambient);
		let error = neon.iter().zip(&smooth).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
		assert!(error <= 1.0, "Transparency {transparency}, ambient {ambient}: largest channel difference {error}");
		let (a, b) = (red(&neon, 48), red(&neon, 80));
		if ambient == 0.0 {
			assert!(red(&bare, 64) > 150.0 && red(&bare, 96) > red(&neon, 96) + 2.0, "bare Neon must light the card and its surroundings");
			assert!(red(&neon, 64) < 10.0, "the image needs light");
		} else if transparency <= crate::scene::OPAQUE_TRANSPARENCY {
			assert!(a > 100.0 && b > 100.0, "opaque even at zero alpha: {a}, {b}");
		} else {
			let wall = red(&smooth, 8);
			let equivalent = draw(272, Some(&opaque), 1.0 - (1.0 - transparency) * (128.0 / 255.0), ambient);
			let half = red(&equivalent, 48);
			assert!(half > wall + 20.0, "the image needs contrast against the wall: {half}, {wall}");
			assert!((a - half).abs() <= 2.0 && (b - wall).abs() <= 2.0, "Transparency {transparency}: {a}, {b}, expected {half}, {wall}");
		}
	}
}

/// Both cards can agree over a wall even if the same face blends twice. Check the
/// coverage itself, and distinguish emitted light outside the card from coverage.
#[test]
fn a_textured_neon_card_covers_once_and_leaves_no_halo_on_transparent_output() {
	let kit = Kit::new("neon-coverage");
	let views = [card_view(Background::Color([0.0; 3])), card_view(Background::Transparent)];
	let draw = |material, texture: Option<&str>, transparency, ambient| {
		let scene = card_scene(&kit, material, texture, transparency, ambient, false);
		let (images, stats) = kit.renderer.render(&scene, &views).unwrap();
		assert!(stats.missing.iter().all(|reason| reason.contains("rbxasset://")), "missing {:?}", stats.missing);
		images
	};
	let pixel = |image: &ViewImage, x: usize| -> [u8; 4] {
		let i = (64 * 128 + x) * 4;
		image.rgba[i..i + 4].try_into().unwrap()
	};
	let bare = draw(materials::NEON, None, 0.0, 0.0);
	let halo = pixel(&bare[1], 96);
	assert!(halo[0] == 255 && halo[3] > 2 && halo[3].abs_diff(pixel(&bare[0], 96)[0]) <= 1, "bare halo {halo:?}");

	// Looking down +Z reverses the quad's U direction. At x=48 the alpha is
	// 128 times the part opacity past the cutoff. At x=80 it is then zero.
	let split = kit.map(0, 128);
	for (transparency, left, right) in [(0.01, 255, 255), (0.0101, 127, 0), (0.5, 64, 0)] {
		let neon = draw(materials::NEON, Some(&split), transparency, 0.7);
		let smooth = draw(272, Some(&split), transparency, 0.7);
		for (i, (image, control)) in neon.iter().zip(&smooth).enumerate() {
			let error = image.rgba.iter().zip(&control.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
			assert!(error <= 1, "Transparency {transparency}, view {i}: largest RGBA difference {error}");
		}
		for (x, alpha) in [(31, 0), (48, left), (80, right), (96, 0)] {
			let rgba = pixel(&neon[1], x);
			assert!(rgba[3].abs_diff(alpha) <= 1, "Transparency {transparency}, x={x}: {rgba:?}, expected alpha {alpha}");
			if alpha == 0 {
				assert_eq!(pixel(&neon[0], x), [0, 0, 0, 255]);
			}
		}
		if transparency == 0.5 {
			// The resolve squares the premultiplied value before tone mapping.
			let black = pixel(&neon[0], 48);
			assert!(black[0].abs_diff(16) <= 2 && black[3] == 255, "quarter coverage over black {black:?}");
		}
	}
}

/// An R6 limb can use MeshPart geometry without being a MeshPart. Its CharacterMesh's
/// base and overlay are still textures on a Part.
#[test]
fn an_r6_character_mesh_keeps_its_neon_limb_material() {
	let kit = Kit::new("neon-r6");
	let map = kit.map(255, 255);
	for property in ["BaseTextureContent", "OverlayTextureContent"] {
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(0)));
		model.child(
			root,
			InstanceBuilder::new("CharacterMesh")
				.with_property("BodyPart", Enum::from_u32(1))
				.with_property("MeshContent", Content::from_uri(kit.mesh.as_str()))
				.with_property(property, Content::from_uri(map.as_str())),
		);
		model.part(&PartSpec { name: "Torso".into(), size: Vec3::new(2.0, 2.0, 1.0), material: materials::NEON, ..Default::default() });
		let scene = crate::scene::extract::extract(&model.into_document());
		let part = &scene.parts[0];
		assert_eq!(part.class, "Part");
		assert!(matches!(&part.geometry, Geometry::MeshPart { mesh, .. } if mesh == &kit.mesh));
		assert_eq!(part.texture.as_deref(), Some(map.as_str()), "{property}");
		let context = PartContext { neon_share: 1.0, use_2022: scene.materials.use_2022, viewport: false, surface_maps: false, play: false, stand_ins: None, local_keys: None };
		let mut errors = Vec::new();
		let surface = kit.renderer.part_material(part, &scene.materials, &mut errors, None, None);
		let mesh = kit.renderer.part_mesh(part).map(|mesh| (mesh, true));
		let (draw, _) = kit.renderer.prepare_part(part, mesh, surface, errors, 0, &context);
		assert!(draw.missing.is_empty(), "{:?}", draw.missing);
		assert_ne!(draw.instances[0].flags[1] & TEX_COLOR, 0, "{property}");
		assert_eq!(draw.instances[0].flags[0], materials::SHADING_NEON, "{property}");
	}
}

#[test]
fn only_a_loaded_neon_meshpart_texture_replaces_the_material() {
	let kit = Kit::new("neon-inputs");
	let map = kit.map(255, 255);
	let missing = file_uri(&kit.state.path().join("missing.png"));
	let prepare = |kind, material, texture: Option<&str>, appearance| {
		let mut model = ModelBuilder::new("Model");
		kit.card(&mut model, kind, texture, 0.0, Affine3A::IDENTITY, false);
		if appearance {
			let card = model.dom.get_by_ref(model.model).unwrap().children()[0];
			model.child(card, InstanceBuilder::new("SurfaceAppearance").with_property("ColorMapContent", Content::from_uri(map.as_str())));
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let part = Arc::make_mut(&mut scene.parts[0]);
		part.material = material;
		let context = PartContext { neon_share: 1.0, use_2022: scene.materials.use_2022, viewport: false, surface_maps: false, play: false, stand_ins: None, local_keys: None };
		let mut errors = Vec::new();
		let surface = kit.renderer.part_material(part, &scene.materials, &mut errors, None, None);
		let mesh = kit.renderer.part_mesh(part).map(|mesh| (mesh, true));
		let (prepared, _) = kit.renderer.prepare_part(part, mesh, surface, errors, 0, &context);
		assert!(prepared.material_missing.is_empty(), "{:?}", prepared.material_missing);
		if texture == Some(missing.as_str()) {
			assert!(prepared.missing.iter().any(|reason| reason.contains("drawn black")), "{:?}", prepared.missing);
		} else {
			assert!(prepared.missing.is_empty(), "{:?}", prepared.missing);
		}
		prepared.instances[0]
	};
	let textured = |material| prepare(Kind::MeshPart, material, Some(&map), false);
	let neon = textured(materials::NEON);
	let smooth = textured(272);
	assert_eq!(neon.flags, smooth.flags);
	assert_eq!(neon.params, smooth.params);
	assert_eq!(neon.specular, smooth.specular);
	let bare = prepare(Kind::MeshPart, materials::NEON, None, false);
	assert_eq!(bare.flags[0], materials::SHADING_NEON);
	let failed = prepare(Kind::MeshPart, materials::NEON, Some(&missing), false);
	assert_eq!(failed.flags[0], materials::SHADING_NEON);
	assert_eq!(failed.flags[1] & TEX_COLOR, 0);
	assert_eq!(failed.color, [0.0, 0.0, 0.0, 1.0]);
	let appearance = prepare(Kind::MeshPart, materials::NEON, Some(&map), true);
	assert_eq!(appearance.flags[0], materials::SHADING_STANDARD);
	assert_eq!(appearance.params[0], materials::SA_DEFAULT_ROUGHNESS);
	assert_ne!(appearance.flags[1] & TEX_SRGB, 0);
	assert_eq!(prepare(Kind::SpecialMesh, materials::NEON, Some(&map), false).flags[0], materials::SHADING_NEON);
	assert_eq!(textured(1088).params[1], 1.0, "Metal keeps its metalness");
}
