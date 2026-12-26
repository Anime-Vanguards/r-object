use glam::{IVec3, Vec3, Vec4};

use super::super::surface::{Field, Surface, ground};
use super::super::{Cell, DEFAULT_MATERIALS, SLOTS, Shape, Voxels, hash_of};
use super::*;

const GRASS: u8 = 2;
const SAND: u8 = 6;
const MUD: u8 = 12;

/// Bumpy ground 12 x 12 cells wide, each cell of one of `slots`
fn bumpy(slots: &[u8]) -> Surface {
	let mut voxels = Voxels::default();
	for x in 1..13 {
		for z in 1..13 {
			voxels.set(IVec3::new(x, 1, z), Cell { slot: slots[hash_of((x, z)) as usize % slots.len()], solid: 60 + (hash_of((z, x)) % 196) as u8, liquid: 0 });
		}
	}
	ground(&Field::of(&voxels, IVec3::ZERO), &[Shape::Soft; SLOTS])
}

fn dressed(slots: &[u8]) -> Vec<Option<Dress>> {
	(0..SLOTS as u8).map(|slot| slots.contains(&slot).then(|| Dress { base: 0, faces: std::array::from_fn(|_| (String::new(), 8.0)), tint: [slot; 3], level: 1.0, spread: [0.25; 3], height: f32::from(slot) / 255.0 })).collect()
}

/// What the shader reads of a triangle at a point (mesh.wgsl `terrain_corners`): each corner's random byte, face and kind
fn read(mesh: &Triangles, triangle: &[u32; 3], near: [f32; 3]) -> [[u32; 3]; 3] {
	let mut weights = [1.0, 0.0, 0.0];
	let mut codes = [0.0; 3];
	for (&vertex, near) in triangle.iter().zip(near) {
		let ([one, two], tangent) = mesh.corners[vertex as usize];
		weights = [weights[0] - near * (one + two), weights[1] + near * one, weights[2] + near * two];
		for corner in 0..3 {
			codes[corner] += near * tangent[corner];
		}
	}
	std::array::from_fn(|corner| {
		let code = (codes[corner] / weights[corner]).round() as u32;
		[code & 255, (code >> 8) % WAYS, (code >> 8) / WAYS]
	})
}

/// Anywhere on a triangle the shader finds the three vertices it is between, each once, and the vertices that one material's
/// triangles share are hardly drawn twice.
#[test]
fn a_pixel_knows_its_three_vertices() {
	let surface = bumpy(&[SAND]);
	let layers = layers(&surface.mesh, &surface.corners, &dressed(&[SAND]));
	let [layer] = &layers[..] else { panic!("{} layers of one material", layers.len()) };
	assert!(!layer.mesh.over && layer.mesh.indices.len() == surface.mesh.indices.len());
	assert!(layer.mesh.positions.len() * 4 < surface.mesh.positions.len() * 6, "{} vertices for {}", layer.mesh.positions.len(), surface.mesh.positions.len());
	for (triangle, from) in layer.mesh.indices.as_chunks::<3>().0.iter().zip(surface.mesh.indices.as_chunks::<3>().0) {
		let mut wanted = from.map(|vertex| surface.corners[vertex as usize]).map(|corner| [u32::from(corner.random), u32::from(corner.face), 0]);
		wanted.sort_unstable();
		for near in [[0.2, 0.3, 0.5], [0.9, 0.05, 0.05], [0.01, 0.98, 0.01]] {
			let heights: Vec3 = triangle.iter().zip(near).map(|(&vertex, near)| near * Vec4::from(layer.mesh.colors[vertex as usize].map(f32::from)).truncate()).sum();
			assert!((heights.element_sum() - f32::from(SAND)).abs() < 1e-4 && heights.min_element() > 0.0, "Sand's height by corner: {heights}");
			let mut found = read(&layer.mesh, triangle, near);
			found.sort_unstable();
			assert_eq!(found, wanted);
		}
	}
}

