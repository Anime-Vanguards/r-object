//! What a Roblox client draws of a SelectionBox, a SelectionSphere and the Box, Sphere, Cylinder, Cone and Line handle
//! adornments, as parts made in code ([`parts`]): unlit, their colour² at a skybox texel's radiance (render::materials
//! SHADING_UNLIT; a client's 0.5 grey reads 130, white 223, as an unlit beam's), casting no shadow and outside the
//! ambient occlusion (a Roblox client, 0.747 at level 21, 2026-12-13: the scene board's `highlight` group and probes of each
//! class; notes/render.md "Adornments"). One that is not Visible, has no Adornee, or whose Adornee is neither a part nor
//! a model of parts draws nothing.

use glam::{Affine3A, Quat, Vec3};
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Ref;

use super::load::Document;
use super::{Geometry, Part, props};

/// `Enum.Material.SmoothPlastic`
const SMOOTH_PLASTIC: u32 = 272;

/// The classes drawn
const DRAWN: [&str; 7] = ["SelectionBox", "SelectionSphere", "BoxHandleAdornment", "SphereHandleAdornment", "CylinderHandleAdornment", "ConeHandleAdornment", "LineHandleAdornment"];

/// An AlwaysOnTop handle adornment, and a SelectionSphere, draw eight times as bright (they bloom): Color (1, 0.2, 0.6)
/// reads 255 / 147 / 250 where it reads 223 / 31 / 158 without (the tone curve gives 255 / 148 / 250 at 8 times the
/// radiance, 245 / 57 / 206 at twice); a SelectionSphere's green 255 at the rim. Their colour is scaled by its root.
const BRIGHT: f32 = 2.828_427;

/// A SelectionSphere's radius over its adornee's smallest side, and what it adds: 1.195 studs about a 2-stud cube, 0.70
/// about a 4 x 1 x 2 part (seen from 12 studs, 134.5 and 78.5 pixels across at 720).
const SPHERE_PER_SIDE: f32 = 0.5;
const SPHERE_ADDS: f32 = 0.2;

/// A LineHandleAdornment's width per unit of Thickness, in studs: 4 pixels at Thickness 12 and 1.3 at 4 seen from 12 studs
/// at 112 pixels a stud (720 tall); nothing to see at 1. A client draws it so many pixels wide wherever it is; drawn as a
/// bar it is that width only near 12 studs (not measured elsewhere).
const LINE_PER_THICKNESS: f32 = 0.003;

/// Whether `class` is one of the adornment classes a client draws.
pub(super) fn is_drawn_class(class: &str) -> bool {
	DRAWN.contains(&class)
}

/// Whether `part` is an adornment's piece ([`parts`]: its class the adornment's).
pub(crate) fn is_piece(part: &Part) -> bool {
	DRAWN.contains(&part.class.as_str())
}

/// The adornee's frame and box: a part's own; a model's (or a folder's) parts' box in world axes, about its middle.
fn adornee(document: &Document, adornee: Ref) -> Option<(Affine3A, Vec3)> {
	let instance = document.dom.get_by_ref(adornee)?;
	if props::is_a(instance, "BasePart") {
		return Some((props::cframe(instance, "CFrame")?, props::vec3(instance, "Size", Vec3::new(4.0, 1.0, 2.0))));
	}
	let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
	let mut stack = instance.children().to_vec();
	while let Some(referent) = stack.pop() {
		let Some(child) = document.dom.get_by_ref(referent) else {
			continue;
		};
		stack.extend_from_slice(child.children());
		if !props::is_a(child, "BasePart") {
			continue;
		}
		let Some(frame) = props::cframe(child, "CFrame") else {
			continue;
		};
		let half = props::vec3(child, "Size", Vec3::new(4.0, 1.0, 2.0)) * 0.5;
		for corner in 0..8 {
			let local = Vec3::new(if corner & 1 == 0 { -half.x } else { half.x }, if corner & 2 == 0 { -half.y } else { half.y }, if corner & 4 == 0 { -half.z } else { half.z });
			let world = frame.transform_point3(local);
			low = low.min(world);
			high = high.max(world);
		}
	}
	(low.x <= high.x).then(|| (Affine3A::from_translation((low + high) * 0.5), high - low))
}

