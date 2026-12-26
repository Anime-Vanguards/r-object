//! How a terrain's surface shows its materials: each vertex has one, laid from a place of its own, and a triangle mixes its three.
//!
//! A material's maps lie in world studs along the way its vertex faces ([`Corner::face`]), moved by the vertex's own random byte `b`
//! by `b c` tiles across and `floor(2.666 b) c` down, `c` the material's ([`spread`]): the scene board's takes of 21 materials
//! (studio-automation, terrain/*), the byte the one that moves a Rock vertex along X. Inside one material a pixel mixes the three
//! places linearly (the takes' Concrete, normalised cross-correlation 0.90; by the squares 0.88, the nearest alone 0.59). Between
//! materials a vertex counts by its share of the way times its material's height ([`height`]), and the highest wins but for a band
//! where they mix: a tenth of the way without maps, four times as wide between materials with theirs (mesh.wgsl `terrain_corners`).
//!
//! r-object draws a triangle once for each material on it: first one whole, then the others over it, each by its share of what lies
//! there by then.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::super::collision::Triangles;
use super::Dress;
use super::surface::Corner;

/// How many tiles a built-in material's place moves for each step of its vertex's random byte, on a face (Enum.TerrainFace's order) whose maps are
/// its own. The tops of all but Grass are measured, the sides of Pavement and Sand (studio-automation fl-terrain/r4c: 214 and 194 corners of a ball
/// of each, 0.1667 and 0.1000); the other sides and the bottoms are taken to move as their tops do.
pub(super) fn spread(material: &str, face: usize) -> f32 {
	match material {
		"Pavement" if face == 1 => 1.0 / 6.0,
		"Sand" if face == 1 => 0.1,
		"Sandstone" => 0.13846,
		"Glacier" | "Limestone" => 1.0 / 6.0,
		"Sand" | "LeafyGrass" => 0.26365,
		"Ice" => 0.26455,
		"Concrete" => 0.31908,
		"Asphalt" => 0.34505,
		"Ground" => 0.3584,
		"Snow" => 0.3663,
		"CrackedLava" | "Salt" => 0.5,
		"Rock" => 0.57805,
		"Mud" => 0.7692,
		"Slate" => 0.774,
		_ => 0.0,
	}
}

/// How high a built-in material with its maps stands where it meets others: one without maps is 1 (studio-automation fl-terrain/r1)
pub(super) fn height(material: &str) -> f32 {
	match material {
		"Rock" => 0.288,
		"Mud" => 0.191,
		"Sand" => 0.212,
		_ => HEIGHT_OF_MAPS,
	}
}

/// How high a material with maps stands whose height is not measured, a MaterialVariant's too: a guess between those that are
pub(super) const HEIGHT_OF_MAPS: f32 = 0.23;

/// A material as a vertex shows it: its slot, and which of the slot's looks ([`Dress::faces`]); none for a slot without one
type Shown = Option<(u8, usize)>;

fn shown(corner: &Corner, dresses: &[Option<Dress>]) -> Shown {
	let dress = dresses.get(usize::from(corner.slot))?.as_ref()?;
	// a slope up shows the top's, one that hangs over the bottom's (studio-automation fl-terrain/r4c, a ball of Pavement: its side's map, which is
	// bluer, on the corners that lie as a side alone, and the top's on all others: it has no bottom's. A material that has one is taken to show it
	// on both)
	let face = match corner.face {
		1 | 6..=9 => 0,
		4 | 10..=13 => 2,
		_ => 1,
	};
	// (looks that are alike are one)
	Some((corner.slot, dress.faces.iter().position(|other| *other == dress.faces[face]).unwrap_or(face)))
}

/// One material's triangles of a chunk
pub(super) struct Layer {
	pub(super) shown: Shown,
	/// How many materials lie under it on its triangles: one that is second on some and third on others makes two layers
	pub(super) rank: usize,
	pub(super) mesh: Triangles,
}

/// The six ways to number a triangle's corners
static ROLES: [[usize; 3]; 6] = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [2, 1, 0], [1, 0, 2]];

