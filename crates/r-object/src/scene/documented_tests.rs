//! What Roblox's documentation states about the classes a scene is read from, one test per sentence it quotes.
//! The pages are those of create.roblox.com/docs, from github.com/Roblox/creator-docs at 922ac3d7.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::types::{Content, ContentId, Enum, NumberRange, NumberSequence, NumberSequenceKeypoint, Ref, Variant, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::build::{ModelBuilder, PartSpec, cframe};
use super::extract::extract;
use super::load::Document;
use super::playback::{Action, Motion, MotionKey, Playback};
use super::{Part, Scene};

/// A model holding one part named "Holder" at `at`, and what `fill` puts under it.
fn held(at: Vec3, fill: impl FnOnce(&mut ModelBuilder, Ref)) -> Document {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), cframe: Affine3A::from_translation(at), ..Default::default() });
	fill(&mut model, holder);
	model.into_document()
}

/// A place with a part named "Post" in its Workspace, and what `fill` adds: it gets the DataModel, the Workspace and the part.
fn place(fill: impl FnOnce(&mut WeakDom, Ref, Ref, Ref)) -> Document {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
	let post = dom.insert(workspace, post("Post"));
	fill(&mut dom, root, workspace, post);
	Document::new(dom)
}

fn post(name: &str) -> InstanceBuilder {
	InstanceBuilder::new("Part").with_name(name).with_property("CFrame", cframe(Affine3A::IDENTITY)).with_property("Size", Vector3::new(2.0, 2.0, 2.0))
}

fn part<'a>(scene: &'a Scene, name: &str) -> &'a Part {
	scene.parts.iter().find(|part| part.path.ends_with(name)).unwrap_or_else(|| panic!("no part {name}"))
}

fn constant(value: f32) -> NumberSequence {
	NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, value, 0.0), NumberSequenceKeypoint::new(1.0, value, 0.0)] }
}

/// BasePart.LocalTransparencyModifier: "This property modifies the local part's transparency through the following formula, with
/// resulting values clamped between 0 and 1. 1 - ((1 - Transparency) x (1 - LocalTransparencyModifier))", and its table.
#[test]
fn a_local_transparency_modifier_multiplies_what_shows_of_a_part() {
	for (modifier, drawn) in [(0.0f32, 0.5f32), (0.25, 0.625), (0.5, 0.75), (0.75, 0.875)] {
		let mut model = ModelBuilder::new("Docs");
		let body = model.part(&PartSpec { name: "Body".into(), transparency: 0.5, ..Default::default() });
		model.set(body, "LocalTransparencyModifier", modifier);
		assert_eq!(part(&extract(&model.into_document()), "Body").transparency, drawn, "modifier {modifier}");
	}
	let mut model = ModelBuilder::new("Docs");
	let body = model.part(&PartSpec { name: "Body".into(), transparency: 0.5, ..Default::default() });
	model.set(body, "LocalTransparencyModifier", 1.0f32);
	assert!(extract(&model.into_document()).parts.is_empty(), "a modifier of 1 hides the part");
}

/// Decal.LocalTransparencyModifier: "When this property is set to 1, the Decal will be completely invisible regardless of its
/// original transparency. When it is set to 0, the decal's rendered transparency will match the Transparency value."
#[test]
fn a_local_transparency_modifier_fades_a_decal() {
	for (modifier, drawn) in [(0.0f32, 0.2f32), (0.5, 0.6), (1.0, 1.0)] {
		let document = held(Vec3::ZERO, |model, holder| {
			model.child(holder, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from("rbxassetid://1")).with_property("Transparency", 0.2f32).with_property("LocalTransparencyModifier", modifier));
		});
		assert!((extract(&document).parts[0].decals[0].transparency - drawn).abs() < 1e-6, "modifier {modifier}");
	}
}

