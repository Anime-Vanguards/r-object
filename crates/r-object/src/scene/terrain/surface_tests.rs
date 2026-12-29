//! The surface against what a recording's rays met on Roblox's own (recorded_surface.txt, its head says what the lines are).

use std::collections::BTreeSet;

use super::*;

struct Recorded {
	voxels: Voxels,
	/// Where a ray met the surface, its normal there, and whether that was water
	rays: Vec<(Vec3, Vec3, bool)>,
}

fn slot_of(material: &str) -> u8 {
	DEFAULT_MATERIALS.iter().position(|name| *name == material).map_or(WATER_SLOT, |index| index as u8 + 2)
}

fn recorded(field: &str) -> Recorded {
	let text = include_str!("recorded_surface.txt");
	let mut read = Recorded { voxels: Voxels::default(), rays: Vec::new() };
	for line in text.lines().skip_while(|line| *line != format!("field {field}")).skip(1).take_while(|line| !line.starts_with("field")) {
		let words: Vec<&str> = line.split_whitespace().collect();
		let number = |index: usize| words[index].parse::<f32>().expect("a number");
		if words[0] == "cell" {
			let cell = Cell { slot: slot_of(words[4]), solid: (number(5) * 255.0 / 256.0).round() as u8, liquid: 0 };
			read.voxels.set(Vec3::new(number(1), number(2), number(3)).as_ivec3(), cell);
		} else {
			read.rays.push((Vec3::new(number(1), number(2), number(3)), Vec3::new(number(4), number(5), number(6)), words[7] == "Water"));
		}
	}
	read
}

fn shapes() -> [Shape; SLOTS] {
	std::array::from_fn(|slot| slot.checked_sub(2).and_then(|index| DEFAULT_MATERIALS.get(index)).map_or(Shape::Soft, |name| Shape::of(name)))
}

/// Every triangle of a surface over the chunks the voxels reach into
fn triangles(voxels: &Voxels, surface: impl Fn(&Field) -> Surface) -> Vec<[Vec3; 3]> {
	let mut all = Vec::new();
	for index in 0..27 {
		let chunk = IVec3::new(index / 9 - 1, index / 3 % 3 - 1, index % 3 - 1);
		let mesh = surface(&Field::of(voxels, chunk)).mesh;
		all.extend(mesh.indices.as_chunks::<3>().0.iter().map(|corners| corners.map(|vertex| Vec3::from(mesh.positions[vertex as usize]))));
	}
	all
}

/// Whether a triangle holds a point within `reach` studs and faces `normal`
fn holds([a, b, c]: [Vec3; 3], point: Vec3, normal: Vec3, reach: f32) -> bool {
	let up = (b - a).cross(c - a).normalize_or_zero();
	let inside = |from: Vec3, to: Vec3| (to - from).cross(point - from).dot(up) >= -reach * from.distance(to).max(1.0);
	up.dot(normal) > 0.9995 && (point - a).dot(up).abs() < reach && inside(a, b) && inside(b, c) && inside(c, a)
}

/// How many of the rays met Roblox's surface where ours is
fn met(field: &str) -> (usize, usize) {
	let Recorded { voxels, rays } = recorded(field);
	let ground = triangles(&voxels, |field| super::ground(field, &shapes()));
	let water = triangles(&voxels, |field| super::water(field, [0; 3]));
	let met = rays.iter().filter(|(point, normal, wet)| if *wet { &water } else { &ground }.iter().any(|&triangle| holds(triangle, *point, *normal, 0.02))).count();
	(met, rays.len())
}

/// 432 random cells of sixteen materials, any occupancy: soft ones, blocks and those that keep to steps, side by side
#[test]
fn mixed_materials_shape_the_surface_as_recorded() {
	assert_eq!(met("noise-a"), (260, 260));
}

/// Random cells of water and Sand, any occupancy: the water's surface goes on under the Sand beside it
#[test]
fn water_and_ground_lie_as_recorded() {
	assert_eq!(met("water-sand"), (200, 200));
}

