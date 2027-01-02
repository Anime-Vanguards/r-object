//! What motion adds to a frame of a Roblox client: the shadow maps it draws again, and how many parts changed. A still view is
//! priced by what it shows ([`super::prices::DESKTOP`]); in a game most of what a fight costs beyond that is its shadows.
//!
//! How client 0.751 goes about it (notes/cost.md "Shadows in motion"):
//!
//! - A map is drawn again as something in it changes: a part moves, is resized, recoloured, faded or given another Material or Reflectance, has a
//!   Decal or a SpecialMesh changed, put in or taken out ([`dress`]), comes or goes, an invisible one or one that casts nothing too. Parts change together with those of their cell of the world, and so does a Humanoid's model
//!   ([`groups`]). A world at rest draws none.
//! - The sun has four maps, by night the moon ([`sun`]). A light with Shadows has a map for each way it shines ([`lamps`]).
//! - What has rested for a while is kept as a copy where there is enough of it, and the parts that moved lately are drawn over that.
//!
//! Beside the parts, what a frame changed of the effects on them costs the client more than a part that moves ([`Change`]): an emitter is made
//! anew by any property set on it, switched off or out of the view too, and by its part's Size or its Attachment's CFrame, not by a part that
//! carries it along. A GUI is made anew whole by any property set on anything in it ([`guis_changed`]).
//!
//! How near it comes to Stats.ShadowsDrawcallCount over eight recordings of play: notes/cost.md.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use glam::{Affine3A, Vec3};
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Ref;

use super::prices::GuiContent;
use super::{Analysis, Count, Kind, MapTriangles};
use crate::render::camera::Camera;
use crate::render::environment::{moon_direction, sun_direction};
use crate::scene::extract::blank_decals;
use crate::scene::load::Document;
use crate::scene::{Scene, SurfaceAppearance, props};

pub(crate) mod grid;
mod groups;
mod lamps;
mod sun;

type Bounds = (Vec3, Vec3);

/// The sun's four maps each take the next level of detail, up to what RenderFidelity allows.
pub(super) const STEPS: usize = 4;

/// What a frame changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Motion {
	/// The parts moved, resized, recoloured, faded, come or gone.
	pub moved: Vec<Ref>,
	/// How many Decals and Textures stand on each of them that has any: the client moves those one by one too.
	pub carried: Vec<(Ref, u32)>,
	/// How many of them have a Transparency of 1 and lie in the view.
	pub clear_moves: u64,
	/// The shadow maps drawn again: Stats.ShadowsDrawcallCount and ShadowsTriangleCount.
	pub shadows: Count,
	/// What of those are the lights', and the sky's light's.
	pub lit: Lit,
	pub skylit: Skylit,
	/// What the grid of light around the camera has the card do.
	pub grid: grid::LightGrid,
	/// At least one recorded transform track advanced in this update.
	pub tracked: bool,
	/// What costs more than a part that moves ([`Moment::changes`]).
	pub changes: Vec<(Ref, Change)>,
	/// What each ScreenGui among them that drew holds, even where it shared a draw.
	pub screens: HashMap<Ref, GuiContent>,
	/// The ViewportFrames with anything of their worlds given a property: the GUI each is in, and its parts.
	pub viewports: Vec<(Ref, u32)>,
}

/// What the lights' maps drawn again cost by (`super::prices::DESKTOP`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lit {
	pub draws: f64,
	pub maps: f64,
	/// Those of them that are drawn over a copy of what rests.
	pub copies: f64,
	/// The parts of the groups whose box each of them meets, casting or not, once for each map; a copy of what rests saves none.
	pub parts: f64,
	/// Those groups, once for each map.
	pub groups: f64,
	/// The parts that show and the emitters of every group whose box comes within [`lamps::NEAR`] of the light, met or not, once for each map.
	pub near: f64,
	/// The lights with a map due that wait for another frame's turn.
	pub waiting: f64,
}

/// What the sky's light's maps drawn again cost by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Skylit {
	/// Whether anything has a shadow of it at all.
	pub casts: bool,
	pub maps: u64,
	/// The tiles gone over in them ([`sun::WHOLE`] a map): by the draws that blur them, once for each; by those that copy what rests; and those whose copy
	/// is made again.
	pub blurred: u64,
	pub copied: u64,
	pub remade: u64,
	/// The parts of the groups in each of them, casting or not.
	pub parts: u64,
}

/// A change that costs the client's render time more than a part that moves (`super::prices::DESKTOP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
	/// A ParticleEmitter given a property, however many, or on a part resized or an Attachment placed elsewhere in its part.
	Emitter,
	/// A Decal or Texture given another picture, colour or transparency.
	Picture,
	/// A SpecialMesh scaled or changed.
	Mesh,
	/// A part given another Transparency, and a MeshPart.
	Fade,
	MeshFade,
	/// A MeshPart with no geometry hidden entirely or brought back.
	EmptyMeshHide,
	/// A part given another Size, and a MeshPart.
	Size,
	MeshSize,
	/// A part given another Color.
	Color,
	/// A MeshPart whose SurfaceAppearance was put in, taken out or changed for another.
	Look,
	/// A ParticleEmitter that came into the world or left it.
	Came,
	/// A ScreenGui with anything in it given a property.
	Screen,
	/// A BillboardGui or SurfaceGui, the same.
	Gui,
}

/// The GUIs that hold an instance of `set` ([`Moment::changes`]), each once: the client makes the whole of a ScreenGui, BillboardGui or SurfaceGui again
/// for one property of anything in it, shown or not, and no other GUI. Of a ViewportFrame's world it goes through every part again.
pub(crate) fn guis_changed(document: &Document, set: &HashSet<Ref>, content: impl Fn(Ref) -> Option<GuiContent>) -> Motion {
	let (mut guis, mut viewports) = (HashMap::new(), HashMap::new());
	for &referent in set {
		let (mut current, mut in_world, mut viewport) = (referent, false, None);
		while let Some(instance) = document.dom.get_by_ref(current) {
			let change = match instance.class.as_str() {
				"ScreenGui" => Change::Screen,
				"BillboardGui" | "SurfaceGui" => Change::Gui,
				class => {
					if class == "ViewportFrame" && in_world {
						viewport = Some(current);
					}
					in_world |= props::class_is_a(class, "PVInstance");
					current = instance.parent();
					continue;
				}
			};
			if let Some(viewport) = viewport {
				viewports.insert(viewport, current);
			} else {
				guis.insert(current, change);
			}
			break;
		}
	}
	let screens = guis.iter().filter(|&(_, &change)| change == Change::Screen).filter_map(|(&gui, _)| content(gui).map(|held| (gui, held))).collect();
	let viewports = viewports.into_iter().map(|(viewport, gui)| (gui, parts_in(document, viewport))).collect();
	Motion { changes: guis.into_iter().collect(), screens, viewports, ..Default::default() }
}

/// The parts under an instance.
fn parts_in(document: &Document, holder: Ref) -> u32 {
	let (mut parts, mut stack) = (0, vec![holder]);
	while let Some(referent) = stack.pop() {
		let Some(instance) = document.dom.get_by_ref(referent) else { continue };
		parts += u32::from(props::is_a(instance, "BasePart"));
		stack.extend(instance.children().iter().copied());
	}
	parts
}

/// The world as its shadows see it in one frame.
pub(crate) struct Moment {
	bodies: HashMap<Ref, Body>,
	/// What stands on them that costs something of its own to change.
	things: HashMap<Ref, Thing>,
	/// The sky's light, and what casts, in the groups that its maps and the lamps' take it in.
	sky: sun::Sky,
	lamps: Vec<lamps::Lamp>,
	/// None: the view of the frame after it.
	view: Option<View>,
}

/// A part of the world, drawn or not.
struct Body {
	middle: Vec3,
	member: Option<groups::Member>,
	/// What of it a frame may change.
	state: u64,
	/// Its Humanoid's model, else its mesh and its cell of the world.
	group: u64,
	transparency: f32,
	size: Vec3,
	color: Vec3,
	/// Its SurfaceAppearance.
	appearance: Option<Ref>,
	is_mesh: bool,
	empty_mesh: bool,
	/// Its Decals and Textures.
	pictures: u32,
}

impl Body {
	/// What another state of the part than it `was` costs beside a move.
	fn changes(&self, was: &Body) -> impl Iterator<Item = Change> + use<> {
		let of_mesh = |mesh: Change, part: Change| if self.is_mesh { mesh } else { part };
		[
			(self.transparency != was.transparency).then_some(if self.empty_mesh && was.empty_mesh && (self.transparency == 1.0 || was.transparency == 1.0) {
				Change::EmptyMeshHide
			} else {
				of_mesh(Change::MeshFade, Change::Fade)
			}),
			(self.size != was.size).then_some(of_mesh(Change::MeshSize, Change::Size)),
			(self.color != was.color).then_some(Change::Color),
			(self.appearance != was.appearance).then_some(Change::Look),
		]
		.into_iter()
		.flatten()
	}
}

// An unresolved URI or object can still supply geometry. Only genuinely empty content qualifies.
fn empty_mesh(instance: &Instance) -> bool {
	use rbx_dom_weak::types::{Content, Variant};
	["MeshContent", "MeshId"].into_iter().all(|name| match props::get(instance, name) {
		None => true,
		Some(Variant::Content(value)) => *value == Content::none() || value.as_uri() == Some(""),
		Some(Variant::ContentId(value)) => value.as_str().is_empty(),
		Some(Variant::String(value)) => value.is_empty(),
		_ => false,
	})
}

