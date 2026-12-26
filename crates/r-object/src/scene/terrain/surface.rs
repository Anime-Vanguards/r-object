//! The terrain's surface as Roblox makes it from the voxels, measured with Workspace:Raycast (studio-automation fl-terrain/g1 to g9,
//! 24 December 2026: 144,000 rays on random cells of one, two and sixteen materials, 99.7 to 100 % of them on this surface within
//! 0.002 studs):
//!
//! - One vertex in each cube of eight cell centres that has both solid and empty corners. A cell is solid with any occupancy. An edge
//!   from a solid to an empty centre crosses the surface at the solid cell's occupancy, and the vertex is the mean of its crossings.
//! - Each material then keeps the vertex or moves it ([`Shape`]).
//! - Where a cube's corners are of several materials, one of them shapes the vertex ([`leading`]).
//! - A quad around each edge that crosses the surface, split along the diagonal [`split`] names.
//! - Water is the soft surface of the water cells, half a cell lower ([`water`]).
//! - The solid cells' surface is drawn with its vertices rounded ([`Surface::drawn`]); the rays meet it as it is.
//!
//! The offsets of the rough materials come from the vertex's place alone; how Roblox draws them is not known, so ours are our own
//! numbers of the same spread.

use super::*;

/// How a material shapes its vertices
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
	/// The mean of the crossings as it is
	Soft,
	/// Always the middle of the cube: blocks
	Block,
	/// The mean, rounded to steps of this share of a cell from the cube's middle
	Steps(f32),
	/// The mean, moved up to this share of a cell on each axis, inside its cube
	Rough(f32),
	/// As Rough, with flat faces
	Jagged(f32),
}

impl Hash for Shape {
	fn hash<H: Hasher>(&self, state: &mut H) {
		let (kind, amount) = match *self {
			Shape::Soft => (0u8, 0.0),
			Shape::Block => (1, 0.0),
			Shape::Steps(step) => (2, step),
			Shape::Rough(most) => (3, most),
			Shape::Jagged(most) => (4, most),
		};
		(kind, amount.to_bits()).hash(state);
	}
}

impl Shape {
	/// The shape of a default material ([`DEFAULT_MATERIALS`])
	pub(super) fn of(material: &str) -> Shape {
		match material {
			"WoodPlanks" | "Brick" => Shape::Block,
			"Concrete" => Shape::Steps(0.5),
			"Pavement" => Shape::Steps(0.25),
			"Cobblestone" => Shape::Steps(0.15),
			"Slate" | "CrackedLava" => Shape::Rough(0.1),
			"Ice" => Shape::Rough(0.15),
			"Basalt" => Shape::Jagged(0.2),
			"Rock" => Shape::Jagged(0.3),
			_ => Shape::Soft,
		}
	}

	/// Whether a vertex of it takes each triangle's own normal, not one for all the triangles around it (studio-automation
	/// fl-terrain/r1: a bumpy field of each of the 21 materials without textures, under a sun: these seven show level triangles. In a
	/// field of Sand and WoodPlanks every corner goes by its own vertex: 0.028 of the light off under six suns, 0.066 to 0.095 where the
	/// whole triangle goes by one, two or all three of its corners.)
	pub(super) fn hard(self) -> bool {
		matches!(self, Shape::Block | Shape::Steps(_) | Shape::Jagged(_))
	}

	/// Where a vertex of the cube at world cell `cube` goes, `mean` and the result in shares of the cube
	fn place(self, mean: Vec3, cube: IVec3) -> Vec3 {
		match self {
			Shape::Soft => mean,
			Shape::Block => Vec3::splat(0.5),
			Shape::Steps(step) => 0.5 + step * ((mean - 0.5) / step).round(),
			Shape::Rough(most) | Shape::Jagged(most) => {
				let random = random_of(cube);
				let offset = Vec3::from([0, 1, 2].map(|axis| f32::from(random[axis]) * (2.0 / 255.0) - 1.0));
				(mean + most * offset).clamp(Vec3::ZERO, Vec3::ONE)
			}
		}
	}
}

/// The random bytes of the cube at a world cell: the first three move a rough material's vertex, the first alone moves the
/// textures ([`super::layers`])
fn random_of(cube: IVec3) -> [u8; 8] {
	hash_of(cube.to_array()).to_le_bytes()
}

/// A stored occupancy (0 to 255 for 0 to 1) in Roblox's own steps of 1/256
pub(super) fn steps(occupancy: u8) -> u16 {
	((u32::from(occupancy) * 256 + 127) / 255) as u16
}

