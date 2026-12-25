// parity-page: measured-rules group="Particles fading over a floor"
//! How opaque a particle is where it fades in front of a floor, row by row of the picture, against two takes each of the scene board's
//! animated-textures/flipbook-Grid2x2-Loop-attachment, -OneShot-attachment and -PingPong-attachment (studio-automation, Roblox 0.751, graphics quality
//! level 21, 640 x 360): a particle of Size 64 upright 48 studs over the floor, seen level from 112 studs off. Its texture is a grid of
//! light cells and dark lines. The light between the two in one row, over what it is where the particle is whole, is the particle's
//! opacity there, whatever the floor's own light and however the picture is rounded.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::NumberRange;

use super::camera::CameraSpec;
use super::documented_tests::{Studio, lit};
use super::vfx_docs_tests::constant;
use super::{Background, ViewRequest};
use crate::scene::build::{ModelBuilder, PartSpec};

/// The opacity in Roblox's picture over each four rows from row 296 on (the six takes alike).
const ROBLOX: [f32; 12] = [0.7108, 0.6276, 0.5523, 0.4816, 0.4124, 0.3565, 0.2947, 0.2416, 0.1845, 0.1369, 0.0882, 0.0468];

/// An unlit black particle at `transparency` before Neon, `floor` under it or a wall far behind it, at `msaa` samples a pixel: the red of each row of
/// the picture, on average. (The Neon is of a middling light, where each 0.02 of opacity is a level or more of 255: near white several show the same.)
fn rows(studio: &Studio, transparency: f32, floor: bool, height: u32, msaa: u32) -> Vec<f32> {
	let mut model = ModelBuilder::new("Fade");
	let (middle, size) = if floor { (Vec3::new(0.0, -8.0, 0.0), Vec3::new(1024.0, 16.0, 1024.0)) } else { (Vec3::new(0.0, 48.0, 400.0), Vec3::new(1024.0, 1024.0, 16.0)) };
	model.part(&PartSpec { name: "Neon".into(), cframe: Affine3A::from_translation(middle), size, color: [127; 3], material: 288, ..Default::default() });
	let holder = model.part(&PartSpec { name: "Holder".into(), cframe: Affine3A::from_translation(Vec3::new(0.0, 48.0, 0.0)), transparency: 1.0, ..Default::default() });
	let anchor = model.child(holder, InstanceBuilder::new("Attachment"));
	let still = |value: f32| NumberRange::new(value, value);
	model.child(
		anchor,
		InstanceBuilder::new("ParticleEmitter")
			.with_property("Texture", studio.flat("black", [0, 0, 0, 255]))
			.with_property("Size", constant(64.0))
			.with_property("Transparency", constant(transparency))
			.with_property("LightInfluence", 0.0f32)
			.with_property("Lifetime", still(4.0))
			.with_property("Speed", still(0.0))
			.with_property("Rate", 0.0f32),
	);
	let mut scene = lit(model, |_| ());
	scene.particles[0].bursts = vec![(2.0, 1)];
	let request = ViewRequest { width: 64, height, msaa, camera: CameraSpec::LookAt { eye: [0.0, 48.0, -112.0], target: [0.0, 48.0, 0.0], fov: 50.0 }, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	images[0].rgba.chunks_exact(64 * 4).map(|row| row.iter().step_by(4).map(|&red| f32::from(red)).sum::<f32>() / 64.0).collect()
}

/// A particle fades in front of a floor by the floor's depth at each pixel's first of four samples, 3/8 of a pixel above its middle. By the
/// depth at the middles it was 0.006 less opaque than in Roblox, all the way down the fade. A view of one sample a pixel has that sample in the
/// middle, and fades by the depth there.
#[test]
fn a_particle_fades_over_a_floor_by_the_depth_at_each_pixels_first_sample() {
	let studio = Studio::without_an_install("particle-fade");
	// what the Neon shows through each opacity from 0 to 0.8
	let shown: Vec<f32> = (0..=40).map(|step| rows(&studio, 1.0 - step as f32 / 50.0, false, 64, 4)[32]).collect();
	assert!(shown.is_sorted_by(|a, b| a > b) && shown[0] - shown[40] > 100.0, "more opaque is darker: {shown:?}");
	let opacity = |level: f32| {
		let next = shown.iter().position(|&other| other < level).expect("an opacity under 0.8");
		assert!(next > 0, "{level} is lighter than the Neon, {}", shown[0]);
		(next as f32 - (level - shown[next]) / (shown[next - 1] - shown[next])) / 50.0
	};
	let fade = |msaa: u32| -> Vec<f32> {
		let picture = rows(&studio, 0.0, true, 360, msaa);
		assert!(picture[200] < 1.0, "whole above its fade: {}", picture[200]);
		picture[296..344].chunks_exact(4).map(|rows| rows.iter().map(|&level| opacity(level)).sum::<f32>() / 4.0).collect()
	};
	let apart = |ours: &[f32]| ours.iter().zip(ROBLOX).map(|(ours, roblox)| ours - roblox).sum::<f32>() / ROBLOX.len() as f32;
	let ours = fade(4);
	for (index, (ours, roblox)) in ours.iter().zip(ROBLOX).enumerate() {
		assert!((ours - roblox).abs() < 0.009, "rows {} to {}: opacity {ours}, Roblox {roblox}", 296 + index * 4, 299 + index * 4);
	}
	assert!(apart(&ours).abs() < 0.002, "on average {} from Roblox's opacity; by the depth at the pixels' middles it is -0.006", apart(&ours));
	let middles = apart(&fade(1));
	assert!((-0.009..-0.003).contains(&middles), "one sample a pixel: {middles} from Roblox's opacity at four");
}
