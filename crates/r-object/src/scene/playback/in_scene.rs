//! What the crate `scene` has of `scene::playback`, which itself is in `playback`

use super::*;
use anyhow::Result;
use anyhow::bail;
use glam::Affine3A;
use glam::Vec3;
use rbx_dom_weak::types::{Ref, Variant};
use serde::Deserialize;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Action {
	/// Seconds after the start.
	#[serde(default)]
	pub at: f32,
	/// A dotted instance path from the file's root (as `select`; every instance of that path; `*` any
	/// child). Emit, enabled, timeScale and clear apply to it and to the ParticleEmitters, Trails,
	/// Beams, lights, Highlights and post effects under it; `set` and `parent` to it alone.
	pub target: String,
	/// ParticleEmitter:Emit(n), or a mode reading each emitter's EmitCount, EmitDelay and EmitDuration
	/// attributes ([`ByAttributes`]): "attributes" (EmitCount after EmitDelay, enabled from the call
	/// for EmitDuration), "immediate" (the same without the delay), "cutscene" (cutscene timing) or
	/// "delayed" (the calibration runs').
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub emit: Option<Emit>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub enabled: Option<bool>,
	/// With `enabled`: a switch that wins, as the command line's `--enable` / `--disable` are. From
	/// `at` on, what it reaches stays switched so whatever else the playback does (other switches,
	/// sets and tweens of Enabled), wherever the playback parents it, and what the playback parents
	/// under it is reached too; switched off, it emits nothing more. A later forced switch takes over.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub force: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub time_scale: Option<f32>,
	/// ParticleEmitter:Clear(), Trail:Clear(). A Beam's texture scroll starts again at 0 in its frame.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub clear: bool,
	/// Beam:SetTextureOffset(offset): where a beam's texture cycle stands from this time on, in cycles; its TextureSpeed goes
	/// on from there. "Increasing the offset will act in the inverse direction to the TextureSpeed property", and it does
	/// nothing to a beam without a texture.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub texture_offset: Option<f32>,
	/// Emit, enabled, timeScale and clear apply only to instances of this class (or one inheriting it)
	/// under the target (e.g. "Trail": a projectile's trails, not its emitters); `set` and `parent`
	/// then apply to every such instance at or under it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub class: Option<String>,
	/// Properties of the target from this time on (numbers, booleans, [x, y, z] vectors and colours,
	/// 12-number CFrames, strings and content URIs, sequences and ranges, an instance reference as the
	/// dotted path of the instance it names or null for none), or relative to its value then (`{"add":
	/// 4}`, numbers and vectors), or as in the file (`{"initial": true}`).
	#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
	pub set: BTreeMap<String, serde_json::Value>,
	/// The target's parent from this time on: a dotted path (`Lighting`, where a post effect an effect
	/// carries takes effect, as code parents it there), or "" for none (out of the world, as `Parent =
	/// nil`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub parent: Option<String>,
	/// With an `emit` count: the world CFrame (12 numbers) of the emitter's part or attachment at the
	/// call, as recordings write it. Read and checked, not drawn from: a Roblox client spawns an Emit's
	/// particles at its next particle step, from where the emitter is then, so the bursts of a script
	/// that moves an attachment between Emit calls in one frame all leave from its last place, and an
	/// Emit called after a frame's render from where the next frame's step finds it (notes/render.md
	/// "Playback"). A burst leaves from where the playback has the part or attachment at its frame.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub cframe: Option<Vec<f32>>,
	/// With `cframe`, an emitter on a part: the part's Size at the call. Not drawn from either: a part
	/// emitter spawns over the part's Size at the burst's frame.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub part_size: Option<[f32; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Emit {
	Count(u32),
	/// "attributes", "immediate", "cutscene" or "delayed" ([`ByAttributes`])
	Mode(String),
}

/// A property of one target over time (numbers, vectors, colours, CFrames), one of two ways:
/// - `keys`: between keyframes, each segment eased like TweenService (`easing` / `direction` of the
///   key it ends at; Linear when absent), the first key's value before it and the last's after it:
///   the property at every moment.
/// - `to`: as `TweenService:Create(target, TweenInfo.new(duration, easing, direction, repeatCount,
///   reverses, delay), {[property] = to}):Play()` at `at`: from the value the property has when it
///   starts to `to` (TweenInfo's defaults: 1 s, Quad, Out), back again each time with `reverses`; a
///   later tween of the property takes over from where this one is, and a set while it runs is lost.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tween {
	pub target: String,
	pub property: String,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub keys: Vec<TweenKey>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub to: Option<serde_json::Value>,
	/// When `Play` is called (seconds after the start); the tween starts `delay` later.
	#[serde(default)]
	pub at: f32,
	#[serde(default = "one_second")]
	pub duration: f32,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub easing: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub direction: Option<String>,
	/// Times played again after the first (-1: for ever).
	#[serde(default)]
	pub repeat_count: i32,
	#[serde(default)]
	pub reverses: bool,
	#[serde(default)]
	pub delay: f32,
	/// The tween applies to every instance of this class (or one inheriting it) at or under the
	/// target instead: "Light" fades every light of an effect, as effect scripts often do.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub class: Option<String>,
}