/// A triangle whose corners all have their map in one place says so: those of a material that doesn't move wherever they have one face,
/// those of one that does only where the random bytes are the same too.
#[test]
fn a_triangle_with_its_map_in_one_place_says_so() {
	let surface = bumpy(&[SAND]);
	for spread in [0.0, 0.25] {
		let mut dresses = dressed(&[SAND]);
		dresses[usize::from(SAND)].as_mut().unwrap().spread = [spread; 3];
		let layers = layers(&surface.mesh, &surface.corners, &dresses);
		let mut found = [0; 2];
		for (triangle, from) in layers[0].mesh.indices.as_chunks::<3>().0.iter().zip(surface.mesh.indices.as_chunks::<3>().0) {
			let places = from.map(|vertex| &surface.corners[vertex as usize]).map(|corner| (corner.face, if spread > 0.0 { corner.random } else { 0 }));
			let one = places == [places[0]; 3];
			found[usize::from(one)] += 1;
			assert_eq!(read(&layers[0].mesh, triangle, [0.3, 0.3, 0.4]).map(|[.., kind]| kind), [if one { ONE_PLACE } else { ALONE }; 3]);
		}
		assert!(found[0] > 0 && (spread > 0.0 || found[1] > 0), "{found:?} at {spread}");
	}
}

/// The maps of a material's sides move from vertex to vertex by a step of their own, not by its top's (studio-automation fl-terrain/r4c, balls
/// of Pavement and Sand).
#[test]
fn a_sides_maps_move_by_their_own_step() {
	for (material, steps) in [("Pavement", [0.0, 1.0 / 6.0]), ("Sand", [0.26365, 0.1])] {
		let surface = bumpy(&[SAND]);
		let mut dresses = dressed(&[SAND]);
		let dress = dresses[usize::from(SAND)].as_mut().unwrap();
		dress.faces[1].0 = "its side's".into();
		dress.spread = std::array::from_fn(|face| spread(material, face % 2));
		let layers = layers(&surface.mesh, &surface.corners, &dresses);
		for (look, step) in steps.into_iter().enumerate() {
			let of = layers.iter().filter(|layer| layer.shown == Some((SAND, look))).flat_map(|layer| &layer.mesh.corners).collect::<Vec<_>>();
			assert!(!of.is_empty() && of.iter().all(|(_, codes)| codes[3] == step), "{material}, look {look}");
		}
	}
}

/// Where materials meet, a triangle is drawn once for each of them: the first whole, the next ones over it, each told which corners
/// were drawn before it and which are to come. A slot without a look of its own lies under the others.
#[test]
fn materials_lie_over_each_other() {
	let slots = &[GRASS, SAND, MUD][..];
	for looks in [slots, &[GRASS, SAND]] {
		let surface = bumpy(slots);
		let layers = layers(&surface.mesh, &surface.corners, &dressed(looks));
		let shows = |corner: u32| Some(surface.corners[corner as usize].slot).filter(|slot| looks.contains(slot));
		let all = surface.mesh.indices.as_chunks::<3>().0;
		let count = |over: bool| layers.iter().filter(|layer| layer.mesh.over == over).map(|layer| layer.mesh.indices.len() / 3).sum::<usize>();
		let materials: Vec<usize> = all.iter().map(|triangle| BTreeSet::from(triangle.map(shows)).len()).collect();
		assert_eq!((count(false), count(true)), (all.len(), materials.iter().sum::<usize>() - all.len()));
		assert!(materials.contains(&3) && materials.contains(&1));
		for (index, layer) in layers.iter().enumerate() {
			assert!(index == 0 || layers[index - 1].mesh.over <= layer.mesh.over, "one over others is drawn after them");
			assert!(layer.mesh.over == (layer.rank > 0) && !layers[..index].iter().any(|other| (other.rank, other.shown) == (layer.rank, layer.shown)));
			let Some((slot, _)) = layer.shown else {
				assert!(!layer.mesh.over && layer.mesh.corners.is_empty());
				continue;
			};
			for triangle in layer.mesh.indices.as_chunks::<3>().0 {
				let kinds = read(&layer.mesh, triangle, [0.3, 0.3, 0.4]).map(|[.., kind]| kind);
				let several = kinds.contains(&1) || kinds.contains(&2);
				let own: Vec<u32> = kinds.into_iter().filter(|kind| !(1..=2).contains(kind)).collect();
				assert!(!own.is_empty(), "a triangle without {slot}");
				assert!(own.iter().all(|kind| (*kind == AMONG_OTHERS) == several), "{kinds:?}");
				assert_eq!(kinds.contains(&1), layer.mesh.over, "what lies under {slot}");
			}
		}
	}
	assert_eq!(DEFAULT_MATERIALS.map(|material| spread(material, 0)).iter().filter(|spread| **spread == 0.0).count(), DEFAULT_MATERIALS.len() - 15, "materials that move from vertex to vertex");
}
