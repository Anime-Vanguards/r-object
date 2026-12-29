//! What Roblox's documentation states about Highlights, selection, handle adornments and the GUIs of the world, as pictures: one
//! test per rule or member it quotes. The pages are those of create.roblox.com/docs, from github.com/Roblox/creator-docs at 998990ac.

use glam::{Affine3A, Quat, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, ContentId, Enum, UDim, UDim2, Variant, Vector2, Vector3};

use super::camera::CameraSpec;
use super::documented_tests::{Studio, daylight, lit};
use super::{Background, ViewRequest};
use crate::scene::Scene;
use crate::scene::build::{ModelBuilder, PartSpec, cframe};

const SIDE: usize = 160;
/// How many studs a [`view`] spans at the world's origin, both ways.
const SPAN: f32 = 8.0;

/// A picture, its rows from the top.
struct Shot(Vec<u8>);

impl Shot {
	fn at(&self, x: usize, y: usize) -> [i32; 3] {
		let pixel = (y * SIDE + x) * 4;
		[self.0[pixel] as i32, self.0[pixel + 1] as i32, self.0[pixel + 2] as i32]
	}

	fn middle(&self) -> [i32; 3] {
		self.at(SIDE / 2, SIDE / 2)
	}

	/// The colour shown `right` and `up` studs from the middle of a [`view`].
	fn studs(&self, right: f32, up: f32) -> [i32; 3] {
		let per_stud = SIDE as f32 / SPAN;
		self.at((SIDE as f32 * 0.5 + right * per_stud) as usize, (SIDE as f32 * 0.5 - up * per_stud) as usize)
	}

	/// How far what `shown` says counts reaches, in studs from the middle: left, right, bottom, top.
	fn reach(&self, shown: impl Fn([i32; 3]) -> bool) -> [f32; 4] {
		let (mut left, mut right, mut top, mut bottom) = (SIDE, 0, SIDE, 0);
		for y in 0..SIDE {
			for x in 0..SIDE {
				if shown(self.at(x, y)) {
					(left, right, top, bottom) = (left.min(x), right.max(x + 1), top.min(y), bottom.max(y + 1));
				}
			}
		}
		assert!(right > left, "nothing shows");
		let studs = |pixels: usize| (pixels as f32 - SIDE as f32 * 0.5) * SPAN / SIDE as f32;
		[studs(left), studs(right), -studs(bottom), -studs(top)]
	}

	/// How wide and tall what is brighter than the dark is, in studs.
	fn size(&self) -> [f32; 2] {
		let [left, right, bottom, top] = self.reach(bright);
		[right - left, top - bottom]
	}

	fn count(&self, shown: impl Fn([i32; 3]) -> bool) -> usize {
		(0..SIDE * SIDE).filter(|index| shown(self.at(index % SIDE, index / SIDE))).count()
	}
}

fn bright(pixel: [i32; 3]) -> bool {
	pixel[0].max(pixel[1]).max(pixel[2]) > 60
}

fn dark(pixel: [i32; 3]) -> bool {
	pixel[0].max(pixel[1]).max(pixel[2]) < 12
}

fn looking(studio: &Studio, scene: &Scene, camera: CameraSpec, background: f32) -> Shot {
	super::plain_frames::draw();
	let request = ViewRequest { width: SIDE as u32, height: SIDE as u32, camera, background: Background::Light([background; 3]), bloom: false, gui_scale: Some(1.0), ..Default::default() };
	let (images, _) = studio.renderer.render(scene, std::slice::from_ref(&request)).unwrap();
	Shot(images[0].rgba.clone())
}

/// The scene seen from far along `from` (so that near and far look the same size), [`SPAN`] studs across, over black.
fn view(studio: &Studio, scene: &Scene, from: Vec3) -> Shot {
	view_over(studio, scene, from, 0.0)
}

fn view_over(studio: &Studio, scene: &Scene, from: Vec3, background: f32) -> Shot {
	const AWAY: f32 = 300.0;
	let fov = 2.0 * (SPAN * 0.5 / AWAY).atan().to_degrees();
	looking(studio, scene, CameraSpec::LookAt { eye: (from * AWAY).into(), target: [0.0; 3], fov }, background)
}

const FRONT: Vec3 = Vec3::NEG_Z;
/// From +X: +Z is at the left.
const SIDEWAYS: Vec3 = Vec3::X;

const WHITE: Color3 = Color3 { r: 1.0, g: 1.0, b: 1.0 };
const RED: Color3 = Color3 { r: 1.0, g: 0.0, b: 0.0 };
const GREEN: Color3 = Color3 { r: 0.0, g: 1.0, b: 0.0 };

/// A model with an unseen part of `size` at `frame`, and `adornment` on it.
fn adorned_at(frame: Affine3A, size: Vec3, adornment: InstanceBuilder) -> ModelBuilder {
	let mut model = ModelBuilder::new("Docs");
	let root = model.model;
	let target = model.part(&PartSpec { name: "Target".into(), size, cframe: frame, transparency: 1.0, ..Default::default() });
	let adornment = model.child(root, adornment.with_name("Adornment"));
	model.set(adornment, "Adornee", target);
	model
}

fn adorned(adornment: InstanceBuilder) -> ModelBuilder {
	adorned_at(Affine3A::IDENTITY, Vec3::ONE, adornment.with_property("Color3", WHITE))
}

fn in_the_dark(model: ModelBuilder) -> Scene {
	lit(model, |_| {})
}

/// A black part between a [`view`] from the front and the origin, its middle `right` studs to the right.
fn wall(model: &mut ModelBuilder, right: f32) {
	model.part(&PartSpec { name: "Wall".into(), size: Vec3::new(6.0, 7.0, 0.5), cframe: Affine3A::from_translation(Vec3::new(-right, 0.0, -20.0)), color: [0; 3], ..Default::default() });
}

fn near(got: f32, want: f32) -> bool {
	// (two pixels of a view)
	(got - want).abs() <= 2.0 * SPAN / SIDE as f32
}

// ---- Highlights

/// A grey part 4 studs across with `highlight` in it.
fn highlighted(highlight: InstanceBuilder) -> ModelBuilder {
	let mut model = ModelBuilder::new("Docs");
	let body = model.part(&PartSpec { name: "Body".into(), size: Vec3::splat(4.0), color: [120; 3], ..Default::default() });
	model.child(body, highlight);
	model
}

fn within(got: [i32; 3], want: [i32; 3], by: i32) -> bool {
	got.iter().zip(want).all(|(got, want)| (got - want).abs() <= by)
}

