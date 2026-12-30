//! Playback helpers shared by the live and clip tests.

use super::Resolved;
use crate::scene::{Scene, load::Document};

/// The scene `resolved` draws at its moment; `document` is left as it was.
#[cfg(test)]
pub(crate) fn drawn_scene(resolved: &Resolved, document: &mut Document) -> Scene {
	let undo = resolved.apply_state(document).unwrap();
	let mut scene = crate::scene::extract::extract(document);
	resolved.apply_history(document, &mut scene);
	undo.restore(document);
	scene
}
