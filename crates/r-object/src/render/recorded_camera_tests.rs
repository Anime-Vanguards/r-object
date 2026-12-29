//! The camera against recordings at graphics quality level 21: of Studio 0.751.0.7511587, made by maintainers with our own
//! automation tool (studio-automation), and for the near plane an unmodified Studio's Edit view. One test per recorded case, its
//! levels those of the take that agrees best with the others, unrounded, at points fixed before any of them was recorded
//! (recorded_scenes.rs draws each scene and says how a point is read). A point where the takes themselves differ by more than 2
//! decides nothing, and its case is left out. Written from the recordings: change the scene or its points, never a level.

use super::recorded_scenes::Shot;

static CAMERA_CAMERA_FIELDOFVIEWMINUS_1: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-1");

/// Decides "Camera.FieldOfView 1". Points: the red pole, middle; the red pole, upper left; the red pole, upper right; the
/// red pole, lower middle. Recording: automation/3d-draw/audit-camera-camera-fieldofview-1/2026-12-24-071004-c93a64 and
/// 2026-12-24-073529-7f0179 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_camera_fieldofview_1() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_1.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([400, 300], [183.0, 39.0, 50.0]),
		([2400, 300], [183.0, 38.0625, 49.3125]),
		([1440, 1400], [183.0, 39.0, 50.0]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_20: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-20");

/// Decides "Camera.FieldOfView 20". Points: the red pole, middle; the red pole, upper; the green pole; the blue pole; the
/// sky. Recording: automation/3d-draw/audit-camera-camera-fieldofview-20/2026-12-24-071017-86937e and
/// 2026-12-24-073503-6f2931 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_camera_fieldofview_20() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_20.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([1440, 230], [183.0, 38.4375, 49.625]),
		([2359, 810], [23.375, 212.6875, 166.0]),
		([521, 810], [22.9375, 145.0, 226.0]),
		([1900, 130], [128.125, 191.0, 206.375]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_70: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-70");

/// Decides "Camera.FieldOfView 70". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: automation/3d-draw/audit-camera-camera-fieldofview-70/2026-12-24-071034-ac3f00 and
/// 2026-12-24-073426-6f0e78 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_camera_fieldofview_70() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_70.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.25, 50.5625]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_CAMERA_FIELDOFVIEWMINUS_120: Shot = Shot::installed_through_its_camera("audit-camera-camera-fieldofview-120");

/// Decides "Camera.FieldOfView 120". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: automation/3d-draw/audit-camera-camera-fieldofview-120/2026-12-24-071048-846408 and
/// 2026-12-24-073358-6f32db (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_camera_fieldofview_120() {
	CAMERA_CAMERA_FIELDOFVIEWMINUS_120.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([1745, 810], [183.0, 145.3125, 50.4375]),
		([1135, 810], [183.0, 39.0, 166.0]),
		([1534, 966], [105.1875, 130.5625, 160.25]),
		([1346, 927], [110.0, 137.0, 165.0]),
		([1900, 130], [80.5, 149.9375, 195.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_VERTICAL: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-vertical");

/// Decides "FieldOfViewMode.Vertical". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: automation/3d-draw/audit-camera-fieldofviewmode-vertical/2026-12-24-071109-c6bea5 and
/// 2026-12-24-073340-2a5a97 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_fieldofviewmode_vertical() {
	CAMERA_FIELDOFVIEWMODE_VERTICAL.shows(&[
		([1440, 810], [183.0, 39.0, 50.0]),
		([2194, 810], [183.0, 145.375, 50.5625]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_DIAGONAL: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-diagonal");

/// Decides "FieldOfViewMode.Diagonal". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: automation/3d-draw/audit-camera-fieldofviewmode-diagonal/2026-12-24-071128-8583fa and
/// 2026-12-24-073301-936a76 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_fieldofviewmode_diagonal() {
	CAMERA_FIELDOFVIEWMODE_DIAGONAL.shows(&[
		([1440, 810], [183.0, 39.0, 50.0625]),
		([2194, 810], [183.0, 145.25, 50.375]),
		([686, 810], [183.0, 39.0, 166.0]),
		([1671, 1196], [105.125, 130.4375, 160.1875]),
		([1209, 1099], [110.0, 137.0, 165.0]),
		([1900, 130], [81.0, 168.0, 208.0]),
	]);
}

static CAMERA_FIELDOFVIEWMODE_MAXAXIS: Shot = Shot::installed_through_its_camera("audit-camera-fieldofviewmode-maxaxis");

/// Decides "FieldOfViewMode.MaxAxis". Points: the red pole; the orange pole; the pink pole; the floor, right; the floor,
/// left; the sky. Recording: automation/3d-draw/audit-camera-fieldofviewmode-maxaxis/2026-12-24-071153-31c23f and
/// 2026-12-24-073231-cbe0b6 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_fieldofviewmode_maxaxis() {
	CAMERA_FIELDOFVIEWMODE_MAXAXIS.shows(&[
		([1440, 810], [183.0, 38.9375, 50.0]),
		([2194, 810], [183.0, 145.25, 50.625]),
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

static CAMERA_VIEWSTRETCH_VERTICAL_2: Shot = Shot::installed_through_its_camera("doc-camera-viewstretch-vertical-2");

/// Camera.ViewStretch 2 with FieldOfViewMode.Vertical, set by a script: the view isn't stretched. Points: nine across the image in two
/// rows, on the red, white and blue blocks and the floor. Recording:
/// automation/3d-draw/doc-camera-viewstretch-vertical-2/2026-12-24-070320-08493a and 2026-12-24-074944-ab27a5 (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn camera_viewstretch_vertical_2() {
	CAMERA_VIEWSTRETCH_VERTICAL_2.shows(&[
		([400, 700], [116.375, 142.0, 168.0]),
		([660, 700], [113.4375, 138.625, 165.625]),
		([920, 700], [110.125, 136.125, 164.0]),
		([1180, 700], [147.9375, 183.0625, 195.0]),
		([1440, 700], [148.0, 183.125, 195.0]),
		([1700, 700], [148.0, 183.3125, 195.0]),
		([1960, 700], [106.0, 133.0, 162.0]),
		([2220, 700], [106.375, 133.125, 162.875]),
		([2480, 700], [107.4375, 134.0, 163.0]),
		([400, 1000], [117.3125, 138.0, 165.0]),
		([660, 1000], [147.125, 48.375, 42.625]),
		([920, 1000], [148.0, 74.625, 82.0]),
		([1180, 1000], [147.25, 183.0, 195.0]),
		([1440, 1000], [147.4375, 183.0, 195.0]),
		([1700, 1000], [147.875, 183.0, 195.0]),
		([1960, 1000], [40.8125, 99.0625, 203.0]),
		([2220, 1000], [31.0, 80.0, 201.8125]),
		([2480, 1000], [103.0, 126.0625, 156.625]),
	]);
}

static CAMERA_VIEWSTRETCH_VERTICAL_0_5: Shot = Shot::installed_through_its_camera("doc-camera-viewstretch-vertical-0-5");

/// Camera.ViewStretch 0.5 with FieldOfViewMode.Vertical, set by a script: the view isn't stretched. Points: nine across the image in
/// two rows, on the red, white and blue blocks and the floor. Recording:
/// automation/3d-draw/doc-camera-viewstretch-vertical-0-5/2026-12-24-070333-6264d0 and 2026-12-24-074909-98c3f7 (studio-automation),
/// the first read. Needs Roblox's default sky from an install.
#[test]
fn camera_viewstretch_vertical_0_5() {
	CAMERA_VIEWSTRETCH_VERTICAL_0_5.shows(&[
		([400, 700], [116.375, 142.0, 168.0]),
		([660, 700], [113.4375, 138.625, 165.625]),
		([920, 700], [110.125, 136.125, 164.0]),
		([1180, 700], [147.9375, 183.0625, 195.0]),
		([1440, 700], [148.0, 183.125, 195.0]),
		([1700, 700], [148.0, 183.3125, 195.0]),
		([1960, 700], [106.0, 133.0, 162.0]),
		([2220, 700], [106.375, 133.125, 162.875]),
		([2480, 700], [107.4375, 134.0, 163.0]),
		([400, 1000], [117.3125, 138.0, 165.0]),
		([660, 1000], [147.125, 48.375, 42.625]),
		([920, 1000], [148.0, 74.625, 82.0]),
		([1180, 1000], [147.25, 183.0, 195.0]),
		([1440, 1000], [147.4375, 183.0, 195.0]),
		([1700, 1000], [147.875, 183.0, 195.0]),
		([1960, 1000], [40.8125, 99.0625, 203.0]),
		([2220, 1000], [31.0, 80.0, 201.8125]),
		([2480, 1000], [103.0, 126.0625, 156.625]),
	]);
}

static CAMERA_VIEWSTRETCH_MAXAXIS_1_5: Shot = Shot::installed_through_its_camera("doc-camera-viewstretch-maxaxis-1-5");

/// Camera.ViewStretch 1.5 with FieldOfViewMode.MaxAxis, set by a script: the view isn't stretched. Points: nine across the image in two
/// rows, on the red, white and blue blocks and the floor. Recording:
/// automation/3d-draw/doc-camera-viewstretch-maxaxis-1-5/2026-12-24-070349-46764e and 2026-12-24-074832-0bb95c (studio-automation), the
/// first read. Needs Roblox's default sky from an install.
#[test]
fn camera_viewstretch_maxaxis_1_5() {
	CAMERA_VIEWSTRETCH_MAXAXIS_1_5.shows(&[
		([400, 700], [116.375, 142.0, 168.0]),
		([660, 700], [113.4375, 138.625, 165.625]),
		([920, 700], [110.125, 136.125, 164.0]),
		([1180, 700], [147.9375, 183.0625, 195.0]),
		([1440, 700], [148.0, 183.125, 195.0]),
		([1700, 700], [148.0, 183.3125, 195.0]),
		([1960, 700], [106.0, 133.0, 162.0]),
		([2220, 700], [106.375, 133.125, 162.875]),
		([2480, 700], [107.4375, 134.0, 163.0]),
		([400, 1000], [117.3125, 138.0, 165.0]),
		([660, 1000], [147.125, 48.375, 42.625]),
		([920, 1000], [148.0, 74.625, 82.0]),
		([1180, 1000], [147.25, 183.0, 195.0]),
		([1440, 1000], [147.4375, 183.0, 195.0]),
		([1700, 1000], [147.875, 183.0, 195.0]),
		([1960, 1000], [40.8125, 99.0625, 203.0]),
		([2220, 1000], [31.0, 80.0, 201.8125]),
		([2480, 1000], [103.0, 126.0625, 156.625]),
	]);
}
