// parity-page: measured-rules group="Tall SpecialMesh Heads"
//! SpecialMeshes of MeshType Head much taller than wide, against an unmodified Studio in Edit mode, recorded through its public API
//! (studio-harness, Studio 0.751.0.7511598), graphics quality level 21, the middle 640 x 360 of a 1004 x 624 view, two takes in one
//! session with the same readings. Lossless captures: head-tall (921f9d85ca7366fa6b3c6e64), head-small (e83617db81718154d8780011),
//! head-scale (5d0c4aa40f6786239dcdaf39), head-cut (e91f5e0dab8e758c61a96abd), head-cut-half (719e0baf9fbdb5ebd5a68110), head-like
//! (170aed59a64fd1b2aeb6c441) and head-decal (7bad0319acada985824dadb8), and the Heads of the scene board's meshes/fuzz-12
//! (f3d482328f8b51cbc94b2ad3) and meshes/fuzz-15 (0a9c45d6701ae3d43067d327). JPEG captures, by Studio's documented screen_capture
//! tool: head-half-one, head-one-half, head-quarter-one, head-one-quarter, head-one-two, head-scale-cut, head-half-cut,
//! head-quarter-cut, head-texture-2-1, head-texture-2-0.5, head-texture-4-1, head-texture-4-0.5 and head-texture-cut. The readings are
//! outlines, in whole pixels, of those a Head covers more than a third of, so neither the light nor which head mesh there is (an install's or
//! r-object's own) decides them, and whether an image shows at all. In the JPEG captures the blue channel in linear light gives the
//! share, as JPEG keeps hue at half the size.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, Vector3};

/// A white Part with a SpecialMesh Head: its Size, the mesh's Scale and Offset, the part's place, and its Decals and Textures.
#[derive(Clone)]
pub(super) struct Head {
	pub size: Vec3,
	pub scale: Vec3,
	pub offset: Vec3,
	pub cframe: Affine3A,
	pub images: Vec<Image>,
}

/// A Decal or a Texture (`class`) on a part's `face`, the Texture's tiles `studs` across.
#[derive(Clone)]
pub(super) struct Image {
	class: &'static str,
	face: u32,
	studs: f32,
	uri: String,
}

impl Head {
	pub(super) fn new(size: Vec3) -> Self {
		Self { size, scale: Vec3::ONE, offset: Vec3::ZERO, cframe: Affine3A::IDENTITY, images: Vec::new() }
	}

	pub(super) fn scene(heads: Vec<Head>) -> Scene {
		let mut model = ModelBuilder::new("Heads");
		for head in heads {
			let part = model.part(&PartSpec { name: "Head".into(), cframe: head.cframe, size: head.size, color: [255; 3], ..Default::default() });
			let vector = |v: Vec3| Vector3::new(v.x, v.y, v.z);
			model.child(part, InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(0)).with_property("Scale", vector(head.scale)).with_property("Offset", vector(head.offset)));
			for image in head.images {
				let decal = InstanceBuilder::new(image.class).with_property("Texture", ContentId::from(image.uri.as_str())).with_property("Face", Enum::from_u32(image.face));
				model.child(part, if image.class == "Texture" { decal.with_property("StudsPerTileU", image.studs).with_property("StudsPerTileV", image.studs) } else { decal });
			}
		}
		crate::scene::extract::extract(&model.into_document())
	}
}

/// A renderer with files of its own.
pub(super) struct Heads {
	pub renderer: Renderer,
	state: std::path::PathBuf,
}