/// A cube's corners in the order the solid ones are compared in
const CORNERS: [IVec3; 8] = [
	IVec3::new(0, 0, 0),
	IVec3::new(1, 0, 0),
	IVec3::new(1, 1, 0),
	IVec3::new(0, 1, 0),
	IVec3::new(0, 0, 1),
	IVec3::new(1, 0, 1),
	IVec3::new(1, 1, 1),
	IVec3::new(0, 1, 1),
];

/// The slot that shapes a vertex among its cube's solid corners, `(slot, occupancy)` in [`CORNERS`]' order. They are joined two by
/// two until one is left, an odd last one going on alone: two of one slot add up, of two slots the fuller stays as it is, and the
/// lower slot stays where they are equal.
pub(super) fn leading(corners: &[(u8, u16)]) -> Option<u8> {
	let mut left = [(0, 0); 8];
	left[..corners.len()].copy_from_slice(corners);
	let mut count = corners.len();
	while count > 1 {
		for pair in 0..count.div_ceil(2) {
			let first = left[2 * pair];
			left[pair] = match (2 * pair + 1 < count).then(|| left[2 * pair + 1]) {
				None => first,
				Some(second) if first.0 == second.0 => (first.0, first.1 + second.1),
				Some(second) if first.1 > second.1 || (first.1 == second.1 && first.0 < second.0) => first,
				Some(second) => second,
			};
		}
		count = count.div_ceil(2);
	}
	(count == 1).then_some(left[0].0)
}

/// The two triangles of a quad whose corners' vertices take the slots `of`: the diagonal joins the second and the fourth corner where
/// they share their material with another one, which makes one triangle all of it, else the first and the third.
pub(super) fn split(of: [u8; 4]) -> [[usize; 3]; 2] {
	if of[1] == of[3] && (of[0] == of[1] || of[2] == of[1]) { [[0, 1, 3], [1, 2, 3]] } else { [[0, 1, 2], [0, 2, 3]] }
}

/// The samples one chunk is meshed from: its cells and [`EDGE`] more on every side, for its vertices' normals (the triangles around a
/// vertex reach two cells past it, and the water a third)
pub(super) struct Field {
	/// The world cell of local sample (0, 0, 0)
	low: IVec3,
	/// Occupancies in steps of 1/256
	pub(super) solid: Vec<u16>,
	pub(super) liquid: Vec<u16>,
	pub(super) slot: Vec<u8>,
}

#[doc(hidden)]
pub const EDGE: i32 = 3;
const SIDE: i32 = CHUNK + 2 * EDGE;
const SAMPLES: usize = (SIDE * SIDE * SIDE) as usize;

fn at(local: IVec3) -> usize {
	((local.x * SIDE + local.y) * SIDE + local.z) as usize
}

impl Field {
	pub(super) fn of(voxels: &Voxels, chunk: IVec3) -> Field {
		let low = chunk * CHUNK - IVec3::splat(EDGE);
		let mut field = Field { low, solid: vec![0; SAMPLES], liquid: vec![0; SAMPLES], slot: vec![0; SAMPLES] };
		for x in 0..SIDE {
			for y in 0..SIDE {
				for z in 0..SIDE {
					let local = IVec3::new(x, y, z);
					let cell = voxels.get(low + local);
					let index = at(local);
					// Air has no visual appearance: an Air cell's occupancy draws nothing
					field.solid[index] = if cell.slot == AIR_SLOT || cell.slot == WATER_SLOT { 0 } else { steps(cell.solid) };
					field.liquid[index] = steps(if cell.slot == WATER_SLOT { cell.solid.max(cell.liquid) } else { cell.liquid });
					field.slot[index] = cell.slot;
				}
			}
		}
		field
	}
}

/// A cube's vertex: where it is in world studs, and the slot that shapes it
#[derive(Clone, Copy)]
struct Vertex {
	position: Vec3,
	slot: u8,
	random: u8,
}

fn vertex(low: IVec3, values: &[u16], slots: &[u8], shapes: &[Shape; SLOTS], cube: IVec3) -> Option<Vertex> {
	let mut solid = [(0, 0); 8];
	let mut count = 0;
	let (mut sum, mut crossings) = (Vec3::ZERO, 0);
	for corner in CORNERS {
		let index = at(cube + corner);
		let value = values[index];
		if value == 0 {
			continue;
		}
		solid[count] = (slots[index], value);
		count += 1;
		let occupancy = f32::from(value) / 256.0;
		for axis in 0..3 {
			let mut other = corner;
			other[axis] = 1 - other[axis];
			if values[at(cube + other)] == 0 {
				let mut crossing = corner.as_vec3();
				crossing[axis] = if corner[axis] == 0 { occupancy } else { 1.0 - occupancy };
				sum += crossing;
				crossings += 1;
			}
		}
	}
	if crossings == 0 {
		return None;
	}
	let slot = leading(&solid[..count])?;
	let cell = low + cube;
	let local = shapes[usize::from(slot)].place(sum / crossings as f32, cell);
	Some(Vertex { position: (cell.as_vec3() + 0.5 + local) * CELL, slot, random: random_of(cell)[0] })
}

