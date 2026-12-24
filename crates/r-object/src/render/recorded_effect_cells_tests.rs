// parity-page: doc-tests area=effects
//! Fires, smoke, sparkles and explosions whose particles are new in every picture, against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers
//! made with our own automation tool (studio-automation): one test per recorded case, by what many pictures have in common
//! (recorded_cells.rs says how). The boxes were fixed before the first recording. Written by a script: change r-object, not a number.

use super::recorded_cells::{Drawn, draws};
use super::recorded_scenes::Shot;
use crate::scene::playback::{Action, Emit, Playback};

/// The scene's script again: the explosion goes off on the left and its Position is set to the right three frames later; the picture is of the ninth.
fn moved() -> Playback {
	let target = || "Workspace.StudioHarnessScene.Explosion".to_owned();
	let there = Action { at: 3.0 / 60.0, target: target(), set: std::collections::BTreeMap::from([("Position".to_owned(), serde_json::json!([6.0, 4.0, 0.0]))]), ..Default::default() };
	Playback { time: 9.0 / 60.0, actions: vec![Action { target: target(), emit: Some(Emit::Count(1)), ..Default::default() }, there], ..Default::default() }
}

const fn fire_size_10_shot(draw: u64) -> Shot {
	Shot::installed("doc-fire-size-10", [0.0, 9.0, 26.0], [0.0, 6.0, 0.0], 50.0).with_draw(draw)
}

static FIRE_SIZE_10: Drawn = Drawn::new(draws!(fire_size_10_shot), &["Fire.Size 10"]);

const fn smoke_defaults_shot(draw: u64) -> Shot {
	Shot::installed("doc-smoke-defaults", [0.0, 9.0, 26.0], [0.0, 6.0, 0.0], 50.0).with_draw(draw)
}

static SMOKE_DEFAULTS: Drawn = Drawn::new(draws!(smoke_defaults_shot), &["Smoke at defaults"]);

const fn smoke_size_5_shot(draw: u64) -> Shot {
	Shot::installed("doc-smoke-size-5", [0.0, 12.0, 40.0], [0.0, 9.0, 0.0], 50.0).with_draw(draw)
}

static SMOKE_SIZE_5: Drawn = Drawn::new(draws!(smoke_size_5_shot), &["Smoke.Size 5"]);

const fn sparkles_red_shot(draw: u64) -> Shot {
	Shot::installed("doc-sparkles-red", [0.0, 6.0, 16.0], [0.0, 3.0, 0.0], 50.0).with_draw(draw)
}

static SPARKLES_RED: Drawn = Drawn::new(draws!(sparkles_red_shot), &["Sparkles.SparkleColor red"]);

const fn explosion_moved_shot(draw: u64) -> Shot {
	Shot::installed("doc-explosion-moved", [0.0, 9.0, 26.0], [0.0, 4.0, 0.0], 50.0).with_playback(moved).with_draw(draw)
}

static EXPLOSION_MOVED: Drawn = Drawn::new(draws!(explosion_moved_shot), &["Explosion.Position moved"]);

/// Decides "Fire.Size 10". The averages of r-object's 16 pictures of it against those of Roblox's, over a box of 960 x 1260
/// pixels round it (recorded_cells.rs). Recordings: automation/3d-draw/doc-fire-size-10/2026-12-24-064838-e1523a (24
/// pictures) and automation/3d-draw/doc-fire-size-10/2026-12-24-080159-e876d5 (24 pictures). Needs Roblox's default sky from
/// an install.
#[test]
#[ignore = "known failing: 3 of 3 differ: its largest z is 7.4 times what chance allows (warmth 5 10.53, Roblox 7.19, band 7 13.65, Roblox 11.14, brightest pixels 6.48, Roblox 8.80); its mean z is 4.9 times what chance allows (warmth 5 10.53, Roblox 7.19, band 7 13.65, Roblox 11.14, brightest pixels 6.48, Roblox 8.80); its mean z of what the numbers don't share is 6.2 times what chance allows (warmth 5 10.53, Roblox 7.19, band 7 13.65, Roblox 11.14, brightest pixels 6.48, Roblox 8.80)"]
fn fire_size_10() {
	FIRE_SIZE_10.shows_cell("Fire.Size 10");
}