/// ParticleEmitter, Beam and Trail.LocalTransparencyModifier: "Uses the same formula as BasePart.LocalTransparencyModifier";
/// Fire and Explosion: a "multiplier for the ... transparency that is only visible to the local client", where 1 is "completely invisible".
#[test]
fn a_local_transparency_modifier_fades_effects() {
	let document = held(Vec3::ZERO, |model, holder| {
		let ends: Vec<Ref> = [0.0f32, 4.0].iter().map(|&x| model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * x))))).collect();
		model.child(holder, InstanceBuilder::new("ParticleEmitter").with_property("Transparency", constant(0.5)).with_property("LocalTransparencyModifier", 0.5f32));
		for class in ["Beam", "Trail"] {
			let strip = model.child(holder, InstanceBuilder::new(class).with_property("Transparency", constant(0.5)).with_property("LocalTransparencyModifier", 0.5f32));
			model.set(strip, "Attachment0", ends[0]);
			model.set(strip, "Attachment1", ends[1]);
		}
		for class in ["Fire", "Explosion"] {
			model.child(holder, InstanceBuilder::new(class).with_name(class).with_property("LocalTransparencyModifier", 1.0f32));
		}
	});
	let scene = extract(&document);
	let all = |keys: &[(f32, f32, f32)], value: f32| !keys.is_empty() && keys.iter().all(|key| (key.1 - value).abs() < 1e-6);
	assert!(all(&scene.particles[0].transparency, 0.75), "{:?}", scene.particles[0].transparency);
	assert!(all(&scene.beams[0].transparency, 0.75), "{:?}", scene.beams[0].transparency);
	assert!(all(&scene.trails[0].transparency, 0.75), "{:?}", scene.trails[0].transparency);
	let hidden: Vec<_> = scene.particles.iter().filter(|emitter| emitter.path.contains("Fire") || emitter.path.contains("Explosion")).collect();
	assert!(hidden.len() > 2 && hidden.iter().all(|emitter| all(&emitter.transparency, 1.0)));
}

/// ParticleEmitter: "To emit and render particles, it must be parented to a BasePart or an Attachment within such a part."
#[test]
fn an_emitter_outside_a_part_or_attachment_emits_nothing() {
	let mut model = ModelBuilder::new("Docs");
	let root = model.model;
	model.child(root, InstanceBuilder::new("ParticleEmitter").with_name("Loose"));
	let scene = extract(&model.into_document());
	assert!(scene.particles.is_empty());
	assert!(scene.warnings.iter().any(|warning| warning.contains("Loose")), "{:?}", scene.warnings);
}

/// ParticleEmitter.FlipbookFramerate: "you can set a minimum and maximum range to randomize the framerate of the flipbook, with a
/// maximum of 30 frames per second."
#[test]
fn a_flipbook_plays_at_most_30_frames_per_second() {
	let document = held(Vec3::ZERO, |model, holder| {
		model.child(holder, InstanceBuilder::new("ParticleEmitter").with_property("FlipbookFramerate", NumberRange::new(12.0, 90.0)));
	});
	assert_eq!(extract(&document).particles[0].flipbook_framerate, (12.0, 30.0));
}

/// ParticleEmitter.TimeScale, Fire.TimeScale and the others: "A value between 0 and 1 that controls the speed of the particle effect.
/// At 1, it runs at normal speed".
#[test]
fn a_time_scale_never_runs_an_effect_faster_than_normal() {
	let document = held(Vec3::ZERO, |model, holder| {
		for class in ["ParticleEmitter", "Fire", "Smoke", "Sparkles", "Explosion"] {
			model.child(holder, InstanceBuilder::new(class).with_property("TimeScale", 3.0f32));
		}
	});
	let scene = extract(&document);
	assert!(scene.particles.len() >= 5 && scene.particles.iter().all(|emitter| emitter.time_scale == 1.0));
}

/// ParticleEmitter.WindAffectsDrag: "If true, emitted particles follow the Workspace.GlobalWind vector. Only applies if the Drag
/// property is greater than 0."
#[test]
fn wind_moves_particles_only_with_drag() {
	for (drag, wind) in [(2.0f32, Vec3::X * 5.0), (0.0, Vec3::ZERO), (-2.0, Vec3::ZERO)] {
		let document = place(|dom, _, workspace, post| {
			dom.get_by_ref_mut(workspace).unwrap().properties.insert(rbx_dom_weak::ustr("GlobalWind"), Vector3::new(5.0, 0.0, 0.0).into());
			dom.insert(post, InstanceBuilder::new("ParticleEmitter").with_property("WindAffectsDrag", true).with_property("Drag", drag));
		});
		assert_eq!(extract(&document).particles[0].wind, wind, "Drag {drag}");
	}
}

