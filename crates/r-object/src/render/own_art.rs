//! r-object's own art for what a Roblox install used to supply: the classic head, an R6 rig's limbs, the legacy effects'
//! particles and ImageHandleAdornment's default image. Each is made here at its first use, the same on every machine, and named
//! by a content id of r-object's own ([`PREFIX`]) that the mesh and texture loaders answer without reading a file. Nothing
//! here is read from or modelled on a Roblox install: the shapes follow what the documentation says of each, and how they look
//! beyond that is r-object's own choice until a Studio recording settles it.

use glam::{Vec2, Vec3};
use r_object_image::{Image, generate_mips_srgb};
use r_object_mesh::Mesh;

/// The scheme of r-object's own content ids.
pub(crate) const PREFIX: &str = "r-object-art:";

/// SpecialMesh MeshType Head: "The mesh is the default Humanoid head mesh" (reference/engine/enums/MeshType).
pub(crate) const HEAD: &str = "r-object-art:mesh/head";

/// An R6 rig's limbs, in the order a composite holds their colours (scene::character::Composite::colors).
pub(crate) const R6_LIMBS: [&str; 5] = ["r-object-art:mesh/r6-torso", "r-object-art:mesh/r6-left-arm", "r-object-art:mesh/r6-right-arm", "r-object-art:mesh/r6-left-leg", "r-object-art:mesh/r6-right-leg"];

/// The legacy effects' particles (scene::legacy).
pub(crate) const FLAME: &str = "r-object-art:image/flame";
pub(crate) const SPARK: &str = "r-object-art:image/spark";
pub(crate) const STAR: &str = "r-object-art:image/star";
pub(crate) const PUFF: &str = "r-object-art:image/puff";
pub(crate) const SHIELD: &str = "r-object-art:image/shield";
pub(crate) const SWIRL: &str = "r-object-art:image/swirl";
pub(crate) const FIREBALL: &str = "r-object-art:image/fireball";
pub(crate) const SHOCKWAVE: &str = "r-object-art:image/shockwave";
pub(crate) const HALO: &str = "r-object-art:image/halo";

/// What ImageHandleAdornment draws without an image of its own (scene::adornments).
pub(crate) const BLANK: &str = "r-object-art:image/blank";

/// Whether `uri` names r-object's own content.
pub(crate) fn is_own(uri: &str) -> bool {
	uri.starts_with(PREFIX)
}

/// The mesh `uri` names, if it is r-object's own.
pub(crate) fn mesh(uri: &str) -> Option<Mesh> {
	if !is_own(uri) {
		return None;
	}
	if uri == HEAD {
		return Some(head());
	}
	R6_LIMBS.iter().position(|limb| *limb == uri).map(r6_limb)
}

/// The image `uri` names, if it is r-object's own: RGBA8 with its mips made in sRGB.
pub(crate) fn image(uri: &str) -> Option<Image> {
	if !is_own(uri) {
		return None;
	}
	let texel: fn(f32, f32) -> [f32; 4] = match uri {
		FLAME => flame,
		SPARK => spark,
		STAR => star,
		PUFF => puff,
		SHIELD => shield,
		SWIRL => swirl,
		FIREBALL => fireball,
		SHOCKWAVE => shockwave,
		HALO => halo,
		BLANK => |_, _| [1.0; 4],
		_ => return None,
	};
	let side = if uri == BLANK { 4 } else { SIDE };
	let mut pixels = Vec::with_capacity((side * side * 4) as usize);
	for y in 0..side {
		for x in 0..side {
			// -1..1 across the image, y up
			let at = |i: u32| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
			pixels.extend(texel(at(x), -at(y)).map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8));
		}
	}
	let mut image = Image::from_rgba8(side, side, pixels);
	generate_mips_srgb(&mut image);
	Some(image)
}

/// Texels a side of a particle's image.
const SIDE: u32 = 64;

/// A smooth fall from 1 at `inner` to 0 at `outer` (either way round).
fn fall(value: f32, inner: f32, outer: f32) -> f32 {
	let t = ((value - inner) / (outer - inner)).clamp(0.0, 1.0);
	1.0 - t * t * (3.0 - 2.0 * t)
}

/// A soft round blob: white, opaque at its middle, gone at the image's edge.
fn blob(x: f32, y: f32, softness: f32) -> f32 {
	let r = (x * x + y * y).sqrt();
	fall(r, 1.0 - softness, 1.0)
}