impl Heads {
	pub(super) fn new(name: &str) -> Self {
		let state = std::env::temp_dir().join(format!("r-object-tall-heads-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), state }
	}

	/// A Decal or Texture (`class`) on `face` of a black image, a Texture's tiles `studs` across.
	pub(super) fn image(&self, class: &'static str, face: u32, studs: f32) -> Image {
		let path = self.state.join("black.dds");
		std::fs::write(&path, docs_material_tests::dds(&[[0, 0, 0, 255]; 256])).unwrap();
		Image { class, face, studs, uri: format!("file:///{}", path.display().to_string().replace('\\', "/")) }
	}

	/// `scene`'s 640 x 360 picture over black under an even Ambient: its red channel.
	pub(super) fn picture(&self, mut scene: Scene, eye: [f32; 3], target: [f32; 3], fov: f32) -> Vec<u8> {
		scene.environment = crate::scene::Environment { brightness: 0.0, ambient: Vec3::splat(0.5), outdoor_ambient: Vec3::ZERO, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
		let request = ViewRequest { width: 640, height: 360, camera: CameraSpec::LookAt { eye, target, fov }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(&scene, &[request]).unwrap();
		images[0].rgba.iter().step_by(4).copied().collect()
	}
}

impl Drop for Heads {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// A shape's outline in pixels: across and down as a whole, and across its middle row.
type Outline = [i32; 3];

/// The outlines of the shapes in `picture`, from the left, no two in one column.
fn outlines(picture: &[u8]) -> Vec<Outline> {
	let lit = |x: usize, y: usize| picture[y * 640 + x] > 80;
	let columns: Vec<bool> = (0..640).map(|x| (0..360).any(|y| lit(x, y))).collect();
	let mut found = Vec::new();
	let mut x = 0;
	while x < 640 {
		let end = (x..640).find(|&x| !columns[x]).unwrap_or(640);
		if end > x {
			let across = |y: usize| (x..end).filter(|&x| lit(x, y)).count() as i32;
			let (top, bottom) = ((0..360).find(|&y| across(y) > 0).unwrap(), (0..360).rfind(|&y| across(y) > 0).unwrap());
			found.push([(end - x) as i32, (bottom - top + 1) as i32, across((top + bottom) / 2)]);
		}
		x = end + 1;
	}
	found
}

/// A captured row of Heads, `gap` studs from one to the next, seen from `distance`.
struct Row {
	capture: &'static str,
	gap: f32,
	distance: f32,
	fov: f32,
	mesh: Scale,
	/// Each Head's Size, whether Studio draws it plain (flat on top and as tall as its box, a rounded one 0.96 of it), and its outline
	/// there.
	heads: &'static [([f32; 3], bool, Outline)],
}

/// The Scale of a row's meshes.
enum Scale {
	Same([f32; 3]),
	/// The size given, on parts a stud a side.
	Whole,
}

const LOSSLESS: [Row; 5] = [
	Row {
		capture: "head-cut",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([1.0, 2.55, 1.0], false, [38, 98, 38]),
			([1.0, 2.6, 1.0], false, [38, 100, 38]),
			([1.0, 2.65, 1.0], false, [38, 101, 38]),
			([1.0, 2.7, 1.0], false, [38, 103, 37]),
			([1.0, 2.75, 1.0], false, [37, 105, 37]),
			([1.0, 2.8, 1.0], false, [37, 107, 37]),
			([1.0, 2.85, 1.0], true, [40, 115, 38]),
			([1.0, 2.9, 1.0], true, [40, 117, 38]),
			([1.0, 2.95, 1.0], true, [40, 119, 39]),
			([1.0, 2.99, 1.0], true, [42, 121, 39]),
		],
	},
	Row {
		capture: "head-cut-half",
		gap: 1.5,
		distance: 40.0,
		fov: 8.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.5, 1.3, 0.5], false, [31, 81, 30]),
			([0.5, 1.35, 0.5], false, [30, 84, 30]),
			([0.5, 1.375, 0.5], false, [30, 86, 30]),
			([0.5, 1.4, 0.5], false, [30, 87, 30]),
			([0.5, 1.45, 0.5], true, [33, 96, 31]),
		],
	},
	Row {
		capture: "head-tall",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([1.0, 1.2, 1.0], false, [38, 47, 38]),
			([1.0, 1.4, 1.0], false, [38, 54, 38]),
			([1.0, 1.6, 1.0], false, [38, 62, 38]),
			([1.0, 1.8, 1.0], false, [37, 70, 37]),
			([1.0, 2.0, 1.0], false, [37, 77, 37]),
			([1.0, 2.2, 1.0], false, [37, 84, 37]),
			([1.0, 2.5, 1.0], false, [38, 96, 37]),
			([1.0, 3.0, 1.0], true, [40, 121, 38]),
			([1.0, 3.5, 1.0], true, [42, 141, 39]),
			([1.0, 4.0, 1.0], true, [42, 161, 39]),
		],
	},
	Row {
		capture: "head-small",
		gap: 0.4,
		distance: 12.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.25, 0.075, 0.25], false, [31, 11, 31]),
			([0.25, 0.125, 0.25], false, [32, 17, 31]),
			([0.25, 0.175, 0.25], false, [31, 24, 31]),
			([0.25, 0.225, 0.25], false, [31, 30, 31]),
			([0.25, 0.275, 0.25], false, [31, 36, 31]),
			([0.25, 0.35, 0.25], false, [31, 46, 31]),
			([0.25, 0.45, 0.25], false, [31, 58, 31]),
			([0.25, 0.55, 0.25], false, [31, 70, 31]),
			([0.25, 0.75, 0.25], true, [34, 101, 32]),
			([0.25, 1.0, 0.25], true, [35, 134, 33]),
		],
	},
	Row {
		capture: "head-scale",
		gap: 2.6,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0, 2.0, 1.0]),
		heads: &[
			([1.0, 1.0, 1.0], false, [38, 77, 38]),
			([1.0, 0.5, 1.0], false, [38, 40, 38]),
			([1.0, 2.0, 1.0], true, [39, 161, 38]),
			([1.0, 1.0, 2.0], false, [38, 77, 38]),
			([2.0, 1.0, 1.0], false, [38, 77, 38]),
		],
	},
];

