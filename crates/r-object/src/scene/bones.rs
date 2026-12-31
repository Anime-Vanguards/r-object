//! Bones: the skeleton a skinned MeshPart deforms with (notes/mesh.md "Skinning in Studio").
//!
//! Studio deforms a MeshPart saved with `HasSkinnedMesh` (skin-pose "flag-off") with the Bones under
//! it and under the parts joined to it by a Motor6D, Weld or WeldConstraint, in either direction,
//! that share its nearest Model ancestor (skin-joints, skin-partners2). A Bone of the same name
//! under a joined part wins over the MeshPart's own ("dup-own-and-motor", "split"); among joined
//! parts a WeldConstraint's wins over a Weld's and a Weld's over a Motor6D's, in either order, and of
//! one kind the later joint's (skin-partners2; a Roblox client: kweld1/2, kwcm1/2). Bones elsewhere in
//! the model, under parts two joints away or in another Model are not used ("pose-sibling",
//! "motor-chain", "animator-no-joint", "partner-in-other-model"), nor those under a part nested in
//! the part (a client: knested, kownnested): a part's Bones are its Bone children and theirs. A Bone
//! under anything else (an Attachment, a Model) makes a Roblox client refuse the whole file ("Bones
//! must be parented to a BasePart or another Bone"), so such Bones are ignored. A Bone's world CFrame
//! is its parent's (the part's CFrame, or the parent Bone's world CFrame) times its own CFrame:
//! `Bone.Transform`, the animation offset, is not saved in files (a client composes CFrame ·
//! Transform: ktransform; recordings carry it in the Bones' motion).
//!
//! A dynamic head (a skinned mesh with FACS data) also takes its face from a FaceControls
//! ([`face_controls`]; render::skinning poses the mesh's face bones from it).

use std::collections::HashMap;
use std::sync::Arc;

use glam::Affine3A;
use rbx_dom_weak::types::Ref;

use super::load::Document;
use super::props;

/// The Bones a skinned MeshPart can use, and the face its FaceControls asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
	/// World CFrame of each Bone by name. A NUL prefix (impossible in a mesh's terminated
	/// joint names) distinguishes a MeshPart's frame for the whole bind space from a Bone's
	/// frame for one joint. Both participate in pose comparisons and prepared scene keys.
	pub bones: HashMap<Arc<str>, Affine3A, foldhash::fast::RandomState>,
	/// The part's FaceControls values in [`FACE_CONTROLS`] order ([`face_controls`]); `None` without
	/// one, or with every value 0 (the neutral face, as without one).
	pub face: Option<[f32; FACE_CONTROLS.len()]>,
}

/// FaceControls' properties in `Enum.FacsActionUnit` order, each with the code a mesh's FACS data
/// names its pose by. A Roblox client (0.747) agrees: `EditableMesh:GetFacsPose` of each unit is the
/// pose of its code's column (Studio's dynamic head, E18).
pub const FACE_CONTROLS: [(&str, &str); 50] = [
	("ChinRaiserUpperLip", "c_CRUL"),
	("ChinRaiser", "c_CR"),
	("FlatPucker", "c_FP"),
	("Funneler", "c_FN"),
	("LowerLipSuck", "c_LLS"),
	("LipPresser", "c_LP"),
	("LipsTogether", "c_LPT"),
	("MouthLeft", "c_ML"),
	("MouthRight", "c_MR"),
	("Pucker", "c_PK"),
	("UpperLipSuck", "c_ULS"),
	("LeftCheekPuff", "l_CHP"),
	("LeftDimpler", "l_DM"),
	("LeftLipCornerDown", "l_LCD"),
	("LeftLowerLipDepressor", "l_LLD"),
	("LeftLipCornerPuller", "l_LCP"),
	("LeftLipStretcher", "l_LS"),
	("LeftUpperLipRaiser", "l_ULR"),
	("RightCheekPuff", "r_CHP"),
	("RightDimpler", "r_DM"),
	("RightLipCornerDown", "r_LCD"),
	("RightLowerLipDepressor", "r_LLD"),
	("RightLipCornerPuller", "r_LCP"),
	("RightLipStretcher", "r_LS"),
	("RightUpperLipRaiser", "r_ULR"),
	("JawDrop", "c_JD"),
	("JawLeft", "c_JL"),
	("JawRight", "c_JR"),
	("Corrugator", "c_COR"),
	("LeftBrowLowerer", "l_BL"),
	("LeftOuterBrowRaiser", "l_OBR"),
	("LeftNoseWrinkler", "l_NW"),
	("LeftInnerBrowRaiser", "l_IBR"),
	("RightBrowLowerer", "r_BL"),
	("RightOuterBrowRaiser", "r_OBR"),
	("RightInnerBrowRaiser", "r_IBR"),
	("RightNoseWrinkler", "r_NW"),
	("EyesLookDown", "c_ELD"),
	("EyesLookLeft", "c_ELL"),
	("EyesLookUp", "c_ELU"),
	("EyesLookRight", "c_ELR"),
	("LeftCheekRaiser", "l_CHR"),
	("LeftEyeUpperLidRaiser", "l_EULR"),
	("LeftEyeClosed", "l_EC"),
	("RightCheekRaiser", "r_CHR"),
	("RightEyeUpperLidRaiser", "r_EULR"),
	("RightEyeClosed", "r_EC"),
	("TongueDown", "c_TD"),
	("TongueOut", "c_TO"),
	("TongueUp", "c_TU"),
];

