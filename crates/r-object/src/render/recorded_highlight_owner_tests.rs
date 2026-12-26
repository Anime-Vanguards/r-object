// parity-page: measured-rules group="Highlights on the same part"
//! Which Highlight a part shows where several reach it, and what a Highlight reaches, against an unmodified Studio, recorded through
//! its documented scripting API and screen captures (studio-public-api highlight-owner: meet.luau, reach.luau, workspace.luau and
//! glass.luau, two takes each in Edit mode from separate sessions and one on a play test's client; meet.rbxm, what meet.luau makes
//! loaded from a file, once; Studio 0.751.0.7511605), graphics quality level 21.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Ref};

/// A Highlight of one opaque colour without an outline: red, green or blue.
fn highlight(color: &str) -> InstanceBuilder {
	let channel = |name| if color == name { 1.0 } else { 0.0 };
	InstanceBuilder::new("Highlight")
		.with_property("FillColor", Color3::new(channel("red"), channel("green"), channel("blue")))
		.with_property("FillTransparency", 0.0f32)
		.with_property("OutlineTransparency", 1.0f32)
}

fn off(color: &str) -> InstanceBuilder {
	highlight(color).with_property("Enabled", false)
}

fn unseen(color: &str) -> InstanceBuilder {
	highlight(color).with_property("FillTransparency", 1.0f32)
}

fn named(value: [f32; 3]) -> &'static str {
	["red", "green", "blue"][value.iter().position(|&channel| channel > 0.5).expect("a colour")]
}

/// A part shows one Highlight: of those that reach it, the one on the nearest instance up the tree, the last where several adorn that
/// one, whether by Adornee or by parent. A disabled one and one without fill and outline count too, and leave their parts none. A
/// Highlight on a part reaches that part alone, one on a Model (Tools, Actors and Workspace too) every part under it, those in Folders
/// and Accessories as well, and one on a Folder or an Accessory nothing.
#[test]
fn a_part_shows_the_nearest_highlight_up_the_tree() {
	/// The Highlights the parts A and B show, B under what `make` made for it in the Model that holds both
	fn shown(make: impl Fn(&mut ModelBuilder, Ref, Ref, Ref)) -> [&'static str; 2] {
		let mut model = ModelBuilder::new("Docs");
		let root = model.model;
		let group = model.child(root, InstanceBuilder::new("Model").with_name("Group"));
		let [a, b] = ["A", "B"].map(|name| model.part(&PartSpec { name: name.into(), ..Default::default() }));
		model.dom.transfer_within(a, group);
		model.dom.transfer_within(b, group);
		make(&mut model, group, a, b);
		let scene = crate::scene::extract::extract(&model.into_document());
		["A", "B"].map(|name| {
			let part = scene.parts.iter().position(|part| part.path.ends_with(name)).expect("the part");
			let mut over = scene.highlights.iter().filter(|highlight| highlight.parts.contains(&part));
			let color = over.next().map_or("none", |highlight| named(highlight.fill_color.into()));
			assert!(over.next().is_none(), "{name} shows one Highlight");
			color
		})
	}
	fn both(model: &mut ModelBuilder, on: Ref, first: InstanceBuilder, last: InstanceBuilder) {
		model.child(on, first);
		model.child(on, last);
	}
	/// B put into a new instance of `class` in the group, with a red Highlight on the group
	fn held(model: &mut ModelBuilder, group: Ref, b: Ref, class: &str) -> Ref {
		model.child(group, highlight("red"));
		let holder = model.child(group, InstanceBuilder::new(class).with_name("Holder"));
		model.dom.transfer_within(b, holder);
		holder
	}
	assert_eq!(shown(|model, _, a, _| both(model, a, highlight("red"), highlight("blue"))), ["blue", "none"], "the last on a part");
	assert_eq!(shown(|model, _, a, _| both(model, a, highlight("red"), off("blue"))), ["none", "none"], "the last, disabled");
	assert_eq!(shown(|model, _, a, _| both(model, a, off("blue"), highlight("red"))), ["red", "none"], "a disabled one before the last");
	assert_eq!(
		shown(|model, group, a, _| {
			model.child(a, highlight("red"));
			let last = model.child(group, highlight("blue"));
			model.set(last, "Adornee", a);
		}),
		["blue", "none"],
		"by Adornee and by parent alike"
	);
	for (nearer, expected) in [(highlight as fn(&str) -> InstanceBuilder, "blue"), (off, "none"), (unseen, "none")] {
		assert_eq!(shown(|model, group, _, b| { model.child(group, highlight("red")); model.dom.transfer_within(b, group); model.child(b, nearer("blue")); }), ["red", expected], "the Model's first in the file");
		assert_eq!(shown(|model, group, _, b| { model.child(b, nearer("blue")); model.child(group, highlight("red")); }), ["red", expected], "the part's first in the file");
	}
	for (class, expected) in [("Model", "blue"), ("Tool", "blue"), ("Actor", "blue"), ("Folder", "red"), ("Accessory", "red")] {
		assert_eq!(shown(|model, group, _, b| { let holder = held(model, group, b, class); model.child(holder, highlight("blue")); }), ["red", expected], "one on a {class} in the Model");
		assert_eq!(shown(|model, group, _, b| { held(model, group, b, class); }), ["red", "red"], "the Model's through a {class}");
	}
	assert_eq!(shown(|model, _, a, b| { model.dom.transfer_within(b, a); model.child(a, highlight("red")); }), ["red", "none"], "a part's Highlight and a part under it");
	let place = InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_child(highlight("red")).with_child(InstanceBuilder::new("Part").with_property("Anchored", true)));
	let scene = crate::scene::extract::extract(&crate::scene::load::Document::new(rbx_dom_weak::WeakDom::new(place)));
	assert_eq!(scene.highlights.iter().map(|highlight| highlight.parts.len()).collect::<Vec<_>>(), [1], "Workspace's");
}

/// Glass at Transparency 1 is kept where a Highlight reaches it, one that shows nothing too: on the part itself or on a Model, not on a
/// Folder or on a part above it.
#[test]
fn a_highlight_keeps_the_invisible_glass_it_reaches() {
	type Build = fn(&str) -> InstanceBuilder;
	let highlights: [(&str, Build); 3] = [("enabled", highlight), ("disabled", off), ("unseen", |color| unseen(color).with_property("OutlineTransparency", 1.0f32))];
	for (name, highlight) in highlights {
		for (class, kept) in [("itself", true), ("Model", true), ("Folder", false), ("Part", false)] {
			let mut model = ModelBuilder::new("Glass");
			let root = model.model;
			let glass = model.part(&PartSpec { name: "Pane".into(), material: materials::GLASS, transparency: 1.0, ..Default::default() });
			let holder = if class == "itself" { glass } else { model.child(root, InstanceBuilder::new(class).with_name("Holder")) };
			if class != "itself" {
				model.dom.transfer_within(glass, holder);
			}
			model.child(holder, highlight("red"));
			let scene = crate::scene::extract::extract(&model.into_document());
			assert_eq!(scene.parts.iter().any(|part| part.path.ends_with("Pane")), kept, "Glass under one that is {name}, on {class}");
		}
	}
}
