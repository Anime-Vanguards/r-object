// parity-page: measured-rules group="Textures of Trails that were off or changed"
//! Where the texture of a Trail lies after a gap in Enabled, and after TextureLength or TextureMode changed while the Trail was out.
//! Against an unmodified Studio, recorded through its documented scripting API and screen captures on a play test's client
//! (studio-public-api trail-texture-pieces/pieces.luau, resting.luau and limits.luau, Studio 0.751.0.7511605, two takes each):
//! Trails with stripes along them, seen from straight ahead after 40 steps.

use glam::{Affine3A, Vec2, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Enum, Ref};
use serde_json::json;

use super::recorded_trail_length_tests::images_at;
use super::vfx_docs_tests::play;
use crate::scene::Trail;
use crate::scene::build::{ModelBuilder, PartSpec};
use crate::scene::playback::{Action, Motion, MotionKey, Playback};

const STRETCH: u32 = 0;
const WRAP: u32 = 1;
const STATIC: u32 = 2;

#[derive(Clone, Copy)]
enum Change {
	Off,
	On,
	Mode(u32),
	Length(f32),
	Max(f32),
}
use Change::{Length, Max, Mode, Off, On};

/// Where a Trail's part is at a step.
type Way = fn(usize) -> Affine3A;

/// What a script does at which step.
type Changes = &'static [(usize, Change)];

/// A Trail's TextureMode at the start, its MinLength and way, what a script does at which step (TextureLength is 1 before), and
/// where along its middle a white stripe begins, ends, begins ... in Studio, in studs.
type Take = (u32, f32, Way, Changes, Seen);
type Seen = &'static [f32];

fn along(x: f32) -> Affine3A {
	Affine3A::from_translation(Vec3::X * x)
}

fn steady(step: usize) -> Affine3A {
	along(step as f32 / 8.0 - 2.5)
}

/// Stands still from step 14 to 26.
fn rests(step: usize) -> Affine3A {
	steady(if step < 26 { step.min(14) } else { step - 12 })
}

fn slow(step: usize) -> Affine3A {
	along(step as f32 / 16.0 - 1.5)
}

/// The Trail after 40 steps of a 60th of a second each, of which the first is the first frame.
fn trail(mode: u32, min_length: f32, way: Way, changes: &[(usize, Change)]) -> Trail {
	trail_from(mode, min_length, [1.0, 0.0], way, changes)
}

/// With another TextureLength and MaxLength at the start.
fn trail_from(mode: u32, min_length: f32, [texture_length, max_length]: [f32; 2], way: Way, changes: &[(usize, Change)]) -> Trail {
	let mut model = ModelBuilder::new("Docs");
	let holder = model.part(&PartSpec { name: "Holder".into(), transparency: 1.0, ..Default::default() });
	let ends: [Ref; 2] = ["End0", "End1"].map(|name| model.child(holder, InstanceBuilder::new("Attachment").with_name(name)));
	let builder = InstanceBuilder::new("Trail").with_name("Trail").with_property("Lifetime", 20.0f32).with_property("FaceCamera", false).with_property("MaxLength", max_length);
	let strip = model.child(holder, builder.with_property("MinLength", min_length).with_property("TextureLength", texture_length).with_property("TextureMode", Enum::from_u32(mode)));
	model.set(strip, "Attachment0", ends[0]);
	model.set(strip, "Attachment1", ends[1]);
	let at = |step: usize| (step - 1) as f32 / 60.0;
	let motion = [0.8, -0.8].into_iter().enumerate().map(|(end, up)| {
		let keys = (1..=40).map(|step| MotionKey { at: at(step), cframe: way(step).transform_point3(Vec3::Y * up).to_array().into(), easing: Some("Linear".into()), ..Default::default() });
		Motion { target: format!("Docs.Holder.End{end}"), keys: keys.collect(), ..Default::default() }
	});
	let actions = changes.iter().map(|&(step, change)| {
		let action = Action { at: at(step), target: "Docs.Holder.Trail".into(), ..Default::default() };
		let set = |name: &str, value: serde_json::Value| [(name.to_string(), value)].into_iter().collect();
		match change {
			Off => Action { enabled: Some(false), ..action },
			On => Action { enabled: Some(true), ..action },
			Mode(mode) => Action { set: set("TextureMode", json!(mode)), ..action },
			Length(length) => Action { set: set("TextureLength", json!(length)), ..action },
			Max(length) => Action { set: set("MaxLength", json!(length)), ..action },
		}
	});
	let playback = Playback { time: at(40), frames: Some((1..=40).map(at).collect()), motion: motion.collect(), actions: actions.collect(), ..Default::default() };
	play(&mut model.into_document(), playback).trails.remove(0)
}