/// The pieces a client draws of the adornment `instance` (none when it draws none).
pub(super) fn parts(document: &Document, referent: Ref, instance: &Instance) -> Vec<Part> {
	let class = instance.class.as_str();
	if !DRAWN.contains(&class) || !props::bool(instance, "Visible", true) {
		return Vec::new();
	}
	let Some((frame, size)) = props::reference(instance, "Adornee").and_then(|target| adornee(document, target)) else {
		return Vec::new();
	};
	let path = document.path_of(referent);
	let color = props::color(instance, "Color3", Vec3::new(13.0, 105.0, 172.0) / 255.0);
	let transparency = props::f32(instance, "Transparency", 0.0);
	let mut pieces = Pieces { path: &path, class, parts: Vec::new() };
	match class {
		// the twelve edges of the adornee's box, bars 2 x LineThickness square on them, each reaching past the corners
		// by as much (2 x 2 x 2 cube at 0.3 from 12 studs: the frame 326 pixels across, the cube's face 172 inside it);
		// the box's faces in SurfaceColor3 at SurfaceTransparency
		"SelectionBox" => {
			let thickness = props::f32(instance, "LineThickness", 0.15).max(0.0);
			let surface = props::f32(instance, "SurfaceTransparency", 1.0);
			if surface < 1.0 {
				pieces.piece(frame, size * 1.0005, Geometry::Block, props::color(instance, "SurfaceColor3", color), surface, 1.0);
			}
			if thickness > 0.0 {
				let half = size * 0.5;
				for axis in 0..3 {
					let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
					for (sb, sc) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
						let mut at = Vec3::ZERO;
						at[b] = half[b] * sb;
						at[c] = half[c] * sc;
						let mut bar = Vec3::splat(2.0 * thickness);
						bar[axis] = size[axis] + 2.0 * thickness;
						pieces.piece(frame * Affine3A::from_translation(at), bar, Geometry::Block, color, transparency, 1.0);
					}
				}
			}
		}
		// a ball about the adornee's middle ([`SPHERE_PER_SIDE`]), bright ([`BRIGHT`])
		"SelectionSphere" => {
			let radius = SPHERE_PER_SIDE * size.min_element() + SPHERE_ADDS;
			pieces.piece(Affine3A::from_translation(frame.translation.into()), Vec3::splat(2.0 * radius), Geometry::Ball, color, transparency, BRIGHT);
		}
		_ => {
			// a handle adornment: in its CFrame from the adornee's, bright when AlwaysOnTop
			let at = frame * props::cframe(instance, "CFrame").unwrap_or(Affine3A::IDENTITY);
			let bright = if props::bool(instance, "AlwaysOnTop", false) { BRIGHT } else { 1.0 };
			match class {
				"BoxHandleAdornment" => pieces.piece(at, props::vec3(instance, "Size", Vec3::ONE), Geometry::Block, color, transparency, bright),
				"SphereHandleAdornment" => {
					let radius = props::f32(instance, "Radius", 1.0);
					pieces.piece(at, Vec3::splat(2.0 * radius), Geometry::Ball, color, transparency, bright);
				}
				// along its Z axis, about its origin
				"CylinderHandleAdornment" => {
					let (radius, height) = (props::f32(instance, "Radius", 1.0), props::f32(instance, "Height", 1.0));
					let turn = Affine3A::from_quat(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2));
					pieces.piece(at * turn, Vec3::new(height, 2.0 * radius, 2.0 * radius), Geometry::Cylinder, color, transparency, bright);
				}
				// its base about its origin, its point Height along -Z, its look (Radius 1, Height 2 from 12 studs: the base
				// 224 pixels across, the point away from the camera)
				"ConeHandleAdornment" => {
					let (radius, height) = (props::f32(instance, "Radius", 0.5), props::f32(instance, "Height", 2.0));
					pieces.piece(at * Affine3A::from_translation(Vec3::new(0.0, 0.0, -height * 0.5)), Vec3::new(2.0 * radius, 2.0 * radius, height), Geometry::Cone, color, transparency, bright);
				}
				// from its origin Length along -Z ([`LINE_PER_THICKNESS`])
				"LineHandleAdornment" => {
					let (length, width) = (props::f32(instance, "Length", 5.0), props::f32(instance, "Thickness", 1.0) * LINE_PER_THICKNESS);
					pieces.piece(at * Affine3A::from_translation(Vec3::new(0.0, 0.0, -length * 0.5)), Vec3::new(width, width, length), Geometry::Block, color, transparency, bright);
				}
				_ => {}
			}
		}
	}
	pieces.parts
}