/// Four cells of Snow filled 32 of 255, as FillBall leaves them (studio-automation not-emulated/terrain-small-ball). By its outline
/// the corners' vertices lie 12.1 out and 12.0 up from the cells' centres, in 256ths of a cell, the sides' 16.6 and 15.7 and the
/// middle's 32.4 up. The crossings' means are 10.7, 16 and 32: Roblox draws them in steps of 4.
#[test]
fn drawn_vertices_lie_on_64ths_of_a_cell() {
	let mut voxels = Voxels::default();
	for (x, z) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] {
		voxels.set(IVec3::new(x, 0, z), Cell { slot: slot_of("Snow"), solid: 32, liquid: 0 });
	}
	let drawn = triangles(&voxels, |field| super::ground(field, &shapes()).drawn());
	let mut places: Vec<[i32; 3]> = drawn.iter().flatten().map(|&at| ((at - Vec3::Y * 2.0) * 64.0).to_array().map(|along| along.abs().round() as i32)).collect();
	places.sort_unstable();
	places.dedup();
	assert_eq!(places, [[0, 16, 128 + 16], [0, 32, 0], [128 + 12, 12, 128 + 12], [128 + 16, 16, 0]]);
}

/// The same bumpy field on either side of zero is drawn the same: a half of a 64th goes up in both (studio-automation fl-terrain/r1: the
/// outline of its Sand field, all at positive places, is 0.23 px off with the halves up, 0.31 with them down)
#[test]
fn a_drawn_surface_is_the_same_wherever_it_lies() {
	let places = |shift: i32| {
		let mut voxels = Voxels::default();
		for x in 0..12 {
			for z in 0..12 {
				let cell = Cell { slot: slot_of("Sand"), solid: 60 + (hash_of((x, z)) % 196) as u8, liquid: 0 };
				voxels.set(IVec3::new(x, 0, z) + shift, cell);
			}
		}
		let drawn = triangles(&voxels, |field| super::ground(field, &shapes()).drawn());
		let origin = IVec3::splat(shift).as_vec3() * CELL;
		// (sixteenths of a stud)
		let mut places: Vec<[i32; 3]> = drawn.iter().flatten().map(|&at| ((at - origin) * 16.0).to_array().map(|along| along.round() as i32)).collect();
		places.sort_unstable();
		places.dedup();
		places
	};
	let (above, below) = (places(0), places(-14));
	assert!(above.len() > 200, "{} vertices", above.len());
	assert_eq!(above, below);
}

/// An occupancy a script writes in steps of 1/255 is kept in steps of 1/256 (studio-automation fl-terrain/g6: 77 of 255 as 77, 128 as 129)
#[test]
fn occupancies_keep_to_steps_of_a_256th() {
	assert_eq!([0, 1, 77, 127, 128, 255].map(steps), [0, 1, 77, 127, 129, 256]);
}

/// The two rules that name a vertex's material and a quad's diagonal, on cases of each (studio-automation fl-terrain/g8, and g6 for a quad
/// of three materials whose second and fourth corner share one: all 17 in its three fields join the first and the third)
#[test]
fn one_material_leads_a_vertex() {
	let (sand, planks) = ((6, 77), (7, 77));
	assert_eq!(leading(&[planks, planks, sand]), Some(7));
	assert_eq!(leading(&[planks, sand, planks]), Some(6), "1 + 1 tie, the lower slot stays, and ties the last");
	assert_eq!(leading(&[sand, planks, planks, planks]), Some(7));
	assert_eq!(leading(&[sand, sand, planks, planks, planks]), Some(6));
	assert_eq!(leading(&[(6, 56), (6, 56), (6, 56), (7, 220)]), Some(7), "the fuller one, not the more frequent");
	assert_eq!(leading(&[]), None);
	let one_three = [[0, 1, 3], [1, 2, 3]];
	assert_eq!(split([6; 4]), one_three);
	assert_eq!(split([6, 7, 7, 7]), one_three);
	assert_eq!(split([7, 7, 6, 7]), one_three);
	for of in [[6, 7, 8, 7], [7, 6, 7, 6], [6, 7, 6, 8], [6, 7, 8, 9]] {
		assert_eq!(split(of), [[0, 1, 2], [0, 2, 3]], "{of:?}");
	}
}

