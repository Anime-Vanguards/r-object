// parity-page: measured-rules group="Decals on round SpecialMeshes"
//! Where the `Decal`s and `Texture`s of a SpecialMesh `Sphere` and `Cylinder` show in an unmodified Studio, recorded through its
//! documented scripting API and screen captures (studio-public-api special-ball-decals: round-meshes.luau, Studio 0.751.0.7511608, graphics
//! quality level 21, a view of 2734 x 1216 pixels, three sessions alike): `recorded_round_mesh_decals.txt`, what 9 x 9 points of each of
//! [`ROWS`]' 12 parts show. An image of four colours: `r`ed top left, `g`reen top right, `b`lue bottom left, `y`ellow bottom right; `-` none
//! of it, and `.` a point not compared: within 2 pixels of a border, or in the lower right corner, where Studio's own notice stood (all of the
//! image that the last part of each picture's last row shows). It holds where the image lies, not how strongly it shows.

use glam::{Affine3A, Mat3, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Enum, Vector2, Vector3};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::extract::mesh_type::{CYLINDER, SPHERE};

const RECORDED: &str = include_str!("recorded_round_mesh_decals.txt");

/// What a row's parts carry on their one face.
#[derive(Clone, Copy, Debug)]
enum Image {
	Decal,
	/// UVOffset (0.25, 0.1) and UVScale (1.5, 1.2)
	Moved,
	/// A Texture of 1.5 x 2.2 studs a tile, 0.3 and 0.5 studs along
	Tiled,
}

/// A row of parts alike but for the face their image is on: the picture it is in, its line there from the top, Size, MeshType, Scale,
/// Offset, the part's Transparency, and the image.
type Row = (usize, usize, [f32; 3], u32, [f32; 3], [f32; 3], f32, Image);

const ONE: [f32; 3] = [1.0; 3];
const NONE: [f32; 3] = [0.0; 3];
const CUBE: [f32; 3] = [4.0; 3];
const LONG: [f32; 3] = [4.0, 3.0, 4.6];

#[rustfmt::skip]
const ROWS: [Row; 14] = [
	(0, 0, LONG, SPHERE, [1.0, 1.3, 0.7], [0.4, -0.3, 0.2], 0.0, Image::Decal),
	(0, 1, LONG, CYLINDER, [1.0, 1.3, 0.7], [0.4, -0.3, 0.2], 0.0, Image::Decal),
	(0, 2, LONG, SPHERE, [1.0, 1.3, 0.7], [0.4, -0.3, 0.2], 0.0, Image::Tiled),
	(0, 3, LONG, CYLINDER, [1.0, 1.3, 0.7], [0.4, -0.3, 0.2], 0.0, Image::Tiled),
	(1, 1, CUBE, SPHERE, ONE, NONE, 0.0, Image::Tiled),
	(1, 3, CUBE, CYLINDER, ONE, NONE, 0.0, Image::Tiled),
	(1, 4, CUBE, SPHERE, ONE, NONE, 0.0, Image::Moved),
	(1, 5, CUBE, CYLINDER, ONE, NONE, 0.0, Image::Moved),
	(2, 0, CUBE, SPHERE, [-1.0, 1.0, 0.8], NONE, 0.0, Image::Decal),
	(2, 1, CUBE, CYLINDER, [1.0, -1.0, 0.8], NONE, 0.0, Image::Decal),
	(2, 2, CUBE, SPHERE, ONE, NONE, 0.5, Image::Decal),
	(2, 3, CUBE, CYLINDER, ONE, NONE, 0.5, Image::Decal),
	(2, 4, ONE, SPHERE, [4.4, 3.0, 5.0], NONE, 0.0, Image::Tiled),
	(2, 5, [5.0, 2.0, 4.0], CYLINDER, ONE, NONE, 0.0, Image::Decal),
];

/// The recordings' camera: 130 studs before the middle of the parts, which stand 8 studs apart, 12 in a row.
const DISTANCE: f32 = 130.0;
const FOV: f32 = 21.5;
const VIEW: (f32, f32) = (2734.0, 1216.0);

/// Where the part of a `column` and of a `line` from the top stands.
fn place(line: usize, column: usize) -> Vec3 {
	Vec3::new((column as f32 - 5.5) * 8.0, (2.5 - line as f32) * 8.0, 0.0)
}

/// A part turned so that `face` (a NormalId) faces the camera, in the last six columns turned on from there.
fn turn(face: usize, further: bool) -> Mat3 {
	let normal = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z][face];
	// CFrame.lookAt along the face's normal
	let right = normal.cross(if normal.y.abs() > 0.5 { Vec3::Z } else { Vec3::Y });
	let facing = Mat3::from_rotation_y(std::f32::consts::PI) * Mat3::from_cols(right, right.cross(normal), -normal).transpose();
	if further { Mat3::from_rotation_x(0.4) * Mat3::from_rotation_y(0.5) * facing } else { facing }
}

