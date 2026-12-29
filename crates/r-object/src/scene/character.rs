//! Humanoid characters (notes/render.md "Characters"): which parts are a Humanoid's body, and what
//! dresses them — BodyColors, Shirt, Pants and ShirtGraphic, composited into the texture the body
//! parts sample, and CharacterMeshes.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;
use rbx_dom_weak::types::{Color3uint8, Ref, Variant};
use rbx_dom_weak::{Instance, WeakDom};
use serde::{Deserialize, Serialize};

use super::load::{ContentNames, Document};
use super::props;

/// The limbs a Humanoid of each `Enum.HumanoidRigType` treats as its body.
pub const R6_BODY_PARTS: [&str; 6] = ["Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"];
pub const R15_BODY_PARTS: [&str; 15] = [
	"Head",
	"UpperTorso",
	"LowerTorso",
	"LeftUpperArm",
	"LeftLowerArm",
	"LeftHand",
	"RightUpperArm",
	"RightLowerArm",
	"RightHand",
	"LeftUpperLeg",
	"LeftLowerLeg",
	"LeftFoot",
	"RightUpperLeg",
	"RightLowerLeg",
	"RightFoot",
];

/// Which composited texture of a character a body part samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layout {
	/// R6: every limb in one atlas, 768 x 512 pixels (render::composite `R6_WIDE`).
	R6,
	R15Torso,
	R15LeftArm,
	R15RightArm,
	R15LeftLeg,
	R15RightLeg,
}

/// A clothing image and its `Color3` tint (sRGB 0..1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
	pub image: String,
	pub tint: [f32; 3],
}

/// Everything a composited texture is made of (the renderer draws it, `render::composite`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Composite {
	pub layout: Layout,
	/// Body colours (sRGB 0..1) of the regions the layout holds: R6 torso, left arm, right arm, left
	/// leg, right leg; R15 its one limb group.
	pub colors: Vec<[f32; 3]>,
	pub pants: Option<Layer>,
	pub shirt: Option<Layer>,
	pub graphic: Option<Layer>,
	/// An R15 limb group's TextureID, over the clothing across the whole texture (a Roblox client:
	/// talpha, ttwo, thand; notes/render.md "Clothing").
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub overlay: Option<Layer>,
}

impl Composite {
	/// The images it is drawn from, in drawing order: pants, shirt, the T-shirt graphic, the overlay.
	pub fn layers(&self) -> impl Iterator<Item = &Layer> {
		[&self.pants, &self.shirt, &self.graphic, &self.overlay].into_iter().flatten()
	}

	/// [`Composite::layers`], to rewrite their images.
	pub fn layers_mut(&mut self) -> impl Iterator<Item = &mut Layer> {
		[&mut self.pants, &mut self.shirt, &mut self.graphic, &mut self.overlay].into_iter().flatten()
	}
}

/// A CharacterMesh: the mesh an R6 limb draws instead of its own, and its textures.
#[derive(Clone, Debug, PartialEq)]
pub struct LimbMesh {
	pub mesh: String,
	/// BaseTextureId: "The texture of a CharacterMesh. It can be overridden by Shirts, Pants, T-Shirts, and the OverlayTextureId"
	pub base: Option<String>,
	/// OverlayTextureId: "The overlay covers Shirts, Pants, T-Shirts, and the BaseTextureId"
	pub overlay: Option<String>,
}

/// A Humanoid's model as its body parts see it.
#[derive(Debug, PartialEq)]
pub struct Character {
	/// `Enum.HumanoidRigType` (0 R6, 1 R15).
	pub rig_type: u32,
	pub shirt: Option<Layer>,
	pub pants: Option<Layer>,
	pub graphic: Option<Layer>,
	/// The colour of each body part by name: the part's own, or its BodyColors colour where that isn't written to it.
	pub colors: HashMap<String, Vec3>,
	/// An R15 body part MeshPart's TextureID, by name.
	pub textures: HashMap<String, String>,
	/// BodyColors: head, torso, left arm, right arm, left leg, right leg (sRGB 0..1), cut to whole 255ths. None where the parts hold them
	/// already (`limbs_written`).
	pub body_colors: Option<[Vec3; 6]>,
	/// [`Document::limbs_written`]
	pub limbs_written: bool,
	/// CharacterMeshes by `Enum.BodyPart` (0 Head, 1 Torso, 2 LeftArm, 3 RightArm, 4 LeftLeg, 5 RightLeg).
	pub meshes: HashMap<u32, LimbMesh>,
}

