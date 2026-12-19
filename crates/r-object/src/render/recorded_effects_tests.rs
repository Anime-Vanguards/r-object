// parity-page: doc-tests area=effects
//! Fire, smoke, sparkles, explosions and force fields against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers made with our own automation
//! tool (studio-automation): one test per recorded case, its levels those of the take that agrees best with the others,
//! unrounded, at points fixed before any of them was recorded (recorded_scenes.rs draws each scene and says how a point is read).
//! A point where the takes themselves differ by more than 2 decides nothing, and its case is left out. Written by a script from
//! the recordings: change the scene or its points, never a level.

use super::recorded_scenes::Shot;

static FIRE_SMOKE_SPARKLES: Shot = Shot::installed("audit-fire-smoke-sparkles", [0.0, 33.29, 39.673], [0.0, 0.0, 0.0], 50.0);

/// Decides "ForceField.Visible true". Points: the part's top; the part's front; left of the part; right of the part; over the
/// part. Recording: 3d-draw/audit-fire-smoke-sparkles/2026-12-18-144153-34d12e; an unmodified Studio's Edit take of the scene
/// (studio-harness 3d-draw/audit-fire-smoke-sparkles/2026-12-18-212120-c6258d) reads the same points within 0.8. Needs Roblox's
/// default sky from an install.
#[test]
#[ignore = "known failing: 1 of 5 differ: [1789, 1047]: [24.0, 34.0, 54.5], Studio [26.4375, 36.0, 55.5625]"]
fn fire_smoke_sparkles_forcefield_visible_true() {
	FIRE_SMOKE_SPARKLES.shows(&[
		([1839, 1036], [192.875, 204.0, 215.3125]),
		([1840, 1065], [107.875, 143.4375, 167.5625]),
		([1789, 1047], [26.4375, 36.0, 55.5625]),
		([1885, 1047], [25.0, 35.0, 54.5]),
		([1845, 1008], [25.1875, 35.0, 54.1875]),
	]);
}