fn colour([r, g, b]: [i32; 3]) -> Color3 {
	Color3::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// The three colours the guide shows of FillColor and OutlineColor.
const SHOWN: [[i32; 3]; 3] = [[255, 100, 50], [0, 255, 125], [75, 150, 255]];

/// Highlight.FillColor: "Sets the Color3 value of the highlight's interior.", and the guide's FillColor = [255, 100, 50], [0, 255, 125]
/// and [75, 150, 255]: opaque, the interior is that colour.
#[test]
fn a_highlights_interior_is_its_fill_color() {
	let studio = Studio::without_an_install("world-fill-color");
	for shown in SHOWN {
		let highlight = InstanceBuilder::new("Highlight").with_property("FillColor", colour(shown)).with_property("FillTransparency", 0.0f32).with_property("OutlineTransparency", 1.0f32);
		let shot = view(&studio, &lit(highlighted(highlight), daylight), FRONT);
		for (right, up) in [(0.0, 0.0), (1.5, 1.5), (-1.5, -1.0)] {
			assert!(within(shot.studs(right, up), shown, 1), "{:?} for {shown:?}", shot.studs(right, up));
		}
		assert!(dark(shot.studs(3.0, 0.0)), "nothing past the part");
	}
}

/// Highlight.FillTransparency: "You can use this property to determine how much of the object's existing color you want viewers to see.",
/// and the guide's pictures at 0, 0.5 and 1.
#[test]
fn a_highlights_fill_transparency_shows_the_objects_colour() {
	let studio = Studio::without_an_install("world-fill-transparency");
	let shown = |color: [u8; 3], transparency: Option<f32>| {
		let mut model = ModelBuilder::new("Docs");
		let body = model.part(&PartSpec { name: "Body".into(), size: Vec3::splat(4.0), color, ..Default::default() });
		if let Some(transparency) = transparency {
			model.child(body, InstanceBuilder::new("Highlight").with_property("FillColor", colour([0, 0, 255])).with_property("FillTransparency", transparency).with_property("OutlineTransparency", 1.0f32));
		}
		view(&studio, &lit(model, daylight), FRONT).middle()
	};
	let (white, black) = ([255; 3], [0; 3]);
	assert!(within(shown(white, Some(0.0)), shown(black, Some(0.0)), 1), "at 0 none of the object's colour shows");
	assert!(within(shown(white, Some(1.0)), shown(white, None), 1), "at 1 the object alone shows");
	let (own, half) = (shown(white, None), shown(white, Some(0.5)));
	assert!((half[0] - own[0] / 2).abs() <= 2, "at 0.5 half of the object's own red {own:?} shows: {half:?}");
}

/// Highlight.FillTransparency: "Sets the visibility of the highlight's interior to ... the default value of 0 (opaque) ..."
/// Docs conflict: the page gives 0 as the default; in Studio 0.751 a Highlight whose script sets no FillTransparency shows its object
/// half through (studio-automation 3d-draw/audit-highlight/2026-12-18-144153-295adc, the blue one: 87 / 87 / 215 on the top of a part
/// that reads 174 / 173 / 176). r-object follows Studio: 0.5, and opaque only when told 0.
#[test]
fn a_highlights_fill_is_half_seen_through_by_default_as_studio_draws_it() {
	let studio = Studio::without_an_install("world-fill-default");
	let shown = |highlight: InstanceBuilder| view(&studio, &lit(highlighted(highlight.with_property("FillColor", colour([0, 0, 255]))), daylight), FRONT).middle();
	let default = shown(InstanceBuilder::new("Highlight"));
	assert_eq!(default, shown(InstanceBuilder::new("Highlight").with_property("FillTransparency", 0.5f32)));
	assert_ne!(default, shown(InstanceBuilder::new("Highlight").with_property("FillTransparency", 0.0f32)));
}

/// Highlight.OutlineColor: "Sets the Color3 value of the highlight's outline.", and the guide's three colours.
#[test]
fn a_highlights_outline_is_its_outline_color() {
	let studio = Studio::without_an_install("world-outline-color");
	for shown in SHOWN {
		let highlight = InstanceBuilder::new("Highlight").with_property("OutlineColor", colour(shown)).with_property("FillTransparency", 1.0f32);
		let shot = view(&studio, &lit(highlighted(highlight), daylight), FRONT);
		let row = (0..SIDE).filter(|&x| within(shot.at(x, SIDE / 2), shown, 2)).count();
		assert!(row >= 2, "the outline at the left and at the right is {shown:?}: {row} pixels");
		assert!(!within(shot.middle(), shown, 10), "the interior keeps the object's colour");
	}
}

/// Highlight.OutlineTransparency: "Sets the visibility of the highlight's outline to a value between 0 (opaque) and 1 (transparent)."
/// Guide: "The OutlineTransparency property sets the visibility of the highlight's outline to ... the default value of 0 (opaque) ..."
#[test]
fn a_highlights_outline_fades_from_opaque_to_invisible() {
	let studio = Studio::without_an_install("world-outline-transparency");
	let shown = |transparency: Option<f32>| {
		let mut highlight = InstanceBuilder::new("Highlight").with_property("OutlineColor", colour([0, 255, 0])).with_property("FillTransparency", 1.0f32);
		if let Some(transparency) = transparency {
			highlight = highlight.with_property("OutlineTransparency", transparency);
		}
		view(&studio, &lit(highlighted(highlight), daylight), FRONT)
	};
	let plain = view(&studio, &lit(highlighted(InstanceBuilder::new("Folder")), daylight), FRONT);
	let edge = |shot: &Shot| shot.0.as_chunks::<4>().0.iter().zip(plain.0.as_chunks::<4>().0).map(|(a, b)| i32::from(a[1]) - i32::from(b[1])).max().unwrap();
	assert!(shown(Some(1.0)).0 == plain.0, "at 1 the outline is invisible");
	assert!(shown(None).0 == shown(Some(0.0)).0, "the default is 0");
	let opaque = shown(Some(0.0)).reach(|pixel| pixel == [0, 255, 0]);
	assert!(opaque.iter().all(|stud| stud.abs() > 1.8), "at 0 an opaque outline goes all the way round: {opaque:?}");
	let (full, half) = (edge(&shown(Some(0.0))), edge(&shown(Some(0.5))));
	assert!((half - full / 2).abs() <= 3, "at 0.5 half of it: {half} of {full}");
}

/// Highlight.Adornee: "The Instance for which to apply the Highlight, used to apply the effect to an Instance outside of a child/parent
/// relationship."
#[test]
fn a_highlight_applies_to_its_adornee_not_its_parent() {
	let studio = Studio::without_an_install("world-highlight-adornee");
	let mut model = ModelBuilder::new("Docs");
	let parts = [-2.0f32, 2.0].map(|x| model.part(&PartSpec { name: format!("At{x}"), size: Vec3::splat(2.0), cframe: Affine3A::from_translation(Vec3::X * x), color: [120; 3], ..Default::default() }));
	let highlight = model.child(parts[0], InstanceBuilder::new("Highlight").with_property("FillColor", colour([0, 255, 125])).with_property("FillTransparency", 0.0f32));
	model.set(highlight, "Adornee", parts[1]);
	let mut scene = lit(model, daylight);
	let shot = view(&studio, &scene, FRONT);
	scene.highlights.clear();
	let plain = view(&studio, &scene, FRONT);
	// (from the front +X is at the left)
	assert!(within(shot.studs(-2.0, 0.0), [0, 255, 125], 1), "the adornee is highlighted");
	let (parent, own) = (shot.studs(2.0, 0.0), plain.studs(2.0, 0.0));
	assert!(parent == own && !dark(own), "the parent keeps its grey: {parent:?}, {own:?} without the highlight");
	assert!(!within(plain.studs(-2.0, 0.0), [0, 255, 125], 1), "the adornee without it");
}

/// What a green highlight shows of a part behind a wall that covers its left half.
fn half_hidden(studio: &Studio, mode: u32) -> Shot {
	let highlight = InstanceBuilder::new("Highlight")
		.with_property("FillColor", colour([0, 255, 0]))
		.with_property("FillTransparency", 0.0f32)
		.with_property("OutlineTransparency", 1.0f32)
		.with_property("DepthMode", Enum::from_u32(mode));
	let mut model = highlighted(highlight);
	wall(&mut model, -3.0);
	view(studio, &lit(model, daylight), FRONT)
}

/// Enum.HighlightDepthMode.AlwaysOnTop: "Allows the Highlight to display regardless if there are objects between the camera and the
/// highlighted object. This means the viewer is always able to see the highlight".
#[test]
fn an_always_on_top_highlight_shows_through_a_wall() {
	let shot = half_hidden(&Studio::without_an_install("world-highlight-on-top"), 0);
	for right in [-1.5, -0.5, 0.5, 1.5] {
		assert_eq!(shot.studs(right, 0.0), [0, 255, 0], "{right} studs to the right");
	}
}

/// Enum.HighlightDepthMode.Occluded: "Hides the Highlight if there are objects between the camera and the highlighted object. This means
/// the viewer is only able to see the object if there are no obstructing objects"; Highlight.DepthMode: "Controls how the Highlight
/// effect displays with respect to other objects in the world."
#[test]
fn an_occluded_highlight_is_hidden_behind_a_wall() {
	let shot = half_hidden(&Studio::without_an_install("world-highlight-occluded"), 1);
	for right in [-1.5, -0.5] {
		assert!(dark(shot.studs(right, 0.0)), "the wall shows, {right} studs to the right: {:?}", shot.studs(right, 0.0));
	}
	for right in [0.5, 1.5] {
		assert_eq!(shot.studs(right, 0.0), [0, 255, 0], "{right} studs to the right, past the wall");
	}
}

/// Highlight.Enabled: "Sets whether or not the highlight is enabled."; guide: "a disabled Highlight doesn't display".
#[test]
fn a_disabled_highlight_does_not_display() {
	let studio = Studio::without_an_install("world-highlight-enabled");
	let shown = |builder: InstanceBuilder| view(&studio, &lit(highlighted(builder), daylight), FRONT).0;
	let plain = shown(InstanceBuilder::new("Folder"));
	assert!(shown(InstanceBuilder::new("Highlight").with_property("Enabled", false)) == plain);
	assert!(shown(InstanceBuilder::new("Highlight").with_property("Enabled", true)) != plain);
}

/// Highlight: "As a performance limit, Studio only displays 255 simultaneous Highlight instances on the client at a time. If you exceed
/// this limit, the additional instances are silently ignored."; guide: "Studio only displays 255 simultaneous Highlight instances on the
/// client-side at a time. If you add more than this limit, the additional Highlight instances are silently ignored."
#[test]
fn only_255_highlights_display() {
	let studio = Studio::without_an_install("world-highlight-limit");
	let mut model = ModelBuilder::new("Docs");
	// 17 x 16 plates, 0.4 studs apart
	let at = |index: usize| ((index % 17) as f32 * 0.4 - 3.2, (index / 17) as f32 * 0.4 - 3.0);
	for index in 0..272 {
		let (right, up) = at(index);
		let body = model.part(&PartSpec { name: format!("P{index}"), size: Vec3::splat(0.3), cframe: Affine3A::from_translation(Vec3::new(-right, up, 0.0)), color: [200, 0, 0], ..Default::default() });
		model.child(body, InstanceBuilder::new("Highlight").with_property("FillColor", colour([0, 0, 255])).with_property("FillTransparency", 0.0f32).with_property("OutlineTransparency", 1.0f32));
	}
	let shot = view(&studio, &lit(model, daylight), FRONT);
	let blue = (0..272).filter(|&index| shot.studs(at(index).0, at(index).1) == [0, 0, 255]).count();
	let red = (0..272).filter(|&index| { let [r, g, b] = shot.studs(at(index).0, at(index).1); r > 60 && g < 30 && b < 30 }).count();
	assert_eq!((blue, red), (255, 17), "255 highlighted, the rest drawn without one");
}

/// Guide: "The highlight displays on the object with its default property values that create a white outline and a red tint overlay."
#[test]
fn a_default_highlight_is_a_white_outline_and_a_red_tint() {
	let studio = Studio::without_an_install("world-highlight-default");
	let shown = |builder: InstanceBuilder| view(&studio, &lit(highlighted(builder), daylight), FRONT);
	let (plain, shot) = (shown(InstanceBuilder::new("Folder")), shown(InstanceBuilder::new("Highlight")));
	let outline = shot.reach(|pixel| pixel == [255; 3]);
	assert!(outline.iter().all(|stud| (stud.abs() - 2.0).abs() < 0.2), "a white outline round the part: {outline:?}");
	let (own, tinted) = (plain.middle(), shot.middle());
	assert!(tinted[0] > own[0] + 20 && tinted[1] < own[1] - 20 && tinted[2] < own[2] - 20 && tinted[1] > 20, "a red tint the object shows through: {own:?} to {tinted:?}");
}

// ---- Adornments

/// GuiBase3d.Color3: "Sets the color of this GuiBase3d object."
#[test]
fn an_adornment_is_its_color() {
	let studio = Studio::without_an_install("world-adornment-color");
	for class in ["BoxHandleAdornment", "SphereHandleAdornment", "SurfaceSelection"] {
		for (color, shown) in [(RED, [true, false]), (GREEN, [false, true])] {
			let mut adornment = InstanceBuilder::new(class).with_property("Color3", color);
			if class == "SurfaceSelection" {
				adornment = adornment.with_property("TargetSurface", Enum::from_u32(5));
			}
			// (turned: a surface selection's bar that faces the camera shows a white highlight over its color)
			let shot = view(&studio, &in_the_dark(adorned_at(Affine3A::from_rotation_y(30f32.to_radians()), Vec3::splat(2.0), adornment)), FRONT);
			// (a surface selection is a frame round the face: its lower bar)
			let [r, g, b] = if class == "SurfaceSelection" { shot.studs(0.0, -1.0) } else { shot.middle() };
			assert_eq!([r > 120, g > 120], shown, "{class}: {r} {g} {b}");
			assert!(r.min(g).max(b) < 12, "{class}: {r} {g} {b}");
		}
	}
}

/// GuiBase3d.Transparency: "Sets the transparency of this GuiBase3d object, where 1 is invisible and 0 is fully visible."
#[test]
fn an_adornments_transparency_runs_from_visible_to_invisible() {
	let studio = Studio::without_an_install("world-adornment-transparency");
	let shown = |transparency: f32, background: f32| {
		let handle = InstanceBuilder::new("BoxHandleAdornment").with_property("Color3", RED).with_property("Size", Vector3::new(3.0, 3.0, 3.0)).with_property("Transparency", transparency);
		view_over(&studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::ONE, handle)), FRONT, background).middle()
	};
	assert_eq!(shown(0.0, 0.0), shown(0.0, 1.0), "at 0 nothing shows through");
	let gone = [0.0, 1.0].map(|background| shown(1.0, background));
	let behind = [0.0, 1.0].map(|background| view_over(&studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::ONE, InstanceBuilder::new("Folder"))), FRONT, background).middle());
	assert!(gone == behind && dark(gone[0]) && bright(gone[1]), "at 1 only what is behind it: {gone:?}, {behind:?}");
	let half = shown(0.5, 1.0);
	assert!(half[1] > 40 && half[1] < behind[1][1] - 20 && shown(0.5, 0.0)[0] > 40, "at 0.5 both: {half:?}");
}

/// GuiBase3d: "An abstract class for 3D GUI elements that are rendered in the world.": twice as far off, an adornment looks half as big.
#[test]
fn an_adornment_is_in_the_world() {
	let studio = Studio::without_an_install("world-adornment-in-world");
	let scene = in_the_dark(adorned(InstanceBuilder::new("SphereHandleAdornment").with_property("Radius", 1.0f32)));
	let [near_by, far] = [20.0f32, 40.0].map(|away| looking(&studio, &scene, CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov: 10.0 }, 0.0).size()[0]);
	assert!((near_by / far - 2.0).abs() < 0.08, "{near_by} against {far}");
}

/// PVAdornment.Adornee: "The PVInstance which this PVAdornment is attached to. An adornment will stay positioned and rotated relative to
/// its adornee, even if the adornee moves."
#[test]
fn an_adornment_moves_and_turns_with_its_adornee() {
	let studio = Studio::without_an_install("world-adornment-follows");
	let shown = |frame: Affine3A| {
		let handle = InstanceBuilder::new("BoxHandleAdornment").with_property("Color3", WHITE).with_property("Size", Vector3::new(1.0, 0.5, 0.5)).with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * 1.5)));
		view(&studio, &in_the_dark(adorned_at(frame, Vec3::ONE, handle)), FRONT).reach(bright)
	};
	// (from the front +X is at the left)
	for (frame, want) in [
		(Affine3A::IDENTITY, [-2.0, -1.0, -0.25, 0.25]),
		(Affine3A::from_translation(Vec3::new(-1.0, 1.0, 0.0)), [-1.0, 0.0, 0.75, 1.25]),
		(Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), [-0.25, 0.25, 1.0, 2.0]),
	] {
		let got = shown(frame);
		assert!(got.iter().zip(want).all(|(&got, want)| near(got, want)), "{got:?}, not {want:?}");
	}
}

/// PartAdornment.Adornee: "Sets the object to adorn to."; Handles "places 3D handles around any object that its Adornee is set to; this
/// property must be set to a 3D object for the handles to appear."
#[test]
fn handles_surround_the_part_they_adorn() {
	let studio = Studio::without_an_install("world-part-adornment");
	for class in ["Handles", "ArcHandles", "SurfaceSelection"] {
		let shown = |adorn: bool| {
			let mut model = ModelBuilder::new("Docs");
			let [holder, target] = [2.0f32, -2.0].map(|x| model.part(&PartSpec { name: format!("At{x}"), size: Vec3::splat(0.5), cframe: Affine3A::from_translation(Vec3::X * x), transparency: 1.0, ..Default::default() }));
			let handles = model.child(holder, InstanceBuilder::new(class).with_property("Color3", WHITE));
			if class == "SurfaceSelection" {
				// (its front, which the view is of)
				model.set(handles, "TargetSurface", Enum::from_u32(5));
			}
			if adorn {
				model.set(handles, "Adornee", target);
			}
			view(&studio, &in_the_dark(model), FRONT)
		};
		let [left, right, bottom, top] = shown(true).reach(bright);
		assert!((left + right - 4.0).abs() < 0.4 && (bottom + top).abs() < 0.4, "{class} stands about its adornee: {left} {right} {bottom} {top}");
		assert_eq!(shown(false).count(bright), 0, "{class} without an Adornee");
	}
}