/// Fire's flames: "the outer portion of the flame" in Color (reference/engine/classes/Fire), so a white blob the colour tints.
fn flame(x: f32, y: f32) -> [f32; 4] {
	[1.0, 1.0, 1.0, blob(x, y, 0.9)]
}

/// Fire's sparks, "the inner portion" in SecondaryColor: a small bright core.
fn spark(x: f32, y: f32) -> [f32; 4] {
	let core = blob(x, y, 0.6) * blob(x, y, 0.6);
	[1.0, 1.0, 1.0, core]
}

/// Sparkles' stars: four thin rays and a round middle.
fn star(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	let ray = |across: f32, along: f32| fall(across.abs(), 0.0, 0.08) * fall(along.abs(), 0.0, 1.0);
	let light = ray(x, y).max(ray(y, x)).max(fall(r, 0.0, 0.35));
	[1.0, 1.0, 1.0, light]
}

/// Smoke's puffs: a soft blob, thinner towards its rim.
fn puff(x: f32, y: f32) -> [f32; 4] {
	[1.0, 1.0, 1.0, blob(x, y, 1.0) * 0.85]
}

/// The ForceField's shield: a blue disc brightest at its rim; its alpha only marks the disc (scene::legacy's glow systems).
fn shield(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	if r > 1.0 {
		return [0.0; 4];
	}
	let rim = 1.0 - fall(r, 0.95, 0.55);
	let light = 0.15 + 0.85 * rim * fall(r, 0.95, 1.0);
	[0.35 * light, 0.6 * light, light, 0.05]
}

/// The ForceField's swirls: a thin ring, brighter on two opposite sides so its spin shows.
fn swirl(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	let ring = fall((r - 0.75).abs(), 0.0, 0.12);
	let sides = 0.4 + 0.6 * (x / r.max(1e-4)).abs();
	[1.0, 1.0, 1.0, ring * sides]
}

/// An Explosion's fireball: white at its middle through yellow and orange to a dark red rim.
fn fireball(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	let heat = fall(r, 0.0, 0.9);
	[1.0, 0.25 + 0.75 * heat, heat * heat, blob(x, y, 0.7)]
}

/// An Explosion's shock wave: a ring with a soft inner edge.
fn shockwave(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	[1.0, 1.0, 1.0, fall((r - 0.8).abs(), 0.0, 0.18)]
}

/// An Explosion's halo: a wide soft ring.
fn halo(x: f32, y: f32) -> [f32; 4] {
	let r = (x * x + y * y).sqrt();
	[1.0, 1.0, 1.0, fall((r - 0.6).abs(), 0.0, 0.4)]
}

/// Builds a mesh from vertices (position, normal, uv), turning each triangle to face the way its corners' normals do.
#[derive(Default)]
struct Builder {
	mesh: Mesh,
}

impl Builder {
	fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
		self.mesh.positions.push(position.into());
		self.mesh.normals.push(normal.normalize_or_zero().into());
		self.mesh.uvs.push(uv.into());
		self.mesh.positions.len() as u32 - 1
	}

	fn triangle(&mut self, a: u32, b: u32, c: u32) {
		let at = |index: u32| Vec3::from(self.mesh.positions[index as usize]);
		let facing = (at(b) - at(a)).cross(at(c) - at(a));
		if facing.length_squared() < 1e-12 {
			return;
		}
		let normal: Vec3 = [a, b, c].iter().map(|&index| Vec3::from(self.mesh.normals[index as usize])).sum();
		let corners = if facing.dot(normal) >= 0.0 { [a, b, c] } else { [a, c, b] };
		self.mesh.indices.extend_from_slice(&corners);
	}

	fn finish(mut self) -> Mesh {
		self.mesh.lods = std::iter::once(0..self.mesh.indices.len() as u32).collect();
		self.mesh
	}
}

/// How far the classic head's rims are rounded, of its height (r-object's own choice).
const HEAD_ROUNDING: f32 = 0.2;

