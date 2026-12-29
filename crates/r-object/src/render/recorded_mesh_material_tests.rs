// parity-page: measured-rules group="Materials on SpecialMeshes"
//! Which SpecialMeshes show their part's Material, and how it lies on them and on BlockMeshes and CylinderMeshes, against an unmodified
//! Studio, recorded through its documented scripting API and screen captures (studio-public-api mesh-material: types.luau, scales.luau,
//! looks.luau and cylinder.luau, two takes each in Edit mode from separate sessions and one on a play test's client; variant.luau, the two
//! in Edit mode; Studio 0.751.0.7511605), graphics quality level 21.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::extract::mesh_type as kind;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, Vector3};

const SMOOTH_PLASTIC: u32 = 272;
const WOOD: u32 = 512;

/// One part, in `material`, with `mesh`'s class, MeshType, Scale and Offset when it has one, and a MaterialVariant of the test's own
/// picture (`map`) named Painted.
fn scene(part: PartSpec, mesh: Option<(&'static str, u32, Vec3, Vec3, Option<&str>)>, map: Option<&str>) -> Scene {
	let mut model = ModelBuilder::new("Shape");
	let body = model.part(&PartSpec { name: "Shape".into(), color: [220; 3], ..part });
	if let Some((class, mesh_type, scale, offset, file)) = mesh {
		let vector = |v: Vec3| Vector3::new(v.x, v.y, v.z);
		let mut child = InstanceBuilder::new(class).with_property("Scale", vector(scale)).with_property("Offset", vector(offset));
		if class == "SpecialMesh" {
			child = child.with_property("MeshType", Enum::from_u32(mesh_type));
		}
		if let Some(file) = file {
			child = child.with_property("MeshId", ContentId::from(file));
		}
		model.child(body, child);
	}
	if let Some(map) = map {
		model.set(body, "MaterialVariant", "Painted");
		let root = model.model;
		model.child(root, InstanceBuilder::new("MaterialVariant").with_name("Painted").with_property("BaseMaterial", Enum::from_u32(SMOOTH_PLASTIC)).with_property("ColorMap", ContentId::from(map)).with_property("StudsPerTile", 3.0_f32));
	}
	crate::scene::extract::extract(&model.into_document())
}

const SIDE: u32 = 192;

struct Bench {
	renderer: Renderer,
	state: FixtureState,
	/// The variant's picture: four colours, none like another turned or mirrored
	picture: String,
}

impl Bench {
	fn new(name: &str) -> Self {
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let picture = state.path().join("painted.png");
		let rgba: Vec<u8> = (0..32u32 * 32).flat_map(|i| match (i % 32 < 12, i / 32 < 20) {
			(true, true) => [230, 40, 40, 255],
			(true, false) => [40, 200, 60, 255],
			(false, true) => [50, 70, 230, 255],
			(false, false) => [240, 220, 60, 255],
		}).collect();
		crate::output::write_png(&picture, 32, 32, &rgba, true).unwrap();
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), picture: file_uri(&picture), state }
	}

	fn draw(&self, scene: &Scene) -> Vec<u8> {
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, -24.0], target: [0.0; 3], fov: 30.0 };
		let view = ViewRequest { width: SIDE, height: SIDE, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		self.renderer.render(scene, &[view]).unwrap().0.swap_remove(0).rgba
	}
}

/// How many pixels of a picture show something before the black.
fn drawn(picture: &[u8]) -> usize {
	picture.chunks_exact(4).filter(|pixel| pixel[..3].iter().any(|&channel| channel > 20)).count()
}

/// How many pixels of two pictures are more than `by` levels of 255 apart.
fn apart(a: &[u8], b: &[u8], by: u8) -> usize {
	a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > by)).count()
}