/// Which way a normal's corner lies: on both sides of each limit the nearest corners recorded (studio-automation fl-terrain/r4c, a ball and a bumpy
/// field of Pavement), and all eighteen ways.
#[test]
fn a_normal_tells_how_its_corner_lies_as_recorded() {
	let at = |up: f32, degrees: f32| {
		let (sin, cos) = degrees.to_radians().sin_cos();
		faced(3.0 * Vec3::new((1.0 - up * up).sqrt() * cos, up, (1.0 - up * up).sqrt() * sin))
	};
	for (up, face) in [(1.0, 1), (0.9001, 1), (0.8997, 6), (0.4001, 6), (0.397, 0), (-0.597, 0), (-0.605, 10), (-0.799, 10), (-0.812, 4), (-1.0, 4)] {
		assert_eq!(at(up, 0.0), face, "{up} up");
	}
	for (degrees, face) in [(0.0, 0), (26.17, 0), (26.57, 14), (45.0, 14), (63.43, 14), (63.83, 2), (90.0, 2), (135.0, 15), (180.0, 3), (225.0, 16), (270.0, 5), (315.0, 17)] {
		assert_eq!(at(0.05, degrees), face, "{degrees} degrees round from +X to +Z");
	}
	assert_eq!(faced(Vec3::new(-10.0, -7.0, 5.0)), 15, "half as far exactly");
	for (up, first) in [(0.6, 6), (-0.7, 10)] {
		assert_eq!([0.0, 90.0, 180.0, 270.0].map(|degrees| at(up, degrees)), [first, first + 1, first + 2, first + 3]);
	}
	// (as far along both: the ball's and the field's own corners)
	for (normal, face) in [([-0.57, 0.592, 0.57], 7), ([0.485, 0.728, 0.485], 7), ([-0.476, 0.74, -0.476], 9)] {
		assert_eq!(faced(Vec3::from(normal)), face, "{normal:?}");
	}
}

/// The way each corner of a block lays its map. studio-automation, the scene board's blocks of one layer of cells: Pavement's bevel takes
/// the top's map at its upper corners and one along the bevel at its lower ones, its wall the wall's at the foot; each face of
/// WoodPlanks takes its own to the edge.
#[test]
fn a_blocks_corners_lay_their_maps_as_recorded() {
	let faces = |material: &str| {
		let mut voxels = Voxels::default();
		for x in 4..10 {
			for z in 4..10 {
				voxels.set(IVec3::new(x, 4, z), Cell { slot: slot_of(material), solid: 255, liquid: 0 });
			}
		}
		let surface = ground(&Field::of(&voxels, IVec3::ZERO), &shapes());
		let mut found = BTreeSet::new();
		for (position, corner) in surface.mesh.positions.iter().zip(&surface.corners) {
			// (away from the block's own corners)
			if (24.0..=32.0).contains(&position[0]) && position[2] > 28.0 {
				found.insert(((position[1] * 100.0).round() as i32, (position[2] * 100.0).round() as i32, corner.face));
			}
		}
		found
	};
	let pavement = faces("Pavement");
	let at = |out: i32, up: bool| pavement.iter().filter(|(y, z, _)| *z == out && (*y > 1800) == up).map(|(.., face)| *face).collect::<BTreeSet<u8>>();
	let (out, brow) = (pavement.iter().map(|(_, z, _)| *z).max().unwrap(), pavement.iter().filter(|(y, ..)| *y == pavement.last().unwrap().0).map(|(_, z, _)| *z).max().unwrap());
	assert_eq!(at(brow, true), BTreeSet::from([1]), "the bevel's upper corners, {pavement:?}");
	assert_eq!(at(out, true), BTreeSet::from([7]), "its lower ones, {pavement:?}");
	assert_eq!(at(out, false), BTreeSet::from([2]), "the wall's foot, {pavement:?}");
	let planks = faces("WoodPlanks").iter().map(|(.., face)| *face).collect::<BTreeSet<u8>>();
	assert_eq!(planks, BTreeSet::from([1, 2, 4]));
}

