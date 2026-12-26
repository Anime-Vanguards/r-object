// parity-page: measured-rules group="Reflectance under a SurfaceAppearance"
//! What a part's Reflectance shows under a SurfaceAppearance, against an unmodified Studio, recorded through its documented scripting
//! API and screen captures (studio-public-api appearance-reflectance: day-0.luau, day-1.luau, no-specular-0.luau, no-specular-1.luau,
//! two takes each in Edit mode from separate sessions and the first two on a play test's client; day-03.luau, far-0.luau and
//! far-1.luau once; Studio 0.751.0.7511605), graphics quality level 21.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Content, ContentId, Vector3};

/// SmoothPlastic, Plastic, Metal, Glass (at Transparency 0.4), Neon, DiamondPlate, CorrodedMetal and Wood
const MATERIALS: [u32; 8] = [272, 256, 1088, 1568, 288, 1056, 1040, 512];

/// A SurfaceAppearance leaves nothing of the part's Reflectance, whatever the part's Material: with a ColorMap, with a MetalnessMap and
/// a RoughnessMap beside it, and with no map at all; at an EnvironmentSpecularScale of 1 and of 0. In Studio every ball with one looks
/// the same at Reflectance 0, 0.3 and 1, within 1 of 255, where a SmoothPlastic ball without one changes by up to 117.
#[test]
fn a_surface_appearance_hides_the_parts_reflectance() {
	const SIZE: (u32, u32) = (320, 160);
	let state = FixtureState::new("appearance-reflectance");
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(crate::render::test_gpu(), assets).expect("a renderer");
	let mesh_path = state.path().join("card.mesh");
	std::fs::write(&mesh_path, super::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
	let mesh = file_uri(&mesh_path);
	let picture = |name: &str, left: [u8; 3], right: [u8; 3]| {
		let path = state.path().join(name);
		let rgba: Vec<u8> = (0..16u32 * 16).flat_map(|i| if i % 16 < 8 { left } else { right }.into_iter().chain([255])).collect();
		crate::output::write_png(&path, 16, 16, &rgba, false).unwrap();
		file_uri(&path)
	};
	let (paint, metal, rough) = (picture("paint.png", [40, 160, 60], [180, 170, 60]), picture("metal.png", [0; 3], [255; 3]), picture("rough.png", [60; 3], [60; 3]));
	let sky = picture("sky.png", [30, 60, 220], [30, 60, 220]);
	// the maps of each row's SurfaceAppearance; the last row has none
	let rows: [Option<Vec<(&str, &String)>>; 4] = [Some(vec![("ColorMap", &paint)]), Some(vec![("ColorMap", &paint), ("MetalnessMap", &metal), ("RoughnessMap", &rough)]), Some(vec![]), None];
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, -60.0], target: [0.0; 3], fov: 20.0 };
	let project = camera.place(None, SIZE.0, SIZE.1).view_projection(SIZE.0 as f32 / SIZE.1 as f32);
	let draw = |reflectance: f32, specular: f32| -> Vec<Vec<[u8; 3]>> {
		let mut model = ModelBuilder::new("Cards");
		let mut points = Vec::new();
		for (r, maps) in rows.iter().enumerate() {
			for (c, material) in MATERIALS.into_iter().enumerate() {
				let at = Vec3::new((c as f32 - 3.5) * 5.0, (1.5 - r as f32) * 5.0, 0.0);
				let part = model.part(&PartSpec { class: "MeshPart", name: "Card".into(), cframe: Affine3A::from_translation(at), size: Vec3::new(4.0, 4.0, 0.05), color: [255, 200, 150], material, transparency: if material == 1568 { 0.4 } else { 0.0 }, reflectance, cast_shadow: false, ..Default::default() });
				model.set(part, "MeshContent", Content::from_uri(mesh.as_str()));
				model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
				if let Some(maps) = maps {
					model.child(part, maps.iter().fold(InstanceBuilder::new("SurfaceAppearance"), |appearance, (key, map)| appearance.with_property(*key, ContentId::from(map.as_str()))));
				}
				// one on each half of the maps
				points.extend([-1.0, 1.0].map(|x| at + Vec3::X * x));
			}
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		assert_eq!(scene.parts.iter().filter(|part| part.surface_appearance.is_some()).count(), 24);
		let environment = &mut scene.environment;
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| sky.clone()), celestial_bodies_shown: false, star_count: 0, ..Default::default() });
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (1.0, specular);
		let view = ViewRequest { width: SIZE.0, height: SIZE.1, camera: camera.clone(), background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = renderer.render(&scene, &[view]).unwrap();
		let pixel = |point: &Vec3| -> [u8; 3] {
			let clip = project * point.extend(1.0);
			let (x, y) = (((clip.x / clip.w * 0.5 + 0.5) * SIZE.0 as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * SIZE.1 as f32) as usize);
			images[0].rgba[(y * SIZE.0 as usize + x) * 4..][..3].try_into().unwrap()
		};
		points.chunks(MATERIALS.len() * 2).map(|row| row.iter().map(pixel).collect()).collect()
	};
	let apart = |a: [u8; 3], b: [u8; 3]| (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap();
	for specular in [1.0, 0.0] {
		let (none, some, full) = (draw(0.0, specular), draw(0.3, specular), draw(1.0, specular));
		for row in 0..3 {
			assert!(none[row].iter().all(|pixel| pixel.iter().any(|&value| value > 10)), "each card shows: {:?}", none[row]);
			assert_eq!(some[row], none[row], "specular {specular}, row {row}: Reflectance 0.3 against 0");
			assert_eq!(full[row], none[row], "specular {specular}, row {row}: Reflectance 1 against 0");
		}
		assert!((0..4).all(|i| apart(full[3][i], none[3][i]) > 40), "SmoothPlastic and Plastic without one mirror the sky: {:?}, {:?}", full[3], none[3]);
	}
}
