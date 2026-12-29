// parity-page: doc-tests area=materials
//! The Materials guide lists these materials' maps only under Current Base
//! (https://create.roblox.com/docs/parts/materials#base-materials, creator-docs 998990ac).
//! The missing legacy rows alone would not tell us what an old place draws.
//! In Studio 0.751.630.7511057, switching packs changed none of their six samples by
//! more than 1/16 of a byte per channel, in both pairs in recorded_materials_tests:
//! 3d-surface/audit-materials-realistic-2022/2026-12-17-221624-d71e95 and
//! 3d-surface/audit-materials-realistic-pre-2022/2026-12-17-222338-095b5e,
//! 3d-surface/audit-materials-soft-2022/2026-12-17-221822-f95843 and
//! 3d-surface/audit-materials-soft-pre-2022/2026-12-17-222643-653a9f.
//! Here the maps are stand-ins so each map's contribution can be isolated.

use super::{
	Action, Document, Listed, MAPS_2022, MAPS_PRE_2022, MIDDLE, Pixel, Place, Varied, Vec3, alike, listed, painted, played, shows_maps_of, stand_in_color,
};

fn swatch(table: &[Listed], name: &str) -> Pixel {
	let index = table.iter().position(|(material, _)| *material == name).unwrap();
	let [r, g, b, _] = stand_in_color(index);
	painted([r, g, b])
}

#[track_caller]
fn keeps_its_maps(name: &str) {
	// Isolate colour, relief, gloss and (where listed) metal in the old pack.
	// The last draw has only this material's asset IDs available.
	shows_maps_of(&MAPS_2022, name, false, [1.0, 0.0]);

	// Change packs with both parts in view, then draw the restored document.
	// Brick must change in the same frame in which the upper part keeps its colour.
	let mut place = Place::new().serving("Use2022MaterialsXml", false);
	let size = Vec3::new(4.0, 1.8, 1.0);
	place.block(name, "", Vec3::Y, size, [255; 3], 0.0);
	place.block("Brick", "", -Vec3::Y, size, [255; 3], 0.0);
	let mut document = Document::new(place.dom);
	let switch = [Action {
		at: 1.0,
		target: "MaterialService".into(),
		set: [("Use2022Materials".to_owned(), serde_json::json!(true))].into(),
		..Default::default()
	}];
	let upper = swatch(&MAPS_2022, name);
	let old = swatch(&MAPS_PRE_2022, "Brick");
	let current = swatch(&MAPS_2022, "Brick");
	assert!(old.iter().zip(current).any(|(a, b)| (a - b).abs() > 20), "Brick's control colours overlap");
	let bench = listed(Varied::Color);
	let phases: [(&str, &[Action], Pixel); 3] = [("legacy", &[], old), ("current", &switch, current), ("restored", &[], old)];
	for (phase, actions, brick) in phases {
		let picture = bench.picture(&played(&mut document, actions, 1.5), 0.0);
		alike(&format!("{phase} {name}"), picture.at((MIDDLE.0, 14)), upper, 10);
		alike(&format!("{phase} Brick"), picture.at((MIDDLE.0, 34)), brick, 10);
	}
}

/// Material.Cardboard (pre-2022 materials). Current Base lists colour 14108651729, normal 14108654002 and roughness 14108654299.
#[test]
fn cardboard_keeps_its_maps_in_a_legacy_place() {
	keeps_its_maps("Cardboard");
}

/// Material.Carpet (pre-2022 materials). Current Base lists colour 14108662587, normal 14108663154 and roughness 14108663726.
#[test]
fn carpet_keeps_its_maps_in_a_legacy_place() {
	keeps_its_maps("Carpet");
}

/// Material.CeramicTiles (pre-2022 materials). Current Base lists colour 17429425079, normal 17429425915, metalness 17429426100 and roughness 17429426861.
#[test]
fn ceramic_tiles_keep_their_maps_in_a_legacy_place() {
	keeps_its_maps("CeramicTiles");
}

/// Material.ClayRoofTiles (pre-2022 materials). Current Base lists colour 18147681935, normal 18147683410 and roughness 18147684855.
#[test]
fn clay_roof_tiles_keep_their_maps_in_a_legacy_place() {
	keeps_its_maps("ClayRoofTiles");
}

/// Material.RoofShingles (pre-2022 materials). Current Base lists colour 119722544879522, normal 77534750680073 and roughness 129397260312247.
#[test]
fn roof_shingles_keep_their_maps_in_a_legacy_place() {
	keeps_its_maps("RoofShingles");
}

/// Material.Leather (pre-2022 materials). Current Base lists colour 14108670073, normal 14108670486 and roughness 14108670748.
#[test]
fn leather_keeps_its_maps_in_a_legacy_place() {
	keeps_its_maps("Leather");
}

/// Material.Plaster (pre-2022 materials). Current Base lists colour 14108671255, normal 14108671870 and roughness 14108672378.
#[test]
fn plaster_keeps_its_maps_in_a_legacy_place() {
	keeps_its_maps("Plaster");
}

/// Material.Rubber (pre-2022 materials). Current Base lists colour 14108673018, normal 14108674698, metalness 14108674894 and roughness 14108675142.
#[test]
fn rubber_keeps_its_maps_in_a_legacy_place() {
	keeps_its_maps("Rubber");
}