struct Pieces<'a> {
	path: &'a str,
	class: &'a str,
	parts: Vec<Part>,
}

impl Pieces<'_> {
	fn piece(&mut self, cframe: Affine3A, size: Vec3, geometry: Geometry, color: Vec3, transparency: f32, bright: f32) {
		if !size.is_finite() || size.min_element() <= 0.0 || !cframe.is_finite() || transparency >= 1.0 {
			return;
		}
		self.parts.push(Part {
			path: self.path.to_string(),
			class: self.class.to_string(),
			cframe,
			size,
			geometry,
			color: color * bright,
			material: SMOOTH_PLASTIC,
			material_variant: String::new(),
			transparency: transparency.max(0.0),
			reflectance: 0.0,
			cast_shadow: false,
			shadow_only: false,
			double_sided: false,
			texture: None,
			vertex_color: Vec3::ONE,
			surface_appearance: None,
			decals: Vec::new(),
			surfaces: [0; 6],
			skeleton: None,
			body_part: None,
			composite: None,
			in_character: false,
			seed: super::part_seed(Vec3::from(cframe.translation), size),
			collision: None,
			referent: None,
		});
	}
}

#[cfg(test)]
mod tests {
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{CFrame, Color3, Matrix3, Vector3};

	use crate::scene::Geometry;
	use crate::scene::build::{ModelBuilder, PartSpec};

	fn cframe(x: f32, y: f32, z: f32) -> CFrame {
		CFrame::new(Vector3::new(x, y, z), Matrix3::identity())
	}