const AXES: [IVec3; 3] = [IVec3::X, IVec3::Y, IVec3::Z];
/// Cubes along a side of the samples
const CUBES: i32 = SIDE - 1;

/// One quad's vertices (their cubes' sample indices) and its triangles' corners, seen counter-clockwise from outside
struct Quad {
	cubes: [usize; 4],
	triangles: [[usize; 3]; 2],
	/// The solid cell it lies on
	cell: usize,
	/// Drawn by this chunk (its lower sample is the chunk's own), not only there for its neighbours' normals
	own: bool,
}

/// What a vertex shows ([`super::layers`]): its material's slot, a random byte of its own and the direction its maps lie along
/// ([`faced`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
	pub(super) slot: u8,
	pub(super) random: u8,
	pub(super) face: u8,
}

/// The way a vertex's maps lie, by its normal: 0 to 5 along +X +Y +Z -X -Y -Z (as mesh.wgsl's `box_face`), 6 to 9 between up and +X +Z -X -Z,
/// 10 to 13 between down and those, and 14 to 17 level, half way between +X and +Z, +Z and -X, -X and -Z, and -Z and +X. How high the normal points
/// tells top, slope, side, overhang and bottom apart. studio-automation fl-terrain/r4c, a ball and a bumpy field of Pavement: of 793 corners whose map
/// is clear none on the ball lies another way, and normals as near as 0.8997 and 0.9000, 0.397 and 0.400, -0.597 and -0.605, and -0.799 and -0.812 up
/// take different ones. A side's lies half way between two axes where the normal goes at least half as far along the one as along the other: 405
/// corners of that ball and one of Sand, those of 0.4914 along the axis and those of 0.5000 half way. A slope that goes as far along X as along Z lies
/// along Z: 63 of 64 such corners of the ball and the field.
fn faced(normal: Vec3) -> u8 {
	let normal = normal.normalize_or(Vec3::Y);
	let (x, z) = (normal.x.abs(), normal.z.abs());
	// (as far along both goes along Z)
	let along_x = x > z + 1e-4;
	let out = if along_x { normal.x } else { normal.z };
	let quarter = u8::from(!along_x) + 2 * u8::from(out <= 0.0);
	match normal.y {
		0.9.. => 1,
		0.4.. => 6 + quarter,
		-0.6.. if x.min(z) >= 0.5 * x.max(z) => match (normal.x > 0.0, normal.z > 0.0) {
			(true, true) => 14,
			(false, true) => 15,
			(false, false) => 16,
			(true, false) => 17,
		},
		-0.6.. => [0, 2, 3, 5][usize::from(quarter)],
		-0.8.. => 10 + quarter,
		_ => 4,
	}
}

/// A surface, the slot of each of its triangles (the cell it lies on) and what each of its vertices shows
#[derive(Default)]
pub(super) struct Surface {
	pub(super) mesh: Triangles,
	pub(super) faces: Vec<u8>,
	pub(super) corners: Vec<Corner>,
}

/// Steps a cell's side is divided into for the drawn vertices. studio-automation fl-terrain/r1, a bumpy field of Sand under six suns:
/// its outline lies 0.35 px off without rounding, 0.23 px with 64 steps (32: 0.74, 48: 0.53, 96: 0.44, 128: 0.41), and 0.31 px where
/// halves go down instead of up. studio-automation not-emulated/terrain-small-ball says the same, whose Snow fills
/// an eighth of its cells: its corners' vertices lie 12.1 of 256ths of a cell out and 12.0 up, by its outline, where the crossings'
/// mean is 10.7. Limestone, Sandstone, Ground and Sand (their terrain-* scenes) agree: their outlines lie 0.21 to 0.22 px off
/// without rounding, 0.13 to 0.15 px with it, as WoodPlanks' (0.13), whose vertices need none. Of 40, 48, 56, 60, 63, 64, 65, 68,
/// 72, 80, 96 and 128 steps only 64 does that in each of them.
const DRAWN_STEPS: f32 = 64.0;

