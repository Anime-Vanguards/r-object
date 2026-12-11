//! Tests of the capture camera's read-back (`camera_moved`).

use super::*;
use crate::render::camera::CameraSpec;

/// What [`CAMERA_READBACK`] returns for a camera at `components` (as Studio formats them, `%.9g`).
fn readback(components: [f32; 12], fov: f32, camera_type: &str) -> String {
	let mut words: Vec<String> = components.iter().map(|value| format!("{value:.9e}")).collect();
	words.push(format!("{fov}"));
	words.push(camera_type.to_string());
	words.join(" ")
}

/// A capture fails, and is not cached, when the capture Studio's camera is not the one r-object set: Studio's
/// edit camera turned it toward a Camera.Focus left at (0, 30, 30) (Studio 0.750, `r-object compare`'s camera
/// script, which returns without letting a frame pass).
#[test]
fn a_camera_studio_moved_fails_the_capture() {
	let eye = [20.0, 10.0, -20.0];
	let camera = CameraSpec::LookAt { eye, target: [0.0, 2.0, 0.0], fov: 70.0 }.place(None, 1644, 1116);
	let set = camera.cframe_components();
	// as set: CameraType reads Fixed once the script returns, Scriptable inside it
	assert_eq!(camera_moved(&camera, &readback(set, 70.0, "Fixed")).unwrap(), None);
	assert_eq!(camera_moved(&camera, &readback(set, 70.0, "Scriptable")).unwrap(), None);
	// turned toward the stray Focus from the same place
	let turned = CameraSpec::LookAt { eye, target: [0.0, 30.0, 30.0], fov: 70.0 }.place(None, 1644, 1116);
	let moved = camera_moved(&camera, &readback(turned.cframe_components(), 70.0, "Fixed")).unwrap().expect("a turned camera fails");
	assert!(moved.contains("turned (look 42.7"), "{moved}");
	// a sliver of a degree still fails, float noise does not
	let mut nudged = set;
	nudged[3] += 1e-3;
	assert!(camera_moved(&camera, &readback(nudged, 70.0, "Fixed")).unwrap().is_some());
	nudged = set;
	nudged[3] += 1e-6;
	nudged[0] += 1e-5;
	assert_eq!(camera_moved(&camera, &readback(nudged, 70.0, "Fixed")).unwrap(), None);
	let mut moved_eye = set;
	moved_eye[1] += 0.05;
	assert!(camera_moved(&camera, &readback(moved_eye, 70.0, "Fixed")).unwrap().unwrap().starts_with("moved 0.05"));
	assert!(camera_moved(&camera, &readback(set, 71.0, "Fixed")).unwrap().unwrap().contains("FieldOfView 71"));
	assert!(camera_moved(&camera, &readback(set, 70.0, "Custom")).unwrap().unwrap().contains("CameraType Custom"));
	assert!(camera_moved(&camera, "1 2 3 Fixed").is_err());
	assert!(camera_moved(&camera, "").is_err());
}

/// The read-back covers what r-object sets: the CFrame's components, FieldOfView and CameraType.
#[test]
fn the_camera_read_back_reads_what_r_object_sets() {
	for what in ["camera.CFrame:GetComponents()", "camera.FieldOfView", "camera.CameraType.Name", "%.9g"] {
		assert!(CAMERA_READBACK.contains(what), "{what}");
	}
}
