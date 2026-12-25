// parity-page: measured-rules group="Decals on ForceField parts"
//! What shows over the Decals of a ForceField part, against an unmodified Studio, recorded through its documented scripting API and
//! screen captures (studio-public-api forcefield-decals: glow.luau and order.luau, Studio 0.751.0.7511605), graphics quality level 21.

use super::texture_alpha_tests::Kit;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ContentId, Enum};

/// A ForceField's Decals lie over its glow and sort with it among what blends, at Transparency 0 as past it: in Studio black ones on a
/// Ball and a Block stay as dark at 0 as at 0.3, a see-through pane 3 studs behind the part never shows over them, and one 3 studs before
/// it does. At Transparency 0 r-object drew them with the opaque parts' Decals, so the part's own glow and the pane behind both lay
/// over them (99 and 104 of 255 in red over the pane, where Studio shows 28 and 27).
#[test]
fn a_forcefields_decals_lie_over_its_glow_and_over_what_is_behind_it() {
	let kit = Kit::new("forcefield-decals");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let white = super::fixture_state::file_uri(&white);
	// (the pixels of the part's middle, a point 0.8 studs to its right, over the pane's side, and its left edge)
	let draw = |shape: u32, transparency: f32, decals: bool, pane: Option<f32>| -> [[f32; 3]; 3] {
		let mut model = ModelBuilder::new("Model");
		let part = model.part(&PartSpec { size: Vec3::splat(2.8), color: [255; 3], material: crate::cost::FORCEFIELD, shape: Some(shape), transparency, cast_shadow: false, ..Default::default() });
		for face in 0..if decals { 6 } else { 0 } {
			let decal = InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(white.as_str())).with_property("Color3", Color3::new(0.0, 0.0, 0.0)).with_property("Face", Enum::from_u32(face));
			model.child(part, decal);
		}
		if let Some(z) = pane {
			let cframe = Affine3A::from_translation(Vec3::new(1.4, 0.0, z));
			model.part(&PartSpec { name: "Pane".into(), cframe, size: Vec3::new(2.0, 4.0, 0.2), color: [255, 0, 0], material: materials::NEON, transparency: 0.5, cast_shadow: false, ..Default::default() });
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let env = &mut scene.environment;
		(env.brightness, env.ambient, env.outdoor_ambient) = (0.0, Vec3::ZERO, Vec3::ZERO);
		(env.environment_diffuse_scale, env.environment_specular_scale, env.global_shadows) = (0.0, 0.0, false);
		// (60 pixels a stud at the part's middle)
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, 60.0], target: [0.0; 3], fov: 2.0 * (2.0f32 / 60.0).atan().to_degrees() };
		let request = ViewRequest { width: 240, height: 240, camera, background: Background::Color([0.2; 3]), bloom: false, ..Default::default() };
		let pixels = kit.render(&scene, &request);
		[120, 168, 40].map(|x: usize| pixels[(120 * 240 + x) * 3..][..3].try_into().unwrap())
	};
	// (PartType Ball 0, Block 1)
	for shape in [0, 1] {
		for transparency in [0.0, 0.3] {
			let label = format!("PartType {shape}, Transparency {transparency}");
			let dark = |pixels: [[f32; 3]; 3]| pixels.iter().flatten().all(|&channel| channel <= 2.0);
			// (a wide ring by the Ball's edge, the Block's a line at its own)
			let glow = draw(shape, transparency, false, None);
			assert!(glow[2][1] > glow[0][1] + 10.0 || shape == 1, "{label}: the glow at the edge, without Decals: {glow:?}");
			let alone = draw(shape, transparency, true, None);
			assert!(dark(alone), "{label}: the glow shows over the black Decals: {alone:?}");
			let behind = draw(shape, transparency, true, Some(-3.0));
			assert!(dark(behind), "{label}: the pane behind shows over the black Decals: {behind:?}");
			let before = draw(shape, transparency, true, Some(3.0));
			assert!(before[1][0] > 60.0 && before[1][2] <= 2.0, "{label}: the pane before the part shows over the Decals: {before:?}");
		}
	}
}
