// parity-page: doc-tests area=world-gui
//! The names over humanoids' heads a player sees, against Roblox's reference pages: which are drawn, from how far and behind what.
//! The places (fixtures/recorded/world-name-tags-*.rbxl, alike but for the local player's NameOcclusion) hold a local player, on the
//! team Red, whose Humanoid has NameDisplayDistance 40 and HealthDisplayDistance 60, its Head 3 studs behind the camera; hurt rigs in
//! the open at set distances from that Head; and behind a wall a player on the team Blue ("Enemy"), one on Red ("Friend") and a rig no player has
//! ("Nobody"). A name is text, which the tests' stand-in for r-interface does not draw, so these read what r-object's view draws of
//! each tag instead of a picture.

use super::recorded_scenes::name_tags;
use crate::scene::guis::TagPart;

const ENEMY_OCCLUSION: &str = "world-name-tags-enemy-occlusion";
const OCCLUDE_ALL: &str = "world-name-tags-occlude-all";
const NO_OCCLUSION: &str = "world-name-tags-no-occlusion";

/// What the view draws over the head of the humanoid in `model`: its name, its health bar.
fn tag(scene: &str, model: &str) -> (bool, bool) {
	let path = format!("Workspace.{model}.Humanoid");
	let tags = name_tags(scene, [0.0, 50.0, 0.0], [0.0, 50.0, -40.0], 70.0);
	let drawn = |parts: [TagPart; 2]| tags.iter().any(|(tag, part, opacity)| *tag == path && parts.contains(part) && *opacity > 0.0);
	(drawn([TagPart::Name, TagPart::NameAndBar]), drawn([TagPart::Bar, TagPart::NameAndBar]))
}

fn named(scene: &str, model: &str) -> bool {
	tag(scene, model).0
}

/// Humanoid.DisplayDistanceType: "When set to Viewer, the humanoid sees the name/health of other humanoids within range of its own
/// NameDisplayDistance and HealthDisplayDistance." (Enum.HumanoidDisplayDistanceType.Viewer, Humanoid.NameDisplayDistance): within
/// the local player's 40 studs a name shows at 21 and none does at 51, 57 and 68, though each of those rigs' own
/// NameDisplayDistance is 100.
#[test]
fn a_player_sees_names_within_its_own_name_display_distance() {
	assert!(named(NO_OCCLUSION, "A1"), "21 studs away");
	for far in ["A3", "A4", "A5"] {
		assert!(!named(NO_OCCLUSION, far), "{far}, past 40 studs");
	}
}

/// Humanoid.HealthDisplayDistance: "Used in conjunction with the DisplayDistanceType property to control the distance from which a
/// humanoid's health bar can be seen.": hurt rigs show theirs within the local player's 60 studs, at 21, 51 and 57, and not at 68;
/// a Subject's own 20 and 100 show its bar at 14 and 78 studs and hide it at 30.
#[test]
fn a_health_bar_shows_within_the_health_display_distance() {
	for near in ["A1", "A3", "A4", "B1", "B3"] {
		assert!(tag(NO_OCCLUSION, near).1, "{near}");
	}
	for far in ["A5", "B2"] {
		assert!(!tag(NO_OCCLUSION, far).1, "{far}");
	}
}

/// Enum.HumanoidDisplayDistanceType.Subject (Humanoid.DisplayDistanceType): "the humanoid takes full control over its own name and
/// health display through its NameDisplayDistance and HealthDisplayDistance values", whatever the local player's Humanoid.NameDisplayDistance
/// (40): a Subject of 20 shows its name at 14 studs and not at 30, one of 100 shows it at 78.
#[test]
fn a_subjects_own_name_display_distance_shows_its_name() {
	assert!(named(NO_OCCLUSION, "B1"), "20, seen from 14 studs");
	assert!(!named(NO_OCCLUSION, "B2"), "20, seen from 30 studs");
	assert!(named(NO_OCCLUSION, "B3"), "100, seen from 78 studs");
}

/// Humanoid.DisplayDistanceType: "When set to None, the humanoid's name and health bar do not appear under any circumstances."
/// (Enum.HumanoidDisplayDistanceType.None): a hurt one 25 studs away, in the open and within the local player's distances, shows
/// neither.
#[test]
fn a_humanoid_of_no_display_distance_type_shows_no_tag() {
	for scene in [ENEMY_OCCLUSION, OCCLUDE_ALL, NO_OCCLUSION] {
		assert_eq!(tag(scene, "C1"), (false, false));
	}
}

/// Enum.NameOcclusion.EnemyOcclusion (Humanoid.NameOcclusion): "Occlude (hide) all enemy humanoid names": behind the wall the name
/// of the player on the other team is hidden and that of the one on the local player's team is not.
#[test]
fn enemy_occlusion_hides_an_enemys_name_behind_a_wall() {
	assert!(!named(ENEMY_OCCLUSION, "Enemy"));
	assert!(named(ENEMY_OCCLUSION, "Friend"));
}

/// Enum.NameOcclusion.OccludeAll (Humanoid.NameOcclusion): "Occlude (hide) all humanoid names": no name shows through the wall,
/// and one in the open does.
#[test]
fn occlude_all_hides_every_name_behind_a_wall() {
	for hidden in ["Enemy", "Friend", "Nobody"] {
		assert!(!named(OCCLUDE_ALL, hidden), "{hidden}");
	}
	assert!(named(OCCLUDE_ALL, "A1"));
}

/// Enum.NameOcclusion.NoOcclusion (Humanoid.NameOcclusion): "Do not occlude (hide) any humanoid names": all three show through the
/// wall.
#[test]
fn no_occlusion_shows_every_name_through_a_wall() {
	for shown in ["Enemy", "Friend", "Nobody"] {
		assert!(named(NO_OCCLUSION, shown), "{shown}");
	}
}