/// The index in [`FACE_CONTROLS`] of a FACS control code.
pub fn face_control(code: &str) -> Option<usize> {
	FACE_CONTROLS.iter().position(|(_, known)| *known == code)
}

/// The face a skinned MeshPart's FaceControls asks for: its first FaceControls child's values, by
/// child order and whatever its name, each held in 0 to 1 as a client holds what a script sets. A
/// Roblox client (0.747, E18): a FaceControls named otherwise poses the face, one under the part's
/// Model or a second under the part does not; files keep no values (not serialized), so a file's
/// FaceControls is the neutral face until a playback sets them. `None` when every value is 0.
pub fn face_controls(document: &Document, part: Ref) -> Option<[f32; FACE_CONTROLS.len()]> {
	let instance = document.dom.get_by_ref(part)?;
	let face = instance.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).find(|child| child.class == "FaceControls")?;
	let values = FACE_CONTROLS.map(|(name, _)| {
		let value = props::f32(face, name, 0.0);
		if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) }
	});
	values.iter().any(|&value| value != 0.0).then_some(values)
}

/// A part joined to another: the joint's precedence (WeldConstraints over welds over Motor6Ds and
/// other joints, then document order).
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Joined {
	part: Ref,
	joint: Ref,
}

/// A joint's precedence among the parts joined to a skinned MeshPart: a WeldConstraint's Bones win
/// over a Weld's (a Roblox client, either order: kweld1, kweld2) and a Weld's over a Motor6D's
/// (skin-partners2).
fn joint_rank(class: &str) -> u8 {
	match class {
		"WeldConstraint" => 2,
		"Weld" | "ManualWeld" => 1,
		_ => 0,
	}
}

/// Joints and Bones of a document, indexed for the MeshParts that look them up.
#[derive(Default)]
pub struct Skeletons {
	/// Parts joined to each part (either side of the joint).
	joined: Option<Arc<HashMap<Ref, Vec<Joined>>>>,
	/// The Bones under each part (`None`: none).
	under: HashMap<Ref, Option<Arc<Skeleton>>>,
	/// Merged skeletons per list of sources.
	merged: HashMap<Vec<Ref>, Option<Arc<Skeleton>>>,
}

/// A document's joints as [`Skeletons`] reads them, found once for a clip's frames (scene::extract::RootReuse):
/// which parts each joins, and the joints with every instance above one. A moment that sets no joint's Part0 or
/// Part1 and moves none of those instances to another parent leaves them as they are ([`Joints::hold`]): what
/// joins what, and the joints' order (a moved instance with no joint in it does not change the order of those
/// around it).
pub struct Joints {
	#[doc(hidden)]
	pub joined: Arc<HashMap<Ref, Vec<Joined>>>,
	#[doc(hidden)]
	pub holders: std::collections::HashSet<Ref, foldhash::fast::RandomState>,
}