/// The seven materials whose bumpy field shows level triangles, and in a mix each corner of a triangle by its own vertex's material
/// (studio-automation fl-terrain/r1)
#[test]
fn flat_and_smooth_corners_as_recorded() {
	let flat: Vec<&str> = DEFAULT_MATERIALS.into_iter().filter(|name| Shape::of(name).hard()).collect();
	assert_eq!(flat, ["Concrete", "Brick", "WoodPlanks", "Rock", "Basalt", "Cobblestone", "Pavement"]);
	let (sand, planks) = (slot_of("Sand"), slot_of("WoodPlanks"));
	let mut voxels = Voxels::default();
	for x in 0..12 {
		for z in 0..12 {
			voxels.set(IVec3::new(x, 0, z), Cell { slot: if x < 6 { sand } else { planks }, solid: 60 + (hash_of((x, z)) % 196) as u8, liquid: 0 });
		}
	}
	let mesh = super::ground(&Field::of(&voxels, IVec3::ZERO), &shapes()).mesh;
	let (mut own, mut shared) = (0, 0);
	for corners in mesh.indices.as_chunks::<3>().0 {
		let [a, b, c] = corners.map(|index| Vec3::from(mesh.positions[index as usize]));
		let face = (b - a).cross(c - a).normalize();
		for &index in corners {
			let (at, normal) = (Vec3::from(mesh.positions[index as usize]), Vec3::from(mesh.normals[index as usize]));
			// a cube of planks alone keeps its vertex in the middle and takes the triangle's own normal
			if at.x > 26.0 {
				assert!(normal.abs_diff_eq(face, 1e-4), "{at}: {normal}, not {face}");
				own += 1;
			} else if at.x < 22.0 {
				shared += usize::from(!normal.abs_diff_eq(face, 1e-2));
			}
		}
	}
	assert!(own > 100 && shared > 100, "{own} flat, {shared} smooth");
}

/// What the chunk at `chunk` fills of the voxel at a world cell, in 255ths, where blocks of cells are this full of 255
fn filling(blocks: &[(IVec3, IVec3, u8)], chunk: IVec3) -> impl Fn(IVec3) -> [u8; 3] + use<> {
	let mut voxels = Voxels::default();
	for &(low, high, solid) in blocks {
		for cell in super::cells(low, high) {
			voxels.set(cell, Cell { slot: slot_of("Rock"), solid, liquid: 0 });
		}
	}
	let kept = filled(&Field::of(&voxels, chunk));
	move |cell| {
		let Some((low, cells)) = &kept else { return [0; 3] };
		cells.share(cell - (*low / CELL).round().as_ivec3()).map_or([0; 3], |share| share.map(|share| (share * 255.0).round() as u8))
	}
}

/// Cells fill their own voxels of a lamp's light grid as much as they are full, and none of the air beside them.
#[test]
fn cells_fill_their_own_voxels() {
	let at = IVec3::new;
	let two = filling(&[(at(1, 2, 3), at(2, 3, 5), 255), (at(8, 2, 3), at(8, 3, 5), 255)], IVec3::ZERO);
	for cell in super::cells(IVec3::ZERO, IVec3::splat(CHUNK - 1)) {
		let inside = (1..=2).contains(&cell.x) || cell.x == 8;
		let inside = inside && (2..=3).contains(&cell.y) && (3..=5).contains(&cell.z);
		assert_eq!(two(cell), [if inside { 255 } else { 0 }; 3], "{cell}");
	}
	// ground past the chunk on all sides, its top layer 127 of 256 full: that covers half of each side of its voxels, and half of the
	// ground's thickness there. Alone in the air such a layer closes what is above it from what is below.
	let layers = |low: i32, high: i32, solid: u8| (at(-1, low, -1), at(CHUNK, high, CHUNK), solid);
	let ground = filling(&[layers(-1, 1, 255), layers(2, 2, 127)], IVec3::ZERO);
	assert_eq!([0, 1, 2, 3].map(|y| ground(at(5, y, 5))), [[255; 3], [255; 3], [127; 3], [0; 3]]);
	assert_eq!(filling(&[layers(4, 4, 127)], IVec3::ZERO)(at(5, 4, 5)), [127, 255, 127]);
}