impl Tween {
	/// When its value starts to change, and when it ends: `delay` comes before every iteration, and one that repeats for
	/// ever is counted for its first.
	#[doc(hidden)]
	pub fn span(&self) -> (f32, f32) {
		let from_zero = |seconds: f32| if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
		let (at, delay, duration) = (from_zero(self.at), from_zero(self.delay), from_zero(self.duration));
		let iterations = if self.repeat_count < 0 { 1.0 } else { self.repeat_count as f32 + 1.0 };
		(at + delay, at + (delay + duration * if self.reverses { 2.0 } else { 1.0 }) * iterations)
	}
}

fn one_second() -> f32 {
	1.0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TweenKey {
	pub at: f32,
	pub value: serde_json::Value,
	/// `Enum.EasingStyle` name (Linear when absent) and `Enum.EasingDirection` name (Out).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub easing: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub direction: Option<String>,
}

/// A target's world CFrame over time (a part's CFrame, a model's pivot, an attachment's world
/// CFrame): everything under it moves with it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
	pub target: String,
	pub keys: Vec<MotionKey>,
	/// The keys are in the target's own frame at rest (its pose is its rest CFrame times the key):
	/// [0, 0, -20] is 20 studs ahead of where it stands.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub relative: bool,
	/// Only the instances at the path holding this CollectionService tag move: a path names every
	/// same-named sibling (a map's "Models.Part" is one CameraFollow mist host and 49 floors).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tagged: Option<String>,
	/// From this moment physics moves it (a recording's free fall): its LockedToPart particles stay
	/// where it left them (a capture Studio's playtest client: four locked particles, their emitters on or off,
	/// TimeScale 1 or 0.125, stayed put while their parts fell 27 studs in a playtest; a CFrame write
	/// carries them).
	#[serde(default, rename = "physicsFrom", skip_serializing_if = "Option::is_none")]
	pub physics_from: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MotionKey {
	pub at: f32,
	/// `CFrame.new(x, y, z, R00, R01, R02, R10, R11, R12, R20, R21, R22)` components; a position alone
	/// ([x, y, z]) keeps the target's rotation at rest.
	pub cframe: Vec<f32>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub easing: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub direction: Option<String>,
}

/// One particle emission of an emitter's playback: when it was born on the emitter's clocks (its age at the moment
/// drawn is the time on them since: [`ParticleEmitter::age`](super::particles::ParticleEmitter::age)), where the
/// emitter was then, its velocity (VelocityInheritance) and the particle's random stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Birth {
	/// The recording's time it was emitted at: what its emitter was set to then is its own from there on
	/// ([`ParticleEmitter::born_with`](super::particles::ParticleEmitter::born_with))
	pub at: f32,
	/// The emitter's particle time it was born at
	pub born: f32,
	/// The emitter's spawning clock then (its death test reads its age by that clock:
	/// [`ParticleEmitter::lived`](super::particles::ParticleEmitter::lived))
	pub spawned: f32,
	pub cframe: Affine3A,
	/// How fast its part went then, at the part's centre
	pub velocity: Vec3,
	/// How fast its part turned then, as the recording says ([`Resolved::told_velocity`]): it adds to a particle born away from the centre
	pub spin: Vec3,
	pub stream: u64,
	/// Its place among the emitter's spawns, from 0: Emit's and Rate's alike in time order, a frame's
	/// bursts before its Rate spawns (a Random flipbook's frames follow it: render::particles::flipbook).
	pub index: u64,
	/// The emitting part's size then, or zero for an attachment, even after reparenting.
	pub size: Vec3,
	/// A LockedToPart particle's frame now when not the emitter's: where the emitter was as physics
	/// took its part over ([`Motion::physics_from`]), or where it was born after that.
	pub follow: Option<Affine3A>,
}

