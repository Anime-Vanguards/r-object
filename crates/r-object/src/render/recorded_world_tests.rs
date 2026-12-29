// parity-page: doc-tests area=camera
//! The camera's other documented rules against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers made
//! with our own automation tool (studio-automation): one test a rule, its levels those of the take that agrees best with the others,
//! unrounded, at points fixed before r-object's picture of the scene was compared (recorded_scenes.rs draws each scene and says how a
//! point is read).

use super::recorded_scenes::Shot;

static FOCUS_FAR: Shot = Shot::installed_through_its_camera("world-camera-focus-5000");

/// Camera.Focus: "For example, dynamic lighting from objects such as PointLights may not render at distances far from the focus." At
/// graphics quality 21 Studio still lights the floor and the wall with a PointLight (Range 30, Brightness 4) at night when the
/// camera's Focus is 5000 studs from it, as with the focus at the lamp: the scene is drawn through the Camera its script left,
/// Focus and all. Points: the floor, left of the lamp; the floor, right of the lamp; the wall, left of the lamp; the wall, right of
/// the lamp. Recording: automation/3d-draw/world-camera-focus-5000/2026-12-18-144153-fc27a5 (the same picture with the focus at the
/// lamp: automation/3d-draw/world-camera-focus-near/2026-12-18-144153-16d486). Needs Roblox's default sky from an install.
/// Three independent timed takes per view (wave-1222-focus-b/sessions.json) reproduced all four RGB means exactly.
#[test]
fn a_point_light_far_from_the_cameras_focus_still_lights() {
	FOCUS_FAR.shows(&[
		([1158, 1066], [224.875, 224.1875, 226.0]),
		([1722, 1066], [224.875, 224.125, 226.0]),
		([1248, 657], [241.0, 241.0, 241.6875]),
		([1632, 657], [241.0, 241.0, 241.625]),
	]);
}
