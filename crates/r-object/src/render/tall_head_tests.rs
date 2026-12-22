//! Regression tests of a SpecialMesh Head drawn as a plain cylinder ([`plain_head`]), r-object's pictures against one another: what
//! Studio shows of such a Head is in recorded_tall_heads_tests.

use super::recorded_tall_heads_tests::{Head, Heads};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};

/// Boxes just short of the cut-off and just past it, made by Size and by Scale.
fn at_the_cut() -> Vec<(Head, bool)> {
	let mut heads = Vec::new();
	for (x, z, rounded, plain) in [(1.0, 1.0, 2.8, 2.85), (0.5, 0.5, 1.4, 1.425), (0.25, 0.25, 0.7, 0.7125), (0.5, 1.0, 2.2, 2.5), (1.0, 0.25, 1.85, 2.2), (1.0, 2.0, 4.4, 5.0)] {
		for (tall, plain) in [(rounded, false), (plain, true)] {
			heads.push((Head::new(Vec3::new(x, tall, z)), plain));
			heads.push((Head { scale: Vec3::new(x, -tall, z), ..Head::new(Vec3::ONE) }, plain));
		}
	}
	heads
}

/// The cut-off is the same whichever head mesh there is: one the test supplies (a block), drawn up to it and not past it, or none
/// that can be read, where the cylinder drawn in its place is smaller than the plain one, which fills the mesh's box.
#[test]
fn the_cut_off_needs_no_head_mesh() {
	let key = format!("mesh:{HEAD_MESH}");
	let supplied = Heads::new("supplied");
	supplied.renderer.meshes.insert_cached(key.clone(), GpuMesh::upload(&supplied.renderer.gpu, "a block", &geometry::block()));
	let missing = Heads::new("missing");
	assert!(missing.renderer.meshes.get_or_load(&key, || Err(anyhow!("no head mesh"))).is_err());
	assert!(missing.renderer.load_mesh(HEAD_MESH).is_err());
	for (head, plain) in at_the_cut() {
		let scene = Head::scene(vec![head]);
		let part = &scene.parts[0];
		let Geometry::Special { scale, .. } = &part.geometry else { panic!("a SpecialMesh") };
		let of_box = |local: &Affine3A, mesh: &GpuMesh| {
			let (low, high) = transformed_bounds(local, mesh.bounds);
			let size = part.size * scale.abs();
			(high - low) / Vec3::new(size.x.min(size.z), size.y, size.x.min(size.z))
		};
		let (mesh, local, _) = supplied.renderer.part_mesh(part).unwrap();
		let cylinder = Arc::ptr_eq(&mesh, &supplied.renderer.primitives[&Primitive::Cylinder]);
		assert_eq!(cylinder, plain, "Size {:?}, Scale {scale:?}", part.size);
		assert!(!plain || of_box(&local, &mesh).abs_diff_eq(Vec3::ONE, 1e-4), "Size {:?}, Scale {scale:?}: a plain Head fills its box", part.size);
		let (mesh, local, _) = missing.renderer.part_mesh(part).unwrap();
		let share = if plain { Vec3::ONE } else { Vec3::new(0.958, 0.962, 0.958) };
		assert!(of_box(&local, &mesh).abs_diff_eq(share, 1e-4), "Size {:?}, Scale {scale:?} without a head mesh: {} of its box", part.size, of_box(&local, &mesh));
	}
}

/// A Head of 1 x 4 x 1 studs with a Decal or a Texture on every face, by its Size or its Scale, is the Cylinder of its box.
#[test]
fn a_tall_head_is_the_cylinder_of_its_box() {
	let heads = Heads::new("cylinder");
	let draw = |scene: Scene| heads.picture(scene, [4.0, 5.0, -20.0], [0.0; 3], 14.0);
	let mut model = ModelBuilder::new("Cylinder");
	model.part(&PartSpec { cframe: Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), size: Vec3::new(4.0, 1.0, 1.0), color: [255; 3], shape: Some(2), ..Default::default() });
	let cylinder = draw(crate::scene::extract::extract(&model.into_document()));
	let images: Vec<_> = (0..6).map(|face| heads.image(if face % 2 == 0 { "Decal" } else { "Texture" }, face, 1.0)).collect();
	for (size, scale) in [(Vec3::new(1.0, 4.0, 1.0), Vec3::ONE), (Vec3::ONE, Vec3::new(1.0, 4.0, 1.0))] {
		let head = draw(Head::scene(vec![Head { scale, images: images.clone(), ..Head::new(size) }]));
		assert!(head.iter().zip(&cylinder).all(|(&head, &cylinder)| head.abs_diff(cylinder) <= 1), "Size {size:?}, Scale {scale:?}");
	}
}