const JPEG: [Row; 8] = [
	Row {
		capture: "head-half-one",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.5, 1.2, 1.0], false, [20, 46, 19]),
			([0.5, 1.6, 1.0], false, [19, 61, 19]),
			([0.5, 1.9, 1.0], false, [19, 72, 19]),
			([0.5, 2.05, 1.0], false, [19, 78, 19]),
			([0.5, 2.2, 1.0], false, [20, 84, 20]),
			([0.5, 2.5, 1.0], true, [21, 100, 20]),
			([0.5, 2.75, 1.0], true, [20, 109, 20]),
			([0.5, 2.9, 1.0], true, [21, 116, 20]),
			([0.5, 3.2, 1.0], true, [22, 127, 20]),
		],
	},
	Row {
		capture: "head-one-half",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([1.0, 1.2, 0.5], false, [20, 46, 19]),
			([1.0, 1.6, 0.5], false, [19, 61, 19]),
			([1.0, 1.9, 0.5], false, [19, 72, 19]),
			([1.0, 2.05, 0.5], false, [19, 78, 19]),
			([1.0, 2.2, 0.5], false, [20, 84, 20]),
			([1.0, 2.5, 0.5], true, [21, 100, 20]),
			([1.0, 2.75, 0.5], true, [20, 109, 20]),
			([1.0, 2.9, 0.5], true, [21, 116, 20]),
			([1.0, 3.2, 0.5], true, [22, 127, 20]),
		],
	},
	Row {
		capture: "head-quarter-one",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.25, 0.65, 1.0], false, [10, 26, 10]),
			([0.25, 0.9, 1.0], false, [10, 35, 9]),
			([0.25, 1.3, 1.0], false, [11, 49, 9]),
			([0.25, 1.7, 1.0], false, [10, 64, 10]),
			([0.25, 1.85, 1.0], false, [10, 70, 10]),
			([0.25, 2.2, 1.0], true, [10, 88, 10]),
			([0.25, 2.75, 1.0], true, [11, 108, 11]),
			([0.25, 2.9, 1.0], true, [11, 114, 10]),
			([0.25, 3.2, 1.0], true, [12, 126, 10]),
		],
	},
	Row {
		capture: "head-one-quarter",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([1.0, 0.65, 0.25], false, [10, 26, 10]),
			([1.0, 0.9, 0.25], false, [10, 35, 9]),
			([1.0, 1.3, 0.25], false, [11, 49, 9]),
			([1.0, 1.7, 0.25], false, [10, 64, 10]),
			([1.0, 1.85, 0.25], false, [10, 70, 10]),
			([1.0, 2.2, 0.25], true, [10, 88, 10]),
			([1.0, 2.75, 0.25], true, [11, 108, 11]),
			([1.0, 2.9, 0.25], true, [11, 114, 10]),
			([1.0, 3.2, 0.25], true, [12, 126, 10]),
		],
	},
	Row {
		capture: "head-one-two",
		gap: 1.5,
		distance: 60.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([1.0, 2.6, 2.0], false, [26, 66, 26]),
			([1.0, 3.0, 2.0], false, [25, 76, 25]),
			([1.0, 3.8, 2.0], false, [25, 96, 25]),
			([1.0, 4.1, 2.0], false, [26, 104, 25]),
			([1.0, 4.4, 2.0], false, [26, 112, 25]),
			([1.0, 5.0, 2.0], true, [27, 133, 26]),
			([1.0, 5.5, 2.0], true, [27, 147, 27]),
			([1.0, 5.8, 2.0], true, [28, 153, 27]),
			([1.0, 6.4, 2.0], true, [28, 169, 26]),
		],
	},
	Row {
		capture: "head-scale-cut",
		gap: 1.5,
		distance: 40.0,
		fov: 13.0,
		mesh: Scale::Whole,
		heads: &[
			([1.0, 2.6, 1.0], false, [38, 100, 38]),
			([1.0, 2.7, 1.0], false, [38, 103, 38]),
			([1.0, 2.75, 1.0], false, [38, 105, 38]),
			([1.0, 2.8, 1.0], false, [37, 107, 37]),
			([1.0, 2.85, 1.0], true, [39, 116, 39]),
			([1.0, 2.9, 1.0], true, [40, 118, 39]),
			([1.0, 3.0, 1.0], true, [41, 122, 39]),
			([1.0, 3.3, 1.0], true, [42, 133, 40]),
		],
	},
	Row {
		capture: "head-quarter-cut",
		gap: 0.4,
		distance: 12.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.25, 0.65, 0.25], false, [32, 83, 32]),
			([0.25, 0.675, 0.25], false, [32, 86, 31]),
			([0.25, 0.6875, 0.25], false, [32, 88, 31]),
			([0.25, 0.7, 0.25], false, [32, 89, 32]),
			([0.25, 0.7125, 0.25], true, [33, 97, 32]),
			([0.25, 0.725, 0.25], true, [33, 98, 33]),
			([0.25, 0.75, 0.25], true, [34, 101, 33]),
			([0.25, 0.825, 0.25], true, [34, 111, 32]),
		],
	},
	Row {
		capture: "head-half-cut",
		gap: 0.8,
		distance: 20.0,
		fov: 13.0,
		mesh: Scale::Same([1.0; 3]),
		heads: &[
			([0.5, 1.375, 0.5], false, [39, 105, 38]),
			([0.5, 1.4, 0.5], false, [38, 107, 38]),
			([0.5, 1.425, 0.5], true, [40, 116, 40]),
			([0.5, 1.45, 0.5], true, [40, 118, 39]),
			([0.5, 1.5, 0.5], true, [40, 122, 39]),
		],
	},
];