/// Shared by the two internal scene crates. A clip can change endpoints without
/// changing document order, even for joints initially missing an endpoint.
pub(crate) mod clip {
	use super::*;

	pub fn clip_joints(document: &Document) -> (Joints, Vec<Ref>) {
		let (joined, found) = joints(document);
		let mut holders: std::collections::HashSet<Ref, foldhash::fast::RandomState> = Default::default();
		for mut current in found.iter().copied() {
			while let Some(instance) = document.dom.get_by_ref(current) {
				if !holders.insert(current) {
					break;
				}
				current = instance.parent();
			}
		}
		(Joints { joined: Arc::new(joined), holders }, found)
	}

	pub fn retargeted_skeletons(document: &Document, order: &[Ref]) -> Skeletons {
		Skeletons { joined: Some(Arc::new(connections(document, order))), ..Default::default() }
	}
}

impl Joints {
	pub fn new(document: &Document) -> Self {
		clip::clip_joints(document).0
	}

	/// The parts joined to `part` (scene::extract::kept: what its skeleton reads).
	#[doc(hidden)]
	pub fn joined_to(&self, part: Ref) -> impl Iterator<Item = Ref> + '_ {
		self.joined.get(&part).into_iter().flatten().map(|joined| joined.part)
	}

	/// Whether the document with a moment's `changes` (scene::playback::Undo::changes) joins the parts this one
	/// found, in the same order.
	pub fn hold(&self, changes: impl Iterator<Item = super::playback::Change>) -> bool {
		changes.into_iter().all(|change| match change {
			super::playback::Change::Property(referent, name) => !(matches!(name.as_str(), "Part0" | "Part1") && self.holders.contains(&referent)),
			super::playback::Change::Parent(referent, _) => !self.holders.contains(&referent),
		})
	}
}

impl Skeletons {
	/// Skeletons reading `joints`' parts joined, found before (a document a moment changed as [`Joints::hold`] says).
	pub fn with_joints(joints: &Joints) -> Self {
		Self { joined: Some(joints.joined.clone()), ..Default::default() }
	}

	/// The skeleton of a MeshPart: explicit Bones, joined MeshPart frames and FaceControls.
	pub fn for_part(&mut self, document: &Document, part: Ref) -> Option<Arc<Skeleton>> {
		fn edit(bones: &mut Option<Arc<Skeleton>>) -> &mut Skeleton {
			Arc::make_mut(bones.get_or_insert_with(Default::default))
		}

		let joined = self.joined.get_or_insert_with(|| Arc::new(joints(document).0));
		let partners: Vec<_> = partners(document, joined, part).collect();
		let sources = std::iter::once(part).chain(partners.iter().map(|other| other.part));
		let with_bones: Vec<Ref> = sources.filter(|&source| self.bones_under(document, source).is_some()).collect();
		let mut bones = self.merge(document, with_bones);
		if let Some(face) = face_controls(document, part) {
			edit(&mut bones).face = Some(face);
		}
		part_frames(document, part, &partners, &mut String::new(), |name, world| {
			edit(&mut bones).bones.insert(Arc::from(name), world);
		});
		bones
	}

	fn merge(&mut self, document: &Document, with_bones: Vec<Ref>) -> Option<Arc<Skeleton>> {
		match with_bones.len() {
			0 => None,
			1 => self.bones_under(document, with_bones[0]),
			_ => {
				if let Some(merged) = self.merged.get(&with_bones) {
					return merged.clone();
				}
				let mut skeleton = Skeleton::default();
				for &source in &with_bones {
					if let Some(bones) = self.bones_under(document, source) {
						skeleton.bones.extend(bones.bones.iter().map(|(name, world)| (name.clone(), *world)));
					}
				}
				let merged = Some(Arc::new(skeleton));
				self.merged.insert(with_bones, merged.clone());
				merged
			}
		}
	}

	fn bones_under(&mut self, document: &Document, part: Ref) -> Option<Arc<Skeleton>> {
		self.under.entry(part).or_insert_with(|| collect(document, part).map(Arc::new)).clone()
	}
}

