//! Walks a loaded document into a [`Scene`].

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use glam::{Affine3A, Vec3};
use rayon::prelude::*;
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::{Ref, SharedString, SharedStringHash, Variant};

use super::bones::Skeletons;
use super::character::{Character, Characters};
use super::load::Document;
use super::{Decal, Environment, Geometry, Highlight, Light, LightKind, MaterialVariant, Materials, Part, Scene, SurfaceAppearance, Tiling, props};

#[doc(hidden)]
pub use r_object_scene::scene::extract::in_scene;
pub(crate) use in_scene::{material_variant_name, truss_style, uses_2022, walk_stops};
use in_scene::part_size;

#[doc(hidden)]
pub mod kept;

/// `Enum.MeshType` values
pub use r_object_scene::scene::extract::mesh_type;

/// Studio draws at most this many Highlights at once, the first in the file's order
/// (vfx-highlight-many: 300 highlighted cubes, the first 255 drawn; vfx-highlight-cap: all 40 of 40,
/// where Roblox's documentation says 31).
const MAX_HIGHLIGHTS: usize = 255;

/// `Enum.Material` values
const SMOOTH_PLASTIC: u32 = 272;
const PLASTIC: u32 = 256;
const NEON: u32 = 288;
#[doc(hidden)]
pub const GLASS: u32 = 1568;
const FORCEFIELD: u32 = 1584;

/// Whether nothing of a part is drawn while it casts ([`super::Part::shadow_only`]): one with the [`super::SHADOW_ONLY`] attribute, or one of
/// Material ForceField whose Transparency is NaN. In Studio such a part shows nothing and its shadow is an opaque part's (board
/// tricks/caster-forcefield-t-nan, two Edit takes), where a part of another Material shows as at 0 (`props::transparency`).
/// Not measured: whether its Decals and Textures show.
fn shadow_only(instance: &Instance) -> bool {
	props::attribute_flag(instance, super::SHADOW_ONLY)
		|| (props::enum_value(instance, "Material", 256) == FORCEFIELD && props::f32(instance, "Transparency", 0.0).is_nan())
}

/// What marks a layered clothing item's warning in the walk, until [`noted`] sums them up.
const UNFITTED: &str = " (layered clothing item, unfitted)";
/// The warning of a place without a MaterialService.
const NO_MATERIAL_SERVICE: &str = "the place has no MaterialService: its parts draw with the pre-2022 materials, as Roblox loads such a file (a MaterialService with Use2022Materials on draws the 2022 ones)";

pub fn extract(document: &Document) -> Scene {
	noted(document, extract_roots(document, &document.held_roots()))
}

/// A scene of the whole document with what reading its file left out ([`Document::notes`]) ahead of
/// its own warnings: the scene is drawn without those values. A place's StarterGui ScreenGuis join its
/// GUIs, after its own, as a client's PlayerGui holds them once its character spawns.
fn noted(document: &Document, mut scene: Scene) -> Scene {
	super::terrain::add(document, &mut scene);
	scene.warnings.splice(0..0, document.notes.iter().cloned());
	// the layered clothing items, in one line
	let mut unfitted = Vec::new();
	scene.warnings.retain(|warning| match warning.strip_suffix(UNFITTED) {
		Some(item) => {
			unfitted.push(item.to_string());
			false
		}
		None => true,
	});
	if let Some(first) = unfitted.first() {
		scene.warnings.push(unfitted_warning(first, unfitted.len()));
	}
	add_starter_guis(document, &mut scene);
	finish_name_tags(document, &mut scene, || Arc::new(super::guis::occluders(document, &document.held_roots())));
	scene
}

/// The warning of a scene's `count` layered clothing items, `first` the first of them.
fn unfitted_warning(first: &str, count: usize) -> String {
	let (what, them, they) = match count {
		1 => (format!("{first}: layered clothing"), "it", "it"),
		count => (format!("{count} layered clothing items ({first} and {} more)", count - 1), "them", "they"),
	};
	format!("{what} not fitted to the body as Roblox fits it: r-object draws {them} as made, so {they} may hide inside the body or stand off it")
}

/// Adds a place's screens outside the Workspace walk.
fn add_starter_guis(document: &Document, scene: &mut Scene) {
	for referent in document.starter_guis().iter().copied().chain(document.recorded_screens()) {
		if let Some(instance) = document.dom.get_by_ref(referent)
			&& instance.class == "ScreenGui"
			&& let Some(gui) = super::guis::read(document, referent, instance, &mut scene.warnings, &mut scene.skipped_guis)
		{
			scene.guis.push(gui);
		}
	}
}

/// Gives `scene`'s name tags what can hide one: the parts a ray hits, read once for all of them (`occluders`); and whom
/// they are drawn for: the local player a recording names, its character as the document holds it at this moment.
fn finish_name_tags(document: &Document, scene: &mut Scene, occluders: impl FnOnce() -> Arc<Vec<super::guis::Occluder>>) {
	if !scene.guis.iter().any(|gui| matches!(gui.kind, super::guis::GuiKind::NameTag(_))) {
		return;
	}
	let occluders = occluders();
	let viewer = super::guis::viewer(document).map(Arc::new);
	for gui in &mut scene.guis {
		super::guis::tag_team(document, gui, &mut scene.warnings);
		if let super::guis::GuiKind::NameTag(tag) = &mut gui.kind {
			tag.occluders = occluders.clone();
			tag.viewer = viewer.clone();
		}
	}
}

/// What a walk through one of the document's roots adds to a scene ([`extract_reusing`]): its
/// entries in the scene's lists in walk order, its drawn parts' indices (from the root's first part)
/// and the Highlights and invisible Glass met on the way.
#[derive(Clone)]
struct Piece {
	parts: Vec<Arc<Part>>,
	lights: Vec<Light>,
	beams: Vec<super::beams::Beam>,
	particles: Vec<super::particles::ParticleEmitter>,
	trails: Vec<super::trails::Trail>,
	guis: Vec<super::guis::Gui>,
	skipped_guis: Vec<super::guis::SkippedGui>,
	variants: Vec<MaterialVariant>,
	warnings: Vec<String>,
	part_indices: Vec<(Ref, usize)>,
	invisible_glass: Vec<(Ref, Part)>,
	/// each with whether it is Enabled
	highlights: Vec<(Ref, bool)>,
	/// Where the stretch stood, when the moment moved what held it ([`Standing::place`])
	place: Option<u64>,
	/// The document's wind as the stretch was read, for one with something it blows on ([`super::particles::feels_wind`]): a Workspace a
	/// playback sets it on needn't be above the stretch
	wind: Option<Vec3>,
	/// The place's materials as the stretch was read ([`RootReuse::materials`]), for one with a GUI that holds a ViewportFrame: such a
	/// frame's world has its own copy of them
	materials: Option<Arc<Materials>>,
}

/// A stretch of a walk ([`RootReuse`]): one instance alone (a touched root's or container's own step,
/// its children following as stretches of their own), or a whole subtree, its entries kept while
/// nothing in it changes when `kept`.
#[derive(Clone, Copy, Debug)]
enum Unit {
	One(Ref),
	Tree { root: Ref, kept: bool },
}

/// What a moment's state changed inside a stretch: each property (with the value it then holds) and
/// each parent, in the order the state changed them ([`playback::Undo::changes`]). Two moments with
/// the same changes inside a stretch read the same instances there.
type Signature = Vec<(Ref, rbx_dom_weak::Ustr, Option<rbx_dom_weak::types::Variant>)>;

type FastMap<K, V> = std::collections::HashMap<K, V, foldhash::fast::RandomState>;
type FastSet<K> = std::collections::HashSet<K, foldhash::fast::RandomState>;

/// Compact cached extraction for a single self-contained leaf `BasePart` (no child parts, GUIs,
/// effects, bones or Highlights) inside a dirty subtree.
#[derive(Clone)]
struct LeafPiece {
	part: Option<Arc<Part>>,
	invisible_glass: Option<Part>,
	lights: Vec<Light>,
	warnings: Vec<String>,
}

struct FrameChanges {
	units: FastMap<usize, Signature>,
	leaves: FastMap<Ref, Signature>,
	/// Containers whose Name or Parent changed this frame (invalidates cached ancestor paths).
	dirty_ancestors: FastSet<Ref>,
	/// The moment reparents something.
	reparented: bool,
	/// Parents that gained or lost a Humanoid this frame.
	extra_humanoid_parents: FastSet<Ref>,
	/// Leaf parts that had a child reparented into them this frame (must walk children normally).
	non_leaf: FastSet<Ref>,
	/// Whether the moment joins the parts the base document joins ([`super::bones::Joints::hold`])
	joints_hold: bool,
	/// Kept stretches that read an instance another one draws at this moment, by a reference the moment sets too (the file's index knows only
	/// the first ends of a joint): walked anew, and that walk not kept.
	apart: FastSet<usize>,
}

/// A stretch of the walk of a moment that moved instances, where it stands then ([`RootReuse::standing`]).
struct Standing {
	/// Its index in [`Stretches::units`]; none for what the moment moved out of a stretch, or from where no walk goes
	/// (a place's ReplicatedStorage), to under an instance walked alone
	index: Option<usize>,
	unit: Unit,
	/// Whether its entries can be kept: no character's limb now, and nothing in [`FrameChanges::apart`].
	keeps: bool,
	/// Where it stands ([`Places`]), when what holds it or something above that moved; without one what holds it is as the file has it
	place: Option<u64>,
}

/// The places that what moved holds stretches in, a number each: a stretch's entries' paths go by the names above it, and whether a GUI in it
/// is drawn by what the instances above it are. (A PlayerGui can leave a path to a Folder or a StarterGui of its name.) A place is its holder's
/// name in the place that is in, so however deep it is, it holds and compares one level. The same number is always the same instances with
/// the same names; a place that comes back after another may get a new one.
#[derive(Clone, Default)]
struct Places {
	/// Each holder's place as it last was
	last: FastMap<Ref, Level>,
	/// How many numbers are given
	given: u64,
}

#[derive(Clone)]
struct Level {
	parent: Ref,
	/// The parent's own place, none for one that is as the file has it
	above: Option<u64>,
	name: String,
	place: u64,
}

impl Places {
	/// The place that `holder` holds, itself in the place `above`; none while neither it nor anything above it moved.
	fn under(&mut self, changes: &FrameChanges, holder: &rbx_dom_weak::Instance, above: Option<u64>) -> Option<u64> {
		if above.is_none() && !changes.dirty_ancestors.contains(&holder.referent()) {
			return None;
		}
		if let Some(last) = self.last.get(&holder.referent())
			&& (last.parent, last.above) == (holder.parent(), above)
			&& last.name == holder.name
		{
			return Some(last.place);
		}
		self.given += 1;
		self.last.insert(holder.referent(), Level { parent: holder.parent(), above, name: holder.name.clone(), place: self.given });
		Some(self.given)
	}

	/// [`Self::under`] of `holder` and what is above it, each instance looked at once a moment (`known`).
	fn held_by(&mut self, document: &Document, changes: &FrameChanges, holder: Ref, known: &mut FastMap<Ref, Option<u64>>) -> Option<u64> {
		let (mut path, mut current, mut place) = (Vec::new(), holder, None);
		while let Some(instance) = document.dom.get_by_ref(current) {
			if let Some(&found) = known.get(&current) {
				place = found;
				break;
			}
			path.push(instance);
			current = instance.parent();
		}
		for instance in path.into_iter().rev() {
			place = self.under(changes, instance, place);
			known.insert(instance.referent(), place);
		}
		place
	}
}

/// What a switch that reuses work between frames is set to ([`scene_reuse`], and a clip's frames, video.rs).
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reuse {
	On,
	Off,
	Check,
}

/// Whether the frames of a clip or a costed timeline reuse the extraction of the roots their playback never changes
/// (`R_OBJECT_SCENE_REUSE`: `off`, or `check`: compare every frame's scene with its whole extraction).
#[doc(hidden)]
pub fn scene_reuse() -> Reuse {
	static REUSE: std::sync::OnceLock<Reuse> = std::sync::OnceLock::new();
	*REUSE.get_or_init(|| match std::env::var("R_OBJECT_SCENE_REUSE").as_deref() {
		Ok("off") => Reuse::Off,
		Ok("check") => Reuse::Check,
		_ => Reuse::On,
	})
}

/// A clip's document's walk cut into stretches, the entries of those that read only their own
/// instances as last walked, and what the moment's state had changed in them then
/// ([`extract_reusing`]). A clone goes on from what is kept so far, for a document that is a copy of this one's
/// ([`Document::copy`]: the same referents); the stretches and the parts are shared.
#[derive(Clone)]
pub struct RootReuse {
	stretches: Arc<Stretches>,
	pieces: Vec<Option<(Signature, Piece)>>,
	/// Eligible self-contained leaf `BasePart`s inside dirty subtrees, cached by `(parent, sig)`.
	leaf_parts: FastMap<Ref, Option<(Ref, Signature, LeafPiece)>>,
	/// The MaterialService's materials at the last moment, the same `Arc` for as long as they stay the same
	materials: Arc<Materials>,
	places: Places,
}

/// What of a [`RootReuse`] no moment changes
struct Stretches {
	units: Vec<Unit>,
	/// The kept stretch each instance is in
	unit_of: FastMap<Ref, usize>,
	/// Maps each leaf `BasePart` and its descendants to that leaf `BasePart`'s referent.
	leaf_of: FastMap<Ref, Ref>,
	/// Parents that hold a `Humanoid` child in the base document (parts under them are limbs).
	humanoid_parents: FastSet<Ref>,
	/// Each of `units` by its instance
	unit_at: FastMap<Ref, usize>,
	/// The references of the base document (what names, what it names, whether it is a joint's) whose ends have other touched instances
	/// nearest above them, by those two: what is moved, one of them or something above it, can part them.
	parting: FastMap<Ref, Vec<(Ref, Ref, bool)>>,
	/// The touched instances under each touched one, next below it, that have any of `parting` at or under them
	parting_under: FastMap<Ref, Vec<Ref>>,
	/// The base document's joints, for the skinned parts of moments that change none
	joints: super::bones::Joints,
	/// Joints in document order, including ones whose first endpoint arrives during playback.
	joint_order: Vec<Ref>,
}

impl RootReuse {
	/// Keep self-contained roots unless a playback touches an ancestor (`touched`: `Resolved::touched`).
	/// Inside a touched root or a folder with external references, keep self-contained Models
	/// and parts (except character limbs, which read their model's Humanoid, clothing and body
	/// colours). A self-contained root that is such a limb, an accessory or the Humanoid, or that goes by the pivot
	/// or the parts of a model the playback can move ([`placed_from_elsewhere`]), is walked in every frame too. A kept stretch is walked again only at
	/// a moment whose state changes something in it otherwise than at its last walk ([`Signature`]): a
	/// cutscene's map, its grass and its parts at rest are walked once, its animated pieces every frame.
	/// A walk through one reads its own instances, and of what is outside them what its [`Piece`] says it was read with: what held it, its
	/// wind and its ViewportFrames' materials. At a moment that moved instances the stretches are walked where they stand then
	/// ([`RootReuse::standing`]).
	pub fn new(document: &Document, touched: &[Ref]) -> Self {
		let touched_set: FastSet<Ref> = touched.iter().copied().collect();
		// every touched instance and its ancestors: what a moment changes something at or under
		let mut dirty: FastSet<Ref> = Default::default();
		for &referent in touched {
			let mut current = referent;
			while document.dom.get_by_ref(current).is_some() && dirty.insert(current) {
				current = document.dom.get_by_ref(current).map(|instance| instance.parent()).unwrap_or_else(Ref::none);
			}
		}
		// Index incoming references and Humanoid parents once before splitting, also where nothing
		// that is drawn moves: a joint can be under an undrawn Camera.
		let mut named_by: FastMap<Ref, Vec<Ref>> = Default::default();
		let mut humanoid_parents: FastSet<Ref> = Default::default();
		let any_dirty_root = document.roots.iter().any(|root| dirty.contains(root));
		let mut parting: FastMap<Ref, Vec<(Ref, Ref, bool)>> = Default::default();
		let mut parting_under: FastMap<Ref, Vec<Ref>> = Default::default();
		// the nearest touched instance at or above each that has one (a parent comes before its children here)
		let mut under: FastMap<Ref, Ref> = Default::default();
		for instance in document.dom.descendants() {
			let referent = instance.referent();
			if instance.class == "Humanoid" {
				humanoid_parents.insert(instance.parent());
			}
			if let Some(nearest) = if touched_set.contains(&referent) { Some(referent) } else { under.get(&instance.parent()).copied() } {
				under.insert(referent, nearest);
			}
			for value in instance.properties.values() {
				if let Variant::Ref(target) = value && target.is_some() {
					named_by.entry(*target).or_default().push(referent);
				}
			}
		}
		for (&target, sources) in &named_by {
			for &source in sources.iter().filter(|&&source| under.get(&source) != under.get(&target)) {
				let joint = document.dom.get_by_ref(source).is_some_and(super::bones::is_joint);
				for &touched in [source, target].iter().filter_map(|end| under.get(end)) {
					parting.entry(touched).or_default().push((source, target, joint));
				}
			}
		}
		let mut linked: FastSet<Ref> = Default::default();
		for &touched in parting.keys() {
			let mut below = touched;
			while linked.insert(below)
				&& let Some(&above) = document.dom.get_by_ref(below).and_then(|instance| under.get(&instance.parent()))
			{
				parting_under.entry(above).or_default().push(below);
				below = above;
			}
		}
		let mut units = Vec::new();
		let mut any_above = false;
		let mut placed: FastMap<Ref, Placed> = Default::default();
		for &root in &document.roots {
			// a touched instance above the root (a Workspace's property): walked every time
			let mut above = false;
			let mut current = document.dom.get_by_ref(root).map(|instance| instance.parent()).unwrap_or_else(Ref::none);
			while let Some(instance) = document.dom.get_by_ref(current) {
				above |= touched_set.contains(&current);
				current = instance.parent();
			}
			any_above |= above;
			let touched_root = dirty.contains(&root);
			// (a Humanoid's name is over the Head beside it)
			let beside = || document.dom.get_by_ref(root).is_some_and(|instance| humanoid_parents.contains(&instance.parent()) && ["BasePart", "Accoutrement", "Humanoid"].iter().any(|class| props::is_a(instance, class)));
			let contained = !above && !touched_root && self_contained(document, root, &named_by);
			let kept = contained && !beside() && !placed_from_elsewhere(document, root, &touched_set, &dirty, &mut placed);
			// A single joined part need not cost the other Models in its folder their cached pieces.
			if touched_root || (!above && !contained && document.dom.get_by_ref(root).is_some_and(|instance| instance.class == "Folder")) {
				expand(document, root, &dirty, &named_by, &humanoid_parents, above, &mut units);
			} else {
				units.push(Unit::Tree { root, kept });
			}
		}
		let mut unit_of: FastMap<Ref, usize> = Default::default();
		let mut unit_at: FastMap<Ref, usize> = Default::default();
		for (index, unit) in units.iter().enumerate() {
			let (Unit::One(at) | Unit::Tree { root: at, .. }) = *unit;
			unit_at.insert(at, index);
			if let Unit::Tree { root, kept: true } = *unit {
				unit_of.extend(walk_all(document, root).into_iter().map(|referent| (referent, index)));
			}
		}
		let mut leaf_parts: FastMap<Ref, Option<(Ref, Signature, LeafPiece)>> = Default::default();
		let mut leaf_of: FastMap<Ref, Ref> = Default::default();
		let has_uncached_tree = units.iter().any(|unit| matches!(unit, Unit::Tree { kept: false, .. }));
		if any_dirty_root && !any_above && has_uncached_tree {
			for instance in document.dom.descendants() {
				let referent = instance.referent();
				if unit_of.contains_key(&referent) {
					continue;
				}
				let class = instance.class.as_str();
				if !props::class_is_a(class, "BasePart") || class == "Terrain" || props::bool(instance, "HasSkinnedMesh", false) {
					continue;
				}
				if let Some(inside) = leaf_part_members(document, referent, &named_by) {
					leaf_parts.insert(referent, None);
					for member in inside {
						leaf_of.insert(member, referent);
					}
				}
			}
		}
		let pieces = vec![None; units.len()];
		let (joints, joint_order) = r_object_scene::scene::extract::clip_joints(document);
		Self { stretches: Arc::new(Stretches { units, unit_of, leaf_of, humanoid_parents, unit_at, parting, parting_under, joints, joint_order }), pieces, leaf_parts, materials: Arc::default(), places: Places::default() }
	}

	/// The base document's joints ([`super::bones::Joints`]).
	#[doc(hidden)]
	pub fn joints(&self) -> &super::bones::Joints {
		&self.stretches.joints
	}

	/// What `undo`'s moment changed in each kept stretch and leaf part: in the one that draws the instance at that
	/// moment ([`RootReuse::drawn`]). A changed parent counts in the instance's own stretch and in those that draw its
	/// old parent and its new one.
	fn changes(&self, document: &Document, undo: &super::playback::Undo) -> FrameChanges {
		let mut out = FrameChanges {
			units: Default::default(),
			leaves: Default::default(),
			dirty_ancestors: Default::default(),
			extra_humanoid_parents: Default::default(),
			non_leaf: Default::default(),
			reparented: false,
			joints_hold: self.stretches.joints.hold(undo.changes()),
			apart: Default::default(),
		};
		let mut characters = Characters::default();
		let mut known: FastMap<Ref, Option<usize>> = Default::default();
		let (mut asked, mut stack): (FastSet<Ref>, Vec<Ref>) = Default::default();
		out.reparented = undo.changes().any(|change| matches!(change, super::playback::Change::Parent(..)));
		for change in undo.changes() {
			match change {
				super::playback::Change::Property(referent, name) => {
					let value = document.dom.get_by_ref(referent).and_then(|instance| instance.properties.get(&name));
					if let Some(unit) = self.drawn(document, referent, out.reparented, &mut known).filter(|&unit| self.is_kept(unit)) {
						out.units.entry(unit).or_default().push((referent, name, value.cloned()));
					}
					// (what it names may be in another stretch, and move with that)
					if let Some(&rbx_dom_weak::types::Variant::Ref(target)) = value
						&& target.is_some()
					{
						let joint = document.dom.get_by_ref(referent).is_some_and(super::bones::is_joint);
						self.part(document, (referent, target, joint), out.reparented, &mut known, &mut out.apart);
					}
					if let Some(&leaf) = self.stretches.leaf_of.get(&referent)
						&& document.dom.get_by_ref(leaf).is_some_and(|instance| instance.parent().is_some())
					{
						let instance = document.dom.get_by_ref(referent);
						let value = instance.and_then(|instance| instance.properties.get(&name).cloned());
						out.leaves.entry(leaf).or_default().push((referent, name, value));
						// (an attachment that shows itself at this moment draws a sphere of its own)
						if instance.is_some_and(super::adornments::is_visible_attachment) {
							out.non_leaf.insert(leaf);
						}
					}
					if name == "Name" {
						out.dirty_ancestors.insert(referent);
					}
				}
				super::playback::Change::Parent(referent, old) => {
					let new = document.dom.get_by_ref(referent).map(|instance| instance.parent()).unwrap_or_else(Ref::none);
					let own = self.stretches.unit_of.get(&referent).copied();
					let mut within = [own, self.drawn(document, old, true, &mut known), self.drawn(document, new, true, &mut known)].map(|unit| unit.filter(|&unit| self.is_kept(unit)));
					for at in 1..within.len() {
						if within[..at].contains(&within[at]) {
							within[at] = None;
						}
					}
					for unit in within.into_iter().flatten() {
						out.units.entry(unit).or_default().push((referent, rbx_dom_weak::ustr("\0Parent"), Some(rbx_dom_weak::types::Variant::Ref(new))));
					}
					// (each reference under what moved once a moment, however many instances above it moved too)
					stack.extend((!self.stretches.parting.is_empty()).then_some(referent));
					while let Some(at) = stack.pop() {
						if asked.insert(at) {
							for &reference in self.stretches.parting.get(&at).into_iter().flatten() {
								self.part(document, reference, true, &mut known, &mut out.apart);
							}
							stack.extend(self.stretches.parting_under.get(&at).into_iter().flatten());
						}
					}
					// (a leaf part too: another part may be in it now)
					out.dirty_ancestors.insert(referent);
					if document.dom.get_by_ref(referent).is_some_and(|instance| instance.class == "Humanoid") {
						out.extra_humanoid_parents.insert(old);
						out.extra_humanoid_parents.insert(new);
					}
					// Everything under a Model is in a character or not with its Humanoid ([`Part::in_character`]), and what moves
					// into or out of a character's Model, in a Folder say, is then too: the stretches there are other ones.
					let humanoid = document.dom.get_by_ref(referent).is_some_and(|instance| instance.class == "Humanoid");
					let turned: &[Ref] = if humanoid {
						&[old, new]
					} else if !self.stretches.unit_of.contains_key(&referent) && characters.model_at(document, old).is_some() != characters.model_at(document, new).is_some() {
						&[referent]
					} else {
						&[]
					};
					for &top in turned.iter().filter(|&&top| !humanoid || document.dom.get_by_ref(top).is_some_and(|holder| props::is_a(holder, "Model"))) {
						out.dirty_ancestors.insert(top);
						let mut met: FastSet<usize> = Default::default();
						for unit in walk_all(document, top).into_iter().filter_map(|inside| self.stretches.unit_of.get(&inside).copied()) {
							if met.insert(unit) {
								out.units.entry(unit).or_default().push((referent, rbx_dom_weak::ustr("\0Parent"), Some(rbx_dom_weak::types::Variant::Ref(new))));
							}
						}
					}
					// Any child reparented out of or into a leaf part invalidates that leaf; a new
					// child arriving inside a leaf also forces walking its children on this frame.
					if let Some(&leaf) = self.stretches.leaf_of.get(&old)
						&& leaf != referent
					{
						let entry = (referent, rbx_dom_weak::ustr("\0Parent"), Some(rbx_dom_weak::types::Variant::Ref(new)));
						out.leaves.entry(leaf).or_default().push(entry);
					}
					if let Some(&leaf) = self.stretches.leaf_of.get(&new)
						&& leaf != referent
					{
						out.non_leaf.insert(leaf);
						let entry = (referent, rbx_dom_weak::ustr("\0Parent"), Some(rbx_dom_weak::types::Variant::Ref(new)));
						out.leaves.entry(leaf).or_default().push(entry);
					}
				}
			}
		}
		out
	}

	/// The stretch that draws `referent`, a whole subtree's: the file's and, at a moment that moved instances (`moved`), the
	/// outermost of those at or above it now, whose walk goes through the others too. `known`: this by the instance.
	fn drawn(&self, document: &Document, referent: Ref, moved: bool, known: &mut FastMap<Ref, Option<usize>>) -> Option<usize> {
		if !moved {
			return self.stretches.unit_of.get(&referent).copied();
		}
		let (mut path, mut current, mut drawn) = (Vec::new(), referent, None);
		while let Some(instance) = document.dom.get_by_ref(current) {
			if let Some(&found) = known.get(&current) {
				drawn = found;
				break;
			}
			path.push(current);
			current = instance.parent();
		}
		for &at in path.iter().rev() {
			drawn = drawn.or_else(|| self.stretches.unit_at.get(&at).copied().filter(|&unit| matches!(self.stretches.units[unit], Unit::Tree { .. })));
			known.insert(at, drawn);
		}
		drawn
	}

	fn is_kept(&self, unit: usize) -> bool {
		matches!(self.stretches.units[unit], Unit::Tree { kept: true, .. })
	}

	/// Adds to `apart` the kept stretches that a reference's other end isn't drawn by: what names reads what it names, and the parts a joint
	/// joins read each other ([`Skeletons`]).
	fn part(&self, document: &Document, (names, named, joint): (Ref, Ref, bool), moved: bool, known: &mut FastMap<Ref, Option<usize>>, apart: &mut FastSet<usize>) {
		let (reads, read) = (self.drawn(document, names, moved, known), self.drawn(document, named, moved, known));
		if reads != read {
			apart.extend([reads, read.filter(|_| joint)].into_iter().flatten().filter(|&unit| self.is_kept(unit)));
		}
	}

