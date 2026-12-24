//! Meshes whose vertices have a normal of zero, against a recording of our own (studio-automation, Roblox Studio 0.751): triangles of one shape,
//! each turned its own way, under the sun and an even Ambient at two times of day.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::environment::Environment;
use rbx_dom_weak::types::{ContentId, Vector3};

/// A triangle of the recording: its column and row, its size, whether a second face lies back to back with the first on the same vertices, its
/// axes, and its level at 14:30 and at 9:00.
type Turned = ([f32; 2], [f32; 3], bool, [[f32; 3]; 3], [f32; 2]);

const TURNED: [Turned; 10] = [
	([0.0, 0.0], [2.0, 2.0, 2.0], true, [[0.9122, 0.4098, 0.0064], [0.4043, -0.9024, 0.1491], [0.0669, -0.1334, -0.9888]], [156.2, 21.0]),
	([3.0, 0.0], [2.0, 2.0, 2.0], true, [[-0.9109, -0.1284, -0.3921], [0.4045, -0.0914, -0.9099], [0.081, -0.9875, 0.1352]], [127.1, 152.1]),
	([5.0, 0.0], [2.0, 2.0, 2.0], true, [[-0.222, 0.6532, -0.7239], [0.593, -0.4988, -0.632], [-0.774, -0.5696, -0.2766]], [93.0, 131.0]),
	([0.0, 1.0], [2.0, 2.0, 0.6667], true, [[0.4631, -0.6827, -0.5653], [-0.7259, 0.0739, -0.6838], [0.5086, 0.727, -0.4613]], [49.2, 21.0]),
	([1.0, 1.0], [2.0, 0.6667, 2.0], true, [[0.4637, 0.8273, -0.317], [0.7687, -0.5536, -0.3203], [-0.4405, -0.0951, -0.8927]], [150.3, 21.0]),
	([2.0, 1.0], [0.6667, 2.0, 2.0], true, [[-0.4283, 0.6167, -0.6604], [0.1625, -0.6664, -0.7277], [-0.8889, -0.419, 0.1852]], [21.0, 114.7]),
	([0.0, 2.0], [2.0, 2.0, 2.0], false, [[-0.1223, -0.3988, -0.9089], [-0.2159, 0.9045, -0.3678], [0.9687, 0.1512, -0.1967]], [66.0, 21.0]),
	([1.0, 2.0], [2.0, 2.0, 2.0], false, [[-0.8532, -0.1653, 0.4948], [-0.3988, 0.8181, -0.4143], [-0.3363, -0.5508, -0.7639]], [21.0, 138.0]),
	([3.0, 2.0], [2.0, 2.0, 2.0], false, [[0.3688, -0.105, -0.9235], [-0.7925, -0.5548, -0.2534], [-0.4858, 0.8253, -0.2878]], [21.0, 122.0]),
	([4.0, 2.0], [2.0, 2.0, 2.0], false, [[-0.5693, -0.7497, -0.3375], [0.1869, 0.2818, -0.9411], [0.8006, -0.5988, -0.0203]], [151.0, 114.0]),
];

/// The recording's corners, in the mesh's own axes.
const CORNERS: [Vec3; 3] = [Vec3::new(-1.0, -1.0, 1.0), Vec3::new(1.0, -1.0, 0.0), Vec3::new(0.0, 1.0, -1.0)];

/// A FileMesh 2.00 of the triangle with every normal zero, with a second face the other way round on the same vertices where `both`.
fn triangle(both: bool) -> Vec<u8> {
	let mut bytes = b"version 2.00\n".to_vec();
	bytes.extend_from_slice(&12u16.to_le_bytes());
	bytes.extend_from_slice(&[40, 12]);
	bytes.extend_from_slice(&3u32.to_le_bytes());
	bytes.extend_from_slice(&(1 + u32::from(both)).to_le_bytes());
	for corner in CORNERS {
		for value in [corner.x, corner.y, corner.z, 0.0, 0.0, 0.0, 0.0, 0.0] {
			bytes.extend_from_slice(&value.to_le_bytes());
		}
		bytes.extend_from_slice(&[254, 127, 127, 254, 255, 255, 255, 255]);
	}
	for index in [0u32, 1, 2, 0, 2, 1].into_iter().take(if both { 6 } else { 3 }) {
		bytes.extend_from_slice(&index.to_le_bytes());
	}
	bytes
}

/// A vertex whose normal is zero is lit as if it pointed along -X, -Y and -Z of the mesh in equal parts, scaled and turned as any normal: where two
/// faces back to back cancel and where one face has it from the file, in a part of the mesh's own shape and in a stretched one. (All 48 readings
/// of the recording are within 2 levels of r-object so, and up to 142 off with the faces' own normals and straight up in their place.)
#[test]
fn a_normal_of_zero_points_against_all_three_axes() {
	let state = FixtureState::new("zero-normal");
	let gpu = crate::render::test_gpu();
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let mut renderer = Renderer::new(gpu, assets).expect("a renderer");
	let [one, two] = [false, true].map(|both| {
		let path = state.path().join(format!("triangle-{both}.mesh"));
		std::fs::write(&path, triangle(both)).unwrap();
		file_uri(&path)
	});
	let mut model = ModelBuilder::new("Triangles");
	let mut middles = Vec::new();
	for ([column, row], size, both, axes, _) in TURNED {
		let turn = glam::Mat3::from_cols_array_2d(&axes);
		let place = Vec3::new((column - 2.5) * 3.7, (1.5 - row) * 3.5, 20.0);
		let cframe = Affine3A::from_mat3_translation(turn, place);
		let part = model.part(&PartSpec { class: "MeshPart", cframe, size: size.into(), color: [150; 3], material: 272, cast_shadow: false, ..Default::default() });
		model.set(part, "MeshId", ContentId::from(if both { two.as_str() } else { one.as_str() }));
		model.set(part, "InitialSize", Vector3::new(2.0, 2.0, 2.0));
		middles.push(place + turn * (CORNERS.iter().sum::<Vec3>() / 3.0 * Vec3::from(size) / 2.0));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let view = ViewRequest {
		width: 644,
		height: 404,
		camera: CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 10.0], fov: 42.0 },
		background: Background::Color([0.0; 3]),
		bloom: false,
		..Default::default()
	};
	let camera = view.camera.place(None, view.width, view.height).view_projection(view.width as f32 / view.height as f32);
	for (hour, clock_time) in [14.5, 9.0].into_iter().enumerate() {
		scene.environment = Environment { clock_time, geographic_latitude: 41.733, environment_diffuse_scale: 0.0, environment_specular_scale: 0.0, global_shadows: false, ..Default::default() };
		let (images, _) = renderer.render(&scene, std::slice::from_ref(&view)).expect("a render");
		for (middle, turned) in middles.iter().zip(&TURNED) {
			let clip = camera * middle.extend(1.0);
			let (x, y) = ((clip.x / clip.w * 0.5 + 0.5) * view.width as f32, (0.5 - clip.y / clip.w * 0.5) * view.height as f32);
			let level = f32::from(images[0].rgba[(y as u32 * view.width + x as u32) as usize * 4]);
			assert!((level - turned.4[hour]).abs() <= 2.5, "{:?} at {clock_time}: {level}, Roblox {}", turned.0, turned.4[hour]);
		}
	}
}