/// Which quarter of the image a pixel shows, if any.
fn quarter(pixel: &[u8]) -> char {
	let [red, green, blue] = [0, 1, 2].map(|channel| u32::from(pixel[channel]));
	let over = |channel: u32, others: u32| channel > 40 && channel > 2 * others;
	if over(red, green.max(blue)) {
		'r'
	} else if over(green, red.max(blue)) {
		'g'
	} else if over(blue, red.max(green)) {
		'b'
	} else if over(red.min(green), blue) {
		'y'
	} else {
		'-'
	}
}

/// Each lies on its own face of the round shape, as on a Ball or Cylinder Part, whatever the mesh's Scale and Offset. r-object laid them
/// through the mesh's box, on a ball and on a cylinder's side over the neighbouring faces out to the outline.
#[test]
fn a_decal_on_a_round_special_mesh_keeps_to_its_own_face() {
	let studio = Studio::without_an_install("round-mesh-decals");
	let quarters: Vec<[u8; 4]> = (0..64 * 64).map(|at| match (at / 64 < 32, at % 64 < 32) {
		(true, true) => [255, 0, 0, 255],
		(true, false) => [0, 255, 0, 255],
		(false, true) => [0, 0, 255, 255],
		(false, false) => [255, 255, 0, 255],
	}).collect();
	let image = studio.image("quarters", 64, &quarters);
	let recorded: Vec<&[u8]> = RECORDED.lines().map(str::as_bytes).collect();
	assert_eq!(recorded.len(), ROWS.len() * 9);
	// (half the recordings' size)
	let (width, height) = (VIEW.0 as u32 / 2, VIEW.1 as u32 / 2);
	let request = ViewRequest { width, height, camera: CameraSpec::LookAt { eye: [0.0, 0.0, DISTANCE], target: [0.0; 3], fov: FOV }, background: Background::Color([0.4; 3]), bloom: false, ..Default::default() };
	let stud = VIEW.1 / 2.0 / (FOV.to_radians() / 2.0).tan() / DISTANCE;
	let vector = |[x, y, z]: [f32; 3]| Vector3::new(x, y, z);
	let mut wrong = Vec::new();
	for picture in 0..3 {
		let mut model = ModelBuilder::new("Round");
		for (_, line, size, mesh, scale, offset, transparency, kind) in ROWS.into_iter().filter(|row| row.0 == picture) {
			for column in 0..12 {
				let cframe = Affine3A::from_mat3_translation(turn(column % 6, column >= 6), place(line, column));
				let part = model.part(&PartSpec { cframe, size: size.into(), color: [90, 100, 140], transparency, cast_shadow: false, ..Default::default() });
				model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(mesh)).with_property("Scale", vector(scale)).with_property("Offset", vector(offset)));
				let class = if matches!(kind, Image::Tiled) { "Texture" } else { "Decal" };
				let decal = InstanceBuilder::new(class).with_property("Texture", image.clone()).with_property("Face", Enum::from_u32(column as u32 % 6));
				model.child(part, match kind {
					Image::Decal => decal,
					Image::Moved => decal.with_property("UVOffset", Vector2::new(0.25, 0.1)).with_property("UVScale", Vector2::new(1.5, 1.2)),
					Image::Tiled => decal.with_property("StudsPerTileU", 1.5f32).with_property("StudsPerTileV", 2.2f32).with_property("OffsetStudsU", 0.3f32).with_property("OffsetStudsV", 0.5f32),
				});
			}
		}
		let scene = lit(model, |environment| environment.ambient = Vec3::splat(0.66));
		let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		for (index, row) in ROWS.iter().enumerate().filter(|(_, row)| row.0 == picture) {
			for column in 0..12 {
				let middle = place(row.1, column) * stud;
				let mut off = Vec::new();
				for (down, across) in (0..81).map(|point| (point / 9, point % 9)) {
					let studios = recorded[index * 9 + down][column * 9 + across] as char;
					let x = (VIEW.0 / 2.0 + middle.x + (across as f32 - 4.0) * 12.0) / 2.0;
					let y = (VIEW.1 / 2.0 - middle.y + (down as f32 - 4.0) * 12.0) / 2.0;
					let ours = quarter(&images[0].rgba[(y as usize * width as usize + x as usize) * 4..][..4]);
					if studios != '.' && ours != studios {
						off.push(format!("{ours} for {studios} at {across}, {down}"));
					}
				}
				if !off.is_empty() {
					wrong.push(format!("{row:?}, column {column}: {}", off.join("; ")));
				}
			}
		}
	}
	assert!(wrong.is_empty(), "{} of {} parts:\n{}", wrong.len(), ROWS.len() * 12, wrong.join("\n"));
}