	/// The walk of a moment that moved instances, cut where the file's is: the stretches where they stand at that moment, in
	/// the whole walk's order, those out of the world and those another one walks through left out, and what the
	/// moment moved out of a stretch, or into the world, as stretches of their own.
	fn standing(&mut self, document: &Document, changes: &FrameChanges) -> Vec<Standing> {
		let Self { stretches, places, .. } = self;
		let mut found = Vec::with_capacity(stretches.units.len());
		// each with what its parent is: whether it holds a Humanoid, and the place it holds
		#[derive(Clone, Copy)]
		struct Holder {
			humanoid: bool,
			place: Option<u64>,
		}
		let mut stack: Vec<(Ref, Holder)> = Vec::new();
		// (a place's roots are mostly children of one)
		let (mut holders, mut known): (FastMap<Ref, Holder>, FastMap<Ref, Option<u64>>) = Default::default();
		for root in document.held_roots().into_iter().rev() {
			let parent = document.dom.get_by_ref(root).map_or_else(Ref::none, |instance| instance.parent());
			let holder = *holders.entry(parent).or_insert_with(|| Holder { humanoid: holds_humanoid(document, parent), place: places.held_by(document, changes, parent, &mut known) });
			stack.push((root, holder));
		}
		while let Some((referent, holder)) = stack.pop() {
			let Some(instance) = document.dom.get_by_ref(referent) else {
				continue;
			};
			let index = stretches.unit_at.get(&referent).copied();
			let unit = index.map_or(Unit::Tree { root: referent, kept: false }, |index| stretches.units[index]);
			if let Unit::One(_) = unit {
				let own = Holder { humanoid: holds_humanoid(document, referent), place: places.under(changes, instance, holder.place) };
				stack.extend(instance.children().iter().rev().map(|&child| (child, own)));
			}
			found.push(Standing { index, unit, keeps: !holder.humanoid && index.is_some_and(|index| !changes.apart.contains(&index)), place: holder.place });
		}
		found
	}

	/// How many stretches of the walk are kept.
	pub fn count(&self) -> usize {
		self.stretches.units.iter().filter(|unit| matches!(unit, Unit::Tree { kept: true, .. })).count()
	}
}

/// Whether `parent` holds a Humanoid: a part in it is a character's limb.
fn holds_humanoid(document: &Document, parent: Ref) -> bool {
	document.dom.get_by_ref(parent).is_some_and(|parent| parent.children().iter().any(|&child| document.dom.get_by_ref(child).is_some_and(|child| child.class == "Humanoid")))
}

/// What of a model above a root ([`placed_from_elsewhere`]) the touched instances can change.
#[derive(Clone, Copy)]
struct Placed {
	/// Its pivot ([`super::beams::model_pivot`])
	pivot: bool,
	/// That or its parts: a BillboardGui in it is over their box, a ForceField round its torso
	parts: bool,
}

/// Whether what `root` draws goes by a model above it that something touched can move without being above the root itself (`placed`: by
/// the model): an attachment outside any part is where the nearest model's pivot has it, and that is its PrimaryPart's, or without one
/// and without a pivot of its own its parts' ([`super::beams::parent_frame`]).
fn placed_from_elsewhere(document: &Document, root: Ref, touched: &FastSet<Ref>, dirty: &FastSet<Ref>, placed: &mut FastMap<Ref, Placed>) -> bool {
	let Some(instance) = document.dom.get_by_ref(root) else {
		return false;
	};
	let mut current = instance;
	while !props::is_a(current, "BasePart") && !props::is_a(current, "Model") {
		let Some(holder) = document.dom.get_by_ref(current.parent()) else {
			return false;
		};
		current = holder;
	}
	if current.referent() == root || !props::is_a(current, "Model") {
		return false;
	}
	let model = current.referent();
	let of = *placed.entry(model).or_insert_with(|| {
		let primary = props::reference(current, "PrimaryPart").filter(|&part| super::beams::primary_part(document, part).is_some());
		let pivot = !props::is_a(current, "WorldRoot") && match primary {
			// (what moves something moves what is under it)
			Some(part) => std::iter::successors(document.dom.get_by_ref(part), |instance| document.dom.get_by_ref(instance.parent())).any(|instance| touched.contains(&instance.referent())),
			None => dirty.contains(&model) && props::cframe(current, "WorldPivotData").is_none(),
		};
		Placed { pivot, parts: pivot || dirty.contains(&model) }
	});
	if matches!(instance.class.as_str(), "BillboardGui" | "ForceField") { of.parts } else { of.pivot }
}

/// Returns all referents at and under `root` if `root` is a self-contained leaf `BasePart` whose
/// descendants trigger nothing in [`walk_one`] (only part-local visuals/lights/attachments), else None.
fn leaf_part_members(document: &Document, root: Ref, named_by: &FastMap<Ref, Vec<Ref>>) -> Option<Vec<Ref>> {
	let mut members = Vec::new();
	let mut stack = vec![root];
	while let Some(current) = stack.pop() {
		let instance = document.dom.get_by_ref(current)?;
		if current != root && (kept::slot_can_emit(document, instance) || instance.class == "Bone" || instance.class == "Attachment" && instance.parent() != root) {
			return None;
		}
		members.push(current);
		stack.extend_from_slice(instance.children());
	}
	let inside: FastSet<Ref> = members.iter().copied().collect();
	let outward = members.iter().filter_map(|&referent| document.dom.get_by_ref(referent)).any(|instance| {
		instance.properties.values().any(|value| matches!(value, rbx_dom_weak::types::Variant::Ref(target) if target.is_some() && !inside.contains(target)))
	});
	if outward {
		return None;
	}
	let inward = members.iter().any(|referent| named_by.get(referent).is_some_and(|sources| sources.iter().any(|source| !inside.contains(source))));
	if inward {
		return None;
	}
	Some(members)
}

/// Whether `referent` has any `BasePart` descendant below it (e.g. a ground part holding a Folder of
/// thousands of grass parts).
fn has_child_parts(document: &Document, referent: Ref) -> bool {
	let Some(root) = document.dom.get_by_ref(referent) else {
		return false;
	};
	let mut stack: Vec<Ref> = root.children().to_vec();
	while let Some(current) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(current) else {
			continue;
		};
		if props::class_is_a(instance.class.as_str(), "BasePart") {
			return true;
		}
		stack.extend_from_slice(instance.children());
	}
	false
}

/// The stretches of the walk under a root that cannot be kept whole ([`RootReuse::new`]).
fn expand(document: &Document, root: Ref, dirty: &FastSet<Ref>, named_by: &FastMap<Ref, Vec<Ref>>, humanoid_parents: &FastSet<Ref>, above: bool, units: &mut Vec<Unit>) {
	let mut stack = vec![root];
	while let Some(referent) = stack.pop() {
		if let Some(children) = expand_one(document, referent, dirty, named_by, humanoid_parents, above, units) {
			stack.extend(children.iter().rev());
		}
	}
}

/// The stretch at `referent`, and what it holds when that has stretches of its own.
fn expand_one<'a>(document: &'a Document, referent: Ref, dirty: &FastSet<Ref>, named_by: &FastMap<Ref, Vec<Ref>>, humanoid_parents: &FastSet<Ref>, above: bool, units: &mut Vec<Unit>) -> Option<&'a [Ref]> {
	let instance = document.dom.get_by_ref(referent)?;
	let class = instance.class.as_str();
	// a part that is no character's limb (its look reads its model's Humanoid, clothing and body
	// colours: scene::character): kept, touched or not (a part's children draw with it); except a
	// dirty container BasePart holding other BaseParts (e.g. a ground part holding thousands of
	// animated grass parts), whose leaf children are cached individually instead.
	let part = props::class_is_a(class, "BasePart");
	if part {
		let limb = humanoid_parents.contains(&instance.parent());
		let container_dirty = dirty.contains(&referent) && has_child_parts(document, referent);
		units.push(Unit::Tree { root: referent, kept: !above && !container_dirty && !limb && self_contained(document, referent, named_by) });
		return None;
	}
	if !dirty.contains(&referent) {
		if class == "Model" {
			units.push(Unit::Tree { root: referent, kept: !above && self_contained(document, referent, named_by) });
			return None;
		}
		if class != "Folder" {
			units.push(Unit::Tree { root: referent, kept: false });
			return None;
		}
	} else if walk_stops(document, referent, class) {
		units.push(Unit::Tree { root: referent, kept: false });
		return None;
	}
	units.push(Unit::One(referent));
	Some(instance.children())
}

/// Whether references stay inside this tree in both directions.
fn self_contained(document: &Document, root: Ref, named_by: &FastMap<Ref, Vec<Ref>>) -> bool {
	let inside: FastSet<Ref> = walk_all(document, root).into_iter().collect();
	let outward = inside.iter().filter_map(|&referent| document.dom.get_by_ref(referent)).any(|instance| {
		instance.properties.values().any(|value| matches!(value, rbx_dom_weak::types::Variant::Ref(target) if target.is_some() && !inside.contains(target)))
	});
	let inward = inside.iter().any(|referent| named_by.get(referent).is_some_and(|sources| sources.iter().any(|source| !inside.contains(source))));
	!outward && !inward
}

/// Every instance at or under `root` (GUI trees' insides too, unlike [`walk_order`]).
fn walk_all(document: &Document, root: Ref) -> Vec<Ref> {
	let mut found = Vec::new();
	let mut stack = vec![root];
	while let Some(current) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(current) else {
			continue;
		};
		found.push(current);
		stack.extend(instance.children().iter().copied());
	}
	found
}

/// [`extract`], each root `reuse` names walked at its first call only and its entries taken as they
/// were after: a walk through the roots one after another is the walk through all of them
/// ([`walk_order`]), and what the walk keeps across instances (skeletons and characters, each found
/// by its own model, the parts' indices, the Highlights) is carried as the whole walk carries it.
pub fn extract_reusing(document: &Document, reuse: &mut RootReuse, undo: &super::playback::Undo) -> Scene {
	let changes = reuse.changes(document, undo);
	let mut scene = extract_with(document, &document.roots, Some((reuse, changes)), None);
	// (a GUI kept from an earlier frame: Lighting's Sky may have turned since)
	scene.turn_viewport_skies();
	noted(document, scene)
}

/// The scene of what is at or under `roots` (a ViewportFrame's world: scene::guis), lit by the
/// document's Lighting.
pub fn extract_roots(document: &Document, roots: &[Ref]) -> Scene {
	extract_with(document, roots, None, None)
}

/// [`extract_roots`] with the `skeletons` a walk of the document shares: finding the joints reads every instance in the
/// place, and a ViewportFrame's world is a few hundred of them. `parts_only`: its ParticleEmitters are not read (a
/// ViewportFrame draws none; what reading them would warn of goes unsaid).
pub(crate) fn extract_roots_with(document: &Document, roots: &[Ref], skeletons: &mut Skeletons, parts_only: bool) -> Scene {
	extract_with(document, roots, None, Some((skeletons, parts_only)))
}

fn walk_order_skipping_leaves(document: &Document, root: Ref, leaf_parts: &FastMap<Ref, Option<(Ref, Signature, LeafPiece)>>, non_leaf: &FastSet<Ref>, out: &mut Vec<Ref>) {
	let mut stack = vec![root];
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else {
			continue;
		};
		out.push(referent);
		if walk_stops(document, referent, instance.class.as_str()) {
			continue;
		}
		if leaf_parts.contains_key(&referent) && !non_leaf.contains(&referent) {
			continue;
		}
		stack.extend(instance.children().iter().rev().copied());
	}
}

fn extract_with(document: &Document, roots: &[Ref], reuse: Option<(&mut RootReuse, FrameChanges)>, shared: Option<(&mut Skeletons, bool)>) -> Scene {
	let (mut reuse, changes) = match reuse {
		Some((reuse, changes)) => (Some(reuse), Some(changes)),
		None => (None, None),
	};
	// (a stretch is where the file has it, until the moment moves something)
	let standing: Option<Vec<Standing>> = match (&mut reuse, &changes) {
		(Some(reuse), Some(changes)) if changes.reparented => Some(reuse.standing(document, changes)),
		_ => None,
	};
	let unchanged: Signature = Vec::new();
	let signature_of = |index: usize| changes.as_ref().and_then(|c| c.units.get(&index)).unwrap_or(&unchanged);
	let mut scene = Scene { environment: environment(document).unwrap_or_default(), setting: document.setting.as_deref().map(super::load::path_segment), play: document.play, ..Default::default() };
	scene.folder = document.relative_to.clone();
	scene.materials = match document.material_service.and_then(|service| document.dom.get_by_ref(service)) {
		Some(service) => read_material_service(document, service),
		None => without_material_service(document),
	};
	let materials = reuse.as_mut().map(|reuse| {
		if *reuse.materials != scene.materials {
			reuse.materials = Arc::new(scene.materials.clone());
		}
		reuse.materials.clone()
	});
	// A new endpoint changes connections but only a reparent can change joint order.
	let mut own = match (&reuse, &changes) {
		(Some(reuse), Some(changes)) if changes.joints_hold => Skeletons::with_joints(&reuse.stretches.joints),
		(Some(reuse), Some(changes)) if !changes.reparented => r_object_scene::scene::extract::retargeted_skeletons(document, &reuse.stretches.joint_order),
		_ => Skeletons::default(),
	};
	let (skeletons, parts_only) = match shared {
		Some((skeletons, parts_only)) => (skeletons, parts_only),
		None => (&mut own, false),
	};
	let mut characters = Characters::default();
	// each drawn part's index by its referent, and the Highlights met on the way, each with whether it is Enabled
	let mut part_indices: FastMap<Ref, usize> = Default::default();
	let mut highlights = Vec::new();
	// invisible Glass parts: a Highlight still covers them (vfx-highlights: an effect's black disc is a
	// Highlight at FillTransparency -5 on a Transparency 1 Glass sphere; on SmoothPlastic, and on
	// invisible balls of other materials, Studio draws no Highlight; 53 of one game's 64 effect Highlights
	// adorn only invisible Glass parts), and any Highlight, a disabled one too, draws them as Glass
	// (glass-quirks: balls at Transparency 1, 1.5 and 3 with disabled Highlights; none without one in
	// glass-transparent; an effect's rings are eight such spheres)
	let mut invisible_glass: FastMap<Ref, Part> = Default::default();
	let fallback_units: Vec<Unit> = if reuse.is_some() { Vec::new() } else { roots.iter().map(|&root| Unit::Tree { root, kept: false }).collect() };
	let units: &[Unit] = reuse.as_deref().map_or(&fallback_units, |reuse| &reuse.stretches.units);
	let count = standing.as_ref().map_or(units.len(), Vec::len);
	// (each stretch, with whether its kept piece stands, read in place below, not copied first, and whether its new walk is kept)
	let mut plan: Vec<(Option<usize>, bool, bool)> = Vec::with_capacity(count);
	let mut order = Vec::new();
	let mut spans: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
	let wind = std::cell::LazyCell::new(|| super::particles::global_wind(document));
	for step in 0..count {
		let (index, unit, keeps, place) = match &standing {
			Some(standing) => (standing[step].index, standing[step].unit, standing[step].keeps, standing[step].place),
			None => (Some(step), units[step], changes.as_ref().is_some_and(|changes| !changes.apart.contains(&step)), None),
		};
		// a kept stretch's entries as its last walk left them, while the moment changes in it what that
		// walk's did
		let kept = index
			.filter(|_| keeps)
			.and_then(|index| Some((index, reuse.as_ref()?.pieces.get(index)?.as_ref()?)))
			.is_some_and(|(index, (signature, piece))| signature == signature_of(index) && piece.place == place && piece.wind.is_none_or(|read| read == *wind) && piece.materials.as_ref().is_none_or(|read| materials.as_ref().is_some_and(|now| Arc::ptr_eq(read, now))));
		if !kept {
			let start = order.len();
			match unit {
				Unit::One(referent) => order.push(referent),
				Unit::Tree { root, kept: false } if reuse.as_ref().is_some_and(|r| !r.leaf_parts.is_empty()) => {
					let r = reuse.as_ref().unwrap();
					let non_leaf = &changes.as_ref().unwrap().non_leaf;
					walk_order_skipping_leaves(document, root, &r.leaf_parts, non_leaf, &mut order);
				}
				Unit::Tree { root, .. } => order.extend(walk_order(document, root, 0).map(|(referent, _)| referent)),
			}
			spans.push((step, start..order.len()));
		}
		plan.push((index, kept, keeps && matches!(unit, Unit::Tree { kept: true, .. })));
	}
	// the emitters' reads, most of a walk through an effect, on every core ahead of it
	let read = |&referent: &Ref| {
		let instance = document.dom.get_by_ref(referent).filter(|instance| instance.class == "ParticleEmitter")?;
		let mut warnings = Vec::new();
		Some((referent, (super::particles::read(document, referent, instance, &mut warnings), warnings)))
	};
	let mut emitters: FastMap<Ref, (Option<super::particles::ParticleEmitter>, Vec<String>)> = if parts_only {
		FastMap::default()
	} else if crate::par::spread(order.len(), 4096) {
		order.par_iter().filter_map(read).collect()
	} else {
		order.iter().filter_map(read).collect()
	};
	scene.particles.reserve_exact(emitters.len());
	let mut spans = spans.into_iter().peekable();
	// the kept pieces' parts' indices, wanted only by Highlights (finish_walk): a map's thousands of
	// them put in a map every frame took a millisecond
	let mut kept_indices: Vec<(Ref, usize)> = Vec::new();
	// Cache ancestor cleanliness per parent container so thousands of sibling grass parts check once.
	let mut clean_parents: FastMap<Ref, bool> = Default::default();
	for (step, (index, kept, keep)) in plan.into_iter().enumerate() {
		// a root's entries as its first walk left them (each piece's lists copied straight in: the
		// parts are shared, `Arc`s)
		if kept && let Some((_, piece)) = index.and_then(|index| reuse.as_deref()?.pieces[index].as_ref()) {
			let base = scene.parts.len();
			kept_indices.extend(piece.part_indices.iter().map(|&(referent, at)| (referent, base + at)));
			invisible_glass.extend(piece.invisible_glass.iter().cloned());
			highlights.extend_from_slice(&piece.highlights);
			scene.parts.extend_from_slice(&piece.parts);
			scene.lights.extend_from_slice(&piece.lights);
			scene.beams.extend_from_slice(&piece.beams);
			scene.particles.extend_from_slice(&piece.particles);
			scene.trails.extend_from_slice(&piece.trails);
			scene.guis.extend_from_slice(&piece.guis);
			scene.skipped_guis.extend_from_slice(&piece.skipped_guis);
			scene.materials.variants.extend_from_slice(&piece.variants);
			scene.warnings.extend_from_slice(&piece.warnings);
			continue;
		}
		let Some((_, range)) = spans.next_if(|span| span.0 == step) else {
			continue;
		};
		// what a kept stretch's walk adds, with what the moment changed in it
		let before = (scene.parts.len(), scene.lights.len(), scene.beams.len(), scene.particles.len(), scene.trails.len(), scene.guis.len(), scene.skipped_guis.len(), scene.materials.variants.len(), scene.warnings.len(), highlights.len());
		let mut met: Vec<Ref> = Vec::new();
		let use_leaves = !keep && reuse.as_ref().is_some_and(|r| !r.leaf_parts.is_empty());
		for &referent in &order[range] {
			if keep {
				met.push(referent);
			}
			if use_leaves
				&& let Some(changes) = changes.as_ref()
				&& !changes.non_leaf.contains(&referent)
				&& let Some(reuse) = reuse.as_deref_mut()
				&& reuse.leaf_parts.contains_key(&referent)
			{
				let parent = document.dom.get_by_ref(referent).map(|instance| instance.parent()).unwrap_or_else(Ref::none);
				let parent_clean = *clean_parents.entry(parent).or_insert_with(|| {
					if reuse.stretches.humanoid_parents.contains(&parent) || changes.extra_humanoid_parents.contains(&parent) {
						return false;
					}
					let mut current = parent;
					while let Some(inst) = document.dom.get_by_ref(current) {
						if current == document.dom.root_ref() {
							break;
						}
						if changes.dirty_ancestors.contains(&current) {
							return false;
						}
						current = inst.parent();
					}
					true
				});
				if parent_clean {
					let sig = changes.leaves.get(&referent).unwrap_or(&unchanged);
					if let Some(Some((cached_parent, cached_sig, leaf))) = reuse.leaf_parts.get(&referent)
						&& *cached_parent == parent
						&& cached_sig == sig
					{
						if let Some(part) = &leaf.part {
							kept_indices.push((referent, scene.parts.len()));
							scene.parts.push(part.clone());
						}
						if let Some(glass) = &leaf.invisible_glass {
							invisible_glass.insert(referent, glass.clone());
						}
						if !leaf.lights.is_empty() {
							scene.lights.extend_from_slice(&leaf.lights);
						}
						if !leaf.warnings.is_empty() {
							scene.warnings.extend_from_slice(&leaf.warnings);
						}
						continue;
					}
					let before_part = scene.parts.len();
					let before_lights = scene.lights.len();
					let before_warnings = scene.warnings.len();
					walk_one(document, referent, &mut scene, skeletons, &mut characters, &mut part_indices, &mut highlights, &mut invisible_glass, &mut emitters);
					let leaf = LeafPiece {
						part: (scene.parts.len() > before_part).then(|| scene.parts[before_part].clone()),
						invisible_glass: invisible_glass.get(&referent).cloned(),
						lights: scene.lights[before_lights..].to_vec(),
						warnings: scene.warnings[before_warnings..].to_vec(),
					};
					reuse.leaf_parts.insert(referent, Some((parent, sig.clone(), leaf)));
					continue;
				}
			}
			walk_one(document, referent, &mut scene, skeletons, &mut characters, &mut part_indices, &mut highlights, &mut invisible_glass, &mut emitters);
		}
		if keep && let (Some(index), Some(reuse)) = (index, reuse.as_deref_mut()) {
			let base = before.0;
			let guis = &scene.guis[before.5..];
			reuse.pieces[index] = Some((signature_of(index).clone(), Piece {
				parts: scene.parts[before.0..].to_vec(),
				lights: scene.lights[before.1..].to_vec(),
				beams: scene.beams[before.2..].to_vec(),
				particles: scene.particles[before.3..].to_vec(),
				trails: scene.trails[before.4..].to_vec(),
				guis: guis.to_vec(),
				skipped_guis: scene.skipped_guis[before.6..].to_vec(),
				variants: scene.materials.variants[before.7..].to_vec(),
				warnings: scene.warnings[before.8..].to_vec(),
				part_indices: met.iter().filter_map(|referent| part_indices.get(referent).map(|&at| (*referent, at - base))).collect(),
				invisible_glass: met.iter().filter_map(|referent| invisible_glass.get(referent).map(|part| (*referent, part.clone()))).collect(),
				highlights: highlights[before.9..].to_vec(),
				place: standing.as_ref().and_then(|standing| standing[step].place),
				wind: scene.particles[before.3..].iter().any(|emitter| emitter.referent.and_then(|referent| document.dom.get_by_ref(referent)).is_some_and(super::particles::feels_wind)).then(|| *wind),
				materials: materials.clone().filter(|_| guis.iter().any(|gui| super::guis::holds_viewport(document, gui.referent))),
			}));
		}
	}
	if !highlights.is_empty() {
		part_indices.extend(kept_indices);
	}
	finish_walk(document, &mut scene, part_indices, highlights, invisible_glass);
	scene
}

/// One instance of a walk ([`extract_with`]): what it draws added to `scene` and the walk's state.
#[allow(clippy::too_many_arguments)]
fn walk_one(
	document: &Document,
	referent: Ref,
	scene: &mut Scene,
	skeletons: &mut Skeletons,
	characters: &mut Characters,
	part_indices: &mut FastMap<Ref, usize>,
	highlights: &mut Vec<(Ref, bool)>,
	invisible_glass: &mut FastMap<Ref, Part>,
	emitters: &mut FastMap<Ref, (Option<super::particles::ParticleEmitter>, Vec<String>)>,
) {
	{
		let Some(instance) = document.dom.get_by_ref(referent) else {
			return;
		};
		let class = instance.class.as_str();
		// GUI trees (ScreenGui / SurfaceGui / BillboardGui, ViewportFrame worlds) are not world geometry;
		// SurfaceGuis and BillboardGuis draw their content in the world, a PlayerGui's ScreenGuis on the
		// screen (render::guis)
		if props::class_is_a(class, "LayerCollector") {
			if matches!(class, "SurfaceGui" | "BillboardGui" | "ScreenGui")
				&& let Some(gui) = super::guis::read_with(document, referent, instance, skeletons, &mut scene.warnings, &mut scene.skipped_guis)
			{
				scene.guis.push(gui);
			}
			return;
		}
		// a Humanoid's name (and health) over its head, as a client draws it
		if class == "Humanoid"
			&& let Some(gui) = super::guis::name_tag(document, referent, instance, &mut scene.warnings)
		{
			scene.guis.push(gui);
		}
		if props::class_is_a(class, "BasePart") && class != "Terrain" {
			let count = scene.parts.len();
			if let Some(part) = extract_part(document, referent, instance, skeletons, characters, scene) {
				invisible_glass.insert(referent, part);
			}
			if scene.parts.len() > count {
				part_indices.insert(referent, count);
			}
		}
		// an attachment outside any part (a Model's, a Folder's) lights from the frame above it times its
		// CFrame, where its particles spawn (light-bones: lights on an attachment under a Model and in a
		// Folder in one shone from its pivot in Studio, drawn by none in r-object)
		if matches!(class, "Attachment" | "Bone")
			&& document.dom.get_by_ref(instance.parent()).is_some_and(|parent| !props::is_a(parent, "BasePart") && !props::is_a(parent, "Attachment"))
			&& let Some(world) = super::beams::world_cframe(document, referent)
		{
			attachment_lights(document, referent, world, &mut scene.lights);
		}
		if class == "Highlight" {
			highlights.push((referent, props::bool(instance, "Enabled", true)));
		}
		if class == "Beam"
			&& let Some(beam) = super::beams::read(document, referent, instance, &mut scene.warnings)
		{
			scene.beams.push(beam);
		}
		// layered clothing, drawn as its authored mesh: said once for the scene ([`noted`])
		if class == "WrapLayer" && props::bool(instance, "Enabled", true) {
			let handle = instance.parent();
			let item = document.dom.get_by_ref(handle).map(|handle| handle.parent()).filter(|accessory| document.dom.get_by_ref(*accessory).is_some_and(|accessory| props::is_a(accessory, "Accoutrement"))).unwrap_or(handle);
			scene.warnings.push(format!("{}{UNFITTED}", document.path_of(item)));
		}
		// a Visible constraint's pieces, as a client draws them
		if props::class_is_a(class, "Constraint") {
			scene.parts.extend(super::constraints::parts(document, referent, instance).into_iter().map(Arc::new));
		}
		// a SelectionBox's, SelectionSphere's or handle adornment's pieces, as a client draws them
		scene.parts.extend(super::adornments::parts(document, referent, instance).into_iter().map(Arc::new));
		// an attachment that shows itself
		scene.parts.extend(super::adornments::attachment(document, referent, instance).map(Arc::new));
		if class == "ParticleEmitter"
			&& let Some((emitter, warnings)) = emitters.remove(&referent)
		{
			scene.warnings.extend(warnings);
			scene.particles.extend(emitter);
		}
		if class == "Trail"
			&& let Some(trail) = super::trails::read(document, referent, instance, &mut scene.warnings)
		{
			scene.trails.push(trail);
		}
		// Fire, Smoke, Sparkles, Explosion and the ForceField instance: Studio's built-in particle
		// effects, drawn as the emitters they are made of
		if matches!(class, "Fire" | "Smoke" | "Sparkles" | "Explosion" | "ForceField") {
			let emitters = super::legacy::read(document, referent, instance, &mut scene.warnings);
			scene.particles.extend(emitters);
		}
		if class == "MaterialVariant" && document.exported_variant(instance) {
			scene.materials.variants.push(read_material_variant(instance));
		}
	}
}

/// After the walk: invisible Glass a Highlight covers, the Highlights, the effects' lineage.
fn finish_walk(document: &Document, scene: &mut Scene, mut part_indices: FastMap<Ref, usize>, highlights: Vec<(Ref, bool)>, mut invisible_glass: FastMap<Ref, Part>) {
	scene.camera = super::camera::current(document);
	let reached = highlighted(document, highlights.iter().map(|(referent, _)| *referent));
	if !invisible_glass.is_empty() {
		for (adorned, _) in &reached {
			// (not a character's: takes_highlight)
			if let Some(part) = invisible_glass.remove(adorned).filter(|part| !part.in_character) {
				part_indices.insert(*adorned, scene.parts.len());
				scene.kept_glass.push(scene.parts.len());
				scene.parts.push(Arc::new(part));
			}
		}
	}
	// (tools that write places from scratch often leave the service out, and their parts then look older than in
	// a place Studio made)
	if document.is_place && document.material_service.is_none() && !scene.parts.is_empty() {
		scene.warnings.push(NO_MATERIAL_SERVICE.into());
	}
	if highlights.len() > MAX_HIGHLIGHTS {
		scene.warnings.push(highlight_overflow(highlights.len()));
	}
	scene.highlights = read_highlights(document, &highlights, &reached, &part_indices, &scene.parts);
	Lineages::default().fill(document, scene);
}

#[derive(Default)]
struct Lineages {
	paths: FastMap<Ref, Arc<str>>,
	instances: FastMap<Ref, super::Lineage>,
}

impl Lineages {
	fn remove(&mut self, referent: &Ref) {
		self.paths.remove(referent);
		self.instances.remove(referent);
	}

