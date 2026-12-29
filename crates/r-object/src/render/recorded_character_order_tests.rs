// parity-page: measured-rules group="The drawing order of a character's see-through parts"
//! Whether a character's see-through part or the see-through thing it crosses lies on top, against a Roblox client (studio-automation
//! parity-char-heads: heads.luau "order", rig.luau and around.luau, two takes each that agree, the second mirrored and made in the opposite
//! order), graphics quality level 21, 30 see-through things in view. Each pair crosses on the line from the camera, both at Transparency 0.5.

use super::fixture_state::file_uri;
use super::texture_alpha_tests::Kit;
use super::vfx_docs_tests::constant;
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ColorSequence, ColorSequenceKeypoint, ContentId, Enum, NumberRange, UDim, UDim2, Variant};

const PLASTIC: u32 = 256;
const SMOOTH_PLASTIC: u32 = 272;
const NEON: u32 = 288;
const WOOD: u32 = 512;
const FORCEFIELD: u32 = 1584;

/// The tan part, and what holds it
#[derive(Clone, Copy, Debug)]
enum Body {
	/// a part of this name in the model of a Humanoid of this RigType
	Of(&'static str, u32),
	/// an Accessory's Handle in an R6 character
	Handle,
	/// a Part in a model without a Humanoid
	Alone,
}

/// The red thing it crosses
#[derive(Clone, Copy, Debug)]
enum Red {
	Sheet,
	Beam,
	Particle,
	SurfaceGui,
	BillboardGui,
	Decal,
	/// another R6 character's Torso
	Torso,
	/// the body's own Left Arm
	Arm,
}

/// Whether the body covers the red thing `gap` studs behind it (before it if negative): read where they cross, from how each looks
/// beside the other.
fn body_on_top(kit: &Kit, white: &str, body: Body, material: u32, red: Red, gap: f32) -> bool {
	let (size, eye) = (96u32, 30.0f32);
	let mut model = ModelBuilder::new("Order");
	let root = model.model;
	let flat = PartSpec { material: SMOOTH_PLASTIC, transparency: 0.5, cast_shadow: false, ..Default::default() };
	let character = |model: &mut ModelBuilder, rig: u32| {
		model.model = model.child(root, InstanceBuilder::new("Model"));
		model.child(model.model, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)));
	};
	model.part(&PartSpec { name: "Wall".into(), cframe: Affine3A::from_translation(Vec3::Z * 24.0), size: Vec3::new(40.0, 40.0, 1.0), color: [60, 90, 120], transparency: 0.0, ..flat.clone() });
	let name = match body {
		Body::Of(name, rig) => {
			character(&mut model, rig);
			name
		}
		Body::Handle => {
			character(&mut model, 0);
			model.model = model.child(model.model, InstanceBuilder::new("Accessory"));
			"Handle"
		}
		Body::Alone => "Torso",
	};
	model.part(&PartSpec { name: name.into(), size: Vec3::new(1.4, 1.4, 1.0), color: [204, 153, 102], material, ..flat.clone() });

	// (its middle, 0.6 and 0.35 studs beside the body's as the camera sees them)
	let at = Affine3A::from_translation(Vec3::new(0.6, 0.35, 0.0) * (1.0 + gap / eye) + Vec3::Z * gap);
	let sheet = PartSpec { name: "Sheet".into(), cframe: at, size: Vec3::new(1.2, 0.9, 0.05), color: [255, 0, 0], ..flat };
	if matches!(red, Red::Torso) {
		character(&mut model, 0);
	} else if !matches!(red, Red::Arm) {
		model.model = root;
	}
	let bright = Color3::new(1.0, 0.0, 0.0);
	let tone = ColorSequence { keypoints: [0.0, 1.0].map(|time| ColorSequenceKeypoint::new(time, bright)).to_vec() };
	let page = InstanceBuilder::new("Frame")
		.with_property("Size", UDim2::new(UDim::new(1.0, 0), UDim::new(1.0, 0)))
		.with_property("BorderSizePixel", 0i32)
		.with_property("BackgroundColor3", bright)
		.with_property("BackgroundTransparency", 0.5f32);
	match red {
		Red::Sheet | Red::Torso | Red::Arm => {
			let name = match red {
				Red::Torso => "Torso",
				Red::Arm => "Left Arm",
				_ => "Sheet",
			};
			model.part(&PartSpec { name: name.into(), ..sheet });
		}
		Red::Beam | Red::Particle | Red::SurfaceGui | Red::BillboardGui | Red::Decal => {
			let holder = model.part(&PartSpec { transparency: 1.0, ..sheet });
			let end = |x: f32| InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * x)));
			match red {
				Red::Beam => {
					let ends = [-0.6, 0.6].map(|x| model.child(holder, end(x)));
					let beam = InstanceBuilder::new("Beam")
						.with_property("Attachment0", Variant::Ref(ends[0]))
						.with_property("Attachment1", Variant::Ref(ends[1]))
						.with_property("Color", tone)
						.with_property("Transparency", constant(0.5))
						.with_property("Width0", 0.9f32)
						.with_property("Width1", 0.9f32)
						.with_property("FaceCamera", true)
						.with_property("LightEmission", 0.0f32)
						.with_property("LightInfluence", 0.0f32);
					model.child(holder, beam);
				}
				Red::Particle => {
					let point = model.child(holder, end(0.0));
					let still = InstanceBuilder::new("ParticleEmitter")
						.with_property("Texture", ContentId::from(white))
						.with_property("Color", tone)
						.with_property("Transparency", constant(0.5))
						.with_property("Size", constant(1.1))
						.with_property("Speed", NumberRange::new(0.0, 0.0))
						.with_property("Lifetime", NumberRange::new(20.0, 20.0))
						.with_property("Rate", 0.0f32)
						.with_property("LightEmission", 0.0f32)
						.with_property("LightInfluence", 0.0f32);
					model.child(point, still);
				}
				Red::SurfaceGui => {
					// (NormalId Front 5, towards the camera; SurfaceGuiSizingMode PixelsPerStud 1)
					let gui = InstanceBuilder::new("SurfaceGui").with_property("Face", Enum::from_u32(5)).with_property("SizingMode", Enum::from_u32(1)).with_property("PixelsPerStud", 100.0f32).with_property("LightInfluence", 0.0f32);
					let gui = model.child(holder, gui);
					model.child(gui, page);
				}
				Red::BillboardGui => {
					let gui = InstanceBuilder::new("BillboardGui").with_property("Size", UDim2::new(UDim::new(1.2, 0), UDim::new(0.9, 0))).with_property("LightInfluence", 0.0f32);
					let gui = model.child(holder, gui);
					model.child(gui, page);
				}
				_ => {
					let decal = InstanceBuilder::new("Decal")
						.with_property("Face", Enum::from_u32(5))
						.with_property("Texture", ContentId::from(white))
						.with_property("Color3", bright)
						.with_property("Transparency", 0.5f32);
					model.child(holder, decal);
				}
			}
		}
	}

	let mut scene = crate::scene::extract::extract(&model.into_document());
	for emitter in &mut scene.particles {
		// (one square, just born)
		emitter.bursts = vec![(0.0, 1)];
	}
	let env = &mut scene.environment;
	(env.brightness, env.ambient, env.outdoor_ambient, env.global_shadows) = (0.0, Vec3::splat(0.6), Vec3::splat(0.6), false);
	let camera = CameraSpec::LookAt { eye: [0.0, 0.0, -eye], target: [0.0; 3], fov: 6.0 };
	let project = camera.place(None, size, size).view_projection(1.0);
	let request = ViewRequest { width: size, height: size, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	// (without a copy of Wood's maps it draws in its colour alone, which is enough here)
	let (images, _) = kit.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
	let pixels: Vec<f32> = images[0].rgba.chunks(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]].map(f32::from)).collect();
	let pixel = |x: f32, y: f32| -> Vec3 {
		let clip = project * Vec3::new(x, y, 0.0).extend(1.0);
		let (column, row) = (((clip.x / clip.w * 0.5 + 0.5) * size as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * size as f32) as usize);
		Vec3::from_slice(&pixels[(row * size as usize + column) * 3..][..3])
	};
	let (body_alone, red_alone, wall, both) = (pixel(-0.4, -0.35), pixel(0.95, 0.35), pixel(-1.2, 0.0), pixel(0.35, 0.3));
	assert!((red_alone - wall).x > 15.0, "{red:?} is there: {red_alone} beside the wall's {wall}");
	// (half of what is on top over half of what is behind it)
	let (over, under) = ((both - (body_alone + (red_alone - wall) * 0.5)).length(), (both - (red_alone + (body_alone - wall) * 0.5)).length());
	assert!((over - under).abs() > 5.0, "{body:?} {material}, {red:?} {gap}: neither is clearly on top: {over} from the body's side, {under} from the other's");
	over < under
}

