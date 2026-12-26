//! What a scene has for a document's instances, told before it is made. An instance can be many things, each with its own copy of
//! the path from the top of the file: an Explosion is five emitters, a spring up to thousands of parts. So a small file can name more
//! than a computer holds.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rbx_dom_weak::types::Ref;

use super::load::{Document, path_segment};
use super::{adornments, character, constraints, extract, legacy, props};

/// What [`extract::extract`] makes of a document at most, but for its terrain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Made {
	/// Parts, lights, effects and GUIs.
	pub things: u64,
	/// The bytes of their paths, or of the path in the warning that says why one is not drawn; of the paths of all that holds an
	/// effect ([`super::Scene::lineage`]); and of the names of the images and meshes body parts take over from their character.
	pub text: u64,
}

/// More than any system of a legacy effect adds to its path.
const SYSTEM_NAME: u64 = 32;

/// Counts what a scene of `document` has, until it is past `most`.
pub fn made(document: &Document, most: Made) -> Made {
	let mut made = Made::default();
	let mut characters = character::Characters::default();
	// each instance's bytes of path and its place below the top of the file
	let mut paths: HashMap<Ref, (u64, u64)> = HashMap::new();
	// those whose own path the scene has as one that holds an effect
	let mut holders: HashSet<Ref> = HashSet::new();
	for (referent, _) in document.held_roots().into_iter().flat_map(|root| extract::walk_order(document, root, 0)) {
		let Some(instance) = document.dom.get_by_ref(referent) else { continue };
		let parent = instance.parent();
		let (above, depth) = *paths.entry(parent).or_insert_with(|| (document.path_of(parent).len() as u64, document.instances_to(parent).len() as u64));
		let path = above + path_segment(&instance.name).len() as u64 + 1;
		paths.insert(referent, (path, depth + 1));
		let class = instance.class.as_str();
		let effects = match class {
			"ParticleEmitter" | "Beam" | "Trail" => 1,
			_ => legacy::count(class) as u64,
		};
		let gui = props::class_is_a(class, "LayerCollector");
		let mut things = effects;
		if props::class_is_a(class, "BasePart") && class != "Terrain" {
			things += 1;
			made.text += characters.body_part(document, instance).map_or(0, |character| character.most_text());
		} else if props::class_is_a(class, "Constraint") {
			things += constraints::count(document, instance) as u64;
		} else if adornments::is_drawn_class(class) {
			things += adornments::count(document, instance) as u64;
		} else if gui || props::class_is_a(class, "Light") || matches!(class, "Humanoid" | "WrapLayer") || adornments::is_visible_attachment(instance) {
			things += 1;
		}
		made.things += things;
		// (a GUI that is not drawn is said twice: Scene::skipped_guis)
		made.text += (things + u64::from(gui)) * path;
		if effects > 0 {
			made.text += effects * (path + 2 * SYSTEM_NAME + (depth + 1) * size_of::<Arc<str>>() as u64);
			let mut holder = referent;
			while let Some(instance) = document.dom.get_by_ref(holder)
				&& holders.insert(holder)
			{
				made.text += paths.get(&holder).map_or_else(|| document.path_of(holder).len() as u64, |&(path, _)| path);
				holder = instance.parent();
			}
		}
		if made.things > most.things || made.text > most.text {
			break;
		}
	}
	made
}