/// Global wind: "Fire and Smoke instances follow the wind vector by default."
#[test]
fn fire_and_smoke_follow_the_wind() {
	let blown = |wind: f32| {
		let document = place(|dom, _, workspace, post| {
			dom.get_by_ref_mut(workspace).unwrap().properties.insert(rbx_dom_weak::ustr("GlobalWind"), Vector3::new(wind, 0.0, 0.0).into());
			dom.insert(post, InstanceBuilder::new("Fire"));
			dom.insert(post, InstanceBuilder::new("Smoke"));
			dom.insert(post, InstanceBuilder::new("Sparkles"));
		});
		extract(&document).particles
	};
	let windy = blown(5.0);
	for emitter in windy.iter().filter(|emitter| !emitter.path.contains("Sparkles")) {
		assert!(emitter.wind == Vec3::X * 5.0 && emitter.drag > 0.0, "{}: wind {:?}, drag {}", emitter.path, emitter.wind, emitter.drag);
	}
	assert!(windy.iter().filter(|emitter| emitter.path.contains("Sparkles")).all(|emitter| emitter.wind == Vec3::ZERO));
	assert!(blown(0.0).iter().all(|emitter| emitter.wind == Vec3::ZERO));
}

/// ForceField: "When parented to a Model, if the model includes a Humanoid named Humanoid with Humanoid.RigType set to R15, the effect
/// will be emitted from the part named UpperTorso. Otherwise, the effect will be emitted from the part named Torso."
#[test]
fn a_force_field_stands_on_the_torso_its_rig_names() {
	let mount = |rig: Option<u32>| {
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		let torso = model.part(&PartSpec { name: "Torso".into(), cframe: Affine3A::from_translation(Vec3::X * 10.0), ..Default::default() });
		let upper = model.part(&PartSpec { name: "UpperTorso".into(), cframe: Affine3A::from_translation(Vec3::X * 20.0), ..Default::default() });
		if let Some(rig) = rig {
			model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)));
		}
		model.child(root, InstanceBuilder::new("ForceField"));
		let mount = extract(&model.into_document()).particles[0].mount.expect("a mount");
		if mount == torso {
			"Torso"
		} else if mount == upper {
			"UpperTorso"
		} else {
			"neither"
		}
	};
	assert_eq!(mount(Some(1)), "UpperTorso");
	assert_eq!(mount(Some(0)), "Torso");
	assert_eq!(mount(None), "Torso");
}

/// ForceField: "When parented to a BasePart the effect will be emitted from the part's BasePart.Position."
#[test]
fn a_force_field_in_a_part_stands_on_the_part() {
	let at = Vec3::new(3.0, 7.0, -2.0);
	let document = held(at, |model, holder| {
		model.child(holder, InstanceBuilder::new("ForceField"));
	});
	let holder = document.roots.iter().copied().find(|&root| document.dom.get_by_ref(root).is_some_and(|root| root.class == "Model")).and_then(|root| document.dom.get_by_ref(root)).map(|root| root.children()[0]);
	let scene = extract(&document);
	let glow = scene.particles.iter().find(|emitter| emitter.path.ends_with("#glow")).expect("the glow");
	assert_eq!(Vec3::from(glow.cframe.translation), at);
	assert!(holder.is_none_or(|holder| glow.mount == Some(holder)));
}