/// The `Enum.BodyPart` (BodyColors' and CharacterMeshes' index) a body part belongs to.
pub fn body_part_index(limb: &str) -> Option<usize> {
	Some(match limb {
		"Head" => 0,
		"Torso" | "UpperTorso" | "LowerTorso" => 1,
		"Left Arm" | "LeftUpperArm" | "LeftLowerArm" | "LeftHand" => 2,
		"Right Arm" | "RightUpperArm" | "RightLowerArm" | "RightHand" => 3,
		"Left Leg" | "LeftUpperLeg" | "LeftLowerLeg" | "LeftFoot" => 4,
		"Right Leg" | "RightUpperLeg" | "RightLowerLeg" | "RightFoot" => 5,
		_ => return None,
	})
}

/// A BodyColors' colours and their palette names, by [`body_part_index`].
#[doc(hidden)]
pub const BODY_COLORS: [(&str, &str); 6] = [
	("HeadColor3", "HeadColor"),
	("TorsoColor3", "TorsoColor"),
	("LeftArmColor3", "LeftArmColor"),
	("RightArmColor3", "RightArmColor"),
	("LeftLegColor3", "LeftLegColor"),
	("RightLegColor3", "RightLegColor"),
];

/// A BodyColors' colours as a limb's Color holds them, by [`body_part_index`]: bytes, so a fraction of a step is lost on the way.
fn body_colors(instance: &Instance) -> [Vec3; 6] {
	BODY_COLORS.map(|(name, brick)| props::color_or_brick(instance, name, brick).map(props::cut_to_255ths))
}

/// The body parts a BodyColors writes among a Model's children: those of its first Humanoid's rig, the first BasePart of each limb's name
/// (Studio 0.751, recorded with our own automation: a Folder named Head before the real one keeps no colour from it).
#[derive(Default)]
struct Limbs {
	rig: Option<&'static [&'static str]>,
	named: HashMap<&'static str, Ref>,
}

impl Limbs {
	/// The next child.
	fn see(&mut self, child: &Instance) {
		if child.class == "Humanoid" && self.rig.is_none() {
			self.rig = Some(if props::enum_value(child, "RigType", 0) == 1 { &R15_BODY_PARTS } else { &R6_BODY_PARTS });
		}
		if let Some(&limb) = R6_BODY_PARTS.iter().chain(&R15_BODY_PARTS).find(|&&limb| child.name == limb).filter(|_| props::is_a(child, "BasePart")) {
			self.named.entry(limb).or_insert_with(|| child.referent());
		}
	}

	/// Those among the children seen so far, each with its colour's [`body_part_index`]; none before the Humanoid.
	fn parts(&self) -> impl Iterator<Item = (Ref, usize)> + '_ {
		self.rig.into_iter().flatten().filter_map(|&limb| Some((*self.named.get(limb)?, body_part_index(limb)?)))
	}
}

/// Writes the Color of each body part that a BodyColors among `model`'s children has written once Studio has read the file: child by child,
/// so only the parts before it, if the Humanoid is before it too (Studio 0.751: opened places, imported models and SerializationService's).
/// What each held goes to `former`.
pub(super) fn write_limbs_as_read(dom: &mut WeakDom, model: Ref, former: &mut Vec<(Ref, Option<Variant>)>) {
	let Some(model) = dom.get_by_ref(model).filter(|model| props::is_a(model, "Model")) else {
		return;
	};
	let mut limbs = Limbs::default();
	let mut written: HashMap<Ref, Vec3> = HashMap::new();
	for child in model.children().iter().filter_map(|&child| dom.get_by_ref(child)) {
		if child.class == "BodyColors" {
			let colors = body_colors(child);
			written.extend(limbs.parts().map(|(part, index)| (part, colors[index])));
		}
		limbs.see(child);
	}
	for (referent, color) in written {
		if let Some(part) = dom.get_by_ref_mut(referent) {
			let [r, g, b] = (color * 255.0).round().to_array().map(|channel| channel as u8);
			former.push((referent, part.properties.insert(rbx_dom_weak::ustr("Color"), Variant::Color3uint8(Color3uint8::new(r, g, b)))));
		}
	}
}

