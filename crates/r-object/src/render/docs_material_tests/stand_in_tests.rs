//! Offline fixture checks, independent of the GPU and of the documented material cases.

use std::collections::HashMap;
use std::sync::Arc;

use super::{FixtureState, StandIns, Varied, cached_file, dds, flat, listed_colors};

#[test]
fn the_changed_maps_over_the_plain_ones_give_the_whole_set() {
	let plain: HashMap<_, _> = listed_colors(Varied::Nothing, false).into_iter().collect();
	for varied in [Varied::Color, Varied::Normal, Varied::Metalness, Varied::Roughness] {
		let mut together = plain.clone();
		let changed = listed_colors(varied, true);
		assert!(!changed.is_empty() && changed.len() < plain.len());
		for (id, color) in changed {
			assert_ne!(plain[id], color, "{id} was written twice");
			together.insert(id, color);
		}
		assert_eq!(together, listed_colors(varied, false).into_iter().collect::<HashMap<_, _>>());
	}
	// Ice shares Foil's ColorMap, which Foil also lists as Metalness.
	assert_eq!(plain["7546644642"], [150, 150, 150, 255]);
	assert!(listed_colors(Varied::Color, true).contains(&("7546644642", [180, 120, 60, 255])));
	assert!(!listed_colors(Varied::Metalness, true).iter().any(|&(id, _)| id == "7546644642"));
	// CrackedLava's roughness keeps the plain set below the glow threshold.
	assert_eq!(plain["9438509046"], [120, 120, 120, 255]);
	assert!(listed_colors(Varied::Roughness, true).contains(&("9438509046", [40, 40, 40, 255])));
}

#[test]
fn a_reader_keeps_the_plain_files_alive_and_prefers_its_own() {
	let plain = Arc::new(StandIns { state: FixtureState::new("plain"), plain: None });
	let varied = Arc::new(StandIns::borrowing(plain.clone()));
	let original = plain.state.path().to_owned();
	let own = varied.state.path().to_owned();
	let sky = "rbxassetid://7000000";
	let map = "rbxassetid://9930003046";
	let dark = dds(16, &flat([0, 0, 0, 255]));
	let light = dds(16, &flat([255; 4]));
	std::fs::write(cached_file(&original, sky, "bin"), &dark).unwrap();
	std::fs::write(cached_file(&original, map, "bin"), &dark).unwrap();
	std::fs::write(cached_file(&own, map, "bin"), &light).unwrap();

	let shared = Arc::downgrade(&varied);
	let reader = shared.upgrade().unwrap();
	drop(varied);
	drop(plain);
	let assets = reader.assets();
	assert!(assets.config().offline && assets.config().store.is_none());
	assert_eq!(assets.config().studio_content.as_ref(), Some(&own.join("content")));
	assert_eq!(assets.config().shared.as_slice(), std::slice::from_ref(&original));
	for (uri, expected) in [(map, light), (sky, dark)] {
		let fetched = assets.fetch(uri).unwrap();
		assert_eq!(fetched.source, r_object_assets::Source::DiskCache);
		assert_eq!(fetched.bytes, expected);
	}
	assert!(assets.fetch("rbxassetid://7000001").is_err());
	drop(assets);
	drop(reader);
	assert!(shared.upgrade().is_none());
	assert!(!own.try_exists().unwrap() && !original.try_exists().unwrap());
}