/// Beam.Brightness and Trail.Brightness: "can set to any number within the range of 0 to 10000"; Trail.Lifetime: "Defaults to 2 seconds
/// but can be set anywhere between 0.01 and 20."
#[test]
fn beams_and_trails_keep_to_their_ranges() {
	let strips = |lifetime: Option<f32>, brightness: f32| {
		let document = held(Vec3::ZERO, |model, holder| {
			let ends: Vec<Ref> = [0.0f32, 4.0].iter().map(|&x| model.child(holder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * x))))).collect();
			for class in ["Beam", "Trail"] {
				let mut strip = InstanceBuilder::new(class).with_property("Brightness", brightness);
				if let Some(lifetime) = lifetime.filter(|_| class == "Trail") {
					strip = strip.with_property("Lifetime", lifetime);
				}
				let strip = model.child(holder, strip);
				model.set(strip, "Attachment0", ends[0]);
				model.set(strip, "Attachment1", ends[1]);
			}
		});
		let scene = extract(&document);
		(scene.beams[0].brightness, scene.trails[0].brightness, scene.trails[0].lifetime)
	};
	assert_eq!(strips(None, 50_000.0), (10_000.0, 10_000.0, 2.0));
	assert_eq!(strips(Some(0.0), 3.0), (3.0, 3.0, 0.01));
	assert_eq!(strips(Some(90.0), -1.0), (0.0, 0.0, 20.0));
}

/// A part carrying two attachments and a trail between them, moved along `keys` and played to `at` with `actions`.
fn trail_played(ends: [Vec3; 2], keys: Vec<MotionKey>, actions: Vec<Action>, at: f32) -> super::Trail {
	let mut document = held(Vec3::ZERO, |model, holder| {
		let ends: Vec<Ref> = ends.iter().enumerate().map(|(index, &end)| model.child(holder, InstanceBuilder::new("Attachment").with_name(format!("End{index}")).with_property("CFrame", cframe(Affine3A::from_translation(end))))).collect();
		model.child(holder, InstanceBuilder::new("Attachment").with_name("Other").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Y * 9.0))));
		let trail = model.child(holder, InstanceBuilder::new("Trail").with_name("Trail").with_property("MinLength", 0.1f32).with_property("Lifetime", 20.0f32));
		model.set(trail, "Attachment0", ends[0]);
		model.set(trail, "Attachment1", ends[1]);
	});
	let playback = Playback { time: at, actions, motion: vec![Motion { target: "Docs.Holder".into(), keys, ..Default::default() }], ..Default::default() };
	let resolved = playback.resolve(&document).expect("a playback");
	let undo = resolved.apply_state(&mut document).expect("its state");
	let mut scene = extract(&document);
	resolved.apply_history(&document, &mut scene);
	undo.restore(&mut document);
	scene.trails.remove(0)
}

/// Trail.MinLength: "If neither of the trail's attachments have moved at least this value, no new segments will be created": an end
/// that moved that far makes one, also where the two ends turn about their middle.
#[test]
fn a_trail_spun_about_its_middle_draws() {
	let keys = (0..=20)
		.map(|step| {
			let (sin, cos) = (step as f32 * 0.1).sin_cos();
			MotionKey { at: step as f32 * 0.05, cframe: vec![0.0, 0.0, 0.0, cos, -sin, 0.0, sin, cos, 0.0, 0.0, 0.0, 1.0], ..Default::default() }
		})
		.collect();
	let trail = trail_played([Vec3::X * 3.0, Vec3::X * -3.0], keys, Vec::new(), 1.0);
	assert!(trail.points.len() > 10, "{} points", trail.points.len());
}

/// Trail.Attachment0: "Changing the attachments of a trail while a trail is drawing will remove all of the segments the trail has
/// already drawn."
#[test]
fn changing_a_trails_attachment_removes_its_segments() {
	let keys = || vec![MotionKey { at: 0.0, cframe: vec![0.0, 0.0, 0.0], ..Default::default() }, MotionKey { at: 1.0, cframe: vec![20.0, 0.0, 0.0], easing: Some("Linear".into()), ..Default::default() }];
	let whole = trail_played([Vec3::Y, Vec3::NEG_Y], keys(), Vec::new(), 1.0);
	assert!(whole.points.iter().any(|point| point.time < 0.5));
	let change = Action { at: 0.6, target: "Docs.Holder.Trail".into(), set: [("Attachment0".to_string(), serde_json::json!("Docs.Holder.Other"))].into(), ..Default::default() };
	let changed = trail_played([Vec3::Y, Vec3::NEG_Y], keys(), vec![change], 1.0);
	assert!(changed.points.len() > 10 && changed.points.iter().all(|point| point.time > 0.55), "{:?}", changed.points.iter().map(|point| point.time).collect::<Vec<_>>());
}