/// InstanceAdornment.Adornee: "Since adornments are usually parented to some GUI, this property determines which Instance they are
/// adorning. They render in 3D positioned relative to the "adornee", not to their parent." (SelectionBox is the class that inherits it.)
#[test]
fn a_selection_box_stands_about_its_adornee_not_its_parent() {
	let studio = Studio::without_an_install("world-instance-adornment");
	let mut model = ModelBuilder::new("Docs");
	let [holder, target] = [2.0f32, -2.0].map(|x| model.part(&PartSpec { name: format!("At{x}"), size: Vec3::splat(1.0), cframe: Affine3A::from_translation(Vec3::X * x), transparency: 1.0, ..Default::default() }));
	let selection = model.child(holder, InstanceBuilder::new("SelectionBox").with_property("Color3", WHITE).with_property("LineThickness", 0.05f32));
	model.set(selection, "Adornee", target);
	let [left, right, bottom, top] = view(&studio, &in_the_dark(model), FRONT).reach(bright);
	assert!(near((left + right) * 0.5, 2.0) && near((bottom + top) * 0.5, 0.0), "{left} {right} {bottom} {top}");
	assert!(right - left >= 1.0 && right - left < 1.4, "as big as its adornee: {}", right - left);
}

fn selection(class: &str, surface_transparency: Option<f32>, line: f32) -> InstanceBuilder {
	let mut builder = InstanceBuilder::new(class).with_property("Color3", RED).with_property("SurfaceColor3", GREEN);
	if class == "SelectionBox" {
		builder = builder.with_property("LineThickness", line);
	}
	if let Some(transparency) = surface_transparency {
		builder = builder.with_property("SurfaceTransparency", transparency);
	}
	builder
}

/// SelectionBox.LineThickness: "If set to 0, the outline will not be visible at all."
#[test]
fn a_selection_box_without_thickness_has_no_outline() {
	let studio = Studio::without_an_install("world-line-thickness");
	let shown = |line: f32| view(&studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::splat(3.0), selection("SelectionBox", None, line))), FRONT).count(bright);
	assert_eq!(shown(0.0), 0);
	assert!(shown(0.1) > 0 && shown(0.3) > shown(0.1), "a thicker one covers more");
}

// Studio's outline extends the same distance outwards and inwards (studio-public-api
// 3d-draw/audit-adornments/2026-12-18-212044-2ad372, LineThickness 0.3 about a 3-stud part).
fn check_outlines(name: &str, check: impl Fn(Shot, f32, f32)) {
	let studio = Studio::without_an_install(name);
	for (side, line) in [(3.0f32, 0.3f32), (3.0, 0.6), (5.0, 0.3)] {
		let shot = view(&studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::splat(side), selection("SelectionBox", None, line))), FRONT);
		check(shot, side * 0.5, line);
	}
}

/// SelectionBox.LineThickness: "Determines the thickness of the boxes outlines, in studs."
/// https://create.roblox.com/docs/reference/engine/classes/SelectionBox#LineThickness
#[test]
fn a_selection_boxs_line_thickness_is_in_studs() {
	check_outlines("world-line-studs", |shot, edge, line| {
		assert!(shot.reach(bright).iter().zip([-1.0f32, 1.0, -1.0, 1.0]).all(|(&got, way)| near(got, way * (edge + line))), "{line} beyond {edge}: {:?}", shot.reach(bright));
	});
}

/// SelectionBox.LineThickness: "LineThickness determines the thickness of the box's outlines, measured in studs."
/// https://create.roblox.com/docs/reference/engine/classes/SelectionBox#LineThickness
#[test]
fn a_selection_boxs_outline_reaches_its_thickness_in_over_the_face() {
	check_outlines("world-line-inside", |shot, edge, line| {
		assert!(bright(shot.studs(edge - line + 0.1, 0.0)) && !bright(shot.studs(edge - line - 0.1, 0.0)), "{line} inside {edge}");
	});
}

/// A selection of a 3-stud part, over black or white.
fn selected(studio: &Studio, class: &str, surface_transparency: Option<f32>, background: f32) -> Shot {
	view_over(studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::splat(3.0), selection(class, surface_transparency, 0.1))), FRONT, background)
}

fn outline([r, g, _]: [i32; 3]) -> bool {
	r > 60 && g < r / 2
}

fn surface_color(class: &str) {
	let studio = Studio::without_an_install(&format!("world-surface-color-{class}"));
	let shot = selected(&studio, class, Some(0.0), 0.0);
	let [r, g, b] = shot.middle();
	assert!(g > 120 && r.max(b) < 12, "the surface is SurfaceColor3: {r} {g} {b}");
	assert!(shot.count(outline) > 20, "the outline is Color3");
}

fn surface_transparency(class: &str) {
	let studio = Studio::without_an_install(&format!("world-surface-transparency-{class}"));
	// (off the middle, where a sphere has its rings, and inside a sphere's outline)
	let inside = |transparency: Option<f32>, background: f32| selected(&studio, class, transparency, background).studs(0.35, 0.25);
	assert!(dark(inside(None, 0.0)) && dark(inside(Some(1.0), 0.0)), "invisible at 1, the default");
	assert_eq!(inside(Some(0.0), 0.0), inside(Some(0.0), 1.0), "at 0 nothing shows through");
	let (over_black, over_white) = (inside(Some(0.5), 0.0), inside(Some(0.5), 1.0));
	assert!(over_black[1] > 40 && over_white[0] > over_black[0] + 60, "at 0.5 what is behind shows through: {over_black:?} and {over_white:?}");
	for transparency in [None, Some(0.0)] {
		assert!(selected(&studio, class, transparency, 0.0).count(outline) > 20, "the outline has a transparency of its own");
	}
}

/// SelectionBox.SurfaceColor3: "SurfaceColor3 determines the color of the box's surfaces. See also Color3, a property of the superclass
/// GuiBase3d which controls the color of the outline rather than the surface faces."
#[test]
fn a_selection_boxs_surfaces_have_their_own_color() {
	surface_color("SelectionBox");
}

/// SelectionSphere.SurfaceColor3: "SurfaceColor3 determines the color of the sphere's surface. See also Color3, a property of the
/// superclass GuiBase3d which controls the color of the outline rather than the surface faces."
#[test]
fn a_selection_spheres_surface_has_its_own_color() {
	surface_color("SelectionSphere");
}

/// SelectionBox.SurfaceTransparency: "determines the transparency of the box's surfaces", as a part's does. "By
/// default, this property is 1 which causes the surfaces to be invisible. See also Transparency, a property of the superclass GuiBase3d
/// which controls the transparency of the outline rather than the surfaces."
#[test]
fn a_selection_boxs_surfaces_have_their_own_transparency() {
	surface_transparency("SelectionBox");
}

/// SelectionSphere.SurfaceTransparency: "determines the transparency of the sphere's surface", as a part's
/// does. "By default, this property is 1 which causes the surfaces to be invisible."
#[test]
fn a_selection_spheres_surface_has_its_own_transparency() {
	surface_transparency("SelectionSphere");
}

const SIDES: [Vec3; 6] = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z];

/// Along a side, a hair off it: straight up and straight down have no up vector of their own.
fn facing_side(side: Vec3) -> Vec3 {
	(side + Vec3::splat(0.01)).normalize()
}

/// SurfaceSelection.TargetSurface: "Sets which side the SurfaceSelection will appear on, on the adorned BasePart." The sides, in the order
/// of NormalId: +X, +Y, +Z, -X, -Y, -Z.
#[test]
fn a_surface_selection_appears_on_its_target_surface() {
	let studio = Studio::without_an_install("world-target-surface");
	for (target, _) in SIDES.iter().enumerate() {
		let mut model = ModelBuilder::new("Docs");
		let root = model.model;
		let body = model.part(&PartSpec { name: "Body".into(), size: Vec3::new(2.0, 3.0, 4.0), color: [0; 3], ..Default::default() });
		let selection = model.child(root, InstanceBuilder::new("SurfaceSelection").with_property("Color3", WHITE).with_property("TargetSurface", Enum::from_u32(target as u32)));
		model.set(selection, "Adornee", body);
		let scene = in_the_dark(model);
		// the frame, 0.4 studs wide on the face's edges (scene::adornments), covers 0.8 x (a + b) studs² of an a x b face; from the
		// opposite side only the 0.2 that stands past the body's outline shows, from a side next to it one bar (by count: the top
		// and bottom views are turned 45 degrees)
		let across = Vec3::new(2.0, 3.0, 4.0).element_sum() - Vec3::new(2.0, 3.0, 4.0)[target % 3];
		let per_stud = (SIDE as f32 / SPAN).powi(2);
		for (index, side) in SIDES.into_iter().enumerate() {
			let shot = view(&studio, &scene, facing_side(side));
			let framed = shot.count(bright) as f32 > 0.8 * 0.8 * across * per_stud && !bright(shot.middle());
			assert_eq!(framed, index == target, "side {target} from {side}: {} pixels", shot.count(bright));
		}
	}
}

/// Enum.AdornCullingMode.Never: "Never culls adornment. Adornment is always visible."
#[test]
fn an_adornment_never_culled_shows_at_any_distance() {
	let studio = Studio::without_an_install("world-never-culled");
	for away in [50.0f32, 2_000.0, 20_000.0] {
		let handle = InstanceBuilder::new("SphereHandleAdornment").with_property("Radius", 1.0f32).with_property("AdornCullingMode", Enum::from_u32(1));
		let fov = 2.0 * (4.0f32 / away).atan().to_degrees();
		let shot = looking(&studio, &in_the_dark(adorned(handle)), CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov }, 0.0);
		assert!(bright(shot.middle()), "from {away} studs");
	}
}

fn check_culling(name: &str, width: impl Fn(f32) -> f32) {
	let studio = Studio::without_an_install(name);
	for away in [10.0f32, 200.0, 2_000.0] {
		let across = width(away);
		let shot = |mode: Option<u32>| {
			let mut handle = InstanceBuilder::new("BoxHandleAdornment").with_property("Size", Vector3::new(across, across, across)).with_property("Color3", WHITE);
			if let Some(mode) = mode {
				handle = handle.with_property("AdornCullingMode", Enum::from_u32(mode));
			}
			looking(&studio, &in_the_dark(adorned(handle)), CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov: 5.0 }, 0.0)
		};
		let (default, automatic, never) = (shot(None), shot(Some(0)), shot(Some(1)));
		assert!(never.count(|pixel| pixel[0] > 12) > 0, "{across} studs from {away}");
		assert!(automatic.0 == never.0 && default.0 == never.0, "{across} studs from {away}");
	}
}

/// HandleAdornment.AdornCullingMode: at a fixed apparent size, changing the distance alone leaves the same boxes visible
/// with Automatic and Never, from 10 to 2000 studs in Studio 0.751
/// (studio-automation 3d-draw/world-adorn-culling/2026-12-18-144153-944b23).
#[test]
fn an_adornments_distance_alone_does_not_cull_it() {
	check_culling("world-distance-culling", |away| away / 20.0);
}

/// AdornCullingMode.Automatic (HandleAdornment.AdornCullingMode) draws the same one-stud boxes as Never in Studio 0.751,
/// from 10 to 2000 studs away and down to a pixel
/// (studio-automation 3d-draw/world-adorn-culling/2026-12-18-144153-944b23, three takes alike).
#[test]
fn an_adornment_culled_automatically_shows_wherever_one_never_culled_does() {
	check_culling("world-automatic-culling", |_| 1.0);
}

/// HandleAdornment.CFrame: "CFrame position and rotation relative to its PVAdornment.Adornee, applied after any translations due to
/// SizeRelativeOffset."
#[test]
fn a_handles_cframe_places_and_turns_it_after_its_offset() {
	let studio = Studio::without_an_install("world-handle-cframe");
	let turned = Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0)) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2);
	let handle = InstanceBuilder::new("BoxHandleAdornment")
		.with_property("Color3", WHITE)
		.with_property("Size", Vector3::new(2.0, 0.5, 0.5))
		.with_property("SizeRelativeOffset", Vector3::new(1.0, 0.0, 0.0))
		.with_property("CFrame", cframe(turned));
	// the adornee is 4 studs wide: to its +X side, 2 studs to the left as seen from the front, then a stud up, the box upright
	let got = view(&studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::new(4.0, 1.0, 1.0), handle)), FRONT).reach(bright);
	assert!(got.iter().zip([-2.25, -1.75, 0.0, 2.0]).all(|(&got, want)| near(got, want)), "{got:?}");
}