impl Row {
	fn heads(&self) -> Vec<Head> {
		let middle = (self.heads.len() - 1) as f32 / 2.0;
		let head = |(i, (size, _, _)): (usize, &([f32; 3], bool, Outline))| {
			let (size, scale) = match self.mesh {
				Scale::Same(scale) => (Vec3::from(*size), scale.into()),
				Scale::Whole => (Vec3::ONE, Vec3::from(*size)),
			};
			Head { scale, cframe: Affine3A::from_translation(Vec3::new(self.gap * (i as f32 - middle), 0.0, 0.0)), ..Head::new(size) }
		};
		self.heads.iter().enumerate().map(head).collect()
	}
}

/// The scene board's Heads of unequal widths, turned by degrees round X, Y and Z: whether Studio draws each plain, and its
/// outline's extent, across and down, over the board's floor.
fn uneven_heads() -> [(&'static str, Head, bool, [i32; 2]); 2] {
	let turned = |x: f32, [a, b, c]: [f32; 3]| Affine3A::from_translation(Vec3::new(x, 1.2, 0.0)) * Affine3A::from_rotation_x(a.to_radians()) * Affine3A::from_rotation_y(b.to_radians()) * Affine3A::from_rotation_z(c.to_radians());
	[
		("meshes/fuzz-12", Head { scale: Vec3::new(1.11, 1.97, 0.46), offset: Vec3::new(-0.25, 0.19, 0.34), cframe: turned(3.0, [23.3, -41.1, 33.0]), ..Head::new(Vec3::new(1.0, 1.61, 1.48)) }, true, [56, 107]),
		("meshes/fuzz-15", Head { scale: Vec3::new(0.33, 1.72, 1.31), offset: Vec3::new(0.33, 0.34, -0.18), cframe: turned(0.0, [-41.9, 27.7, 43.7]), ..Head::new(Vec3::new(0.66, 0.95, 1.71)) }, false, [19, 45]),
	]
}

/// Studio draws a Head as a plain cylinder from about twice the diagonal of its box's X and Z, whether Size or Scale makes the box:
/// every captured Head, by the rule alone, so with nothing drawn and no mesh read. Rounded and plain on either side of it: 2.8 and
/// 2.85 studs tall at 1 x 1 (2.83 by the rule), 2.2 and 2.5 at 0.5 x 1 and 1 x 0.5 (2.24), 1.85 and 2.2 at 0.25 x 1 and 1 x 0.25
/// (2.06), 4.4 and 5 at 1 x 2 (4.47).
#[test]
fn a_head_is_plain_from_twice_the_diagonal_of_its_box() {
	let plain = |head: &Head| plain_head(head.size * head.scale);
	for row in LOSSLESS.iter().chain(&JPEG) {
		for (head, (size, studio, _)) in row.heads().iter().zip(row.heads) {
			assert_eq!(plain(head), *studio, "{}: {size:?}", row.capture);
		}
	}
	for (capture, head, studio, _) in uneven_heads() {
		assert_eq!(plain(&head), studio, "{capture}");
	}
}

/// Every captured Head is drawn at Studio's outline: a plain one as tall as its mesh's box, 115 pixels at 2.85 studs, a rounded one
/// smaller, 107 at 2.8. Within a pixel, or two in the JPEG captures, whose blur moves either edge by one. On both sides of
/// every cut-off the other shape is 3 or more off, but for the 0.25-stud Heads of 1.85, 2 off: their round tops tell them.
#[test]
fn rounded_and_plain_heads_have_studios_outline() {
	let heads = Heads::new("outlines");
	for (row, within) in LOSSLESS.iter().map(|row| (row, 1)).chain(JPEG.iter().map(|row| (row, 2))) {
		let drawn = outlines(&heads.picture(Head::scene(row.heads()), [0.0, 0.12 * row.distance, row.distance], [0.0; 3], row.fov));
		assert_eq!(drawn.len(), row.heads.len(), "{}: {drawn:?}", row.capture);
		for (drawn, (size, _, studio)) in drawn.iter().zip(row.heads) {
			assert!(drawn.iter().zip(studio).all(|(drawn, studio)| (drawn - studio).abs() <= within), "{}: {size:?}: {drawn:?}, Studio {studio:?}", row.capture);
		}
	}
	for (capture, head, _, studio) in uneven_heads() {
		// (a black floor, which hides the end of the first Head that stands in it)
		let mut model = ModelBuilder::new("Floor");
		model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(64.0, 1.0, 64.0), color: [0; 3], ..Default::default() });
		let mut scene = Head::scene(vec![head]);
		scene.parts.extend(crate::scene::extract::extract(&model.into_document()).parts);
		let drawn = outlines(&heads.picture(scene, [7.0, 6.0, 9.0], [0.0, 1.5, 0.0], 50.0));
		assert!(drawn.len() == 1 && drawn[0].iter().zip(studio).all(|(drawn, studio)| (drawn - studio).abs() <= 1), "{capture}: {drawn:?}, Studio {studio:?}");
	}
}

