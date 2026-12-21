//! The camera against recordings at graphics quality level 21: of Studio 0.751.0.7511587, made by maintainers with our own
//! automation tool (studio-automation), and for the near plane an unmodified Studio's Edit view. One test per recorded case, its
//! levels those of the take that agrees best with the others, unrounded, at points fixed before any of them was recorded
//! (recorded_scenes.rs draws each scene and says how a point is read). A point where the takes themselves differ by more than 2
//! decides nothing, and its case is left out. Written from the recordings: change the scene or its points, never a level.

use super::recorded_scenes::Shot;

static CAMERA_CAMERA_FIELDOFVIEWMINUS_1: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-1");

/// Decides "Camera.FieldOfView 1". Points: the red pole, middle; the red pole, upper left; the red pole, upper right; the red
/// pole, lower middle. Recording: 3d-draw/audit-camera-camera-fieldofview-1/2026-12-18-144153-1c0627. Needs Roblox's default
/// sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_camera_fieldofview_1() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_1.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([400, 300], [183.0, 39.0, 50.0]),
		([2400, 300], [183.0, 39.0, 50.0]),
		([1440, 1400], [183.0, 39.0, 50.0]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_20: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-20");

/// Decides "Camera.FieldOfView 20". Points: the red pole, middle; the red pole, upper; the green pole; the blue pole; the sky.
/// Recording: 3d-draw/audit-camera-camera-fieldofview-20/2026-12-18-144153-e3b846. Needs Roblox's default sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_camera_fieldofview_20() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_20.shows(&[
		([1440, 810], [183.0, 38.875, 49.9375]),
		([1440, 230], [183.0, 38.875, 49.9375]),
		([2359, 810], [23.375, 212.6875, 166.0]),
		([521, 810], [23.0, 145.0, 226.0]),
		([1900, 130], [128.125, 191.0, 206.375]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_70: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-70");

/// Decides "Camera.FieldOfView 70". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor, left;
/// the sky. Recording: 3d-draw/audit-camera-camera-fieldofview-70/2026-12-18-144153-3d9ef1. Needs Roblox's default sky from an
/// install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_camera_fieldofview_70() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_70.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.3125, 50.5625]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_120: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-120");

/// Decides "Camera.FieldOfView 120". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor, left;
/// the sky. Recording: 3d-draw/audit-camera-camera-fieldofview-120/2026-12-18-144153-340365. Needs Roblox's default sky from
/// an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_camera_fieldofview_120() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_120.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([1745, 810], [183.0, 145.3125, 50.5]),
		([1135, 810], [183.0, 39.0, 166.0]),
		([1534, 966], [105.1875, 130.5625, 160.25]),
		([1346, 927], [110.0, 137.0, 165.0]),
		([1900, 130], [80.5, 149.9375, 195.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_VERTICAL: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-vertical");

/// Decides "FieldOfViewMode.Vertical". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: 3d-draw/audit-camera-fieldofviewmode-vertical/2026-12-18-144153-86c304. Needs Roblox's default
/// sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_fieldofviewmode_vertical() {
	CAMERA_FIELDOFVIEWMODE_VERTICAL.shows(&[
		([1440, 810], [183.0, 38.9375, 50.0]),
		([2194, 810], [183.0, 145.25, 50.5]),
		([686, 810], [183.0, 39.125, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_DIAGONAL: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-diagonal");

/// Decides "FieldOfViewMode.Diagonal". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: 3d-draw/audit-camera-fieldofviewmode-diagonal/2026-12-18-144153-5a7304. Needs Roblox's default
/// sky from an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_fieldofviewmode_diagonal() {
	CAMERA_FIELDOFVIEWMODE_DIAGONAL.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.25, 50.5625]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_MAXAXIS: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-maxaxis");

/// Decides "FieldOfViewMode.MaxAxis". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor, left;
/// the sky. Recording: 3d-draw/audit-camera-fieldofviewmode-maxaxis/2026-12-18-144153-a5c436. Needs Roblox's default sky from
/// an install.
/// Not measured: all three recordings lack measured client frame times and need independent replacements.
#[test]
fn camera_fieldofviewmode_maxaxis() {
	CAMERA_FIELDOFVIEWMODE_MAXAXIS.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.3125, 50.375]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_A_PART_INSIDE_CAMERA_NEARPLANEZ: Shot = Shot::installed("audit-camera-near-plane-plate", [0.0, 5.0, 20.0], [0.0, 5.0, 0.0], 70.0);

/// Decides "A part inside Camera.NearPlaneZ": a red plate whose side towards the lens is 0.04 studs from it, inside NearPlaneZ
/// (-0.1), is cut away and the ring of poles shows as without it; a near plane nearer than the plate would draw it over the whole
/// view. Points, the FieldOfView 70 scene's, fixed before any recording: the red pole; the orange pole; the pink pole; the floor,
/// right; the floor, left; the sky. Recording: an unmodified Studio's Edit view (studio-public-api, Studio 0.751.630.7511057),
/// 3d-draw/audit-camera-near-plane-plate/2026-12-19-043933-85203d. Needs Roblox's default sky from an install.
#[test]
fn camera_a_part_inside_camera_nearplanez() {
	CAMERA_A_PART_INSIDE_CAMERA_NEARPLANEZ.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.25, 50.5]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}
