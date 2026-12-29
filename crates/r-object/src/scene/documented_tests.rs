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
/// resulting values clamped between 0 and 1. 1 - ((1 - Transparency) x (1 - LocalTransparencyModifier))", and its table; BasePart.Transparency: "See also
/// LocalTransparencyModifier as a multiplier to Transparency that's only visible to the local client."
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
/// Docs conflict: the page says a ForceField in a BasePart emits from the part's Position; Studio 0.751 draws its shield about the
/// world's origin instead, nothing about the part, in Edit and from a play test's client alike (studio-harness
/// 3d-draw/audit-fire-smoke-sparkles/2026-12-18-212120-c6258d and 3d-draw-play/audit-fire-smoke-sparkles/2026-12-18-212357-c63faa:
/// a 1-stud part at (10, 0.5, 10) with a visible one, its shield about the origin). r-object follows Studio.
#[test]
fn a_force_field_in_a_part_stands_at_the_worlds_origin_as_studio_draws_it() {
	let document = held(Vec3::new(3.0, 7.0, -2.0), |model, holder| {
		model.child(holder, InstanceBuilder::new("ForceField"));
	});
	let scene = extract(&document);
	let glow = scene.particles.iter().find(|emitter| emitter.path.ends_with("#glow")).expect("the glow");
	assert_eq!(Vec3::from(glow.cframe.translation), Vec3::ZERO);
	assert!(glow.mount.is_none_or(|mount| mount.is_none()), "riding on no part: {:?}", glow.mount);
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

/// The pieces `builder` draws about a 2 x 4 x 2 stud part standing at (0, 5, 0).
fn adorning(builder: InstanceBuilder) -> Vec<std::sync::Arc<Part>> {
	let mut model = ModelBuilder::new("Docs");
	let root = model.model;
	let target = model.part(&PartSpec { name: "Target".into(), size: Vec3::new(2.0, 4.0, 2.0), cframe: Affine3A::from_translation(Vec3::Y * 5.0), ..Default::default() });
	let adornment = model.child(root, builder.with_name("Adornment"));
	model.set(adornment, "Adornee", target);
	extract(&model.into_document()).parts.into_iter().filter(|part| part.path.ends_with("Adornment")).collect()
}

/// What a piece's triangles reach, in the space of its adornee.
fn reach(part: &Part) -> (Vec3, Vec3) {
	let super::Geometry::Collision { mesh, .. } = &part.geometry else { panic!("{:?}", part.geometry) };
	mesh.positions.iter().map(|&at| part.cframe.transform_point3(Vec3::from(at) * part.size) - Vec3::Y * 5.0).fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)))
}

/// HandleAdornment.SizeRelativeOffset: "a value of 1 will move the adornment to the corresponding edge of the adornee. For example, a
/// value of Vector3.new(0, 1, 0) will shift the adornment to the exact top of its adornee."; CFrame: "applied after any translations due
/// to SizeRelativeOffset".
#[test]
fn a_size_relative_offset_moves_a_handle_to_the_adornees_edge() {
	let handle = |offset: Vector3| Vec3::from(adorning(InstanceBuilder::new("BoxHandleAdornment").with_property("SizeRelativeOffset", offset).with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X))))[0].cframe.translation);
	assert_eq!(handle(Vector3::new(0.0, 1.0, 0.0)), Vec3::new(1.0, 7.0, 0.0));
	assert_eq!(handle(Vector3::new(0.0, 0.0, -1.0)), Vec3::new(1.0, 5.0, -1.0));
}

/// HandleAdornment.AlwaysOnTop and ZIndex: "setting ZIndex to -1 will override an AlwaysOnTop value of true"; AdornShading: "Shaded: Draws
/// the adornment lit by scene lighting and occluded by scene geometry.", "XRay: ... unlit and visible through geometry", "The legacy
/// HandleAdornment.AlwaysOnTop property only takes effect while Shading is" Default, of SphereHandleAdornment.Shading.
#[test]
fn shading_and_always_on_top_pick_how_a_handle_is_drawn() {
	let drawn = |on_top: bool, z_index: i32, shading: u32| {
		let adorned = adorning(InstanceBuilder::new("SphereHandleAdornment").with_property("AlwaysOnTop", on_top).with_property("ZIndex", z_index).with_property("Shading", Enum::from_u32(shading)))[0].adorned.expect("a piece");
		(adorned.lit, adorned.on_top)
	};
	assert_eq!(drawn(false, 3, 0), (false, None));
	assert_eq!(drawn(true, 3, 0), (false, Some(3)));
	assert_eq!(drawn(true, -1, 0), (false, None));
	assert_eq!(drawn(true, 3, 1), (true, None));
	assert!(matches!(drawn(false, 0, 2), (false, Some(_))) && matches!(drawn(false, 0, 3), (true, Some(_))) && matches!(drawn(false, 2, 4), (false, Some(2))));
	assert!(drawn(false, 0, 2).1 < drawn(false, 0, 4).1, "XRay under AlwaysOnTop");
}