	fn get(&mut self, document: &Document, referent: Ref) -> super::Lineage {
		self.instances.entry(referent).or_insert_with(|| {
			let ancestors = document.instances_to(referent);
			let mut steps: Vec<Arc<str>> = Vec::with_capacity(ancestors.len());
			for instance in ancestors {
				let path = self.paths.entry(instance.referent()).or_insert_with(|| {
					let mut path = steps.last().map(|parent| parent.to_string()).unwrap_or_default();
					super::load::push_segment(&mut path, &instance.name);
					Arc::from(path)
				});
				steps.push(path.clone());
			}
			steps.into()
		}).clone()
	}

	fn fill(&mut self, document: &Document, scene: &mut Scene) {
		scene.lineage.clear();
		let effects = scene.particles.iter().filter_map(|emitter| emitter.referent.map(|referent| (&emitter.path, referent)));
		for (path, referent) in effects.chain(scene.beams.iter().map(|beam| (&beam.path, beam.referent))).chain(scene.trails.iter().map(|trail| (&trail.path, trail.referent))) {
			scene.lineage.entry(path.clone()).or_insert_with(|| self.get(document, referent));
		}
	}
}

/// The instances at or under `root` in the order a walk through it meets them, each with its depth (`depth` the root's):
/// depth first, each instance before its children in their order, a GUI's root without what is under it ([`walk_stops`]).
pub(super) fn walk_order(document: &Document, root: Ref, depth: u32) -> impl Iterator<Item = (Ref, u32)> {
	let mut stack = vec![(root, depth)];
	std::iter::from_fn(move || {
		loop {
			let (referent, depth) = stack.pop()?;
			let Some(instance) = document.dom.get_by_ref(referent) else {
				continue;
			};
			if !walk_stops(document, referent, instance.class.as_str()) {
				stack.extend(instance.children().iter().rev().map(|&child| (child, depth + 1)));
			}
			return Some((referent, depth));
		}
	})
}

fn highlight_overflow(count: usize) -> String {
	format!("{count} Highlights: Studio draws at most {MAX_HIGHLIGHTS} at once (the first {MAX_HIGHLIGHTS} in the file, disabled ones counted)")
}

/// What a Highlight is over, enabled or not: its Adornee, else its parent, when that is a part, which it covers alone, or a Model,
/// which it covers with everything under it, in a Folder or an Accessory too (a Tool, an Actor and Workspace are Models as well; so is
/// a file's root here, whose instances Studio puts into Workspace). One over anything else, a Folder itself or an Accessory, reaches
/// nothing (recorded_highlight_owner_tests).
fn adornee(document: &Document, highlight: Ref) -> Option<(Ref, Over)> {
	let instance = document.dom.get_by_ref(highlight)?;
	let adornee = match props::get(instance, "Adornee") {
		Some(rbx_dom_weak::types::Variant::Ref(adornee)) if adornee.is_some() => *adornee,
		_ => instance.parent(),
	};
	let node = document.dom.get_by_ref(adornee)?;
	if props::is_a(node, "BasePart") {
		Some((adornee, Over::Part))
	} else {
		(adornee == document.dom.root_ref() || props::is_a(node, "Model")).then_some((adornee, Over::Model))
	}
}

#[derive(Clone, Copy, PartialEq)]
enum Over {
	Part,
	Model,
}

#[cfg(test)]
thread_local! {
	/// The instances [`highlighted`] has looked at
	static HIGHLIGHTED_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Every instance that a Highlight reaches ([`adornee`]), once, with which of the `highlights` (in the document's order) it goes by:
/// the one over the nearest of it and the Models that hold it, the last where several are over that one. Those past the
/// [`MAX_HIGHLIGHTS`]th reach nothing. A Model's instances are looked at from it alone, not again from a Model that holds it, so
/// this takes no more steps than there are instances, however many Highlights are over them.
fn highlighted(document: &Document, highlights: impl Iterator<Item = Ref>) -> Vec<(Ref, usize)> {
	let mut over: FastMap<Ref, (usize, Over)> = FastMap::default();
	let mut order = Vec::new();
	for (number, highlight) in highlights.take(MAX_HIGHLIGHTS).enumerate() {
		if let Some((adornee, kind)) = adornee(document, highlight)
			&& over.insert(adornee, (number, kind)).is_none()
		{
			order.push(adornee);
		}
	}
	let mut reached = Vec::new();
	for top in order {
		let (number, kind) = over[&top];
		if kind == Over::Part {
			reached.push((top, number));
			continue;
		}
		let mut stack = vec![top];
		while let Some(current) = stack.pop() {
			#[cfg(test)]
			HIGHLIGHTED_STEPS.set(HIGHLIGHTED_STEPS.get() + 1);
			match over.get(&current) {
				Some((_, Over::Model)) if current != top => continue,
				Some((_, Over::Part)) => {}
				_ => reached.push((current, number)),
			}
			if let Some(node) = document.dom.get_by_ref(current) {
				stack.extend(node.children());
			}
		}
	}
	reached
}

/// Whether a part takes the Highlight over it (`read_highlights`, and what extract::kept keeps for one). Alone, one that draws
/// opaque or is Glass: a part of Transparency over [`super::OPAQUE_TRANSPARENCY`] takes none (vfx-highlight-transparent:
/// gray cubes at 0.015 to 0.99, AlwaysOnTop and Occluded, show neither fill nor outline, Glass ones at any Transparency
/// both; a Model's cube at 0.5 is left out of its outline; vfx-parity's half-transparent parts showed none), and one of
/// the ForceField material none at any Transparency (the scene board's cross/forcefield-highlight and
/// forcefield-highlight-outline: a ForceField block at 0 shows neither its fill nor its outline, nor pairs/row03's
/// cylinder; 2026-12-20, Studio 0.751 through our own automation tool). A part of a Humanoid's model
/// ([`Part::in_character`]) takes it at any Transparency under 1, of any Material, and none at 1, Glass too
/// (fixtures/character-transparency.luau "hl" in a 0.747 client: Parts, MeshParts, Heads, Handles, R6 and R15, the
/// HumanoidRootPart itself, under a Model's Highlight, their own and an AlwaysOnTop one, filled and outlined from 0.015
/// to 0.999, under a texture of alpha 0 too).
#[doc(hidden)]
pub fn takes_highlight(part: &Part) -> bool {
	!part.shadow_only
		&& if part.in_character { part.transparency < 1.0 } else { part.material != FORCEFIELD && (part.transparency <= super::OPAQUE_TRANSPARENCY || part.material == GLASS) }
}

/// The Highlights that show, of those in the document's order with whether each is Enabled, over the parts that show them and
/// [`takes_highlight`], of what they have `reached` ([`highlighted`]). A part shows one Highlight. One that is disabled, or has neither
/// a fill nor an outline, counts too, and its parts show none (recorded_highlight_owner_tests; Studio's last is the last put into the
/// place, which a file's order is).
fn read_highlights(document: &Document, highlights: &[(Ref, bool)], reached: &[(Ref, usize)], part_indices: &FastMap<Ref, usize>, scene_parts: &[Arc<Part>]) -> Vec<Highlight> {
	let mut parts: Vec<Vec<usize>> = vec![Vec::new(); highlights.len().min(MAX_HIGHLIGHTS)];
	for (adorned, number) in reached {
		if let Some(index) = part_indices.get(adorned).copied().filter(|&index| takes_highlight(&scene_parts[index])) {
			parts[*number].push(index);
		}
	}
	let read = |(&(referent, enabled), mut parts): (&(Ref, bool), Vec<usize>)| {
		let instance = document.dom.get_by_ref(referent).filter(|_| enabled && !parts.is_empty())?;
		parts.sort_unstable();
		// transparencies below 0 extrapolate the blend (vfx-highlights visible-neg2, an effect's -5)
		let highlight = Highlight {
			parts,
			fill_color: props::color(instance, "FillColor", Vec3::new(1.0, 0.0, 0.0)),
			fill_transparency: props::f32(instance, "FillTransparency", 0.5).min(1.0),
			outline_color: props::color(instance, "OutlineColor", Vec3::ONE),
			outline_transparency: props::f32(instance, "OutlineTransparency", 0.0).min(1.0),
			depth_mode: props::enum_value(instance, "DepthMode", 0),
		};
		// one with neither fill nor outline to see hides nothing of a Highlight behind it, as a disabled one; an outline alone does
		// (studio-automation fl-nights/takeN clearall-*, off-* and clearfill-*, Roblox 0.751)
		(highlight.fill_transparency < 1.0 || highlight.outline_transparency < 1.0).then_some(highlight)
	};
	highlights.iter().zip(parts).filter_map(read).collect()
}

/// Studio's rounded meshes for an R6 rig's block limbs, and their size.
fn r6_limb_mesh(name: &str) -> Option<(&'static str, Vec3)> {
	match name {
		"Torso" => Some(("rbxasset://avatar/meshes/torso.mesh", Vec3::new(2.0, 2.0, 1.0))),
		"Left Arm" => Some(("rbxasset://avatar/meshes/leftarm.mesh", Vec3::new(1.0, 2.0, 1.0))),
		"Right Arm" => Some(("rbxasset://avatar/meshes/rightarm.mesh", Vec3::new(1.0, 2.0, 1.0))),
		"Left Leg" => Some(("rbxasset://avatar/meshes/leftleg.mesh", Vec3::new(1.0, 2.0, 1.0))),
		"Right Leg" => Some(("rbxasset://avatar/meshes/rightleg.mesh", Vec3::new(1.0, 2.0, 1.0))),
		_ => None,
	}
}

/// The material `part` is drawn as: its own, but for a Part drawn by a FileMesh or a MeshType Head, whose Material shows nowhere but in
/// how its Decals and Textures shine ([`Part::decal_material`]).
/// Without a texture every material draws as SmoothPlastic there, Neon without its glow: recorded with our own automation tool
/// (studio-automation ro-issues-1223/neon3, two takes) on a FileMesh ball and a Head under the sun as Neon, Plastic, SmoothPlastic, Wood,
/// Metal, Foil, DiamondPlate, Glass, Ice and Slate, all within 2 of 255 of each other, and black in the dark. ForceField does so on a
/// FileMesh (forcefield-specialmesh plain, vc), where it still draws among what blends ([`Part::blends_opaque`]), and on a Head, where that
/// is not recorded. The other MeshTypes glow as Neon and keep their material. Under a texture
/// a FileMesh's Neon shines as Plastic does, as a MeshPart's own texture makes it (sun-smball-Neon-face).
/// A character's Head keeps its own here, and is drawn as render's `classic_head_material` says. A character's other body parts drawn
/// by such a mesh were not recorded and keep theirs, but for a FileMesh's ForceField.
fn mesh_material(part: &Part, textured: bool, body_part: bool, head: bool) -> u32 {
	let Geometry::Special { mesh_type: kind @ (mesh_type::FILE_MESH | mesh_type::HEAD), .. } = part.geometry else {
		return part.material;
	};
	match part.material {
		material if head => material,
		FORCEFIELD if !textured && (kind == mesh_type::FILE_MESH || !body_part) => SMOOTH_PLASTIC,
		FORCEFIELD => FORCEFIELD,
		_ if !textured && !body_part => SMOOTH_PLASTIC,
		NEON if textured && !body_part && kind == mesh_type::FILE_MESH => PLASTIC,
		material => material,
	}
}

/// The VertexColor that a character's Head shows of its SpecialMesh's, at any Transparency: each channel is held in a byte, floor(256 x)
/// and 255 from 1 on, so past 1 it is 1, where the same mesh on a part alone gets brighter, and below 0 it wraps: -0.5 looks as 0.5 does
/// and -1 as 0 (Studio 0.751.0.7511605, studio-public-api character-head-textures: 27 channels from -1e10 to 1.5 on R15 and R6 heads
/// against heads given the bytes this makes of them, no pixel more than 2 levels apart; a play test's client shows the same).
fn head_vertex_color(vertex_color: Vec3) -> Vec3 {
	vertex_color.to_array().map(|channel| f32::from((channel * 256.0).floor().min(255.0) as i64 as u8) / 255.0).into()
}

/// Whether an R6 character's Head hides its Decals and Textures: its SpecialMesh is a FileMesh tagged NoFace (CollectionService),
/// and its model has a Humanoid. Studio in Edit shows neither a Decal, whatever its name, nor a Texture on it; untagged, without
/// the Humanoid, with the tag on the Head or the Decal, or with a MeshType Head under the tag it shows them (the scene board's
/// tricks/head-mesh-no-face-tag and -2, place files with no scripts, two Studio Edit takes each)
fn no_face_head(no_face_mesh: bool, character: Option<&Character>, name: &str) -> bool {
	no_face_mesh && name == "Head" && character.is_some_and(|character| character.rig_type == 0)
}

/// A Humanoid's body part as its character draws it: in its Color or its BodyColors colour (an R15 limb
/// group in one colour), an R6 rig's block limbs as Studio's rounded limb meshes (or the character's
/// CharacterMesh for the limb), and the composited texture of its body colours and clothing on R6
/// limb meshes and R15 MeshPart limbs, an R15 limb group's TextureID over the clothing.
fn dress(part: &mut Part, name: &str, character: &Character) {
	// (an R15 head is in no group: where the parts hold their colours it keeps its own, which another part named Head may not have)
	if (character.body_colors.is_some() || character.rig_type == 1 && !(character.limbs_written && name == "Head"))
		&& let Some(color) = character.color(name)
	{
		part.color = color;
	}
	if character.rig_type == 0 {
		if part.class != "Part" || !matches!(part.geometry, Geometry::Block) {
			return;
		}
		// the rounded limb meshes, scaled to the part (the R6 compare: Studio shows their bevels and
		// the seams between them); a CharacterMesh's mesh instead, authored at the same size
		let Some((mesh, initial_size)) = r6_limb_mesh(name) else {
			return;
		};
		let mesh = character.limb_mesh(name).map(|limb| limb.mesh.clone()).unwrap_or_else(|| mesh.into());
		part.geometry = Geometry::MeshPart { mesh, initial_size, fidelity: 0 };
	} else if part.class != "MeshPart" {
		return;
	}
	// a SurfaceAppearance shows alone, without the clothing, its limb group's other parts dressed (a
	// Roblox client: r15-sa, sarig); an R15 limb's TextureID is drawn by its group's composite
	if part.surface_appearance.is_none() {
		part.composite = character.composite(name);
		if character.rig_type == 1 && part.composite.is_some() {
			part.texture = None;
		}
		// An R6 CharacterMesh's own textures: the overlay covers the clothing and the base texture, which the clothing covers
		if let Some(limb) = character.limb_mesh(name) {
			if let Some(overlay) = &limb.overlay {
				part.composite = None;
				part.texture = Some(overlay.clone());
			} else if part.composite.is_none()
				&& let Some(base) = &limb.base
			{
				part.texture = Some(base.clone());
			}
		}
	}
}

/// The seed ([`Part::seed`]) of a part's CFrame and Size as they are now; `None` without a CFrame.
/// The image a Decal or Texture shows: its colour map, or the one its older Texture property names.
pub(crate) fn decal_image(decal: &Instance) -> Option<String> {
	props::content(decal, &["ColorMapContent", "ColorMap"]).or_else(|| props::content(decal, &["TextureContent", "Texture"]))
}

fn decal_surface(decal: &Instance) -> super::DecalSurface {
	super::DecalSurface {
		normal_map: props::content(decal, &["NormalMapContent", "NormalMap"]),
		metalness_map: props::content(decal, &["MetalnessMapContent", "MetalnessMap"]),
		roughness_map: props::content(decal, &["RoughnessMapContent", "RoughnessMap"]),
		emissive_mask: props::content(decal, &["EmissiveMaskContent", "EmissiveMask"]),
		emissive_strength: props::f32(decal, "EmissiveStrength", 1.0).max(0.0),
		emissive_tint: props::color(decal, "EmissiveTint", Vec3::ONE).clamp(Vec3::ZERO, Vec3::ONE),
		rotation: props::f32(decal, "Rotation", 0.0),
		pixelated: pixelated(decal),
		texture_pack: props::content(decal, &["TexturePackContent", "TexturePack"]),
	}
}

/// ResamplerMode.Pixelated, from a Decal's, a Texture's or a SurfaceAppearance's ResampleMode.
fn pixelated(instance: &Instance) -> bool {
	props::enum_value(instance, "ResampleMode", 0) == 1
}

/// The AlphaMode a SurfaceAppearance draws with. Transparency over an EditableImage draws as Opaque under a ResampleMode of Pixelated:
/// a Roblox 0.751 client shows such a card's colour at every alpha recorded, 0 to 255, covers all of it with its Highlight and hides
/// all of an Occluded one behind it, where the same picture under Default is cut (fixtures/cut-out-highlights.luau, two takes). An
/// image file keeps its holes under both, and so does the copy CreateDataModelContentAsync makes, which wasn't recorded there. Nor
/// were Overlay and TintMask over an EditableImage: they stay as they are.
fn appearance_alpha_mode(appearance: &Instance, color_map: Option<&str>) -> u32 {
	const TRANSPARENCY: u32 = 1;
	const OPAQUE: u32 = 3;
	let mode = props::enum_value(appearance, "AlphaMode", 0);
	let editable = color_map.is_some_and(|map| super::is_editable_image_uri(map) && !super::is_image_copy_uri(map));
	if mode == TRANSPARENCY && editable && pixelated(appearance) { OPAQUE } else { mode }
}

/// What a Texture tiles by; none for a Decal.
fn decal_tiling(decal: &Instance) -> Option<Tiling> {
	(decal.class == "Texture").then(|| Tiling {
		studs_per_tile_u: props::f32(decal, "StudsPerTileU", 2.0),
		studs_per_tile_v: props::f32(decal, "StudsPerTileV", 2.0),
		offset_studs_u: props::f32(decal, "OffsetStudsU", 0.0),
		offset_studs_v: props::f32(decal, "OffsetStudsV", 0.0),
	})
}

/// Whether a Decal or Texture draws anything.
pub(crate) fn decal_draws(decal: &Instance) -> bool {
	shows(decal_image(decal).as_ref(), &decal_surface(decal))
}

/// Whether a Decal or Texture with this image and surface draws anything: it has an image, another map or a texture pack of them.
fn shows(image: Option<&String>, surface: &super::DecalSurface) -> bool {
	image.is_some() || surface.has_maps() || surface.texture_pack.is_some()
}

/// What a negated part's own colours are multiplied by. The negation sets its Color to white and keeps the part's colour in its mesh's
/// faces, as a union keeps its parts'. Unmodified Studio, Edit mode, 3d-surface/audit-negate-colours/2026-12-19-212840-dd028e: the
/// tint is the opaque white slab's and [`NEGATE_TRANSPARENCY`] the black one's. Not fitted: its white, green and half-transparent
/// slabs come within 1.5 of 255 once the wall behind them (r-object's is 3 to 4 dark) is allowed for, and the slab of
/// 3d-surface/audit-negate-2/2026-12-19-193735-5d16c7, before a blue wall, within 2.0.
const NEGATE_TINT: Vec3 = Vec3::new(1.0, 0.6, 0.634);
/// How transparent a negated part is drawn at any Transparency between 0 and 1 (0.1, which the negation sets, and 0.5 draw alike in
/// the recording); at 0 it is opaque. At 1, not recorded, it is left undrawn as any part is.
const NEGATE_TRANSPARENCY: f32 = 0.4;

/// The colour and transparency a part is drawn with.
/// A negated part "turns pink and translucent as an indicator of its state" (NegateOperation's page; parts/solid-modeling:
/// "The part becomes translucent with a reddish tint to indicate its state"); one without a mesh draws nothing (as other unions, and
/// 3d-surface/audit-unions/2026-12-18-180603-99eb75 in Studio's Edit mode).
fn drawn_look(instance: &Instance, geometry: &Geometry) -> (Vec3, f32) {
	let (color, transparency) = (props::part_color(instance), props::transparency(instance));
	if instance.class != "NegateOperation" {
		return (color, transparency);
	}
	// (its faces' colours come on top in the material: render's `tinted_faces`)
	let color = if matches!(geometry, Geometry::Union { use_part_color: true, .. }) { color * NEGATE_TINT } else { NEGATE_TINT };
	(color, if transparency > 0.0 && transparency < 1.0 { NEGATE_TRANSPARENCY } else { transparency })
}

/// A solid's mesh data from property `name`. Solids whose file or recording holds one shared string hold one copy of its bytes between
/// them, as MeshParts of one mesh share its id: a place with thousands of copies of a solid kept its mesh thousands of times.
fn solid_mesh_data(instance: &Instance, name: &str) -> Option<Arc<Vec<u8>>> {
	static HELD: LazyLock<Mutex<HashMap<SharedStringHash, Weak<Vec<u8>>>>> = LazyLock::new(Default::default);
	let shared: &SharedString = match instance.properties.get(&rbx_dom_weak::ustr(name))? {
		Variant::SharedString(shared) => shared,
		Variant::NetAssetRef(shared) => shared.as_ref(),
		_ => return props::binary(instance, name).map(Arc::new),
	};
	if shared.data().is_empty() {
		return None;
	}
	let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
	if let Some(bytes) = held.get(&shared.hash()).and_then(Weak::upgrade) {
		return Some(bytes);
	}
	// (the meshes no scene holds any more go each time the map has doubled, so it stays about as large as what is drawn)
	if held.len().is_power_of_two() {
		held.retain(|_, bytes| bytes.strong_count() > 0);
	}
	let bytes = Arc::new(shared.data().to_vec());
	held.insert(shared.hash(), Arc::downgrade(&bytes));
	Some(bytes)
}

/// What the scene leaves out of the world, as nothing of it shows, and Roblox keeps or even draws ([`undrawn`]).
#[derive(Default)]
#[doc(hidden)]
pub struct Undrawn {
	/// The parts left out, but for those of a Humanoid's model.
	pub parts: Vec<UndrawnPart>,
	/// The parts that a Highlight covers, in the scene or left out.
	pub highlighted: std::collections::HashSet<Ref>,
	/// The Highlights that Roblox heeds, in the file's order: the first [`MAX_HIGHLIGHTS`], those that are not enabled counted.
	pub highlights: Vec<Ref>,
	/// What each is over ([`adornee`]), and of several over one the last given its parent or its Adornee ([`Document::attached`]),
	/// else the file's last.
	over: std::collections::HashMap<Ref, (Ref, Over)>,
}

impl Undrawn {
	/// The one Highlight that shows on a part: its own or the nearest enclosing Model's, the last attached of several
	/// over one, and so none while that one is not enabled (client 0.751).
	pub fn highlight_on(&self, document: &Document, part: Ref) -> Option<Ref> {
		if self.over.is_empty() {
			return None;
		}
		std::iter::successors(Some(part), |&at| document.dom.get_by_ref(at).map(|instance| instance.parent())).find_map(|at| {
			let &(highlight, kind) = self.over.get(&at)?;
			(at == part || kind == Over::Model).then_some(highlight)
		})
	}
}

/// A part that the scene leaves out ([`Undrawn`]).
#[doc(hidden)]
pub struct UndrawnPart {
	pub cframe: Affine3A,
	pub size: Vec3,
	/// The part as the scene would hold it, when Roblox draws something for it: itself, where a Highlight covers it, or a Decal
	/// or Texture with nothing to show ([`blank_decals`]).
	pub part: Option<Arc<Part>>,
	pub highlighted: bool,
}

/// The parts of the world that are not `drawn` and in no Humanoid's model, and which of the world's a Highlight covers. Roblox
/// still keeps the first among what is near them, draws a Decal without an image over their shape, and those under a Highlight
/// themselves (crate::cost).
#[doc(hidden)]
pub fn undrawn(document: &Document, drawn: &std::collections::HashSet<Ref>) -> Undrawn {
	let (mut skeletons, mut characters, mut scratch) = (Skeletons::default(), Characters::default(), Scene::default());
	let (mut left_out, mut highlights) = (Vec::new(), Vec::new());
	let mut stack = document.held_roots();
	stack.reverse();
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else { continue };
		let class = instance.class.as_str();
		if class == "Highlight" {
			highlights.push(referent);
		} else if props::class_is_a(class, "BasePart") && class != "Terrain" && !drawn.contains(&referent) {
			left_out.push((referent, instance));
		}
		if !walk_stops(document, referent, class) {
			stack.extend(instance.children().iter().rev().copied());
		}
	}
	highlights.truncate(MAX_HIGHLIGHTS);
	let mut attached = highlights.clone();
	if !document.attached.is_empty() {
		let when = |highlight: &Ref| document.attached.get(highlight).copied().unwrap_or(f32::NEG_INFINITY);
		attached.sort_by(|a, b| when(a).total_cmp(&when(b)));
	}
	let highlighted: std::collections::HashSet<Ref> = highlighted(document, attached.iter().copied()).into_iter().map(|(referent, _)| referent).collect();
	let over = attached.iter().filter_map(|&highlight| {
		let (target, kind) = adornee(document, highlight)?;
		Some((target, (highlight, kind)))
	}).collect();
	let mut parts = Vec::new();
	for (referent, instance) in left_out {
		let Some(cframe) = props::cframe(instance, "CFrame") else { continue };
		if characters.holds(document, instance) {
			continue;
		}
		let highlighted = highlighted.contains(&referent);
		let part = if highlighted || !blank_decals(document, instance).is_empty() { read_part(document, referent, instance, &mut skeletons, &mut characters, &mut scratch) } else { None };
		parts.push(UndrawnPart { cframe, size: part_size(instance), part: part.map(Arc::new), highlighted });
	}
	Undrawn { parts, highlighted, highlights, over }
}

/// The Decals and Textures of a part that have no image nor any other map: the face of each, and whether it is a Texture.
/// The scene leaves them out, as nothing of them shows.
#[doc(hidden)]
pub fn blank_decals(document: &Document, part: &Instance) -> Vec<(u32, bool)> {
	let decals = part.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).filter(|child| matches!(child.class.as_str(), "Decal" | "Texture"));
	let blank = decals.filter(|decal| props::transparency(decal) < 1.0 && !decal_draws(decal));
	blank.map(|decal| (props::enum_value(decal, "Face", 5), decal.class == "Texture")).collect()
}

/// Adds a part to the scene; returns it instead when it is an invisible Glass part (only a Highlight
/// draws it) and the document does not keep invisible parts ([`Document::keep_invisible`]).
fn extract_part(document: &Document, referent: Ref, instance: &Instance, skeletons: &mut Skeletons, characters: &mut Characters, scene: &mut Scene) -> Option<Part> {
	let part = read_part(document, referent, instance, skeletons, characters, scene)?;
	// a shadow-only part is in the scene for its shadow alone, at any Transparency
	if part.shadow_only {
		if part.cast_shadow || document.keep_invisible {
			scene.parts.push(Arc::new(part));
		}
		return None;
	}
	let visible = part.transparency < 1.0 || !part.decals.is_empty();
	if visible || document.keep_invisible {
		scene.parts.push(Arc::new(part));
		return None;
	}
	(part.material == GLASS).then_some(part)
}