/// However rough a cave's floor and roof are, the air between them stays open.
#[test]
fn a_rough_cave_stays_open() {
	let mut blocks = Vec::new();
	let mut air = Vec::new();
	for x in 0..CHUNK {
		for z in 0..CHUNK {
			let [floor, roof] = [(x, z), (z, x + CHUNK)].map(|column| 2 + (hash_of(column) % 3) as i32);
			blocks.push((IVec3::new(x, 0, z), IVec3::new(x, floor - 1, z), 100 + (hash_of((x, z, 1)) % 156) as u8));
			blocks.push((IVec3::new(x, CHUNK - roof, z), IVec3::new(x, CHUNK - 1, z), 100 + (hash_of((x, z, 2)) % 156) as u8));
			air.extend((floor..CHUNK - roof).map(|y| IVec3::new(x, y, z)));
		}
	}
	let cave = filling(&blocks, IVec3::ZERO);
	assert!(air.len() > 2000 && air.iter().all(|&cell| cave(cell) == [0; 3]));
	assert!(blocks.iter().all(|&(low, high, _)| super::cells(low, high).all(|cell| cave(cell).iter().all(|&share| share > 0))));
}

/// A block whose first chunk is solid throughout: that chunk draws none of its faces on the low sides, so the chunks that do fill
/// the layer behind them.
#[test]
fn a_solid_chunk_is_filled_from_beside_it() {
	let block = [(IVec3::ZERO, IVec3::splat(2 * CHUNK - 1), 255)];
	for axis in [IVec3::X, IVec3::Y, IVec3::Z] {
		let beside = filling(&block, -axis);
		for cell in super::cells(IVec3::ZERO, IVec3::splat(CHUNK - 1)) {
			assert_eq!(beside(cell), [if cell.dot(axis) == 0 { 255 } else { 0 }; 3], "{cell} from {axis}");
		}
	}
	// one that has air in it draws faces of its own, and fills its own cells
	let beside = filling(&[(IVec3::ZERO, IVec3::new(CHUNK - 1, 3, CHUNK - 1), 255)], -IVec3::X);
	assert_eq!(beside(IVec3::new(0, 1, 5)), [0; 3]);
}

/// Two chunks that meet have the same vertices and normals along the seam
#[test]
fn chunks_meet_without_a_seam() {
	let mut voxels = Voxels::default();
	for x in 10..22 {
		for z in 0..12 {
			voxels.set(IVec3::new(x, 0, z), Cell { slot: 2 + (hash_of((x, z)) % 21) as u8, solid: 60 + (hash_of((z, x)) % 196) as u8, liquid: 0 });
		}
	}
	let read = |chunk: IVec3| -> Vec<([f32; 3], [f32; 3])> {
		let mesh = super::ground(&Field::of(&voxels, chunk), &[Shape::Soft; SLOTS]).mesh;
		mesh.positions.into_iter().zip(mesh.normals).collect()
	};
	let (left, right) = (read(IVec3::ZERO), read(IVec3::X));
	let shared: Vec<_> = left.iter().filter_map(|(at, normal)| right.iter().find(|(other, _)| other == at).map(|(_, other)| (normal, other))).collect();
	assert!(shared.len() > 10, "{}", shared.len());
	assert!(shared.iter().all(|(one, other)| Vec3::from(**one).abs_diff_eq(Vec3::from(**other), 1e-5)));
}