/// BoxHandleAdornment.Shading: "The legacy HandleAdornment.AlwaysOnTop property only takes effect while Shading is Default".
/// The same rule applies to SphereHandleAdornment.Shading, ConeHandleAdornment.Shading, CylinderHandleAdornment.Shading
/// and PyramidHandleAdornment.Shading. Check the colour sent to the renderer even when both handles show through a wall.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BoxHandleAdornment#Shading (998990ac)
#[test]
fn legacy_always_on_top_only_brightens_handles_with_default_shading() {
	use rbx_dom_weak::types::Color3;

	for class in ["BoxHandleAdornment", "SphereHandleAdornment", "ConeHandleAdornment", "CylinderHandleAdornment", "PyramidHandleAdornment"] {
		let color = |shading: u32, on_top: bool| {
			let handle = InstanceBuilder::new(class)
				.with_property("Color3", Color3::new(0.25, 0.125, 0.375))
				.with_property("Shading", Enum::from_u32(shading))
				.with_property("AlwaysOnTop", on_top);
			adorning(handle)[0].color
		};
		// The default gets brighter in both Studio takes of 3d-draw/audit-adornments/2026-12-18-212044-2ad372, at the default ZIndex, -1.
		assert!(color(0, true).x > color(0, false).x, "{class} Default");
		for shading in 1..=4 {
			assert_eq!(color(shading, true), color(shading, false), "{class} Shading {shading}");
		}
	}
}

/// WireframeHandleAdornment: AddLine "adds a line to the wireframe adornment from a starting point to an ending point, both defined as
/// a Vector3 relative to the center of the Adornee"; Thickness: "the thickness of the wireframe adornment's lines in pixels"; Color3,
/// Thickness and Transparency "only affect subsequent draws and do not update lines already drawn"; Scale: "a scale of
/// Vector3.new(1, 2, 1) will scale the adornment twice its normal size on the Y axis". Each recorded line is a piece from its start to
/// its end, as wide as its own thickness in pixels, in its own colour.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/WireframeHandleAdornment
#[test]
fn a_wireframe_draws_its_lines_each_as_it_was_drawn() {
	let lines = "0 0 0 2 0 0 1 0 0 0 3\n0 0 0 0 0 1 0 1 0 0.5 1\n0 0 0 0 0 0 1 1 1 0 2\nnot a line";
	let wire = |scale: Vector3| adorning(InstanceBuilder::new("WireframeHandleAdornment").with_property(super::adornments::WIRE_LINES, lines).with_property("Scale", scale));
	let pieces = wire(Vector3::new(1.0, 1.0, 1.0));
	assert_eq!(pieces.len(), 2, "the empty line and the one that is no line draw nothing");
	let ends = |part: &Part| [part.cframe.transform_point3(Vec3::new(0.0, 0.0, -0.5) * part.size), part.cframe.transform_point3(Vec3::new(0.0, 0.0, 0.5) * part.size)];
	let close = |a: Vec3, b: Vec3| a.distance(b) < 1e-4;
	let [a, b] = ends(&pieces[0]);
	assert!((close(a, Vec3::new(0.0, 5.0, 0.0)) && close(b, Vec3::new(2.0, 5.0, 0.0))) || (close(b, Vec3::new(0.0, 5.0, 0.0)) && close(a, Vec3::new(2.0, 5.0, 0.0))), "{a} {b}");
	assert_eq!((pieces[0].adorned.expect("a piece").pixels, pieces[0].color, pieces[0].transparency), (3.0, Vec3::X, 0.0));
	assert_eq!((pieces[1].adorned.expect("a piece").pixels, pieces[1].color, pieces[1].transparency), (1.0, Vec3::Y, 0.5));
	let tall = wire(Vector3::new(1.0, 1.0, 2.0));
	assert!((tall[1].size.z - 2.0).abs() < 1e-5, "Scale stretches a line, {}", tall[1].size);
}