impl Birth {
	/// Rate spawns count up from one. Emit calls have their own stream range.
	#[doc(hidden)]
	pub const BURST_STREAM: u64 = 1 << 40;
}

/// An emitter's [`Birth`]s at the moment drawn ([`super::particles::ParticleEmitter::births`]): shared, so a live scene's
/// emitter goes on from the frame before's ([`live_emitters`]) without copying them.
pub type Births = std::sync::Arc<std::collections::VecDeque<Birth>>;

/// Every instance at a dotted path from the file's root (siblings may share a name; `*` is every
/// child: `Lighting.*`, all that is in Lighting); the empty path is everything drawn (the document's
/// roots).
pub fn resolve(document: &Document, path: &str) -> Result<Vec<Ref>> {
	if super::super::load::trim_path(path).is_empty() {
		return Ok(document.roots.clone());
	}
	let segments = super::super::load::steps_in(&document.dom, path)?;
	let mut current = vec![document.dom.root_ref()];
	for segment in &segments {
		let mut next = Vec::new();
		for referent in &current {
			let Some(instance) = document.dom.get_by_ref(*referent) else {
				continue;
			};
			next.extend(instance.children().iter().copied().filter(|&child| segment == "*" || document.dom.get_by_ref(child).is_some_and(|child| &child.name == segment)));
		}
		// a name that is not there is a mistake; every child of what has none is nothing
		if next.is_empty() && segment != "*" {
			bail!("playback: no instance {path:?} ({segment:?} not found)");
		}
		current = next;
	}
	Ok(current)
}

/// Whether a CFrame's axes are off unit length or square (a window camera's skewed CFrame).
#[doc(hidden)]
pub fn skewed(cframe: &Affine3A) -> bool {
	let m = cframe.matrix3;
	let (x, y, z) = (Vec3::from(m.x_axis), Vec3::from(m.y_axis), Vec3::from(m.z_axis));
	[x, y, z].iter().any(|axis| (axis.length() - 1.0).abs() > 0.01) || x.dot(y).abs() > 0.01 || y.dot(z).abs() > 0.01 || z.dot(x).abs() > 0.01
}

/// One change a moment's state made to the file's ([`Undo::changes`]).
pub enum Change {
	/// A property of an instance
	Property(Ref, rbx_dom_weak::Ustr),
	/// An instance's parent, and the parent it had
	Parent(Ref, Ref),
}

/// What `LiveState::apply` changed in the document drawn.
#[derive(Default, Debug)]
#[doc(hidden)]
pub struct Changes {
	/// Each property set or put back
	#[doc(hidden)]
	pub props: Vec<(Ref, rbx_dom_weak::Ustr)>,
	/// Each instance put under another parent, with the one it had
	#[doc(hidden)]
	pub parents: Vec<(Ref, Ref)>,
	/// Each parent whose children's order changed
	#[doc(hidden)]
	pub orders: Vec<Ref>,
	/// The instances that came (each new subtree's top)
	#[doc(hidden)]
	pub came: Vec<Ref>,
}

/// What `Resolved::apply_state` changed in a document, to put back with [`Undo::restore`]: the
/// document then draws another moment without being read again (a video's frames).
#[derive(Default)]
pub struct Undo {
	changes: Vec<Was>,
	/// Each parent whose child list lost an instance, mapped once to its original child order before
	/// any reparenting in this frame (avoids O(N^2) order clones and O(N^3) restores when thousands
	/// of instances leave one container).
	parent_orders: std::collections::HashMap<Ref, Vec<Ref>>,
	/// First parent each reparented referent had before this frame, in first-seen order so restoring
	/// single-move batches preserves original child order on the first pass.
	reparented: Vec<(Ref, Ref)>,
	reparented_seen: std::collections::HashSet<Ref>,
	/// [`Document::attached`] before it.
	attached: std::collections::HashMap<Ref, f32>,
}

/// One change [`Undo`] puts back.
enum Was {
	/// A property and what it held (None: unset).
	Property(Ref, rbx_dom_weak::Ustr, Option<Variant>),
	/// An instance's parent before this reparent.
	Parent(Ref, Ref),
}

/// The original file values needed when a live playback keeps the applied frame.
#[doc(hidden)]
pub struct Originals {
	pub props: std::collections::HashMap<(Ref, rbx_dom_weak::Ustr), Option<Variant>, foldhash::fast::RandomState>,
	pub file_parent: std::collections::HashMap<Ref, Ref, foldhash::fast::RandomState>,
	pub file_orders: std::collections::HashMap<Ref, Vec<Ref>, foldhash::fast::RandomState>,
}