impl Character {
	fn read(document: &Document, model: &Instance, humanoid: &Instance) -> Character {
		let rig_type = props::enum_value(humanoid, "RigType", 0);
		let mut character = Character { rig_type, shirt: None, pants: None, graphic: None, colors: HashMap::new(), textures: HashMap::new(), body_colors: None, limbs_written: document.limbs_written, meshes: HashMap::new() };
		let layer = |instance: &Instance, names: &[&str]| -> Option<Layer> {
			let image = props::content(instance, names)?;
			let tint = props::color(instance, "Color3", Vec3::ONE);
			Some(Layer { image, tint: tint.to_array() })
		};
		let limbs: &[&str] = if rig_type == 1 { &R15_BODY_PARTS } else { &R6_BODY_PARTS };
		for child in model.children().iter().filter_map(|&child| document.dom.get_by_ref(child)) {
			match child.class.as_str() {
				"Shirt" if character.shirt.is_none() => character.shirt = layer(child, &["ShirtTemplateContent", "ShirtTemplate"]),
				"Pants" if character.pants.is_none() => character.pants = layer(child, &["PantsTemplateContent", "PantsTemplate"]),
				"ShirtGraphic" if character.graphic.is_none() => character.graphic = layer(child, &["TextureContent", "Graphic"]),
				"BodyColors" if !document.limbs_written && character.body_colors.is_none() => character.body_colors = Some(body_colors(child)),
				"CharacterMesh" => {
					let body_part = props::enum_value(child, "BodyPart", 0);
					if let Some(mesh) = character_mesh_asset(child, MESH) {
						let base = character_mesh_asset(child, BASE_TEXTURE);
						let overlay = character_mesh_asset(child, OVERLAY_TEXTURE);
						character.meshes.entry(body_part).or_insert(LimbMesh { mesh, base, overlay });
					}
				}
				_ if props::class_is_a(child.class.as_str(), "BasePart") && limbs.contains(&child.name.as_str()) && !character.colors.contains_key(&child.name) => {
					character.colors.insert(child.name.clone(), props::part_color(child));
					if rig_type == 1
						&& child.class == "MeshPart"
						&& let Some(texture) = props::content(child, &["TextureContent", "TextureID"])
					{
						character.textures.insert(child.name.clone(), texture);
					}
				}
				_ => {}
			}
		}
		if let Some(body_colors) = character.body_colors {
			for (limb, color) in character.colors.iter_mut() {
				if let Some(index) = body_part_index(limb) {
					*color = body_colors[index];
				}
			}
		}
		character
	}

	/// A body part's colour as the character shows it: an R15 limb group draws in one colour, its
	/// representative's ([`Character::representative`]; a Roblox client: tcolorbare, tcolor).
	pub fn color(&self, limb: &str) -> Option<Vec3> {
		let limb = if self.rig_type == 1 { self.representative(limb).unwrap_or(limb) } else { limb };
		self.colors.get(limb).copied()
	}