/// WireframeHandleAdornment: "renders a wireframe adornment consisting of one or more lines onto a BasePart (including Terrain) or
/// into the Workspace": one whose Adornee is the Workspace draws its points where they are in the world.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/WireframeHandleAdornment
#[test]
fn a_wireframe_into_the_workspace_draws_in_world_space() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let workspace = dom.insert(root, InstanceBuilder::new("Workspace").with_name("Workspace"));
	dom.insert(workspace, InstanceBuilder::new("WireframeHandleAdornment").with_name("Adornment").with_property(super::adornments::WIRE_LINES, "1 2 3 1 2 5 1 1 1 0 1").with_property("Adornee", Variant::Ref(workspace)));
	let pieces: Vec<_> = extract(&Document::new(dom)).parts.into_iter().filter(|part| part.path.ends_with("Adornment")).collect();
	assert_eq!(pieces.len(), 1);
	assert!(Vec3::from(pieces[0].cframe.translation).distance(Vec3::new(1.0, 2.0, 4.0)) < 1e-4, "{:?}", pieces[0].cframe.translation);
}

/// ConeHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_handle_is_double_sided_when_told() {
	for double_sided in [false, true] {
		assert_eq!(adorning(InstanceBuilder::new("ConeHandleAdornment").with_property("DoubleSided", double_sided))[0].double_sided, double_sided);
	}
}

/// CylinderHandleAdornment.Angle: "if set to 90, a quarter cylinder will render instead of a full cylinder"; InnerRadius: "if Radius is 2
/// and InnerRadius is 1, the adornment will be a hollow cylinder with a wall thickness of 1 stud".
#[test]
fn a_cylinder_handle_can_be_hollow_and_partial() {
	let cylinder = |angle: f32, inner: f32| adorning(InstanceBuilder::new("CylinderHandleAdornment").with_property("Radius", 2.0f32).with_property("Height", 3.0f32).with_property("Angle", angle).with_property("InnerRadius", inner)).remove(0);
	let (low, high) = reach(&cylinder(90.0, 0.0));
	let extent = high - low;
	assert!((extent - Vec3::new(2.0, 2.0, 3.0)).abs().max_element() < 1e-3, "a quarter of a 4 stud circle, 3 deep: {extent}");
	let hollow = cylinder(360.0, 1.0);
	let super::Geometry::Collision { mesh, .. } = &hollow.geometry else { panic!() };
	let radii: Vec<f32> = mesh.positions.iter().map(|&[x, y, _]| x.hypot(y) * hollow.size.x).collect();
	assert!(radii.iter().all(|radius| (radius - 1.0).abs() < 1e-3 || (radius - 2.0).abs() < 1e-3) && radii.iter().any(|radius| *radius < 1.5));
}

/// ConeHandleAdornment.Hollow: "When Hollow is true, the cone is drawn as an open shell without its base cap".
#[test]
fn a_hollow_cone_has_no_base() {
	let cone = adorning(InstanceBuilder::new("ConeHandleAdornment").with_property("Hollow", true).with_property("Radius", 1.0f32).with_property("Height", 2.0f32)).remove(0);
	let super::Geometry::Collision { mesh, .. } = &cone.geometry else { panic!() };
	assert!(mesh.indices.chunks_exact(3).all(|triangle| triangle.iter().any(|&index| mesh.positions[index as usize][2] < 0.0)), "every triangle reaches the point");
}

/// PyramidHandleAdornment.Sides: "The number of sides for the pyramid adornment. Default is 4, minimum is 3, and maximum is 32."; Size:
/// "The size of the pyramid adornment's base in studs."; Height.
#[test]
fn a_pyramid_handle_has_its_sides() {
	let sides = |sides: Option<i32>| {
		let mut builder = InstanceBuilder::new("PyramidHandleAdornment").with_property("Size", 3.0f32).with_property("Height", 2.0f32);
		if let Some(sides) = sides {
			builder = builder.with_property("Sides", sides);
		}
		let pyramid = adorning(builder).remove(0);
		let super::Geometry::Collision { mesh, .. } = &pyramid.geometry else { panic!() };
		let count = mesh.indices.chunks_exact(3).filter(|triangle| triangle.iter().any(|&index| mesh.positions[index as usize][2] < 0.0)).count();
		(count, reach(&pyramid))
	};
	let (count, (low, high)) = sides(None);
	assert_eq!(count, 4);
	assert!((high - low - Vec3::new(3.0, 3.0, 2.0)).abs().max_element() < 1e-3, "{}", high - low);
	assert_eq!((sides(Some(1)).0, sides(Some(7)).0, sides(Some(90)).0), (3, 7, 32));
}