/// A part with what it holds; its lights and what it warns of go to `scene`.
fn read_part(document: &Document, referent: Ref, instance: &Instance, skeletons: &mut Skeletons, characters: &mut Characters, scene: &mut Scene) -> Option<Part> {
	let path = document.path_of(referent);
	let Some(cframe) = props::cframe(instance, "CFrame") else {
		scene.warnings.push(format!("{path}: no CFrame"));
		return None;
	};
	let size = part_size(instance);
	let class = instance.class.to_string();
	let mut texture = None;
	let mut vertex_color = Vec3::ONE;
	let geometry = match class.as_str() {
		"MeshPart" => match props::content(instance, &["MeshContent", "MeshId"]) {
			Some(mesh) => Geometry::MeshPart {
				mesh,
				initial_size: props::vec3(instance, "InitialSize", size),
				fidelity: props::enum_value(instance, "RenderFidelity", 0),
			},
			// a MeshPart r-engine's GeometryService made (a MeshPart among its parts: "If the input contained any MeshParts, then
			// the results will always be MeshParts") holds its mesh in REngineMesh, as a union does, in the part's frame at its
			// InitialSize; its UVs the main part's mesh's (rengine.rs, version 2)
			None if solid_mesh_data(instance, "REngineMesh").is_some() => Geometry::Union {
				asset: None,
				mesh_data: solid_mesh_data(instance, "REngineMesh"),
				initial_size: props::vec3(instance, "InitialSize", size),
				use_part_color: false,
				fidelity: props::enum_value(instance, "RenderFidelity", 0),
				smoothing: 0.0,
			},
			// A MeshPart without a mesh draws as a block (as Studio does).
			None => Geometry::Block,
		},
		// (a NegateOperation is drawn as its mesh too, tinted: NEGATE_TINT)
		"UnionOperation" | "IntersectOperation" | "PartOperation" | "NegateOperation" => Geometry::Union {
			// current Studio saves the union's asset as Content (a large place: 153 of 156 unions), older
			// files as AssetId
			asset: props::content(instance, &["Content", "AssetId"]),
			// newer files keep the mesh in MeshData2 (a shared string), unpublished unions in
			// SolidMeshHolder (union-sources "holed", "joined"); a result r-engine's GeometryService made in REngineMesh (its own
			// encoding, r_object_mesh::decode_union reads it), in the part's frame at its InitialSize
			mesh_data: ["MeshData", "MeshData2", "SolidMeshHolder", "REngineMesh"].iter().find_map(|name| solid_mesh_data(instance, name)),
			initial_size: props::vec3(instance, "InitialSize", size),
			use_part_color: props::bool(instance, "UsePartColor", false),
			fidelity: props::enum_value(instance, "RenderFidelity", 0),
			// Studio draws a result GeometryService made the same at every SmoothingAngle set on it: a block cut by a cylinder keeps
			// the sharp seam between the two, 26 degrees apart, at 0, 30 and 89 alike (Studio 0.751, Edit, the scene board's
			// csg-*-smoothing-*, two takes each within 2 of 255 of each other)
			smoothing: if instance.properties.contains_key(&rbx_dom_weak::ustr("REngineMesh")) { 0.0 } else { props::f32(instance, "SmoothingAngle", 0.0) },
		},
		"WedgePart" => Geometry::Wedge,
		"CornerWedgePart" => Geometry::CornerWedge,
		"TrussPart" => Geometry::Truss {
			style: truss_style(instance),
		},
		_ => match props::enum_value(instance, "Shape", 1) {
			0 => Geometry::Ball,
			2 => Geometry::Cylinder,
			3 => Geometry::Wedge,
			4 => Geometry::CornerWedge,
			_ => Geometry::Block,
		},
	};
	// a union without a mesh (only PhysicalConfigData, or ChildData2 sources: Studio does not re-solve
	// them) draws nothing in Studio (union-sources "chair-no-content", "suntemple-no-meshdata",
	// "holed-no-solid")
	if let Geometry::Union { asset: None, mesh_data: None, .. } = geometry {
		scene.warnings.push(format!("{path}: union without a mesh (not drawn, as in Studio)"));
		return None;
	}
	if class == "MeshPart" {
		texture = props::content(instance, &["TextureContent", "TextureID"]);
	}
	let character = characters.body_part(document, instance);
	// what it collides with: its saved data, or its shape for the view's sake should a mesh modifier
	// replace what it draws (scene::collision)
	let shape = (!matches!(geometry, Geometry::MeshPart { .. } | Geometry::Union { .. })).then(|| geometry.clone());
	let collision = Some(Arc::new(super::collision::of(instance, shape)));
	// a MeshPart showing an EditableMesh casts no shadow in a client (scene::is_editable_mesh_uri)
	let editable_mesh = matches!(&geometry, Geometry::MeshPart { mesh, .. } if super::is_editable_mesh_uri(mesh));
	// a TrussPart draws a box of whole segments (super::truss_box): the part is that box, where it draws it
	let seed = document.loaded_seed(referent).unwrap_or_else(|| super::part_seed(Vec3::from(cframe.translation), size));
	// (its children, lights and attachments, stay on the part's own CFrame)
	let (drawn_cframe, drawn_size) = match geometry {
		Geometry::Truss { .. } => {
			let (drawn, offset, axis, _) = super::truss_box(size);
			let mut along = Vec3::ZERO;
			along[axis] = offset;
			(cframe * Affine3A::from_translation(along), drawn)
		}
		_ => (cframe, size),
	};

	let (color, transparency) = drawn_look(instance, &geometry);
	let mut part = Part {
		path: path.clone(),
		class,
		cframe: drawn_cframe,
		size: drawn_size,
		geometry,
		color,
		material: props::enum_value(instance, "Material", 256),
		own_material: None,
		material_variant: material_variant_name(instance),
		transparency,
		reflectance: props::f32(instance, "Reflectance", 0.0),
		cast_shadow: props::bool(instance, "CastShadow", true) && !editable_mesh,
		shadow_only: shadow_only(instance),
		double_sided: props::bool(instance, "DoubleSided", false),
		texture: None,
		vertex_color,
		surface_appearance: None,
		decals: Vec::new(),
		surfaces: [
			props::enum_value(instance, "RightSurface", 0),
			props::enum_value(instance, "TopSurface", 0),
			props::enum_value(instance, "BackSurface", 0),
			props::enum_value(instance, "LeftSurface", 0),
			props::enum_value(instance, "BottomSurface", 0),
			props::enum_value(instance, "FrontSurface", 0),
		],
		skeleton: None,
		body_part: character.as_ref().map(|character| character.rig_type),
		composite: None,
		in_character: characters.holds(document, instance),
		blends_opaque: false,
		ripples: None,
		adorned: None,
		seed,
		collision,
		referent: Some(referent),
	};
	// Studio deforms only MeshParts saved with HasSkinnedMesh (skin-pose "flag-off")
	if matches!(part.geometry, Geometry::MeshPart { .. }) && props::bool(instance, "HasSkinnedMesh", false) {
		part.skeleton = skeletons.for_part(document, referent);
	}

	let is_mesh_capable = !matches!(part.geometry, Geometry::MeshPart { .. } | Geometry::Union { .. });
	let mut has_mesh_modifier = false;
	// whether its SpecialMesh is a FileMesh tagged NoFace (CollectionService): no_face_head
	let mut no_face_mesh = false;
	for &child_ref in instance.children() {
		let Some(child) = document.dom.get_by_ref(child_ref) else {
			continue;
		};
		match child.class.as_str() {
			// FileMesh, SpecialMesh's base class, draws as a SpecialMesh of MeshType FileMesh
			"SpecialMesh" | "FileMesh" | "BlockMesh" | "CylinderMesh" if is_mesh_capable && !has_mesh_modifier => {
				has_mesh_modifier = true;
				let mesh_type = match child.class.as_str() {
					"BlockMesh" => mesh_type::BLOCK_MESH,
					"CylinderMesh" => mesh_type::CYLINDER_MESH,
					"FileMesh" => mesh_type::FILE_MESH,
					// a file can store any number: only a CylinderMesh extracts as CYLINDER_MESH
					_ => match props::enum_value(child, "MeshType", mesh_type::HEAD) {
						value if props::enum_name("MeshType", value).is_some() => value,
						_ => mesh_type::UNKNOWN,
					},
				};
				let mesh = if mesh_type == mesh_type::FILE_MESH { props::content(child, &["MeshContent", "MeshId"]) } else { None };
				// a TextureId shows on a FileMesh alone, on a character's Head and on a part alone (studio-automation parity-inbox-155 "types2":
				// under an opaque image and a clear one, every other MeshType draws what it does without)
				texture = if mesh_type == mesh_type::FILE_MESH { props::content(child, &["TextureContent", "TextureId"]) } else { None };
				// each channel counts squared (render's `linear`), above 1 and below 0 too, on a ForceField as on any material. The
				// 1e4 is ours, as bright as can be in the least light: Studio looks the same from 256 to 3e38. One that is no finite number
				// counts 0 (render::recorded_vertex_color_tests). A character's Head holds each in a byte instead ([`head_vertex_color`], below)
				// It "determines the hue change of the FileMesh.TextureId of a FileMesh" (reference/engine/classes/DataModelMesh): a
				// BlockMesh and a CylinderMesh have no texture
				if !matches!(child.class.as_str(), "BlockMesh" | "CylinderMesh") {
					vertex_color = props::vec3(child, "VertexColor", Vec3::ONE).to_array().map(|channel| if channel.is_finite() { channel } else { 0.0 }).into();
				}
				no_face_mesh = mesh_type == mesh_type::FILE_MESH && super::follow::has_tag(child, "NoFace");
				part.geometry = Geometry::Special {
					mesh_type,
					mesh,
					scale: props::vec3(child, "Scale", Vec3::ONE),
					offset: props::vec3(child, "Offset", Vec3::ZERO),
				};
			}
			// a shadow-only part draws nothing: what covers its surface goes with it
			"SurfaceAppearance" | "Decal" | "Texture" if part.shadow_only => {}
			"Decal" | "Texture" if matches!(part.geometry, Geometry::Truss { .. }) => {}
			"SurfaceAppearance" => {
				let color_map = props::content(child, &["ColorMapContent", "ColorMap"]);
				part.surface_appearance = Some(SurfaceAppearance {
					alpha_mode: appearance_alpha_mode(child, color_map.as_deref()),
					color_map,
					normal_map: props::content(child, &["NormalMapContent", "NormalMap"]),
					metalness_map: props::content(child, &["MetalnessMapContent", "MetalnessMap"]),
					roughness_map: props::content(child, &["RoughnessMapContent", "RoughnessMap"]),
					texture_pack: props::content(child, &["TexturePackContent", "TexturePack"]),
					pixelated: pixelated(child),
					color: props::color(child, "Color", Vec3::ONE),
					emissive_mask: props::content(child, &["EmissiveMaskContent", "EmissiveMask"]),
					emissive_strength: props::f32(child, "EmissiveStrength", 1.0),
					emissive_tint: props::color(child, "EmissiveTint", Vec3::ONE),
				});
			}
			"Decal" | "Texture" => {
				let (image, surface) = (decal_image(child), decal_surface(child));
				if !shows(image.as_ref(), &surface) {
					continue;
				}
				part.decals.push(Decal {
					face: props::enum_value(child, "Face", 5),
					texture: image.unwrap_or_default(),
					color: props::color(child, "Color3", Vec3::ONE),
					transparency: props::transparency(child),
					z_index: props::i32(child, "ZIndex", 1),
					tiling: decal_tiling(child),
					uv_offset: props::vec2(child, "UVOffset", [0.0, 0.0]),
					uv_scale: props::vec2(child, "UVScale", [1.0, 1.0]),
					surface,
				});
			}
			"PointLight" | "SpotLight" | "SurfaceLight" => {
				if let Some(light) = read_light(document, child_ref, child, cframe, size) {
					scene.lights.push(light);
				}
			}
			// a Bone is an Attachment: lights on bones shine from them too
			"Attachment" | "Bone" => attachment_lights(document, child_ref, cframe * props::cframe(child, "CFrame").unwrap_or(Affine3A::IDENTITY), &mut scene.lights),
			_ => {}
		}
	}
	let own_material = part.material;
	part.material = mesh_material(&part, texture.is_some(), character.is_some(), character.is_some() && instance.name == "Head");
	part.own_material = (part.material != own_material).then_some(own_material);
	part.blends_opaque = own_material == FORCEFIELD && part.material != FORCEFIELD && matches!(part.geometry, Geometry::Special { mesh_type: mesh_type::FILE_MESH, .. });
	if no_face_head(no_face_mesh, character.as_deref(), instance.name.as_str()) {
		part.decals.clear();
	}
	part.texture = texture;
	part.vertex_color = if part.is_head() { head_vertex_color(vertex_color) } else { vertex_color.clamp(Vec3::splat(-1e4), Vec3::splat(1e4)) };
	if part.is_head()
		&& let Geometry::Special { mesh_type: kind @ mesh_type::FILE_MESH, mesh: None, .. } = &mut part.geometry
	{
		*kind = mesh_type::HEAD_WITHOUT_MESH;
	}
	if let Some(character) = &character {
		dress(&mut part, instance.name.as_str(), character);
	}
	Some(part)
}

/// A MaterialVariant among the place's, after what its TerrainDetails look like on the terrain's faces of it (one a face: the first).
/// It takes the place of one before it of its name and base material: of several, Studio uses the one made last, and a place's
/// are made in its file's order (measured, Studio 0.752, a server and its client: r-engine's
/// tools/parity/probes/loopback/material_variant_twins_place.luau).
fn add_material_variant(document: &Document, instance: &Instance, materials: &mut Materials) {
	let variant = read_material_variant(instance);
	let same = |other: &MaterialVariant| other.name == variant.name && other.base_material == variant.base_material;
	let mut earlier = materials.variants.iter().position(same);
	if earlier.is_some() {
		// The winning variant owns all three faces, including those without a detail.
		let details = [0, 1, 2].map(|face| super::terrain::detail_name(&variant.name, face));
		materials.variants.retain(|other| other.base_material != variant.base_material || !details.contains(&other.name));
		earlier = materials.variants.iter().position(same);
	}
	for detail in instance.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).filter(|child| child.class == "TerrainDetail") {
		let name = super::terrain::detail_name(&variant.name, props::enum_value(detail, "Face", 1));
		if !materials.variants.iter().any(|other| other.name == name && other.base_material == variant.base_material) {
			materials.variants.push(MaterialVariant { name, base_material: variant.base_material, ..read_material_variant(detail) });
		}
	}
	match earlier {
		Some(earlier) => materials.variants[earlier] = variant,
		None => materials.variants.push(variant),
	}
}

/// The materials a document lends. Only a model without a service lends loose MaterialVariants.
pub fn materials(document: &Document) -> Materials {
	if let Some(service) = document.material_service.and_then(|service| document.dom.get_by_ref(service)) {
		return read_material_service(document, service);
	}
	let mut materials = without_material_service(document);
	if document.is_place {
		return materials;
	}
	let mut stack = vec![document.dom.root_ref()];
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else {
			continue;
		};
		if instance.class == "MaterialVariant" && document.exported_variant(instance) {
			add_material_variant(document, instance, &mut materials);
		}
		stack.extend(instance.children().iter().rev().copied());
	}
	materials
}

/// A document's Lighting as an environment, if it has one.
pub fn environment(document: &Document) -> Option<Environment> {
	let lighting = document.lighting.and_then(|lighting| document.dom.get_by_ref(lighting))?;
	let mut environment = Environment::from_lighting(&document.dom, lighting);
	if let Some(camera) = document.current_camera().and_then(|camera| document.dom.get_by_ref(camera)) {
		environment.apply_camera(&document.dom, camera);
	}
	// the Terrain's Clouds belong to the place's look too
	environment.clouds = document.clouds().and_then(|clouds| document.dom.get_by_ref(clouds)).and_then(crate::scene::environment::Clouds::read);
	Some(environment)
}

/// The materials of a document without a MaterialService: a place gets the pre-2022 set, as the engine
/// loads it (materials-generation, the engine 0.747 on places written without the service: a PointLight's
/// mirror image 13 studs over a Metal floor 228 on 53 of 255, 347 x 180 px, against 224 on 53, 363 x 184
/// with the pre-2022 packs and 255 on 66, 274 x 134 with the 2022 ones; Ice 255 on 82, 250 x 125 against
/// 255 on 81, 233 x 134 and 224 on 83, 320 x 192; the fixture's 36 views within 2 / 8 of 255 on 56.9 /
/// 69.7 % of pixels with the 2022 packs, 66.0 / 80.7 % with the pre-2022 ones); a model or a script's
/// scene, which has no place of its own, the 2022 set every new place uses.
fn without_material_service(document: &Document) -> Materials {
	Materials { use_2022: !document.is_place, ..Materials::default() }
}

/// `MaterialService`: the generation, its MaterialVariants and the base material overrides.
fn read_material_service(document: &Document, service: &Instance) -> Materials {
	let mut materials = Materials { use_2022: uses_2022(service), ..Materials::default() };
	// depth first in file order (the last variant of a name and base material counts: add_material_variant)
	let mut stack: Vec<Ref> = service.children().iter().rev().copied().collect();
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else {
			continue;
		};
		if instance.class == "MaterialVariant" {
			add_material_variant(document, instance, &mut materials);
		}
		stack.extend(instance.children().iter().rev().copied());
	}
	if let Some(descriptor) = props::database().enums.get("Material") {
		for (name, value) in &descriptor.items {
			if let Some(variant) = props::string(service, &format!("{name}Name"))
				&& !variant.is_empty()
				&& variant != *name
			{
				materials.overrides.push((*value, variant));
			}
		}
	}
	materials
}

/// The materials that take no variant: Neon, Glass and ForceField. A client loads a MaterialVariant saved with one of them as its
/// BaseMaterial as a variant of Plastic (read back in a running client, 3d-surface/audit-variant-bases/2026-12-20-130311-0c7f0c), so a
/// part of that material finds no variant of the name and draws the material itself.
const NO_VARIANTS: [u32; 3] = [288, 1568, 1584];

fn read_material_variant(instance: &Instance) -> MaterialVariant {
	MaterialVariant {
		name: instance.name.clone(),
		base_material: Some(props::enum_value(instance, "BaseMaterial", 256)).filter(|base| !NO_VARIANTS.contains(base)).unwrap_or(256),
		color_map: props::content(instance, &["ColorMapContent", "ColorMap"]),
		normal_map: props::content(instance, &["NormalMapContent", "NormalMap"]),
		metalness_map: props::content(instance, &["MetalnessMapContent", "MetalnessMap"]),
		roughness_map: props::content(instance, &["RoughnessMapContent", "RoughnessMap"]),
		emissive_mask: props::content(instance, &["EmissiveMaskContent", "EmissiveMask"]),
		texture_pack: props::content(instance, &["TexturePackContent", "TexturePack"]),
		studs_per_tile: props::f32(instance, "StudsPerTile", 10.0),
		pattern: props::enum_value(instance, "MaterialPattern", 0),
		alpha_mode: props::enum_value(instance, "AlphaMode", 3),
		emissive_strength: props::f32(instance, "EmissiveStrength", 1.0),
		emissive_tint: props::color(instance, "EmissiveTint", Vec3::ONE),
	}
}

/// The lights on an attachment (or bone) at world CFrame `world` and on the attachments inside it, each
/// relative to the one it is in (13 of one game's 316 attack PointLights sit two attachments deep).
fn attachment_lights(document: &Document, referent: Ref, world: Affine3A, lights: &mut Vec<Light>) {
	let mut attachments = vec![(referent, world)];
	while let Some((attachment_ref, attachment)) = attachments.pop() {
		let Some(holder) = document.dom.get_by_ref(attachment_ref) else {
			continue;
		};
		for &child_ref in holder.children() {
			let Some(child) = document.dom.get_by_ref(child_ref) else {
				continue;
			};
			if matches!(child.class.as_str(), "Attachment" | "Bone") {
				attachments.push((child_ref, attachment * props::cframe(child, "CFrame").unwrap_or(Affine3A::IDENTITY)));
			} else if matches!(child.class.as_str(), "PointLight" | "SpotLight" | "SurfaceLight")
				&& let Some(mut light) = read_light(document, child_ref, child, attachment, Vec3::ZERO)
			{
				// a SurfaceLight has no face to shine from here: it is a SpotLight
				if light.kind == LightKind::Surface {
					light.kind = LightKind::Spot;
				}
				lights.push(light);
			}
		}
	}
}

/// The furthest any light reaches, in studs, whatever its Range.
const LIGHT_RANGE_MOST: f32 = 120.0;

fn read_light(document: &Document, referent: Ref, light: &Instance, cframe: Affine3A, part_size: Vec3) -> Option<Light> {
	if !props::bool(light, "Enabled", true) {
		return None;
	}
	let kind = match light.class.as_str() {
		"PointLight" => LightKind::Point,
		"SpotLight" => LightKind::Spot,
		_ => LightKind::Surface,
	};
	Some(Light {
		path: document.path_of(referent),
		kind,
		cframe,
		part_size,
		color: props::color(light, "Color", Vec3::ONE),
		brightness: props::f32(light, "Brightness", 1.0),
		range: {
			let range = props::f32(light, "Range", 8.0);
			if range > LIGHT_RANGE_MOST { LIGHT_RANGE_MOST } else { range }
		},
		angle: props::f32(light, "Angle", 90.0),
		face: props::enum_value(light, "Face", 5),
		shadows: props::bool(light, "Shadows", false),
		placed: false,
	})
}

