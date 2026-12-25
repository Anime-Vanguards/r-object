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

/// Which of two parts' Decals lie on top where one of the parts has two of them, red at ZIndex 1 and green at 5, and the other, on the same
/// centre, a blue one at 3: from the top down green, blue, red, whichever part was made first, whichever is larger and whichever of the two
/// Decals was put on first. With all three at ZIndex 1 the later part's lies on top, though green was put on last. Recorded with our own
/// automation tool (studio-automation at identity 2, graphics quality level 21, fleet-1224-worldtext/zindex): ten pairs from two cameras, in
/// two sessions that agree.
#[test]
fn zindex_goes_across_two_parts_where_one_has_two_decals() {
	let kit = Kit::new("decal-order-two");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let place = |pair: usize| Vec3::new((2.0 - (pair % 5) as f32) * 2.3, if pair < 5 { 3.7 } else { 1.3 }, 0.0);
	let mut model = ModelBuilder::new("Order");
	for pair in 0..10 {
		let one_zindex = pair > 7;
		let (two_first, two_larger, green_first) = (pair % 2 == 0 || one_zindex, pair & 2 == 0 && pair != 9, pair & 4 != 0);
		let mut part = |larger: bool| {
			let side = if larger { 1.9 } else { 1.5 };
			model.part(&PartSpec { cframe: Affine3A::from_translation(place(pair)), size: Vec3::new(side, side, 0.4), transparency: 1.0, cast_shadow: false, ..Default::default() })
		};
		let (two, one) = if two_first {
			let two = part(two_larger);
			(two, part(!two_larger))
		} else {
			let one = part(!two_larger);
			(part(two_larger), one)
		};
		let (red, green, blue) = ((two, [0.6, 0.0, 0.0], 1), (two, [0.0, 0.6, 0.0], 5), (one, [0.0, 0.0, 0.6], 3));
		for (on, [r, g, b], zindex) in if green_first { [green, red, blue] } else { [red, green, blue] } {
			// (NormalId Front 5, towards the camera)
			let decal = InstanceBuilder::new("Decal")
				.with_property("Texture", ContentId::from(file_uri(&white)))
				.with_property("Face", Enum::from_u32(5))
				.with_property("Color3", Color3::new(r, g, b))
				.with_property("Transparency", 0.5f32)
				.with_property("ZIndex", if one_zindex { 1i32 } else { zindex });
			model.child(on, decal);
		}
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let env = &mut scene.environment;
	(env.brightness, env.ambient, env.outdoor_ambient, env.global_shadows) = (0.0, Vec3::ONE, Vec3::ONE, false);
	let (width, height) = (644, 404);
	for eye in [[2.5, 4.2, -9.5], [-3.1, 4.4, -9.4]] {
		let camera = CameraSpec::LookAt { eye, target: [0.0, 2.5, 0.0], fov: 50.0 };
		let project = camera.place(None, width, height).view_projection(width as f32 / height as f32);
		let request = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let pixels = kit.render(&scene, &request);
		for pair in 0..10 {
			// (beside the middle, off the edge the two triangles of a face share)
			let clip = project * (place(pair) + Vec3::new(0.2, 0.1, -0.2)).extend(1.0);
			let (x, y) = (((clip.x / clip.w * 0.5 + 0.5) * width as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * height as f32) as usize);
			let pixel = &pixels[(y * width as usize + x) * 3..][..3];
			// (each lets half through, so the one on top shows the most)
			let mut drawn = [("red", pixel[0]), ("green", pixel[1]), ("blue", pixel[2])];
			drawn.sort_by(|a, b| b.1.total_cmp(&a.1));
			assert!(drawn[0].1 > drawn[1].1 + 6.0 && drawn[1].1 > drawn[2].1 + 6.0, "pair {pair}: {pixel:?}");
			let recorded = if pair > 7 { ["blue", "green", "red"] } else { ["green", "blue", "red"] };
			assert_eq!(drawn.map(|(name, _)| name), recorded, "pair {pair} from {eye:?}");
		}
	}
}