	/// Each class's pieces as a client draws them about a 2-stud cube at (0, 1.5, 0): a SelectionBox's twelve edges
	/// 2 x LineThickness square reaching past the corners, and its faces at SurfaceTransparency; a SelectionSphere's
	/// ball; the handles in their CFrame (a cylinder along Z, a cone's base at its origin and its point along -Z, a line
	/// along -Z), AlwaysOnTop ones and the sphere [`super::BRIGHT`] times as bright; nothing invisible or unadorned.
	#[test]
	fn adornments_draw_their_pieces_about_the_adornee() {
		let mut model = ModelBuilder::new("Adorned");
		let root = model.model;
		let target = model.part(&PartSpec { name: "T".into(), size: Vec3::splat(2.0), cframe: Affine3A::from_translation(Vec3::new(0.0, 1.5, 0.0)), ..Default::default() });
		let adorn = |model: &mut ModelBuilder, builder: InstanceBuilder| {
			let instance = model.child(root, builder);
			model.set(instance, "Adornee", target);
			instance
		};
		adorn(&mut model, InstanceBuilder::new("SelectionBox").with_name("Box").with_property("LineThickness", 0.3f32).with_property("SurfaceTransparency", 0.5f32).with_property("Color3", Color3::new(0.1, 0.6, 1.0)));
		adorn(&mut model, InstanceBuilder::new("SelectionSphere").with_name("Sphere").with_property("Color3", Color3::new(0.0, 1.0, 0.0)));
		adorn(&mut model, InstanceBuilder::new("BoxHandleAdornment").with_name("Handle").with_property("Size", Vector3::new(3.0, 1.0, 1.0)).with_property("CFrame", cframe(0.0, 1.0, 0.0)).with_property("AlwaysOnTop", true).with_property("Color3", Color3::new(0.5, 0.5, 0.5)));
		adorn(&mut model, InstanceBuilder::new("CylinderHandleAdornment").with_name("Cylinder").with_property("Radius", 1.0f32).with_property("Height", 4.0f32));
		adorn(&mut model, InstanceBuilder::new("ConeHandleAdornment").with_name("Cone").with_property("Radius", 1.0f32).with_property("Height", 2.0f32));
		adorn(&mut model, InstanceBuilder::new("LineHandleAdornment").with_name("Line").with_property("Length", 4.0f32).with_property("Thickness", 10.0f32));
		adorn(&mut model, InstanceBuilder::new("BoxHandleAdornment").with_name("Hidden").with_property("Visible", false));
		model.child(root, InstanceBuilder::new("BoxHandleAdornment").with_name("Unadorned"));
		let scene = crate::scene::extract::extract(&model.into_document());
		let pieces = |name: &str| scene.parts.iter().filter(|part| part.path.ends_with(name) && super::is_piece(part)).cloned().collect::<Vec<_>>();
		let at = |part: &crate::scene::Part| Vec3::from(part.cframe.translation);

		let selection = pieces("Box");
		assert_eq!(selection.len(), 13, "twelve edges and the faces");
		let faces = selection.iter().find(|part| part.transparency == 0.5).expect("the faces");
		assert!((faces.size - Vec3::splat(2.0)).abs().max_element() < 0.01);
		let edges: Vec<_> = selection.iter().filter(|part| part.transparency == 0.0).collect();
		assert_eq!(edges.len(), 12);
		assert!(edges.iter().all(|edge| {
			let mut sorted = edge.size.to_array();
			sorted.sort_by(f32::total_cmp);
			(sorted[0] - 0.6).abs() < 1e-5 && (sorted[1] - 0.6).abs() < 1e-5 && (sorted[2] - 2.6).abs() < 1e-5
		}));
		assert!(edges.iter().all(|edge| {
			let mut off = (at(edge) - Vec3::new(0.0, 1.5, 0.0)).abs().to_array();
			off.sort_by(f32::total_cmp);
			off[0].abs() < 1e-5 && (off[1] - 1.0).abs() < 1e-5 && (off[2] - 1.0).abs() < 1e-5
		}), "on the cube's edges");

		let sphere = pieces("Sphere");
		assert_eq!((sphere.len(), sphere[0].geometry.clone()), (1, Geometry::Ball));
		assert!((sphere[0].size - Vec3::splat(2.4)).abs().max_element() < 1e-5 && (sphere[0].color.y - super::BRIGHT).abs() < 1e-5);

		let handle = &pieces("Handle")[0];
		assert!((at(handle) - Vec3::new(0.0, 2.5, 0.0)).length() < 1e-5 && handle.size == Vec3::new(3.0, 1.0, 1.0));
		assert!((handle.color.x - 0.5 * super::BRIGHT).abs() < 1e-5, "AlwaysOnTop draws brighter: {:?}", handle.color);
		let cylinder = &pieces("Cylinder")[0];
		assert!(cylinder.cframe.transform_vector3(Vec3::X).abs().distance(Vec3::Z) < 1e-5, "along Z");
		assert_eq!(cylinder.size, Vec3::new(4.0, 2.0, 2.0));
		let cone = &pieces("Cone")[0];
		assert_eq!((cone.geometry.clone(), cone.size), (Geometry::Cone, Vec3::new(2.0, 2.0, 2.0)));
		assert!((at(cone) - Vec3::new(0.0, 1.5, -1.0)).length() < 1e-5, "its middle halfway to its point: {:?}", at(cone));
		let line = &pieces("Line")[0];
		assert!((at(line) - Vec3::new(0.0, 1.5, -2.0)).length() < 1e-5 && (line.size.z - 4.0).abs() < 1e-5 && (line.size.x - 10.0 * super::LINE_PER_THICKNESS).abs() < 1e-6);
		assert!(pieces("Hidden").is_empty() && pieces("Unadorned").is_empty());
		assert!(scene.parts.iter().filter(|part| super::is_piece(part)).all(|part| !part.cast_shadow));
	}
}