/// Decides "Smoke at defaults". The averages of r-object's 16 pictures of it against those of Roblox's, over a box of 960 x
/// 1260 pixels round it (recorded_cells.rs). Recordings: automation/3d-draw/doc-smoke-defaults/2026-12-24-065211-64cb5c (24
/// pictures) and automation/3d-draw/doc-smoke-defaults/2026-12-24-075828-e67ace (24 pictures). Needs Roblox's default sky
/// from an install.
#[test]
#[ignore = "known failing: 3 of 3 differ: its largest z is 13.3 times what chance allows (stray squared 39.75, Roblox 3.30, row 8 191.75, Roblox 215.88, stray 9.23, Roblox 3.11); its mean z is 7.5 times what chance allows (stray squared 39.75, Roblox 3.30, row 8 191.75, Roblox 215.88, stray 9.23, Roblox 3.11); its mean z of what the numbers don't share is 7.8 times what chance allows (stray squared 39.75, Roblox 3.30, row 8 191.75, Roblox 215.88, stray 9.23, Roblox 3.11)"]
fn smoke_at_defaults() {
	SMOKE_DEFAULTS.shows_cell("Smoke at defaults");
}

/// Decides "Smoke.Size 5". The averages of r-object's 16 pictures of it against those of Roblox's, over a box of 1280 x 1260
/// pixels round it (recorded_cells.rs). Recordings: automation/3d-draw/doc-smoke-size-5/2026-12-24-065625-e496ff (24
/// pictures) and automation/3d-draw/doc-smoke-size-5/2026-12-24-075437-8c3d9c (24 pictures). Needs Roblox's default sky from
/// an install.
#[test]
#[ignore = "known failing: 3 of 3 differ: its largest z is 10.9 times what chance allows (stray squared 14.93, Roblox 1.62, row 8 165.60, Roblox 182.44, stray 5.08, Roblox 1.82); its mean z is 6.9 times what chance allows (stray squared 14.93, Roblox 1.62, row 8 165.60, Roblox 182.44, stray 5.08, Roblox 1.82); its mean z of what the numbers don't share is 7.0 times what chance allows (stray squared 14.93, Roblox 1.62, row 8 165.60, Roblox 182.44, stray 5.08, Roblox 1.82)"]
fn smoke_size_5() {
	SMOKE_SIZE_5.shows_cell("Smoke.Size 5");
}

/// Decides "Sparkles.SparkleColor red". The averages of r-object's 16 pictures of it against those of Roblox's, over a box
/// of 1280 x 1260 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/doc-sparkles-red/2026-12-24-065954-0138a5 (24 pictures) and
/// automation/3d-draw/doc-sparkles-red/2026-12-24-075012-722979 (24 pictures). Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 3 of 3 differ: its largest z is 6.2 times what chance allows (grain at 1 pixel 1.15, Roblox 1.71, grain at 2 2.15, Roblox 3.06, grain at 4 3.91, Roblox 4.93); its mean z is 3.4 times what chance allows (grain at 1 pixel 1.15, Roblox 1.71, grain at 2 2.15, Roblox 3.06, grain at 4 3.91, Roblox 4.93); its mean z of what the numbers don't share is 5.4 times what chance allows (grain at 1 pixel 1.15, Roblox 1.71, grain at 2 2.15, Roblox 3.06, grain at 4 3.91, Roblox 4.93)"]
fn sparkles_sparklecolor_red() {
	SPARKLES_RED.shows_cell("Sparkles.SparkleColor red");
}

/// Explosion.Position: "In some cases the visual effect of the explosion will move but it will have no effect." The averages
/// of r-object's 16 pictures of it against those of Roblox's, over a box of 1600 x 1260 pixels round it (recorded_cells.rs).
/// Recordings: automation/3d-draw/doc-explosion-moved/2026-12-24-064649-c04c52 (10 pictures) and
/// automation/3d-draw/doc-explosion-moved/2026-12-24-080534-b6d3e9 (10 pictures). Needs Roblox's default sky from an
/// install.
#[test]
#[ignore = "known failing: 3 of 3 differ: its largest z is 1.9 times what chance allows (warmth 2 53.49, Roblox 27.06, bluest pixels 17.83, Roblox 2.61, blue over green 9.00, Roblox -6.08); its mean z is 2.0 times what chance allows (warmth 2 53.49, Roblox 27.06, bluest pixels 17.83, Roblox 2.61, blue over green 9.00, Roblox -6.08); its mean z of what the numbers don't share is 2.9 times what chance allows (warmth 2 53.49, Roblox 27.06, bluest pixels 17.83, Roblox 2.61, blue over green 9.00, Roblox -6.08)"]
fn explosion_position_moved() {
	EXPLOSION_MOVED.shows_cell("Explosion.Position moved");
}