/// Where a white stripe begins, ends, begins ... along the Trail's middle, right of `from`.
fn borders(trail: &Trail, from: f32) -> Vec<f32> {
	let mut ribbon = Vec::new();
	super::trails::triangles(trail, Vec3::Z * 130.0, &mut ribbon);
	// white in the first half of each image, nothing in the other
	let white = |step: i32| images_at(&ribbon, Vec2::X * step as f32 * 0.005).any(|along| along.rem_euclid(1.0) < 0.5);
	let mut borders: Vec<f32> = Vec::new();
	let mut before = false;
	for step in (from / 0.005) as i32..=520 {
		let now = white(step);
		if now != before {
			borders.push((step as f32 - 0.5) * 0.005);
			// (a piece can end within a hair of a stripe: none is that thin)
			if borders.len().is_multiple_of(2) && borders[borders.len() - 1] - borders[borders.len() - 2] < 0.035 {
				borders.truncate(borders.len() - 2);
			}
		}
		before = now;
	}
	borders
}

#[test]
fn a_trails_texture_lies_as_in_studio_after_a_gap_or_a_change() {
	#[rustfmt::skip]
	let trails: [Take; 67] = [
		(STATIC, 0.05, steady, &[(14, Off), (23, On)], &[-1.87, -1.39, 0.87, 1.36, 1.87, 2.35]),
		(STATIC, 0.05, steady, &[(8, Off), (13, On), (21, Off), (26, On), (34, Off), (39, On)], &[-1.88, -1.63, -0.37, 0.0, 1.26, 1.62]),
		(STATIC, 1.0, steady, &[(14, Off), (23, On)], &[-1.86, -1.39, 0.88, 1.36, 1.88, 2.36]),
		(WRAP, 0.05, steady, &[(14, Off), (23, On)], &[-2.37, -1.89, -1.38, -0.88, 0.36, 0.49, 1.0, 1.49, 2.01, 2.50]),
		(WRAP, 0.05, steady, &[(8, Off), (13, On), (21, Off), (26, On), (34, Off), (39, On)], &[-2.12, -1.63, -0.49, -0.01, 1.14, 1.61, 2.37, 2.49]),
		(WRAP, 1.0, steady, &[(14, Off), (23, On)], &[-2.37, -1.88, -1.37, -0.87, 0.37, 0.49, 1.0, 1.50, 2.02, 2.50]),
		(STRETCH, 0.05, steady, &[(14, Off), (23, On)], &[-1.62, -0.88, 1.45, 2.50]),
		(STRETCH, 0.05, steady, &[(8, Off), (13, On), (21, Off), (26, On), (34, Off), (39, On)], &[-2.0, -1.62, -0.43, 0.01, 1.20, 1.63, 2.45, 2.48]),
		(STRETCH, 1.0, steady, &[(14, Off), (23, On)], &[-1.62, -0.87, 1.46, 2.50]),
		(STATIC, 0.05, steady, &[(20, Length(0.5))], &[-1.87, -1.39, -0.88, -0.39, 0.0, 0.24, 0.51, 0.73, 1.0, 1.24, 1.50, 1.74, 2.0, 2.23]),
		(STATIC, 1.0, steady, &[(20, Length(0.5))], &[-1.89, -1.38, -0.86, -0.38, -0.13, 0.12, 0.38, 0.62, 0.89, 1.11, 1.38, 1.61, 1.87, 2.12, 2.37, 2.50]),
		(STATIC, 1.0, steady, &[(24, Length(0.5))], &[-1.86, -1.39, -0.87, -0.38, -0.12, 0.12, 0.38, 0.61, 0.88, 1.12, 1.37, 1.63, 1.88, 2.12, 2.39, 2.50]),
		(STATIC, 0.05, steady, &[(20, Length(0.5)), (21, Length(1.0))], &[-1.88, -1.37, -0.86, -0.38, -0.0, 0.50, 1.02, 1.49, 2.0, 2.49]),
		(STATIC, 0.05, steady, &[(14, Off), (18, Length(0.5)), (23, On)], &[-1.86, -1.39, -0.94, -0.87, 0.63, 0.88, 1.13, 1.38, 1.63, 1.87, 2.14, 2.37]),
		(STATIC, 0.05, steady, &[(14, Off), (23, On), (28, Length(0.5))], &[-1.87, -1.36, 0.89, 1.12, 1.39, 1.62, 1.88, 2.13, 2.38, 2.50]),
		(WRAP, 0.05, steady, &[(20, Mode(STATIC))], &[-2.38, -2.14, -1.63, -1.15, -0.63, -0.13, 0.38, 0.86, 1.36, 1.86, 2.38, 2.49]),
		(WRAP, 1.0, steady, &[(20, Mode(STATIC))], &[-2.38, -2.15, -1.63, -1.13, -0.62, -0.14, 0.37, 0.86, 1.38, 1.86, 2.37, 2.50]),
		(WRAP, 1.0, steady, &[(24, Mode(STATIC))], &[-2.13, -1.63, -1.12, -0.65, -0.13, 0.38, 0.89, 1.36, 1.87, 2.37]),
		(WRAP, 0.05, steady, &[(14, Off), (18, Mode(STATIC)), (23, On)], &[-2.38, -1.88, -1.37, -0.89, 0.88, 1.36, 1.88, 2.36]),
		(WRAP, 0.05, steady, &[(14, Off), (23, On), (28, Mode(STATIC))], &[-2.37, -1.89, -1.38, -0.88, 0.38, 0.87, 1.39, 1.87, 2.38, 2.50]),
		(STRETCH, 0.05, steady, &[(20, Mode(STATIC))], &[-1.24, -0.12, 0.38, 0.86, 1.37, 1.88, 2.39, 2.51]),
		(STRETCH, 1.0, steady, &[(20, Mode(STATIC))], &[-1.24, -0.27, 0.24, 0.73, 1.25, 1.74, 2.24, 2.51]),
		(STRETCH, 1.0, steady, &[(24, Mode(STATIC))], &[-0.99, -0.09, 0.41, 0.89, 1.40, 1.90, 2.42, 2.50]),
		(STRETCH, 0.05, steady, &[(14, Off), (18, Mode(STATIC)), (23, On)], &[-1.61, -0.91, 0.89, 1.37, 1.89, 2.38]),
		(STRETCH, 0.05, steady, &[(14, Off), (23, On), (28, Mode(STATIC))], &[-1.61, -0.87, 0.64, 0.88, 1.39, 1.88, 2.39, 2.51]),
		(STATIC, 0.05, steady, &[(20, Mode(WRAP)), (21, Mode(STATIC))], &[-2.38, -2.02, -1.51, -1.0, -0.49, -0.01, 0.50, 0.99, 1.50, 1.98]),
		(STATIC, 0.05, steady, &[(20, Mode(WRAP))], &[-2.0, -1.51, -1.0, -0.51, 0.01, 0.49, 1.0, 1.50, 2.0, 2.48]),
		(STATIC, 0.05, steady, &[(14, Off), (16, Mode(WRAP)), (19, Mode(STATIC)), (23, On)], &[-2.37, -1.89, -1.38, -0.88, 0.87, 1.37, 1.89, 2.37]),
		(WRAP, 0.05, steady, &[(20, Mode(STATIC)), (20, Length(0.5))], &[-2.38, -2.13, -1.63, -1.13, -0.61, -0.13, 0.12, 0.38, 0.63, 0.87, 1.14, 1.37, 1.63, 1.86, 2.13, 2.37]),
		(STATIC, 0.05, steady, &[(20, Mode(STRETCH)), (21, Mode(STATIC))], &[-1.18, -0.0, 0.51, 1.0, 1.51, 1.99]),
		(STATIC, 0.05, steady, &[(20, Mode(STRETCH))], &[0.08, 2.49]),
		(STATIC, 0.05, steady, &[(14, Off), (16, Mode(STRETCH)), (19, Mode(STATIC)), (23, On)], &[-1.61, -0.91, 0.89, 1.39, 1.89, 2.37]),
		(STRETCH, 0.05, steady, &[(20, Mode(STATIC)), (20, Length(0.5))], &[-1.24, -0.12, 0.13, 0.39, 0.63, 0.88, 1.15, 1.38, 1.64, 1.87, 2.14, 2.38]),
		(STATIC, 0.05, steady, &[(20, Off), (21, On)], &[-1.86, -1.38, -0.86, -0.38, 0.65, 1.13, 1.63, 2.13]),
		(STRETCH, 0.05, steady, &[(20, Off), (21, On)], &[-1.24, -0.13, 1.32, 2.50]),
		(STATIC, 0.05, rests, &[(20, Length(0.5))], &[-1.87, -1.39, -0.88, -0.63, -0.38, -0.13, 0.12, 0.36, 0.63, 0.86]),
		(STATIC, 0.05, rests, &[(20, Length(0.5)), (21, Length(1.0))], &[-1.88, -1.39, -0.88, -0.39, 0.12, 0.62]),
		(STRETCH, 0.05, rests, &[(20, Mode(STATIC))], &[-1.57, -0.81, -0.30, 0.18, 0.70, 1.00]),
		(STATIC, 0.05, rests, &[(18, Mode(STRETCH)), (21, Mode(STATIC))], &[-1.55, -0.81, -0.29, 0.20, 0.70, 1.00]),
		(STATIC, 0.0, rests, &[(20, Length(0.5))], &[-1.87, -1.39, -0.88, -0.63, -0.36, -0.14, 0.13, 0.36, 0.63, 0.87]),
		(STRETCH, 0.0, rests, &[(20, Mode(STATIC))], &[-1.55, -0.80, -0.29, 0.20, 0.70, 1.00]),
		(STATIC, 0.0, rests, &[(18, Mode(STRETCH)), (21, Mode(STATIC))], &[-1.55, -0.80, -0.30, 0.20, 0.72, 1.00]),
		(STATIC, 1.0, rests, &[(20, Length(0.5))], &[-1.87, -1.37, -1.12, -0.88, -0.61, -0.38, -0.12, 0.12, 0.39, 0.63, 0.89, 1.02]),
		(STRETCH, 1.0, rests, &[(20, Mode(STATIC))], &[-1.55, -0.99, -0.48, 0.01, 0.52, 1.00]),
		(STATIC, 1.0, rests, &[(18, Mode(STRETCH)), (21, Mode(STATIC))], &[-1.55, -0.99, -0.48, 0.01, 0.52, 1.02]),
		(STATIC, 0.0, steady, &[(14, Off), (18, Length(0.5)), (20, Length(1.0)), (23, On)], &[-1.88, -1.39, 0.87, 1.36, 1.88, 2.37]),
		(STRETCH, 0.0, steady, &[(14, Off), (18, Mode(STATIC)), (23, On)], &[-1.62, -0.93, 0.89, 1.36, 1.87, 2.37]),
		(STATIC, 0.0, steady, &[(14, Off), (16, Mode(STRETCH)), (19, Mode(STATIC)), (23, On)], &[-1.62, -0.92, 0.88, 1.36, 1.88, 2.36]),
		(STATIC, 0.0, steady, &[(14, Off), (14, Length(0.5)), (23, On)], &[-1.87, -1.39, -0.94, -0.88, 0.63, 0.87, 1.13, 1.37, 1.63, 1.87, 2.13, 2.37]),
		(STATIC, 0.0, steady, &[(14, Off), (23, On), (23, Length(0.5))], &[-1.88, -1.37, 0.63, 0.87, 1.14, 1.37, 1.63, 1.86, 2.13, 2.37]),
		(STATIC, 1.0, steady, &[(14, Off), (18, Length(0.5)), (23, On)], &[-1.86, -1.38, -1.11, -0.89, 0.64, 0.86, 1.13, 1.37, 1.63, 1.88, 2.13, 2.37]),
		(STATIC, 1.0, steady, &[(14, Off), (18, Length(0.5)), (20, Length(1.0)), (23, On)], &[-1.86, -1.39, 0.88, 1.38, 1.89, 2.37]),
		(STRETCH, 1.0, steady, &[(14, Off), (18, Mode(STATIC)), (23, On)], &[-1.62, -1.04, 0.89, 1.37, 1.88, 2.38]),
		(STATIC, 1.0, steady, &[(14, Off), (16, Mode(STRETCH)), (19, Mode(STATIC)), (23, On)], &[-1.61, -1.05, 0.89, 1.37, 1.89, 2.38]),
		(STATIC, 1.0, steady, &[(14, Off), (14, Length(0.5)), (23, On)], &[-1.86, -1.38, -1.11, -0.87, 0.64, 0.88, 1.13, 1.39, 1.64, 1.88, 2.15, 2.37]),
		(STATIC, 1.0, steady, &[(14, Off), (23, On), (23, Length(0.5))], &[-1.86, -1.36, 0.63, 0.88, 1.15, 1.38, 1.64, 1.87, 2.14, 2.38]),
		(STATIC, 0.05, steady, &[(30, Off), (35, Length(0.5))], &[-1.87, -1.39, -0.88, -0.39, 0.12, 0.60, 1.05, 1.11]),
		(STRETCH, 0.05, steady, &[(30, Off), (35, Mode(STATIC))], &[-0.62, 1.02]),
		(STATIC, 0.05, steady, &[(30, Off), (30, Length(0.5))], &[-1.89, -1.38, -0.86, -0.38, 0.12, 0.62, 1.07, 1.13]),
		(STATIC, 0.05, steady, &[(8, Off), (13, On), (21, Off), (22, Length(0.5)), (26, On), (34, Off), (39, On)], &[-1.86, -1.62, -0.38, -0.01, 1.0, 1.24, 1.50, 1.63]),
		(STRETCH, 0.05, steady, &[(8, Off), (13, On), (21, Off), (22, Mode(STATIC)), (26, On), (34, Off), (39, On)], &[-1.99, -1.63, -0.43, 0.0, 1.26, 1.62]),
		(STATIC, 0.10, slow, &[(20, Length(0.5))], &[-0.93, -0.44, -0.12, 0.13, 0.38, 0.61, 0.88, 1.00]),
		(STATIC, 0.10, slow, &[(21, Length(0.5))], &[-0.94, -0.44, -0.12, 0.12, 0.38, 0.62, 0.88, 1.00]),
		(STRETCH, 0.10, slow, &[(20, Mode(STATIC))], &[-0.86, -0.32, 0.19, 0.70]),
		(STRETCH, 0.10, slow, &[(21, Mode(STATIC))], &[-0.83, -0.26, 0.25, 0.73]),
		(STATIC, 0.05, steady, &[(1, Length(0.5))], &[-2.10, -1.88, -1.61, -1.38, -1.11, -0.87, -0.62, -0.37, -0.11, 0.13, 0.39, 0.62, 0.89, 1.13, 1.39, 1.63, 1.89, 2.12, 2.39, 2.51]),
		(STATIC, 0.05, steady, &[(2, Length(0.5))], &[-2.11, -1.87, -1.62, -1.36, -1.11, -0.87, -0.60, -0.38, -0.11, 0.12, 0.39, 0.63, 0.89, 1.13, 1.39, 1.63, 1.89, 2.13, 2.38, 2.51]),
	];
	let mut wrong = Vec::new();
	for (index, (mode, min_length, way, changes, seen)) in trails.into_iter().enumerate() {
		let borders = borders(&trail(mode, min_length, way, changes), -2.6);
		if borders.len() != seen.len() || borders.iter().zip(seen).any(|(drawn, seen)| (drawn - seen).abs() > 0.035) {
			wrong.push(format!("{index}: {borders:.2?} instead of {seen:.2?}"));
		}
	}
	assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Points that MaxLength cut are gone for good: a Trail whose limit goes or grows goes on from what it left, and a Static texture
/// from what that showed.
#[test]
fn points_that_max_length_cut_never_come_back() {
	let trails: [(u32, f32, f32, Changes, Seen); 11] = [
		(STRETCH, 0.05, 1.55, &[(20, Mode(STATIC)), (30, Max(0.0))], &[-0.51, -0.13, 0.38, 0.86, 1.36, 1.86, 2.38, 2.49]),
		(WRAP, 0.05, 1.55, &[(20, Mode(STATIC)), (30, Max(0.0))], &[-0.50, -0.14, 0.37, 0.86, 1.38, 1.86, 2.37, 2.50]),
		(STATIC, 0.05, 1.55, &[(20, Length(0.5)), (30, Max(0.0))], &[-0.51, -0.38, -0.01, 0.25, 0.50, 0.74, 1.01, 1.24, 1.50, 1.73, 2.00, 2.24]),
		(STATIC, 0.05, 1.55, &[(30, Max(0.0))], &[-0.51, -0.38, 0.13, 0.61, 1.12, 1.63, 2.13, 2.50]),
		(STRETCH, 0.05, 1.55, &[(30, Max(0.0))], &[1.00, 2.50]),
		(STRETCH, 0.05, 1.55, &[(20, Mode(STATIC)), (20, Max(0.0))], &[-0.93, -0.13, 0.38, 0.87, 1.38, 1.86, 2.38, 2.50]),
		(STRETCH, 0.05, 1.55, &[(20, Mode(STATIC)), (30, Max(2.55))], &[0.38, 0.86, 1.37, 1.88, 2.39, 2.51]),
		(STRETCH, 0.05, 0.0, &[(10, Max(1.55)), (20, Mode(STATIC)), (30, Max(0.0))], &[-0.50, -0.13, 0.38, 0.88, 1.39, 1.87, 2.38, 2.51]),
		(WRAP, 0.05, 0.0, &[(10, Max(1.55)), (20, Mode(STATIC)), (30, Max(0.0))], &[-0.50, -0.13, 0.39, 0.88, 1.39, 1.87, 2.38, 2.50]),
		(STRETCH, 0.9, 1.55, &[(20, Mode(STATIC)), (30, Max(0.0))], &[-0.38, -0.18, 0.34, 0.83, 1.34, 1.82, 2.33, 2.51]),
		(STRETCH, 0.05, 1.55, &[(20, Mode(STATIC)), (22, Off), (30, Max(0.0))], &[-0.94, -0.12]),
	];
	let mut wrong = Vec::new();
	for (index, (mode, min_length, max_length, changes, seen)) in trails.into_iter().enumerate() {
		let borders = borders(&trail_from(mode, min_length, [1.0, max_length], steady, changes), -2.6);
		if borders.len() != seen.len() || borders.iter().zip(seen).any(|(drawn, seen)| (drawn - seen).abs() > 0.035) {
			wrong.push(format!("{index}: {borders:.2?} instead of {seen:.2?}"));
		}
	}
	assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A TextureLength of 0, less than 0 or close to it is one of 0.1: what comes after it lies where that ends. (Of the stripes
/// before, too thin for a screen capture, only the last is told.)
#[test]
fn a_texture_length_of_zero_is_one_of_a_tenth() {
	let trails: [(u32, f32, f32, Way, Changes, Seen); 9] = [
		(STATIC, 0.05, 1.0, steady, &[(15, Length(0.0)), (20, Length(1.0))], &[0.51, 0.99, 1.50, 1.99]),
		(STATIC, 0.05, 1.0, steady, &[(15, Length(0.0)), (16, Length(1.0))], &[0.00, 0.49, 0.99, 1.49, 2.00, 2.50]),
		(STATIC, 0.05, 0.0, steady, &[(20, Length(1.0))], &[-0.14, 0.38, 0.89, 1.36, 1.87, 2.37]),
		(STATIC, 0.05, 1.0, steady, &[(15, Length(0.001)), (20, Length(1.0))], &[0.52, 1.00, 1.50, 2.00]),
		(STATIC, 0.05, 1.0, steady, &[(15, Length(0.03)), (20, Length(1.0))], &[0.51, 1.00, 1.51, 1.99]),
		(STATIC, 0.05, 1.0, steady, &[(15, Length(-1.0)), (20, Length(1.0))], &[0.51, 1.00, 1.51, 2.00]),
		(STATIC, 0.05, 1.0, rests, &[(16, Length(0.0)), (20, Length(1.0))], &[0.14, 0.62]),
		(STATIC, 0.9, 1.0, steady, &[(15, Length(0.0)), (20, Length(1.0))], &[0.14, 0.62, 1.13, 1.63, 2.15, 2.51]),
		(STRETCH, 0.05, 0.0, steady, &[(20, Mode(STATIC)), (20, Length(1.0))], &[0.39, 0.88, 1.39, 1.87, 2.38, 2.51]),
	];
	let mut wrong = Vec::new();
	for (index, (mode, min_length, texture_length, way, changes, seen)) in trails.into_iter().enumerate() {
		let borders = borders(&trail_from(mode, min_length, [texture_length, 0.0], way, changes), seen[0] - 0.06);
		if borders.len() != seen.len() || borders.iter().zip(seen).any(|(drawn, seen)| (drawn - seen).abs() > 0.035) {
			wrong.push(format!("{index}: {borders:.2?} instead of {seen:.2?}"));
		}
	}
	assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