/// A plain Head is as wide as its mesh's smaller width: Heads of 1 x 4 x 1 and 1.5 x 5 x 1 studs, the second turned 40 degrees, on
/// either side of a Cylinder of 4 x 1 x 1 on its end (capture head-like).
#[test]
fn a_plain_head_has_studios_outline_beside_a_cylinder() {
	let heads = Heads::new("like");
	let at = |x: f32| Affine3A::from_translation(Vec3::new(x, 0.0, 0.0));
	let mut scene = Head::scene(vec![
		Head { cframe: at(-2.0), ..Head::new(Vec3::new(1.0, 4.0, 1.0)) },
		Head { cframe: at(2.0) * Affine3A::from_rotation_y(40f32.to_radians()), ..Head::new(Vec3::new(1.5, 5.0, 1.0)) },
	]);
	let mut model = ModelBuilder::new("Cylinder");
	model.part(&PartSpec { cframe: at(0.0) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), size: Vec3::new(4.0, 1.0, 1.0), color: [255; 3], shape: Some(2), ..Default::default() });
	scene.parts.extend(crate::scene::extract::extract(&model.into_document()).parts);
	let drawn = outlines(&heads.picture(scene, [0.0, 6.0, 12.0], [0.0; 3], 30.0));
	let studio = [[63, 201, 50], [54, 201, 50], [68, 246, 51]];
	assert!(drawn.len() == 3 && drawn.iter().flatten().zip(studio.iter().flatten()).all(|(drawn, studio)| (drawn - studio).abs() <= 1), "{drawn:?}, Studio {studio:?}");
}

