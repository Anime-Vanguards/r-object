//! r-object in a web page (docs/web.md): [`viewer::Viewer`] draws a Roblox model on a canvas with the browser's WebGPU, frame after
//! frame, as [`r_object_render::render::Renderer`] draws a live view.
//!
//! The page does what a browser build cannot: it reads the files, fetches the assets a model names ([`viewer::Viewer::wanted`],
//! [`viewer::Viewer::provide`]) and says when to draw.

// (a browser's canvas is there in a browser's build alone; the rest is tested on any machine)
#[cfg(target_arch = "wasm32")]
mod blit;
#[cfg(any(target_arch = "wasm32", test))]
mod model;
#[cfg(any(target_arch = "wasm32", test))]
mod orbit;
#[cfg(target_arch = "wasm32")]
pub mod viewer;
#[cfg(any(target_arch = "wasm32", test))]
mod weigh;