/// A SpecialMesh of MeshType Brick, Sphere, Cylinder, Wedge, Torso and CornerWedge and a BlockMesh show their part's Material: in Studio
/// each looks as the plain part of that shape and of the size drawn, with the picture tiled in studs of that size, whatever the part's
/// own Size and the mesh's Scale, and moved along with the Offset. A Head and a FileMesh show none of it.
#[test]
fn a_special_mesh_shows_its_parts_material_as_the_plain_part_of_its_size_does() {
	let bench = Bench::new("mesh-material");
	let picture = bench.picture.clone();
	let draw = |scene: &Scene| bench.draw(scene);
	let card = bench.state.path().join("card.mesh");
	std::fs::write(&card, super::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
	let card = file_uri(&card);
	let turned = Affine3A::from_rotation_translation(glam::Quat::from_euler(glam::EulerRot::XYZ, 0.45, 0.6, 0.0), Vec3::ZERO);
	let part = |size: Vec3, shape: Option<u32>| PartSpec { cframe: turned, size, shape, material: SMOOTH_PLASTIC, ..Default::default() };
	// the mesh, its part's Size, its Scale and Offset, and the plain part it looks as: its Shape and size
	let shapes = [
		("SpecialMesh", kind::BRICK, Vec3::splat(3.0), Vec3::splat(2.0), Vec3::ZERO, 1, Vec3::splat(6.0)),
		("SpecialMesh", kind::BRICK, Vec3::splat(4.0), Vec3::new(1.5, 1.0, 1.0), Vec3::new(0.5, 1.0, 0.0), 1, Vec3::new(6.0, 4.0, 4.0)),
		("SpecialMesh", kind::SPHERE, Vec3::splat(12.0), Vec3::splat(0.5), Vec3::ZERO, 0, Vec3::splat(6.0)),
		("SpecialMesh", kind::CYLINDER, Vec3::splat(4.0), Vec3::new(1.5, 1.0, 1.0), Vec3::ZERO, 2, Vec3::new(6.0, 4.0, 4.0)),
		("SpecialMesh", kind::WEDGE, Vec3::splat(4.0), Vec3::new(1.0, 1.5, 1.0), Vec3::ZERO, 3, Vec3::new(4.0, 6.0, 4.0)),
		("SpecialMesh", kind::TORSO, Vec3::splat(5.0), Vec3::ONE, Vec3::ZERO, 1, Vec3::splat(5.0)),
		("SpecialMesh", kind::CORNER_WEDGE, Vec3::splat(5.0), Vec3::ONE, Vec3::ZERO, 4, Vec3::splat(5.0)),
		("BlockMesh", 0, Vec3::splat(0.5), Vec3::new(10.0, 8.0, 6.0), Vec3::ZERO, 1, Vec3::new(5.0, 4.0, 3.0)),
	];
	for (class, mesh_type, size, scale, offset, shape, drawn) in shapes {
		let mesh = Some((class, mesh_type, scale, offset, None));
		let shown = draw(&scene(part(size, None), mesh, Some(&picture)));
		let plain = PartSpec { cframe: turned * Affine3A::from_translation(offset), ..part(drawn, Some(shape)) };
		let what = format!("{class} {mesh_type} at {size} x {scale}");
		assert!(apart(&shown, &draw(&scene(plain, None, Some(&picture))), 2) < 20, "{what} looks as the plain part of {drawn}");
		assert!(apart(&shown, &draw(&scene(part(size, None), mesh, None)), 40) > 2000, "{what} shows the picture");
	}
	for (mesh_type, file) in [(kind::HEAD, None), (kind::FILE_MESH, Some(card.as_str()))] {
		let mesh = Some(("SpecialMesh", mesh_type, Vec3::splat(1.2), Vec3::ZERO, file));
		let shown = draw(&scene(part(Vec3::splat(4.0), None), mesh, Some(&picture)));
		assert!(drawn(&shown) > 1000, "MeshType {mesh_type} draws");
		assert_eq!(apart(&shown, &draw(&scene(part(Vec3::splat(4.0), None), mesh, None)), 0), 0, "MeshType {mesh_type} shows no material");
	}
	// a built-in material's maps alike
	let maps = |mesh| {
		let scene = scene(PartSpec { material: WOOD, ..part(Vec3::splat(4.0), None) }, mesh, None);
		bench.renderer.part_material(&scene.parts[0], &scene.materials, &mut Vec::new(), None, None).key
	};
	let special = |mesh_type| Some(("SpecialMesh", mesh_type, Vec3::ONE, Vec3::ZERO, None));
	let wood = maps(None);
	assert!(wood.color.is_some(), "Wood has a colour map");
	assert!(maps(special(kind::BRICK)) == wood && maps(special(kind::SPHERE)) == wood, "a Brick and a Sphere in Wood");
	assert!(maps(special(kind::HEAD)) == MaterialKey::default(), "a Head in Wood");
}

/// A CylinderMesh's material lies on its sides as on a Cylinder Part stood up by half a turn about Y and a quarter turn back about Z, and
/// on its ends as on one a quarter turn further round: in Studio the first looks the same on the sides seen from +Z, -X and +X, the
/// second on the ends and on the sides seen from -Z and +X.
#[test]
fn a_cylinder_mesh_lays_its_material_up_its_sides_and_towards_z_on_its_ends() {
	use std::f32::consts::{FRAC_PI_2, PI};

	let bench = Bench::new("cylinder-mesh-material");
	let seen = |x: f32, y: f32| Affine3A::from_rotation_y(PI) * Affine3A::from_rotation_x(x) * Affine3A::from_rotation_y(y);
	// (from where, the Cylinder's turn): two from level, no end in sight; one with the top in sight, one with the bottom
	for (index, (cframe, turn)) in [(seen(0.0, 0.6), PI), (seen(0.0, -0.6), PI), (seen(0.4, PI + 0.6), 1.5 * PI), (seen(-0.7, PI + 0.6), 1.5 * PI)].into_iter().enumerate() {
		let part = |cframe, size, shape| PartSpec { cframe, size, shape, material: SMOOTH_PLASTIC, ..Default::default() };
		let stood = part(cframe * Affine3A::from_rotation_y(turn) * Affine3A::from_rotation_z(-FRAC_PI_2), Vec3::new(7.0, 5.0, 5.0), Some(2));
		let cylinder = bench.draw(&scene(stood, None, Some(&bench.picture)));
		let mesh = Some(("CylinderMesh", 0, Vec3::new(1.0, 2.0, 1.0), Vec3::ZERO, None));
		let [painted, plain] = [Some(bench.picture.as_str()), None].map(|picture| bench.draw(&scene(part(cframe, Vec3::new(5.0, 3.5, 5.0), None), mesh, picture)));
		assert!(apart(&painted, &plain, 40) > 2000, "view {index} shows the picture");
		// (the two rings' corners are turned apart: a few pixels of the silhouette differ)
		let off = apart(&cylinder, &painted, 40);
		assert!(off < 150, "view {index}: {off} pixels off the Cylinder's");
	}
}

/// What is fetched ahead of a render for a part with a mesh in it is what it shows: its MaterialVariant's maps, else its Material's, and
/// none for a Head or for a MeshType that draws nothing.
#[test]
fn the_maps_fetched_for_a_mesh_are_those_it_shows() {
	let fetched = |mesh_type: u32, map: Option<&str>| {
		let part = PartSpec { material: if map.is_some() { SMOOTH_PLASTIC } else { WOOD }, ..Default::default() };
		downloads(&scene(part, Some(("SpecialMesh", mesh_type, Vec3::ONE, Vec3::ZERO, None)), map)).len()
	};
	let of_wood = super::materials::built_in_textures(WOOD, true).expect("Wood's maps").maps.into_iter().flatten().count();
	assert!(of_wood > 0, "Wood has maps");
	let own = "rbxassetid://1";
	for shows in [kind::BRICK, kind::SPHERE, kind::CORNER_WEDGE] {
		assert_eq!((fetched(shows, None), fetched(shows, Some(own))), (of_wood, 1), "MeshType {shows}: Wood's and a variant's");
	}
	for shows_none in [kind::HEAD, kind::PRISM, kind::PYRAMID, kind::PARALLEL_RAMP, kind::RIGHT_ANGLE_RAMP] {
		assert_eq!((fetched(shows_none, None), fetched(shows_none, Some(own))), (0, 0), "MeshType {shows_none}");
	}
}
