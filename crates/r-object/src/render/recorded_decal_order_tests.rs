// parity-page: measured-rules group="Decals of see-through parts at one distance"
//! Which of two parts' Decals shows on top where both parts have one centre, against an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api tied-order: zindex.luau, takes in Edit mode from separate sessions
//! and one of a playtest's client, Studio 0.751.0.7511605), graphics quality level 21. The recording's FileMesh is a ball Studio comes
//! with; the one here is the tests' own square.

use super::fixture_state::file_uri;
use super::recorded_mesh_sort_tests::squares;
use super::texture_alpha_tests::Kit;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ContentId, Enum, Vector3};

/// The Decals of see-through parts on one centre draw by their ZIndex, the higher on top, whichever part was made first and whichever is
/// larger; parts at two distances keep their distances' order, a hundredth of a stud apart too, and Decals of one ZIndex the order the
/// parts were made in. r-object 0.34.0 heeded the ZIndex of one part's Decals only.
#[test]
fn the_decals_of_parts_at_one_place_draw_by_zindex() {
	let kit = Kit::new("decal-order");
	let square = kit.state.path().join("square.mesh");
	std::fs::write(&square, squares(&[(Vec3::ZERO, 0.5)])).unwrap();
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	// (what the parts are, how much further away red's is, red's ZIndex beside blue's 1, the recorded colours on top)
	let rows = [
		("FileMeshes", 0.0, 5, ["red"; 4]),
		("blocks", 0.0, 5, ["red"; 4]),
		("FileMeshes, red further away", 0.01, 5, ["blue"; 4]),
		("FileMeshes, one ZIndex", 0.0, 1, ["blue", "red", "blue", "red"]),
	];
	let cell = |row: usize, column: usize| Vec3::new((column as f32 - 1.5) * 3.4, (1.5 - row as f32) * 3.4, (row * 4 + column) as f32 * -0.2);
	let mut model = ModelBuilder::new("Order");
	for (row, (kind, further, zindex, _)) in rows.into_iter().enumerate() {
		for column in 0..4 {
			// (red larger, then blue; each with red's part made first, then with blue's)
			for red in if column % 2 == 0 { [true, false] } else { [false, true] } {
				let side = if red == (column < 2) { 2.8 } else { 2.0 };
				let at = cell(row, column) - Vec3::Z * if red { further } else { 0.0 };
				let part = model.part(&PartSpec { cframe: Affine3A::from_translation(at), size: Vec3::new(side, side, 0.4), transparency: 1.0, cast_shadow: false, ..Default::default() });
				if kind != "blocks" {
					let mesh = InstanceBuilder::new("SpecialMesh")
						.with_property("MeshType", Enum::from_u32(crate::scene::extract::mesh_type::FILE_MESH))
						.with_property("MeshId", ContentId::from(file_uri(&square)))
						.with_property("Scale", Vector3::new(side, side, 1.0));
					model.child(part, mesh);
				}
				// (NormalId Back 2, towards the camera)
				let decal = InstanceBuilder::new("Decal")
					.with_property("Texture", ContentId::from(file_uri(&white)))
					.with_property("Face", Enum::from_u32(2))
					.with_property("Color3", if red { Color3::new(1.0, 0.0, 0.0) } else { Color3::new(0.0, 0.0, 1.0) })
					.with_property("Transparency", 0.5f32)
					.with_property("ZIndex", if red { zindex } else { 1i32 });
				model.child(part, decal);
			}
		}
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let env = &mut scene.environment;
	(env.brightness, env.ambient, env.outdoor_ambient, env.global_shadows) = (0.0, Vec3::ONE, Vec3::ONE, false);
	let (width, height) = (480, 384);
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 60.0], target: [0.0; 3], fov: 14.0 };
	let project = camera.place(None, width, height).view_projection(width as f32 / height as f32);
	let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let pixels = kit.render(&scene, &request);
	for (row, (kind, _, _, recorded)) in rows.into_iter().enumerate() {
		let drawn = [0, 1, 2, 3].map(|column| {
			// (beside the middle, off the edge the two triangles of a square share)
			let clip = project * (cell(row, column) + Vec3::new(0.3, 0.1, 0.0)).extend(1.0);
			let (x, y) = (((clip.x / clip.w * 0.5 + 0.5) * width as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * height as f32) as usize);
			let pixel = &pixels[(y * width as usize + x) * 3..][..3];
			assert!(pixel[0].min(pixel[2]) > 20.0, "{kind}, column {column}: each shows through the other: {pixel:?}");
			assert!((pixel[0] - pixel[2]).abs() > 10.0, "{kind}, column {column}: one of them is on top: {pixel:?}");
			if pixel[0] > pixel[2] { "red" } else { "blue" }
		});
		assert_eq!(drawn, recorded, "{kind}: on top, with red's part made first and then blue's, red larger and then blue");
	}
}