	/// The R15 body part that decides what its limb group (the torso, an arm, a leg) draws: the first
	/// of the group, from the upper part down, with a TextureID, else its upper part (the first there).
	/// The group draws in its colour, with its TextureID over the clothing across every part of the
	/// group (a Roblox client, R15 rigs: ttwo, thand, tlower, tcolor, tcolorbare).
	pub fn representative(&self, limb: &str) -> Option<&'static str> {
		let group = r15_group(limb)?;
		group.iter().copied().find(|name| self.textures.contains_key(*name)).or_else(|| group.iter().copied().find(|name| self.colors.contains_key(*name)))
	}

	/// The CharacterMesh an R6 limb draws, if any.
	pub fn limb_mesh(&self, limb: &str) -> Option<&LimbMesh> {
		if self.rig_type == 1 || limb == "Head" {
			return None;
		}
		self.meshes.get(&(body_part_index(limb)? as u32))
	}

	/// The most bytes of names a body part takes over: its images' ([`Character::composite`]) and its mesh's ([`Character::limb_mesh`]).
	#[doc(hidden)]
	pub fn most_text(&self) -> u64 {
		let worn: usize = [&self.shirt, &self.pants, &self.graphic].into_iter().flatten().map(|layer| layer.image.len()).sum();
		let texture = self.textures.values().map(String::len).max().unwrap_or(0);
		let limb = |limb: &LimbMesh| limb.mesh.len() + limb.base.as_ref().map_or(0, String::len).max(limb.overlay.as_ref().map_or(0, String::len));
		(worn + texture + self.meshes.values().map(limb).max().unwrap_or(0)) as u64
	}

	/// The composited texture a body part samples, when the character wears clothing.
	pub fn composite(&self, limb: &str) -> Option<Composite> {
		let color = |name: &str| self.colors.get(name).copied().unwrap_or(Vec3::splat(163.0 / 255.0)).to_array();
		let (layout, colors, shirt, pants) = if self.rig_type == 1 {
			// the templates' arm blocks dress a shirt's arms and a pants' legs, their torso both, with
			// or without the other piece; an R15 limb's texture holds its own colour (the parts of a
			// group share it when their colours agree)
			let (shirt, pants) = (self.shirt.as_ref(), self.pants.as_ref());
			let (layout, shirt, pants) = match limb {
				"UpperTorso" | "LowerTorso" => (Layout::R15Torso, shirt, pants),
				"LeftUpperArm" | "LeftLowerArm" | "LeftHand" => (Layout::R15LeftArm, shirt, None),
				"RightUpperArm" | "RightLowerArm" | "RightHand" => (Layout::R15RightArm, shirt, None),
				"LeftUpperLeg" | "LeftLowerLeg" | "LeftFoot" => (Layout::R15LeftLeg, None, pants),
				"RightUpperLeg" | "RightLowerLeg" | "RightFoot" => (Layout::R15RightLeg, None, pants),
				_ => return None,
			};
			(layout, vec![color(self.representative(limb).unwrap_or(limb))], shirt, pants)
		} else {
			if !matches!(limb, "Torso" | "Left Arm" | "Right Arm" | "Left Leg" | "Right Leg") {
				return None;
			}
			(Layout::R6, ["Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg"].iter().map(|name| color(name)).collect(), self.shirt.as_ref(), self.pants.as_ref())
		};
		// a ShirtGraphic on the torso's front, R6's or R15's (characters: r15-graphic)
		let graphic = matches!(layout, Layout::R6 | Layout::R15Torso).then(|| self.graphic.clone()).flatten();
		// an R15 limb group's TextureID, drawn into the composite over the clothing (blurred to the
		// composite's resolution as a client shows it, even without clothing: fine, fineplain)
		let overlay = (self.rig_type == 1)
			.then(|| self.representative(limb).and_then(|name| self.textures.get(name)))
			.flatten()
			.map(|image| Layer { image: image.clone(), tint: [1.0; 3] });
		if shirt.is_none() && pants.is_none() && graphic.is_none() && overlay.is_none() {
			return None;
		}
		Some(Composite { layout, colors, pants: pants.cloned(), shirt: shirt.cloned(), graphic, overlay })
	}
}

const MESH: ContentNames = ContentNames { content: "MeshContent", legacy: "MeshId" };
const BASE_TEXTURE: ContentNames = ContentNames { content: "BaseTextureContent", legacy: "BaseTextureId" };
const OVERLAY_TEXTURE: ContentNames = ContentNames { content: "OverlayTextureContent", legacy: "OverlayTextureId" };

/// Each integer ID and Content pair shares one value (https://create.roblox.com/docs/reference/engine/classes/CharacterMesh).
pub(super) fn asset_names(name: &str) -> Option<ContentNames> {
	[MESH, BASE_TEXTURE, OVERLAY_TEXTURE].into_iter().find(|names| name == names.content || name == names.legacy)
}

/// A CharacterMesh asset: its Content property, or its int64 asset id (MeshId, BaseTextureId and OverlayTextureId are int64
/// on the class page; 0 is none).
#[doc(hidden)]
pub fn character_mesh_asset(instance: &Instance, ContentNames { content, legacy: id }: ContentNames) -> Option<String> {
	props::content(instance, &[content]).or_else(|| match instance.properties.get(&rbx_dom_weak::ustr(id))? {
		rbx_dom_weak::types::Variant::Int64(number) if *number > 0 => Some(format!("rbxassetid://{number}")),
		rbx_dom_weak::types::Variant::Int32(number) if *number > 0 => Some(format!("rbxassetid://{number}")),
		rbx_dom_weak::types::Variant::Float64(number) if *number >= 1.0 => Some(format!("rbxassetid://{}", *number as i64)),
		_ => props::content(instance, &[id]),
	})
}

/// The R15 limb group a body part belongs to, from its upper part down (the head is none).
fn r15_group(limb: &str) -> Option<&'static [&'static str]> {
	const GROUPS: [&[&str]; 5] = [
		&["UpperTorso", "LowerTorso"],
		&["LeftUpperArm", "LeftLowerArm", "LeftHand"],
		&["RightUpperArm", "RightLowerArm", "RightHand"],
		&["LeftUpperLeg", "LeftLowerLeg", "LeftFoot"],
		&["RightUpperLeg", "RightLowerLeg", "RightFoot"],
	];
	GROUPS.into_iter().find(|group| group.contains(&limb))
}

/// Characters found while extracting, by model.
#[derive(Default)]
pub struct Characters {
	models: HashMap<Ref, Option<Arc<Character>>>,
	/// The Humanoid model each instance is or is in ([`Characters::model_of`]).
	holders: HashMap<Ref, Option<Ref>>,
}

