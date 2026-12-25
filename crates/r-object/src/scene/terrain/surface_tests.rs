//! The surface against what a recording's rays met on Roblox's own (recorded_surface.txt, its head says what the lines are).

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

/// An occupancy a script writes in steps of 1/255 is kept in steps of 1/256 (studio-automation fl-terrain/g6: 77 of 255 as 77, 128 as 129)
#[test]
fn occupancies_keep_to_steps_of_a_256th() {
	assert_eq!([0, 1, 77, 127, 128, 255].map(steps), [0, 1, 77, 127, 129, 256]);
}

/// The two rules that name a vertex's material and a quad's diagonal, on cases of each (studio-automation fl-terrain/g8)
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
	assert_eq!(split([6, 7, 8, 7]), one_three);
	for of in [[7, 6, 7, 6], [6, 7, 6, 8], [6, 7, 8, 9]] {
		assert_eq!(split(of), [[0, 1, 2], [0, 2, 3]], "{of:?}");
	}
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

/// Full cells fill their own voxels of a lamp's light grid to the sides, others as much of them as they are full, and pieces apart stay
/// apart until there are too many of them.
#[test]
fn cells_fill_their_own_voxels() {
	let boxes = |blocks: &[(IVec3, IVec3, u8)]| {
		let mut voxels = Voxels::default();
		for &(low, high, solid) in blocks {
			for cell in super::cells(low, high) {
				voxels.set(cell, Cell { slot: slot_of("Rock"), solid, liquid: 0 });
			}
		}
		filled(&Field::of(&voxels, IVec3::ZERO))
	};
	let block = (IVec3::new(1, 2, 3), IVec3::new(2, 3, 5), 255);
	let filling = (Vec3::new(4.0, 8.0, 12.0), Vec3::new(12.0, 16.0, 24.0));
	assert_eq!(boxes(&[block]), [filling]);
	let apart = (IVec3::new(8, 2, 3), IVec3::new(8, 3, 5), 255);
	assert_eq!(boxes(&[block, apart]), [filling, (Vec3::new(32.0, 8.0, 12.0), Vec3::new(36.0, 16.0, 24.0))]);
	// ground of full cells and a layer half as full on it, past the chunk on all sides
	let layer = |y: i32| (IVec3::new(-1, y, -1), IVec3::new(CHUNK, y, CHUNK));
	let side = CHUNK as f32 * CELL;
	let half = 127.0 / 256.0 * CELL;
	let ground = [(layer(-1).0, layer(1).1, 255), (layer(2).0, layer(2).1, 127)];
	assert_eq!(boxes(&ground), [(Vec3::ZERO, Vec3::new(side, 8.0, side)), (Vec3::new(0.0, 8.0, 0.0), Vec3::new(side, 8.0 + half, side))]);
	// alone in the air it lies in its cells' middle
	let alone = (layer(0).0, layer(0).1, 127);
	assert_eq!(boxes(&[alone]), [(Vec3::new(0.0, 2.0 - half / 2.0, 0.0), Vec3::new(side, 2.0 + half / 2.0, side))]);
	let scattered: Vec<_> = (0..17).map(|index| IVec3::new(index % 5 * 2, 0, index / 5 * 2)).map(|cell| (cell, cell, 255)).collect();
	assert_eq!(boxes(&scattered[..16]).len(), 16);
	assert_eq!(boxes(&scattered), [(Vec3::ZERO, Vec3::new(36.0, 4.0, 28.0))]);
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