/// Which parts are joined to which: every JointInstance (Motor6D, Weld, ...) and WeldConstraint
/// with both parts set, in precedence order. And every joint, one with a part unset too.
fn joints(document: &Document) -> (HashMap<Ref, Vec<Joined>>, Vec<Ref>) {
	let mut found = Vec::new();
	let mut stack = vec![document.dom.root_ref()];
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else {
			continue;
		};
		if is_joint(instance) {
			found.push(referent);
		}
		stack.extend(instance.children().iter().rev().copied());
	}
	(connections(document, &found), found)
}

fn connections(document: &Document, order: &[Ref]) -> HashMap<Ref, Vec<Joined>> {
	let mut joined: HashMap<Ref, Vec<Joined>> = HashMap::new();
	for &joint in order {
		let Some(instance) = document.dom.get_by_ref(joint) else { continue };
		if let (Some(part0), Some(part1)) = (props::reference(instance, "Part0"), props::reference(instance, "Part1")) {
			joined.entry(part0).or_default().push(Joined { part: part1, joint });
			joined.entry(part1).or_default().push(Joined { part: part0, joint });
		}
	}
	// Stable within a rank: later joints win. Both extraction paths read this same order.
	for list in joined.values_mut() {
		list.sort_by_key(|entry| joint_rank(document.dom.get_by_ref(entry.joint).unwrap().class.as_str()));
	}
	joined
}

fn partners<'a>(document: &'a Document, joined: &'a HashMap<Ref, Vec<Joined>>, part: Ref) -> impl Iterator<Item = Joined> + 'a {
	let others = joined.get(&part);
	let model = others.and_then(|_| nearest_model(document, part));
	others.into_iter().flatten().copied().filter(move |other| other.part != part && nearest_model(document, other.part) == model)
}

/// A named MeshPart drives its joint (Roblox's "Skinned MeshParts are live!"). At rest
/// A * C0 = B * C1, so B * C1 * inverse(C0) carries A's bind space with B. This moves
/// the scaled joint about the pivot, even when neither part is centred there. A's own
/// joint stays fixed in A, breaking inheritance from a moving parent in the mesh.
fn part_frames(document: &Document, part: Ref, partners: &[Joined], key: &mut String, mut put: impl FnMut(&str, Affine3A)) {
	if partners.is_empty() {
		return;
	}
	let Some(own) = document.dom.get_by_ref(part) else { return };
	key.clear();
	for entry in partners {
		let Some(other) = document.dom.get_by_ref(entry.part) else { continue };
		let Some(joint) = document.dom.get_by_ref(entry.joint) else { continue };
		if other.class != "MeshPart" || !props::bool(other, "HasSkinnedMesh", false)
			|| other.name == own.name || !matches!(joint.class.as_str(), "Motor6D" | "Weld" | "ManualWeld")
			|| !props::bool(joint, "Enabled", true)
		{
			continue;
		}
		let Some(frame) = props::cframe(other, "CFrame") else { continue };
		let (here, there) = if props::reference(joint, "Part0") == Some(part) { ("C0", "C1") } else { ("C1", "C0") };
		let local = props::cframe(joint, here).unwrap_or(Affine3A::IDENTITY);
		let remote = props::cframe(joint, there).unwrap_or(Affine3A::IDENTITY);
		let world = frame * remote * local.inverse();
		if world.is_finite() {
			key.clear();
			key.push('\0');
			key.push_str(&other.name);
			put(key, world);
		}
	}
	if !key.is_empty() && let Some(frame) = props::cframe(own, "CFrame") {
		key.truncate(1);
		key.push_str(&own.name);
		put(key, frame);
	}
}

/// Whether an instance joins two parts ([`joints`]).
#[doc(hidden)]
pub fn is_joint(instance: &rbx_dom_weak::Instance) -> bool {
	props::is_a(instance, "JointInstance") || instance.class == "WeldConstraint"
}

/// The nearest Model ancestor of an instance (Workspace counts, as in Studio), `None` without one.
fn nearest_model(document: &Document, referent: Ref) -> Option<Ref> {
	let mut current = document.dom.get_by_ref(referent)?.parent();
	while let Some(instance) = document.dom.get_by_ref(current) {
		if props::is_a(instance, "Model") {
			return Some(current);
		}
		current = instance.parent();
	}
	None
}

