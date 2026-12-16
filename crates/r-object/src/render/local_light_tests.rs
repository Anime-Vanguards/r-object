//! Local lights against Studio recordings taken through the public API (studio-harness, Studio 0.751.630): the scenes
//! are rebuilt here from the recording's own script and read at the recording's camera.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::Color3;

struct Views {
	renderer: Renderer,
	state: std::path::PathBuf,
}

impl Views {
	fn new() -> Self {
		static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
		let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		let state = std::env::temp_dir().join(format!("r-object-local-light-test-{}-{id}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state }
	}

	/// A Sky of one colour of the test's own (no Roblox install needed), no sun or moon drawn
	fn sky(&self) -> crate::scene::environment::Sky {
		let path = self.state.join("sky.png");
		crate::output::write_png(&path, 8, 8, &[0, 0, 0, 255].repeat(64), false).unwrap();
		let uri = format!("file:///{}", path.display().to_string().replace('\\', "/"));
		crate::scene::environment::Sky { skybox: std::array::from_fn(|_| uri.clone()), celestial_bodies_shown: false, ..Default::default() }
	}

	/// The mean level (0-255) of the pixels round `point` seen from `eye`, in a view a degree wide
	fn level(&self, scene: &Scene, eye: Vec3, point: Vec3) -> f32 {
		let view = ViewRequest { width: 8, height: 8, camera: CameraSpec::LookAt { eye: eye.to_array(), target: point.to_array(), fov: 0.2 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(scene, &[view]).unwrap();
		let image = &images[0];
		image.rgba.chunks(4).map(|pixel| pixel[..3].iter().map(|&channel| channel as f32).sum::<f32>() / 3.0).sum::<f32>() / (image.rgba.len() / 4) as f32
	}
}

impl Drop for Views {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

/// point-light-variants (`3d-light/point-light-variants/2026-12-16-175910-be90ef`): a white SmoothPlastic floor at night,
/// a white PointLight of Brightness 2 and Range 16 three studs over it without Shadows at (-36, 3, -18), the same light
/// with Shadows at (0, 3, 18), seen from (0, 160, 40).
fn variants(views: &Views) -> Scene {
	let mut model = ModelBuilder::new("Variants");
	model.part(&PartSpec { name: "Floor".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)), size: Vec3::new(120.0, 1.0, 84.0), color: [255; 3], material: 272, ..Default::default() });
	for (name, at, shadows) in [("White2", Vec3::new(-36.0, 3.0, -18.0), false), ("White2Shadows", Vec3::new(0.0, 3.0, 18.0), true)] {
		let holder = model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(at), size: Vec3::splat(0.2), transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(holder, InstanceBuilder::new("PointLight").with_property("Brightness", 2.0f32).with_property("Range", 16.0f32).with_property("Color", Color3::new(1.0, 1.0, 1.0)).with_property("Shadows", shadows));
	}
	let mut scene = crate::scene::extract::extract(&model.into_document());
	let environment = &mut scene.environment;
	(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0);
	(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
	(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (0.0, 0.0, true);
	environment.sky = Some(views.sky());
	scene
}

/// A shadowed PointLight darkens the floor it grazes (lights.wgsl POINT_SHADOW_WARP): in the recording the floor 11, 12
/// and 13 studs from the shadowed light reads 183, 164 and 129 of 255, where the unshadowed light's floor reads 188, 171
/// and 135 at those distances, 6 of 255 darker on average (r-object drew 2 darker with a warp of 11.5).
#[test]
fn a_shadowed_point_light_darkens_the_floor_it_grazes_as_studio_does() {
	let views = Views::new();
	let scene = variants(&views);
	let eye = Vec3::new(0.0, 160.0, 40.0);
	let studio_shadowed = [183.0, 164.0, 129.0];
	let mut darker = 0.0;
	for (index, distance) in [11.0f32, 12.0, 13.0].into_iter().enumerate() {
		let open = views.level(&scene, eye, Vec3::new(-36.0 - distance, 0.0, -18.0));
		let shadowed = views.level(&scene, eye, Vec3::new(-distance, 0.0, 18.0));
		assert!((shadowed - studio_shadowed[index]).abs() <= 4.0, "the shadowed light's floor {distance} studs out: {shadowed}, Studio {}", studio_shadowed[index]);
		darker += (open - shadowed) / 3.0;
	}
	assert!(darker >= 3.5, "the shadowed light's floor 11-13 studs out is {darker} of 255 darker than the unshadowed light's, Studio's 6");
}
