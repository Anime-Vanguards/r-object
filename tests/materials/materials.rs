//! Run the renderer's material tests against the same source and tuning inputs it uses.

#![cfg(test)]

#[path = "../../crates/r-object/src/render"]
pub mod render {
	pub mod materials;
	pub mod scene_scale;
}