/// Every Bone of a part with its world CFrame: its Bone children and theirs, down the chain (a client
/// uses no other: a part nested in the part brings none, knested and kownnested); the first Bone of a
/// name in depth-first order wins.
fn collect(document: &Document, part: Ref) -> Option<Skeleton> {
	let instance = document.dom.get_by_ref(part)?;
	let frame = props::cframe(instance, "CFrame")?;
	let mut skeleton = Skeleton { bones: HashMap::with_capacity_and_hasher(instance.children().len(), Default::default()), face: None };
	// each entry carries the world CFrame of the part or Bone it hangs from
	let mut stack: Vec<(Ref, Affine3A)> = instance.children().iter().rev().map(|&child| (child, frame)).collect();
	while let Some((referent, parent)) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else {
			continue;
		};
		if instance.class != "Bone" {
			continue;
		}
		let world = parent * props::cframe(instance, "CFrame").unwrap_or(Affine3A::IDENTITY);
		if !instance.name.contains('\0') && !skeleton.bones.contains_key(instance.name.as_str()) {
			skeleton.bones.insert(Arc::from(instance.name.as_str()), world);
		}
		for &child in instance.children().iter().rev() {
			stack.push((child, world));
		}
	}
	(!skeleton.bones.is_empty()).then_some(skeleton)
}

/// Fast in-place update of a skinned `MeshPart`'s `Bone` world CFrames (including joined partner
/// parts in the same nearest `Model` when all bone names across sources are unique and there is no
/// `FaceControls`). Returns `false` to fall back to `Skeletons::for_part`.
#[doc(hidden)]
pub fn update_skeleton_in_place(document: &Document, joints: &Joints, part: Ref, skeleton: &mut Skeleton) -> bool {
	thread_local! {
		static STACK: std::cell::RefCell<Vec<(Ref, Affine3A)>> = const { std::cell::RefCell::new(Vec::new()) };
		static SOURCES: std::cell::RefCell<Vec<Joined>> = const { std::cell::RefCell::new(Vec::new()) };
		static KEY: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
	}
	let expected = skeleton.bones.len();
	if expected == 0 {
		return false;
	}
	let Some(part_inst) = document.dom.get_by_ref(part) else {
		return false;
	};
	for &child in part_inst.children() {
		if document.dom.get_by_ref(child).is_some_and(|c| c.class == "FaceControls") {
			return false;
		}
	}
	SOURCES.with(|sources_cell| {
		let mut sources = sources_cell.borrow_mut();
		sources.clear();
		sources.extend(partners(document, &joints.joined, part));
		STACK.with(|cell| {
			let mut stack = cell.borrow_mut();
			let mut seen = 0usize;
			let mut missing = false;
			KEY.with_borrow_mut(|key| part_frames(document, part, &sources, key, |name, world| {
				if let Some(slot) = skeleton.bones.get_mut(name) {
					*slot = world;
					seen += 1;
				} else {
					missing = true;
				}
			}));
			if missing {
				return false;
			}
			for source in std::iter::once(part).chain(sources.iter().map(|other| other.part)) {
				let Some(instance) = document.dom.get_by_ref(source) else {
					continue;
				};
				let Some(frame) = props::cframe(instance, "CFrame") else {
					continue;
				};
				stack.clear();
				for &child in instance.children().iter().rev() {
					stack.push((child, frame));
				}
				while let Some((referent, parent)) = stack.pop() {
					let Some(inst) = document.dom.get_by_ref(referent) else {
						continue;
					};
					if inst.class != "Bone" {
						continue;
					}
					if inst.name.contains('\0') {
						return false;
					}
					seen += 1;
					if seen > expected {
						return false;
					}
					let world = parent * props::cframe(inst, "CFrame").unwrap_or(Affine3A::IDENTITY);
					let Some(slot) = skeleton.bones.get_mut(inst.name.as_str()) else {
						return false;
					};
					*slot = world;
					for &child in inst.children().iter().rev() {
						stack.push((child, world));
					}
				}
			}
			seen == expected
		})
	})
}