/// HandleAdornment.SizeRelativeOffset: "By default, an adornment draws in the center of its Adornee, but this property shifts the
/// adornment's relative position based on the adornee's" size.
#[test]
fn a_handle_stands_in_its_adornees_centre_until_offset_by_its_size() {
	let studio = Studio::without_an_install("world-size-relative-offset");
	let middle = |width: f32, offset: Option<f32>| {
		let mut handle = InstanceBuilder::new("SphereHandleAdornment").with_property("Color3", WHITE).with_property("Radius", 0.5f32);
		if let Some(offset) = offset {
			handle = handle.with_property("SizeRelativeOffset", Vector3::new(offset, 0.0, 0.0));
		}
		let [left, right, bottom, top] = view(&studio, &in_the_dark(adorned_at(Affine3A::from_translation(Vec3::Y), Vec3::new(width, 1.0, 1.0), handle)), FRONT).reach(bright);
		[(left + right) * 0.5, (bottom + top) * 0.5]
	};
	for (width, offset, right) in [(4.0, None, 0.0), (4.0, Some(1.0), -2.0), (6.0, Some(1.0), -3.0), (6.0, Some(-0.5), 1.5)] {
		let [x, y] = middle(width, offset);
		assert!(near(x, right) && near(y, 1.0), "{offset:?} on {width} studs: {x} {y}");
	}
}

/// HandleAdornment.ZIndex: "Only applies if AlwaysOnTop is true and determines the draw order of this HandleAdornment relative to other
/// adornments."; "setting ZIndex to -1 or AlwaysOnTop to false will cause the adornment to appear either in front of or behind other
/// adornments and objects based on their relative position in the 3D space."
#[test]
fn a_z_index_orders_only_adornments_always_on_top() {
	let studio = Studio::without_an_install("world-z-index");
	let nearer_shows = |on_top: bool, near: i32, far: i32| {
		let mut model = ModelBuilder::new("Docs");
		let root = model.model;
		let target = model.part(&PartSpec { name: "Target".into(), transparency: 1.0, ..Default::default() });
		for (z, index, color) in [(-2.0f32, near, RED), (2.0, far, GREEN)] {
			let handle = InstanceBuilder::new("BoxHandleAdornment")
				.with_property("Color3", color)
				.with_property("Size", Vector3::new(2.0, 2.0, 0.5))
				.with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Z * z)))
				.with_property("AlwaysOnTop", on_top)
				.with_property("ZIndex", index);
			let handle = model.child(root, handle);
			model.set(handle, "Adornee", target);
		}
		let [r, g, _] = view(&studio, &in_the_dark(model), FRONT).middle();
		assert!((r > 120) != (g > 120), "{r} {g}");
		r > 120
	};
	assert!(nearer_shows(true, 2, 1) && !nearer_shows(true, 1, 2), "AlwaysOnTop: the higher ZIndex");
	assert!(nearer_shows(false, 2, 1) && nearer_shows(false, 1, 2), "not AlwaysOnTop: the nearer one");
	assert!(nearer_shows(true, -1, -1), "ZIndex -1: the nearer one");
}

/// How wide and tall a handle is from the front, and from the side, in studs.
fn measured(studio: &Studio, handle: InstanceBuilder) -> [f32; 4] {
	let scene = in_the_dark(adorned(handle));
	let [[width, height], [depth, side_height]] = [FRONT, SIDEWAYS].map(|from| view(studio, &scene, from).size());
	[width, height, depth, side_height]
}

type Sized<'a> = (&'a [(&'a str, Variant)], [f32; 3]);

fn sized(class: &str, cases: &[Sized]) {
	let studio = Studio::without_an_install(&format!("world-size-{class}"));
	for (properties, [x, y, z]) in cases {
		let handle = properties.iter().fold(InstanceBuilder::new(class), |handle, (name, value)| handle.with_property(*name, value.clone()));
		let got = measured(&studio, handle);
		assert!(got.iter().zip([*x, *y, *z, *y]).all(|(&got, want)| near(got, want)), "{class} {properties:?}: {got:?}, not {x} x {y} x {z}");
	}
}

/// BoxHandleAdornment.Size: "The size of the adornment in studs."
#[test]
fn a_box_handle_is_its_size_in_studs() {
	sized("BoxHandleAdornment", &[(&[("Size", Vector3::new(3.0, 2.0, 1.0).into())], [3.0, 2.0, 1.0]), (&[("Size", Vector3::new(1.0, 4.0, 5.0).into())], [1.0, 4.0, 5.0])]);
}

/// SphereHandleAdornment.Radius: "The radius of the sphere adornment in studs."
#[test]
fn a_sphere_handle_is_its_radius_in_studs() {
	sized("SphereHandleAdornment", &[(&[("Radius", 1.0f32.into())], [2.0; 3]), (&[("Radius", 2.5f32.into())], [5.0; 3])]);
}

/// ConeHandleAdornment.Radius: "The radius of the cone adornment in studs."; ConeHandleAdornment.Height: "The height of the cone
/// adornment in studs."
#[test]
fn a_cone_handle_is_its_radius_and_height_in_studs() {
	sized("ConeHandleAdornment", &[(&[("Radius", 1.0f32.into()), ("Height", 3.0f32.into())], [2.0, 2.0, 3.0]), (&[("Radius", 2.0f32.into()), ("Height", 1.0f32.into())], [4.0, 4.0, 1.0])]);
}

/// CylinderHandleAdornment.Radius: "The radius of the cylinder adornment in studs."; CylinderHandleAdornment.Height: "The height of the
/// cylinder adornment in studs."
#[test]
fn a_cylinder_handle_is_its_radius_and_height_in_studs() {
	sized("CylinderHandleAdornment", &[(&[("Radius", 1.0f32.into()), ("Height", 3.0f32.into())], [2.0, 2.0, 3.0]), (&[("Radius", 2.0f32.into()), ("Height", 1.0f32.into())], [4.0, 4.0, 1.0])]);
}

/// PyramidHandleAdornment.Size: "The size of the pyramid adornment's base in studs."; PyramidHandleAdornment.Height: "The height of the
/// pyramid adornment in studs."
#[test]
fn a_pyramid_handle_is_its_size_and_height_in_studs() {
	sized("PyramidHandleAdornment", &[(&[("Size", 2.0f32.into()), ("Height", 3.0f32.into())], [2.0, 2.0, 3.0]), (&[("Size", 4.0f32.into()), ("Height", 1.0f32.into())], [4.0, 4.0, 1.0])]);
}

/// LineHandleAdornment.Length: "The length of the line in studs."
#[test]
fn a_line_handle_is_its_length_in_studs() {
	let studio = Studio::without_an_install("world-line-length");
	for length in [1.0f32, 3.0] {
		let scene = in_the_dark(adorned(InstanceBuilder::new("LineHandleAdornment").with_property("Length", length).with_property("Thickness", 4.0f32)));
		let [width, _] = view(&studio, &scene, SIDEWAYS).size();
		assert!(near(width, length), "{width} for {length} studs");
	}
}

/// What AdornShading says of a handle of this class: lit or not, behind a wall or not.
fn shaded(class: &str) {
	let studio = Studio::without_an_install(&format!("world-shading-{class}"));
	let shown = |shading: Option<u32>, on_top: bool, behind: bool, light: f32| {
		let mut handle = InstanceBuilder::new(class).with_property("AlwaysOnTop", on_top).with_property("ZIndex", 1i32);
		handle = match class {
			"BoxHandleAdornment" => handle.with_property("Size", Vector3::new(3.0, 3.0, 3.0)),
			"PyramidHandleAdornment" => handle.with_property("Size", 3.0f32).with_property("Height", 3.0f32),
			"SphereHandleAdornment" => handle.with_property("Radius", 1.5f32),
			_ => handle.with_property("Radius", 1.5f32).with_property("Height", 3.0f32),
		};
		if let Some(shading) = shading {
			handle = handle.with_property("Shading", Enum::from_u32(shading));
		}
		let mut model = adorned(handle);
		if behind {
			wall(&mut model, 0.0);
		}
		// (a little off the axis: a cone and a pyramid show their sides there)
		view(&studio, &lit(model, |environment| environment.ambient = Vec3::splat(light)), FRONT).studs(0.3, 0.3)
	};
	// (in the dark, in the light, behind a wall in the light)
	let samples = |shading: Option<u32>, on_top: bool| [shown(shading, on_top, false, 0.0), shown(shading, on_top, false, 0.5), shown(shading, on_top, true, 0.5)];
	let drawn = |shading, on_top| {
		let [dark, light, behind] = samples(shading, on_top);
		// (an XRay handle shows half through the wall, and half of a lit white one is past 30: scene::adornments)
		(bright(dark), bright(light), behind.into_iter().max() > Some(30))
	};
	assert_eq!(drawn(None, false), (true, true, false), "the default: unlit and occluded");
	assert_eq!(drawn(Some(0), false), (true, true, false), "Default");
	assert_eq!(drawn(Some(1), false), (false, true, false), "Shaded: lit and occluded");
	assert_eq!(drawn(Some(2), false), (true, true, true), "XRay: unlit, through the wall");
	assert_eq!(drawn(Some(3), false), (false, true, true), "XRayShaded: lit, through the wall");
	assert_eq!(drawn(Some(4), false), (true, true, true), "AlwaysOnTop: unlit, on top");
	assert_eq!(drawn(Some(0), true), (true, true, true), "the legacy property on a Default one");
	for shading in 1..=4 {
		// A brighter XRay or AlwaysOnTop pixel can still clear the same visibility threshold.
		assert_eq!(samples(Some(shading), true), samples(Some(shading), false), "the legacy property does nothing with Shading {shading}");
	}
}

/// BoxHandleAdornment.Shading: "Shading selects the material and render pass used to draw the box, using a value of the Enum.AdornShading
/// enum. It defaults to Default, which draws the box unlit and occluded by scene geometry like an ordinary world object. Shaded and
/// XRayShaded light the box with the scene's lighting instead of drawing it unlit, while XRay and XRayShaded draw the box through geometry
/// that would otherwise occlude it. AlwaysOnTop draws the box on top of everything else with no depth testing. The legacy AlwaysOnTop
/// property only takes effect while Shading is Default".
#[test]
fn a_box_handles_shading_picks_its_pass() {
	shaded("BoxHandleAdornment");
}

/// SphereHandleAdornment.Shading: "Shading selects the material and render pass used to draw the sphere, via Enum.AdornShading. It defaults
/// to Enum.AdornShading.Default, which draws the sphere unlit and occluded by scene geometry like an ordinary world object. The legacy
/// HandleAdornment.AlwaysOnTop property only takes effect while Shading is Enum.AdornShading.Default; any other Shading value determines
/// the render pass on its own."
#[test]
fn a_sphere_handles_shading_picks_its_pass() {
	shaded("SphereHandleAdornment");
}

/// ConeHandleAdornment.Shading: "Selects the material and render pass used to draw the cone via Enum.AdornShading. Defaults to Default,
/// which draws the cone unlit and occluded by scene geometry. The legacy HandleAdornment.AlwaysOnTop property only applies while Shading
/// is Default; any other value controls the render pass on its own."
#[test]
fn a_cone_handles_shading_picks_its_pass() {
	shaded("ConeHandleAdornment");
}

/// CylinderHandleAdornment.Shading: "Shading selects the material and render pass used to draw the cylinder, using a value of the
/// Enum.AdornShading enum. It defaults to Default, which draws the cylinder unlit and occluded by scene geometry like an ordinary world
/// object. The legacy HandleAdornment.AlwaysOnTop property only takes effect while Shading is Default; any other Shading value determines
/// the render pass on its own."
#[test]
fn a_cylinder_handles_shading_picks_its_pass() {
	shaded("CylinderHandleAdornment");
}

/// PyramidHandleAdornment.Shading: "An Enum.AdornShading value that selects the material and render pass used to draw the pyramid. Defaults
/// to Default, which draws the pyramid unlit and occluded by scene geometry like an ordinary world object. The legacy
/// HandleAdornment.AlwaysOnTop property only takes effect while Shading is Default; any other Shading value determines the render pass on
/// its own."
#[test]
fn a_pyramid_handles_shading_picks_its_pass() {
	shaded("PyramidHandleAdornment");
}

/// Whether the inside of a handle of this class shows to a camera in it, as DoubleSided says.
fn both_faces(class: &str) {
	let studio = Studio::without_an_install(&format!("world-double-sided-{class}"));
	let inside = |double_sided: bool| {
		let mut handle = InstanceBuilder::new(class).with_property("DoubleSided", double_sided);
		handle = match class {
			"BoxHandleAdornment" => handle.with_property("Size", Vector3::new(8.0, 8.0, 8.0)),
			"PyramidHandleAdornment" => handle.with_property("Size", 8.0f32).with_property("Height", 8.0f32),
			"SphereHandleAdornment" => handle.with_property("Radius", 4.0f32),
			_ => handle.with_property("Radius", 4.0f32).with_property("Height", 8.0f32),
		};
		// (a cone and a pyramid run from their base at the adornee to their point 8 studs off along -Z)
		let eye = if matches!(class, "ConeHandleAdornment" | "PyramidHandleAdornment") { Vec3::NEG_Z * 2.0 } else { Vec3::ZERO };
		let scene = in_the_dark(adorned(handle));
		[Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|to| bright(looking(&studio, &scene, CameraSpec::LookAt { eye: eye.into(), target: (eye + to).into(), fov: 20.0 }, 0.0).middle()))
	};
	assert_eq!(inside(false), [false; 4], "{class}: one side only");
	assert_eq!(inside(true), [true; 4], "{class}: both sides");
}

/// BoxHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_box_handle_shows_from_inside() {
	both_faces("BoxHandleAdornment");
}

/// SphereHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_sphere_handle_shows_from_inside() {
	both_faces("SphereHandleAdornment");
}

/// ConeHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_cone_handle_shows_from_inside() {
	both_faces("ConeHandleAdornment");
}

/// CylinderHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_cylinder_handle_shows_from_inside() {
	both_faces("CylinderHandleAdornment");
}

/// PyramidHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_pyramid_handle_shows_from_inside() {
	both_faces("PyramidHandleAdornment");
}

/// ConeHandleAdornment.Hollow: "Determines whether the cone is drawn as a hollow shell rather than a solid, capped cone."; "when false, the
/// default, it is drawn as a solid, capped cone." Seen from its base, what is inside a hollow one shows, and nothing in a capped one.
#[test]
fn a_cone_handle_is_capped_unless_hollow() {
	let studio = Studio::without_an_install("world-cone-hollow");
	let shown = |hollow: Option<bool>| {
		let mut cone = InstanceBuilder::new("ConeHandleAdornment").with_property("Color3", RED).with_property("Radius", 2.0f32).with_property("Height", 4.0f32);
		if let Some(hollow) = hollow {
			cone = cone.with_property("Hollow", hollow);
		}
		let mut model = adorned_at(Affine3A::IDENTITY, Vec3::ONE, cone);
		let root = model.model;
		let target = model.part(&PartSpec { name: "Inner".into(), cframe: Affine3A::from_translation(Vec3::NEG_Z), transparency: 1.0, ..Default::default() });
		let ball = model.child(root, InstanceBuilder::new("SphereHandleAdornment").with_property("Color3", GREEN).with_property("Radius", 0.5f32));
		model.set(ball, "Adornee", target);
		let [r, g, _] = view(&studio, &in_the_dark(model), Vec3::Z).middle();
		(r > 120, g > 120)
	};
	assert_eq!(shown(Some(true)), (false, true), "hollow: the ball inside shows through the open base");
	assert_eq!(shown(Some(false)), (true, false), "capped: the base covers it");
	assert_eq!(shown(None), (true, false), "capped by default");
}

/// The shares a cylinder 2 studs in radius covers, seen along its axis, of the ring from 1 to 2 studs and of the disc inside it.
fn cylinder_shares(studio: &Studio, angle: f32, inner: f32) -> [f32; 2] {
	let cylinder = InstanceBuilder::new("CylinderHandleAdornment").with_property("Radius", 2.0f32).with_property("Height", 1.0f32).with_property("Angle", angle).with_property("InnerRadius", inner);
	let shot = view(studio, &in_the_dark(adorned(cylinder)), FRONT);
	let (mut ring, mut hole) = ([0, 0], [0, 0]);
	for y in 0..SIDE {
		for x in 0..SIDE {
			let from_middle = (x as f32 + 0.5 - SIDE as f32 * 0.5).hypot(y as f32 + 0.5 - SIDE as f32 * 0.5) * SPAN / SIDE as f32;
			let shown = bright(shot.at(x, y)) as usize;
			if from_middle < 0.95 {
				hole = [hole[0] + shown, hole[1] + 1];
			} else if from_middle > 1.05 && from_middle < 1.95 {
				ring = [ring[0] + shown, ring[1] + 1];
			}
		}
	}
	[ring, hole].map(|[shown, all]| shown as f32 / all as f32)
}

/// CylinderHandleAdornment.InnerRadius: "The inner radius with which to render a hollow cylinder, in studs. For example, if Radius is 2 and
/// InnerRadius is 1, the adornment will be a hollow cylinder with a "wall thickness" of 1 stud."
#[test]
fn a_cylinder_handles_inner_radius_is_its_hole() {
	let studio = Studio::without_an_install("world-inner-radius");
	assert_eq!(cylinder_shares(&studio, 360.0, 1.0), [1.0, 0.0], "a wall of 1 stud about an empty hole");
	assert_eq!(cylinder_shares(&studio, 360.0, 0.0), [1.0, 1.0], "a solid one has none");
}

/// CylinderHandleAdornment.Angle: "This property can be combined with InnerRadius to render a sector of a hollow cylinder."
/// CylinderHandleAdornment.InnerRadius: "This property can be combined with Angle to render a sector of a hollow cylinder."
#[test]
fn a_cylinder_handle_can_be_a_sector_of_a_hollow_one() {
	let studio = Studio::without_an_install("world-hollow-sector");
	for (angle, share) in [(90.0, 0.25), (180.0, 0.5), (270.0, 0.75)] {
		let [wall, hole] = cylinder_shares(&studio, angle, 1.0);
		assert!((wall - share).abs() < 0.02 && hole == 0.0, "{angle} degrees: {wall} of the wall, {hole} of the hole");
	}
}

/// A picture left half red, right half green.
fn halves(studio: &Studio) -> ContentId {
	let pixels: Vec<[u8; 4]> = (0..256).map(|index| if index % 16 < 8 { [255, 0, 0, 255] } else { [0, 255, 0, 255] }).collect();
	studio.image("halves.dds", 16, &pixels)
}

/// ImageHandleAdornment.Image: "The image to draw for the adornment."; ImageHandleAdornment.Size: "The size of the image in studs."
#[test]
fn an_image_handle_draws_its_image_at_its_size() {
	let studio = Studio::without_an_install("world-image-handle");
	let image = halves(&studio);
	let handle = InstanceBuilder::new("ImageHandleAdornment").with_property("Image", image).with_property("Size", Vector2::new(4.0, 2.0)).with_property("DoubleSided", true);
	let shot = view(&studio, &lit(adorned(handle), daylight), FRONT);
	let [width, height] = shot.size();
	assert!(near(width, 4.0) && near(height, 2.0), "{width} x {height}");
	let halves = [shot.studs(-1.0, 0.0), shot.studs(1.0, 0.0)].map(|[r, g, _]| (r > 60, g > 60));
	assert!(halves == [(true, false), (false, true)] || halves == [(false, true), (true, false)], "a red and a green half: {halves:?}");
}

/// ImageHandleAdornment.DoubleSided: "This property determines whether to render both faces of polygons in the adornment."
#[test]
fn a_double_sided_image_handle_shows_from_both_sides() {
	let studio = Studio::without_an_install("world-image-double-sided");
	let image = studio.flat("white.dds", [255; 4]);
	let shown = |double_sided: bool| {
		let handle = InstanceBuilder::new("ImageHandleAdornment").with_property("Image", image.clone()).with_property("Size", Vector2::new(4.0, 4.0)).with_property("DoubleSided", double_sided);
		let scene = lit(adorned(handle), daylight);
		[Vec3::NEG_Z, Vec3::Z].into_iter().filter(|&from| bright(view(&studio, &scene, from).middle())).count()
	};
	assert_eq!((shown(false), shown(true)), (1, 2));
}

/// ImageHandleAdornment.DoubleSided, of an image over the finished picture (AlwaysOnTop, ZIndex 1): it shows from one side or from both,
/// and only the face one looks at covers what is behind: half of it at Transparency 0.5.
#[test]
fn an_image_handle_on_top_shows_one_face_at_a_time() {
	let studio = Studio::without_an_install("world-image-on-top-sides");
	let image = studio.flat("white.dds", [255; 4]);
	let shown = |double_sided: bool| {
		let handle = InstanceBuilder::new("ImageHandleAdornment").with_property("Image", image.clone()).with_property("Size", Vector2::new(4.0, 4.0)).with_property("DoubleSided", double_sided);
		let scene = lit(adorned(handle.with_property("AlwaysOnTop", true).with_property("ZIndex", 1i32).with_property("Transparency", 0.5f32)), daylight);
		[Vec3::NEG_Z, Vec3::Z].map(|from| view(&studio, &scene, from).middle()[0])
	};
	let half = |red: &i32| (115..=135).contains(red);
	let (one, both) = (shown(false), shown(true));
	assert!(one.iter().filter(|red| half(red)).count() == 1 && one.iter().any(|&red| red < 12), "one side: {one:?}");
	assert!(both.iter().all(half), "both sides: {both:?}");
}

/// ImageHandleAdornment.ImageContent: "It is the backing content for ImageHandleAdornment.Image and defaults to
/// rbxasset://textures/SurfacesDefault.png."
#[test]
fn an_image_handle_without_an_image_draws_the_default_one() {
	let drawn = |handle: InstanceBuilder| in_the_dark(adorned(handle)).parts.iter().flat_map(|part| part.decals.iter().map(|decal| decal.texture.clone())).collect::<Vec<_>>();
	assert_eq!(drawn(InstanceBuilder::new("ImageHandleAdornment")), ["rbxasset://textures/SurfacesDefault.png"]);
	assert_eq!(drawn(InstanceBuilder::new("ImageHandleAdornment").with_property("ImageContent", rbx_dom_weak::types::Content::from_uri("rbxassetid://5"))), ["rbxassetid://5"]);
}

fn wireframe(lines: &str) -> InstanceBuilder {
	InstanceBuilder::new("WireframeHandleAdornment").with_property(crate::scene::adornments::WIRE_LINES, lines)
}

/// WireframeHandleAdornment.Thickness: "This property determines the thickness of the wireframe adornment's lines in pixels. Note that this
/// visual thickness does not change relative to the adornment's distance from the viewer's camera."
#[test]
fn a_wireframes_lines_are_as_many_pixels_wide_at_any_distance() {
	let studio = Studio::without_an_install("world-wireframe-thickness");
	for thickness in [3.0f32, 8.0] {
		let scene = in_the_dark(adorned(wireframe(&format!("0 -300 0 0 300 0 1 1 1 0 {thickness}"))));
		for away in [10.0f32, 80.0] {
			let shot = looking(&studio, &scene, CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov: 40.0 }, 0.0);
			let wide = (0..SIDE).filter(|&x| shot.at(x, SIDE / 2)[0] > 110).count() as f32;
			assert!((wide - thickness).abs() <= 1.0, "{wide} pixels for {thickness}, {away} studs off");
		}
	}
}

/// WireframeHandleAdornment.Scale: "a scale of Vector3.new(1, 2, 1) will scale the adornment twice its normal size on the Y axis while
/// keeping the X and Z axes unchanged."
#[test]
fn a_wireframes_scale_stretches_each_axis() {
	let studio = Studio::without_an_install("world-wireframe-scale");
	let cross = "-1 0 0 1 0 0 1 1 1 0 2\n0 -1 0 0 1 0 1 1 1 0 2\n0 0 -1 0 0 1 1 1 1 0 2";
	for (scale, [x, y, z]) in [(Vector3::new(1.0, 1.0, 1.0), [2.0, 2.0, 2.0]), (Vector3::new(1.0, 2.0, 1.0), [2.0, 4.0, 2.0])] {
		let got = measured(&studio, wireframe(cross).with_property("Scale", scale));
		assert!(got.iter().zip([x, y, z, y]).all(|(&got, want)| near(got, want)), "{scale:?}: {got:?}");
	}
}