/// What the shadow maps and the grid of light keep from the frames before, over a timeline.
#[derive(Default)]
pub(crate) struct Held {
	sky: sun::Held,
	lamps: lamps::Held,
	grid: grid::Held,
}

impl Held {
	pub(super) fn lamp_focus(&mut self, focus: Option<[f32; 3]>) {
		self.lamps.focus = focus.map(Vec3::from);
	}
}

enum Thing {
	Emitter(Mount),
	Picture,
	Mesh,
}

/// What an emitter stands on, as far as a change of it makes the emitter anew.
#[derive(Clone, Copy)]
enum Mount {
	/// A part's Size.
	Part(Vec3),
	/// An Attachment's CFrame in its part.
	Attachment(Affine3A),
	Other,
}

impl Mount {
	fn of(document: &Document, emitter: &Instance) -> Self {
		let Some(parent) = document.dom.get_by_ref(emitter.parent()) else { return Mount::Other };
		if props::is_a(parent, "BasePart") {
			Mount::Part(props::vec3(parent, "Size", Vec3::new(4.0, 1.0, 2.0)))
		} else if props::is_a(parent, "Attachment") {
			Mount::Attachment(props::cframe(parent, "CFrame").unwrap_or(Affine3A::IDENTITY))
		} else {
			Mount::Other
		}
	}

	/// Whether nothing of it changed. A recorded Attachment is placed from the world, a thousandth of a stud off from frame to frame far from
	/// the origin.
	fn is(&self, was: &Mount) -> bool {
		match (self, was) {
			(Mount::Part(size), Mount::Part(was)) => size == was,
			(Mount::Attachment(place), Mount::Attachment(was)) => place.abs_diff_eq(*was, 2e-3),
			(Mount::Other, Mount::Other) => true,
			_ => false,
		}
	}
}

#[derive(Clone, Copy, PartialEq)]
struct View {
	eye: Vec3,
	look: Vec3,
	/// The normals of its four sides and its near plane, into it.
	planes: [Vec3; 5],
	right: Vec3,
	up: Vec3,
	/// The tangents of half its height and width.
	tall: f32,
	wide: f32,
}

impl View {
	fn of(camera: &Camera, aspect: f32) -> Self {
		let [right, up, back] = [camera.world.matrix3.x_axis, camera.world.matrix3.y_axis, camera.world.matrix3.z_axis].map(Vec3::from);
		let look = -back;
		let tall = (camera.fov.to_radians() * 0.5).tan();
		let wide = tall * aspect;
		View { eye: camera.eye, look, planes: [look * wide - right, look * wide + right, look * tall - up, look * tall + up, look].map(Vec3::normalize_or_zero), right, up, tall, wide }
	}

	/// Shadow map distances are in studs. The near plane keeps a unit direction
	/// even when the recorded camera basis is slightly off at a tile boundary.
	fn ahead(&self, distance: f32) -> Vec3 {
		self.eye + self.planes[4] * distance
	}

	/// Whether any of a box may be in the view.
	fn sees_box(&self, (low, high): &Bounds) -> bool {
		self.planes.iter().all(|plane| (Vec3::select(plane.cmpge(Vec3::ZERO), *high, *low) - self.eye).dot(*plane) >= 0.0)
	}

	/// Whether any of a ball may be in the view.
	fn sees_ball(&self, middle: Vec3, radius: f32) -> bool {
		self.planes.iter().all(|plane| (middle - self.eye).dot(*plane) >= -radius)
	}
}

impl Moment {
	/// Which lights the view hides, for the next frame's shadow maps.
	pub(super) fn test_lamps(&mut self, culler: &super::Culler) {
		if let Some(view) = &self.view {
			for lamp in &mut self.lamps {
				lamp.test(view, culler);
			}
		}
	}

	/// The world `document` holds, `scene` taken from it, before a view. What casts is known by the `analysis` of it: a frame that is only what
	/// another came after does without.
	pub fn of(document: &Document, scene: &Scene, analysis: Option<&Analysis>, camera: Option<&Camera>, aspect: f32) -> Self {
		// what casts: the parts with CastShadow that show or are under a Highlight, by what each shares a draw with, its look and its triangles
		struct Cast {
			batch: u64,
			lamp_batch: u64,
			lamp_side: Option<f32>,
			look: u64,
			triangles: MapTriangles,
		}
		let excluded = |id: &Ref| analysis.is_some_and(|a| !a.excluded_parts.is_empty() && a.excluded_parts.contains(id));
		let mut casters: HashMap<Ref, Vec<Cast>> = HashMap::new();
		for (analysis, (index, item)) in analysis.into_iter().flat_map(|analysis| analysis.items.iter().enumerate().map(move |item| (analysis, item))).filter(|(_, (_, item))| item.kind == Kind::Part) {
			let Some(part) = item.part.and_then(|index| scene.parts.get(index)).or_else(|| analysis.unseen.get(&index)) else { continue };
			let Some(referent) = part.referent.filter(|_| part.cast_shadow && (part.transparency < 1.0 || item.always)) else { continue };
			let name = |label: Option<u32>| label.and_then(|label| analysis.labels.get(label as usize)).map_or("", String::as_str);
			let variant = scene.materials.variant(part.material, &part.material_variant).map(|v| v.name.as_str());
			let look = shadow_look(name(item.appearance), variant, part.surface_appearance.as_ref());
			let batch = hashed(&(name(item.geometry), look, item.transparent));
			let of_part = casters.entry(referent).or_default();
			if of_part.is_empty() {
				let lamp_batch = if item.transparent && part.surface_appearance.is_some() {
					let material = document.dom.get_by_ref(referent).map_or(part.material, |instance| props::enum_value(instance, "Material", part.material));
					mapped_lamp_batch(batch, material)
				} else {
					batch
				};
				of_part.push(Cast { batch, lamp_batch, lamp_side: None, look, triangles: super::in_maps(item, part, &analysis.meshes) });
			}
		}
		// of a part that is seen through or not at all, the Decals cast by themselves, one without an image too (client 0.751: an unseen torso with one
		// under a Highlight, 12 triangles and 2; a block at 0.5 with one, 12 and 2 a map of the sun's, one at 1 2 alone, nothing more a seen one)
		if let Some(analysis) = analysis {
			for part in scene.parts.iter().chain(analysis.unseen.values()).chain(&analysis.blank).filter(|part| part.cast_shadow && part.transparency > 0.0) {
				let Some(referent) = part.referent else { continue };
				if excluded(&referent) {
					continue;
				}
				let lamp_side = decal_lamp_side(part, &analysis.meshes);
				let shown = part.decals.iter().filter(|decal| decal.transparency < 1.0).map(|decal| (decal.face, decal.tiling.is_some(), decal.texture.as_str()));
				let blank = document.dom.get_by_ref(referent).map_or_else(Vec::new, |part| blank_decals(document, part));
				for (face, tiled, image) in shown.chain(blank.into_iter().map(|(face, tiled)| (face, tiled, ""))) {
					let look = hashed(&(image, tiled));
					let triangles = super::decal_triangles(part, face, &analysis.meshes);
					let batch = hashed(&(super::geometry_label(part), face, look));
					casters.entry(referent).or_default().push(Cast { batch, lamp_batch: batch, lamp_side, look, triangles: MapTriangles::fixed(triangles) });
				}
			}
		}
		let (mut bodies, mut things) = (HashMap::new(), HashMap::new());
		let mut sky = sun::Sky { global_shadows: scene.environment.global_shadows, ..Default::default() };
		let mut rigs: HashMap<Ref, Option<Ref>> = HashMap::new();
		// (what the Highlights are over is known once all of the world was gone through)
		let (mut parts, mut over) = (Vec::new(), HashSet::new());
		let mut emitters: HashMap<Ref, u64> = HashMap::new();
		let mut stack = document.held_roots();
		while let Some(referent) = stack.pop() {
			let Some(instance) = document.dom.get_by_ref(referent) else { continue };
			let class = instance.class.as_str();
			let thing = match class {
				"ParticleEmitter" => Some(Thing::Emitter(Mount::of(document, instance))),
				"Decal" | "Texture" => Some(Thing::Picture),
				"SpecialMesh" => Some(Thing::Mesh),
				_ => None,
			};
			if let Some(thing) = thing {
				things.insert(referent, thing);
			}
			if class == "ParticleEmitter" {
				*emitters.entry(stands_on(document, instance)).or_default() += 1;
			}
			if class == "Highlight" && props::bool(instance, "Enabled", true) {
				let adornee = match props::get(instance, "Adornee") {
					Some(rbx_dom_weak::types::Variant::Ref(adornee)) if adornee.is_some() => *adornee,
					_ => instance.parent(),
				};
				over.insert(adornee);
			}
			if props::class_is_a(class, "BasePart")
				&& class != "Terrain"
				&& let Some(cframe) = props::cframe(instance, "CFrame")
				&& let Some(cell) = crate::lod::group_cell(cframe.translation.into())
			{
				let size = props::vec3(instance, "Size", Vec3::new(4.0, 1.0, 2.0));
				let rig = rig(document, instance.parent(), &mut rigs);
				let mesh = mesh(document, instance);
				let group = match rig {
					Some(model) => hashed(&model),
					None => hashed(&(mesh, cell.to_array())),
				};
				let transparency = props::transparency(instance);
				let (state, bounds) = (state(instance, &cframe, size), super::world_box(&cframe, size));
				// (the sun's maps draw a Humanoid's pieces of one look together)
				let casters: Vec<groups::Caster> = casters
					.remove(&referent)
					.into_iter()
					.flatten()
					.map(|Cast { batch, lamp_batch, lamp_side, look, triangles }| groups::Caster {
						bounds,
						diagonal: size.length(),
						longest: lamp_side.unwrap_or_else(|| size.max_element()),
						batch: rig.map_or(batch, |model| hashed(&(model, look))),
						lamp_batch,
						triangles,
					})
					.collect();
				let shown = transparency < 1.0 || !casters.is_empty();
				let loose = rig.is_none();
				let casts = props::bool(instance, "CastShadow", true);
				let look = casts.then(|| worn(document, instance, loose));
				// (changing just the mesh can take a caster out of both sets of maps or bring it back)
				let shadow_state = hashed(&(state, mesh, dress(document, instance), excluded(&referent)));
				let part = groups::Part { referent, rig, cell, bounds, state: shadow_state, shown, look, casters };
				let appearance = instance.children().iter().rev().copied().find(|&child| document.dom.get_by_ref(child).is_some_and(|child| child.class == "SurfaceAppearance"));
				let color = props::color(instance, "Color", Vec3::ZERO);
				let pictures = instance.children().iter().filter(|&&child| document.dom.get_by_ref(child).is_some_and(|child| matches!(child.class.as_str(), "Decal" | "Texture"))).count() as u32;
				let is_mesh = class == "MeshPart";
				let empty_mesh = is_mesh && empty_mesh(instance);
				parts.push((part, Body { state, group, transparency, middle: Vec3::from(cframe.translation), size, color, appearance, is_mesh, empty_mesh, pictures, member: None }));
			}
			if !crate::scene::extract::walk_stops(document, referent, class) {
				stack.extend(instance.children().iter().copied());
			}
		}
		let mut covered = HashMap::new();
		for (mut part, mut body) in parts {
			if !over.is_empty() && (over.contains(&part.referent) || under(document, part.referent, &over, &mut covered)) {
				part.state = hashed(&(part.state, "under a Highlight"));
			}
			let on = emitters.get(&part.referent).copied().unwrap_or_default();
			let referent = part.referent;
			body.member = sky.groups.add(part, on);
			bodies.insert(referent, body);
		}
		let environment = &scene.environment;
		// (a Sky that hides its sun and moon keeps their light: notes/cost.md)
		sky.light = (environment.brightness > 0.0).then(|| {
			let sun = sun_direction(environment.clock_time, environment.geographic_latitude);
			// Client 0.751 shadow maps still follow the sun below the horizon. At -0.3f32 the moon takes over.
			if sun.y > -0.3 { -sun } else { -moon_direction(environment.clock_time, environment.geographic_latitude) }
		});
		Moment { bodies, things, sky, lamps: lamps::Lamp::all(scene), view: camera.map(|camera| View::of(camera, aspect)) }
	}

