//! A binary place cut down to what it lends another scene: its look.
//!
//! A place's Lighting, MaterialService, cameras and Clouds are a few hundred instances among a hundred
//! thousand, and a parser builds all of them. The chunks of a binary file are per class, so those of the
//! classes the settings don't use can be left out, and an instance `PRNT` doesn't list is one a parser
//! leaves out of its tree.

use std::collections::{HashMap, HashSet};

use crate::scene::{Chunk, HEADER_LEN, Reader, chunks, data, read_inst, read_interleaved, write_chunk, write_interleaved};

/// The parent of an instance at the file's root.
const NO_PARENT: i32 = -1;
/// The type byte of a property that refers to instances.
const TYPE_REFERENT: u8 = 0x13;

/// `count` referents: byte-interleaved, zigzagged, each the difference to the one before.
fn read_referents(reader: &mut Reader, count: usize) -> Option<Vec<i32>> {
	let bytes = reader.take(count.checked_mul(4)?, "a referent column").ok()?;
	let mut last = 0i32;
	let next = |value: u32| {
		last = last.wrapping_add((value >> 1) as i32 ^ -((value & 1) as i32));
		last
	};
	Some(read_interleaved(bytes, count).into_iter().map(next).collect())
}

fn write_referents(out: &mut Vec<u8>, referents: impl Iterator<Item = i32>) {
	let mut last = 0i32;
	let step = |referent: i32| {
		let step = referent.wrapping_sub(last);
		last = referent;
		((step << 1) ^ (step >> 31)) as u32
	};
	write_interleaved(out, &referents.map(step).collect::<Vec<u32>>());
}

/// The instances of a scene, each under its parent.
#[derive(Default)]
struct Tree {
	/// The names of the classes, by their ids in the file.
	classes: HashMap<u32, String>,
	/// Each instance's class.
	class_of: HashMap<i32, u32>,
	/// Every instance `PRNT` lists and its parent, in the file's order.
	listed: Vec<(i32, i32)>,
	/// `listed`'s indices ordered by parent, the file's order kept among siblings.
	by_parent: Vec<u32>,
}

impl Tree {
	/// `None` for a scene whose instances a parser would refuse, or that lists them another way.
	fn read(scene: &[u8], list: &[Chunk], max_chunk: usize) -> Option<Self> {
		let mut tree = Self::default();
		let (mut scratch, mut parents_read) = (Vec::new(), false);
		for chunk in list {
			match &chunk.name {
				b"INST" if !parents_read => {
					let payload = data(scene, chunk, &mut scratch, max_chunk).ok()?;
					let mut instances = Reader::new(payload);
					let (id, class) = read_inst(payload).ok()?;
					// (before the referents: the id, the name, the object format and the count)
					instances.u32("an INST chunk").ok()?;
					instances.sized("an INST chunk").ok()?;
					instances.take(5, "an INST chunk").ok()?;
					for referent in read_referents(&mut instances, class.count)? {
						if tree.class_of.insert(referent, id).is_some() {
							return None;
						}
					}
					if tree.classes.insert(id, class.name).is_some() {
						return None;
					}
				}
				b"PRNT" if !parents_read => {
					parents_read = true;
					let mut parents = Reader::new(data(scene, chunk, &mut scratch, max_chunk).ok()?);
					if parents.u8("a PRNT chunk").ok()? != 0 {
						return None;
					}
					let count = parents.u32("a PRNT chunk").ok()? as usize;
					let children = read_referents(&mut parents, count)?;
					tree.listed = children.into_iter().zip(read_referents(&mut parents, count)?).collect();
				}
				b"INST" | b"PRNT" => return None,
				_ => {}
			}
		}
		let mut seen = HashSet::with_capacity(tree.listed.len());
		let known = |referent: &i32| tree.class_of.contains_key(referent);
		if !tree.listed.iter().all(|(child, parent)| known(child) && seen.insert(*child) && (*parent == NO_PARENT || known(parent))) {
			return None;
		}
		tree.by_parent = (0..tree.listed.len() as u32).collect();
		tree.by_parent.sort_by_key(|&index| tree.listed[index as usize].1);
		Some(tree)
	}

	fn class(&self, referent: i32) -> &str {
		self.class_of.get(&referent).and_then(|id| self.classes.get(id)).map_or("", String::as_str)
	}