/// The pixels their images change on each of a row of five Heads of 1 x `tall` x 1 studs, 1.8 apart with their Fronts to the camera
/// (captures head-decal and head-texture-*).
fn image_pixels(heads: &Heads, row: [(f32, Vec<Image>); 5]) -> [usize; 5] {
	let row = row.into_iter().enumerate().map(|(i, (tall, images))| Head {
		cframe: Affine3A::from_translation(Vec3::new(1.8 * i as f32 - 3.6, 0.0, 0.0)) * Affine3A::from_rotation_y(std::f32::consts::PI),
		images,
		..Head::new(Vec3::new(1.0, tall, 1.0))
	});
	let row: Vec<Head> = row.collect();
	let bare = row.iter().map(|head| Head { images: Vec::new(), ..head.clone() }).collect();
	let draw = |row: Vec<Head>| heads.picture(Head::scene(row), [0.0, 5.0, 12.0], [0.0; 3], 30.0);
	let (shown, bare) = (draw(row), draw(bare));
	let mut changed = [0; 5];
	for (i, _) in shown.iter().zip(&bare).enumerate().filter(|(_, (shown, bare))| shown != bare) {
		// each Head has its fifth of the row, 1.8 studs of 50 pixels
		changed[(((i % 640) as f32 - 320.0) / 90.0 + 2.5).clamp(0.0, 4.0) as usize] += 1;
	}
	changed
}

/// A plain Head shows none of its Decals: a face on the Front of a Head of 1 x 2 x 1 studs is there in Studio, 147 pixels of it
/// darker than 60 of 255, and on the Front, Top, Back and Right of ones of 1 x 4 x 1 not one pixel is darker than 138 (capture
/// head-decal; a black image stands in for the face).
#[test]
fn a_plain_head_shows_none_of_its_decals() {
	let heads = Heads::new("decals");
	let changed = image_pixels(&heads, [(2.0, 5), (4.0, 5), (4.0, 1), (4.0, 2), (4.0, 0)].map(|(tall, face)| (tall, vec![heads.image("Decal", face, 1.0)])));
	assert!(changed[0] > 147 && changed[1..] == [0; 4], "{changed:?} pixels changed by the Decals on the five Heads");
}

/// Nor any of its Textures: on the Front, Back, Right, Top and Bottom of Heads of 1 x 2 x 1 studs a face in tiles of 1 or 0.5 studs
/// shows in Studio, 18 to 158 pixels of it darker than 60 of 255, and on ones of 1 x 4 x 1 not one pixel is darker than 121
/// (captures head-texture-2-1, head-texture-2-0.5, head-texture-4-1 and head-texture-4-0.5, JPEG; a black image stands in for the face).
#[test]
fn a_plain_head_shows_none_of_its_textures() {
	let heads = Heads::new("textures");
	for studs in [1.0, 0.5] {
		let changed = |tall: f32| image_pixels(&heads, [5, 2, 0, 1, 4].map(|face| (tall, vec![heads.image("Texture", face, studs)])));
		let (short, tall) = (changed(2.0), changed(4.0));
		assert!(short.iter().all(|&pixels| pixels > 158), "{studs}-stud tiles: {short:?} pixels changed on the shorter Heads");
		assert_eq!(tall, [0; 5], "{studs}-stud tiles: pixels changed on the taller Heads");
	}
}

/// Both go where the Head turns plain: 2.8 studs tall it shows a Texture (232 dark pixels in Studio) or a Decal (186), 2.85 tall
/// neither, nor 4 tall with both (capture head-texture-cut, JPEG).
#[test]
fn textures_and_decals_go_where_a_head_turns_plain() {
	let heads = Heads::new("cut");
	let image = |class: &'static str| heads.image(class, 5, 1.0);
	let changed = image_pixels(&heads, [(2.8, vec![image("Texture")]), (2.85, vec![image("Texture")]), (2.8, vec![image("Decal")]), (2.85, vec![image("Decal")]), (4.0, vec![image("Decal"), image("Texture")])]);
	assert!(changed[0] > 232 && changed[2] > 186 && [changed[1], changed[3], changed[4]] == [0; 3], "{changed:?} pixels changed on the five Heads");
}