/// How many pixels wide the one handle of a part's top face is a fifth of the way up, and four fifths.
fn top_handle(studio: &Studio, style: Option<u32>) -> (f32, f32) {
	let mut handles = InstanceBuilder::new("Handles").with_property("Color3", WHITE).with_property("Faces", rbx_dom_weak::types::Faces::TOP);
	if let Some(style) = style {
		handles = handles.with_property("Style", Enum::from_u32(style));
	}
	let shot = view(studio, &in_the_dark(adorned_at(Affine3A::IDENTITY, Vec3::ONE, handles)), FRONT);
	let [_, _, bottom, top] = shot.reach(bright);
	let wide = |share: f32| {
		let up = bottom + (top - bottom) * share;
		(0..SIDE).filter(|&x| bright(shot.at(x, (SIDE as f32 * 0.5 - up * SIDE as f32 / SPAN) as usize))).count() as f32
	};
	(wide(0.2), wide(0.8))
}

/// Enum.HandlesStyle.Resize: "Renders Handles as sphere shapes for resizing an adornee along its face axes (the default style)."
#[test]
fn resize_handles_are_spheres() {
	let studio = Studio::without_an_install("world-handles-resize");
	for style in [Some(0), None] {
		let (below, above) = top_handle(&studio, style);
		assert!(below > 3.0 && (below - above).abs() <= 2.0, "as wide above its middle as below it: {below} and {above} pixels");
	}
}

/// Enum.HandlesStyle.Movement: "Renders Handles as directional arrow shapes for translating an adornee along its face axes."; Handles.Style:
/// "Sets the GUI style of the handles."
#[test]
fn movement_handles_are_arrows_that_point_away() {
	let (below, above) = top_handle(&Studio::without_an_install("world-handles-movement"), Some(1));
	assert!(below > above * 2.0, "it narrows to a point away from the part: {below} then {above} pixels");
}

// ---- GUIs in the world

fn udim2(x: f32, x_offset: i32, y: f32, y_offset: i32) -> UDim2 {
	UDim2::new(UDim::new(x, x_offset), UDim::new(y, y_offset))
}

/// A Frame of `color` and `size`.
fn frame(color: [i32; 3], size: UDim2) -> InstanceBuilder {
	InstanceBuilder::new("Frame").with_property("Size", size).with_property("BackgroundColor3", colour(color)).with_property("BorderSizePixel", 0i32)
}

const ORANGE: [i32; 3] = [200, 120, 60];

// The GUIs of the world. These tests are of r-object's own part: where it places a SurfaceGui or BillboardGui, how large, how lit,
// over or under what, and cut at its canvas. Their GUIs hold plain Frames, which plain_frames.rs fills: what r-interface draws
// inside the surface is not tested here.

/// A world GUI of `class` with an orange Frame all over it.
fn gui(class: &str) -> InstanceBuilder {
	let builder = InstanceBuilder::new(class).with_child(frame(ORANGE, udim2(1.0, 0, 1.0, 0)));
	if class == "BillboardGui" { builder.with_property("Size", udim2(3.0, 0, 3.0, 0)) } else { builder }
}

/// A 3-stud part with `gui` on it: black, and unseen if `class` is a billboard.
fn boarded(class: &str, gui: InstanceBuilder) -> ModelBuilder {
	let mut model = ModelBuilder::new("Docs");
	let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(3.0, 3.0, 0.5), color: [0; 3], transparency: if class == "BillboardGui" { 1.0 } else { 0.0 }, ..Default::default() });
	model.child(board, gui);
	model
}

fn on_top(class: &str) {
	let studio = Studio::without_an_install(&format!("world-on-top-{class}"));
	let shown = |on_top: Option<bool>, behind: bool| {
		let mut builder = gui(class);
		if let Some(on_top) = on_top {
			builder = builder.with_property("AlwaysOnTop", on_top);
		}
		let mut model = boarded(class, builder);
		if behind {
			wall(&mut model, 0.0);
		}
		view(&studio, &lit(model, daylight), FRONT).middle()
	};
	for default in [None, Some(false)] {
		assert!(bright(shown(default, false)), "{class} without a wall: {:?}", shown(default, false));
		assert!(dark(shown(default, true)), "{class} behind a wall: {:?}", shown(default, true));
	}
	assert!(within(shown(Some(true), true), ORANGE, 2), "{class} AlwaysOnTop behind a wall: {:?}", shown(Some(true), true));
}

/// BillboardGui.AlwaysOnTop: "Determines whether the BillboardGui will always be rendered on top of other 3D objects. This property
/// determines whether the BillboardGui will always render on top of other 3D objects. When set to false (default), the BillboardGui renders
/// like other 3D content and is occluded by other 3D objects. When set to true, the BillboardGui always renders on top of 3D content and the
/// appearance changes significantly: Colors match how they appear inside a ScreenGui."
#[test]
fn a_billboard_always_on_top_shows_through_a_wall_with_plain_frames() {
	on_top("BillboardGui");
}

/// SurfaceGui.AlwaysOnTop: "Determines whether the SurfaceGui will always be rendered on top of other 3D objects. This property determines
/// whether the SurfaceGui will always render on top of other 3D objects. When set to false (default), the SurfaceGui renders like other 3D
/// content and is occluded by other 3D objects. When set to true, the SurfaceGui always renders on top of 3D content and the appearance
/// changes significantly: Colors match how they appear inside a ScreenGui."
#[test]
fn a_surface_gui_always_on_top_shows_through_a_wall_with_plain_frames() {
	on_top("SurfaceGui");
}

fn lit_gui(studio: &Studio, class: &str, properties: &[(&str, Variant)], light: f32) -> [i32; 3] {
	let builder = properties.iter().fold(gui(class), |builder, (name, value)| builder.with_property(*name, value.clone()));
	view(studio, &lit(boarded(class, builder), |environment| environment.ambient = Vec3::splat(light)), FRONT).middle()
}

fn brightness(class: &str) {
	let studio = Studio::without_an_install(&format!("world-brightness-{class}"));
	let shown = |brightness: f32, influence: f32, on_top: bool| lit_gui(&studio, class, &[("Brightness", brightness.into()), ("LightInfluence", influence.into()), ("AlwaysOnTop", on_top.into())], 0.4);
	let levels = [0.0f32, 0.5, 1.0, 2.0].map(|level| shown(level, 0.0, false)[0]);
	assert!(levels[0] < 4 && levels.windows(2).all(|pair| pair[1] > pair[0] + 15), "{class}: its light grows with Brightness: {levels:?}");
	assert_eq!(shown(1.0, 1.0, false), shown(5.0, 1.0, false), "{class}: no effect when LightInfluence is 1");
	assert_eq!(shown(1.0, 0.0, true), shown(5.0, 0.0, true), "{class}: no effect when AlwaysOnTop");
	assert!(within(shown(5.0, 0.0, true), ORANGE, 2), "{class}");
	assert_eq!(lit_gui(&studio, class, &[("LightInfluence", 0.0f32.into())], 0.4), shown(1.0, 0.0, false), "{class}: 1 by default");
	let light = |brightness: f32| shown(brightness, 0.0, false).iter().sum::<i32>();
	assert!(light(1000.0) > light(2.0), "{class}: up to 1000");
}

/// BillboardGui.Brightness: "This property determines the factor by which the BillboardGui container's light is scaled when LightInfluence
/// is 0."; it "has no effect when either LightInfluence is 1 or AlwaysOnTop is true"; BillboardGui.AlwaysOnTop: "Brightness has no effect.";
/// BillboardGui.Brightness: "By default, this property is 1 and can be set to any number between 0 and 1000."
#[test]
fn a_billboards_brightness_scales_its_light_with_plain_frames() {
	brightness("BillboardGui");
}

/// SurfaceGui.Brightness: "This property determines the factor by which the SurfaceGui container's light is scaled when LightInfluence is
/// 0."; it "has no effect when either LightInfluence is 1 or AlwaysOnTop is true"; SurfaceGui.AlwaysOnTop: "Brightness has no effect.";
/// SurfaceGui.Brightness: "By default, this property is 1 and can be set to any number between 0 and 1000."
#[test]
fn a_surface_guis_brightness_scales_its_light_with_plain_frames() {
	brightness("SurfaceGui");
}

fn light_influence(class: &str) {
	let studio = Studio::without_an_install(&format!("world-light-influence-{class}"));
	let shown = |influence: f32, light: f32| lit_gui(&studio, class, &[("LightInfluence", influence.into())], light);
	assert_eq!(shown(0.0, 0.0), shown(0.0, 0.6), "{class} at 0: the lighting has no effect");
	assert!(bright(shown(0.0, 0.0)), "{class}");
	assert!(dark(shown(1.0, 0.0)) && bright(shown(1.0, 0.6)), "{class} at 1: the surrounding lighting alone, {:?} in the dark", shown(1.0, 0.0));
	let in_the_dark = [0.0f32, 0.5, 1.0].map(|influence| shown(influence, 0.0)[0]);
	assert!(in_the_dark[0] > in_the_dark[1] + 15 && in_the_dark[1] > in_the_dark[2] + 15, "{class} between them: {in_the_dark:?}");
}

/// BillboardGui.LightInfluence: "Controls how much the BillboardGui is influenced by environmental lighting, in a range from 0 to 1. Setting
/// this to 1 means that surrounding lighting has complete control over the appearance, while setting it to 0 means that the lighting has no
/// effect."
#[test]
fn a_billboard_takes_as_much_light_as_its_light_influence_with_plain_frames() {
	light_influence("BillboardGui");
}

/// SurfaceGui.LightInfluence: "Controls how much the SurfaceGui is influenced by environmental lighting, in a range from 0 to 1. Setting
/// this to 1 means that surrounding lighting has complete control over the appearance, while setting it to 0 means that the lighting has no
/// effect."
#[test]
fn a_surface_gui_takes_as_much_light_as_its_light_influence_with_plain_frames() {
	light_influence("SurfaceGui");
}

/// Whether a GUI of this MaxDistance shows from `away` studs.
fn shows_from(studio: &Studio, class: &str, max_distance: Option<f32>, away: f32) -> bool {
	let mut builder = gui(class).with_property("LightInfluence", 0.0f32);
	if let Some(max_distance) = max_distance {
		builder = builder.with_property("MaxDistance", max_distance);
	}
	let fov = 2.0 * (3.0f32 / away).atan().to_degrees();
	bright(looking(studio, &in_the_dark(boarded(class, builder)), CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov }, 0.0).middle())
}

/// BillboardGui.MaxDistance: "Controls how far away the BillboardGui can be displayed before it stops rendering. This property controls how
/// far from the camera the BillboardGui will be displayed before it stops rendering. A value of 0 or inf (default) means there is no limit
/// and it will render infinitely far away."
#[test]
fn a_billboard_stops_rendering_past_its_max_distance_with_plain_frames() {
	let studio = Studio::without_an_install("world-max-distance-billboard");
	assert!(shows_from(&studio, "BillboardGui", Some(100.0), 90.0) && !shows_from(&studio, "BillboardGui", Some(100.0), 110.0));
	for limit in [Some(0.0), Some(f32::INFINITY), None] {
		assert!(shows_from(&studio, "BillboardGui", limit, 5_000.0), "{limit:?} is no limit");
	}
}

/// SurfaceGui.MaxDistance: "Controls how far away the SurfaceGui can be displayed before it stops rendering. This property controls how far
/// from the camera the SurfaceGui will be displayed before it stops rendering. A value of 0 means there is no limit and it will render
/// infinitely far away."
#[test]
fn a_surface_gui_stops_rendering_past_its_max_distance_with_plain_frames() {
	let studio = Studio::without_an_install("world-max-distance-surface");
	assert!(shows_from(&studio, "SurfaceGui", Some(100.0), 90.0) && !shows_from(&studio, "SurfaceGui", Some(100.0), 110.0));
	assert!(shows_from(&studio, "SurfaceGui", Some(0.0), 5_000.0), "0 is no limit");
}

/// SurfaceGui.MaxDistance: "The default value of 1000 works fine for most cases." Studio differs from the page: a new SurfaceGui's
/// MaxDistance reads 0, no limit, in a client our own automation tool ran (studio-automation,
/// automation/3d-draw/world-defaults/2026-12-18-144153-8a32f5) and in an unmodified Studio's Edit view (studio-public-api,
/// ui-world/defaults/2026-12-18-030430-9cf5cc). So a SurfaceGui saved without one is drawn however far away it is, as at 5000 studs.
#[test]
fn a_surface_gui_without_a_max_distance_shows_however_far_away_with_plain_frames() {
	let studio = Studio::without_an_install("world-max-distance-default");
	assert!(shows_from(&studio, "SurfaceGui", None, 1_100.0) && shows_from(&studio, "SurfaceGui", None, 5_000.0));
}