/// ImageHandleAdornment: "The image to draw for the adornment.", "The size of the image in studs.", "The rendered image is tinted by the
/// inherited HandleAdornment.Color3 property and affected by HandleAdornment.Transparency."
#[test]
fn an_image_handle_shows_its_image() {
	let pieces = adorning(
		InstanceBuilder::new("ImageHandleAdornment")
			.with_property("Image", ContentId::from("rbxassetid://5"))
			.with_property("Size", rbx_dom_weak::types::Vector2::new(3.0, 2.0))
			.with_property("Color3", rbx_dom_weak::types::Color3::new(1.0, 0.0, 0.0))
			.with_property("Transparency", 0.25f32),
	);
	assert_eq!((pieces.len(), pieces[0].decals.len(), pieces[0].transparency), (1, 1, 1.0));
	let image = &pieces[0].decals[0];
	assert_eq!((image.texture.as_str(), image.color, image.transparency), ("rbxassetid://5", Vec3::X, 0.25));
	assert_eq!((pieces[0].size.x, pieces[0].size.y), (3.0, 2.0));
}

/// SurfaceSelection: "highlights a particular face (TargetSurface) of its Adornee."
#[test]
fn a_surface_selection_covers_its_face() {
	// a frame round the face (the adornee 2 x 4 x 2 studs): four bars 0.4 studs square in its plane, reaching 0.2 past its edges
	let face = |surface: u32| adorning(InstanceBuilder::new("SurfaceSelection").with_property("TargetSurface", Enum::from_u32(surface)));
	for (surface, low, high) in [(0, Vec3::new(0.8, -2.2, -1.2), Vec3::new(1.2, 2.2, 1.2)), (1, Vec3::new(-1.2, 1.8, -1.2), Vec3::new(1.2, 2.2, 1.2))] {
		let bars = face(surface);
		assert!(bars.len() == 4 && bars.iter().all(|bar| (bar.size.min_element() - 0.4).abs() < 1e-4), "face {surface}");
		let reach = bars.iter().map(|bar| Vec3::from(bar.cframe.translation) - Vec3::Y * 5.0).zip(&bars).fold((Vec3::MAX, Vec3::MIN), |(lowest, highest), (at, bar)| (lowest.min(at - bar.size * 0.5), highest.max(at + bar.size * 0.5)));
		assert!((reach.0 - low).abs().max_element() < 1e-4 && (reach.1 - high).abs().max_element() < 1e-4, "face {surface}: {reach:?}");
	}
}

/// Handles.Faces: "Sets which sides the GUI handles will appear."; HandlesStyle: "Renders Handles as sphere shapes" or "as directional arrow
/// shapes"; ArcHandles.Axes: "Sets the current Axes ArcHandles will show."
#[test]
fn handles_stand_at_the_faces_and_axes_they_name() {
	use rbx_dom_weak::types::{Axes, Faces};
	let handles = |style: u32| adorning(InstanceBuilder::new("Handles").with_property("Faces", Faces::from_bits(Faces::TOP.bits() | Faces::LEFT.bits()).unwrap()).with_property("Style", Enum::from_u32(style)));
	for (style, shape) in [(0, super::Geometry::Ball), (1, super::Geometry::Cone)] {
		let pieces = handles(style);
		assert!(pieces.len() == 2 && pieces.iter().all(|piece| piece.geometry == shape), "style {style}");
		let out: Vec<Vec3> = pieces.iter().map(|piece| (Vec3::from(piece.cframe.translation) - Vec3::Y * 5.0).normalize()).collect();
		assert!(out.iter().any(|out| out.distance(Vec3::Y) < 1e-3) && out.iter().any(|out| out.distance(Vec3::NEG_X) < 1e-3));
	}
	assert_eq!(adorning(InstanceBuilder::new("ArcHandles").with_property("Axes", Axes::from_bits(Axes::X.bits() | Axes::Y.bits()).unwrap())).len(), 2);
}