/// Highlight: "while a Highlight with Enabled set to false doesn't display, it still takes one of the 255 available slots"
#[test]
fn a_disabled_highlight_takes_a_slot() {
	let mut model = ModelBuilder::new("Docs");
	for index in 0..257 {
		let body = model.part(&PartSpec { name: format!("P{index}"), ..Default::default() });
		model.child(body, InstanceBuilder::new("Highlight").with_property("Enabled", index >= 10));
	}
	assert_eq!(extract(&model.into_document()).highlights.len(), 245);
}

/// Highlighting objects: "you can place the Highlight instance outside of a child/parent relationship either within the workspace,
/// StarterPlayer, StarterGui, StarterPack, or ReplicatedStorage, then set its Adornee property"
#[test]
fn a_highlight_elsewhere_lights_its_adornee() {
	for service in ["StarterPlayer", "StarterGui", "StarterPack", "ReplicatedStorage"] {
		let document = place(|dom, root, _, post| {
			let service = dom.insert(root, InstanceBuilder::new(service));
			let folder = dom.insert(service, InstanceBuilder::new("Folder"));
			dom.insert(folder, InstanceBuilder::new("Highlight").with_property("Adornee", Variant::Ref(post)));
			dom.insert(folder, InstanceBuilder::new("Part"));
		});
		let scene = extract(&document);
		assert_eq!((scene.highlights.len(), scene.parts.len()), (1, 1), "{service}");
	}
}

/// TrussPart: "this part type does not support styling through the addition of Decals or Textures."
#[test]
fn a_truss_takes_no_decals() {
	let mut model = ModelBuilder::new("Docs");
	let truss = model.part(&PartSpec { class: "TrussPart", name: "Truss".into(), size: Vec3::new(2.0, 6.0, 2.0), ..Default::default() });
	for class in ["Decal", "Texture"] {
		model.child(truss, InstanceBuilder::new(class).with_property("Texture", ContentId::from("rbxassetid://1")));
	}
	assert!(extract(&model.into_document()).parts[0].decals.is_empty());
}

/// Decal: "The applied image texture is determined by its ColorMapContent property."; Decal.ColorMap: "This property takes a content
/// ID to determine the color and opacity of the surface."
#[test]
fn a_decals_image_is_its_colour_map() {
	for class in ["Decal", "Texture"] {
		let shown = |builder: InstanceBuilder| {
			let document = held(Vec3::ZERO, |model, holder| {
				model.child(holder, builder);
			});
			extract(&document).parts[0].decals.first().map(|decal| decal.texture.clone())
		};
		assert_eq!(shown(InstanceBuilder::new(class).with_property("ColorMapContent", Content::from_uri("rbxassetid://2"))).as_deref(), Some("rbxassetid://2"));
		assert_eq!(shown(InstanceBuilder::new(class).with_property("ColorMap", ContentId::from("rbxassetid://3"))).as_deref(), Some("rbxassetid://3"));
		assert_eq!(shown(InstanceBuilder::new(class).with_property("Texture", ContentId::from("rbxassetid://4"))).as_deref(), Some("rbxassetid://4"));
	}
}

/// MaterialVariant: "MaterialVariant objects only work as descendants of MaterialService."
#[test]
fn a_place_takes_its_variants_from_material_service() {
	let document = place(|dom, root, workspace, _| {
		let service = dom.insert(root, InstanceBuilder::new("MaterialService"));
		let folder = dom.insert(service, InstanceBuilder::new("Folder"));
		dom.insert(folder, InstanceBuilder::new("MaterialVariant").with_name("Kept"));
		dom.insert(workspace, InstanceBuilder::new("MaterialVariant").with_name("Stray"));
	});
	let names: Vec<String> = extract(&document).materials.variants.iter().map(|variant| variant.name.clone()).collect();
	assert_eq!(names, ["Kept"]);
}