	/// What changed since the frame `before`, and the maps drawn again for it `at` seconds in, by what they have `held`: the sky's light's and the
	/// lights', where they have any.
	pub fn since(&self, before: &Moment, held: &mut Held, at: f32, sun: bool, lights: bool) -> Motion {
		let mut moved: Vec<Ref> = self.bodies.iter().filter(|&(referent, body)| before.bodies.get(referent).is_none_or(|was| was.state != body.state || was.group != body.group)).map(|(referent, _)| *referent).collect();
		moved.extend(before.bodies.keys().filter(|referent| !self.bodies.contains_key(*referent)));
		let carried: Vec<(Ref, u32)> = moved.iter().filter_map(|part| Some((*part, self.bodies.get(part).or(before.bodies.get(part))?.pictures))).filter(|(_, pictures)| *pictures > 0).collect();
		let (mut shadows, mut lit) = (Count::default(), Lit::default());
		let Some(view) = self.view else { return Motion { moved, carried, shadows, ..Default::default() } };
		let was = before.view.unwrap_or(view);
		if sun {
			shadows = held.sky.advance(self, before, &view, &was, &moved, at);
		}
		if lights {
			let lamps = held.lamps.drawn((&self.sky.groups, &self.lamps), (&before.sky.groups, &before.lamps), &view, &was, at);
			shadows.add(lamps.draws, lamps.triangles);
			lit = held.lamps.lit;
		}
		let grid = held.grid.work(&view, &was, self.sky.groups.changed(&before.sky.groups), at);
		let clear = moved.iter().filter_map(|part| self.bodies.get(part)).filter(|body| body.transparency >= 1.0);
		let clear_moves = clear.filter(|body| view.sees_ball(body.middle, body.size.length() * 0.5)).count() as u64;
		Motion { moved, carried, clear_moves, shadows, lit, skylit: if sun { held.sky.lit } else { Skylit::default() }, grid, ..Default::default() }
	}

	/// What changed since the frame `before` that costs more than a part that moves, each instance once: `set` holds those given another value
	/// of a property since ([`crate::scene::playback::Resolved::changed_since`]). Of what came into the world since or left it only the emitters
	/// are among them, those that left under no instance.
	pub fn changes(&self, before: &Moment, set: &HashSet<Ref>) -> Vec<(Ref, Change)> {
		let of_things = self.things.iter().filter_map(|(&referent, thing)| {
			let was = before.things.get(&referent)?;
			let (change, mounted) = match (thing, was) {
				(Thing::Emitter(mount), Thing::Emitter(was)) => (Change::Emitter, !mount.is(was)),
				(Thing::Emitter(_), _) => (Change::Emitter, false),
				(Thing::Picture, _) => (Change::Picture, false),
				(Thing::Mesh, _) => (Change::Mesh, false),
			};
			(mounted || set.contains(&referent)).then_some((referent, change))
		});
		let of_bodies = self.bodies.iter().filter_map(|(&referent, body)| Some((referent, body, before.bodies.get(&referent)?))).flat_map(|(referent, body, was)| body.changes(was).map(move |change| (referent, change)));
		let emitters = |here: &Moment, there: &Moment| -> Vec<Ref> {
			here.things.iter().filter(|&(referent, thing)| matches!(thing, Thing::Emitter(_)) && !there.things.contains_key(referent)).map(|(&referent, _)| referent).collect()
		};
		let came = emitters(self, before).into_iter().chain(emitters(before, self).into_iter().map(|_| Ref::none())).map(|emitter| (emitter, Change::Came));
		of_things.chain(of_bodies).chain(came).collect()
	}
}

/// A transparent part with surface maps can share its appearance with a pane of Glass.
/// Keep the pane in its own draw only in a local light's maps.
fn mapped_lamp_batch(batch: u64, material: u32) -> u64 {
	if material == super::GLASS { hashed(&(batch, material)) } else { batch }
}

/// A Decal alone on a FileMesh covers the mesh. Use its size for the lamp's detail test only.
/// Where a named mesh could not be read, drawn_block keeps the part's Size.
fn decal_lamp_side(part: &crate::scene::Part, meshes: &super::Meshes) -> Option<f32> {
	use crate::scene::{Geometry, extract::mesh_type};
	(part.transparency == 1.0 && matches!(part.geometry, Geometry::Special { mesh_type: mesh_type::FILE_MESH, .. }))
		.then(|| super::drawn_block(part, meshes).1.max_element())
}

/// The part that an effect is on, by itself or on an Attachment in it.
fn stands_on(document: &Document, effect: &Instance) -> Ref {
	let mut holder = effect.parent();
	while let Some(instance) = document.dom.get_by_ref(holder).filter(|instance| props::is_a(instance, "Attachment")) {
		holder = instance.parent();
	}
	holder
}

pub(super) fn hashed(value: &impl Hash) -> u64 {
	let mut hasher = DefaultHasher::new();
	value.hash(&mut hasher);
	hasher.finish()
}

/// What of a part has its shadows drawn again when it changes.
fn state(instance: &Instance, cframe: &glam::Affine3A, size: Vec3) -> u64 {
	let color = props::color(instance, "Color", Vec3::ZERO);
	let numbers = [size.x, size.y, size.z, color.x, color.y, color.z, props::transparency(instance)].map(f32::to_bits);
	hashed(&(cframe.to_cols_array().map(f32::to_bits), numbers, props::enum_value(instance, "Material", 256), props::bool(instance, "CastShadow", true)))
}

/// What else of a part the maps are drawn again for, the sun's and the lights' alike, whether the part shows and casts or not (client 0.751,
/// one change at a time: notes/cost.md "Shadows in motion"): its Reflectance, MaterialVariant and TextureID, all that is set on a Decal or a
/// Texture on it and on its SpecialMesh ([`mesh`] tells the rest), and either put in or taken out. Its TopSurface and the other sides'
/// count too and are left out here: a game sets them once.
fn dress(document: &Document, instance: &Instance) -> u64 {
	let looks = |child: &Instance| {
		let class = child.class.as_str();
		if props::class_is_a(class, "Decal") {
			let color = props::color(child, "Color3", Vec3::ONE);
			let looks = [color.x, color.y, color.z, props::transparency(child)].map(f32::to_bits);
			let tiles = ["StudsPerTileU", "StudsPerTileV", "OffsetStudsU", "OffsetStudsV"].map(|name| props::f32(child, name, 0.0).to_bits());
			Some(hashed(&(looks, tiles, props::enum_value(child, "Face", 5), props::i32(child, "ZIndex", 1), props::content(child, &["TextureContent", "Texture"]))))
		} else if props::class_is_a(class, "DataModelMesh") {
			let (scale, color) = (props::vec3(child, "Scale", Vec3::ONE), props::vec3(child, "VertexColor", Vec3::ONE));
			Some(hashed(&[scale.x, scale.y, scale.z, color.x, color.y, color.z].map(f32::to_bits)))
		} else {
			None
		}
	};
	let children: Vec<u64> = instance.children().iter().filter_map(|&child| looks(document.dom.get_by_ref(child)?)).collect();
	hashed(&(props::f32(instance, "Reflectance", 0.0).to_bits(), props::string(instance, "MaterialVariant"), props::content(instance, &["TextureContent", "TextureID"]), children))
}