#[cfg(test)]
mod tests {
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Content, NetAssetRef, SharedString, Variant};

	/// A place without a MaterialService draws the pre-2022 materials, as the engine loads it; one whose
	/// service says so, and a model, the 2022 ones.
	#[test]
	fn a_place_without_a_material_service_uses_the_pre_2022_materials() {
		let place = |service: Option<bool>| {
			let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
			dom.insert(workspace, InstanceBuilder::new("Part"));
			if let Some(use_2022) = service {
				dom.insert(root, InstanceBuilder::new("MaterialService").with_property("Use2022MaterialsXml", use_2022));
			}
			super::super::load::Document::new(dom)
		};
		for (service, use_2022) in [(None, false), (Some(true), true), (Some(false), false)] {
			let document = place(service);
			assert!(document.is_place);
			assert_eq!(super::extract(&document).materials.use_2022, use_2022, "a place, MaterialService.Use2022Materials {service:?}");
			assert_eq!(super::materials(&document).use_2022, use_2022, "lending its materials, MaterialService.Use2022Materials {service:?}");
		}
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("Folder"));
		let root = dom.root_ref();
		dom.insert(root, InstanceBuilder::new("Part"));
		let model = super::super::load::Document::new(dom);
		assert!(!model.is_place && super::extract(&model).materials.use_2022 && super::materials(&model).use_2022, "a model keeps the 2022 materials");
	}

	/// Only a ViewportFrame draws what it holds: a GUI object in the world (a game parks its map under a ViewportFrame
	/// in Workspace to take it out of the world) adds nothing to the world, whether it starts that way or a playback
	/// moves the map there, while a model file that is just a ViewportFrame shows what is in it.
	#[test]
	fn a_viewport_frames_content_is_not_in_the_world() {
		let names = |scene: &super::Scene| scene.parts.iter().map(|part| part.path.clone()).collect::<Vec<_>>();
		let part = |name: &str| InstanceBuilder::new("Part").with_name(name);
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
		dom.insert(workspace, part("Shown"));
		let frame = InstanceBuilder::new("ViewportFrame").with_child(part("Held")).with_child(InstanceBuilder::new("Folder").with_child(part("Deeper")));
		dom.insert(workspace, frame);
		dom.insert(workspace, InstanceBuilder::new("Frame").with_child(part("InAFrame")));
		assert_eq!(names(&super::extract(&super::super::load::Document::new(dom))), ["Workspace.Shown"]);

		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		dom.insert(root, InstanceBuilder::new("ViewportFrame").with_child(part("Held")));
		assert_eq!(names(&super::extract(&super::super::load::Document::new(dom))), ["ViewportFrame.Held"]);

		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		dom.insert(root, part("Map"));
		dom.insert(root, InstanceBuilder::new("ViewportFrame").with_name("Stash"));
		let mut document = super::super::load::Document::new(dom);
		let json = serde_json::json!({"time": 1.0, "actions": [{"at": 0.5, "parent": "Stash", "target": "Map"}]});
		let playback: super::super::playback::Playback = serde_json::from_value(json).expect("a playback");
		assert_eq!(names(&super::extract(&document)), ["Map"]);
		let undo = playback.resolve(&document).expect("resolved").apply_state(&mut document).expect("its state");
		assert_eq!(names(&super::extract(&document)), Vec::<String>::new());
		undo.restore(&mut document);
		assert_eq!(names(&super::extract(&document)), ["Map"]);
	}

	/// A place's Workspace children a playback takes away (to ReplicatedStorage, to nil) or parks under a GUI draw
	/// nothing, and one moved into another stays drawn once; in frames that keep a walk's stretches too.
	#[test]
	fn a_playback_takes_a_places_roots_out_of_the_world() {
		use super::{RootReuse, extract_reusing};
		let names = |scene: &super::Scene| {
			let mut names: Vec<_> = scene.parts.iter().map(|part| part.path.clone()).collect();
			names.sort();
			names
		};
		let part = |name: &str| InstanceBuilder::new("Part").with_name(name);
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
		for name in ["Stored", "Nilled", "Parked", "Moved", "Still", "Carrier", "Riding"] {
			dom.insert(workspace, part(name));
		}
		dom.insert(workspace, InstanceBuilder::new("Folder").with_name("Holder"));
		dom.insert(workspace, InstanceBuilder::new("ViewportFrame").with_name("Stash"));
		dom.insert(root, InstanceBuilder::new("ReplicatedStorage"));
		let mut document = super::super::load::Document::new(dom);
		let json = serde_json::json!({"time": 1.0, "actions": [
			{"at": 0.5, "parent": "ReplicatedStorage", "target": "Workspace.Stored"},
			{"at": 0.5, "parent": "", "target": "Workspace.Nilled"},
			{"at": 0.5, "parent": "Workspace.Stash", "target": "Workspace.Parked"},
			{"at": 0.5, "parent": "Workspace.Holder", "target": "Workspace.Moved"},
			{"at": 0.5, "parent": "Workspace.Carrier", "target": "Workspace.Riding"},
		]});
		let playback: super::super::playback::Playback = serde_json::from_value(json).expect("a playback");
		let resolved = playback.resolve(&document).expect("resolved");
		let before = ["Workspace.Carrier", "Workspace.Moved", "Workspace.Nilled", "Workspace.Parked", "Workspace.Riding", "Workspace.Still", "Workspace.Stored"];
		assert_eq!(names(&super::extract(&document)), before);
		let mut reuse = RootReuse::new(&document, &resolved.touched());
		let undo = resolved.apply_state(&mut document).expect("its state");
		let after = ["Workspace.Carrier", "Workspace.Carrier.Riding", "Workspace.Holder.Moved", "Workspace.Still"];
		assert_eq!(names(&super::extract(&document)), after);
		assert_eq!(names(&extract_reusing(&document, &mut reuse, &undo)), after);
		undo.restore(&mut document);
		assert_eq!(names(&super::extract(&document)), before);
		// a second frame takes the kept stretches
		let undo = resolved.apply_state(&mut document).expect("its state");
		assert_eq!(names(&extract_reusing(&document, &mut reuse, &undo)), after);
		undo.restore(&mut document);
	}

	#[test]
	fn a_place_follows_screens_in_its_recorded_player_gui_in_either_service_order() {
		use super::{RootReuse, extract_reusing};

		for gui_first in [true, false] {
			let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
			dom.insert(workspace, InstanceBuilder::new("Folder").with_name("Stage"));
			let starter = dom.insert(root, InstanceBuilder::new("StarterGui"));
			dom.insert(starter, InstanceBuilder::new("ScreenGui").with_name("Template"));
			let services = if gui_first { ["PlayerGui", "Players"] } else { ["Players", "PlayerGui"] };
			for class in services {
				let service = dom.insert(root, InstanceBuilder::new(class));
				if class == "PlayerGui" {
					let folder = dom.insert(service, InstanceBuilder::new("Folder").with_name("Layer"));
					dom.insert(folder, InstanceBuilder::new("Part").with_name("Hidden"));
					dom.insert(service, InstanceBuilder::new("ScreenGui").with_name("Hud"));
				}
			}
			let storage = dom.insert(root, InstanceBuilder::new("ReplicatedStorage"));
			dom.insert(storage, InstanceBuilder::new("ScreenGui").with_name("Fade"));
			let mut document = super::super::load::Document::new(dom);
			assert!(document.starter_guis().is_empty());
			let playback: super::super::playback::Playback = serde_json::from_value(serde_json::json!({"actions": [
				{"at": 0.5, "target": "ReplicatedStorage.Fade", "parent": "PlayerGui.Layer"},
				{"at": 1.0, "target": "ReplicatedStorage.Fade", "parent": ""}
			]})).unwrap();
			let mut reuse = RootReuse::new(&document, &playback.resolve_at(&document, 2.0).unwrap().touched());
			for (time, shown) in [(0.0, false), (0.6, true), (1.1, false), (0.6, true)] {
				let undo = playback.resolve_at(&document, time).unwrap().apply_state(&mut document).unwrap();
				for scene in [super::extract(&document), extract_reusing(&document, &mut reuse, &undo)] {
					assert!(scene.parts.is_empty());
					assert_eq!(scene.guis.len(), if shown { 2 } else { 1 });
					assert!(scene.guis.iter().any(|gui| gui.path == "PlayerGui.Hud"));
					assert_eq!(scene.guis.iter().any(|gui| gui.path == "PlayerGui.Layer.Fade"), shown);
				}
				undo.restore(&mut document);
			}
			document.select("Workspace.Stage").unwrap();
			assert!(super::extract(&document).guis.is_empty());
		}
	}

	#[test]
	fn a_parked_map_can_become_a_workspace_root() {
		use super::{RootReuse, extract_reusing};
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
		dom.insert(workspace, InstanceBuilder::new("Folder").with_name("Stage"));
		let storage = dom.insert(root, InstanceBuilder::new("ReplicatedStorage"));
		let map = dom.insert(storage, InstanceBuilder::new("Model").with_name("Map"));
		dom.insert(map, InstanceBuilder::new("Part").with_name("Floor"));
		let mut document = super::super::load::Document::new(dom);
		let playback: super::super::playback::Playback = serde_json::from_value(serde_json::json!({"actions": [
			{"at": 0.5, "target": "ReplicatedStorage.Map", "parent": "Workspace"},
			{"at": 1.0, "target": "ReplicatedStorage.Map", "parent": "Workspace.Stage"},
			{"at": 1.5, "target": "ReplicatedStorage.Map", "parent": ""}
		]})).unwrap();
		let mut reuse = RootReuse::new(&document, &playback.resolve_at(&document, 2.0).unwrap().touched());
		for (time, path) in [(0.0, None), (0.6, Some("Workspace.Map.Floor")), (1.1, Some("Workspace.Stage.Map.Floor")), (1.6, None), (0.6, Some("Workspace.Map.Floor"))] {
			let undo = playback.resolve_at(&document, time).unwrap().apply_state(&mut document).unwrap();
			for scene in [super::extract(&document), extract_reusing(&document, &mut reuse, &undo)] {
				assert_eq!(scene.parts.iter().map(|part| part.path.as_str()).collect::<Vec<_>>(), path.into_iter().collect::<Vec<_>>());
			}
			undo.restore(&mut document);
			assert!(super::extract(&document).parts.is_empty());
		}
		document.select("Workspace.Stage").unwrap();
		let undo = playback.resolve_at(&document, 0.6).unwrap().apply_state(&mut document).unwrap();
		assert!(super::extract(&document).parts.is_empty());
		undo.restore(&mut document);
	}

	#[test]
	fn a_detached_grandchild_can_join_workspace_beside_terrain_and_camera() {
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
		dom.insert(workspace, InstanceBuilder::new("Terrain"));
		dom.insert(workspace, InstanceBuilder::new("Camera"));
		let stage = dom.insert(workspace, InstanceBuilder::new("Folder").with_name("Stage"));
		let model = dom.insert(stage, InstanceBuilder::new("Model").with_name("Lift"));
		dom.insert(model, InstanceBuilder::new("Part").with_name("Floor"));
		let rider = dom.insert(workspace, InstanceBuilder::new("Part").with_name("Rider"));
		let mut document = super::super::load::Document::new(dom).copy();
		let playback: super::super::playback::Playback = serde_json::from_value(serde_json::json!({"actions": [
			{"at": 0.5, "target": "Workspace.Stage.Lift", "parent": ""},
			{"at": 1.0, "target": "Workspace.Stage.Lift", "parent": "Workspace"},
			{"at": 1.0, "target": "Workspace.Rider", "parent": "Workspace.Stage.Lift"}
		]})).unwrap();
		let undo = playback.resolve_at(&document, 0.6).unwrap().apply_state(&mut document).unwrap();
		assert_eq!(document.held_roots(), [stage, rider]);
		assert_eq!(super::extract(&document).parts.len(), 1);
		undo.restore(&mut document);
		let undo = playback.resolve_at(&document, 1.1).unwrap().apply_state(&mut document).unwrap();
		assert_eq!(document.held_roots(), [stage, model]);
		assert_eq!(super::extract(&document).parts.len(), 2);
		undo.restore(&mut document);
		assert_eq!(document.held_roots(), [stage, rider]);
		// If the same model was registered after loading, it already has a walk.
		document.roots.push(model);
		let undo = playback.resolve_at(&document, 1.1).unwrap().apply_state(&mut document).unwrap();
		assert_eq!(document.held_roots(), [stage, model]);
		undo.restore(&mut document);
	}

	#[test]
	fn a_late_material_service_displaces_cached_loose_variants() {
		use crate::scene::typed_delta::TypedDeltaFrame;
		let variant = InstanceBuilder::new("MaterialVariant").with_name("Loose").with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(256));
		let folder = InstanceBuilder::new("Folder").with_child(variant);
		let mut live = crate::scene::live::Live::new();
		live.push_typed(TypedDeltaFrame { file_roots: vec![folder], frames: vec![0.0], ..Default::default() }).unwrap();
		assert!(live.frame().unwrap().materials.variant(256, "Loose").is_some());

		let service = InstanceBuilder::new("MaterialService").with_property("PlasticName", "Loose");
		live.push_typed(TypedDeltaFrame { frame: 1, time: 0.1, file_roots: vec![service], frames: vec![0.1], ..Default::default() }).unwrap();
		let materials = &live.frame().unwrap().materials;
		assert!(materials.variant(256, "Loose").is_none());
		assert!(materials.variant(256, "").is_none());
	}

	/// A recording can have a MaterialService without a Workspace root. A variant elsewhere cannot
	/// supply a missing override (MaterialService:GetMaterialVariant), even when it has the right base.
	#[test]
	fn a_recording_takes_variants_only_from_its_service() {
		use crate::scene::typed_delta::TypedDeltaFrame;
		let variant = |name: &str| InstanceBuilder::new("MaterialVariant").with_name(name).with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(256));
		let service = InstanceBuilder::new("MaterialService").with_property("PlasticName", "Missing").with_child(variant("Kept"));
		let folder = InstanceBuilder::new("Folder").with_child(variant("Missing"));
		let mut live = crate::scene::live::Live::new();
		live.push_typed(TypedDeltaFrame { file_roots: vec![service, folder], frames: vec![0.0], ..Default::default() }).unwrap();
		let materials = live.scene().unwrap().materials;
		assert!(materials.variant(256, "Kept").is_some());
		assert!(materials.variant(256, "").is_none());
		assert!(materials.variant(256, "Missing").is_none());
	}

	#[test]
	fn a_model_setting_brings_only_its_own_exported_variants() {
		let document = |name: &str, class: &str| {
			let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let variant = InstanceBuilder::new("MaterialVariant").with_name(name).with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(256));
			dom.insert(root, InstanceBuilder::new(class).with_child(variant));
			super::super::load::Document::new(dom)
		};
		let mut place = document("Stray", "Workspace");
		let mut model = document("Exported", "Model");
		assert!(super::materials(&place).variants.is_empty(), "a place without a service lends no variants");
		assert!(super::materials(&model).variant(256, "Exported").is_some());
		place.add_setting(&model, None);
		let materials = super::extract(&place.copy()).materials;
		assert!(materials.variant(256, "Exported").is_some());
		assert!(materials.variant(256, "Stray").is_none());
		model.add_setting(&document("Stray", "Workspace"), None);
		let materials = super::extract(&model).materials;
		assert!(materials.variant(256, "Exported").is_some());
		assert!(materials.variant(256, "Stray").is_none());
	}

	/// A variant saved with Neon, Glass or ForceField as its BaseMaterial is one of Plastic, as a client loads it
	/// (studio-automation 3d-surface/audit-variant-bases/2026-12-20-130311-0c7f0c: its BaseMaterial reads Plastic), so only a
	/// Plastic part finds it; a variant of Wood stays Wood's.
	#[test]
	fn neon_glass_and_forcefield_take_no_variant() {
		let (plastic, wood) = (256, 512);
		for (saved, loaded) in [(288, plastic), (1568, plastic), (1584, plastic), (wood, wood)] {
			let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let service = dom.insert(root, InstanceBuilder::new("MaterialService"));
			dom.insert(service, InstanceBuilder::new("MaterialVariant").with_name("Own").with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(saved)));
			let materials = super::materials(&super::super::load::Document::new(dom));
			for part in [288, 1568, 1584, plastic, wood] {
				assert_eq!(materials.variant(part, "Own").is_some(), part == loaded, "a variant saved for {saved}, on a part of {part}");
			}
		}
	}

	use crate::scene::Geometry;
	use crate::scene::build::ModelBuilder;

	/// A union with the given geometry properties; returns its extracted geometry, if drawn.
	fn union(properties: Vec<(&str, Variant)>) -> Option<Geometry> {
		let mut model = ModelBuilder::new("Test");
		let root = model.model;
		let mut builder = InstanceBuilder::new("UnionOperation").with_name("Union").with_property("PhysicalConfigData", Variant::SharedString(SharedString::new(b"CSGPHS".to_vec())));
		for (name, value) in properties {
			builder = builder.with_property(name, value);
		}
		model.child(root, builder);
		let scene = super::extract(&model.into_document());
		scene.parts.into_iter().next().map(|part| part.geometry.clone())
	}

	#[test]
	fn layered_clothing_is_said_to_be_unfitted_once() {
		let scene = |items: &[(&str, bool)]| {
			let mut model = ModelBuilder::new("Avatar");
			let root = model.model;
			for (name, enabled) in items {
				let accessory = model.child(root, InstanceBuilder::new("Accessory").with_name(*name));
				let handle = model.child(accessory, InstanceBuilder::new("MeshPart").with_name("Handle"));
				model.child(handle, InstanceBuilder::new("WrapLayer").with_property("Enabled", *enabled));
			}
			super::extract(&model.into_document()).warnings.into_iter().filter(|warning| warning.contains("layered clothing")).collect::<Vec<_>>()
		};
		// one line, naming the first item and counting the rest
		let warnings = scene(&[("Jacket", true), ("Trousers", true), ("Off", false)]);
		assert_eq!(warnings, ["2 layered clothing items (Avatar.Jacket and 1 more) not fitted to the body as Roblox fits it: r-object draws them as made, so they may hide inside the body or stand off it"]);
		let warnings = scene(&[("Jacket", true)]);
		assert_eq!(warnings, ["Avatar.Jacket: layered clothing not fitted to the body as Roblox fits it: r-object draws it as made, so it may hide inside the body or stand off it"]);
		assert!(scene(&[("Off", false)]).is_empty());
	}

	/// A SpecialMesh shows its texture as a FileMesh alone: under any other MeshType, one that Enum.MeshType doesn't have included, it
	/// has none (studio-automation parity-inbox-155 "types2", two takes that are alike: TextureId on every MeshType, R15, R6 and alone).
	#[test]
	fn a_specialmesh_shows_its_texture_as_a_file_mesh_alone() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::{Content, ContentId, Enum};

		for mesh_type in 0..=13 {
			for name in ["Head", "Hat"] {
				for by_content in [false, true] {
					let mut model = ModelBuilder::new("Rig");
					let root = model.model;
					model.child(root, InstanceBuilder::new("Humanoid"));
					let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
					let mesh = InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(mesh_type));
					let image = "rbxasset://textures/face.png";
					model.child(part, if by_content { mesh.with_property("TextureContent", Content::from_uri(image)) } else { mesh.with_property("TextureId", ContentId::from(image)) });
					let scene = super::extract(&model.into_document());
					assert_eq!(scene.parts[0].texture.is_some(), mesh_type == super::mesh_type::FILE_MESH, "MeshType {mesh_type} on a {name}");
				}
			}
		}
	}

	/// A FileMesh without a MeshId draws nothing on a character's Head, R15 and R6, and its cube on any other part (studio-automation parity-inbox-158
	/// "order", two takes that are alike: with a texture and without one, the Heads leave neither a mesh nor a shadow).
	#[test]
	fn a_heads_file_mesh_without_a_mesh_draws_nothing() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::{ContentId, Enum};

		for rig in [None, Some(0), Some(1)] {
			for name in ["Head", "Hat"] {
				for (mesh, texture) in [(false, false), (false, true), (true, false), (true, true)] {
					let mut model = ModelBuilder::new("Rig");
					let root = model.model;
					if let Some(rig) = rig {
						model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)));
					}
					let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
					let mut special = InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(super::mesh_type::FILE_MESH));
					if mesh {
						special = special.with_property("MeshId", ContentId::from("rbxasset://avatar/heads/head.mesh"));
					}
					if texture {
						special = special.with_property("TextureId", ContentId::from("rbxasset://textures/face.png"));
					}
					model.child(part, special);
					let scene = super::extract(&model.into_document());
					let nothing = rig.is_some() && name == "Head" && !mesh;
					assert_eq!(super::mesh_type::draws_nothing(&scene.parts[0].geometry), nothing, "{name}, rig {rig:?}, a mesh: {mesh}, a texture: {texture}");
				}
			}
		}
	}

	/// A Head's VertexColor wraps as a byte does however far below 0 it is; on another part it stops at -1e4 and 1e4.
	#[test]
	fn a_heads_vertex_color_wraps_past_ten_thousand_too() {
		use crate::scene::build::PartSpec;
		use glam::Vec3;
		use rbx_dom_weak::types::Vector3;

		let read = |name: &str, channels: Vec3| {
			let mut model = ModelBuilder::new("Rig");
			let root = model.model;
			model.child(root, InstanceBuilder::new("Humanoid"));
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			model.child(part, InstanceBuilder::new("SpecialMesh").with_property("VertexColor", Vector3::new(channels.x, channels.y, channels.z)));
			super::extract(&model.into_document()).parts[0].vertex_color
		};
		// (-12345.6 is -12345.599609375 as a float: -3160474 in 256ths, 102 as a byte)
		for (channels, bytes) in [([-12345.6, -10000.3, -70001.25], [102.0, 179.0, 192.0]), ([1.5, -0.5, 0.5], [255.0, 128.0, 128.0]), ([-1e10, 3e38, -3e38], [0.0, 255.0, 0.0]), ([f32::NAN, f32::INFINITY, 1.0], [0.0, 0.0, 255.0])] {
			assert_eq!(read("Head", channels.into()), Vec3::from(bytes) / 255.0, "{channels:?}");
		}
		assert_eq!(read("Hat", Vec3::new(-12345.6, 2.0, 3e38)), Vec3::new(-1e4, 2.0, 1e4));
	}

	#[test]
	fn body_parts_follow_the_rig_type() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::Enum;

		let scene = |rig_type: Option<u32>, humanoid: &str| {
			let mut model = ModelBuilder::new("Rig");
			let root = model.model;
			for name in ["Torso", "UpperTorso", "Head", "Handle"] {
				model.part(&PartSpec { name: name.into(), ..Default::default() });
			}
			let mut builder = InstanceBuilder::new(humanoid).with_name("Humanoid");
			if let Some(rig_type) = rig_type {
				builder = builder.with_property("RigType", Enum::from_u32(rig_type));
			}
			model.child(root, builder);
			let scene = super::extract(&model.into_document());
			scene.parts.into_iter().map(|part| (part.path.rsplit('.').next().unwrap_or_default().to_string(), part.body_part, part.geometry.clone())).collect::<Vec<_>>()
		};
		// R6 by default: Torso and Head are limbs, the Torso drawn as Studio's rounded torso mesh
		let r6 = scene(None, "Humanoid");
		assert_eq!(r6.iter().filter(|(_, body, _)| *body == Some(0)).map(|(name, ..)| name.as_str()).collect::<Vec<_>>(), ["Torso", "Head"]);
		assert!(matches!(&r6[0].2, Geometry::MeshPart { mesh, .. } if mesh.ends_with("torso.mesh")));
		let r15 = scene(Some(1), "Humanoid");
		assert_eq!(r15.iter().filter(|(_, body, _)| *body == Some(1)).map(|(name, ..)| name.as_str()).collect::<Vec<_>>(), ["UpperTorso", "Head"]);
		assert!(matches!(r15[0].2, Geometry::Block));
		// an AnimationController named Humanoid is no Humanoid
		assert!(scene(None, "AnimationController").iter().all(|(_, body, _)| body.is_none()));
	}

	/// A TrussPart is the box it draws (super::truss_box): whole 2-stud segments from the negative end of its longest
	/// side, 2 x 2 across, one centred segment when it is shorter; its Style is read from the name files keep it
	/// under ("style") as well as from "Style", and a number Enum.Style doesn't have is AlternatingSupports, as a client reads 3, 10 and 1009
	/// (studio-automation fleet-1224/review-ro-rec truss-styles of 2026-12-25, two takes).
	#[test]
	fn a_truss_is_the_box_of_its_segments() {
		use crate::scene::build::PartSpec;
		use glam::{Affine3A, Vec3};
		use rbx_dom_weak::types::Enum;

		let mut model = ModelBuilder::new("Trusses");
		let at = Affine3A::from_translation(Vec3::new(1.0, 10.0, -3.0));
		let tall = model.part(&PartSpec { class: "TrussPart", name: "Tall".into(), size: Vec3::new(2.0, 4.9, 2.0), cframe: at, ..Default::default() });
		model.set(tall, "style", Enum::from_u32(2));
		let long = model.part(&PartSpec { class: "TrussPart", name: "Long".into(), size: Vec3::new(5.0, 1.0, 3.0), cframe: at, ..Default::default() });
		model.set(long, "Style", Enum::from_u32(1));
		model.part(&PartSpec { class: "TrussPart", name: "Short".into(), size: Vec3::new(2.0, 0.5, 2.0), cframe: at, ..Default::default() });
		for (name, style) in [("Unknown", 7), ("Furthest", u32::MAX)] {
			let unknown = model.part(&PartSpec { class: "TrussPart", name: name.into(), size: Vec3::new(2.0, 8.0, 2.0), cframe: at, ..Default::default() });
			model.set(unknown, "style", Enum::from_u32(style));
		}
		let scene = super::extract(&model.into_document());
		let part = |name: &str| scene.parts.iter().find(|part| part.path.ends_with(name)).expect(name);
		for unknown in ["Unknown", "Furthest"] {
			assert_eq!(part(unknown).geometry, Geometry::Truss { style: 0 }, "{unknown}");
		}
		let tall = part("Tall");
		assert_eq!((tall.size, tall.geometry.clone()), (Vec3::new(2.0, 4.0, 2.0), Geometry::Truss { style: 2 }));
		assert!(Vec3::from(tall.cframe.translation).distance(Vec3::new(1.0, 9.55, -3.0)) < 1e-5, "{:?}", tall.cframe.translation);
		let long = part("Long");
		assert_eq!((long.size, long.geometry.clone()), (Vec3::new(4.0, 2.0, 2.0), Geometry::Truss { style: 1 }));
		assert!(Vec3::from(long.cframe.translation).distance(Vec3::new(0.5, 10.0, -3.0)) < 1e-5, "{:?}", long.cframe.translation);
		let short = part("Short");
		assert_eq!((short.size, Vec3::from(short.cframe.translation)), (Vec3::splat(2.0), Vec3::new(1.0, 10.0, -3.0)));
		assert_eq!(super::super::truss_box(Vec3::new(2.0, 4.0, 4.0)), (Vec3::new(2.0, 4.0, 2.0), 0.0, 1, 2));
		assert_eq!(super::super::truss_box(Vec3::new(3.0, 3.0, 3.0)), (Vec3::splat(2.0), -0.5, 0, 1));
		assert_eq!(super::super::truss_box(Vec3::new(2.0, 2.0, 7.0)), (Vec3::new(2.0, 2.0, 6.0), -0.5, 2, 3));
	}

	/// A client's trusses just short of an even length: 0.01 studs or less short they draw the segment that doesn't quite fit, from the
	/// same end, 0.011 and more short they don't.
	/// Source: studio-automation recording fleet-1224-worldtext/truss-1 truss-fine, truss-far (56 trusses from 400 studs above)
	#[test]
	fn a_truss_a_hundredth_short_of_a_segment_draws_it_as_recorded() {
		use glam::Vec3;

		for even in [4.0f32, 6.0, 8.0, 20.0] {
			for (short, whole) in [(0.015, false), (0.013, false), (0.011, false), (0.01, true), (0.009, true), (0.005, true), (0.001, true), (0.0005, true)] {
				for axis in 0..3 {
					let mut size = Vec3::splat(2.0);
					size[axis] = even - short;
					let (drawn, offset, along, segments) = super::super::truss_box(size);
					let length = if whole { even } else { even - 2.0 };
					assert_eq!((drawn[axis], along, segments), (length, axis, (length / 2.0) as u32), "{size}");
					assert!((offset - (length - size[axis]) / 2.0).abs() < 1e-5, "{size}: {offset}");
				}
			}
		}
	}

	#[test]
	fn highlights_cover_their_adornee() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::Color3;

		let mut model = ModelBuilder::new("Lit");
		let root = model.model;
		let group = model.child(root, InstanceBuilder::new("Model").with_name("Group"));
		let a = model.part(&PartSpec { name: "A".into(), ..Default::default() });
		let b = model.part(&PartSpec { name: "B".into(), ..Default::default() });
		let c = model.part(&PartSpec { name: "C".into(), ..Default::default() });
		model.dom.transfer_within(a, group);
		model.dom.transfer_within(b, group);
		model.child(group, InstanceBuilder::new("Highlight").with_property("OutlineColor", Color3::new(0.0, 0.0, 0.0)));
		let adorning = model.child(root, InstanceBuilder::new("Highlight").with_name("Elsewhere"));
		model.set(adorning, "Adornee", c);
		model.child(root, InstanceBuilder::new("Highlight").with_name("Off").with_property("Enabled", false));
		let scene = super::extract(&model.into_document());
		assert_eq!(scene.highlights.len(), 2);
		let names = |highlight: &crate::scene::Highlight| highlight.parts.iter().map(|&index| scene.parts[index].path.rsplit('.').next().unwrap_or_default().to_string()).collect::<Vec<_>>();
		assert_eq!(names(&scene.highlights[0]), ["A", "B"]);
		assert_eq!(scene.highlights[0].outline_color, glam::Vec3::ZERO);
		assert_eq!(names(&scene.highlights[1]), ["C"]);
		assert_eq!(scene.highlights[1].fill_transparency, 0.5);
	}

	/// Only parts that draw opaque, and Glass at any Transparency, take a Highlight (vfx-highlight-transparent), and
	/// none of the ForceField material (the scene board's cross/forcefield-highlight)
	#[test]
	fn highlights_skip_see_through_parts() {
		use crate::scene::build::PartSpec;

		let mut model = ModelBuilder::new("Lit");
		let root = model.model;
		for (name, transparency, material) in [("Opaque", 0.0, 256), ("Faint", 0.01, 256), ("Half", 0.5, 256), ("Below", -0.5, 256), ("Glass", 0.5, 1568), ("ForceField", 0.0, super::FORCEFIELD)] {
			model.part(&PartSpec { name: name.into(), transparency, material, ..Default::default() });
		}
		model.child(root, InstanceBuilder::new("Highlight"));
		let lone = model.part(&PartSpec { name: "Lone".into(), transparency: 0.5, ..Default::default() });
		model.child(lone, InstanceBuilder::new("Highlight"));
		let scene = super::extract(&model.into_document());
		assert_eq!(scene.highlights.len(), 1);
		let names: Vec<&str> = scene.highlights[0].parts.iter().map(|&index| scene.parts[index].path.rsplit('.').next().unwrap_or_default()).collect();
		assert_eq!(names, ["Opaque", "Faint", "Below", "Glass"]);
	}

	/// A light two attachments deep in a part sits at part · outer · inner, as Studio places
	/// attachments in attachments
	#[test]
	fn lights_in_attachments_in_attachments() {
		use crate::scene::build::{PartSpec, cframe};

		let mut model = ModelBuilder::new("Lit");
		let part = model.part(&PartSpec { name: "Carrier".into(), cframe: glam::Affine3A::from_translation(glam::Vec3::new(10.0, 0.0, 0.0)), transparency: 1.0, ..Default::default() });
		let outer = model.child(part, InstanceBuilder::new("Attachment").with_name("Outer").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::Y))));
		let inner = model.child(outer, InstanceBuilder::new("Attachment").with_name("Inner").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::Z * 2.0))));
		model.child(inner, InstanceBuilder::new("PointLight").with_name("Light"));
		let scene = super::extract(&model.into_document());
		assert_eq!(scene.lights.len(), 1);
		assert_eq!(glam::Vec3::from(scene.lights[0].cframe.translation), glam::Vec3::new(10.0, 1.0, 2.0));
	}

	/// A light on a Bone (an Attachment) shines from it, and one on a bone inside another from both
	#[test]
	fn lights_on_bones() {
		use crate::scene::build::{PartSpec, cframe};

		let mut model = ModelBuilder::new("Rig");
		let part = model.part(&PartSpec { name: "Body".into(), cframe: glam::Affine3A::from_translation(glam::Vec3::new(0.0, 5.0, 0.0)), ..Default::default() });
		let arm = model.child(part, InstanceBuilder::new("Bone").with_name("Arm").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::X))));
		let hand = model.child(arm, InstanceBuilder::new("Bone").with_name("Hand").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::X * 2.0))));
		model.child(arm, InstanceBuilder::new("PointLight").with_name("Glow"));
		model.child(hand, InstanceBuilder::new("SpotLight").with_name("Torch"));
		let scene = super::extract(&model.into_document());
		let mut placed: Vec<glam::Vec3> = scene.lights.iter().map(|light| glam::Vec3::from(light.cframe.translation)).collect();
		placed.sort_by(|a, b| a.x.total_cmp(&b.x));
		assert_eq!(placed, [glam::Vec3::new(1.0, 5.0, 0.0), glam::Vec3::new(3.0, 5.0, 0.0)]);
	}

	/// An attachment under a Model (not in a part) lights from the model's pivot: its PrimaryPart's
	/// CFrame once it has one, else its WorldPivotData (a 0.747 client's PointLight 10 studs from the
	/// parts' box, at the pivot)
	#[test]
	fn lights_on_model_attachments() {
		use crate::scene::build::cframe;
		use rbx_dom_weak::types::{Variant, Vector3};

		let place = |primary: bool| {
			let mut model = ModelBuilder::new("Effect");
			let group = model.child(model.model, InstanceBuilder::new("Model").with_name("Group").with_property("WorldPivotData", Variant::OptionalCFrame(Some(cframe(glam::Affine3A::from_translation(glam::Vec3::new(-8.0, 3.0, 0.0)))))));
			let mut parts = Vec::new();
			for (x, y) in [(6.0f32, 1.0f32), (12.0, 3.0)] {
				parts.push(model.child(group, InstanceBuilder::new("Part").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::new(x, y, 0.0)))).with_property("Size", Vector3::new(1.0, 1.0, 1.0))));
			}
			if primary {
				model.set(group, "PrimaryPart", Variant::Ref(parts[1]));
			}
			let folder = model.child(group, InstanceBuilder::new("Folder"));
			let attachment = model.child(folder, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(glam::Affine3A::from_translation(glam::Vec3::Z * 2.0))));
			model.child(attachment, InstanceBuilder::new("PointLight"));
			let scene = super::extract(&model.into_document());
			assert_eq!(scene.lights.len(), 1);
			glam::Vec3::from(scene.lights[0].cframe.translation)
		};
		assert_eq!(place(false), glam::Vec3::new(-8.0, 3.0, 2.0));
		assert_eq!(place(true), glam::Vec3::new(12.0, 3.0, 2.0));
	}

	/// An attachment under a Model, or a Folder in one, stands on the model's pivot as a 0.747 client
	/// draws it (particles, a light and a beam on such attachments, and their WorldPosition): the
	/// PrimaryPart's CFrame times its PivotOffset, else WorldPivotData turned as it is, else the centre
	/// of the box the parts fill; under a Folder outside any model, the world's.
	#[test]
	fn model_attachments_stand_on_the_models_pivot() {
		use crate::scene::build::cframe;
		use glam::{Affine3A, Vec3};
		use rbx_dom_weak::types::{Variant, Vector3};

		let mut model = ModelBuilder::new("Probe");
		let group = |model: &mut ModelBuilder, name: &str, pivot: Option<Affine3A>| {
			let group = model.child(model.model, InstanceBuilder::new("Model").with_name(name).with_property("WorldPivotData", Variant::OptionalCFrame(pivot.map(cframe))));
			let parts: Vec<_> = [-3.0f32, 3.0]
				.into_iter()
				.map(|x| model.child(group, InstanceBuilder::new("Part").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(x, 40.0, 0.0)))).with_property("Size", Vector3::new(1.0, 1.0, 1.0))))
				.collect();
			(group, parts)
		};
		let attach = |model: &mut ModelBuilder, parent, x: f32| model.child(parent, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(x, 2.0, 0.0)))));
		let pivot = Affine3A::from_translation(Vec3::new(-8.0, 40.0, 0.0));
		let (plain, _) = group(&mut model, "Plain", Some(pivot));
		let a_plain = attach(&mut model, plain, -4.0);
		let (turned, _) = group(&mut model, "Turned", Some(pivot * Affine3A::from_rotation_y(90f32.to_radians())));
		let a_turned = attach(&mut model, turned, 3.0);
		let (primary, parts) = group(&mut model, "Primary", Some(pivot));
		model.set(primary, "PrimaryPart", Variant::Ref(parts[1]));
		model.set(parts[1], "PivotOffset", cframe(Affine3A::from_translation(Vec3::new(0.0, 0.0, 4.0))));
		let a_primary = attach(&mut model, primary, 0.0);
		let (bare, _) = group(&mut model, "NoPivot", None);
		let a_bare = attach(&mut model, bare, -6.0);
		let (deep, _) = group(&mut model, "Deep", Some(pivot));
		let outer = model.child(deep, InstanceBuilder::new("Folder"));
		let inner = model.child(outer, InstanceBuilder::new("Folder"));
		let a_deep = attach(&mut model, inner, 8.0);
		let root = model.dom.root_ref();
		let loose = model.child(root, InstanceBuilder::new("Folder"));
		let a_loose = attach(&mut model, loose, 2.0);
		// a Folder in Workspace (a Model by class) holds its attachment in the world's frame too
		let workspace = model.child(root, InstanceBuilder::new("Workspace"));
		model.child(workspace, InstanceBuilder::new("Part").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(50.0, 0.0, 0.0)))).with_property("Size", Vector3::new(1.0, 1.0, 1.0)));
		let in_workspace = model.child(workspace, InstanceBuilder::new("Folder"));
		let a_workspace = attach(&mut model, in_workspace, 2.0);
		let document = model.into_document();
		let at = |attachment| {
			let world = Vec3::from(crate::scene::beams::world_cframe(&document, attachment).unwrap().translation);
			(world * 1000.0).round() / 1000.0
		};
		assert_eq!(at(a_plain), Vec3::new(-12.0, 42.0, 0.0));
		assert_eq!(at(a_turned), Vec3::new(-8.0, 42.0, -3.0));
		assert_eq!(at(a_primary), Vec3::new(3.0, 42.0, 4.0));
		assert_eq!(at(a_bare), Vec3::new(-6.0, 42.0, 0.0));
		assert_eq!(at(a_deep), Vec3::new(0.0, 42.0, 0.0));
		assert_eq!(at(a_loose), Vec3::new(2.0, 2.0, 0.0));
		assert_eq!(at(a_workspace), Vec3::new(2.0, 2.0, 0.0));
	}

	/// FileMesh, SpecialMesh's base class, draws its mesh as a SpecialMesh of MeshType FileMesh
	#[test]
	fn file_mesh_instances_draw_their_mesh() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::ContentId;

		let mut model = ModelBuilder::new("Old");
		let part = model.part(&PartSpec { name: "Rock".into(), ..Default::default() });
		model.child(part, InstanceBuilder::new("FileMesh").with_property("MeshId", ContentId::from("rbxassetid://123")).with_property("Scale", rbx_dom_weak::types::Vector3::new(2.0, 2.0, 2.0)));
		let scene = super::extract(&model.into_document());
		match &scene.parts[0].geometry {
			Geometry::Special { mesh_type, mesh, scale, .. } => {
				assert_eq!(*mesh_type, super::mesh_type::FILE_MESH);
				assert_eq!(mesh.as_deref(), Some("rbxassetid://123"));
				assert_eq!(*scale, glam::Vec3::splat(2.0));
			}
			other => panic!("drawn as {other:?}"),
		}
	}

	/// A SpecialMesh keeps the MeshType its file stores when the enum has it; any other number, the one CylinderMesh
	/// takes included, is an unknown mesh, drawn as a box and not as a CylinderMesh
	#[test]
	fn a_special_mesh_never_extracts_as_a_cylinder_mesh() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::Enum;

		let extracted = |mesh: InstanceBuilder| {
			let mut model = ModelBuilder::new("Meshes");
			let part = model.part(&PartSpec { name: "Part".into(), ..Default::default() });
			model.child(part, mesh);
			match &super::extract(&model.into_document()).parts[0].geometry {
				Geometry::Special { mesh_type, .. } => *mesh_type,
				other => panic!("drawn as {other:?}"),
			}
		};
		let special = |value: u32| extracted(InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(value)));
		for value in 0..=11 {
			assert_eq!(special(value), value);
		}
		assert_eq!(super::mesh_type::CYLINDER_MESH, 256);
		for value in [12, 256, u32::MAX] {
			assert_eq!(special(value), super::mesh_type::UNKNOWN, "MeshType {value}");
		}
		assert_eq!(extracted(InstanceBuilder::new("CylinderMesh")), super::mesh_type::CYLINDER_MESH);
		assert_eq!(extracted(InstanceBuilder::new("BlockMesh")), super::mesh_type::BLOCK_MESH);
	}

	/// Studio draws at most 255 Highlights at once: the first 255 in the file are kept, with a warning
	/// (vfx-highlight-many)
	#[test]
	fn at_most_255_highlights() {
		use crate::scene::build::PartSpec;

		let mut model = ModelBuilder::new("Many");
		for index in 0..300 {
			let part = model.part(&PartSpec { name: format!("P{index}"), ..Default::default() });
			model.child(part, InstanceBuilder::new("Highlight"));
		}
		let scene = super::extract(&model.into_document());
		assert_eq!(scene.highlights.len(), 255);
		let first: Vec<String> = scene.highlights.iter().map(|highlight| scene.parts[highlight.parts[0]].path.rsplit('.').next().unwrap_or_default().to_string()).collect();
		assert_eq!(first[0], "P0");
		assert_eq!(first[254], "P254");
		assert!(scene.warnings.iter().any(|warning| warning.contains("300 Highlights")), "{:?}", scene.warnings);
	}

	/// A nearer Highlight with neither fill nor outline to see leaves the one behind it whole, as a disabled one does, and one with a clear fill
	/// and an outline hides it (studio-automation fl-nights/takeN clearall-ontop, clearall-occluded, off-*, clearfill-*, Roblox 0.751).
	#[test]
	fn a_highlight_with_nothing_to_see_is_none() {
		use crate::scene::build::PartSpec;

		let count = |fill: f32, outline: f32| {
			let mut model = ModelBuilder::new("Lit");
			let part = model.part(&PartSpec { name: "Part".into(), ..Default::default() });
			model.child(part, InstanceBuilder::new("Highlight").with_property("FillTransparency", fill).with_property("OutlineTransparency", outline));
			super::extract(&model.into_document()).highlights.len()
		};
		assert_eq!([count(1.0, 1.0), count(1.0, 0.0), count(0.25, 1.0), count(1.5, 2.0)], [0, 1, 1, 0]);
	}

	fn cube() -> InstanceBuilder {
		use rbx_dom_weak::types::{CFrame, Matrix3, Vector3};
		let place = CFrame::new(Vector3::new(0.0, 0.0, 0.0), Matrix3::identity());
		InstanceBuilder::new("Part").with_property("CFrame", place).with_property("Size", Vector3::new(2.0, 2.0, 2.0))
	}

	/// Reading a scene looks at each instance once for all of its Highlights, in a live one's edits too, and those past the 255th
	/// keep no invisible Glass.
	#[test]
	fn many_highlights_are_read_in_one_walk() {
		use super::super::load::Document;
		use super::kept::KeptWalk;
		use rbx_dom_weak::types::Enum;
		use rbx_dom_weak::{WeakDom, ustr};

		const PARTS: usize = 400;
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let place = dom.insert(dom.root_ref(), InstanceBuilder::new("Workspace"));
		let model = dom.insert(place, InstanceBuilder::new("Model"));
		let inner = dom.insert(model, InstanceBuilder::new("Model"));
		let glass = || cube().with_property("Material", Enum::from_u32(1568)).with_property("Transparency", 1.0f32);
		let parts: Vec<_> = (0..PARTS).map(|index| dom.insert(if index % 2 == 0 { model } else { inner }, glass())).collect();
		let apart = dom.insert(place, glass());
		let highlights: Vec<_> = (0..PARTS).map(|index| dom.insert(place, InstanceBuilder::new("Highlight").with_property("Adornee", if index % 2 == 0 { model } else { inner }))).collect();
		let late = dom.insert(place, InstanceBuilder::new("Highlight").with_property("Adornee", apart));
		let mut document = Document::new(dom);

		let steps = |read: &mut dyn FnMut()| {
			super::HIGHLIGHTED_STEPS.set(0);
			read();
			super::HIGHLIGHTED_STEPS.get()
		};
		// (the two Models, the inner one met from the outer one as well, and what they hold)
		let once = PARTS + 3;
		let mut still = None;
		assert_eq!(steps(&mut || still = Some(super::extract(&document))), once);
		let scene = still.unwrap();
		assert_eq!((scene.parts.len(), scene.kept_glass.len(), scene.highlights.len()), (PARTS, PARTS, 2), "the part under the last Highlight stays undrawn");
		assert_eq!(steps(&mut || drop(super::undrawn(&document, &Default::default()))), once);

		let mut kept = None;
		assert_eq!(steps(&mut || kept = Some(KeptWalk::new(&document, false))), once);
		let mut kept = kept.unwrap();
		for (referent, name, value) in [(highlights[254], "Enabled", Variant::Bool(false)), (highlights[0], "Adornee", Variant::Ref(parts[0])), (late, "Enabled", Variant::Bool(false))] {
			document.dom.get_by_ref_mut(referent).unwrap().properties.insert(ustr(name), value);
			let mut changes = crate::scene::playback::Changes::default();
			changes.props.push((referent, ustr(name)));
			let taken = steps(&mut || kept.update_seen(&document, &changes, None));
			assert!(taken <= once, "{name}: {taken} steps");
			assert_eq!(kept.scene(), &super::extract(&document), "{name}");
		}
	}

	#[test]
	fn a_parts_highlight_does_not_cover_its_child_parts() {
		use super::super::load::Document;
		use rbx_dom_weak::WeakDom;

		for explicit in [false, true] {
			for with_model in [false, true] {
				let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
				let root = dom.root_ref();
				let model = dom.insert(root, InstanceBuilder::new("Model"));
				let parent = dom.insert(model, cube().with_name("Parent"));
				let child = dom.insert(parent, cube().with_name("Child"));
				let outer = with_model.then(|| dom.insert(model, InstanceBuilder::new("Highlight")));
				let own = if explicit {
					dom.insert(model, InstanceBuilder::new("Highlight").with_property("Adornee", parent))
				} else {
					dom.insert(parent, InstanceBuilder::new("Highlight"))
				};
				let document = Document::new(dom);
				let coverage = super::undrawn(&document, &Default::default());
				assert_eq!(coverage.highlight_on(&document, parent), Some(own));
				assert_eq!(coverage.highlight_on(&document, child), outer);
				assert_eq!(coverage.highlighted.contains(&child), with_model);
			}
		}
	}

	/// `cost` counts a Highlight at the top of a model file over everything in it, as the picture shows it, and none for a Folder's.
	#[test]
	fn a_highlight_at_the_top_of_a_file_covers_all_of_it() {
		use super::super::load::Document;
		use rbx_dom_weak::WeakDom;

		for (over_all, count) in [(true, 1), (false, 0)] {
			let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			let folder = dom.insert(root, InstanceBuilder::new("Folder"));
			let part = dom.insert(folder, cube());
			let highlight = dom.insert(if over_all { root } else { folder }, InstanceBuilder::new("Highlight"));
			let document = Document::new(dom);
			assert_eq!(super::extract(&document).highlights.len(), count);
			assert_eq!(super::undrawn(&document, &Default::default()).highlight_on(&document, part), over_all.then_some(highlight));
		}
	}

	#[test]
	fn union_sources() {
		// only PhysicalConfigData: Studio draws nothing (union-sources "chair-no-content")
		assert!(union(Vec::new()).is_none());
		// a published union's asset, saved as Content
		match union(vec![("Content", Variant::Content(Content::from_uri("https://www.roblox.com//asset/?id=123456789")))]) {
			Some(Geometry::Union { asset: Some(asset), mesh_data: None, .. }) => assert!(asset.ends_with("id=123456789")),
			other => panic!("{other:?}"),
		}
		// an unpublished union's mesh inline in SolidMeshHolder
		match union(vec![("SolidMeshHolder", Variant::NetAssetRef(NetAssetRef::new(b"\x03\x01SolidMesh".to_vec())))]) {
			Some(Geometry::Union { mesh_data: Some(data), .. }) => assert!(data.starts_with(b"\x03\x01")),
			other => panic!("{other:?}"),
		}
		// a result r-engine's GeometryService made: its mesh in REngineMesh, a BinaryString of r-engine's own
		match union(vec![("REngineMesh", Variant::BinaryString(b"RENGMESH\x01\x00\x00\x00".to_vec().into()))]) {
			Some(Geometry::Union { asset: None, mesh_data: Some(data), .. }) => assert!(data.starts_with(b"RENGMESH")),
			other => panic!("{other:?}"),
		}
		// (its SmoothingAngle changes nothing in Studio; a union from a file is smoothed at its own)
		for (mesh, data, drawn) in [("REngineMesh", &b"RENGMESH\x01\x00\x00\x00"[..], 0.0), ("MeshData", &b"mesh"[..], 89.0)] {
			match union(vec![(mesh, Variant::BinaryString(data.to_vec().into())), ("SmoothingAngle", Variant::Float32(89.0))]) {
				Some(Geometry::Union { smoothing, .. }) => assert_eq!(smoothing, drawn, "{mesh}"),
				other => panic!("{other:?}"),
			}
		}
	}

	/// Solids of one shared string hold its bytes once, whichever property has them; another mesh's are its own.
	#[test]
	fn copies_of_a_solid_share_their_mesh_data() {
		use std::sync::Arc;

		let data = |name: &'static str, value: Variant| match union(vec![(name, value)]) {
			Some(Geometry::Union { mesh_data: Some(data), .. }) => data,
			other => panic!("{other:?}"),
		};
		let shared = |bytes: &[u8]| Variant::SharedString(SharedString::new(bytes.to_vec()));
		let first = data("MeshData2", shared(b"copies_of_a_solid"));
		assert!(Arc::ptr_eq(&first, &data("MeshData2", shared(b"copies_of_a_solid"))));
		assert!(Arc::ptr_eq(&first, &data("SolidMeshHolder", Variant::NetAssetRef(NetAssetRef::new(b"copies_of_a_solid".to_vec())))));
		assert_eq!(**data("MeshData2", shared(b"another")), *b"another");
		assert!(union(vec![("MeshData2", shared(b""))]).is_none());
		// and so do MeshParts r-engine's GeometryService made
		let mut model = ModelBuilder::new("Test");
		let root = model.model;
		for _ in 0..2 {
			model.child(root, InstanceBuilder::new("MeshPart").with_property("REngineMesh", shared(b"copies_of_a_mesh")));
		}
		let held: Vec<_> = super::extract(&model.into_document()).parts.iter().map(|part| match &part.geometry {
			Geometry::Union { mesh_data: Some(data), .. } => data.clone(),
			other => panic!("{other:?}"),
		}).collect();
		assert!(held.len() == 2 && Arc::ptr_eq(&held[0], &held[1]));
	}

	/// A part's composite as a test sees it: its layout, the templates it draws in the shirt's and the
	/// pants' place, and whether it draws the graphic.
	type Worn = Option<(crate::scene::character::Layout, Option<String>, Option<String>, bool)>;

	/// A rig of `rig_type` with the named limbs (blocks for R6, MeshParts for R15) wearing `clothes`
	/// (Shirt rbxassetid://1, Pants 2, ShirtGraphic 3); returns each extracted part's name and what it
	/// wears.
	fn dressed(rig_type: u32, limbs: &[&str], clothes: &[&str]) -> Vec<(String, Worn)> {
		use rbx_dom_weak::types::Enum;

		use crate::scene::build::PartSpec;
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig_type)));
		for &class in clothes {
			let (property, uri) = match class {
				"Shirt" => ("ShirtTemplateContent", "rbxassetid://1"),
				"Pants" => ("PantsTemplateContent", "rbxassetid://2"),
				_ => ("TextureContent", "rbxassetid://3"),
			};
			model.child(root, InstanceBuilder::new(class).with_property(property, Variant::Content(Content::from_uri(uri))));
		}
		for name in limbs {
			model.part(&PartSpec { class: if rig_type == 1 { "MeshPart" } else { "Part" }, name: (*name).into(), size: glam::Vec3::new(1.0, 2.0, 1.0), ..Default::default() });
		}
		let scene = super::extract(&model.into_document());
		scene
			.parts
			.into_iter()
			.map(|part| {
				let worn = part.composite.clone().map(|composite| (composite.layout, composite.shirt.map(|layer| layer.image), composite.pants.map(|layer| layer.image), composite.graphic.is_some()));
				(part.path.rsplit('.').next().unwrap_or_default().to_string(), worn)
			})
			.collect()
	}

	#[test]
	fn clothing_by_limb() {
		use crate::scene::character::Layout;
		let (shirt, pants) = (Some("rbxassetid://1".to_string()), Some("rbxassetid://2".to_string()));
		// R6: every limb samples the one atlas holding both templates and the graphic; the head is not
		// composited
		for (name, composite) in dressed(0, &["Torso", "Left Arm", "Right Leg", "Head", "Block"], &["Shirt", "Pants", "ShirtGraphic"]) {
			match name.as_str() {
				"Torso" | "Left Arm" | "Right Leg" => assert_eq!(composite, Some((Layout::R6, shirt.clone(), pants.clone(), true)), "{name}"),
				_ => assert_eq!(composite, None, "{name}"),
			}
		}
		// R15: a shirt dresses the torso and arms, pants the torso and legs, the graphic the torso
		for (name, composite) in dressed(1, &["UpperTorso", "LowerTorso", "LeftLowerArm", "RightFoot", "Head"], &["Shirt", "Pants", "ShirtGraphic"]) {
			let expected = match name.as_str() {
				"UpperTorso" | "LowerTorso" => Some((Layout::R15Torso, shirt.clone(), pants.clone(), true)),
				"LeftLowerArm" => Some((Layout::R15LeftArm, shirt.clone(), None, false)),
				"RightFoot" => Some((Layout::R15RightLeg, None, pants.clone(), false)),
				_ => None,
			};
			assert_eq!(composite, expected, "{name}");
		}
		// R15 Pants without a Shirt dress the torso and the legs, and leave the arms bare (Studio's R15
		// rig in AvatarEditor.png or grid16.png pants, r-object's old r15-pants cases, in Studio 0.749's
		// edit view and a 0.747 client, 2026-12-04; notes/render.md "Clothing")
		for (name, composite) in dressed(1, &["UpperTorso", "LeftLowerArm", "RightFoot"], &["Pants"]) {
			let expected = match name.as_str() {
				"UpperTorso" => Some((Layout::R15Torso, None, pants.clone(), false)),
				"RightFoot" => Some((Layout::R15RightLeg, None, pants.clone(), false)),
				_ => None,
			};
			assert_eq!(composite, expected, "{name}");
		}
	}

	#[test]
	fn r15_limb_groups_share_a_texture_and_a_colour() {
		use rbx_dom_weak::types::Enum;

		use crate::scene::build::PartSpec;
		// a Roblox client: the first part of a group from the upper part down with a TextureID gives
		// every part of the group its texture (over the clothing) and its colour; without one, the
		// upper part's colour (ttwo, thand, tcolor, tcolorbare)
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(1)));
		let limbs = [
			("UpperTorso", [200, 30, 30], Some("rbxassetid://11")),
			("LowerTorso", [30, 160, 60], Some("rbxassetid://12")),
			("LeftUpperArm", [230, 200, 40], None),
			("LeftLowerArm", [40, 200, 220], Some("rbxassetid://13")),
			("LeftHand", [240, 240, 240], None),
			("RightUpperLeg", [10, 20, 30], None),
			("RightLowerLeg", [90, 90, 90], None),
		];
		for (name, color, texture) in limbs {
			let part = model.part(&PartSpec { class: "MeshPart", name: name.into(), size: glam::Vec3::new(1.0, 2.0, 1.0), color, ..Default::default() });
			if let Some(texture) = texture {
				model.set(part, "TextureContent", Variant::Content(Content::from_uri(texture)));
			}
		}
		let scene = super::extract(&model.into_document());
		let part = |name: &str| scene.parts.iter().find(|part| part.path.ends_with(name)).expect(name);
		let rgb = |color: [u8; 3]| glam::Vec3::new(color[0] as f32, color[1] as f32, color[2] as f32) / 255.0;
		for (name, color, overlay) in [
			("UpperTorso", [200, 30, 30], Some("rbxassetid://11")),
			("LowerTorso", [200, 30, 30], Some("rbxassetid://11")),
			("LeftUpperArm", [40, 200, 220], Some("rbxassetid://13")),
			("LeftLowerArm", [40, 200, 220], Some("rbxassetid://13")),
			("LeftHand", [40, 200, 220], Some("rbxassetid://13")),
			("RightUpperLeg", [10, 20, 30], None),
			("RightLowerLeg", [10, 20, 30], None),
		] {
			let part = part(name);
			assert!((part.color - rgb(color)).length() < 1e-3, "{name}: {:?}", part.color);
			let composite = part.composite.as_ref();
			assert_eq!(composite.and_then(|composite| composite.overlay.as_ref()).map(|layer| layer.image.as_str()), overlay, "{name}");
			if let Some(composite) = composite {
				assert!((glam::Vec3::from(composite.colors[0]) - rgb(color)).length() < 1e-3, "{name}");
			}
			// the composite draws the texture: the part does not draw its own over it
			assert_eq!(part.texture, None, "{name}");
		}
	}

	/// Two heads on an R15 character (Studio 0.751 gives its BodyColors' colour to the first alone): each draws in its own Color
	#[test]
	fn two_heads_of_an_r15_character_keep_their_colours() {
		use crate::scene::build::PartSpec;
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", rbx_dom_weak::types::Enum::from_u32(1)));
		for color in [[40, 60, 110], [200, 30, 30]] {
			model.part(&PartSpec { class: "MeshPart", name: "Head".into(), color, ..Default::default() });
		}
		let mut document = model.into_document();
		document.limbs_written = true;
		let colors: Vec<_> = super::extract(&document).parts.iter().map(|part| part.color * 255.0).collect();
		assert_eq!(colors.len(), 2);
		assert!((colors[0] - glam::Vec3::new(40.0, 60.0, 110.0)).length() < 0.1 && (colors[1] - glam::Vec3::new(200.0, 30.0, 30.0)).length() < 0.1, "{colors:?}");
	}

	/// BasePart.BrickColor: "Determines the color of a part." The clothing base and the part
	/// underneath it must agree, including when a model supplies only BrickColor.
	/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BasePart#BrickColor
	#[test]
	fn clothing_keeps_a_parts_brick_color() {
		use rbx_dom_weak::types::{BrickColor, Color3uint8, Enum};

		for (rig, class, torso) in [(0, "Part", "Torso"), (1, "MeshPart", "UpperTorso")] {
			for precise in [false, true] {
				let mut model = ModelBuilder::new("Rig");
				let root = model.model;
				model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)));
				model.child(root, InstanceBuilder::new("ShirtGraphic").with_property("Graphic", "rbxassetid://3"));
				let body = model.child(root, InstanceBuilder::new(class).with_name(torso).with_property("BrickColor", BrickColor::ReallyRed));
				let expected = if precise {
					model.set(body, "Color", Color3uint8::new(251, 2, 1));
					glam::Vec3::new(251.0, 2.0, 1.0) / 255.0
				} else {
					glam::Vec3::X
				};
				let scene = super::extract(&model.into_document());
				let part = scene.parts.iter().find(|part| part.path.ends_with(torso)).expect(torso);
				assert_eq!(part.color, expected, "{torso}");
				let composite = part.composite.as_ref().expect("a dressed torso");
				assert_eq!(composite.graphic.as_ref().unwrap().image, "rbxassetid://3");
				assert_eq!(composite.colors[0], expected.to_array(), "{torso}");
			}
		}
	}

	/// BodyColors.LeftArmColor: "Setting this will also set BodyColors.LeftArmColor3".
	/// Source: docs https://create.roblox.com/docs/reference/engine/classes/BodyColors#LeftArmColor
	#[test]
	fn clothing_uses_body_colors_brick_color_over_the_limb() {
		use rbx_dom_weak::types::{BrickColor, Color3, Enum};

		for (rig, class, arm, region) in [(0, "Part", "Left Arm", 1), (1, "MeshPart", "LeftHand", 0)] {
			for precise in [false, true] {
				let mut model = ModelBuilder::new("Rig");
				let root = model.model;
				model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(rig)));
				model.child(root, InstanceBuilder::new("Shirt").with_property("ShirtTemplate", "rbxassetid://1"));
				model.child(root, InstanceBuilder::new(class).with_name(arm).with_property("BrickColor", BrickColor::ReallyRed));
				let colors = model.child(root, InstanceBuilder::new("BodyColors").with_property("LeftArmColor", BrickColor::BrightBlue));
				let expected = if precise {
					model.set(colors, "LeftArmColor3", Color3::new(0.05, 0.41, 0.67));
					// (12.75, 104.55 and 170.85 of 255, cut: a_limb_takes_its_body_color_cut_to_whole_255ths)
					glam::Vec3::new(12.0, 104.0, 170.0) / 255.0
				} else {
					glam::Vec3::new(13.0, 105.0, 172.0) / 255.0
				};
				let scene = super::extract(&model.into_document());
				let part = scene.parts.iter().find(|part| part.path.ends_with(arm)).expect(arm);
				assert_eq!(part.color, expected, "{arm}");
				assert_eq!(part.composite.as_ref().expect("a dressed arm").colors[region], expected.to_array(), "{arm}");
			}
		}
	}

	#[test]
	fn body_colors_and_character_meshes() {
		use rbx_dom_weak::types::{Color3, Enum};

		use crate::scene::build::PartSpec;
		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		model.child(root, InstanceBuilder::new("Humanoid"));
		model.child(root, InstanceBuilder::new("BodyColors").with_property("HeadColor3", Color3::new(1.0, 0.0, 0.0)).with_property("TorsoColor3", Color3::new(0.0, 1.0, 0.0)));
		model.child(root, InstanceBuilder::new("CharacterMesh").with_property("BodyPart", Enum::from_u32(1)).with_property("MeshContent", Variant::Content(Content::from_uri("rbxassetid://48112070"))));
		for (name, size) in [("Head", glam::Vec3::new(2.0, 1.0, 1.0)), ("Torso", glam::Vec3::new(2.0, 2.0, 1.0)), ("Left Arm", glam::Vec3::new(1.0, 2.0, 1.0))] {
			model.part(&PartSpec { name: name.into(), size, color: [10, 10, 10], ..Default::default() });
		}
		let scene = super::extract(&model.into_document());
		let part = |name: &str| scene.parts.iter().find(|part| part.path.ends_with(name)).expect(name);
		// BodyColors over the parts' own colours, the head's too (the left arm takes its default)
		assert_eq!(part("Head").color, glam::Vec3::new(1.0, 0.0, 0.0));
		assert_eq!(part("Torso").color, glam::Vec3::new(0.0, 1.0, 0.0));
		assert!((part("Left Arm").color - glam::Vec3::new(253.0, 234.0, 141.0) / 255.0).length() < 1e-3);
		// the torso draws its CharacterMesh, the arm its rounded limb mesh; neither is composited
		assert!(matches!(&part("Torso").geometry, Geometry::MeshPart { mesh, .. } if mesh == "rbxassetid://48112070"));
		assert!(matches!(&part("Left Arm").geometry, Geometry::MeshPart { mesh, .. } if mesh.ends_with("leftarm.mesh")));
		assert!(scene.parts.iter().all(|part| part.composite.is_none()));
	}

	/// A limb takes its BodyColors colour cut down to whole 255ths, never rounded: the Color a client reads off an R6 rig's Head, Torso and Left Leg
	/// for these HeadColor3, TorsoColor3 and LeftLegColor3 (studio-automation, Roblox Studio 0.751), and a whole 255th keeps itself.
	#[test]
	fn a_limb_takes_its_body_color_cut_to_whole_255ths() {
		use rbx_dom_weak::types::Color3;

		use crate::scene::build::PartSpec;
		let recorded = [(12.75, 12.0), (63.75, 63.0), (76.5, 76.0), (100.01, 100.0), (100.5, 100.0), (100.99, 100.0), (163.2, 163.0), (244.8, 244.0), (254.99, 254.0), (0.99, 0.0), (1.5, 1.0), (180.95, 180.0)];
		let whole = (0..=255u8).map(|byte| (f32::from(byte), f32::from(byte)));
		for (set, stored) in recorded.into_iter().chain(whole) {
			let mut model = ModelBuilder::new("Rig");
			let root = model.model;
			model.child(root, InstanceBuilder::new("Humanoid"));
			let color = Color3::new(set / 255.0, set / 255.0, set / 255.0);
			model.child(root, InstanceBuilder::new("BodyColors").with_property("HeadColor3", color).with_property("TorsoColor3", color).with_property("LeftLegColor3", color));
			for name in ["Head", "Torso", "Left Leg"] {
				model.part(&PartSpec { name: name.into(), size: glam::Vec3::new(1.0, 2.0, 1.0), color: [10, 10, 10], ..Default::default() });
			}
			let scene = super::extract(&model.into_document());
			assert_eq!(scene.parts.len(), 3);
			for part in &scene.parts {
				assert_eq!(part.color, glam::Vec3::splat(stored / 255.0), "{} at {set}", part.path);
			}
		}
	}

	/// An R6 character's Head whose SpecialMesh is a FileMesh tagged NoFace shows none of its Decals or Textures, as Studio draws it; untagged,
	/// without a Humanoid, with the tag on the Head instead, or on a MeshType Head mesh, the face shows (the scene board's
	/// tricks/head-mesh-no-face-tag, two Studio Edit takes)
	#[test]
	fn a_no_face_tag_on_an_r6_heads_file_mesh_hides_its_face() {
		use rbx_dom_weak::types::{Enum, Tags};

		use crate::scene::build::PartSpec;
		let head_decals = |humanoid: bool, mesh_tagged: bool, head_tagged: bool, file_mesh: bool| -> usize {
			let mut model = ModelBuilder::new("Rig");
			if humanoid {
				let root = model.model;
				model.child(root, InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(0)));
			}
			let head = model.part(&PartSpec { name: "Head".into(), size: glam::Vec3::new(2.0, 1.0, 1.0), ..Default::default() });
			model.part(&PartSpec { name: "Torso".into(), size: glam::Vec3::new(2.0, 2.0, 1.0), ..Default::default() });
			// the Decal before the mesh, as the sample place stores them
			model.child(head, InstanceBuilder::new("Decal").with_name("face").with_property("Face", Enum::from_u32(5)).with_property("TextureContent", Variant::Content(Content::from_uri("rbxasset://textures/face.png"))));
			model.child(head, InstanceBuilder::new("Texture").with_name("logo").with_property("Face", Enum::from_u32(5)).with_property("TextureContent", Variant::Content(Content::from_uri("rbxasset://textures/face.png"))));
			let mut mesh = InstanceBuilder::new("SpecialMesh").with_property("MeshType", Enum::from_u32(if file_mesh { 5 } else { 0 }));
			if file_mesh {
				mesh = mesh.with_property("MeshContent", Variant::Content(Content::from_uri("rbxasset://avatar/heads/headA.mesh")));
			}
			if mesh_tagged {
				mesh = mesh.with_property("Tags", Variant::Tags(Tags::from(vec!["NoFace".to_string()])));
			}
			model.child(head, mesh);
			if head_tagged {
				model.set(head, "Tags", Variant::Tags(Tags::from(vec!["NoFace".to_string()])));
			}
			let scene = super::extract(&model.into_document());
			scene.parts.iter().find(|part| part.path.ends_with("Head")).expect("the head").decals.len()
		};
		assert_eq!(head_decals(true, true, false, true), 0, "tagged FileMesh with a Humanoid");
		assert_eq!(head_decals(true, false, false, true), 2, "untagged");
		assert_eq!(head_decals(false, true, false, true), 2, "tagged without a Humanoid");
		assert_eq!(head_decals(true, false, true, true), 2, "the tag on the Head");
		assert_eq!(head_decals(true, true, false, false), 2, "a tagged MeshType Head");
	}

	/// A MeshPart showing an EditableMesh (the engine emulator's snapshot of it) casts no shadow, as in a client;
	/// one showing a mesh file, or a file the emulator did not write, keeps its CastShadow
	#[test]
	fn editable_mesh_parts_cast_no_shadow() {
		use crate::scene::build::PartSpec;
		use rbx_dom_weak::types::ContentId;

		let cast = |mesh: &str, cast_shadow: bool| {
			let mut model = ModelBuilder::new("Meshes");
			let part = model.part(&PartSpec { class: "MeshPart", name: "Quad".into(), cast_shadow, ..Default::default() });
			model.set(part, "MeshId", ContentId::from(mesh));
			let scene = super::extract(&model.into_document());
			scene.parts[0].cast_shadow
		};
		assert!(!cast("file:///C:/state/editable-meshes/0123456789abcdef-148.mesh", true));
		assert!(!cast(r"file://C:\state\editable-meshes\0123456789abcdef-148.mesh", true));
		assert!(cast("file:///C:/content/meshes/quad.mesh", true));
		assert!(cast("rbxassetid://123", true));
		assert!(!cast("rbxassetid://123", false));
	}
}