impl Characters {
	/// Whether a part belongs to a Humanoid's model ([`Characters::model_of`]).
	pub fn holds(&mut self, document: &Document, instance: &Instance) -> bool {
		self.nearest(document, instance.parent()).is_some()
	}

	/// The Humanoid model a part belongs to: the nearest ancestor Model holding a Humanoid, at any depth (the cost model's FastCluster
	/// rule).
	pub fn model_of(&mut self, document: &Document, part: Ref) -> Option<Ref> {
		self.nearest(document, document.dom.get_by_ref(part)?.parent())
	}

	/// The Humanoid model a child of `holder` is in, `holder` itself or one above it.
	pub fn model_at(&mut self, document: &Document, holder: Ref) -> Option<Ref> {
		self.nearest(document, holder)
	}

	/// The nearest Model at or above an instance that holds a Humanoid. Each instance's children are looked through once, however many
	/// parts are under it: a map can keep 170,000 parts in one Model, and the Workspace is a Model too.
	fn nearest(&mut self, document: &Document, mut current: Ref) -> Option<Ref> {
		let (mut passed, mut model) = (Vec::new(), None);
		while let Some(instance) = document.dom.get_by_ref(current) {
			if let Some(&known) = self.holders.get(&current) {
				model = known;
				break;
			}
			passed.push(current);
			if props::is_a(instance, "Model") && instance.children().iter().any(|&child| document.dom.get_by_ref(child).is_some_and(|child| child.class == "Humanoid")) {
				model = Some(current);
				break;
			}
			current = instance.parent();
		}
		self.holders.extend(passed.into_iter().map(|referent| (referent, model)));
		model
	}

	/// The character a part is a body part of (a limb of its Humanoid's rig type, a child of the
	/// Humanoid's model).
	pub fn body_part(&mut self, document: &Document, instance: &Instance) -> Option<Arc<Character>> {
		let parent = instance.parent();
		let character = self
			.models
			.entry(parent)
			.or_insert_with(|| {
				let model = document.dom.get_by_ref(parent)?;
				let humanoid = model.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).find(|child| child.class == "Humanoid")?;
				Some(Arc::new(Character::read(document, model, humanoid)))
			})
			.clone()?;
		let limbs: &[&str] = if character.rig_type == 1 { &R15_BODY_PARTS } else { &R6_BODY_PARTS };
		limbs.contains(&instance.name.as_str()).then_some(character)
	}
}

#[cfg(test)]
mod tests {
	use super::super::build::{ModelBuilder, PartSpec};
	use super::*;
	use rbx_dom_weak::InstanceBuilder;

	/// Whose character a part is, with each instance above the parts looked through once: a world of 1,000 parts has as many
	/// to look at as one of ten.
	#[test]
	fn a_models_humanoid_is_looked_for_once_however_many_parts_it_holds() {
		let mut model = ModelBuilder::new("World");
		let loose: Vec<Ref> = (0..1000).map(|_| model.part(&PartSpec::default())).collect();
		let npc = model.child(model.model, InstanceBuilder::new("Model").with_name("Npc"));
		model.child(npc, InstanceBuilder::new("Humanoid"));
		let tool = model.child(npc, InstanceBuilder::new("Model").with_name("Tool"));
		// (one that holds a Humanoid of its own, inside the other)
		let rider = model.child(tool, InstanceBuilder::new("Model").with_name("Rider"));
		model.child(rider, InstanceBuilder::new("Humanoid"));
		let mut under = |holder: Ref| {
			let part = model.part(&PartSpec::default());
			model.dom.transfer_within(part, holder);
			part
		};
		let held = [(under(npc), Some(npc)), (under(tool), Some(npc)), (under(rider), Some(rider)), (under(npc), Some(npc))];
		let on_part = (under(held[1].0), Some(npc));
		let world = model.model;
		let document = model.into_document();
		let mut characters = Characters::default();
		for (part, expected) in loose.into_iter().map(|part| (part, None)).chain(held).chain([on_part]) {
			assert_eq!(characters.model_of(&document, part), expected);
			assert_eq!(characters.holds(&document, document.dom.get_by_ref(part).unwrap()), expected.is_some());
		}
		let above_world = std::iter::successors(document.dom.get_by_ref(world), |instance| document.dom.get_by_ref(instance.parent())).count();
		assert_eq!(characters.holders.len(), above_world + 4, "the world and what is above it, the three models and the part that holds one");
	}
}
