//! The skies' filtered reflections the tests' renderers share. Each test draws with a fresh renderer, most of them the same few
//! skies, and filtering those again for every one took half of the suite's CPU time. A chain is found by the very texels it is
//! filtered from, so every sky is still filtered by the code a program runs, once.

use std::sync::{Arc, Mutex, PoisonError};

use super::SpecularChain;
use super::environment::CubeImage;

/// The chains kept, about 1 MB each: the last ones asked for.
const MOST: usize = 24;

/// The chain of `levels` levels filtered from `sky`, its alpha from `haze`: one kept, or `make`'s.
pub(super) fn chain(sky: &CubeImage, haze: Option<&CubeImage>, levels: u32, make: impl FnOnce() -> SpecularChain) -> SpecularChain {
	/// By what each was filtered from, the last asked for last
	static KEPT: Mutex<Vec<(blake3::Hash, Arc<SpecularChain>)>> = Mutex::new(Vec::new());
	let mut hash = blake3::Hasher::new();
	hash.update(&levels.to_le_bytes());
	for cube in [Some(sky), haze] {
		hash.update(&cube.map_or(0, |cube| cube.size).to_le_bytes());
		for face in cube.iter().flat_map(|cube| &cube.faces) {
			hash.update(bytemuck::cast_slice(face));
		}
	}
	let key = hash.finalize();
	let find = || {
		let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
		let index = kept.iter().position(|(from, _)| *from == key)?;
		let found = kept.remove(index);
		let chain = found.1.clone();
		kept.push(found);
		Some(chain)
	};
	if let Some(chain) = find() {
		return chain.as_ref().clone();
	}
	// (made with nothing held: it waits on rayon, whose worker may take on another renderer's sky meanwhile)
	let made = make();
	let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
	if !kept.iter().any(|(from, _)| *from == key) {
		kept.push((key, Arc::new(made.clone())));
	}
	if kept.len() > MOST {
		kept.remove(0);
	}
	made
}

/// A sky filtered again is the chain kept, bit for bit what filtering it gives, and another sky, haze or number of levels has one
/// of its own.
#[test]
fn a_sky_filtered_again_is_the_same_chain() {
	let cube = |seed: f32| CubeImage { size: 4, faces: std::array::from_fn(|face| (0..16).map(|index| glam::Vec3::new(seed, face as f32, index as f32) / 16.0).collect()) };
	let (sky, other, haze) = (cube(1.25), cube(1.250_000_1), cube(0.5));
	let made = std::cell::Cell::new(0);
	let ask = |sky: &CubeImage, haze: Option<&CubeImage>, levels: u32| {
		chain(sky, haze, levels, || {
			made.set(made.get() + 1);
			super::filtered_chain(sky, haze, levels)
		})
	};
	for (count, (sky, haze, levels)) in [(&sky, None, 3), (&other, None, 3), (&sky, Some(&haze), 3), (&sky, None, 2)].into_iter().enumerate() {
		let first = ask(sky, haze, levels);
		assert_eq!(made.get(), count + 1);
		assert!(ask(sky, haze, levels) == first && first == super::filtered_chain(sky, haze, levels));
		assert_eq!(made.get(), count + 1);
	}
}