#[cfg(test)]
mod tests {
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Content, Enum, Ref, Variant};

	use super::*;
	use crate::scene::Geometry;
	use crate::scene::build::{ModelBuilder, PartSpec, cframe};
	use crate::scene::extract::extract;

	const ALL: Made = Made { things: u64::MAX, text: u64::MAX };
	const NAME: &str = "A name of forty bytes, with [brackets] in";

	/// What `document`'s scene has, told from the scene itself.
	fn held(document: &Document) -> Made {
		let scene = extract(document);
		let effects = scene.particles.iter().map(|emitter| &emitter.path).chain(scene.beams.iter().map(|beam| &beam.path)).chain(scene.trails.iter().map(|trail| &trail.path));
		let paths = scene.parts.iter().map(|part| &part.path).chain(scene.lights.iter().map(|light| &light.path)).chain(scene.guis.iter().map(|gui| &gui.path)).chain(effects);
		let above: std::collections::HashMap<*const u8, usize> = scene.lineage.values().flat_map(|lineage| lineage.iter()).map(|path| (path.as_ptr(), path.len())).collect();
		let worn = scene.parts.iter().filter(|part| part.body_part.is_some()).map(|part| {
			let mesh = if let Geometry::MeshPart { mesh, .. } = &part.geometry { mesh.len() } else { 0 };
			mesh + part.composite.iter().flat_map(|composite| composite.layers()).map(|layer| layer.image.len()).sum::<usize>() + part.texture.as_ref().map_or(0, String::len)
		});
		let lineages = scene.lineage.iter().map(|(path, lineage)| path.len() + size_of_val(&**lineage));
		// (of a warning, the path)
		let said = scene.warnings.iter().filter_map(|warning| warning.rfind(NAME).map(|at| at + NAME.len())).chain(scene.skipped_guis.iter().map(|gui| gui.path.len()));
		Made {
			things: (scene.parts.len() + scene.lights.len() + scene.particles.len() + scene.beams.len() + scene.trails.len() + scene.guis.len()) as u64,
			text: (paths.map(String::len).sum::<usize>() + above.values().sum::<usize>() + lineages.sum::<usize>() + worn.sum::<usize>() + said.sum::<usize>()) as u64,
		}
	}

	/// `count` instances of `class` in a part ten folders deep, or in the folder beside it, set up to be all they can be.
	fn full(class: &str, count: usize, in_part: bool) -> Document {
		let mut model = ModelBuilder::new(NAME);
		let mut folder = model.model;
		for _ in 0..10 {
			folder = model.child(folder, InstanceBuilder::new("Folder").with_name(NAME));
		}
		let part = model.part(&PartSpec { name: "Torso".into(), ..Default::default() });
		model.dom.transfer_within(part, folder);
		let humanoid = model.child(folder, InstanceBuilder::new("Humanoid").with_property("DisplayDistanceType", Enum::from_u32(2)));
		let ends = [0.0f32, 9.0].map(|x| model.child(part, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::X * x)))));
		for index in 0..count {
			let of_class = model.child(if in_part { part } else { folder }, InstanceBuilder::new(class).with_name(format!("{index} {NAME}")));
			let refs: [(&str, Ref); 5] = [("Adornee", part), ("Part", part), ("Humanoid", humanoid), ("Attachment0", ends[0]), ("Attachment1", ends[1])];
			let mut values: Vec<(&str, Variant)> = refs.into_iter().map(|(name, value)| (name, value.into())).collect();
			values.extend([("Visible", true.into()), ("Enabled", true.into()), ("SurfaceTransparency", 0.5f32.into()), ("Coils", 1e9f32.into()), ("Radius", 3.0f32.into()), ("Thickness", 1.0f32.into())]);
			values.push((adornments::WIRE_LINES, "0 0 0 1 1 1 1 1 1 0 1\n".repeat(25).into()));
			for (name, value) in values {
				model.set(of_class, name, value);
			}
		}
		model.into_document()
	}

	/// Whatever the class, the scene has no more than was said.
	#[test]
	fn no_class_makes_more_than_is_counted() {
		for class in props::database().classes.keys() {
			for in_part in [true, false] {
				let document = full(class, 2, in_part);
				let (made, held) = (made(&document, ALL), held(&document));
				assert!(made.things >= held.things && made.text >= held.text, "{class}: {made:?}, and the scene has {held:?}");
			}
		}
	}

	#[test]
	fn an_instance_counts_as_all_it_is_drawn_as() {
		let bare = full("Folder", 1, true);
		let (alone, scene) = (made(&bare, ALL).things, held(&bare).things);
		let effects = [("ParticleEmitter", 1), ("Beam", 1), ("Trail", 1), ("Smoke", 1), ("Fire", 2), ("Sparkles", 2), ("Explosion", 5), ("ForceField", 5)];
		let pieces = [("PointLight", 1), ("Attachment", 1), ("SelectionBox", 13), ("SelectionSphere", 2), ("SurfaceSelection", 4), ("Handles", 6), ("ArcHandles", 3), ("ConeHandleAdornment", 1), ("WireframeHandleAdornment", 25), ("RodConstraint", 1), ("HingeConstraint", 2)];
		for (class, each) in effects.into_iter().chain(pieces) {
			let document = full(class, 3, true);
			let (made, held) = (made(&document, ALL), held(&document));
			assert_eq!((made.things - alone, held.things - scene), (3 * each, 3 * each), "{class}");
			assert!(made.text <= held.text + made.things * 2 * SYSTEM_NAME + 1000, "{class}: {made:?} for {held:?}");
		}
		let spring = made(&full("SpringConstraint", 1, true), ALL).things;
		assert!((2000..5000).contains(&spring), "{spring} parts of one spring");
	}

	/// Every part with a limb's name has a copy of the names of what its character wears.
	#[test]
	fn what_a_character_wears_counts_for_each_limb() {
		let dressed = |limbs: usize, rig: u32| {
			let mut model = ModelBuilder::new("Character");
			let image = |id: usize| Content::from_uri(format!("rbxassetid://{id}{}", "0".repeat(1000)));
			model.child(model.model, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)).with_property("DisplayDistanceType", Enum::from_u32(2)));
			model.child(model.model, InstanceBuilder::new("Shirt").with_property("ShirtTemplateContent", image(1)));
			model.child(model.model, InstanceBuilder::new("Pants").with_property("PantsTemplateContent", image(2)));
			model.child(model.model, InstanceBuilder::new("ShirtGraphic").with_property("TextureContent", image(3)));
			// (which an R15 character does not take)
			if rig == 0 {
				model.child(model.model, InstanceBuilder::new("CharacterMesh").with_property("BodyPart", Enum::from_u32(1)).with_property("MeshContent", image(4)));
			}
			for _ in 0..limbs {
				let (name, class) = if rig == 1 { ("UpperTorso", "MeshPart") } else { ("Torso", "Part") };
				let limb = model.part(&PartSpec { name: name.into(), class, ..Default::default() });
				if rig == 1 {
					model.set(limb, "TextureContent", image(5));
				}
			}
			model.into_document()
		};
		for rig in [0, 1] {
			let document = dressed(20, rig);
			let (made, held) = (made(&document, ALL), held(&document));
			assert!(held.text > 20 * 4000 && made.text >= held.text && made.text < held.text + 20 * 1100, "rig {rig}: {made:?} for {held:?}");
		}
	}

	/// It goes no further than it has to: a file can ask for more than there is time to count.
	#[test]
	fn counting_stops_past_the_most() {
		let document = full("SpringConstraint", 40, true);
		let all = made(&document, ALL);
		let stopped = made(&document, Made { things: 1000, ..ALL });
		assert!(stopped.things > 1000 && stopped.things < all.things / 10, "{stopped:?} of {all:?}");
		assert!(made(&document, Made { text: 1 << 20, ..ALL }).text < all.text / 10);
	}
}