/// SurfaceGuiBase.Face: "NormalId face of the SurfaceGui parent (or its Adornee) upon which to apply the SurfaceGui.", the part's +X, +Y,
/// +Z, -X, -Y and -Z sides: NormalId.Right (SurfaceGuiBase.Face), NormalId.Top (SurfaceGuiBase.Face), NormalId.Back (SurfaceGuiBase.Face),
/// NormalId.Left (SurfaceGuiBase.Face), NormalId.Bottom (SurfaceGuiBase.Face) and NormalId.Front (SurfaceGuiBase.Face).
#[test]
fn a_surface_gui_is_on_its_face_with_plain_frames() {
	let studio = Studio::without_an_install("world-gui-face");
	for face in 0..6u32 {
		let mut model = ModelBuilder::new("Docs");
		let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(2.0, 3.0, 4.0), color: [0; 3], ..Default::default() });
		model.child(board, gui("SurfaceGui").with_property("LightInfluence", 0.0f32).with_property("Face", Enum::from_u32(face)));
		let scene = in_the_dark(model);
		for (index, side) in SIDES.into_iter().enumerate() {
			assert_eq!(bright(view(&studio, &scene, facing_side(side)).middle()), index == face as usize, "face {face} from {side}");
		}
	}
	check_panel_edges(&studio);
}

/// A clear margin around a panel must not darken the background beside its board. At a slant the last texel
/// of the unclipped frame can end on the other side of a sample from the clip plane at one edge pixel.
fn check_panel_edges(studio: &Studio) {
	let draw = |clips: bool| {
		let surface = gui("SurfaceGui").with_property("LightInfluence", 0.0f32).with_property("ClipsDescendants", clips);
		view_over(studio, &in_the_dark(boarded("SurfaceGui", surface)), Vec3::new(0.35, 0.2, -1.0).normalize(), 1.0)
	};
	let (cut, free) = (draw(true), draw(false));
	let [red, _, blue] = cut.middle();
	assert!(red > blue + 60, "the orange frame should fill the middle");
	let edges = cut.count(|pixel| (100..220).contains(&pixel[2]));
	assert!(edges > 20, "{edges} pixels between the frame and the white background");
	let mut differences = 0;
	for (x, y) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))) {
		let (a, b) = (cut.at(x, y), free.at(x, y));
		if (0..3).any(|c| (a[c] - b[c]).abs() > 2) {
			differences += 1;
			// A sample gained or lost at an edge lies between the colours on either side of it.
			assert!(x > 0 && x + 1 < SIDE && y > 0 && y + 1 < SIDE, "off the board at ({x}, {y})");
			let nearby = [cut.at(x - 1, y), cut.at(x + 1, y), cut.at(x, y - 1), cut.at(x, y + 1)];
			for c in 0..3 {
				let low = nearby.iter().fold(a[c], |v, p| v.min(p[c]));
				let high = nearby.iter().fold(a[c], |v, p| v.max(p[c]));
				assert!((low - 2..=high + 2).contains(&b[c]), "off the edge at ({x}, {y}): {a:?} vs {b:?}");
			}
		}
	}
	assert!(differences <= 1, "{differences} pixels differ by more than two levels");
}

/// SurfaceGuiBase.Adornee: "BasePart on which to apply the SurfaceGui, overriding the default parent association."
#[test]
fn a_surface_gui_is_on_its_adornee_before_its_parent_with_plain_frames() {
	let studio = Studio::without_an_install("world-surface-adornee");
	for adorn in [false, true] {
		let mut model = ModelBuilder::new("Docs");
		let [parent, other] = [2.0f32, -2.0].map(|x| model.part(&PartSpec { name: format!("At{x}"), size: Vec3::splat(2.0), cframe: Affine3A::from_translation(Vec3::X * x), color: [0; 3], ..Default::default() }));
		let surface = model.child(parent, gui("SurfaceGui").with_property("LightInfluence", 0.0f32));
		if adorn {
			model.set(surface, "Adornee", other);
		}
		// (from the front +X is at the left)
		let shot = view(&studio, &in_the_dark(model), FRONT);
		assert_eq!([bright(shot.studs(-2.0, 0.0)), bright(shot.studs(2.0, 0.0))], [!adorn, adorn], "with an Adornee: {adorn}");
	}
}

/// BillboardGui.Adornee: "Sets the target BasePart or Attachment that the BillboardGui is positioned relative to, overriding the parent part
/// or attachment."
#[test]
fn a_billboard_is_at_its_adornee_before_its_parent_with_plain_frames() {
	let studio = Studio::without_an_install("world-billboard-adornee");
	for (adornee, want) in [(0, [-2.0, 0.0]), (1, [2.0, 0.0]), (2, [2.0, 2.0])] {
		let mut model = ModelBuilder::new("Docs");
		let [parent, other] = [2.0f32, -2.0].map(|x| model.part(&PartSpec { name: format!("At{x}"), cframe: Affine3A::from_translation(Vec3::X * x), transparency: 1.0, ..Default::default() }));
		let attachment = model.child(other, InstanceBuilder::new("Attachment").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::Y * 2.0))));
		let billboard = model.child(parent, small_billboard());
		if adornee > 0 {
			model.set(billboard, "Adornee", [other, attachment][adornee - 1]);
		}
		let [left, right, bottom, top] = view(&studio, &in_the_dark(model), FRONT).reach(bright);
		assert!(near((left + right) * 0.5, want[0]) && near((bottom + top) * 0.5, want[1]), "adornee {adornee}: {left} {right} {bottom} {top}");
	}
}

fn small_billboard() -> InstanceBuilder {
	gui("BillboardGui").with_property("Size", udim2(1.0, 0, 1.0, 0)).with_property("LightInfluence", 0.0f32)
}

/// A billboard's middle, width and height in a [`view`] from `from`, on a part of `size`.
fn placed(studio: &Studio, from: Vec3, size: Vec3, properties: &[(&str, Variant)]) -> [f32; 4] {
	let mut model = ModelBuilder::new("Docs");
	let post = model.part(&PartSpec { name: "Post".into(), size, transparency: 1.0, ..Default::default() });
	model.child(post, properties.iter().fold(small_billboard(), |builder, (name, value)| builder.with_property(*name, value.clone())));
	let [left, right, bottom, top] = view(studio, &in_the_dark(model), from).reach(bright);
	[(left + right) * 0.5, (bottom + top) * 0.5, right - left, top - bottom]
}

/// BillboardGui.StudsOffset: "This property determines how the BillboardGui is offset from its Adornee in studs, relative to the Camera
/// orientation."
#[test]
fn a_billboards_studs_offset_is_in_the_cameras_axes_with_plain_frames() {
	let studio = Studio::without_an_install("world-studs-offset");
	for from in [FRONT, SIDEWAYS, Vec3::Z, Vec3::ONE.normalize()] {
		let [right, up, ..] = placed(&studio, from, Vec3::ONE, &[("StudsOffset", Vector3::new(2.0, 1.0, 0.0).into())]);
		assert!(near(right, 2.0) && near(up, 1.0), "from {from}: {right} right and {up} up");
	}
}

/// BillboardGui.ExtentsOffset: "This property determines how the BillboardGui is offset from its Adornee, relative to the Camera
/// orientation, in units half the dimensions of the model's Camera-aligned bounding box."
#[test]
fn a_billboards_extents_offset_is_in_halves_of_its_adornees_box_with_plain_frames() {
	let studio = Studio::without_an_install("world-extents-offset");
	// a part 4 x 3 x 6: 4 wide from the front, 6 from the side
	for (from, offset, want) in [(FRONT, [1.0, 1.0], [2.0, 1.5]), (SIDEWAYS, [1.0, 1.0], [3.0, 1.5]), (FRONT, [-0.5, 0.0], [-1.0, 0.0])] {
		let [right, up, ..] = placed(&studio, from, Vec3::new(4.0, 3.0, 6.0), &[("ExtentsOffset", Vector3::new(offset[0], offset[1], 0.0).into())]);
		assert!(near(right, want[0]) && near(up, want[1]), "from {from} by {offset:?}: {right} right and {up} up");
	}
}

/// BillboardGui.SizeOffset: "A 2D offset in size-relative units that acts like an anchor point.": half its size moves a billboard's edge to
/// where its middle was, whatever its size.
#[test]
fn a_billboards_size_offset_moves_it_by_its_size_with_plain_frames() {
	let studio = Studio::without_an_install("world-size-offset");
	for [wide, tall] in [[1.0f32, 2.0], [3.0, 1.0]] {
		let [right, up, width, height] = placed(&studio, FRONT, Vec3::ONE, &[("Size", udim2(wide, 0, tall, 0).into()), ("SizeOffset", Vector2::new(0.5, 0.5).into())]);
		assert!(near(width, wide) && near(height, tall), "{width} x {height}");
		assert!(near(right.abs(), wide * 0.5) && near(up.abs(), tall * 0.5), "{wide} x {tall}: moved {right} and {up}");
	}
}

/// BillboardGui.Size: "Controls the size that the BillboardGui will have on screen. Unlike GuiObject.Size, the scale components of this
/// property set the billboard's stud size in 3D space."; BillboardGui: "While the offset components work the same, the scale components are
/// used as stud sizes in 3D space."
#[test]
fn a_billboards_size_is_studs_and_pixels_with_plain_frames() {
	let studio = Studio::without_an_install("world-billboard-size");
	let wide = |size: UDim2, away: f32| {
		let scene = in_the_dark(boarded("BillboardGui", small_billboard().with_property("Size", size)));
		let shot = looking(&studio, &scene, CameraSpec::LookAt { eye: [0.0, 0.0, -away], target: [0.0; 3], fov: 40.0 }, 0.0);
		(0..SIDE).filter(|&x| bright(shot.at(x, SIDE / 2))).count() as f32
	};
	for away in [10.0f32, 20.0] {
		let per_stud = SIDE as f32 * 0.5 / (20f32.to_radians().tan() * away);
		let (studs, pixels) = (wide(udim2(3.0, 0, 3.0, 0), away), wide(udim2(0.0, 40, 0.0, 40), away));
		assert!((studs - 3.0 * per_stud).abs() <= 1.0, "3 studs from {away}: {studs} pixels");
		assert!((pixels - 40.0).abs() <= 1.0, "40 pixels from {away}: {pixels}");
	}
}

/// BillboardGui.ClipsDescendants: "portions of GuiObjects that fall outside of the BillboardGui canvas borders will not be drawn."
#[test]
fn a_billboard_clips_what_is_outside_its_canvas_with_plain_frames() {
	let studio = Studio::without_an_install("world-billboard-clips");
	let shown = |clips: bool, at: f32| {
		let child = frame(ORANGE, udim2(1.0, 0, 1.0, 0)).with_property("Position", udim2(at, 0, 0.0, 0));
		let billboard = InstanceBuilder::new("BillboardGui").with_property("Size", udim2(2.0, 0, 2.0, 0)).with_property("LightInfluence", 0.0f32).with_property("ClipsDescendants", clips).with_child(child);
		let shot = view(&studio, &in_the_dark(boarded("BillboardGui", billboard)), FRONT);
		if shot.count(bright) == 0 { 0.0 } else { shot.size()[0] }
	};
	assert!(near(shown(true, 0.5), 1.0), "clipped at the canvas: {}", shown(true, 0.5));
	assert!(near(shown(false, 0.5), 2.0), "drawn past it: {}", shown(false, 0.5));
	assert_eq!(shown(true, 1.5), 0.0, "wholly outside");
}

/// SurfaceGui.ClipsDescendants: "portions of GuiObjects that fall outside of the SurfaceGui canvas borders will not be
/// drawn." A Frame as large as the board starts halfway across it and halfway down it.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/SurfaceGui#ClipsDescendants
#[test]
fn a_surface_gui_cuts_an_overhanging_frame_at_both_canvas_edges() {
	let studio = Studio::without_an_install("world-surface-clips");
	for (clips, extent) in [(true, 1.5), (false, 3.0)] {
		let child = frame(ORANGE, udim2(1.0, 0, 1.0, 0)).with_property("Position", udim2(0.5, 0, 0.5, 0));
		let surface = InstanceBuilder::new("SurfaceGui").with_property("LightInfluence", 0.0f32).with_property("ClipsDescendants", clips).with_child(child);
		let shot = view(&studio, &in_the_dark(boarded("SurfaceGui", surface)), FRONT);
		let [left, right, bottom, top] = shot.reach(bright);
		assert!(near(left, 0.0) && near(top, 0.0) && near(right, extent) && near(bottom, -extent), "clips {clips}: {left}, {right}, {bottom}, {top}");
	}
}

