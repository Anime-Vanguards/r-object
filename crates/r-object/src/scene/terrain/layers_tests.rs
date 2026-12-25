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
	(0..SLOTS as u8).map(|slot| slots.contains(&slot).then(|| Dress { base: 0, faces: std::array::from_fn(|_| (String::new(), 8.0)), tint: [slot; 3], level: 1.0, spread: 0.25, height: f32::from(slot) / 255.0 })).collect()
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
		[code & 255, (code >> 8) & 7, code >> 11]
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
				assert!(kinds.contains(&0), "a triangle without {slot}");
				assert_eq!(kinds.contains(&1), layer.mesh.over, "what lies under {slot}");
				let mixed = triangle.map(|vertex| layer.mesh.corners[vertex as usize].1[3] > 1.5);
				assert_eq!(mixed, [kinds != [0; 3]; 3]);
			}
		}
	}
	assert_eq!(DEFAULT_MATERIALS.map(spread).iter().filter(|spread| **spread == 0.0).count(), DEFAULT_MATERIALS.len() - 10, "materials that move from vertex to vertex");
}
