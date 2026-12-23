// parity-page: measured-rules group="Sky light on meshes"
//! The sky's light on a mesh whose vertices' normals part, against an unmodified Studio in Edit mode, recorded through its
//! public API (studio-harness, Studio 0.751.0.7511598), graphics quality level 21, 640 x 360 out of the middle of a 1004 x 624
//! view, two takes in one session. All five levels, the control's too, are of one capture, `bent-1.5`
//! (b8d3661b2a6d691ef2340f8e): six EditableMesh squares in SmoothPlastic side by side over a floor, a set of normals each, under
//! an OutdoorAmbient of 0.7 alone. The test builds the two it reads, the second and the sixth from the left.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::types::{Content, Vector3};

struct Rules {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Rules {
	fn new(name: &str) -> Self {
		let state = std::env::temp_dir().join(format!("r-object-mesh-sky-light-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	/// A square 2 studs a side facing +Z, the normals of its lower and upper corners `lower` and `upper` along Y.
	fn square(&self, name: &str, lower: f32, upper: f32) -> Content {
		let corner = |x: f32, y: f32| format!("[{x},{y},0][0,{},0][0,0,0]", if y < 0.0 { lower } else { upper });
		let (a, b, c, d) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
		let path = self.state.join(name);
		std::fs::write(&path, format!("version 1.01\n2\n{a}{b}{c}{a}{c}{d}\n")).unwrap();
		Content::from_uri(format!("file:///{}", path.display().to_string().replace('\\', "/")))
	}
}

impl Drop for Rules {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// The light grid is read 6 studs along the vertices' normals as they mix over a triangle, not made a unit again: a square
/// half a stud over the floor, its lower corners' normals straight down and its upper ones' straight up, reads the open grid
/// from its middle up and closes only towards its foot. Both takes of `bent-1.5` show red 114, 109, 84 and 62 of 255 at rows
/// 180, 190, 195 and 198 of its sixth square, and 54 in the middle of its second, the control, whose normals all point down
/// (r-object read 53 in the middle of both).
#[test]
fn the_light_grid_is_read_along_the_mixed_normals() {
	let rules = Rules::new("mixed-normals");
	let mut model = ModelBuilder::new("Grid");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(64.0, 1.0, 64.0), color: [163; 3], material: 272, ..Default::default() });
	for (x, mesh) in [(-3.75, rules.square("down.mesh", -1.0, -1.0)), (6.25, rules.square("mixed.mesh", -1.0, 1.0))] {
		let part = model.part(&PartSpec { class: "MeshPart", cframe: Affine3A::from_translation(Vec3::new(x, 1.5, 0.0)), size: Vec3::new(2.0, 2.0, 1.0), color: [163; 3], material: 272, ..Default::default() });
		model.set(part, "MeshContent", mesh);
		model.set(part, "InitialSize", Vector3::new(2.0, 2.0, 1.0));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::splat(0.7), 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale, environment.global_shadows) = (0.0, 0.0, true);
	let camera = CameraSpec::LookAt { eye: [0.0, 1.5, 12.0], target: [0.0, 1.5, 0.0], fov: 65.0 };
	let request = ViewRequest { width: 640, height: 360, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = rules.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	let red = |x: usize, y: usize| images[0].rgba[(y * 640 + x) * 4] as i32;
	for (x, y, studio) in [(230, 180, 54), (470, 180, 114), (470, 190, 109), (470, 195, 84), (470, 198, 62)] {
		assert!((red(x, y) - studio).abs() <= 2, "column {x}, row {y}: {} of 255, Studio {studio}", red(x, y));
	}
}