impl Surface {
	/// The surface as it is drawn: each vertex rounded to a 64th of a cell on each axis, a half up on both sides of zero. For the
	/// solid cells' alone: no recording shows whether the water's is rounded too.
	pub(super) fn drawn(mut self) -> Surface {
		let step = CELL / DRAWN_STEPS;
		for position in &mut self.mesh.positions {
			*position = position.map(|along| (along / step + 0.5).floor() * step);
		}
		self
	}
}

/// The surface of the cells `values` holds something in, in one colour: only water and missing materials keep it, other vertices take
/// their slot's tint in [`super::layers`]
fn build(field: &Field, values: &[u16], slots: &[u8], shapes: &[Shape; SLOTS], lift: f32, color: [u8; 3]) -> Surface {
	let mut vertices: Vec<Option<Vertex>> = vec![None; SAMPLES];
	for x in 0..CUBES {
		for y in 0..CUBES {
			for z in 0..CUBES {
				let cube = IVec3::new(x, y, z);
				vertices[at(cube)] = vertex(field.low, values, slots, shapes, cube);
			}
		}
	}
	let mut quads = Vec::new();
	for x in 0..CUBES {
		for y in 0..CUBES {
			for z in 0..CUBES {
				let low = IVec3::new(x, y, z);
				for axis in 0..3 {
					let (b, c) = (AXES[(axis + 1) % 3], AXES[(axis + 2) % 3]);
					let (lo, hi) = (at(low), at(low + AXES[axis]));
					if (values[lo] > 0) == (values[hi] > 0) || (low - b - c).min_element() < 0 {
						continue;
					}
					let up = values[lo] > 0;
					let cubes = [low - b - c, low - c, low, low - b].map(at);
					let Some(corners) = cubes.iter().map(|&cube| vertices[cube]).collect::<Option<Vec<Vertex>>>() else { continue };
					let mut triangles = split([corners[0].slot, corners[1].slot, corners[2].slot, corners[3].slot]);
					if !up {
						triangles.iter_mut().for_each(|triangle| triangle.swap(1, 2));
					}
					let own = low.min_element() >= EDGE && low.max_element() < EDGE + CHUNK;
					quads.push(Quad { cubes, triangles, cell: if up { lo } else { hi }, own });
				}
			}
		}
	}
	// a vertex's normal: the sum of its triangles' own, each as long as twice its area (fl-terrain/r1, Sand under six suns: 0.0251 of the
	// light off; 0.0334 with every triangle alike, 0.0330 by their angles)
	let mut normals = vec![Vec3::ZERO; SAMPLES];
	let corner = |cube: usize| vertices[cube].map_or(Vec3::ZERO, |vertex| vertex.position);
	let across = |quad: &Quad, triangle: [usize; 3]| {
		let [a, b, c] = triangle.map(|index| corner(quad.cubes[index]));
		(b - a).cross(c - a)
	};
	for quad in &quads {
		for triangle in quad.triangles {
			let normal = across(quad, triangle);
			for index in triangle {
				normals[quad.cubes[index]] += normal;
			}
		}
	}
	let mut surface = Surface::default();
	let mut kept: Vec<Option<u32>> = vec![None; SAMPLES];
	for quad in quads.iter().filter(|quad| quad.own) {
		for triangle in quad.triangles {
			let flat = across(quad, triangle);
			if flat.length_squared() <= 1e-12 {
				continue;
			}
			for index in triangle {
				let cube = quad.cubes[index];
				let Some(vertex) = vertices[cube] else { continue };
				let hard = shapes[usize::from(vertex.slot)].hard();
				// (a block's face lays its map along its own side to its edges: the scene board's WoodPlanks, whose wall follows
				// Roblox's picture at 0.76 so and at 0.31 by its vertices. Brick has the same shape and is taken to do the same)
				let lies = if shapes[usize::from(vertex.slot)] == Shape::Block { flat } else { normals[cube] };
				let mut push = |normal: Vec3| {
					surface.mesh.positions.push((vertex.position + Vec3::Y * lift).to_array());
					surface.mesh.normals.push(normal.normalize_or(Vec3::Y).to_array());
					let [r, g, b] = color;
					surface.mesh.colors.push([r, g, b, 255]);
					surface.corners.push(Corner { slot: vertex.slot, random: vertex.random, face: faced(lies) });
					surface.mesh.positions.len() as u32 - 1
				};
				let id = if hard { push(flat) } else { *kept[cube].get_or_insert_with(|| push(normals[cube])) };
				surface.mesh.indices.push(id);
			}
			surface.faces.push(field.slot[quad.cell]);
		}
	}
	surface
}

