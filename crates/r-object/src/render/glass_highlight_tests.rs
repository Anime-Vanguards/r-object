// parity-page: measured-rules group="Highlights behind Glass"
//! What a see-through pane does to a Highlight behind it, against an unmodified Studio in Edit mode, recorded through its public API
//! (studio-harness, Studio 0.751.0.7511598), graphics quality level 21, 1004 x 624 pictures of a view of that size, two takes in one
//! session: hl-glass-Occluded (e60391e5b8e1335249c125db), hl-glass-AlwaysOnTop (5ef7dd8d3494f71282e839b8) and hl-clear-Occluded
//! (6b357d28b8cf14b388c59b9f). The panes are Glass and, in hl-clear-Occluded, SmoothPlastic, all at Transparency 0.5, the only one recorded.

use glam::{Affine3A, EulerRot, Quat, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Enum};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::materials::GLASS;
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec};

const SMOOTH_PLASTIC: u32 = 272;
const ALWAYS_ON_TOP: u32 = 0;
const OCCLUDED: u32 = 1;

/// HighlightDepthMode.Occluded: Glass hides the Highlight behind it though it is see-through, see-through SmoothPlastic doesn't.
///
/// Source: studio-public-api hl-glass-Occluded, hl-glass-AlwaysOnTop, hl-clear-Occluded
#[test]
fn glass_hides_an_occluded_highlight() {
	let studio = Studio::without_an_install("glass-highlight");
	// a highlighted box, its right half behind the pane: a pixel of it beside the pane and one behind it
	let drawn = |material: u32, depth_mode: u32| {
		let mut model = ModelBuilder::new("Glass");
		model.part(&PartSpec { name: "Backdrop".into(), size: Vec3::new(400.0, 400.0, 1.0), cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, -60.0)), color: [0; 3], ..Default::default() });
		let turned = Affine3A::from_quat(Quat::from_euler(EulerRot::XYZ, 20f32.to_radians(), 30f32.to_radians(), 0.0));
		let body = model.part(&PartSpec { name: "Body".into(), size: Vec3::splat(2.5), cframe: turned, color: [153; 3], ..Default::default() });
		let highlight = InstanceBuilder::new("Highlight").with_property("DepthMode", Enum::from_u32(depth_mode)).with_property("FillColor", Color3::new(0.9, 0.1, 0.1)).with_property("OutlineColor", Color3::new(0.1, 0.9, 0.2));
		model.child(body, highlight);
		model.part(&PartSpec { name: "Pane".into(), size: Vec3::new(3.0, 6.0, 0.4), cframe: Affine3A::from_translation(Vec3::new(1.5, 0.0, 3.0)), color: [51, 102, 179], material, transparency: 0.5, ..Default::default() });
		let scene = lit(model, |environment| (environment.ambient, environment.outdoor_ambient) = (Vec3::splat(0.5), Vec3::splat(0.5)));
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 12.0], target: [0.0; 3], fov: 30.0 };
		let request = ViewRequest { width: 1004, height: 624, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		[450, 560].map(|x| images[0].rgba[(312 * 1004 + x) * 4..][..3].to_vec())
	};
	for (case, material, depth_mode, recorded) in [
		("hl-glass-Occluded", GLASS, OCCLUDED, [[146, 45, 45], [15, 29, 47]]),
		("hl-glass-AlwaysOnTop", GLASS, ALWAYS_ON_TOP, [[146, 45, 45], [122, 27, 36]]),
		("hl-clear-Occluded", SMOOTH_PLASTIC, OCCLUDED, [[146, 45, 45], [131, 36, 49]]),
	] {
		let got = drawn(material, depth_mode);
		// (the takes are within 1 of each other here)
		let off = got.iter().flatten().zip(recorded.iter().flatten()).map(|(&drawn, &studio): (&u8, &u8)| drawn.abs_diff(studio)).max();
		assert!(off <= Some(2), "{case}: {got:?}, Studio {recorded:?}");
	}
}
