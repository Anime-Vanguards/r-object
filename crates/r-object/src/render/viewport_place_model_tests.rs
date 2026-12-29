//! What a model shows where Studio leaves a ViewportFrame empty (recorded_viewport_place_tests.rs has what Studio does): r-object's own rule, so
//! no match with Studio and no marker for the parity page.

use super::recorded_viewport_place_tests::{DRAWN, boards, emptied, shows};
use crate::scene::load::Document;
use rbx_dom_weak::{InstanceBuilder, WeakDom};

/// A model has no PlayerGui to be in: its ViewportFrames draw, as they do once the GUI is there, and `warnings` says that Studio leaves
/// them empty in the part.
#[test]
fn a_model_draws_viewport_frames_and_says_studio_does_not() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	boards(root, &mut dom, |dom, board, gui| {
		dom.insert(board, gui);
	});
	assert_eq!(emptied(&shows("a model", &Document::new(dom), &DRAWN)), 2);
}