/// Whether one of the Models that hold `part` is one of those that the Highlights are `over`. (One over a part covers that alone.)
fn under(document: &Document, part: Ref, over: &HashSet<Ref>, known: &mut HashMap<Ref, bool>) -> bool {
	let Some(holder) = document.dom.get_by_ref(part).map(Instance::parent) else { return false };
	if let Some(&found) = known.get(&holder) {
		return found;
	}
	let found = document.dom.get_by_ref(holder).is_some_and(|instance| over.contains(&holder) && !props::is_a(instance, "BasePart")) || under(document, holder, over, known);
	known.insert(holder, found);
	found
}

/// What a part's mesh is told by: its class, its MeshId or shape, and a SpecialMesh in it.
fn mesh(document: &Document, instance: &Instance) -> u64 {
	let special = instance.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).find(|child| props::class_is_a(child.class.as_str(), "DataModelMesh"));
	let told = |instance: &Instance| (instance.class.to_string(), props::content(instance, &["MeshContent", "MeshId"]), props::enum_value(instance, "Shape", 1), props::enum_value(instance, "MeshType", 0));
	hashed(&(told(instance), special.map(told)))
}

/// What a part looks like, seen or not: its SurfaceAppearance's maps, else its Material and its texture, and the mesh too of one that stands `loose`.
fn worn(document: &Document, instance: &Instance, loose: bool) -> u64 {
	let appearance = instance.children().iter().rev().filter_map(|&child| document.dom.get_by_ref(child)).find(|child| child.class == "SurfaceAppearance");
	let look = match appearance {
		Some(appearance) => {
			let maps = [["ColorMapContent", "ColorMap"], ["NormalMapContent", "NormalMap"], ["MetalnessMapContent", "MetalnessMap"], ["RoughnessMapContent", "RoughnessMap"]];
			hashed(&maps.map(|names| props::content(appearance, &names)))
		}
		None => hashed(&(props::enum_value(instance, "Material", 256), props::content(instance, &["TextureContent", "TextureID"]))),
	};
	hashed(&(loose.then(|| mesh(document, instance)), look))
}

/// A MaterialVariant shares a shadow draw with its base material. Hash both names with the same fields.
fn shadow_look(label: &str, variant: Option<&str>, appearance: Option<&SurfaceAppearance>) -> u64 {
	let plain;
	let label = if let (Some(variant), None) = (variant, appearance) {
		plain = label.replacen(&format!(" ({variant})"), "", 1);
		plain.as_str()
	} else {
		label
	};
	hashed(&(label, glow(appearance)))
}

/// How a mesh glows where its SurfaceAppearance has an EmissiveMask: meshes alike but for that are draws of their own in a shadow map (client 0.751:
/// lilies at an EmissiveStrength of 0.22 share one and that at 1 has its own, and so has each of two seals at 1.474 and 1.032).
fn glow(appearance: Option<&SurfaceAppearance>) -> Option<[u32; 4]> {
	let appearance = appearance.filter(|appearance| appearance.emissive_mask.is_some())?;
	let tint = appearance.emissive_tint;
	Some([appearance.emissive_strength, tint.x, tint.y, tint.z].map(f32::to_bits))
}

