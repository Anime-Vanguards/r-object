//! What Glass does to a Highlight behind it, against an unmodified Studio 0.751.0.7511598: Edit takes of 1004 x 624, two of each the same.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec};

/// HighlightDepthMode.Occluded: Glass hides the Highlight behind it though it is see-through, see-through Plastic doesn't.
///
/// Source: studio-public-api
#[test]
fn glass_hides_an_occluded_highlight() {
	let studio = Studio::without_an_install("adorned-glass");
	let red = |material: u32, depth_mode: u32| {
		let mut model = ModelBuilder::new("Glass");
		let body = model.part(&PartSpec { name: "Body".into(), size: Vec3::splat(2.5), color: [127; 3], ..Default::default() });
		model.child(body, InstanceBuilder::new("Highlight").with_property("DepthMode", Enum::from_u32(depth_mode)).with_property("FillColor", Color3::new(0.9, 0.1, 0.1)));
		model.part(&PartSpec { name: "Pane".into(), size: Vec3::new(3.0, 6.0, 0.4), cframe: Affine3A::from_translation(Vec3::new(1.5, 0.0, 3.0)), color: [51, 102, 179], material, transparency: 0.5, ..Default::default() });
		super::plain_frames::draw();
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 30.0 };
		let request = ViewRequest { width: 1004, height: 624, camera, background: Background::Color([0.0; 3]), bloom: false, gui_scale: Some(1.0), ..Default::default() };
		let (images, _) = studio.renderer.render(&lit(model, |_| {}), std::slice::from_ref(&request)).unwrap();
		[450, 560].map(|x| images[0].rgba[(312 * 1004 + x) * 4] > 100)
	};
	let plastic = PartSpec::default().material;
	assert_eq!(red(super::materials::GLASS, 1), [true, false], "Occluded behind Glass");
	assert_eq!(red(super::materials::GLASS, 0), [true, true], "AlwaysOnTop behind Glass");
	assert_eq!(red(plastic, 1), [true, true], "Occluded behind Plastic");
}
