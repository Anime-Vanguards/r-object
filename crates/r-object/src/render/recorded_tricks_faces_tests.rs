// parity-page: doc-tests area=surfaces
//! The face on an R6 character's Head against an unmodified Studio in Edit mode (studio-public-api, Studio 0.751.0.7511587,
//! graphics quality level 21, 640 x 360; two takes in separate sessions, alike to the pixel): the scene board's place files
//! tools/board/places/no-face-tag.rbxlx and -2.rbxlx (rigs of our own, written by a script, no scripts in them), loaded as
//! they are. Each test draws the file from the recording's camera and counts the dark pixels, every channel below 60, over each
//! rig's head front: face.png's eyes and mouth are the only dark there.

use std::path::Path;

use super::docs_light_tests::Views;
use super::*;

const SIZE: (u32, u32) = (640, 360);
/// tricks.py `head-mesh-no-face-tag`: eye, target and vertical field of view.
const EYE: Vec3 = Vec3::new(0.0, 3.6, -13.0);
const TARGET: Vec3 = Vec3::new(0.0, 3.2, 0.0);
const FOV: f32 = 45.0;

/// The dark pixels over the head fronts of the rigs standing at x = -4, 0 and 4, in that place file as r-object draws it.
fn dark_on_heads(file: &str) -> [usize; 3] {
	let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/board/places").join(file);
	let scene = crate::scene::extract::extract(&crate::scene::load::read_file(&path).expect("the place file"));
	let camera = CameraSpec::LookAt { eye: EYE.to_array(), target: TARGET.to_array(), fov: FOV };
	let request = ViewRequest { width: SIZE.0, height: SIZE.1, camera, ..Default::default() };
	let (images, _) = Views::new().renderer.render(&scene, &[request]).expect("a render");
	let rgba = &images[0].rgba;
	let (width, height) = (SIZE.0 as f32, SIZE.1 as f32);
	let ahead = (TARGET - EYE).normalize();
	let right = ahead.cross(Vec3::Y).normalize();
	let up = right.cross(ahead);
	let pixel = |point: Vec3| {
		let offset = point - EYE;
		let scale = height / 2.0 / (FOV.to_radians() / 2.0).tan() / offset.dot(ahead);
		(width / 2.0 + scale * offset.dot(right), height / 2.0 - scale * offset.dot(up))
	};
	[-4.0f32, 0.0, 4.0].map(|x| {
		let (a, b) = (pixel(Vec3::new(x + 0.5, 4.85, -0.6)), pixel(Vec3::new(x - 0.5, 4.15, -0.6)));
		let (columns, rows) = (a.0.min(b.0) as usize..a.0.max(b.0) as usize, a.1.min(b.1) as usize..a.1.max(b.1) as usize);
		rows.flat_map(|row| columns.clone().map(move |column| (row, column)))
			.filter(|&(row, column)| (0..3).all(|channel| rgba[(row * SIZE.0 as usize + column) * 4 + channel] < 60))
			.count()
	})
}

/// Decides "An R6 Head whose FileMesh is tagged NoFace". A Humanoid's R6 Head whose SpecialMesh is a FileMesh carrying the
/// CollectionService tag NoFace shows no face: 0 dark pixels of 850 over its front in Studio, where the untagged rig beside it
/// shows 53 and the tagged one without a Humanoid 44 (r-object drew 44 on all three). Recording:
/// obj-tricks/studio-edit-tricks/2026-12-21-001541-0cf2fb, scene tricks/head-mesh-no-face-tag, key c451e7a92618dc5ffc661977
/// (take 1; take 2, session 2026-12-21-001730-de00bf, alike).
#[test]
fn recorded_an_r6_head_whose_file_mesh_is_tagged_no_face() {
	let [tagged, untagged, no_humanoid] = dark_on_heads("no-face-tag.rbxlx");
	assert!(tagged <= 2, "the tagged head with a Humanoid: {tagged} dark pixels, none expected");
	assert!(untagged >= 20 && no_humanoid >= 20, "the untagged head {untagged}, the tagged one without a Humanoid {no_humanoid}: a face expected on both");
}

/// Decides "NoFace on an R6 Head hides a Decal of any name and a Texture". Under the tag a Decal named logo and a Texture show
/// nothing (0 dark pixels each in Studio), and a MeshType Head mesh under the tag shows the face (40). Recording:
/// obj-tricks/studio-edit-tricks/2026-12-21-001933-81713a, scene tricks/head-mesh-no-face-tag-2, key 68d56a03727bffb5944092b8
/// (take 1; take 2, session 2026-12-21-002124-531118, alike).
#[test]
fn recorded_no_face_hides_a_decal_of_any_name_and_a_texture() {
	let [logo, texture, built_in] = dark_on_heads("no-face-tag-2.rbxlx");
	assert!(logo <= 2 && texture <= 2, "under the tag: a Decal named logo {logo}, a Texture {texture} dark pixels, none expected");
	assert!(built_in >= 20, "a tagged MeshType Head: {built_in} dark pixels, a face expected");
}