/// The solid cells' surface through one chunk
pub(super) fn ground(field: &Field, shapes: &[Shape; SLOTS]) -> Surface {
	build(field, &field.solid, &field.slot, shapes, 0.0, INVALID)
}

/// The water's surface through one chunk. A solid cell beside water counts as water too, so that the water goes on under its slope:
/// as full where the cell above it holds water, else as the fullest of the eight around it on its level.
pub(super) fn water(field: &Field, color: [u8; 3]) -> Surface {
	if field.liquid.iter().all(|&liquid| liquid == 0) {
		return Surface::default();
	}
	let mut values = field.liquid.clone();
	for x in 0..SIDE {
		for y in 0..SIDE {
			for z in 0..SIDE {
				let index = at(IVec3::new(x, y, z));
				if field.solid[index] == 0 || field.liquid[index] > 0 {
					continue;
				}
				let liquid = |x: i32, y: i32, z: i32| if IVec3::new(x, y, z).min_element() < 0 || IVec3::new(x, y, z).max_element() >= SIDE { 0 } else { field.liquid[at(IVec3::new(x, y, z))] };
				values[index] = if liquid(x, y + 1, z) > 0 { 256 } else { (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))).map(|(dx, dz)| liquid(x + dx, y, z + dz)).max().unwrap_or(0) };
			}
		}
	}
	build(field, &values, &[WATER_SLOT; SAMPLES], &[Shape::Soft; SLOTS], -0.5 * CELL, color)
}

fn cells(low: IVec3, high: IVec3) -> impl Iterator<Item = IVec3> {
	(low.x..=high.x).flat_map(move |x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| IVec3::new(x, y, z))))
}

/// What a chunk's own solid cells fill of a lamp's voxels, which are as large as the cells and lie on them, and the least corner of
/// the first in world studs. A cell fills its own by its occupancy, from the side where the ground goes on (own), and covers it as a
/// part of that size does (render::lightgrid `LocalFiller`): ground thinner than a voxel closes the whole of it across.
///
/// The faces between this chunk and the next one along an axis are drawn here. One that is solid as far as is seen from here may draw
/// nothing itself, and hold nothing back then, so its first layer is filled here too.
pub(super) fn filled(field: &Field) -> Option<(Vec3, Arc<Cells>)> {
	let occupancy = |cell: IVec3| f32::from(field.solid[at(cell + EDGE)]) / 256.0;
	let solid = |cell: IVec3| occupancy(cell) > 0.0;
	let next: [bool; 3] = std::array::from_fn(|axis| {
		let (mut low, mut high) = (IVec3::ZERO, IVec3::splat(CHUNK - 1));
		low[axis] = CHUNK;
		high[axis] = CHUNK + EDGE - 1;
		cells(low, high).all(solid)
	});
	let counts = |cell: &IVec3| {
		let mut past = (0..3).filter(|&axis| cell[axis] == CHUNK);
		solid(*cell) && past.next().is_none_or(|axis| next[axis] && past.next().is_none())
	};
	let all = || cells(IVec3::ZERO, IVec3::splat(CHUNK)).filter(counts);
	let (low, high) = (all().reduce(IVec3::min)?, all().reduce(IVec3::max)?);
	let share = |cell: IVec3| -> [u8; 3] {
		let own = occupancy(cell);
		// along each axis how much of the voxel it fills, and how much of the ground's thickness there, a voxel of it at most
		let [x, y, z] = [IVec3::X, IVec3::Y, IVec3::Z].map(|axis| match (solid(cell - axis), solid(cell + axis)) {
			(true, true) => (1.0, 1.0),
			(false, false) => (own, 1.0),
			(below, _) => {
				let on = if below { -axis } else { axis };
				let behind = if solid(cell + 2 * on) { 1.0 } else { occupancy(cell + on) };
				(own, own / (own + behind).min(1.0))
			}
		});
		[x.1 * y.0 * z.0, x.0 * y.1 * z.0, x.0 * y.0 * z.1].map(|share| (share * 255.0).round() as u8)
	};
	let count = high - low + 1;
	let shares: Vec<[u8; 3]> = cells(low, high).map(|cell| if counts(&cell) { share(cell) } else { [0; 3] }).collect();
	let hash = hash_of((count.to_array(), &shares));
	Some(((field.low + EDGE + low).as_vec3() * CELL, Arc::new(Cells { count, shares, hash })))
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