/// The classic head: a cylinder a stud across and a stud tall standing on Y, its two rims rounded, smooth all round. Its uv wrap
/// the front half once round (u 0 on its right, +X, to 1 on its left, as a Front decal reads it) and its height top to bottom, so
/// a face drawn on it covers the front; the back half takes uv outside 0..1, where a decal's clamped image shows its edge.
fn head() -> Mesh {
	const SIDES: u32 = 32;
	const BEND: u32 = 6;
	let corner = 0.5 - HEAD_ROUNDING;
	// the profile from the bottom's middle to the top's: radius, height and the normal's outward and upward parts
	let mut profile = vec![(0.0, -0.5, 0.0, -1.0)];
	for (centre, from) in [(-corner, -std::f32::consts::FRAC_PI_2), (corner, 0.0)] {
		for step in 0..=BEND {
			let angle = from + step as f32 / BEND as f32 * std::f32::consts::FRAC_PI_2;
			profile.push((corner + HEAD_ROUNDING * angle.cos(), centre + HEAD_ROUNDING * angle.sin(), angle.cos(), angle.sin()));
		}
	}
	profile.push((0.0, 0.5, 0.0, 1.0));
	let mut builder = Builder::default();
	let rings: Vec<Vec<u32>> = profile
		.iter()
		.map(|&(radius, height, out, up)| {
			(0..=SIDES)
				.map(|side| {
					// round from the back through the right, the front (-Z) and the left back to the back
					let turn = -std::f32::consts::PI + std::f32::consts::TAU * side as f32 / SIDES as f32;
					let (sin, cos) = turn.sin_cos();
					let position = Vec3::new(-radius * sin, height, -radius * cos);
					let normal = Vec3::new(-out * sin, up, -out * cos);
					builder.vertex(position, normal, Vec2::new(0.5 + turn / std::f32::consts::PI, 0.5 - height))
				})
				.collect()
		})
		.collect();
	for pair in rings.windows(2) {
		for side in 0..SIDES as usize {
			let (a, b, c, d) = (pair[0][side], pair[0][side + 1], pair[1][side + 1], pair[1][side]);
			builder.triangle(a, b, c);
			builder.triangle(a, c, d);
		}
	}
	builder.finish()
}