#[cfg(test)]
mod reuse_tests {
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::Variant;

	use super::{RootReuse, extract, extract_reusing};
	use crate::scene::Scene;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use crate::scene::load::Document;

	#[test]
	fn flat_folder_with_an_external_reference_keeps_independent_parts() {
		let mut model = ModelBuilder::new("World");
		let folder = model.child(model.model, InstanceBuilder::new("Folder"));
		let outside = model.part(&PartSpec::default());
		let first = model.child(folder, InstanceBuilder::new("Part"));
		for _ in 1..10_000 {
			model.child(folder, InstanceBuilder::new("Part"));
		}
		let mut document = model.into_document();
		document.roots = vec![folder, outside];
		// The folder remains a single stretch unless a dependency reaches it.
		assert_eq!(RootReuse::new(&document, &[outside]).stretches.units.len(), 2);
		document.dom.insert(first, InstanceBuilder::new("ObjectValue").with_property("Value", Variant::Ref(outside)));
		let reuse = RootReuse::new(&document, &[outside]);
		assert_eq!(reuse.count(), 9_999);
		document.dom.insert(folder, InstanceBuilder::new("Humanoid"));
		assert_eq!(RootReuse::new(&document, &[outside]).count(), 0);
	}

	#[test]
	fn untouched_roots_extract_once_and_the_scene_is_the_whole_one() {
		// three roots: a part a playback changes, a still one with an emitter, and a still one naming
		// the first (an ObjectValue), which therefore is walked every time
		let mut model = ModelBuilder::new("Roots");
		let spec = |name: &str, x: f32| PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() };
		let moving = model.part(&spec("Moving", 0.0));
		let still = model.part(&spec("Still", 6.0));
		let attachment = model.child(still, InstanceBuilder::new("Attachment"));
		model.child(attachment, InstanceBuilder::new("ParticleEmitter").with_property("Rate", 5.0f32));
		let naming = model.part(&spec("Naming", 12.0));
		model.child(naming, InstanceBuilder::new("ObjectValue").with_property("Value", Variant::Ref(moving)));
		let mut document = model.into_document();
		document.roots = vec![moving, still, naming];
		let mut reuse = RootReuse::new(&document, &[moving]);
		// (the moving part is named from outside: never kept)
		assert_eq!(reuse.count(), 1);
		for transparency in [0.0f32, 0.5, 0.25] {
			document.dom.get_by_ref_mut(moving).unwrap().properties.insert(rbx_dom_weak::ustr("Transparency"), Variant::Float32(transparency));
			let reused = extract_reusing(&document, &mut reuse, &crate::scene::playback::Undo::default());
			assert!(reused == extract(&document), "at transparency {transparency}");
			assert_eq!(reused.parts.iter().map(|part| part.path.as_str()).collect::<Vec<_>>(), ["Roots.Moving", "Roots.Still", "Roots.Naming"]);
			assert_eq!(reused.parts[0].transparency, transparency);
		}
		assert!(reuse.pieces[1].is_some() && reuse.pieces[0].is_none() && reuse.pieces[2].is_none());
		// a touched instance above the roots leaves none to reuse
		let parent = document.dom.get_by_ref(moving).unwrap().parent();
		assert_eq!(RootReuse::new(&document, &[parent]).count(), 0);
	}

	/// A kept part a playback changes at some moments is walked again at the moments its state differs
	/// from its last walk's, and its entries are kept at the others: the scene is the whole extraction's
	/// at every moment, in any order of moments.
	#[test]
	fn a_touched_part_is_walked_again_only_when_its_state_changes() {
		use crate::scene::playback::{Action, Playback};
		let mut model = ModelBuilder::new("Roots");
		let spec = |name: &str, x: f32| PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() };
		let fading = model.part(&spec("Fading", 0.0));
		let still = model.part(&spec("Still", 6.0));
		let mut document = model.into_document();
		document.roots = vec![fading, still];
		let set = |at: f32, value: f32| Action { at, target: "Roots.Fading".into(), set: [("Transparency".to_string(), serde_json::json!(value))].into(), ..Default::default() };
		let playback = Playback { actions: vec![set(1.0, 0.5), set(2.0, 0.0)], ..Default::default() };
		let mut reuse: Option<RootReuse> = None;
		for time in [0.0f32, 0.5, 1.5, 1.25, 3.0, 1.75, 0.25] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
			assert_eq!(reuse.count(), 2, "both parts kept");
			let reused = extract_reusing(&document, reuse, &undo);
			assert!(reused == extract(&document), "at {time} s");
			let expected = if (1.0..2.0).contains(&time) { 0.5 } else { 0.0 };
			assert_eq!(reused.parts[0].transparency, expected, "at {time} s");
			undo.restore(&mut document);
		}
	}

	/// What draws a piece of its own under a part that moves with its parent keeps it: a SelectionBox, a handle adornment, an attachment
	/// a playback shows.
	#[test]
	fn a_nested_part_keeps_what_draws_under_it() {
		use crate::scene::playback::{Playback, spec};
		let mut model = ModelBuilder::new("Roots");
		let spec_of = |name: &str, x: f32| PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() };
		let moving = model.part(&spec_of("Moving", 0.0));
		for (index, (class, name)) in [("SelectionBox", "Box"), ("BoxHandleAdornment", "Handle"), ("Attachment", "Shown"), ("StringValue", "Plain")].into_iter().enumerate() {
			let nested = model.part(&spec_of(&format!("Nested{index}"), 4.0 + 4.0 * index as f32));
			model.dom.transfer_within(nested, moving);
			let child = model.child(nested, InstanceBuilder::new(class).with_name(name));
			if index < 2 {
				model.set(child, "Adornee", Variant::Ref(nested));
			}
		}
		let mut document = model.into_document();
		document.roots = vec![moving];
		let set = |text: &str| spec::set(text).unwrap();
		let playback = Playback { actions: vec![set("Roots.Moving.Transparency=0.5@1"), set("Roots.Moving.Nested2.Shown.Visible=true@2"), set("Roots.Moving.Nested2.Shown.Visible=false@3")], ..Default::default() };
		let mut reuse: Option<RootReuse> = None;
		for time in [0.0f32, 0.5, 1.5, 2.5, 3.5, 2.25, 0.25] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
			let reused = extract_reusing(&document, reuse, &undo);
			assert!(reused == extract(&document), "at {time} s");
			assert!(reused.parts.len() > 5, "the box's and the handle's pieces are drawn");
			undo.restore(&mut document);
		}
	}

	/// What is under another part than the file has it under is drawn as it is set there: an emitter and an attachment's light in a part
	/// that nothing else changes, and an emitter in an attachment that is moved into one itself.
	#[test]
	fn what_is_moved_into_a_part_is_drawn_as_it_is_set_there() {
		use crate::scene::playback::Playback;
		let mut model = ModelBuilder::new("Roots");
		let spec_of = |name: &str, x: f32| PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() };
		let [from, _, _] = [("From", 0.0), ("Into", 6.0), ("Other", 12.0)].map(|(name, x)| model.part(&spec_of(name, x)));
		model.child(from, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("Speed", rbx_dom_weak::types::NumberRange::new(5.0, 5.0)));
		let lamp = model.child(from, InstanceBuilder::new("Attachment").with_name("Lamp"));
		model.child(lamp, InstanceBuilder::new("PointLight").with_name("Light").with_property("Brightness", 1.0f32));
		let mut document = model.into_document();
		let (dust, lamp, light) = ("Roots.From.Dust", "Roots.From.Lamp", "Roots.From.Lamp.Light");
		let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
			{"at": 1, "target": dust, "parent": "Roots.Into"},
			{"at": 2, "target": dust, "set": {"Speed": [7, 7]}},
			{"at": 3, "target": lamp, "parent": "Roots.Other"},
			{"at": 4, "target": light, "set": {"Brightness": 2}},
			{"at": 5, "target": dust, "parent": lamp},
			{"at": 6, "target": dust, "set": {"Speed": [9, 9]}},
			{"at": 7, "target": lamp, "parent": "Roots.From"},
			{"at": 8, "target": dust, "set": {"Speed": [11, 11]}},
			{"at": 8, "target": light, "set": {"Brightness": 3}},
		]})).unwrap();
		let mut reuse: Option<RootReuse> = None;
		for time in [0.5f32, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 6.25, 5.25, 4.25, 2.25, 1.25, 0.25] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
			assert_eq!(reuse.count(), 3, "all parts kept");
			let reused = extract_reusing(&document, reuse, &undo);
			let speed = if time < 2.0 { 5.0 } else if time < 6.0 { 7.0 } else if time < 8.0 { 9.0 } else { 11.0 };
			assert_eq!((reused.particles[0].speed, reused.lights[0].brightness), ((speed, speed), if time < 4.0 { 1.0 } else if time < 8.0 { 2.0 } else { 3.0 }), "at {time} s");
			assert!(reused == extract(&document), "at {time} s");
			undo.restore(&mut document);
		}
	}

	/// A scene with something of each kind to move: parts that hold an emitter, a light on an attachment, a beam and its two
	/// attachments, other parts; folders; a character; a model whose PrimaryPart places a light in a folder beside it; and a folder that
	/// no root holds, as a place's ReplicatedStorage. The Workspace whose wind blows on the emitters holds none of it.
	fn scene_to_move() -> Document {
		let mut model = ModelBuilder::new("Roots");
		let top = model.dom.root_ref();
		let storage = model.child(top, InstanceBuilder::new("Folder").with_name("Storage"));
		model.child(top, InstanceBuilder::new("Workspace"));
		let mut count = 0.0;
		let mut part = |model: &mut ModelBuilder, holder, name: &str| {
			count += 5.0;
			let part = model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(count, 0.0, 0.0)), ..Default::default() });
			model.dom.transfer_within(part, holder);
			part
		};
		let emitter = |name: &str| InstanceBuilder::new("ParticleEmitter").with_name(name).with_property("Drag", 1.0f32).with_property("WindAffectsDrag", true);
		let lamp = |model: &mut ModelBuilder, holder, name: &str| {
			let lamp = model.child(holder, InstanceBuilder::new("Attachment").with_name(name));
			model.child(lamp, InstanceBuilder::new("PointLight").with_name("Light"));
		};
		let roots = model.model;
		let first = part(&mut model, roots, "A");
		model.child(first, emitter("Dust"));
		lamp(&mut model, first, "Lamp");
		part(&mut model, roots, "B");
		let rope = part(&mut model, roots, "Rope");
		let ends = ["End0", "End1", "Spare"].map(|name| model.child(rope, InstanceBuilder::new("Attachment").with_name(name)));
		model.child(rope, InstanceBuilder::new("Beam").with_name("Line").with_property("Attachment0", Variant::Ref(ends[0])).with_property("Attachment1", Variant::Ref(ends[1])));
		let holder = part(&mut model, roots, "Holder");
		part(&mut model, holder, "Child");
		part(&mut model, holder, "Other");
		model.child(roots, InstanceBuilder::new("Folder").with_name("Store"));
		let cart = model.child(roots, InstanceBuilder::new("Model").with_name("Cart"));
		let base = part(&mut model, cart, "Base");
		model.set(cart, "PrimaryPart", Variant::Ref(base));
		let pack = model.child(cart, InstanceBuilder::new("Folder").with_name("Pack"));
		lamp(&mut model, pack, "Lamp");
		let gear = model.child(roots, InstanceBuilder::new("Folder").with_name("Gear"));
		let piece = part(&mut model, gear, "Piece");
		model.child(piece, emitter("Spark"));
		let case = model.child(gear, InstanceBuilder::new("Folder").with_name("Case"));
		part(&mut model, case, "Inner");
		let rig = model.child(roots, InstanceBuilder::new("Model").with_name("Rig"));
		model.child(rig, InstanceBuilder::new("Humanoid"));
		part(&mut model, rig, "Torso");
		let template = part(&mut model, storage, "Template");
		model.child(template, emitter("Puff"));
		let kit = model.child(storage, InstanceBuilder::new("Model").with_name("Kit"));
		let blade = part(&mut model, kit, "Blade");
		lamp(&mut model, blade, "Glint");
		model.into_document()
	}

	/// The scenes of a clip's frames at `times`, one after another, of all or of the instance `selected`, each compared with the whole walk of
	/// its moment (`what`: for a failure).
	fn frames_of(selected: Option<&str>, actions: &serde_json::Value, times: &[f32], what: &str) -> Vec<Scene> {
		let mut document = scene_to_move();
		if let Some(path) = selected {
			document.select(path).unwrap();
		}
		let playback: crate::scene::playback::Playback = serde_json::from_value(serde_json::json!({ "actions": actions })).unwrap();
		let mut reuse: Option<RootReuse> = None;
		let frame = |&time: &f32| {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
			assert!(reused == extract(&document), "{what}, at {time} s: {actions}");
			undo.restore(&mut document);
			reused
		};
		times.iter().map(frame).collect()
	}

	/// What a playback moves is drawn where it comes to, and no longer where it was.
	#[test]
	fn what_moves_is_drawn_where_it_comes_to() {
		let times = [0.5f32, 1.5, 2.5, 1.25, 0.25];
		let moved = |target: &str, parent: &str| serde_json::json!({"at": 1, "target": target, "parent": parent});
		// a light, out of an attachment that was moved before it
		let frames = frames_of(None, &serde_json::json!([moved("Roots.A.Lamp", "Roots.B"), {"at": 2, "target": "Roots.A.Lamp.Light", "parent": "Roots.Rope"}]), &times, "a light");
		assert!(frames.iter().all(|scene| scene.lights.len() == 2));
		// a part, out of another one and out of a folder that no root holds
		for (target, parts, emitters) in [("Roots.Holder.Child", [10, 10], [2, 2]), ("Storage.Template", [10, 11], [2, 3])] {
			let frames = frames_of(None, &serde_json::json!([moved(target, "Roots.Store")]), &times[..2], target);
			assert_eq!([&frames[0], &frames[1]].map(|scene| (scene.parts.len(), scene.particles.len())), [(parts[0], emitters[0]), (parts[1], emitters[1])], "{target}");
		}
		// a folder: what is in it has another path
		let frames = frames_of(None, &serde_json::json!([moved("Roots.Gear", "Roots.Store")]), &times, "a folder");
		assert!(frames[1].particles.iter().any(|emitter| emitter.path == "Roots.Store.Gear.Piece.Spark"));
		// (a part that another one was put into, and the only one drawn, in a folder that moves)
		let frames = frames_of(None, &serde_json::json!([moved("Roots.Holder.Child", "Roots.Holder.Other"), {"at": 2, "target": "Roots.Holder.Other", "parent": "Roots.Store"}]), &times, "a part with one in it");
		assert!(frames[2].parts.iter().any(|part| part.path == "Roots.Store.Other.Child"));
		let frames = frames_of(Some("Roots.B"), &serde_json::json!([moved("Roots.B", "Roots.Gear"), {"at": 2, "target": "Roots.Gear", "parent": "Roots.Store"}]), &times, "a selected part");
		assert_eq!(frames.iter().map(|scene| scene.parts[0].path.as_str()).collect::<Vec<_>>(), ["Roots.B", "Roots.Gear.B", "Roots.Store.Gear.B", "Roots.Gear.B", "Roots.B"]);
		// a beam's attachment, moved into a part, given it from one, or given it once it is there, that moves then
		let given = |attachment: &str| serde_json::json!({"at": 1, "target": "Roots.Rope.Line", "set": {"Attachment1": attachment}});
		for (first, then) in [(moved("Roots.Rope.End1", "Roots.B"), given("Roots.Rope.End1")), (given("Roots.A.Lamp"), given("Roots.A.Lamp")), (moved("Roots.Rope.Spare", "Roots.B"), given("Roots.Rope.Spare"))] {
			let frames = frames_of(None, &serde_json::json!([first, then, {"at": 2, "target": "Roots.A", "set": {"Position": [0, 0, 20]}}, {"at": 2, "target": "Roots.B", "set": {"Position": [0, 0, 20]}}]), &times, "a beam");
			assert!(frames[1].beams != frames[2].beams);
		}
	}

	/// Whatever a playback moves and sets, a clip's frame is the whole walk of its moment: random moves between parts, attachments,
	/// folders and a character, out of the world and in from outside the roots, and what is set in between, references and the wind too.
	#[test]
	fn a_clips_frames_are_whole_walks_whatever_moves() {
		// each instance with the index of what holds it, and what can be set on it
		let instances: [(&str, Option<usize>, &str); 33] = [
			("Roots", None, "model"),
			("Roots.A", Some(0), "part"),
			("Roots.A.Dust", Some(1), "emitter"),
			("Roots.A.Lamp", Some(1), "attachment"),
			("Roots.A.Lamp.Light", Some(3), "light"),
			("Roots.B", Some(0), "part"),
			("Roots.Rope", Some(0), "part"),
			("Roots.Rope.End0", Some(6), "attachment"),
			("Roots.Rope.End1", Some(6), "attachment"),
			("Roots.Rope.Line", Some(6), "beam"),
			("Roots.Holder", Some(0), "part"),
			("Roots.Holder.Child", Some(10), "part"),
			("Roots.Store", Some(0), "folder"),
			("Roots.Gear", Some(0), "folder"),
			("Roots.Gear.Piece", Some(13), "part"),
			("Roots.Gear.Piece.Spark", Some(14), "emitter"),
			("Roots.Gear.Case", Some(13), "folder"),
			("Roots.Gear.Case.Inner", Some(16), "part"),
			("Roots.Rig", Some(0), "model"),
			("Roots.Rig.Humanoid", Some(18), "humanoid"),
			("Roots.Rig.Torso", Some(18), "part"),
			("Storage.Template", None, "part"),
			("Storage.Template.Puff", Some(21), "emitter"),
			("Storage.Kit", None, "model"),
			("Storage.Kit.Blade", Some(23), "part"),
			("Storage.Kit.Blade.Glint", Some(24), "attachment"),
			("Roots.Rope.Spare", Some(6), "attachment"),
			("Roots.Holder.Other", Some(10), "part"),
			("Roots.Cart", Some(0), "model"),
			("Roots.Cart.Base", Some(28), "part"),
			("Roots.Cart.Pack", Some(28), "folder"),
			("Roots.Cart.Pack.Lamp", Some(30), "attachment"),
			("Roots.Cart.Pack.Lamp.Light", Some(31), "light"),
		];
		let mut state = 1u64;
		let mut below = |count: usize| {
			state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			(state >> 33) as usize % count
		};
		for case in 0..300 {
			let mut parents = instances.map(|(_, parent, _)| parent);
			let mut actions = Vec::new();
			for at in 1..=12 {
				let index = 1 + below(instances.len() - 1);
				let (target, _, kind) = instances[index];
				let number = 1 + below(9);
				if below(8) == 0 {
					actions.push(serde_json::json!({"at": at, "target": "Workspace", "set": {"GlobalWind": [number, 0, 0]}}));
				}
				if below(3) == 0 {
					let set = match kind {
						"part" if number < 5 => serde_json::json!({"Transparency": number as f32 / 10.0}),
						"part" => serde_json::json!({"Position": [number, 0, 20]}),
						"emitter" => serde_json::json!({"Speed": [number, number]}),
						"light" => serde_json::json!({"Brightness": number}),
						"beam" => {
							let ends: Vec<&str> = instances.iter().filter(|(.., kind)| *kind == "attachment").map(|(path, ..)| *path).collect();
							serde_json::json!({["Attachment0", "Attachment1"][number % 2]: ends.get(below(ends.len() + 1))})
						}
						_ => continue,
					};
					actions.push(serde_json::json!({"at": at, "target": target, "set": set}));
					continue;
				}
				let to = below(instances.len());
				// (a playback refuses to put anything under what the file has in it, moved out by then or not)
				let mut above = std::iter::successors(Some(to), |&index| parents[index]).chain(std::iter::successors(Some(to), |&index| instances[index].1));
				if matches!(instances[to].2, "emitter" | "light" | "beam" | "humanoid") || above.any(|holder| holder == index) {
					actions.push(serde_json::json!({"at": at, "target": target, "parent": ""}));
					parents[index] = None;
				} else {
					actions.push(serde_json::json!({"at": at, "target": target, "parent": instances[to].0}));
					parents[index] = Some(to);
				}
			}
			let mut times: Vec<f32> = (0..=12).map(|at| at as f32 + 0.5).collect();
			times.extend((0..12).map(|_| below(13) as f32 + 0.25));
			// (every other one draws one instance alone)
			let selected = [None, Some("Roots.A"), None, Some("Roots.Holder"), None, Some("Roots.Gear"), None, Some("Roots.Rig"), None, Some("Roots.Cart.Pack")][case % 10];
			frames_of(selected, &serde_json::Value::Array(actions), &times, &format!("case {case}, {selected:?}"));
		}
	}

	/// The wind on what a clip keeps is the moment's, also where what it is set on holds none of that: an emitter, a Fire and a Smoke in a
	/// folder of ReplicatedStorage that is drawn alone, whether it is moved into the Workspace first or stays there, and the wind a
	/// recorder wrote onto the Terrain, with that drawn too.
	#[test]
	fn a_clip_has_the_wind_of_each_moment() {
		use crate::scene::playback::Playback;
		for (blows, moves, alone) in [("Workspace", true, true), ("Workspace", false, true), ("Terrain", false, true), ("Terrain", true, true), ("Terrain", false, false)] {
			let mut model = ModelBuilder::new("Unused");
			let top = model.dom.root_ref();
			let storage = model.child(top, InstanceBuilder::new("ReplicatedStorage"));
			let fx = model.child(storage, InstanceBuilder::new("Folder").with_name("Fx"));
			for class in ["ParticleEmitter", "Fire", "Smoke"] {
				let part = model.part(&PartSpec { name: class.into(), ..Default::default() });
				model.dom.transfer_within(part, fx);
				let effect = InstanceBuilder::new(class);
				model.child(part, if class == "ParticleEmitter" { effect.with_property("Drag", 1.0f32).with_property("WindAffectsDrag", true) } else { effect });
			}
			let workspace = model.child(top, InstanceBuilder::new("Workspace"));
			model.child(workspace, InstanceBuilder::new("Folder").with_name("Stage"));
			let terrain = (blows == "Terrain").then(|| model.child(top, InstanceBuilder::new("Terrain").with_property("GlobalWind", rbx_dom_weak::types::Vector3::new(0.0, 0.0, 0.0))));
			let mut document = model.into_document();
			if alone {
				document.select("ReplicatedStorage.Fx").unwrap();
			} else {
				document.roots = [fx].into_iter().chain(terrain).collect();
			}
			let mut actions = vec![serde_json::json!({"at": 0.8, "target": blows, "set": {"GlobalWind": [20, 0, 0]}})];
			if moves {
				actions.push(serde_json::json!({"at": 0.4, "target": "ReplicatedStorage.Fx", "parent": "Workspace.Stage"}));
			}
			let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": actions })).unwrap();
			let mut reuse: Option<RootReuse> = None;
			for (time, wind) in [(0.2f32, 0.0f32), (0.6, 0.0), (1.0, 20.0), (0.6, 0.0), (0.2, 0.0)] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let undo = resolved.apply_state(&mut document).unwrap();
				let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
				assert!(reused == extract(&document), "{blows}, moves {moves}, alone {alone}, at {time} s");
				undo.restore(&mut document);
				assert!(reused.particles.len() > 3 && reused.particles.iter().all(|emitter| emitter.wind == Vec3::new(wind, 0.0, 0.0)), "{blows}, moves {moves}, alone {alone}, at {time} s");
			}
		}
	}

	/// A wind that changes leaves what it doesn't blow on as it was read.
	#[test]
	fn a_wind_leaves_what_it_does_not_blow_on() {
		let emitter = |drag: f32, affected: bool| InstanceBuilder::new("ParticleEmitter").with_property("Drag", drag).with_property("WindAffectsDrag", affected);
		for (effect, blown) in [
			(InstanceBuilder::new("Sparkles"), false),
			(emitter(0.0, true), false),
			(emitter(1.0, false), false),
			(emitter(1.0, true), true),
			(InstanceBuilder::new("Fire"), true),
			(InstanceBuilder::new("Smoke"), true),
		] {
			let mut model = ModelBuilder::new("Fx");
			let top = model.dom.root_ref();
			let part = model.part(&PartSpec::default());
			let effect = model.child(part, effect);
			let class = model.dom.get_by_ref(effect).unwrap().class;
			let workspace = model.child(top, InstanceBuilder::new("Workspace"));
			let mut document = model.into_document();
			let mut reuse = RootReuse::new(&document, &[workspace]);
			let undo = crate::scene::playback::Undo::default();
			extract_reusing(&document, &mut reuse, &undo);
			// (a mark that a new read takes away)
			reuse.pieces[0].as_mut().unwrap().1.warnings.push("kept".into());
			let wind = rbx_dom_weak::types::Vector3::new(20.0, 0.0, 0.0);
			document.dom.get_by_ref_mut(workspace).unwrap().properties.insert(rbx_dom_weak::ustr("GlobalWind"), wind.into());
			let scene = extract_reusing(&document, &mut reuse, &undo);
			assert_eq!(scene.warnings.iter().any(|line| line == "kept"), !blown, "{class}");
		}
	}

	/// The parts in a ViewportFrame a clip keeps are drawn with the MaterialService's materials of each moment, wherever that and what is put
	/// into it are, and its world is read again only when they are others: with a variant that comes into the service or leaves it, one that is
	/// set there, a base material's variant, and the generation. In a ScreenGui of a PlayerGui and in a BillboardGui on a part, in a
	/// Folder that is drawn alone.
	#[test]
	fn a_clips_viewport_frames_have_the_materials_of_each_moment() {
		use crate::scene::playback::Playback;
		let cases = [
			serde_json::json!({"target": "Storage.Paint", "parent": "MaterialService"}),
			serde_json::json!({"target": "MaterialService.Kept", "parent": "Storage"}),
			serde_json::json!({"target": "MaterialService.Kept", "set": {"StudsPerTile": 3}}),
			serde_json::json!({"target": "MaterialService", "set": {"PlasticName": "Kept"}}),
			serde_json::json!({"target": "MaterialService", "set": {"Use2022Materials": false}}),
		];
		for (holder, class) in [("PlayerGui", "ScreenGui"), ("Folder", "BillboardGui")] {
			for change in &cases {
				let what = format!("{class}, {change}");
				let mut model = ModelBuilder::new("Unused");
				let top = model.dom.root_ref();
				let variant = |name: &str| InstanceBuilder::new("MaterialVariant").with_name(name).with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(256));
				let storage = model.child(top, InstanceBuilder::new("Folder").with_name("Storage"));
				model.child(storage, variant("Paint"));
				let service = model.child(top, InstanceBuilder::new("MaterialService").with_property("Use2022MaterialsXml", true));
				model.child(service, variant("Kept"));
				let drawn = model.child(top, InstanceBuilder::new("Folder").with_name("Scene"));
				let holder = model.child(drawn, InstanceBuilder::new(holder));
				let block = |model: &mut ModelBuilder, parent| {
					let part = model.part(&PartSpec { name: "Block".into(), material: 256, ..Default::default() });
					model.set(part, "MaterialVariantSerialized", Variant::String("Paint".into()));
					model.dom.transfer_within(part, parent);
					part
				};
				let part = block(&mut model, holder);
				let whole = rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(1.0, 0), rbx_dom_weak::types::UDim::new(1.0, 0));
				let gui = InstanceBuilder::new(class);
				let gui = if class == "ScreenGui" { model.child(holder, gui) } else { model.child(part, gui.with_property("Size", whole)) };
				let frame = model.child(gui, InstanceBuilder::new("ViewportFrame").with_property("Size", whole));
				let camera = model.child(frame, InstanceBuilder::new("Camera").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::Z * 10.0))));
				model.set(frame, "CurrentCamera", Variant::Ref(camera));
				block(&mut model, frame);
				let mut document = model.into_document();
				document.select("Scene").unwrap();
				let mut change = change.clone();
				change["at"] = serde_json::json!(0.4);
				let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": [change] })).unwrap();
				let mut reuse: Option<RootReuse> = None;
				let frames = [0.2f32, 0.3, 0.4, 0.6, 0.3, 0.2, 0.6].map(|time| {
					let resolved = playback.resolve_at(&document, time).unwrap();
					let undo = resolved.apply_state(&mut document).unwrap();
					let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
					let whole = extract(&document);
					undo.restore(&mut document);
					assert!(whole.guis.len() == 1 && whole.guis[0].viewports[0].scene.parts.len() == 1 && whole.guis[0].viewports[0].scene.materials == whole.materials, "{what}, at {time} s");
					assert!(reused == whole, "{what}, at {time} s: {:?} and not {:?}", reused.guis[0].viewports[0].scene.materials, whole.materials);
					reused.guis[0].viewports[0].scene.clone()
				});
				assert!(frames[0].materials != frames[2].materials, "{what} changes them");
				// (read again when they changed, and not for the frame after)
				let same = |a: usize, b: usize| std::sync::Arc::ptr_eq(&frames[a], &frames[b]);
				assert_eq!([same(0, 1), same(1, 2), same(2, 3), same(3, 4), same(4, 5), same(5, 6)], [true, false, true, false, true, false], "{what}");
			}
		}
	}

	/// What a ViewportFrame's world keeps has nothing of the place's camera: a clip that moves that keeps the world as it read it.
	#[test]
	fn a_clips_viewport_frames_keep_nothing_of_the_places_camera() {
		use crate::scene::playback::Playback;
		let mut model = ModelBuilder::new("Unused");
		let top = model.dom.root_ref();
		let at = |z: f32| crate::scene::build::cframe(Affine3A::from_translation(Vec3::Z * z));
		let workspace = model.child(top, InstanceBuilder::new("Workspace"));
		let camera = model.child(workspace, InstanceBuilder::new("Camera").with_property("CFrame", at(20.0)));
		model.set(workspace, "CurrentCamera", Variant::Ref(camera));
		let drawn = model.child(top, InstanceBuilder::new("Folder").with_name("Scene"));
		let holder = model.child(drawn, InstanceBuilder::new("PlayerGui"));
		let gui = model.child(holder, InstanceBuilder::new("ScreenGui"));
		let whole = rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(1.0, 0), rbx_dom_weak::types::UDim::new(1.0, 0));
		let frame = model.child(gui, InstanceBuilder::new("ViewportFrame").with_property("Size", whole));
		let own = model.child(frame, InstanceBuilder::new("Camera").with_property("CFrame", at(10.0)));
		model.set(frame, "CurrentCamera", Variant::Ref(own));
		let part = model.part(&PartSpec { name: "Block".into(), ..Default::default() });
		model.dom.transfer_within(part, frame);
		let mut document = model.into_document();
		document.select("Scene").unwrap();
		let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": [{"at": 0.4, "target": "Workspace.Camera", "set": {"CFrame": [0, 5, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]}}] })).unwrap();
		let mut reuse: Option<RootReuse> = None;
		let frames = [0.2f32, 0.6, 0.2].map(|time| {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
			let whole = extract(&document);
			undo.restore(&mut document);
			assert!(reused == whole, "at {time} s: {:?} and {:?}", reused.guis[0].viewports[0].scene.camera, whole.guis[0].viewports[0].scene.camera);
			reused
		});
		assert!(frames[0].camera != frames[1].camera, "the place's camera moves");
		let world = |frame: usize| &frames[frame].guis[0].viewports[0].scene;
		assert!(std::sync::Arc::ptr_eq(world(0), world(1)) && std::sync::Arc::ptr_eq(world(0), world(2)), "its world is kept");
	}

	/// A ScreenGui a clip keeps is drawn while it is in a PlayerGui, also where a Folder or a StarterGui comes to stand at that PlayerGui's
	/// old path: a PlayerGui goes from A into B and back, and one of these with its name takes its place there, with what was in it.
	#[test]
	fn a_clips_screen_guis_go_by_what_holds_them_not_by_its_path() {
		use crate::scene::playback::Playback;
		let moved = |at: usize, target: &str, parent: &str| serde_json::json!({"at": at, "target": target, "parent": parent});
		for taking in ["Folder", "StarterGui"] {
			let mut model = ModelBuilder::new("Unused");
			let top = model.dom.root_ref();
			let folder = |name: &str| InstanceBuilder::new("Folder").with_name(name);
			let drawn = model.child(top, folder("Scene"));
			let [a, _, c] = ["A", "B", "C"].map(|name| model.child(drawn, folder(name)));
			let holder = model.child(a, InstanceBuilder::new("PlayerGui").with_name("Gui"));
			model.child(c, InstanceBuilder::new(taking).with_name("Gui"));
			let inner = model.child(holder, folder("Inner"));
			let held = model.child(inner, InstanceBuilder::new("Model"));
			let gui = model.child(held, InstanceBuilder::new("ScreenGui"));
			let whole = rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(1.0, 0), rbx_dom_weak::types::UDim::new(1.0, 0));
			model.child(gui, InstanceBuilder::new("Frame").with_property("Size", whole));
			let mut document = model.into_document();
			document.select("Scene").unwrap();
			let actions = [moved(1, "Scene.A.Gui", "Scene.B"), moved(2, "Scene.A.Gui", "Scene.A"), moved(2, "Scene.C.Gui", "Scene.B"), moved(2, "Scene.A.Gui.Inner", "Scene.C.Gui")];
			let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": actions })).unwrap();
			let mut reuse: Option<RootReuse> = None;
			for (time, guis) in [(1.5f32, 1), (2.5, 0), (1.5, 1), (0.5, 1), (2.5, 0)] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let undo = resolved.apply_state(&mut document).unwrap();
				let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
				let whole = extract(&document);
				undo.restore(&mut document);
				assert_eq!(whole.guis.len(), guis, "a {taking}, at {time} s");
				assert!(reused == whole, "a {taking}, at {time} s: {} GUIs, {:?}", reused.guis.len(), reused.skipped_guis);
			}
		}
	}

	/// What is drawn alone (`--select`) and lies in a model outside any part goes by that model's pivot, whatever moves that: its
	/// PrimaryPart, by itself or with what holds it, or its parts when it has none; a BillboardGui goes by the box of its parts.
	#[test]
	fn what_is_selected_goes_by_the_pivot_of_the_model_it_is_in() {
		use crate::scene::playback::Playback;
		let place = |time: f32, position: [f32; 3]| serde_json::json!({"at": time, "target": "Roots.Rig.Base", "set": {"Position": position}});
		let side = serde_json::json!({"at": 1, "target": "Roots.Rig.Side", "set": {"Position": [0, 0, 30]}});
		let put_in = serde_json::json!({"at": 1, "target": "Roots.Far", "parent": "Roots.Rig"});
		// (what the model's pivot is, what is selected, what happens at 1 s, whether that moves it, and whether it is kept)
		let cases = [
			("its PrimaryPart", "Gear", place(1.0, [0.0, 0.0, 20.0]), true, false),
			("its PrimaryPart", "Gear.Lamp", place(1.0, [0.0, 0.0, 20.0]), true, false),
			("its PrimaryPart", "Gear", side.clone(), false, true),
			("its own", "Gear", place(1.0, [0.0, 0.0, 20.0]), false, true),
			("its parts'", "Gear", side.clone(), true, false),
			("its parts'", "Gear", put_in, true, false),
			("its PrimaryPart", "Sign", side, true, false),
		];
		for (pivot, selected, action, moves, kept) in cases {
			let what = format!("{selected}, by {pivot}, {action}");
			let mut model = ModelBuilder::new("Roots");
			let rig = model.child(model.model, InstanceBuilder::new("Model").with_name("Rig"));
			let [base, side, _] = [("Base", 0.0), ("Side", 10.0), ("Far", 40.0)].map(|(name, x)| model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() }));
			model.dom.transfer_within(base, rig);
			model.dom.transfer_within(side, rig);
			match pivot {
				"its PrimaryPart" => model.set(rig, "PrimaryPart", Variant::Ref(base)),
				"its own" => model.set(rig, "WorldPivotData", Variant::OptionalCFrame(Some(rbx_dom_weak::types::CFrame::new(rbx_dom_weak::types::Vector3::new(1.0, 2.0, 3.0), rbx_dom_weak::types::Matrix3::identity())))),
				_ => {}
			}
			let gear = model.child(rig, InstanceBuilder::new("Folder").with_name("Gear"));
			let lamp = model.child(gear, InstanceBuilder::new("Attachment").with_name("Lamp"));
			model.child(lamp, InstanceBuilder::new("PointLight"));
			let sign = model.child(rig, InstanceBuilder::new("BillboardGui").with_name("Sign").with_property("Size", rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(2.0, 0), rbx_dom_weak::types::UDim::new(2.0, 0))));
			model.child(sign, InstanceBuilder::new("Frame").with_property("Size", rbx_dom_weak::types::UDim2::new(rbx_dom_weak::types::UDim::new(1.0, 0), rbx_dom_weak::types::UDim::new(1.0, 0))));
			let mut document = model.into_document();
			document.select(&format!("Roots.Rig.{selected}")).unwrap();
			let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": [action] })).unwrap();
			let mut reuse: Option<RootReuse> = None;
			let mut frame = |time: f32| {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let undo = resolved.apply_state(&mut document).unwrap();
				let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
				assert_eq!(reuse.count(), kept as usize, "{what}");
				let reused = extract_reusing(&document, reuse, &undo);
				assert!(reused == extract(&document), "{what}, at {time} s");
				assert_eq!(reused.lights.len() + reused.guis.len(), 1, "{what}, at {time} s");
				undo.restore(&mut document);
				reused
			};
			let frames = [0.5, 1.5, 2.5, 1.25, 0.25].map(&mut frame);
			let changed = [1, 2, 3, 4].map(|at: usize| frames[at].lights != frames[0].lights || frames[at].guis != frames[0].guis);
			assert_eq!(changed, [moves, moves, moves, false], "{what}");
		}
	}

	/// A reference into a deep tree of folders that a playback all moves is held once for each of its ends, and moving any of those folders
	/// still has what names something in it read again.
	#[test]
	fn a_reference_is_held_once_however_deep_its_ends_are() {
		use crate::scene::playback::Playback;
		const DEPTH: usize = 30;
		let mut model = ModelBuilder::new("Roots");
		let [rope, _] = [("Rope", 0.0), ("Into", 10.0)].map(|(name, x)| model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() }));
		let near = model.child(rope, InstanceBuilder::new("Attachment").with_name("Near"));
		let mut deepest = rope;
		for _ in 0..DEPTH {
			deepest = model.child(deepest, InstanceBuilder::new("Folder").with_name("In"));
		}
		let far = model.child(deepest, InstanceBuilder::new("Attachment").with_name("Far"));
		for _ in 0..40 {
			model.child(deepest, InstanceBuilder::new("ObjectValue").with_property("Value", Variant::Ref(near)));
		}
		model.child(rope, InstanceBuilder::new("Beam").with_name("Line").with_property("Attachment0", Variant::Ref(near)).with_property("Attachment1", Variant::Ref(far)));
		model.child(model.model, InstanceBuilder::new("Folder").with_name("Store"));
		let mut document = model.into_document();
		for depth in [1, DEPTH / 2, DEPTH] {
			let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
				{"at": 1, "target": format!("Roots.Rope{}", ".In".repeat(depth)), "parent": "Roots.Into"},
				{"at": 2, "target": "Roots.Into", "set": {"Position": [0, 0, 20]}},
				{"at": 3, "target": "Roots.Rope", "class": "Folder", "parent": "Roots.Store"},
			]})).unwrap();
			let mut reuse: Option<RootReuse> = None;
			let mut beams = Vec::new();
			for time in [0.5f32, 1.5, 2.5, 3.5, 2.25, 1.25, 0.25] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let undo = resolved.apply_state(&mut document).unwrap();
				let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
				let held: usize = reuse.stretches.parting.values().map(Vec::len).sum();
				let links: usize = reuse.stretches.parting_under.values().map(Vec::len).sum();
				assert!((41..=2 * 41).contains(&held) && links <= DEPTH, "{held} references held, {links} links");
				assert_eq!(reuse.count(), 2, "both parts kept");
				let reused = extract_reusing(&document, reuse, &undo);
				assert!(reused == extract(&document), "folder {depth}, at {time} s");
				beams.push(reused.beams.clone());
				undo.restore(&mut document);
			}
			assert!(beams[0] != beams[1] && beams[1] != beams[2] && beams[4] == beams[2] && beams[5] == beams[1] && beams[6] == beams[0], "folder {depth}");
		}
	}

	/// What a deep tree of folders holds at each depth is kept as a playback moves the whole tree, and each folder costs one level however deep
	/// it is, frame after frame and back in time. As a folder within the tree moves too, only what is under that one is read again: of the
	/// Models beside each folder as many as there are from its depth on.
	#[test]
	fn what_a_moved_tree_holds_at_each_depth_costs_a_level_a_folder() {
		use super::Unit;
		use crate::scene::playback::Playback;
		use std::sync::Arc;
		const DEPTH: usize = 10_000;
		let mut model = ModelBuilder::new("Roots");
		let part = |model: &mut ModelBuilder, holder, name: &str, x: f32| {
			let part = model.part(&PartSpec { name: name.into(), cframe: Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)), ..Default::default() });
			model.dom.transfer_within(part, holder);
		};
		let roots = model.model;
		part(&mut model, roots, "Near", 0.0);
		model.child(roots, InstanceBuilder::new("Folder").with_name("Store"));
		let mut deepest = roots;
		for depth in 1..=DEPTH {
			deepest = model.child(deepest, InstanceBuilder::new("Folder").with_name("In"));
			model.child(deepest, InstanceBuilder::new("Model").with_name("Empty"));
			if [DEPTH / 4, DEPTH].contains(&depth) {
				part(&mut model, deepest, "Held", depth as f32);
			}
		}
		let mut document = model.into_document();
		let mut actions = vec![
			serde_json::json!({"at": 1, "target": "Roots.In", "parent": "Roots.Store"}),
			serde_json::json!({"at": 3, "target": format!("Roots{}", ".In".repeat(DEPTH / 2)), "parent": "Roots.Store"}),
		];
		actions.extend((0..40).map(|frame| serde_json::json!({"at": f64::from(frame) / 10.0, "target": "Roots.Near", "set": {"Transparency": f64::from(frame % 9) / 10.0}})));
		actions.sort_by(|a, b| a["at"].as_f64().unwrap().total_cmp(&b["at"].as_f64().unwrap()));
		let playback: Playback = serde_json::from_value(serde_json::json!({ "actions": actions })).unwrap();
		let mut reuse: Option<RootReuse> = None;
		let mut last: Option<(usize, u64, Scene)> = None;
		// 40 frames, and the same back
		for frame in (0..40).chain((0..40).rev()) {
			let time = (frame as f32 + 0.5) / 10.0;
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
			assert!(reuse.count() >= DEPTH, "{} stretches kept", reuse.count());
			let reused = extract_reusing(&document, reuse, &undo);
			assert!(reused == extract(&document), "at {time} s");
			undo.restore(&mut document);
			// (a piece read just now holds no warnings and no room for any: room in it marks it as read by an earlier frame)
			let stretches = reuse.stretches.clone();
			let empties = stretches.units.iter().zip(&mut reuse.pieces).filter(|(unit, _)| matches!(unit, Unit::Tree { root, kept: true } if document.dom.get_by_ref(*root).is_some_and(|instance| instance.name == "Empty")));
			let (mut models, mut read) = (0, 0);
			for (_, piece) in empties {
				let warnings = &mut piece.as_mut().unwrap().1.warnings;
				models += 1;
				if warnings.capacity() == 0 {
					read += 1;
					warnings.reserve(1);
				}
			}
			assert_eq!(models, DEPTH, "at {time} s");
			let moves = [10, 30].iter().filter(|&&at| frame >= at).count();
			assert!(reuse.places.last.len() <= DEPTH, "{} levels at {time} s", reuse.places.last.len());
			if let Some((before, given, scene)) = last {
				let new = [&reused, &scene].map(|scene| scene.parts.iter().filter(|part| part.path.ends_with(".Held")).cloned().collect::<Vec<_>>());
				let kept = [0, 1].map(|at| Arc::ptr_eq(&new[0][at], &new[1][at]));
				let places = (reuse.places.given - given) as usize;
				match (before, moves) {
					(0, 1) => assert_eq!((kept, read, places), ([false; 2], DEPTH, DEPTH), "at {time} s"),
					(1, 0) => assert_eq!((kept, read, places), ([false; 2], DEPTH, 0), "at {time} s"),
					(1, 2) | (2, 1) => assert_eq!((kept, read, places), ([true, false], DEPTH / 2 + 1, DEPTH / 2 + 1), "at {time} s"),
					_ => assert_eq!((kept, read, places), ([true; 2], 0, 0), "at {time} s"),
				}
			}
			last = Some((moves, reuse.places.given, reused));
		}
	}

	/// The parts under a Model are a character's while its Humanoid is there, kept ones too.
	#[test]
	fn parts_are_a_characters_while_its_humanoid_is_there() {
		use crate::scene::playback::{Playback, spec};
		let mut model = ModelBuilder::new("Roots");
		let rig = model.child(model.model, InstanceBuilder::new("Model").with_name("Rig"));
		let folder = model.child(model.model, InstanceBuilder::new("Folder").with_name("Gear"));
		model.child(model.model, InstanceBuilder::new("Folder").with_name("Store"));
		for (name, holder) in [("Torso", rig), ("Sword", folder)] {
			let part = model.part(&PartSpec { name: name.into(), ..Default::default() });
			model.dom.transfer_within(part, holder);
		}
		model.child(rig, InstanceBuilder::new("Humanoid"));
		let mut document = model.into_document();
		let moved = |text: &str| spec::parent(text).unwrap();
		let playback = Playback { actions: vec![moved("Roots.Rig.Humanoid=Roots.Store@1"), moved("Roots.Rig.Humanoid=Roots.Rig@2"), moved("Roots.Gear=Roots.Rig@3"), moved("Roots.Gear=Roots@4")], ..Default::default() };
		let mut reuse: Option<RootReuse> = None;
		for time in [0.0f32, 0.5, 1.5, 2.5, 3.5, 4.5, 1.25, 3.25, 0.25] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
			let reused = extract_reusing(&document, reuse, &undo);
			assert!(reused == extract(&document), "at {time} s");
			let in_character = |name: &str| reused.parts.iter().find(|part| part.path.ends_with(name)).unwrap().in_character;
			assert_eq!((in_character("Torso"), in_character("Sword")), (!(1.0..2.0).contains(&time), (3.0..4.0).contains(&time)), "at {time} s");
			undo.restore(&mut document);
		}
	}

	/// A limb drawn alone (`--select`) has the colours its character has at each moment.
	#[test]
	fn a_selected_limb_has_its_characters_colors() {
		use crate::scene::playback::{Playback, spec};
		let red = rbx_dom_weak::types::Color3::new(1.0, 0.0, 0.0);
		let mut model = ModelBuilder::new("Roots");
		let rig = model.child(model.model, InstanceBuilder::new("Model").with_name("Rig"));
		model.child(rig, InstanceBuilder::new("Humanoid"));
		model.child(rig, InstanceBuilder::new("BodyColors").with_property("HeadColor3", red));
		let head = model.part(&PartSpec { name: "Head".into(), ..Default::default() });
		model.dom.transfer_within(head, rig);
		let mut document = model.into_document();
		document.select("Roots.Rig.Head").unwrap();
		let playback = Playback { actions: vec![spec::set("Roots.Rig.BodyColors.HeadColor3=0,1,0@1").unwrap()], ..Default::default() };
		let mut reuse: Option<RootReuse> = None;
		for (time, color) in [(0.5f32, Vec3::X), (1.5, Vec3::Y), (0.25, Vec3::X)] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
			assert!(reused == extract(&document) && reused.parts[0].color == color, "at {time} s: {}", reused.parts[0].color);
			undo.restore(&mut document);
		}
	}

	/// A place's Humanoid drawn alone (`--select`) has its name over its character's Head at each moment.
	#[test]
	fn a_selected_humanoid_has_its_name_over_its_head() {
		use crate::scene::playback::Playback;
		let mut model = ModelBuilder::new("Roots");
		let top = model.dom.root_ref();
		let workspace = model.child(top, InstanceBuilder::new("Workspace"));
		let rig = model.child(workspace, InstanceBuilder::new("Model").with_name("Rig"));
		model.child(rig, InstanceBuilder::new("Humanoid"));
		let [root, head] = ["HumanoidRootPart", "Head"].map(|name| model.part(&PartSpec { name: name.into(), ..Default::default() }));
		model.dom.transfer_within(root, rig);
		model.dom.transfer_within(head, rig);
		model.set(rig, "PrimaryPart", Variant::Ref(root));
		let mut document = model.into_document();
		document.is_place = true;
		document.select("Workspace.Rig.Humanoid").unwrap();
		let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [{"at": 1, "target": "Workspace.Rig.Head", "set": {"Position": [0, 20, 0]}}]})).unwrap();
		let mut reuse: Option<RootReuse> = None;
		for (time, height) in [(0.5f32, 0.0), (1.5, 20.0), (0.25, 0.0)] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let reused = extract_reusing(&document, reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched())), &undo);
			assert!(reused == extract(&document), "at {time} s");
			let crate::scene::guis::GuiKind::NameTag(tag) = &reused.guis[0].kind else { panic!("no name tag at {time} s") };
			assert_eq!(tag.head.y, height, "at {time} s");
			undo.restore(&mut document);
		}
	}

	/// A playback over a file that writes a BodyColors, or parents one, draws the file by its BodyColors at every moment, as a document whose
	/// limbs nothing wrote, in a clip that keeps what doesn't change too. One that paints a limb alone draws what the file has, and the paint
	#[test]
	fn a_playback_that_touches_a_body_colors_draws_by_it() {
		use crate::scene::load::read_bytes_as;
		use crate::scene::playback::Playback;
		use rbx_dom_weak::types::{Color3, Color3uint8};
		let mut model = ModelBuilder::new("Rigs");
		let root = model.model;
		for (name, own) in [("One", Color3uint8::new(0, 0, 255)), ("Two", Color3uint8::new(255, 255, 0))] {
			let rig = model.child(root, InstanceBuilder::new("Model").with_name(name));
			model.child(rig, InstanceBuilder::new("Humanoid"));
			model.child(rig, InstanceBuilder::new("Part").with_name("Head").with_property("Color", own));
			if name == "One" {
				let red = Color3::new(1.0, 0.0, 0.0);
				model.child(rig, InstanceBuilder::new("BodyColors").with_property("HeadColor3", red).with_property("TorsoColor3", red));
			}
			model.child(rig, InstanceBuilder::new("Part").with_name("Torso").with_property("Color", own));
		}
		let bytes = model.to_rbxm().unwrap();
		let body_colors = "Rigs.One.BodyColors";
		let (blue, red, green, yellow) = (Vec3::Z, Vec3::X, Vec3::Y, Vec3::new(1.0, 1.0, 0.0));
		// (the heads and torsos of One and Two at 0 s and at 2 s)
		let cases = [
			("a set", true, serde_json::json!({ "actions": [{ "target": body_colors, "at": 1, "set": { "HeadColor3": [0, 1, 0] } }] }), [red, red, yellow, yellow], [green, red, yellow, yellow]),
			// (a palette colour set beside a HeadColor3 changes nothing here: r-object reads the Color3 first. In Roblox it writes the Color3 too)
			("a palette set", true, serde_json::json!({ "actions": [{ "target": "Rigs", "class": "BodyColors", "at": 1, "set": { "HeadColor": 23 } }] }), [red, red, yellow, yellow], [red, red, yellow, yellow]),
			("a tween", true, serde_json::json!({ "tweens": [{ "target": body_colors, "property": "TorsoColor3", "at": 1, "duration": 0.5, "to": [0, 1, 0] }] }), [red, red, yellow, yellow], [red, green, yellow, yellow]),
			("into another character", true, serde_json::json!({ "actions": [{ "target": "Rigs", "class": "BodyColors", "at": 1, "parent": "Rigs.Two" }] }), [red, red, yellow, yellow], [blue, blue, red, red]),
			("out of its character", true, serde_json::json!({ "actions": [{ "target": body_colors, "at": 1, "parent": "" }] }), [red, red, yellow, yellow], [blue, blue, yellow, yellow]),
			("a painted limb", false, serde_json::json!({ "actions": [{ "target": "Rigs.One.Head", "at": 1, "set": { "Color": [0, 1, 0] } }] }), [red, blue, yellow, yellow], [green, blue, yellow, yellow]),
			("another instance parented", false, serde_json::json!({ "actions": [{ "target": "Rigs.Two.Head", "at": 1, "parent": "" }] }), [red, blue, yellow, yellow], [red, blue, yellow, yellow]),
		];
		for (case, touches, playback, first, last) in cases {
			let playback: Playback = serde_json::from_value(playback).unwrap();
			let (mut document, mut unwritten) = (read_bytes_as(&bytes, false).unwrap(), read_bytes_as(&bytes, true).unwrap());
			playback.played_on(&mut document);
			assert_eq!(document.limbs_written, !touches, "{case}");
			let mut reuse: Option<RootReuse> = None;
			for time in [0.0f32, 1.2, 2.0, 0.5, 1.0, 2.0, 0.0] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let undo = resolved.apply_state(&mut document).unwrap();
				let reuse = reuse.get_or_insert_with(|| RootReuse::new(&document, &resolved.touched()));
				let scene = extract_reusing(&document, reuse, &undo);
				assert!(scene == extract(&document), "{case} at {time} s");
				undo.restore(&mut document);
				let colors = |scene: &crate::scene::Scene| -> Vec<(String, Vec3)> { scene.parts.iter().map(|part| (part.path.clone(), part.color)).collect() };
				// (and the document `cost` places its views by)
				let counted = Playback::document_at(&bytes, None, Some(&Playback { time, ..playback.clone() })).unwrap();
				assert_eq!(colors(&extract(&counted)), colors(&scene), "{case} at {time} s, for cost");
				if touches {
					let undo = playback.resolve_at(&unwritten, time).unwrap().apply_state(&mut unwritten).unwrap();
					assert_eq!(colors(&scene), colors(&extract(&unwritten)), "{case} at {time} s");
					undo.restore(&mut unwritten);
				}
				if time == 0.0 || time == 2.0 {
					let expected = if time == 0.0 { first } else { last };
					let names = ["One.Head", "One.Torso", "Two.Head", "Two.Torso"];
					for (path, color) in colors(&scene) {
						let index = names.iter().position(|name| path.ends_with(name)).unwrap();
						assert_eq!(color, expected[index], "{case} at {time} s: {path}");
					}
				}
			}
		}
	}
}