/// The nearest Model at or above `at` that holds a Humanoid.
fn rig(document: &Document, at: Ref, known: &mut HashMap<Ref, Option<Ref>>) -> Option<Ref> {
	if let Some(&found) = known.get(&at) {
		return found;
	}
	let instance = document.dom.get_by_ref(at)?;
	let holds = props::is_a(instance, "Model") && instance.children().iter().any(|&child| document.dom.get_by_ref(child).is_some_and(|child| child.class == "Humanoid"));
	let found = if holds { Some(at) } else { rig(document, instance.parent(), known) };
	known.insert(at, found);
	found
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use rbx_dom_weak::InstanceBuilder;

	#[test]
	fn mapped_transparent_glass_has_a_separate_lamp_batch() {
		let a = mapped_lamp_batch(46, super::super::GLASS);
		assert_eq!(mapped_lamp_batch(46, 256), 46);
		assert_eq!(mapped_lamp_batch(46, 512), 46);
		assert_ne!(a, 46);
		assert_ne!(a, mapped_lamp_batch(50, super::super::GLASS));
	}

	#[test]
	fn a_decal_alone_on_a_file_mesh_takes_its_size_for_lamp_detail() {
		use crate::scene::extract::mesh_type;
		use rbx_dom_weak::types::{Enum, Vector3};
		let meshes = super::super::Meshes { stats: Default::default(), missing: Vec::new(), absent: Default::default() };
		let side = |scale: f32, transparency: f32, kind: u32| {
			let mut model = ModelBuilder::new("World");
			let holder = model.part(&PartSpec { size: Vec3::splat(160.0), ..Default::default() });
			let mesh = InstanceBuilder::new("SpecialMesh")
				.with_property("MeshType", Enum::from_u32(kind))
				.with_property("Scale", Vector3::new(scale, scale, scale));
			model.child(holder, mesh);
			let scene = crate::scene::extract::extract(&model.into_document());
			let mut part = scene.parts[0].as_ref().clone();
			part.transparency = transparency;
			decal_lamp_side(&part, &meshes)
		};
		// A FileMesh that names no file is two studs each way before Scale.
		assert_eq!(side(1.0, 1.0, mesh_type::FILE_MESH), Some(2.0));
		assert_eq!(side(1e-5, 1.0, mesh_type::FILE_MESH), Some(2e-5));
		assert_eq!(side(1e-5, 0.5, mesh_type::FILE_MESH), None);
		assert_eq!(side(1e-5, 1.0, mesh_type::BRICK), None);
	}

	#[test]
	fn an_excluded_mesh_keeps_its_box_and_casts_nothing_even_under_a_highlight() {
		let state = std::env::temp_dir().join(format!("r-object-cost-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let options = super::super::CostOptions { technology: Some(4), excluded_meshes: ["123".to_owned()].into(), ..Default::default() };
		assert!(serde_json::to_value(super::super::CostOptions::default()).unwrap().get("excludedMeshes").is_none());
		assert_eq!(serde_json::to_value(&options).unwrap()["excludedMeshes"], serde_json::json!(["123"]));
		for class in ["MeshPart", "Part"] {
			for transparency in [0.5_f32, 1.0] {
				let mut model = ModelBuilder::new("World");
				let middle = Vec3::new(8.0, 7.0, -40.0);
				let size = rbx_dom_weak::types::Vector3::new(4.0, 4.0, 4.0);
				let mesh = rbx_dom_weak::types::ContentId::from(if class == "MeshPart" { "rbxassetid://123" } else { "http://www.roblox.com/asset/?id=123" });
				let part = InstanceBuilder::new(class)
					.with_property("Size", size)
					.with_property("Transparency", transparency)
					.with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(middle)));
				let part = if class == "MeshPart" {
					part.with_property("InitialSize", size).with_property("MeshId", mesh)
				} else {
					let file = rbx_dom_weak::types::Enum::from_u32(crate::scene::extract::mesh_type::FILE_MESH);
					part.with_child(InstanceBuilder::new("SpecialMesh").with_property("MeshType", file).with_property("MeshId", mesh))
				};
				let part = model.child(model.model, part);
				model.child(part, InstanceBuilder::new("Decal").with_property("Texture", rbx_dom_weak::types::ContentId::from("rbxasset://textures/face.png")));
				model.child(part, InstanceBuilder::new("Highlight"));
				model.child(part, InstanceBuilder::new("PointLight").with_property("Range", 12.0_f32).with_property("Shadows", true));
				let document = model.into_document();
				let scene = crate::scene::extract::extract(&document);
				let analysis = Analysis::new(&scene, &document, &assets, &options);
				assert!(analysis.items.iter().all(|item| !matches!(item.kind, Kind::Part | Kind::Decal | Kind::Texture | Kind::Highlight)));
				assert!(analysis.warnings.iter().any(|w| w == "mesh excluded from playback: rbxassetid://123"));
				if transparency < 1.0 {
					assert!(analysis.excluded_parts.contains(&part));
					let mut cache = super::super::meshes::MeshCache::new();
					let meshes = super::super::meshes::Meshes::load_for(&scene.parts, &assets, &mut cache, &options.excluded_meshes);
					assert!(meshes.absent.contains("rbxassetid://123"));
					assert!(cache.is_empty());
				}
				let now = Moment::of(&document, &scene, Some(&analysis), None, 1.0);
				assert!(now.bodies.contains_key(&part));
				assert_eq!(now.sky.groups.0.len(), 1);
				let group = now.sky.groups.0.values().next().unwrap();
				assert_eq!(group.bounds, Some((middle - 2.0, middle + 2.0)));
				assert!(group.casters.is_empty());
				assert_eq!(group.looks.len(), 1);
				let mut moved_document = document;
				moved(0, middle + Vec3::X)(&mut moved_document, &[part]);
				let moved_scene = crate::scene::extract::extract(&moved_document);
				let after = Analysis::new(&moved_scene, &moved_document, &assets, &options);
				let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 1280, 720);
				let mut next = Moment::of(&moved_document, &moved_scene, Some(&after), Some(&camera), 1280.0 / 720.0);
				let motion = next.since(&now, &mut Held::default(), 1.0, false, false);
				assert!(motion.grid.stirred > 0);
				// (the card takes note of one that can't be seen where it lies in the view)
				assert_eq!((motion.moved, motion.carried, motion.clear_moves), (vec![part], vec![(part, 1)], u64::from(transparency == 1.0)));
				let away = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, 1.0], fov: 70.0 }.place(None, 1280, 720);
				let behind = Moment::of(&moved_document, &moved_scene, Some(&after), Some(&away), 1280.0 / 720.0);
				assert_eq!(behind.since(&now, &mut Held::default(), 1.0, false, false).grid.stirred, 0);
				assert_eq!(behind.since(&now, &mut Held::default(), 1.0, false, false).clear_moves, 0);
				assert!(next.sky.groups.0.values().all(|group| group.casters.is_empty()));
				if class == "Part" && transparency < 1.0 {
					// The same host now wears a primitive. Its old file id no longer applies.
					let child = moved_document.dom.get_by_ref(part).unwrap().children()[0];
					let brick = rbx_dom_weak::types::Enum::from_u32(crate::scene::extract::mesh_type::BRICK);
					moved_document.dom.get_by_ref_mut(child).unwrap().properties.insert("MeshType".into(), brick.into());
					let scene = crate::scene::extract::extract(&moved_document);
					let analysis = Analysis::new(&scene, &moved_document, &assets, &options);
					let mut active = Moment::of(&moved_document, &scene, Some(&analysis), Some(&camera), 1280.0 / 720.0);
					assert!(analysis.excluded_parts.is_empty());
					assert!(active.sky.groups.0.values().any(|group| !group.casters.is_empty()));
					assert_eq!(next.bodies[&part].state, active.bodies[&part].state);
					next.sky.light = Some(Vec3::NEG_Y);
					active.sky.light = next.sky.light;
					assert_eq!(next.since(&next, &mut Held::default(), 1.0, true, true).shadows, Count::default());
					for (a, b) in [(&next, &active), (&active, &next)] {
						assert!(a.since(b, &mut Held::default(), 1.0, true, false).shadows.draws > 0);
						assert!(a.since(b, &mut Held::default(), 1.0, false, true).shadows.draws > 0);
					}
				}
			}
		}
	}

	/// Two client 0.751 recordings of one replay drew the sun's maps on each of the 17 updates it turned under such a Sky, and
	/// none once Brightness was 0.
	#[test]
	fn a_sky_that_hides_its_sun_keeps_its_light_until_brightness_is_0() {
		let mut model = ModelBuilder::new("World");
		model.child(model.model, InstanceBuilder::new("Part"));
		let document = model.into_document();
		let mut scene = crate::scene::extract::extract(&document);
		let light = |scene: &Scene| Moment::of(&document, scene, None, None, 1.0).sky.light;
		scene.environment.brightness = 1.0;
		let shown = light(&scene);
		assert!(shown.is_some());
		scene.environment.sky = Some(crate::scene::environment::Sky { celestial_bodies_shown: false, ..Default::default() });
		assert_eq!(light(&scene), shown);
		scene.environment.brightness = 0.0;
		assert_eq!(light(&scene), None);
	}

	/// Client 0.751.0.7511587, 1280 by 720 at level 21. A block moves on each ray in turn.
	/// Only the block towards the light redraws the maps. At 04:42 the two latitudes
	/// give adjacent sun heights, just above -0.3f32 and exactly that value.
	#[test]
	fn the_moon_takes_the_shadow_maps_below_the_horizon_at_minus_point_three() {
		let eye = Vec3::new(64.0, 40032.0, 116.0);
		let aim = eye - Vec3::Z * 22.0;
		let camera = crate::render::camera::CameraSpec::LookAt { eye: eye.to_array(), target: aim.to_array(), fov: 70.0 }.place(None, 1280, 720);
		let state = std::env::temp_dir().join(format!("r-object-cost-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let options = super::super::CostOptions { technology: Some(4), ..Default::default() };
		for (clock, latitude, sun_triangles, moon_triangles) in [
			(7.0, 0.0, 124, 0),
			(5.916854, 0.0, 124, 0),
			(5.437854, 0.0, 124, 0),
			(4.7, -2.5093737, 128, 0),
			(4.7, -2.5093613, 0, 112),
			(4.0, 0.0, 0, 116),
		] {
			for (ray, triangles) in [(sun_direction(clock, latitude), sun_triangles), (moon_direction(clock, latitude), moon_triangles)] {
				let mut model = ModelBuilder::new("World");
				let block = |place| PartSpec { cframe: Affine3A::from_translation(place), size: Vec3::splat(3.0), ..Default::default() };
				model.part(&block(aim));
				let position = aim + ray * 180.0;
				let witness = model.part(&block(position));
				let mut document = model.into_document();
				let moment = |document: &Document| {
					let mut scene = crate::scene::extract::extract(document);
					scene.environment.clock_time = clock;
					scene.environment.geographic_latitude = latitude;
					scene.environment.brightness = 3.0;
					let analysis = Analysis::new(&scene, document, &assets, &options);
					Moment::of(document, &scene, Some(&analysis), Some(&camera), 1280.0 / 720.0)
				};
				let before = moment(&document);
				moved(0, position + Vec3::Y)(&mut document, &[witness]);
				let count = moment(&document).since(&before, &mut Held::default(), 1.0, true, false).shadows;
				let draws = if triangles == 0 { 0 } else { 12 };
				assert_eq!(count, Count { draws, triangles }, "{clock} {latitude} {ray:?}");
			}
		}
	}

	#[test]
	fn shadow_batches_ignore_only_the_material_variant() {
		let base = shadow_look("Wood double-sided", None, None);
		let variant = shadow_look("Wood (Pale) double-sided", Some("Pale"), None);
		assert_eq!(variant, base);
		assert_ne!(variant, shadow_look("Wood", None, None));
		assert_ne!(variant, shadow_look("Metal double-sided", None, None));
	}

	/// The maps drawn again, in a world of blocks at `places` (and one light with Shadows, its place and Range) seen from the origin along
	/// -Z, after `change`.
	fn redrawn(places: &[Vec3], light: Option<(Vec3, f32)>, sun: bool, change: impl Fn(&mut Document, &[Ref])) -> Motion {
		let mut model = ModelBuilder::new("World");
		let parts: Vec<Ref> = places.iter().map(|&place| model.part(&PartSpec { cframe: Affine3A::from_translation(place), size: Vec3::splat(4.0), ..Default::default() })).collect();
		if let Some((place, range)) = light {
			// (a ball: a block would be in one group with those of its cell)
			let holder = model.part(&PartSpec { cframe: Affine3A::from_translation(place), size: Vec3::splat(0.1), transparency: 1.0, shape: Some(0), ..Default::default() });
			model.set(holder, "CastShadow", false);
			model.child(holder, InstanceBuilder::new("PointLight").with_property("Range", range).with_property("Shadows", true));
		}
		let mut document = model.into_document();
		let moment = |document: &Document| {
			let scene = crate::scene::extract::extract(document);
			let state = std::env::temp_dir().join(format!("r-object-cost-test-{}", std::process::id()));
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
			let analysis = Analysis::new(&scene, document, &assets, &super::super::CostOptions { technology: Some(4), ..Default::default() });
			let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 1920, 1080);
			Moment::of(document, &scene, Some(&analysis), Some(&camera), 1920.0 / 1080.0)
		};
		let before = moment(&document);
		change(&mut document, &parts);
		moment(&document).since(&before, &mut Held::default(), 1.0, sun, true)
	}

	#[test]
	fn changing_which_blocks_cast_refreshes_a_stationary_lamp_once() {
		// Studio 0.751, with a peer on another face and the hidden holder in the same cell.
		let eye = Vec3::new(64.0, 40032.0, 116.0);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: eye.into(), target: (eye - Vec3::Z).into(), fov: 70.0 }.place(None, 1280, 720);
		let mut model = ModelBuilder::new("World");
		let block = |offset: Vec3, side: f32| PartSpec { cframe: Affine3A::from_translation(eye + offset), size: Vec3::splat(side), ..Default::default() };
		let holder = model.part(&PartSpec { transparency: 1.0, cast_shadow: false, ..block(Vec3::NEG_Z * 18.0, 1.0) });
		model.child(holder, InstanceBuilder::new("PointLight").with_property("Range", 32.0f32).with_property("Brightness", 2.0f32).with_property("Shadows", true));
		model.part(&block(Vec3::new(14.0, 0.0, -18.0), 2.0));
		let blocks: Vec<_> = (1..=12).map(|i| model.part(&block(Vec3::new((i % 4) as f32 * 2.0 - 3.0, (i / 4) as f32 * 2.0 - 3.0, -31.0), 1.0))).collect();
		let mut document = model.into_document();
		let state = std::env::temp_dir().join(format!("r-object-cost-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let mut snapshot = |count: usize| {
			for (i, &id) in blocks.iter().enumerate() {
				document.dom.get_by_ref_mut(id).unwrap().properties.insert("CastShadow".into(), (i < count).into());
			}
			let scene = crate::scene::extract::extract(&document);
			let analysis = Analysis::new(&scene, &document, &assets, &super::super::CostOptions { technology: Some(4), ..Default::default() });
			Moment::of(&document, &scene, Some(&analysis), Some(&camera), 16.0 / 9.0)
		};
		let mut before = snapshot(12);
		let mut held = Held::default();
		let mut at = 0.0;
		for (count, triangles) in [(1, 48), (12, 180), (12, 0), (1, 48)] {
			let now = snapshot(count);
			at += groups::FRAME;
			let expected = if triangles == 0 { Count::default() } else { Count { draws: 14, triangles } };
			assert_eq!(now.since(&before, &mut held, at, false, true).shadows, expected);
			at += groups::FRAME;
			assert_eq!(now.since(&now, &mut held, at, false, true).shadows, Count::default());
			before = now;
		}
	}

	fn moved(part: usize, to: Vec3) -> impl Fn(&mut Document, &[Ref]) {
		move |document, parts| {
			let cframe = crate::scene::build::cframe(Affine3A::from_translation(to));
			document.dom.get_by_ref_mut(parts[part]).unwrap().properties.insert("CFrame".into(), cframe.into());
		}
	}

	/// Client 0.751, one part alone (`what_redraws`): each of these has the sun's maps drawn again once, whether the part shows and
	/// casts or not.
	#[test]
	fn what_a_part_wears_has_the_suns_maps_drawn_again() {
		use rbx_dom_weak::types::{Color3, Enum, Variant, Vector3};
		let set = |name: &'static str, value: Variant| {
			move |document: &mut Document, parts: &[Ref]| {
				document.dom.get_by_ref_mut(parts[0]).unwrap().properties.insert(name.into(), value.clone());
			}
		};
		let put = |class: &'static str| {
			move |document: &mut Document, parts: &[Ref]| {
				document.dom.insert(parts[0], InstanceBuilder::new(class));
			}
		};
		let again = |change: &dyn Fn(&mut Document, &[Ref])| redrawn(&[Vec3::new(0.0, 0.0, -20.0)], None, true, change).shadows.draws > 0;
		for change in [set("Reflectance", Variant::Float32(0.5)), set("MaterialVariant", Variant::String("None such".into())), set("Shape", Enum::from_u32(0).into())] {
			assert!(again(&change));
		}
		assert!(["Decal", "Texture", "SpecialMesh", "Highlight"].into_iter().all(|class| again(&put(class))));
		assert!(!again(&set("CanQuery", Variant::Bool(false))) && !again(&set("Name", Variant::String("Other".into()))));
		assert!(!["Attachment", "ParticleEmitter", "Folder"].into_iter().any(|class| again(&put(class))));
		assert!(again(&|document: &mut Document, parts: &[Ref]| {
			let model = document.dom.get_by_ref(parts[0]).unwrap().parent();
			document.dom.insert(model, InstanceBuilder::new("Highlight"));
		}));

		let mut model = ModelBuilder::new("World");
		let part = model.part(&PartSpec::default());
		let decal = model.child(part, InstanceBuilder::new("Decal"));
		let mesh = model.child(part, InstanceBuilder::new("SpecialMesh"));
		let mut document = model.into_document();
		let worn = |document: &Document| {
			let part = document.dom.get_by_ref(part).unwrap();
			(dress(document, part), super::mesh(document, part))
		};
		let mut last = worn(&document);
		let wide = Vector3::new(1.5, 1.0, 1.0);
		for (child, name, value) in [
			(decal, "Transparency", Variant::Float32(0.5)),
			(decal, "Color3", Color3::new(1.0, 0.0, 0.0).into()),
			(decal, "Texture", rbx_dom_weak::types::ContentId::from("rbxasset://textures/face.png").into()),
			(decal, "Face", Enum::from_u32(1).into()),
			(decal, "ZIndex", Variant::Int32(2)),
			(mesh, "Scale", wide.into()),
			(mesh, "VertexColor", wide.into()),
			(mesh, "MeshType", Enum::from_u32(crate::scene::extract::mesh_type::SPHERE).into()),
		] {
			document.dom.get_by_ref_mut(child).unwrap().properties.insert(name.into(), value);
			let now = worn(&document);
			assert_ne!(now, last, "{name}");
			last = now;
		}
	}

	#[test]
	fn a_cell_that_casts_nothing_counts_towards_a_copy_without_a_draw() {
		// The two controls of sun_rest2 and those of sun-look with the same fourteen casting cells (client 0.751).
		let eye = Vec3::new(0.0, 32.0, 0.0);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: eye.to_array(), target: (eye - Vec3::Z).to_array(), fov: 70.0 }.place(None, 1280, 720);
		let state = std::env::temp_dir().join(format!("r-object-cost-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let drawn = |cells: usize, hidden: bool| {
			let mut model = ModelBuilder::new("World");
			let home = eye + Vec3::new(64.0, 20.0, -570.0);
			let block = model.part(&PartSpec { cframe: Affine3A::from_translation(home), size: Vec3::splat(2.0), ..Default::default() });
			let ball = PartSpec { shape: Some(0), size: Vec3::splat(2.0), ..Default::default() };
			for cell in 0..cells {
				let center = eye + Vec3::new((cell % 8) as f32 * 128.0 - 448.0, (cell / 8) as f32 * 64.0 + 20.0, -448.0);
				let count = if cell < 8 { 1 } else { 30 };
				for n in 1..=count {
					let place = center + Vec3::new((n % 6) as f32 * 3.0 - 7.5, 0.0, (n / 6) as f32 * 3.0 - 7.5);
					model.part(&PartSpec { cframe: Affine3A::from_translation(place), cast_shadow: cell != 14, ..ball.clone() });
				}
			}
			if hidden {
				let place = eye + Vec3::new(-64.0, 20.0, -570.0);
				model.part(&PartSpec { cframe: Affine3A::from_translation(place), cast_shadow: false, transparency: 1.0, ..ball });
			}
			let mut document = model.into_document();
			let moment = |document: &Document| {
				let scene = crate::scene::extract::extract(document);
				let analysis = Analysis::new(&scene, document, &assets, &super::super::CostOptions { technology: Some(4), ..Default::default() });
				let mut now = Moment::of(document, &scene, Some(&analysis), Some(&camera), 16.0 / 9.0);
				assert_eq!(now.sky.groups.0.values().map(|g| g.casters.len()).sum::<usize>(), if cells == 16 { 219 } else { 189 });
				now.sky.light = Some(Vec3::NEG_Y);
				now
			};
			let before = moment(&document);
			moved(0, home + Vec3::Y * 0.05)(&mut document, &[block]);
			let after = moment(&document);
			let mut held = Held::default();
			// The first move takes the block out of the copy. Read the second.
			after.since(&before, &mut held, 1.0, true, false);
			let count = before.since(&after, &mut held, 1.0 + groups::FRAME, true, false).shadows;
			(count.draws, count.triangles)
		};
		let (copy, whole) = ((4, 18), (4, 67_408));
		assert_eq!(drawn(16, true), copy, "fifteen");
		assert_eq!(drawn(15, true), copy, "both");
		assert_eq!(drawn(14, true), copy, "hidden alone");
		assert_eq!(drawn(14, false), whole, "fourteen");
		assert_eq!(drawn(15, false), copy, "visible alone");
	}

	#[test]
	fn a_moving_caster_at_level_five_draws_no_sun_maps() {
		let mut scene = crate::scene::extract::extract(&ModelBuilder::new("Sun").into_document());
		scene.environment.global_shadows = true;
		let place = Vec3::NEG_Z * 24.0;
		let shadows = |level| {
			let quality = super::super::prices::Quality::of_scale(level, None, true);
			let sun = super::super::attribute::sun_shadows(&scene, &quality);
			redrawn(&[place], None, sun, moved(0, place + Vec3::X)).shadows
		};
		assert_eq!(shadows(5), Count::default());
		assert!(shadows(21).draws > 0);
	}

	#[test]
	fn a_world_at_rest_draws_no_shadows_and_a_part_that_moves_the_maps_it_casts_into() {
		let (near, far) = (Vec3::new(0.0, 0.0, -30.0), Vec3::new(0.0, 0.0, -400.0));
		let lit = Skylit { casts: true, ..Default::default() };
		assert_eq!(redrawn(&[near, far], None, true, |_, _| ()), Motion { skylit: lit, ..Default::default() });
		// (a wide view's farther balls hold the camera itself: a near part is in all four maps, a far one in the last alone; its box lies
		// over two tiles of each map but the first, and two draws blur them)
		let all = redrawn(&[near, far], None, true, moved(0, near + Vec3::X));
		assert_eq!((all.moved.len(), all.shadows), (1, Count { draws: 4 * 3, triangles: 4 + 3 * 8 + 5 * 12 }));
		let last = redrawn(&[near, far], None, true, moved(1, far + Vec3::X));
		assert_eq!((last.moved.len(), last.shadows), (1, Count { draws: 3, triangles: 8 + 2 * 12 }));
		// one behind the camera whose shadow never meets the view
		let behind = Vec3::new(0.0, -200.0, 300.0);
		assert_eq!(redrawn(&[near, behind], None, true, moved(1, behind + Vec3::X)).shadows, Count::default());
		let shadowless = redrawn(&[near], None, false, moved(0, near + Vec3::X));
		assert_eq!((shadowless.moved.len(), shadowless.shadows), (1, Count::default()), "no sun shadows");
	}

	#[test]
	fn a_lamp_draws_the_faces_a_changed_parts_cell_reaches_into() {
		let lamp = Vec3::new(0.0, 0.0, -40.0);
		let (right, left) = (lamp + Vec3::X * 12.0, lamp - Vec3::X * 12.0);
		// what stands left of the lamp is in a cell of its own: one way, the part and the blur
		let one = redrawn(&[right, left], Some((lamp, 20.0)), false, moved(1, left - Vec3::X));
		assert_eq!((one.moved.len(), one.shadows), (1, Count { draws: 3, triangles: 4 + 12 }));
		assert_eq!(one.lit, Lit { draws: 3.0, maps: 1.0, groups: 2.0, parts: 3.0, near: one.lit.near, ..Lit::default() }, "that map meets the box of the lamp's own cell too, of its holder and a part");
		// what stands right of it shares the lamp's holder's: the box round both is all about the lamp, and an empty map has its blur
		let all = redrawn(&[right, left], Some((lamp, 20.0)), false, moved(0, right + Vec3::X));
		assert_eq!((all.moved.len(), all.shadows), (1, Count { draws: 6 * 2 + 2, triangles: 6 * 4 + 2 * 12 }));
		assert_eq!(all.lit, Lit { draws: 14.0, maps: 6.0, groups: 6.0 + 1.0, parts: 6.0 * 2.0 + 1.0, near: all.lit.near, ..Lit::default() });
		assert_eq!(redrawn(&[right, left], Some((lamp, 8.0)), false, moved(1, left - Vec3::X)).shadows, Count::default(), "beyond its Range");
		let unseen = Vec3::new(0.0, 0.0, 60.0);
		assert_eq!(redrawn(&[unseen + Vec3::X * 12.0], Some((unseen, 20.0)), false, moved(0, unseen + Vec3::X * 13.0)).shadows, Count::default(), "out of the view");
	}

	#[test]
	fn a_decal_counts_for_the_lamps_alone() {
		let lamp = Vec3::new(0.0, 0.0, -40.0);
		let faded = |document: &mut Document, parts: &[Ref]| {
			document.dom.insert(parts[0], InstanceBuilder::new("Decal").with_property("Transparency", 0.5f32));
		};
		let left = redrawn(&[lamp - Vec3::X * 12.0], Some((lamp, 20.0)), true, faded);
		assert!(left.moved.is_empty() && left.shadows.draws >= 3, "{left:?}");
	}

	#[test]
	fn a_decal_without_an_image_casts_from_a_part_seen_through_or_unseen() {
		let lamp = Vec3::new(0.0, 0.0, -40.0);
		let drawn = |transparency: f32, covered: bool, decal: bool| {
			let change = |document: &mut Document, parts: &[Ref]| {
				document.dom.get_by_ref_mut(parts[0]).unwrap().properties.insert("Transparency".into(), transparency.into());
				for class in [covered.then_some("Highlight"), decal.then_some("Decal")].into_iter().flatten() {
					document.dom.insert(parts[0], InstanceBuilder::new(class));
				}
			};
			redrawn(&[lamp - Vec3::X * 12.0], Some((lamp, 20.0)), false, change).shadows
		};
		let (block, with_decal) = (Count { draws: 3, triangles: 4 + 12 }, Count { draws: 4, triangles: 4 + 12 + 2 });
		assert_eq!([drawn(0.5, false, false), drawn(0.5, false, true)], [block, with_decal]);
		assert_eq!([drawn(1.0, true, false), drawn(1.0, true, true)], [block, with_decal]);
		assert_eq!(drawn(1.0, false, true), Count { draws: 3, triangles: 4 + 2 }, "under no Highlight the Decal alone");
		assert_eq!(drawn(0.0, false, true), block, "on a seen part");
	}

	#[test]
	fn meshes_that_glow_unlike_are_draws_of_their_own() {
		let lily = |mask: Option<&str>, emissive_strength: f32| glow(Some(&SurfaceAppearance { emissive_mask: mask.map(String::from), emissive_strength, ..Default::default() }));
		assert_eq!(lily(Some("petals"), 0.22), lily(Some("petals"), 0.22));
		assert_ne!(lily(Some("petals"), 0.22), lily(Some("petals"), 1.0));
		// (that a strength without a mask splits nothing isn't measured)
		assert_eq!([lily(None, 0.22), lily(None, 1.0), glow(None)], [None; 3]);
	}

	#[test]
	fn any_change_of_a_part_counts_and_so_does_one_that_leaves() {
		let near = Vec3::new(0.0, 0.0, -30.0);
		let color = |document: &mut Document, parts: &[Ref]| {
			document.dom.get_by_ref_mut(parts[0]).unwrap().properties.insert("Color".into(), rbx_dom_weak::types::Color3uint8::new(255, 0, 0).into());
		};
		assert_eq!(redrawn(&[near, near + Vec3::X * 8.0], None, true, color).moved.len(), 1);
		let gone = redrawn(&[near, near + Vec3::X * 8.0], None, true, |document, parts| document.dom.destroy(parts[0]));
		assert_eq!((gone.moved.len(), gone.shadows), (1, Count { draws: 4 * 3, triangles: 4 + (8 + 8 + 16) + 4 * 12 }), "what is left is drawn again without it");
	}

	#[test]
	fn only_a_mesh_empty_on_both_frames_pays_the_part_price_to_hide_or_return() {
		use rbx_dom_weak::types::{Content, ContentId};
		let mut model = ModelBuilder::new("World");
		let mesh = model.child(model.model, InstanceBuilder::new("MeshPart").with_property("CFrame", crate::scene::build::cframe(Affine3A::IDENTITY)));
		let mut document = model.into_document();
		let at = |document: &Document| Moment::of(document, &crate::scene::extract::extract(document), None, None, 1.0);
		let seen = at(&document);
		let set = |d: &mut Document, property: &str, value| {
			d.dom.get_by_ref_mut(mesh).unwrap().properties.insert(property.into(), value);
			at(d)
		};
		let half = set(&mut document, "Transparency", 0.5f32.into());
		let hidden = set(&mut document, "Transparency", 1.0f32.into());
		let change = |a: &Moment, b: &Moment| a.bodies[&mesh].changes(&b.bodies[&mesh]).collect::<Vec<_>>();
		assert_eq!(change(&half, &seen), [Change::MeshFade]);
		assert_eq!(change(&hidden, &seen), [Change::EmptyMeshHide]);
		assert_eq!(change(&half, &hidden), [Change::EmptyMeshHide]);
		let larger = set(&mut document, "Size", rbx_dom_weak::types::Vector3::new(9.0, 4.0, 2.0).into());
		assert_eq!(change(&larger, &hidden), [Change::MeshSize]);
		let uri = set(&mut document, "MeshContent", Content::from_uri("rbxassetid://4040404").into());
		let object = set(&mut document, "MeshContent", Content::from_referent(mesh).into());
		let none = set(&mut document, "MeshContent", Content::none().into());
		let legacy = set(&mut document, "MeshId", ContentId::from("rbxassetid://4040404").into());
		for body in [&uri, &object, &legacy] {
			assert!(!body.bodies[&mesh].empty_mesh);
			assert_eq!(change(body, &seen), [Change::MeshFade, Change::MeshSize]);
			assert_eq!(change(&seen, body), [Change::MeshFade, Change::MeshSize]);
		}
		assert!(none.bodies[&mesh].empty_mesh);
	}

	#[test]
	fn an_emitter_changes_with_its_property_its_parts_size_or_its_attachments_place_not_with_a_part_that_carries_it() {
		let mut model = ModelBuilder::new("World");
		let part = model.part(&PartSpec { size: Vec3::splat(4.0), ..Default::default() });
		let on_part = model.child(part, InstanceBuilder::new("ParticleEmitter"));
		let attachment = model.child(part, InstanceBuilder::new("Attachment"));
		let on_attachment = model.child(attachment, InstanceBuilder::new("ParticleEmitter"));
		let decal = model.child(part, InstanceBuilder::new("Decal"));
		let mut document = model.into_document();
		let moment = |document: &Document| Moment::of(document, &crate::scene::extract::extract(document), None, None, 1.0);
		let at = |place: Vec3| crate::scene::build::cframe(Affine3A::from_translation(place));
		let mut change = |referent: Ref, property: &str, value: rbx_dom_weak::types::Variant, set: &[Ref]| {
			let before = moment(&document);
			document.dom.get_by_ref_mut(referent).unwrap().properties.insert(property.into(), value);
			let mut changes = moment(&document).changes(&before, &set.iter().copied().collect());
			changes.sort_by_key(|&(_, change)| change);
			changes
		};
		assert!(change(part, "CFrame", at(Vec3::X).into(), &[]).is_empty(), "carried along");
		assert_eq!(change(part, "Size", rbx_dom_weak::types::Vector3::new(5.0, 4.0, 4.0).into(), &[]), [(on_part, Change::Emitter), (part, Change::Size)]);
		assert_eq!(change(attachment, "CFrame", at(Vec3::Y).into(), &[]), [(on_attachment, Change::Emitter)]);
		assert!(change(attachment, "CFrame", at(Vec3::Y * 1.0005).into(), &[]).is_empty(), "a recording's rounding");
		assert_eq!(change(part, "Transparency", 0.5f32.into(), &[on_attachment, decal]), [(on_attachment, Change::Emitter), (decal, Change::Picture), (part, Change::Fade)]);
	}

	#[test]
	fn a_mesh_with_another_look_and_emitters_that_come_or_go_are_changes_of_their_own() {
		let mut model = ModelBuilder::new("World");
		let mesh = model.child(model.model, InstanceBuilder::new("MeshPart").with_property("CFrame", crate::scene::build::cframe(Affine3A::IDENTITY)));
		let emitter = model.child(mesh, InstanceBuilder::new("ParticleEmitter"));
		let look = model.child(mesh, InstanceBuilder::new("SurfaceAppearance"));
		let mut document = model.into_document();
		let moment = |document: &Document| Moment::of(document, &crate::scene::extract::extract(document), None, None, 1.0);
		let whole = moment(&document);
		document.dom.destroy(look);
		let bare = moment(&document);
		assert_eq!(bare.changes(&whole, &HashSet::new()), [(mesh, Change::Look)]);
		document.dom.destroy(emitter);
		let alone = moment(&document);
		assert_eq!((alone.changes(&bare, &HashSet::new()), bare.changes(&alone, &HashSet::new())), (vec![(Ref::none(), Change::Came)], vec![(emitter, Change::Came)]));
	}

	#[test]
	fn recorded_changes_charge_the_emitter_and_gui_once_but_not_the_beam() {
		use crate::scene::playback::{Action, Playback};
		use serde_json::json;

		let mut model = ModelBuilder::new("Fx");
		let arm = model.part(&PartSpec { name: "Arm".into(), ..Default::default() });
		let dust = model.child(arm, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("TimeScale", 1.0f32));
		let a = model.child(arm, InstanceBuilder::new("Attachment").with_name("A"));
		model.child(arm, InstanceBuilder::new("Attachment").with_name("B"));
		let beam = model.child(arm, InstanceBuilder::new("Beam").with_name("Beam").with_property("Attachment1", a));
		let gui = model.child(arm, InstanceBuilder::new("BillboardGui").with_name("Label").with_property("Adornee", arm));
		let mut document = model.into_document();
		let moment = |doc: &Document| Moment::of(doc, &crate::scene::extract::extract(doc), None, None, 1.0);
		let frames = [0.0, 0.01667, 0.03333, 0.05, 0.06667, 0.08333];
		for dedicated in [true, false] {
			let mut playback = Playback { frames: Some(frames.to_vec()), ..Default::default() };
			for (at, value, adornee) in [(frames[1], 0.5, json!(null)), (frames[2], 0.5, json!(null)), (frames[3], 1.0, json!("Fx.Arm")), (frames[5], 0.25, json!("Fx.Arm"))] {
				let mut scale = Action { at, target: "Fx.Arm.Dust".into(), ..Default::default() };
				if dedicated {
					scale.time_scale = Some(value);
				} else {
					scale.set.insert("TimeScale".into(), json!(value));
				}
				if at == frames[5] {
					scale.set.insert("Rate".into(), json!(17.0));
				}
				playback.actions.push(scale);
				playback.actions.push(Action { at, target: "Fx.Arm.Label".into(), set: [("Adornee".into(), adornee)].into(), ..Default::default() });
			}
			playback.actions.push(Action { at: frames[4], target: "Fx.Arm.Beam".into(), set: [("Attachment1".into(), json!("Fx.Arm.B"))].into(), ..Default::default() });
			let mut before = moment(&document);
			for frame in 1..frames.len() {
				let resolved = playback.resolve_at(&document, frame as f32 / 60.0).unwrap();
				let timeline = &resolved.timelines[&dust];
				assert_eq!(timeline.spawn_scale, [(0.0, 1.0), (frames[1], 0.5), (frames[2], 0.5), (frames[3], 1.0), (frames[5], 0.25)]);
				assert_eq!(timeline.time_scale, [(0.0, 1.0), (frames[0], 0.5), (frames[1], 0.5), (frames[2], 1.0), (frames[4], 0.25)]);
				let undo = resolved.apply_state(&mut document).unwrap();
				let now = moment(&document);
				let set = resolved.changed_since((frame - 1) as f32 / 60.0);
				let guis = guis_changed(&document, &set, |_| None);
				undo.restore(&mut document);
				if frame == 4 {
					assert_eq!(set, [beam].into());
				}
				let expected = |change, yes| if yes { vec![change] } else { vec![] };
				assert_eq!(now.changes(&before, &set), expected((dust, Change::Emitter), matches!(frame, 1 | 3 | 5)), "frame {frame}");
				assert_eq!(guis.changes, expected((gui, Change::Gui), matches!(frame, 1 | 3)), "frame {frame}");
				before = now;
			}
		}
	}

	#[test]
	fn recorded_changes_follow_the_last_surface_appearance_just_as_extraction_does() {
		use crate::scene::extract::{RootReuse, extract, extract_reusing};
		use crate::scene::playback::{Action, Playback};

		let mut model = ModelBuilder::new("World");
		let part = |name| InstanceBuilder::new("MeshPart").with_name(name).with_property("CFrame", crate::scene::build::cframe(Affine3A::IDENTITY));
		let mesh = model.child(model.model, part("Mesh"));
		let control = model.child(model.model, part("Control"));
		let surface = |name, map: &str| InstanceBuilder::new("SurfaceAppearance").with_name(name).with_property("ColorMapContent", map.to_string());
		let a = model.child(mesh, surface("A", "rbxassetid://1"));
		let b = model.child(mesh, surface("B", "rbxassetid://2"));
		model.child(control, surface("B", "rbxassetid://2"));
		let mut document = model.into_document();
		let parent = |at, target: &str, path: &str| Action { at, target: target.into(), parent: Some(path.into()), ..Default::default() };
		let playback = Playback {
			frames: Some(vec![0.0, 0.01667, 0.03333, 0.05, 0.06667]),
			actions: vec![
				parent(0.01667, "World.Mesh.B", ""),
				parent(0.03333, "World.Mesh.B", "World.Mesh"),
				parent(0.05, "World.Mesh.A", ""),
				Action { at: 0.06667, target: "World.Mesh.B".into(), set: [("Color".into(), serde_json::json!([1, 0, 0]))].into(), ..Default::default() },
			],
			..Default::default()
		};
		let mut reuse = RootReuse::new(&document, &playback.resolve_at(&document, 0.0).unwrap().touched());
		let mut before = None;
		for frame in 0..=4 {
			let resolved = playback.resolve_at(&document, frame as f32 / 60.0).unwrap();
			let undo = resolved.apply_state(&mut document).unwrap();
			let scene = extract(&document);
			assert!(extract_reusing(&document, &mut reuse, &undo) == scene, "frame {frame}");
			let look = scene.parts.iter().find(|part| part.referent == Some(mesh)).unwrap().surface_appearance.as_ref().unwrap();
			assert_eq!(look.color_map.as_deref(), Some(if frame == 1 { "rbxassetid://1" } else { "rbxassetid://2" }));
			assert_eq!(look.color, if frame == 4 { Vec3::X } else { Vec3::ONE });
			let now = Moment::of(&document, &scene, None, None, 1.0);
			let hash = |part| worn(&document, document.dom.get_by_ref(part).unwrap(), false);
			let same_maps = hash(mesh) == hash(control);
			undo.restore(&mut document);
			assert_eq!(document.dom.get_by_ref(mesh).unwrap().children(), &[a, b]);
			assert_eq!((now.bodies[&mesh].appearance, same_maps), if frame == 1 { (Some(a), false) } else { (Some(b), true) });
			if let Some(was) = before {
				let changes = now.changes(&was, &resolved.changed_since((frame - 1) as f32 / 60.0));
				assert_eq!(changes, if matches!(frame, 1 | 2) { vec![(mesh, Change::Look)] } else { vec![] }, "frame {frame}");
			}
			before = Some(now);
		}
	}

	#[test]
	fn a_gui_changes_whole_with_anything_in_it() {
		let mut model = ModelBuilder::new("World");
		let part = model.part(&PartSpec::default());
		let billboard = model.child(part, InstanceBuilder::new("BillboardGui"));
		let label = model.child(billboard, InstanceBuilder::new("TextLabel"));
		let screen = model.child(model.model, InstanceBuilder::new("ScreenGui"));
		let frame = model.child(screen, InstanceBuilder::new("Frame"));
		let gradient = model.child(frame, InstanceBuilder::new("UIGradient"));
		model.child(model.model, InstanceBuilder::new("ScreenGui"));
		let document = model.into_document();
		let mut motion = guis_changed(&document, &[part, label, frame, gradient].into_iter().collect(), |gui| {
			Some(crate::cost::gui_content(&document, gui, &crate::cost::Area::unknown(&Default::default()), &HashSet::new()))
		});
		motion.changes.sort_by_key(|&(_, change)| change);
		assert_eq!(motion.changes, [(screen, Change::Screen), (billboard, Change::Gui)]);
		assert_eq!(motion.screens, HashMap::from([(screen, GuiContent { objects: 1, backgrounds: 1, gradients: 1, ..Default::default() })]));
	}

	#[test]
	fn a_part_in_a_viewport_frame_changes_that_frames_world_alone() {
		let mut model = ModelBuilder::new("World");
		let screen = model.child(model.model, InstanceBuilder::new("ScreenGui"));
		let viewport = model.child(screen, InstanceBuilder::new("ViewportFrame"));
		let world = model.child(viewport, InstanceBuilder::new("WorldModel"));
		let blocks = [0; 3].map(|_| model.child(world, InstanceBuilder::new("Part")));
		let document = model.into_document();
		let motion = guis_changed(&document, &blocks.into_iter().collect(), |_| None);
		assert_eq!((motion.changes, motion.viewports), (vec![], vec![(screen, 3)]));
		let motion = guis_changed(&document, &HashSet::from([viewport]), |_| None);
		assert_eq!((motion.changes, motion.viewports), (vec![(screen, Change::Screen)], vec![]), "the frame itself");
	}
}