impl Undo {
	#[doc(hidden)]
	pub fn replace_attached(&mut self, document: &mut Document, attached: std::collections::HashMap<Ref, f32>) {
		self.attached = std::mem::replace(&mut document.attached, attached);
	}

	#[doc(hidden)]
	pub fn into_originals(self) -> Originals {
		use std::collections::HashMap;
		let mut props: HashMap<(Ref, rbx_dom_weak::Ustr), Option<Variant>, foldhash::fast::RandomState> = HashMap::default();
		for was in self.changes {
			if let Was::Property(referent, name, old) = was {
				props.entry((referent, name)).or_insert(old);
			}
		}
		let mut file_parent: HashMap<Ref, Ref, foldhash::fast::RandomState> = HashMap::default();
		for (referent, orig_parent) in self.reparented {
			file_parent.insert(referent, orig_parent);
		}
		let file_orders: HashMap<Ref, Vec<Ref>, foldhash::fast::RandomState> = self.parent_orders.into_iter().collect();
		Originals { props, file_parent, file_orders }
	}


	/// What the state changed, in the order it changed it.
	pub fn changes(&self) -> impl Iterator<Item = Change> + '_ {
		self.changes.iter().map(|was| match was {
			Was::Property(referent, name, _) => Change::Property(*referent, *name),
			Was::Parent(referent, parent) => Change::Parent(*referent, *parent),
		})
	}

	/// Puts every change back as it was.
	pub fn restore(self, document: &mut Document) {
		document.attached = self.attached;
		for was in self.changes.into_iter().rev() {
			if let Was::Property(referent, name, old) = was
				&& let Some(instance) = document.dom.get_by_ref_mut(referent)
			{
				match old {
					Some(value) => {
						instance.properties.insert(name, value);
					}
					None => {
						instance.properties.remove(&name);
					}
				}
			}
		}
		// Restore reparented children in their original parent's saved child order first so bulk
		// restores append directly in original order (O(N)) even when detaches ran in reverse order.
		let mut original_parent: std::collections::HashMap<Ref, Ref, foldhash::fast::RandomState> =
			self.reparented.iter().copied().collect();
		for (parent, order) in &self.parent_orders {
			for &child in order {
				if original_parent.get(&child) == Some(parent) {
					document.dom.transfer_within(child, *parent);
					original_parent.remove(&child);
				}
			}
		}
		for (referent, parent) in self.reparented {
			if original_parent.remove(&referent).is_some() {
				document.dom.transfer_within(referent, parent);
			}
		}
		for (parent, order) in self.parent_orders {
			let prefix = match document.dom.get_by_ref(parent) {
				Some(instance) => {
					let current = instance.children();
					if current == order.as_slice() {
						continue;
					}
					current.iter().zip(&order).take_while(|(a, b)| a == b).count()
				}
				None => continue,
			};
			for child in &order[prefix..] {
				if document.dom.get_by_ref(*child).is_some_and(|instance| instance.parent() == parent) {
					document.dom.transfer_within(*child, parent);
				}
			}
		}
	}

	/// Sets a property of `referent`, keeping what it held.
	#[doc(hidden)]
	pub fn set(&mut self, document: &mut Document, referent: Ref, name: &str, value: Variant) {
		// a part moved or resized keeps the random draws of where it was loaded (Part::seed)
		if matches!(name, "CFrame" | "Size") {
			document.keep_seed(referent);
		}
		if let Some(instance) = document.dom.get_by_ref_mut(referent) {
			let name = rbx_dom_weak::ustr(name);
			if instance.properties.get(&name) == Some(&value) {
				return;
			}
			let old = instance.properties.insert(name, value);
			self.changes.push(Was::Property(referent, name, old));
		}
	}

	/// Parents `referent` to `parent` (none: out of the world), keeping where it was.
	#[doc(hidden)]
	pub fn reparent(&mut self, document: &mut Document, referent: Ref, parent: Ref) {
		let Some(old) = document.dom.get_by_ref(referent).map(|instance| instance.parent()) else {
			return;
		};
		if old == parent || (parent.is_some() && document.dom.get_by_ref(parent).is_none()) {
			return;
		}
		if old.is_some() {
			self.parent_orders.entry(old).or_insert_with(|| {
				document.dom.get_by_ref(old).map(|instance| instance.children().to_vec()).unwrap_or_default()
			});
		}
		if self.reparented_seen.insert(referent) {
			self.reparented.push((referent, old));
		}
		document.dom.transfer_within(referent, parent);
		self.changes.push(Was::Parent(referent, old));
	}
}