/// An R6 limb ([`R6_LIMBS`]'s order): a plain box filling the part, each face's uv the rectangle of the composited texture that
/// face shows (render::composite's R6 layout). The parts' sizes are the place's own (the mesh is scaled to them).
fn r6_limb(limb: usize) -> Mesh {
	let (width, height) = super::composite::R6_SIZE;
	let rects = super::composite::r6_faces(limb);
	let mut builder = Builder::default();
	// each face: its outward normal and the directions its image's right and down point, seen from outside, in the order
	// composite::r6_faces gives: Front (-Z), Back, Right (+X), Left, Up, Down
	let faces = [
		(Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y),
		(Vec3::Z, Vec3::X, Vec3::NEG_Y),
		(Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
		(Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
		(Vec3::Y, Vec3::NEG_X, Vec3::NEG_Z),
		(Vec3::NEG_Y, Vec3::NEG_X, Vec3::Z),
	];
	for ((normal, right, down), [x, y, w, h]) in faces.into_iter().zip(rects) {
		let mut corner = |across: f32, along: f32| {
			let position = (normal + right * (across * 2.0 - 1.0) + down * (along * 2.0 - 1.0)) * 0.5;
			builder.vertex(position, normal, Vec2::new((x + across * w) / width, (y + along * h) / height))
		};
		let [a, b, c, d] = [corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
		builder.triangle(a, b, c);
		builder.triangle(a, c, d);
	}
	builder.finish()
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Every triangle faces outward: its corners' winding (counter-clockwise seen from outside) agrees with its normals, and a
	/// closed shape's winding encloses a positive volume.
	fn closed_and_outward(mesh: &Mesh) -> f32 {
		let mut volume = 0.0;
		for triangle in mesh.indices.chunks_exact(3) {
			let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(mesh.positions[triangle[corner] as usize]));
			let normal: Vec3 = triangle.iter().map(|&index| Vec3::from(mesh.normals[index as usize])).sum();
			assert!((b - a).cross(c - a).dot(normal) > 0.0);
			volume += a.dot(b.cross(c)) / 6.0;
		}
		volume
	}

	/// The head fills a stud across and a stud tall, rounded: less than the cylinder's volume, more than the sphere's.
	#[test]
	fn the_head_is_a_rounded_cylinder_in_a_unit_box() {
		let head = mesh(HEAD).expect("the head");
		let (min, max) = head.lod0_bounds().expect("bounds");
		for axis in 0..3 {
			assert!((min[axis] + 0.5).abs() < 1e-5 && (max[axis] - 0.5).abs() < 1e-5, "{min:?} {max:?}");
		}
		let volume = closed_and_outward(&head);
		assert!(volume < std::f32::consts::PI * 0.25 && volume > std::f32::consts::PI / 6.0, "{volume}");
	}

	/// The head's front reads the middle column of a decal's image (its straight side has no corner between its rims), its right
	/// side (+X) the image's left edge, its left side the right edge, as a Front decal is seen; its back none of the image.
	#[test]
	fn a_face_covers_the_heads_front() {
		let head = mesh(HEAD).expect("the head");
		let uv_at = |direction: Vec3| {
			let nearest = (0..head.positions.len()).min_by(|&a, &b| {
				let distance = |index: usize| (Vec3::from(head.positions[index]) - direction).length();
				distance(a).total_cmp(&distance(b))
			});
			head.uvs[nearest.expect("a vertex")]
		};
		let front = uv_at(Vec3::new(0.0, 0.0, -0.5));
		assert!((front[0] - 0.5).abs() < 1e-5 && (front[1] - 0.5).abs() <= 0.5 - HEAD_ROUNDING + 1e-5, "{front:?}");
		assert!(uv_at(Vec3::new(0.5, 0.0, 0.0))[0].abs() < 1e-5);
		assert!((uv_at(Vec3::new(-0.5, 0.0, 0.0))[0] - 1.0).abs() < 1e-5);
		let back = uv_at(Vec3::new(0.0, 0.0, 0.5))[0];
		assert!(!(0.0..=1.0).contains(&back), "{back}");
	}

	/// An R6 limb is the part's box, closed, each face reading its own rectangle of the composite.
	#[test]
	fn r6_limbs_are_boxes_reading_their_faces() {
		for (limb, uri) in R6_LIMBS.iter().enumerate() {
			let mesh = mesh(uri).expect("a limb");
			assert_eq!(mesh.lod0_bounds(), Some(([-0.5; 3], [0.5; 3])));
			assert!((closed_and_outward(&mesh) - 1.0).abs() < 1e-5);
			let (width, height) = super::super::composite::R6_SIZE;
			for (face, [x, y, w, h]) in super::super::composite::r6_faces(limb).into_iter().enumerate() {
				let uvs = &mesh.uvs[face * 4..face * 4 + 4];
				let (low, high) = uvs.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(low, high), uv| ([low[0].min(uv[0]), low[1].min(uv[1])], [high[0].max(uv[0]), high[1].max(uv[1])]));
				assert_eq!((low, high), ([x / width, y / height], [(x + w) / width, (y + h) / height]), "{uri} face {face}");
			}
		}
	}

	/// The Front face's image reads upright from the front: its top-left corner at the part's top right (+X, as a Front face is
	/// seen from before it).
	#[test]
	fn r6_faces_read_upright_from_outside() {
		let torso = mesh(R6_LIMBS[0]).expect("the torso");
		let [x, y, _, _] = super::super::composite::r6_faces(0)[0];
		let (width, height) = super::super::composite::R6_SIZE;
		let top_left = (0..4).find(|&corner| torso.uvs[corner] == [x / width, y / height]).expect("the corner");
		assert_eq!(torso.positions[top_left], [0.5, 0.5, -0.5]);
	}

	/// Particle images: square, their mips made, the same on every call; a blob opaque at its middle and gone at its corners.
	#[test]
	fn particle_images_are_made_alike_every_time() {
		for uri in [FLAME, SPARK, STAR, PUFF, SHIELD, SWIRL, FIREBALL, SHOCKWAVE, HALO, BLANK] {
			let first = image(uri).expect("an image");
			assert_eq!(first.width, first.height);
			assert!(first.levels.len() > 1 || first.width == 1);
			assert_eq!(first.levels, image(uri).expect("an image").levels);
		}
		let flame = image(FLAME).expect("the flame");
		let alpha = |x: u32, y: u32| flame.levels[0][((y * flame.width + x) * 4 + 3) as usize];
		assert!(alpha(SIDE / 2, SIDE / 2) > 240 && alpha(0, 0) == 0);
		assert!(image("r-object-art:image/nope").is_none() && image("rbxasset://textures/particles/fire_main.dds").is_none());
	}
}
