// parity-page: measured-rules group="A worn mesh's surface directions"
//! How finely a mesh that a character wears through a SpecialMesh keeps its normals: in eight bits as every mesh does, and in eight bits once
//! more after the stretch of the mesh's Scale and before the part turns (`in_draw::normal_matrix`). Read off the sun's highlight on the scene
//! board's hats (studio-automation sim-53d9d2c, scenes R6-hat, R15-hat and the two in red) and on the same hats loose at the same place
//! (studio-automation alone1). A character's own Head under such a mesh is undecided, and no recording covers its other body parts.

use glam::{Affine3A, EulerRot, Quat, Vec3};
use rbx_dom_weak::types::{Enum, Vector3};

use super::camera::CameraSpec;
use super::docs_meshes_tests::{WHITE, mesh_file, square};
use super::documented_tests::{Made, Studio, lit};
use super::recorded_scenes::{Picture, Shot, Verdict};
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::extract::mesh_type;

/// The hats' own Scale.
const STRETCH: Vec3 = Vec3::new(1.3, 0.6, 1.3);

/// A square turned out of every axis with this normal in its file, in 127ths, under the sun, from where its highlight shows. `worn`, on a
/// character, else on a part alone; `scale` is its SpecialMesh's Scale, and the square is as large in the world at either one.
fn picture(studio: &Studio, worn: bool, scale: Vec3, normal: Vec3) -> Vec<f32> {
	let mut face = square(WHITE);
	face.corners = face.corners.map(|corner| corner * STRETCH / scale);
	face.normal = normal / 127.0;
	let file = studio.file(&format!("{}-{}-{}.mesh", normal.x, normal.y, scale.y), &mesh_file(&[vec![face]], false));
	let mut model = ModelBuilder::new("Rig");
	if worn {
		let root = model.model;
		model.child(root, Made::new("Humanoid").with_property("DisplayDistanceType", Enum::from_u32(2)));
	}
	let turn = Affine3A::from_quat(Quat::from_euler(EulerRot::YXZ, 0.21, -0.13, 0.5));
	let hat = model.part(&PartSpec { name: "Handle".into(), cframe: turn, size: Vec3::ONE, color: [120, 60, 30], cast_shadow: false, ..Default::default() });
	let mesh = Made::new("SpecialMesh").with_property("MeshType", Enum::from_u32(mesh_type::FILE_MESH)).with_property("MeshId", file);
	model.child(hat, mesh.with_property("Scale", Vector3::new(scale.x, scale.y, scale.z)));
	let scene = lit(model, |light| {
		(light.clock_time, light.geographic_latitude, light.brightness) = (12.0, -60.0, 3.0);
		light.ambient = Vec3::splat(0.2);
	});
	let camera = CameraSpec::LookAt { eye: [-2.5981, 5.1962, -1.5], target: [0.0; 3], fov: 30.0 };
	let request = ViewRequest { width: 96, height: 96, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	images[0].rgba.chunks_exact(4).flat_map(|pixel| pixel[..3].iter().map(|&level| f32::from(level)).collect::<Vec<_>>()).collect()
}

fn furthest(a: &[f32], b: &[f32]) -> f32 {
	a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

/// Two normals that are two in a mesh's own bytes and, stretched, nearest to the same 127ths: a character's two meshes draw alike, as a mesh
/// that has those 127ths in its file does unstretched. On a part alone they draw apart, and neither as that mesh.
#[test]
fn a_worn_mesh_keeps_its_normals_in_eight_bits() {
	let studio = Studio::new("hat-normals");
	let files = [Vec3::new(5.0, 65.0, -109.0), Vec3::new(6.0, 64.0, -109.0)];
	let kept = Vec3::new(4.0, 100.0, -78.0);
	for normal in files {
		assert_eq!(((normal / STRETCH).normalize() * 127.0).round(), kept);
	}
	let [worn, alone] = [true, false].map(|worn| files.map(|normal| picture(&studio, worn, STRETCH, normal)));
	let whole = picture(&studio, false, Vec3::ONE, kept);
	assert!(whole.iter().copied().fold(0.0, f32::max) > 120.0, "the sun's highlight doesn't show");
	assert_eq!(furthest(&worn[0], &worn[1]), 0.0, "two normals of the same 127ths after the stretch draw apart on a character");
	assert!(furthest(&worn[0], &whole) <= 1.0, "a character's mesh isn't drawn by the nearest 127ths after the stretch and before the turn");
	assert!(furthest(&alone[0], &alone[1]) >= 3.0, "two normals draw alike on a part alone: {}", furthest(&alone[0], &alone[1]));
	for alone in &alone {
		assert!(furthest(alone, &whole) >= 2.0, "a part alone draws by the 127ths after the stretch: {}", furthest(alone, &whole));
	}
}

/// The board's R15-hat, and the same with the hat's part beside the character instead of in it.
static WORN: Shot = Shot::installed_at("worn-hat", [0.0, 4.0, -9.0], [0.0, 2.8, 0.0], 45.0, (640, 360), 21);
static LOOSE: Shot = Shot::installed_at("loose-hat", [0.0, 4.0, -9.0], [0.0, 2.8, 0.0], 45.0, (640, 360), 21);

/// A pixel of the picture and what the recordings show there: where, worn, loose.
type Spot = ([usize; 2], [u8; 3], [u8; 3]);

/// Every pixel of the hat where the two recordings are 2 or more of 255 apart, in both takes of each.
const HIGHLIGHT: [Spot; 20] = [
	([343, 0], [95, 104, 122], [97, 106, 124]),
	([344, 0], [108, 117, 133], [110, 119, 134]),
	([345, 0], [123, 130, 145], [125, 132, 146]),
	([346, 0], [137, 143, 155], [138, 145, 157]),
	([347, 0], [149, 155, 165], [151, 157, 167]),
	([348, 0], [161, 165, 175], [162, 167, 176]),
	([349, 0], [169, 174, 182], [171, 175, 183]),
	([344, 1], [85, 96, 115], [87, 97, 116]),
	([345, 1], [98, 107, 125], [100, 109, 126]),
	([346, 1], [112, 120, 136], [114, 122, 137]),
	([347, 1], [125, 132, 146], [127, 134, 148]),
	([348, 1], [138, 145, 156], [140, 146, 158]),
	([349, 1], [149, 155, 166], [152, 157, 167]),
	([345, 2], [68, 80, 102], [70, 82, 103]),
	([346, 2], [78, 89, 109], [79, 91, 110]),
	([347, 2], [88, 99, 117], [90, 100, 119]),
	([348, 2], [98, 108, 125], [100, 110, 127]),
	([349, 2], [110, 119, 134], [112, 121, 136]),
	([350, 2], [125, 133, 147], [127, 134, 148]),
	([359, 3], [101, 115, 137], [103, 117, 137]),
];

/// A verdict that holds the highlight to within 1 of 255 at every one of those pixels, not a match's 2: the worn hat and the loose one are
/// only 2 apart there.
fn highlight_as_recorded(recorded: impl Fn(&Spot) -> [u8; 3]) -> impl FnOnce(&Picture) -> Verdict {
	move |picture| {
		let off = |spot: usize| furthest(&picture.mean(HIGHLIGHT[spot].0, 1), &recorded(&HIGHLIGHT[spot]).map(f32::from));
		let misses = (0..HIGHLIGHT.len()).filter(|&spot| off(spot) > 1.0).map(|spot| format!("{:?} is {} off", HIGHLIGHT[spot].0, off(spot))).collect();
		Verdict { worst: (0..HIGHLIGHT.len()).map(off).fold(0.0, f32::max), misses, of: HIGHLIGHT.len() }
	}
}

/// The sun's highlight on a character's hat, whose normals are put in eight bits twice. Drawn with them put there once, all twenty pixels are
/// 2 or 3 off. Studio 0.751.0.7511587, studio-automation alone1, two takes alike.
/// Needs Roblox's default sky from an install.
#[test]
fn a_worn_hat_shows_its_recorded_highlight() {
	WORN.judged(highlight_as_recorded(|&(_, worn, _)| worn));
}

/// The same hat on a part of no character, which one time in eight bits is nearer to than two. Drawn with them put there twice, fifteen of the
/// twenty pixels are 2 off. Studio 0.751.0.7511587, studio-automation alone1, two takes alike.
/// Needs Roblox's default sky from an install.
#[test]
fn a_loose_hat_shows_its_recorded_highlight() {
	LOOSE.judged(highlight_as_recorded(|&(_, _, loose)| loose));
}
