//! What Roblox's documentation states about a Camera's view, measured in pictures of a place seen through its own camera: one test per
//! rule or member it quotes. The pages are create.roblox.com/docs/reference/engine/classes/Camera and the enums it names, from
//! github.com/Roblox/creator-docs at 998990ac.

use glam::{Affine3A, Vec3};
use rbx_dom_weak::types::{Enum, Variant, Vector2};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::camera::CameraSpec;
use super::documented_tests::Studio;
use super::{Background, ViewRequest};
use crate::scene::Scene;
use crate::scene::build::{PartSpec, cframe};
use crate::scene::extract::extract;
use crate::scene::load::Document;

/// A place whose Workspace holds `parts` and the Camera it names as its CurrentCamera, at `frame` with `properties`; nothing lights it
/// but an even ambient light.
fn place(parts: &[PartSpec], frame: Affine3A, properties: &[(&str, Variant)]) -> Scene {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
	let camera = properties.iter().fold(InstanceBuilder::new("Camera").with_property("CFrame", cframe(frame)), |camera, (name, value)| camera.with_property(*name, value.clone()));
	// (one of the Workspace's Cameras is not the CurrentCamera)
	dom.insert(workspace, InstanceBuilder::new("Camera").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Y * 500.0))));
	let camera = dom.insert(workspace, camera);
	dom.get_by_ref_mut(workspace).unwrap().properties.insert("CurrentCamera".into(), Variant::Ref(camera));
	for part in parts {
		dom.insert(
			workspace,
			InstanceBuilder::new("Part")
				.with_name(part.name.clone())
				.with_property("CFrame", cframe(part.cframe))
				.with_property("Size", rbx_dom_weak::types::Vector3::new(part.size.x, part.size.y, part.size.z))
				.with_property("Color", rbx_dom_weak::types::Color3uint8::new(part.color[0], part.color[1], part.color[2]))
				.with_property("Material", Enum::from_u32(272)),
		);
	}
	let mut scene = extract(&Document::new(dom));
	scene.environment.ambient = Vec3::splat(0.6);
	scene.environment.outdoor_ambient = Vec3::ZERO;
	scene.environment.brightness = 0.0;
	scene.environment.environment_diffuse_scale = 0.0;
	scene.environment.environment_specular_scale = 0.0;
	scene
}

/// A white box of `size` `ahead` studs before a camera at the origin that looks along -Z, and `right` and `up` of its view's middle.
fn white(size: Vec3, right: f32, up: f32, ahead: f32) -> PartSpec {
	PartSpec { name: "White".into(), size, cframe: Affine3A::from_translation(Vec3::new(right, up, -ahead)), color: [255; 3], ..Default::default() }
}

/// What the place's own camera shows, `width` by `height`: for each pixel, whether something is there.
struct Seen {
	width: usize,
	height: usize,
	shown: Vec<bool>,
}