/// How wide in studs a 100-pixel Frame is on a SurfaceGui on a 4-stud face, and a Frame of scale 1.
fn surface_widths(studio: &Studio, properties: &[(&str, Variant)]) -> [f32; 2] {
	[udim2(0.0, 100, 1.0, 0), udim2(1.0, 0, 1.0, 0)].map(|size| {
		let mut model = ModelBuilder::new("Docs");
		let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(4.0, 4.0, 0.5), color: [0; 3], ..Default::default() });
		let surface = InstanceBuilder::new("SurfaceGui").with_property("LightInfluence", 0.0f32).with_child(frame(ORANGE, size));
		model.child(board, properties.iter().fold(surface, |builder, (name, value)| builder.with_property(*name, value.clone())));
		view(studio, &in_the_dark(model), FRONT).size()[0]
	})
}

/// Enum.SurfaceGuiSizingMode.FixedSize: "Renders with a fixed size set using SurfaceGui.CanvasSize."; SurfaceGui.SizingMode: "When set to
/// FixedSize, the SurfaceGui renders with a fixed size set through CanvasSize."; SurfaceGui.CanvasSize: "The size of a "virtual screen" in
/// "virtual pixels" which makes SurfaceGuis pixel-to-pixel compatible with ScreenGuis."
#[test]
fn a_fixed_size_surface_gui_is_canvas_size_pixels_across_with_plain_frames() {
	let studio = Studio::without_an_install("world-canvas-size");
	for (canvas, studs) in [(200.0f32, 2.0), (400.0, 1.0)] {
		let [pixels, whole] = surface_widths(&studio, &[("SizingMode", Enum::from_u32(0).into()), ("CanvasSize", Vector2::new(canvas, 400.0).into()), ("PixelsPerStud", 25.0f32.into())]);
		assert!(near(pixels, studs) && near(whole, 4.0), "100 of {canvas} pixels: {pixels} studs of {whole}");
	}
}

/// SurfaceGui.SizingMode: "When set to Enum.SurfaceGuiSizingMode.PixelsPerStud (default), the SurfaceGui renders with a variable size based
/// on PixelsPerStud and the surface's size in studs." Studio differs from the page: a new SurfaceGui's SizingMode reads FixedSize in a
/// client our own automation tool ran (studio-automation, automation/3d-draw/world-defaults/2026-12-18-144153-8a32f5) and in an
/// unmodified Studio's Edit view (studio-public-api, ui-world/defaults/2026-12-18-030430-9cf5cc). So a SurfaceGui saved without one keeps
/// its CanvasSize across the face: 100 of 800 pixels are half a stud of a 4 stud face, not the 2 studs 50 pixels a stud would make.
#[test]
fn a_surface_gui_without_a_sizing_mode_has_a_fixed_size_with_plain_frames() {
	let studio = Studio::without_an_install("world-sizing-mode-default");
	let [pixels, whole] = surface_widths(&studio, &[("CanvasSize", Vector2::new(800.0, 800.0).into()), ("PixelsPerStud", 50.0f32.into())]);
	assert!(near(pixels, 0.5) && near(whole, 4.0), "100 of 800 pixels: {pixels} studs of {whole}");
}

/// SurfaceGui.PixelsPerStud: "Determines the density of pixels used for each world-space stud to render the contents of the SurfaceGui.
/// This property determines the density of pixels used for each world-space stud to render the contents of the SurfaceGui. Higher values
/// will cause the various GuiObjects within to appear smaller if they are kept the same size."
#[test]
fn a_surface_gui_has_its_pixels_per_stud_with_plain_frames() {
	let studio = Studio::without_an_install("world-pixels-per-stud");
	for (density, studs) in [(50.0f32, 2.0), (100.0, 1.0)] {
		let [pixels, whole] = surface_widths(&studio, &[("SizingMode", Enum::from_u32(1).into()), ("PixelsPerStud", density.into()), ("CanvasSize", Vector2::new(123.0, 45.0).into())]);
		assert!(near(pixels, studs) && near(whole, 4.0), "100 pixels at {density} a stud: {pixels} studs of {whole}");
	}
}

/// SurfaceGui.SizingMode: "Determines whether the SurfaceGui will render at a fixed size or scale with its size in studs.": on a face
/// twice as wide, 100 pixels are twice as many studs at a fixed size and as many as before by Enum.SurfaceGuiSizingMode.PixelsPerStud.
#[test]
fn a_surface_guis_sizing_mode_fixes_or_scales_its_canvas_with_plain_frames() {
	let studio = Studio::without_an_install("world-sizing-mode");
	let studs = |mode: u32, width: f32| {
		let mut model = ModelBuilder::new("Docs");
		let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(width, 3.0, 0.5), color: [0; 3], ..Default::default() });
		let surface = InstanceBuilder::new("SurfaceGui").with_property("LightInfluence", 0.0f32).with_property("SizingMode", Enum::from_u32(mode)).with_property("PixelsPerStud", 50.0f32).with_property("CanvasSize", Vector2::new(300.0, 300.0));
		model.child(board, surface.with_child(frame(ORANGE, udim2(0.0, 100, 1.0, 0))));
		view(&studio, &in_the_dark(model), FRONT).size()[0]
	};
	for (mode, want) in [(0, [1.0, 2.0]), (1, [2.0, 2.0])] {
		let got = [3.0f32, 6.0].map(|width| studs(mode, width));
		assert!(near(got[0], want[0]) && near(got[1], want[1]), "mode {mode}: {got:?}");
	}
}

/// SurfaceGui.ZOffset: "Layers this SurfaceGui in relation to others on the same face (changing this does not visually "lift" or "sink" a
/// SurfaceGui from the surface)."
#[test]
fn a_surface_guis_z_offset_layers_it_without_lifting_it_with_plain_frames() {
	let studio = Studio::without_an_install("world-z-offset");
	let blue_over = |orange: f32, blue: f32, on_top: bool| {
		let mut model = ModelBuilder::new("Docs");
		let board = model.part(&PartSpec { name: "Board".into(), size: Vec3::new(3.0, 3.0, 0.5), color: [0; 3], ..Default::default() });
		for (offset, color) in [(orange, ORANGE), (blue, [0, 0, 255])] {
			model.child(
				board,
				InstanceBuilder::new("SurfaceGui")
					.with_property("LightInfluence", 0.0f32)
					.with_property("AlwaysOnTop", on_top)
					.with_property("ZOffset", offset)
					.with_child(frame(color, udim2(1.0, 0, 1.0, 0))),
			);
		}
		let pixel @ [r, _, b] = view(&studio, &in_the_dark(model), FRONT).middle();
		assert!(bright(pixel), "expected a panel, got {pixel:?}");
		b > r
	};
	for on_top in [false, true] {
		assert!(!blue_over(1.0, 0.0, on_top), "orange over blue, AlwaysOnTop {on_top}");
		assert!(blue_over(0.0, 1.0, on_top), "blue over orange, AlwaysOnTop {on_top}");
	}
	let from_the_side = |offset: f32| {
		let surface = gui("SurfaceGui").with_property("LightInfluence", 0.0f32).with_property("ZOffset", offset);
		view(&studio, &in_the_dark(boarded("SurfaceGui", surface)), Quat::from_rotation_y(-1.2) * FRONT).0
	};
	assert!(from_the_side(0.0) == from_the_side(50.0), "seen from the side, it stays on the surface");
}

/// A white SmoothPlastic cube in a ViewportFrame with no Sky. Keep the faces smooth so a stud
/// cannot catch a light that grazes the face. Draw its world as in the skybox tests.
fn viewport_cube(ambient: Color3, light: Color3, direction: Vec3) -> Scene {
	let mut model = ModelBuilder::new("Docs");
	let player = model.child(model.model, InstanceBuilder::new("PlayerGui").with_name("PlayerGui"));
	let screen = model.child(player, InstanceBuilder::new("ScreenGui"));
	let cube = InstanceBuilder::new("Part")
		.with_property("Size", Vector3::new(4.0, 4.0, 4.0))
		.with_property("Color", WHITE)
		.with_property("Material", Enum::from_u32(272))
		.with_property("TopSurface", Enum::from_u32(0))
		.with_property("BottomSurface", Enum::from_u32(0));
	let viewport = InstanceBuilder::new("ViewportFrame")
		.with_property("Size", udim2(1.0, 0, 1.0, 0))
		.with_property("CameraCFrame", cframe(Affine3A::from_translation(Vec3::Z * 10.0)))
		.with_property("Ambient", ambient)
		.with_property("LightColor", light)
		.with_property("LightDirection", Vector3::new(direction.x, direction.y, direction.z))
		.with_child(cube);
	model.child(screen, viewport);
	in_the_dark(model)
}

const BLACK: Color3 = Color3 { r: 0.0, g: 0.0, b: 0.0 };

// Even without light the frame's surfaces show a little, the more the further the camera: its haze (environment::VIEWPORT_FOG).
fn cube_face(studio: &Studio, scene: &Scene, side: Vec3) -> [i32; 3] {
	looking(studio, &scene.guis[0].viewports[0].scene, CameraSpec::LookAt { eye: (side * 20.0).into(), target: [0.0; 3], fov: 20.0 }, 0.0).middle()
}

/// ViewportFrame.Ambient: "the lighting hue applied to the area within the ViewportFrame". With no direct light,
/// both the front and back of a white cube take the ambient hue.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/ViewportFrame#Ambient
#[test]
fn a_viewport_frames_ambient_tints_both_sides_of_a_cube() {
	let studio = Studio::without_an_install("world-viewport-ambient");
	let unlit = viewport_cube(BLACK, BLACK, FRONT);
	let white = viewport_cube(WHITE, BLACK, FRONT);
	let scene = viewport_cube(RED, BLACK, FRONT);
	for side in [FRONT, -FRONT] {
		let base = cube_face(&studio, &unlit, side);
		let red = cube_face(&studio, &white, side)[0];
		let pixel = cube_face(&studio, &scene, side);
		assert!(dark(base) && red > 60 && within(pixel, [red, base[1], base[2]], 2), "{side}: {base:?} to {pixel:?}, red under white {red}");
	}
}

/// ViewportFrame.LightColor: "The color of the emitted light." With no ambient, green light on white gives green.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/ViewportFrame#LightColor
#[test]
fn a_viewport_frames_light_color_tints_a_white_face() {
	let studio = Studio::without_an_install("world-viewport-light");
	let unlit = viewport_cube(BLACK, BLACK, -FRONT);
	let white = viewport_cube(BLACK, WHITE, -FRONT);
	let scene = viewport_cube(BLACK, GREEN, -FRONT);
	let base = cube_face(&studio, &unlit, FRONT);
	let green = cube_face(&studio, &white, FRONT)[1];
	let pixel = cube_face(&studio, &scene, FRONT);
	assert!(dark(base) && green > 60 && within(pixel, [base[0], green, base[2]], 2), "{base:?} to {pixel:?}, green under white {green}");
}

/// ViewportFrame.LightDirection: "representing the direction of the light source". Shine along each of the
/// six axes in turn. Only the face looking into the light is lit.
/// Source: docs https://create.roblox.com/docs/reference/engine/classes/ViewportFrame#LightDirection
#[test]
fn a_viewport_frames_direction_selects_the_lit_face() {
	let studio = Studio::without_an_install("world-viewport-direction");
	let unlit = viewport_cube(BLACK, BLACK, FRONT);
	let baseline = SIDES.map(|side| cube_face(&studio, &unlit, facing_side(side)));
	for direction in SIDES {
		let scene = viewport_cube(BLACK, WHITE, direction);
		for (side, base) in SIDES.into_iter().zip(baseline) {
			let pixel = cube_face(&studio, &scene, facing_side(side));
			assert!(dark(base) && if side == -direction { bright(pixel) } else { within(pixel, base, 2) }, "light along {direction}, seen from {side}: {base:?} to {pixel:?}");
		}
	}
}