/// What a corner of this layer's own material is to the shader, by its triangle: one of a single material, one of several, or one of a
/// single material whose three corners have their map in one place, so that the card can take the pixel's footprint itself
/// (`smooth_mips`)
const ALONE: u32 = 0;
const AMONG_OTHERS: u32 = 3;
const ONE_PLACE: u32 = 4;

/// The ways a corner's maps may lie ([`Corner::face`], mesh.wgsl `TERRAIN_KIND`)
const WAYS: u32 = 18;

/// What the shader reads of a corner (mesh.wgsl `terrain_corners`): its random byte, its face, and whether its material is this
/// layer's (`own`), one drawn before it or one to come
fn code(corner: &Corner, drawn: Ordering, own: u32) -> f32 {
	let kind = match drawn {
		Ordering::Equal => own,
		Ordering::Less => 1,
		Ordering::Greater => 2,
	};
	(u32::from(corner.random) + 256 * (u32::from(corner.face) + WAYS * kind)) as f32
}

#[derive(Default)]
struct Made {
	mesh: Triangles,
	/// The vertices made so far: by the surface's own, the number it has in its triangle and what the layer's own corners are there
	kept: HashMap<(u32, usize, u32), u32>,
}

/// A surface apart by material, in the order it is drawn in
pub(super) fn layers(solid: &Triangles, corners: &[Corner], dresses: &[Option<Dress>]) -> Vec<Layer> {
	let mut made: BTreeMap<(usize, Shown), Made> = BTreeMap::new();
	for triangle in solid.indices.as_chunks::<3>().0 {
		let shows = triangle.map(|vertex| shown(&corners[vertex as usize], dresses));
		let materials = BTreeSet::from(shows);
		for (rank, &material) in materials.iter().enumerate() {
			let Made { mesh, kept } = made.entry((rank, material)).or_default();
			mesh.over = rank > 0;
			let dress = material.and_then(|(slot, _)| dresses[usize::from(slot)].as_ref());
			let spread = material.zip(dress).map_or(0.0, |((_, look), dress)| dress.spread[look]);
			let [one, two, three] = triangle.map(|vertex| &corners[vertex as usize]).map(|corner| (corner.face, if spread == 0.0 { 0 } else { corner.random }));
			let own = if materials.len() > 1 {
				AMONG_OTHERS
			} else if one == two && two == three {
				ONE_PLACE
			} else {
				ALONE
			};
			// (numbered so that as many vertices as possible are there already)
			let there = |roles: &&[usize; 3]| (0..3).filter(|&corner| kept.contains_key(&(triangle[corner], roles[corner], own))).count();
			let roles = if dress.is_some() { ROLES.iter().max_by_key(there).unwrap_or(&ROLES[0]) } else { &[0; 3] };
			for corner in 0..3 {
				let (from, role) = (triangle[corner] as usize, roles[corner]);
				let index = *kept.entry((triangle[corner], role, own)).or_insert_with(|| {
					mesh.positions.push(solid.positions[from]);
					mesh.normals.push(solid.normals[from]);
					if dress.is_some() {
						// (its material's height goes by role too, and so arrives times the corner's weight)
						let stands = shows[corner].and_then(|(slot, _)| dresses[usize::from(slot)].as_ref()).map_or(1.0, |dress| dress.height);
						let mut heights = [0, 0, 0, 255];
						heights[role] = (stands * 255.0).round() as u8;
						mesh.colors.push(heights);
						let mut codes = [0.0, 0.0, 0.0, spread];
						codes[role] = code(&corners[from], shows[corner].cmp(&material), own);
						mesh.corners.push(([f32::from(u8::from(role == 1)), f32::from(u8::from(role == 2))], codes));
					} else {
						mesh.colors.push(solid.colors[from]);
					}
					mesh.positions.len() as u32 - 1
				});
				mesh.indices.push(index);
			}
		}
	}
	made.into_iter().map(|((rank, shown), made)| Layer { shown, rank, mesh: made.mesh }).collect()
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;