/// A character's see-through parts draw after everything else that blends, what is before them too: all that is in the Humanoid's model but
/// ForceField, over sheets, a Beam, a particle, GUIs and a Decal. r-object 0.34.0 drew all of it by distance.
#[test]
fn a_characters_see_through_parts_cover_what_is_before_them() {
	super::plain_frames::draw();
	let kit = Kit::new("character-order");
	let white = kit.state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let white = file_uri(&white);
	let torso = Body::Of("Torso", 0);
	// (the body, its Material, what it crosses, how far behind it that is, whether the body is on top in the recording)
	let mut recorded = vec![
		(torso, SMOOTH_PLASTIC, Red::Sheet, -8.0, true),
		(torso, SMOOTH_PLASTIC, Red::Sheet, -2.0, true),
		(torso, SMOOTH_PLASTIC, Red::Sheet, -0.8, true),
		(torso, SMOOTH_PLASTIC, Red::Sheet, 2.0, true),
		(torso, PLASTIC, Red::Sheet, -2.0, true),
		(torso, WOOD, Red::Sheet, -2.0, true),
		(torso, NEON, Red::Sheet, -2.0, true),
		(torso, FORCEFIELD, Red::Sheet, -2.0, false),
		(Body::Handle, SMOOTH_PLASTIC, Red::Sheet, -2.0, true),
		(Body::Of("Thing", 0), SMOOTH_PLASTIC, Red::Sheet, -2.0, true),
		(Body::Of("Head", 0), SMOOTH_PLASTIC, Red::Sheet, -2.0, true),
		(Body::Of("UpperTorso", 1), SMOOTH_PLASTIC, Red::Sheet, -2.0, true),
		// one character's parts and two characters' go by distance
		(torso, SMOOTH_PLASTIC, Red::Torso, -2.0, false),
		(torso, SMOOTH_PLASTIC, Red::Arm, -2.0, false),
		(Body::Alone, SMOOTH_PLASTIC, Red::Sheet, -2.0, false),
		(Body::Alone, SMOOTH_PLASTIC, Red::Sheet, 2.0, true),
	];
	recorded.extend([Red::Beam, Red::Particle, Red::SurfaceGui, Red::BillboardGui, Red::Decal].map(|red| (torso, SMOOTH_PLASTIC, red, -2.0, true)));
	let wrong: Vec<_> = recorded.into_iter().filter(|&(body, material, red, gap, on_top)| body_on_top(&kit, &white, body, material, red, gap) != on_top).collect();
	assert!(wrong.is_empty(), "the other one is on top in the recording: {wrong:?}");
}

#[test]
fn what_draws_last_moves_behind_the_last_of_the_others() {
	let order = |text: &str| moved_behind(text.chars().collect(), |c| c.is_uppercase(), |c| c.is_lowercase()).into_iter().collect::<String>();
	// (a mark is neither: it keeps its side of the last of the others)
	assert_eq!(order("aBcD-eF-G"), "ac-eBDF-G");
	assert_eq!(order("abC"), "abC");
	assert_eq!(order("AB-"), "AB-");
	assert_eq!(order(""), "");
}