	fn children(&self, parent: i32) -> impl Iterator<Item = i32> + '_ {
		let from = self.by_parent.partition_point(|&index| self.listed[index as usize].1 < parent);
		self.by_parent[from..].iter().map(|&index| self.listed[index as usize]).take_while(move |listed| listed.1 == parent).map(|(child, _)| child)
	}

	/// The place's look: its Lighting and MaterialService with all they hold, and of its Workspace the
	/// Terrain's Clouds and the cameras, with the `current` ones wherever they stand.
	fn settings(&self, current: &[i32]) -> HashSet<i32> {
		let mut wanted = HashSet::new();
		// (instances wanted with all they hold)
		let mut whole = Vec::new();
		for service in self.children(NO_PARENT) {
			match self.class(service) {
				"Lighting" | "MaterialService" => whole.push(service),
				"Workspace" => {
					wanted.insert(service);
					for child in self.children(service) {
						match self.class(child) {
							"Camera" => whole.push(child),
							"Terrain" => {
								wanted.insert(child);
								whole.extend(self.children(child).filter(|&below| self.class(below) == "Clouds"));
							}
							_ => {}
						}
					}
				}
				_ => {}
			}
		}
		if current.iter().any(|&camera| self.class(camera) == "Camera") {
			let parents: HashMap<i32, i32> = self.listed.iter().copied().collect();
			for &camera in current.iter().filter(|&&camera| self.class(camera) == "Camera") {
				let (mut above, mut path) = (parents.get(&camera).copied(), Vec::new());
				while let Some(referent) = above.filter(|&referent| referent != NO_PARENT && path.len() <= parents.len()) {
					path.push(referent);
					above = parents.get(&referent).copied();
				}
				// (one that hangs from nothing is not in the place)
				if above == Some(NO_PARENT) {
					wanted.extend(path);
					whole.push(camera);
				}
			}
		}
		// (a camera's own path may already hold what stands under it)
		let mut taken = HashSet::new();
		while let Some(referent) = whole.pop() {
			if taken.insert(referent) {
				whole.extend(self.children(referent));
			}
		}
		wanted.extend(taken);
		wanted
	}
}

/// See [`super::place_settings`].
pub(crate) fn place_settings(scene: &[u8], max_chunk: usize) -> Option<Vec<u8>> {
	let (list, end) = chunks(scene).ok()?;
	let tree = Tree::read(scene, &list, max_chunk)?;
	// (a model's variants may stand anywhere in it)
	if !tree.children(NO_PARENT).any(|service| tree.class(service) == "Workspace") {
		return None;
	}
	let mut scratch = Vec::new();
	// the class of each PROP chunk, and what a Workspace names as its CurrentCamera
	let (mut owners, mut current) = (HashMap::new(), Vec::new());
	for (index, chunk) in list.iter().enumerate().filter(|(_, chunk)| &chunk.name == b"PROP") {
		let mut property = Reader::new(data(scene, chunk, &mut scratch, max_chunk).ok()?);
		let class = property.u32("a PROP chunk").ok()?;
		// (a parser refuses a class it has not met)
		let name = tree.classes.get(&class)?;
		owners.insert(index, class);
		if name == "Workspace" && property.sized("a property's name").ok()? == b"CurrentCamera" {
			if property.u8("a property's type").ok()? != TYPE_REFERENT {
				return None;
			}
			current.extend(read_referents(&mut property, tree.class_of.values().filter(|&&of| of == class).count())?);
		}
	}
	let wanted = tree.settings(&current);
	let kept: HashSet<u32> = wanted.iter().filter_map(|referent| tree.class_of.get(referent).copied()).collect();
	let instances = tree.class_of.values().filter(|class| kept.contains(class)).count();

	let mut out = scene[..HEADER_LEN].to_vec();
	out[16..20].copy_from_slice(&(kept.len() as u32).to_le_bytes());
	out[20..24].copy_from_slice(&(instances as u32).to_le_bytes());
	for (index, chunk) in list.iter().enumerate() {
		let keep = match &chunk.name {
			b"INST" => kept.contains(&read_inst(data(scene, chunk, &mut scratch, max_chunk).ok()?).ok()?.0),
			b"PROP" => owners.get(&index).is_some_and(|class| kept.contains(class)),
			b"PRNT" => {
				let listed: Vec<(i32, i32)> = tree.listed.iter().copied().filter(|(child, _)| wanted.contains(child)).collect();
				let mut payload = vec![0];
				payload.extend_from_slice(&(listed.len() as u32).to_le_bytes());
				write_referents(&mut payload, listed.iter().map(|listed| listed.0));
				write_referents(&mut payload, listed.iter().map(|listed| listed.1));
				write_chunk(&mut out, b"PRNT", &payload).ok()?;
				false
			}
			_ => true,
		};
		if keep {
			out.extend_from_slice(&scene[chunk.whole.clone()]);
		}
	}
	out.extend_from_slice(&scene[end..]);
	Some(out)
}