fn seen(studio: &Studio, scene: &Scene, width: usize, height: usize) -> Seen {
	let request = ViewRequest { width: width as u32, height: height as u32, camera: CameraSpec::Current.in_scene(scene), background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
	let (images, _) = studio.renderer.render(scene, std::slice::from_ref(&request)).unwrap();
	Seen { width, height, shown: images[0].rgba.as_chunks::<4>().0.iter().map(|pixel| pixel[0] > 40).collect() }
}

impl Seen {
	fn at(&self, x: usize, y: usize) -> bool {
		self.shown[y * self.width + x]
	}

	/// How many pixels are shown along the middle row, and the middle column.
	fn across(&self) -> [f32; 2] {
		[(0..self.width).filter(|&x| self.at(x, self.height / 2)).count() as f32, (0..self.height).filter(|&y| self.at(self.width / 2, y)).count() as f32]
	}

	/// How many pixels are shown along the diagonal, as a share of it.
	fn diagonal(&self) -> f32 {
		let steps = 2000;
		(0..steps).filter(|step| self.at(step * self.width / steps, step * self.height / steps)).count() as f32 / steps as f32
	}
}

/// A square ahead, `studs` across at 10 studs, seen by a camera of `properties` in a view of `width` by `height`.
fn square(studio: &Studio, studs: f32, properties: &[(&str, Variant)], width: usize, height: usize) -> Seen {
	seen(studio, &place(&[white(Vec3::new(studs, studs, 0.002), 0.0, 0.0, 10.0)], Affine3A::IDENTITY, properties), width, height)
}

fn close(got: f32, want: f32) -> bool {
	(got - want).abs() <= 1.5
}

/// How many studs `degrees` span at 10 studs.
fn span(degrees: f32) -> f32 {
	20.0 * (degrees.to_radians() * 0.5).tan()
}

/// Camera.CFrame: "The CFrame of the Camera, defining its position and orientation in the 3D world.": the same box, seen as the camera
/// moves 2 studs right and looks up, or turns its back on it.
#[test]
fn a_cameras_cframe_places_and_turns_its_view() {
	let studio = Studio::without_an_install("camera-cframe");
	let middle = |frame: Affine3A| {
		let seen = seen(&studio, &place(&[white(Vec3::splat(2.0), 0.0, 0.0, 20.0)], frame, &[("FieldOfView", 40.0f32.into())]), 200, 200);
		let shown: Vec<(usize, usize)> = (0..200 * 200).map(|index| (index % 200, index / 200)).filter(|&(x, y)| seen.at(x, y)).collect();
		(!shown.is_empty()).then(|| [shown.iter().map(|at| at.0 as f32 + 0.5).sum::<f32>() / shown.len() as f32 - 100.0, 100.0 - shown.iter().map(|at| at.1 as f32 + 0.5).sum::<f32>() / shown.len() as f32])
	};
	let [x, y] = middle(Affine3A::IDENTITY).expect("the box ahead");
	assert!(x.abs() < 1.0 && y.abs() < 1.0, "{x} {y}");
	let [x, y] = middle(Affine3A::from_translation(Vec3::new(2.0, 0.0, 0.0))).expect("the box, from 2 studs right");
	assert!(x < -15.0 && y.abs() < 1.0, "to the left: {x} {y}");
	let [x, y] = middle(Affine3A::from_rotation_x(0.1)).expect("the box, looking up");
	assert!(x.abs() < 1.0 && y < -15.0, "below: {x} {y}");
	assert!(middle(Affine3A::from_rotation_y(std::f32::consts::PI)).is_none(), "behind the camera");
}

/// Camera.FieldOfView: "The FieldOfView (FOV) property sets how many degrees in the vertical direction the camera can view."; a square
/// that many degrees tall at its distance fills the view from bottom to top, and half of it fills half.
#[test]
fn a_cameras_field_of_view_is_vertical() {
	let studio = Studio::without_an_install("camera-fov");
	for fov in [30.0f32, 70.0, 100.0] {
		for (width, height) in [(320, 160), (160, 320)] {
			let [_, tall] = square(&studio, span(fov) * 0.5, &[("FieldOfView", fov.into())], width, height).across();
			assert!(close(tall, height as f32 * 0.5), "{fov} degrees in {width} x {height}: {tall}");
		}
	}
}

/// Camera.FieldOfView: "This property is clamped between 1 and 120 degrees and defaults at 70."
#[test]
fn a_cameras_field_of_view_is_clamped_and_defaults_to_70() {
	let studio = Studio::without_an_install("camera-fov-clamped");
	for (given, degrees) in [(None, 70.0), (Some(170.0f32), 120.0), (Some(0.01), 1.0)] {
		let properties: Vec<(&str, Variant)> = given.map(|fov| ("FieldOfView", fov.into())).into_iter().collect();
		let [_, tall] = square(&studio, span(degrees) * 0.5, &properties, 200, 200).across();
		assert!(close(tall, 100.0), "{given:?} is {degrees} degrees: {tall}");
	}
}

/// Camera.FieldOfViewMode, Enum.FieldOfViewMode.Vertical: "The camera holds its vertical field of view constant when the viewport is
/// resized."; "when this property is set to Enum.FieldOfViewMode.Vertical, the horizontal FOV is updated when the viewport is resized, but
/// the vertical FOV is kept constant."
#[test]
fn a_vertical_field_of_view_holds_as_the_viewport_is_resized() {
	let studio = Studio::without_an_install("camera-fov-vertical");
	let shares = [(200, 200), (400, 200), (100, 200)].map(|(width, height)| {
		let [wide, tall] = square(&studio, span(60.0) * 0.4, &[("FieldOfView", 60.0f32.into()), ("FieldOfViewMode", Enum::from_u32(0).into())], width, height).across();
		[wide / width as f32, tall / height as f32]
	});
	for ([wide, tall], want) in shares.into_iter().zip([0.4, 0.2, 0.8]) {
		assert!((tall - 0.4).abs() < 0.01 && (wide - want).abs() < 0.02, "{wide} of the width, {tall} of the height");
	}
}

/// Camera.DiagonalFieldOfView, Enum.FieldOfViewMode.Diagonal: "Sets how many degrees in the diagonal direction (from one corner of the
/// viewport to its opposite corner) the camera can view."; "If this property is set to Enum.FieldOfViewMode.Diagonal, both horizontal and
/// vertical FOV might be changed to keep the diagonal FOV constant."
#[test]
fn a_diagonal_field_of_view_is_from_corner_to_corner() {
	let studio = Studio::without_an_install("camera-fov-diagonal");
	for (width, height) in [(300, 300), (400, 200), (200, 400)] {
		// a plate of the viewport's own shape, half the angle's studs from corner to corner
		let diagonal = (width as f32).hypot(height as f32);
		let plate = Vec3::new(width as f32, height as f32, 0.0) / diagonal * span(80.0) * 0.5 + Vec3::Z * 0.002;
		let properties: [(&str, Variant); 2] = [("FieldOfViewMode", Enum::from_u32(1).into()), ("DiagonalFieldOfView", 80.0f32.into())];
		let share = seen(&studio, &place(&[white(plate, 0.0, 0.0, 10.0)], Affine3A::IDENTITY, &properties), width, height).diagonal();
		assert!((share - 0.5).abs() < 0.01, "{width} x {height}: {share} of the diagonal");
	}
}

/// Camera.MaxAxisFieldOfView, Enum.FieldOfViewMode.MaxAxis: "The MaxAxisFieldOfView property sets how many degrees along the longest
/// viewport axis the camera can view."; "The camera holds the field of view along the longer viewport axis constant when the viewport is
/// resized."
#[test]
fn a_max_axis_field_of_view_is_along_the_longer_side() {
	let studio = Studio::without_an_install("camera-fov-max-axis");
	for (width, height) in [(400, 200), (200, 400), (300, 300)] {
		let across = square(&studio, span(80.0) * 0.4, &[("FieldOfViewMode", Enum::from_u32(2).into()), ("MaxAxisFieldOfView", 80.0f32.into())], width, height).across();
		let longer = width.max(height) as f32;
		assert!(across.iter().all(|&pixels| close(pixels, longer * 0.4)), "{width} x {height}: {across:?}");
	}
}

/// Camera.FieldOfViewMode: "The camera's FieldOfView (FOV) must be updated to reflect ViewportSize changes. The value of FieldOfViewMode
/// determines which FOV value will be kept constant.": a saved place keeps the vertical angle and the viewport it was of, so in another
/// viewport the angle its mode holds is that viewport's.
#[test]
fn a_saved_field_of_view_is_updated_to_the_viewport() {
	let studio = Studio::without_an_install("camera-fov-saved");
	// saved at 50 degrees in 200 x 100: along the longer side, twice its tangent
	let longer = 2.0 * (2.0 * 25f32.to_radians().tan()).atan().to_degrees();
	let properties: [(&str, Variant); 3] = [("FieldOfViewMode", Enum::from_u32(2).into()), ("FieldOfView", 50.0f32.into()), ("ViewportSize", Vector2::new(200.0, 100.0).into())];
	for (width, height) in [(200, 100), (400, 200), (300, 300), (100, 200)] {
		let across = square(&studio, span(longer) * 0.3, &properties, width, height).across();
		assert!(across.iter().all(|&pixels| close(pixels, width.max(height) as f32 * 0.3)), "{width} x {height}: {across:?}");
	}
}

/// Camera.NearPlaneZ: "Describes the negative Z offset, in studs, of the camera's near clipping plane.", "The NearPlaneZ property describes
/// how far away the camera's near clipping plane is, in studs.", "Anything between this plane and the camera will not render, creating a
/// cutaway view when viewing objects at very short distances.", "The value of NearPlaneZ varies across different platforms and is currently
/// always between -0.1 and -0.5."
#[test]
fn nothing_shows_nearer_than_the_near_plane() {
	let studio = Studio::without_an_install("camera-near-plane");
	let plate = |ahead: f32| square_at(&studio, ahead);
	let plane = (1..=60).map(|step| step as f32 * 0.01).find(|&ahead| plate(ahead)).expect("a plate 0.6 studs off shows");
	assert!((0.1..=0.5).contains(&plane), "the near plane is {plane} studs off");
	assert!((1..=9).all(|step| !plate(step as f32 * 0.01)), "nothing nearer shows");
	// a box the plane cuts shows its inside's far end: nothing, as its faces are seen from behind; what is past it shows
	let cut = seen(&studio, &place(&[white(Vec3::new(4.0, 4.0, 0.06), 0.0, 0.0, 0.05), white(Vec3::splat(2.0), 0.0, 0.0, 10.0)], Affine3A::IDENTITY, &[]), 100, 100);
	let [wide, _] = cut.across();
	assert!(wide > 0.0 && wide < 30.0, "cut away to the box behind it: {wide} pixels of 100");
}

/// Whether a thin plate so far ahead shows.
fn square_at(studio: &Studio, ahead: f32) -> bool {
	let plate = white(Vec3::new(4.0, 4.0, 0.001), 0.0, 0.0, ahead);
	seen(studio, &place(&[plate], Affine3A::IDENTITY, &[]), 32, 32).at(16, 16)
}

fn orthographic(mode: u32, size: f32) -> Vec<(&'static str, Variant)> {
	vec![("ProjectionType", Enum::from_u32(1).into()), ("OrthographicMode", Enum::from_u32(mode).into()), ("OrthographicSize", size.into())]
}

/// Camera.ProjectionType, Enum.ProjectionType.Orthographic: "Set to Enum.ProjectionType.Orthographic to use an orthographic camera, where
/// parallel lines stay parallel and objects are the same size at any distance."; "Set to Enum.ProjectionType.Perspective (default) to use a
/// perspective camera, where parallel lines in 3D converge on the screen and objects get smaller in the distance."
#[test]
fn an_orthographic_camera_shows_things_the_same_size_at_any_distance() {
	let studio = Studio::without_an_install("camera-orthographic");
	let wide = |properties: &[(&str, Variant)], ahead: f32| seen(&studio, &place(&[white(Vec3::new(4.0, 4.0, 1.0), 0.0, 0.0, ahead)], Affine3A::IDENTITY, properties), 200, 200).across()[0];
	for ahead in [2.0, 20.0, 300.0] {
		assert!(close(wide(&orthographic(0, 10.0), ahead), 80.0), "{ahead} studs off: {}", wide(&orthographic(0, 10.0), ahead));
	}
	for properties in [vec![], vec![("ProjectionType", Enum::from_u32(0).into())]] {
		let [near, far] = [20.0, 40.0].map(|ahead| wide(&properties, ahead));
		assert!(near > far * 1.8 && far > 0.0, "a perspective one shows it smaller farther off: {near} then {far}");
	}
	// a beam that runs away from the camera, 3 studs to the right: its sides stay where they are
	let beam = seen(&studio, &place(&[white(Vec3::new(1.0, 1.0, 400.0), 3.0, 0.0, 210.0)], Affine3A::IDENTITY, &orthographic(0, 10.0)), 200, 200);
	assert!(close(beam.across()[0], 20.0) && beam.at(160, 100) && !beam.at(140, 100), "{:?}", beam.across());
}

/// Camera.OrthographicSize: "OrthographicSize sets the extent in studs spanned by that viewport dimension."; Camera.OrthographicMode,
/// Enum.OrthographicMode.Vertical: "when this property is set to Enum.OrthographicMode.Vertical, the orthographic projection is scaled such
/// that the vertical dimension spans exactly OrthographicSize studs, and the horizontal dimension spans however many studs are needed to
/// match."
#[test]
fn a_vertical_orthographic_size_is_the_views_height() {
	ortho_mode(0, |_, height| height);
}

/// A Camera that keeps no OrthographicSize spans what a new one does: 35 studs (Studio 0.751, studio-automation new_instance_defaults).
#[test]
fn an_orthographic_camera_without_a_size_spans_a_new_cameras() {
	let studio = Studio::without_an_install("camera-orthographic-default");
	let across = square(&studio, 7.0, &[("ProjectionType", Enum::from_u32(1).into())], 200, 200).across();
	assert!(across.iter().all(|&pixels| close(pixels, 40.0)), "{across:?}");
}

/// Enum.OrthographicMode.Horizontal: "The screen's horizontal axis will span exactly OrthographicSize studs."
#[test]
fn a_horizontal_orthographic_size_is_the_views_width() {
	ortho_mode(1, |width, _| width);
}

/// Enum.OrthographicMode.Diagonal: "The screen diagonal will span exactly OrthographicSize studs."
#[test]
fn a_diagonal_orthographic_size_is_from_corner_to_corner() {
	ortho_mode(2, f32::hypot);
}

/// Enum.OrthographicMode.MaxAxis: "if OrthographicMode is set to Enum.OrthographicMode.MaxAxis, then the larger dimension of the viewport
/// will span OrthographicSize studs."; Camera.OrthographicSize: "Sets the extent in studs of the dimension chosen by OrthographicMode."
#[test]
fn a_max_axis_orthographic_size_is_the_longer_side() {
	ortho_mode(3, f32::max);
}

/// That the axis of `mode`, `pixels` long, spans OrthographicSize studs, whatever the viewport's shape.
fn ortho_mode(mode: u32, pixels: impl Fn(f32, f32) -> f32) {
	let studio = Studio::without_an_install(&format!("camera-orthographic-{mode}"));
	for (width, height) in [(400, 200), (200, 400), (200, 200)] {
		for size in [10.0f32, 40.0] {
			let across = square(&studio, 4.0, &orthographic(mode, size), width, height).across();
			let want = 4.0 / size * pixels(width as f32, height as f32);
			assert!(across.iter().all(|&pixels| close(pixels, want)), "{size} studs in {width} x {height}: {across:?}, not {want}");
		}
	}
}

/// Camera.ViewStretch: "Stretches the axis of the view not pinned by the current FieldOfViewMode or OrthographicMode."; "This lets you
/// stretch the other axis so that pixels are not square, by a ratio of up to 2:1.": r-object leaves the property alone (docs/render.md).
/// Not measured (not-recordable): Roblox puts ViewStretch back to 1 as soon as a script sets it, so no picture shows a stretched view.
/// (2, 0.5 and 1.5, set by a script, read back 1 and the three pictures aren't stretched: studio-harness
/// 3d-draw/doc-camera-viewstretch-vertical-2/2026-12-24-080722-92a5fe, -vertical-0-5/2026-12-24-080853-f5f6bf and
/// -maxaxis-1-5/2026-12-24-080938-2f835f, and our own automation tool's of the same scenes, two takes each.)
#[test]
fn a_view_stretch_a_script_sets_does_nothing() {
	let studio = Studio::without_an_install("camera-view-stretch-set");
	for (mode, stretch) in [(0u32, 2.0f32), (0, 0.5), (2, 1.5)] {
		let [wide, tall] = square(&studio, span(60.0) * 0.4, &[("FieldOfViewMode", Enum::from_u32(mode).into()), ("ViewStretch", stretch.into())], 400, 200).across();
		assert!(close(wide, tall), "mode {mode}, ViewStretch {stretch}: {wide} x {tall}");
	}
}

/// Camera.ViewStretch: "Normally, the other axis automatically adjusts itself to keep pixels square.": a square stays square in every mode
/// and viewport. (What its values stretch by the docs leave open.)
#[test]
fn pixels_are_square() {
	let studio = Studio::without_an_install("camera-square-pixels");
	let mut cameras: Vec<Vec<(&str, Variant)>> = (0..4).map(|mode| orthographic(mode, 20.0)).collect();
	cameras.extend([("FieldOfView", 0), ("DiagonalFieldOfView", 1), ("MaxAxisFieldOfView", 2)].map(|(angle, mode)| vec![("FieldOfViewMode", Enum::from_u32(mode).into()), (angle, 70.0f32.into())]));
	for properties in &cameras {
		for (width, height) in [(400, 200), (200, 400)] {
			let [wide, tall] = square(&studio, 4.0, properties, width, height).across();
			assert!(wide > 10.0 && (wide - tall).abs() <= 1.0, "{properties:?} in {width} x {height}: {wide} x {tall}");
		}
	}
}

/// Camera.Focus changes neither what a graphics quality level draws nor how it is lit. The reference page leaves open which visuals
/// "will be more detailed" near it, and how; a client recorded at levels 1, 5, 9, 13, 17 and 21 with its Focus held 1,020 studs ahead
/// of the camera, every frame, draws the floor and the pillars near the camera and lights them as r-object does by their distance
/// from the camera (studio-automation side/view-distance/sim-53d9d2c: ShadowMap-q1 to q21, pixel for pixel but 0.4 % at 17). By
/// their distance from the focus level 1 left them out, and 5, 9, 13 and 17 lit 34, 5.9, 5.5 and 5.7 % of the picture otherwise.
/// So a dark plate that mirrors the sun into the camera draws alike with the focus on it and 5,000 studs away, highlight and all,
/// within the 2 of 255 a recording is held to (the sun's light grid, which keeps its place by the focus, moves a pixel by 1 or 2).
#[test]
fn a_far_focus_changes_nothing_near_the_camera() {
	let studio = Studio::without_an_install("camera-focus");
	// its front turned halfway between the camera and the sun overhead
	let plate = PartSpec { name: "Plate".into(), size: Vec3::new(6.0, 6.0, 0.2), cframe: Affine3A::from_translation(Vec3::Z * -10.0) * Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_4), color: [10; 3], ..Default::default() };
	let draw = |level: u32, focus: Vec3| {
		let mut scene = place(std::slice::from_ref(&plate), Affine3A::IDENTITY, &[("Focus", cframe(Affine3A::from_translation(focus)).into())]);
		(scene.environment.clock_time, scene.environment.geographic_latitude) = (12.0, 0.0);
		scene.environment.brightness = 2.0;
		let request = ViewRequest { width: 100, height: 100, camera: CameraSpec::Current.in_scene(&scene), background: Background::Color([0.0; 3]), bloom: false, quality: Some(level), ..Default::default() };
		let (mut images, _) = studio.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		images.remove(0).rgba
	};
	let brightest = |rgba: &[u8]| rgba.as_chunks::<4>().0.iter().map(|pixel| pixel[1]).max().unwrap();
	for level in [1, 5, 9, 13, 17, 21] {
		let (near, far) = (draw(level, Vec3::Z * -10.0), draw(level, Vec3::X * 5000.0));
		let apart = near.iter().zip(&far).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
		assert!(apart <= 2, "level {level}: {apart} apart, the brightest {} by the focus and {} far from it", brightest(&near), brightest(&far));
		// (the plate is there to be compared, with the sun's highlight at the levels that light it per pixel)
		assert!(brightest(&far) > if level >= 9 { 100 } else { 0 }, "level {level}: {}", brightest(&far));
	}
}