/// SelectionSphere: "The sphere's geometry consists of a ring/outline in addition to a surface.";
/// SelectionSphere.SurfaceTransparency: "By default, this property is 1 which causes the surfaces to be invisible."
#[test]
fn a_selection_sphere_is_an_outline_until_its_surface_shows() {
	let bare = adorning(InstanceBuilder::new("SelectionSphere"));
	assert!(bare.len() == 1 && bare[0].adorned.is_some_and(|adorned| adorned.outline.is_some()));
	let surfaced = adorning(InstanceBuilder::new("SelectionSphere").with_property("SurfaceTransparency", 0.5f32).with_property("SurfaceColor3", rbx_dom_weak::types::Color3::new(0.0, 1.0, 0.0)));
	assert!(surfaced.iter().any(|piece| piece.adorned.is_some_and(|adorned| adorned.outline.is_none()) && piece.transparency == 0.5 && piece.color == Vec3::Y));
}

/// GuiBase3d.Visible: "Determines whether this GuiBase3d object and its descendants will be displayed."
#[test]
fn a_hidden_adornment_hides_those_below_it() {
	for visible in [true, false] {
		let mut model = ModelBuilder::new("Docs");
		let root = model.model;
		let target = model.part(&PartSpec { name: "Target".into(), ..Default::default() });
		let above = model.child(root, InstanceBuilder::new("BoxHandleAdornment").with_name("Above").with_property("Visible", visible));
		let below = model.child(above, InstanceBuilder::new("BoxHandleAdornment").with_name("Below"));
		model.set(below, "Adornee", target);
		assert_eq!(extract(&model.into_document()).parts.iter().any(|part| part.path.ends_with("Below")), visible);
	}
}

/// An adornment of a part in a player's ViewportFrame draws in the place's world, where the part would stand there, whether it is held by
/// the part, the GUI, the PlayerGui or the Workspace, and the part itself doesn't (a client's, parity-inbox-154 "frames": rows 2 to 5).
#[test]
fn an_adornment_of_a_part_in_a_viewport_frame_draws_in_the_world() {
	for class in ["BoxHandleAdornment", "SelectionBox", "SelectionSphere", "SphereHandleAdornment", "CylinderHandleAdornment", "ConeHandleAdornment", "LineHandleAdornment", "PyramidHandleAdornment"] {
		for holder in ["part", "gui", "player", "workspace"] {
			let document = place(|dom, root, workspace, _| {
				let player = dom.insert(root, InstanceBuilder::new("PlayerGui"));
				let gui = dom.insert(player, InstanceBuilder::new("ScreenGui"));
				let frame = dom.insert(gui, InstanceBuilder::new("ViewportFrame"));
				let part = dom.insert(frame, post("Framed").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * 20.0))));
				let holder = match holder {
					"part" => part,
					"gui" => gui,
					"player" => player,
					_ => workspace,
				};
				dom.insert(holder, InstanceBuilder::new(class).with_name("Adornment").with_property("Adornee", Variant::Ref(part)));
			});
			let scene = extract(&document);
			let mut pieces = scene.parts.iter().filter(|part| part.class == class).peekable();
			assert!(pieces.peek().is_some() && pieces.all(|piece| (piece.cframe.translation.x - 20.0).abs() < 3.0), "{class} {holder}");
			assert!(!scene.parts.iter().any(|part| part.path.ends_with("Framed")), "{class} {holder}");
		}
	}
}

/// SelectionBox: "renders a 3D box around its Adornee when it is a descendant of the Workspace or anywhere where GUI objects are rendered."
#[test]
fn a_selection_box_in_starter_gui_draws() {
	for (service, drawn) in [("StarterGui", true), ("ReplicatedStorage", false)] {
		let document = place(|dom, root, _, post| {
			let service = dom.insert(root, InstanceBuilder::new(service));
			dom.insert(service, InstanceBuilder::new("SelectionBox").with_property("Adornee", Variant::Ref(post)));
		});
		assert_eq!(extract(&document).parts.iter().any(|part| part.class == "SelectionBox"), drawn, "{service}");
	}
}
