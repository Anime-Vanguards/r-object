// parity-page: measured-rules group="ForceField contact glow by distance"
//! How near a ForceField's glow takes the surface behind it to be, by the distance from the camera, against an unmodified Studio in Edit
//! mode, recorded through its documented scripting API and screen captures (studio-harness: `r-object studio`, Studio 0.752.400.7521760), graphics quality
//! level 21, a 1063 x 1189 view, the 0.02 stud and 499 stud scenes taken again in a second session, alike to the pixel: a black ForceField block 0.02 studs before white Neon at six distances from
//! 8 to 79.1 studs, and one flush with it 498.8 and 499 studs off.

use super::fixture_state::FixtureState;
use super::*;
use crate::scene::camera::{CameraInstance, FieldOfViewMode, OrthographicMode, ProjectionType};

/// A ForceField's contact glow reads the depth behind it in steps of 1/65,535 of 500 studs and nothing from 499 studs on
/// (mesh.wgsl FORCEFIELD_DEPTH_STEP): the green of a black ForceField block before white Neon in Studio 0.752.400 (Edit,
/// quality level 21, 1063 x 1189), 0.02 studs off at six distances, where one glow for that gap would read 40 to 44, and
/// flush with it on either side of the last distance it glows at.
#[test]
fn a_forcefields_contact_glow_reads_the_depth_behind_in_steps_and_ends_at_499_studs() {
	let state = FixtureState::new("forcefield-depth");
	let gpu = crate::render::test_gpu();
	let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
	let renderer = Renderer::new(gpu, assets).expect("a renderer");
	let looking = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
	let perspective = |near: Option<f32>| CameraSpec::CFrame { components: looking, fov: 4.0, near };
	let green = |distance: f32, gap: f32, camera: CameraSpec| -> u8 {
		let side = distance * 0.1;
		let block = |name: &str, front: f32, depth: f32, shade: u8, material: u32| crate::scene::build::PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, front - depth / 2.0)), size: Vec3::new(side, side, depth), color: [shade; 3], material, cast_shadow: false, ..Default::default() };
		let mut model = crate::scene::build::ModelBuilder::new("Field");
		model.part(&block("Neon", -distance, 1.0, 255, 288));
		model.part(&block("Field", -distance + gap + 0.5, 0.5, 0, 1584));
		let scene = crate::scene::extract::extract(&model.into_document());
		let request = ViewRequest { width: 32, height: 32, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images[0].rgba[(16 * 32 + 16) * 4 + 1]
	};
	for (distance, studio) in [(8.0, 50), (12.5, 31), (20.0, 31), (35.0, 31), (70.0, 47), (79.1, 54)] {
		let shown = green(distance, 0.02, perspective(None));
		assert!(shown.abs_diff(studio) <= 2, "0.02 studs before Neon {distance} studs off: {shown}, Studio {studio}");
	}
	// (at any near plane: the depth stored for 499 studs can read back as 498.99997, by the arithmetic with 0.140625, on an RTX 5080
	// with 0.17 and 0.33)
	for near_plane in [None, Some(0.140625), Some(0.17), Some(0.33), Some(0.05), Some(1.0), Some(7.7)] {
		let (near, far) = (green(498.8, 0.0, perspective(near_plane)), green(499.0, 0.0, perspective(near_plane)));
		assert!(near < 16 && far > 250, "flush with Neon 498.8 and 499 studs off, near plane {near_plane:?}: {near} and {far}, Studio 8 and 255");
	}
	// an orthographic camera's distances count from where it stands, not from its eye far behind (render::camera PULL). Not recorded: only that
	// what is near glows and what is past the end does not
	let orthographic = |studs: f32| CameraSpec::Instance(CameraInstance { components: looking, field_of_view: 70.0, field_of_view_mode: FieldOfViewMode::Vertical, projection_type: ProjectionType::Orthographic, orthographic_mode: OrthographicMode::Vertical, orthographic_size: studs, focus: None });
	for distance in [8.0, 100.0, 490.0] {
		let shown = green(distance, 0.0, orthographic(distance * 0.05));
		assert!(shown < 60, "flush with Neon {distance} studs from an orthographic camera: {shown}");
	}
	let shown = green(510.0, 0.0, orthographic(25.0));
	assert!(shown > 250, "flush with Neon 510 studs from an orthographic camera: {shown}");
	drop(renderer);
}
