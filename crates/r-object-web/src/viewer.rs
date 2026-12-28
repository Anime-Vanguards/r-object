//! The calls a page makes ([`Viewer`]).

use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use r_object_assets::AssetConfig;
use r_object_render::render::gpu::{Gpu, GpuAdapter};
use r_object_render::render::{RenderStats, Renderer, ViewRequest};
use r_object_render::scene::Scene;
use wasm_bindgen::prelude::*;

use crate::blit::Blit;
use crate::model::Model;
use crate::orbit::drawn_size;

/// The textures a surface's pipeline binds: 17 of the frame's and 5 of its material's (render::pipelines). WebGPU promises 16;
/// what a browser gives beyond that is the GPU's
const TEXTURES: u32 = 22;

#[wasm_bindgen(module = "/src/ahead.js")]
extern "C" {
	fn side_by_side(make: &mut dyn FnMut()) -> js_sys::Promise;
}

#[wasm_bindgen(start)]
fn start() {
	// (a panic ends the module: its words are all the page gets)
	std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&format!("r-object: {info}").into())));
	r_object_render::render::in_draw::inner_pool();
}

fn thrown(error: anyhow::Error) -> JsValue {
	js_sys::Error::new(&format!("{error:#}")).into()
}

/// A model on a canvas.
#[wasm_bindgen]
pub struct Viewer {
	gpu: Arc<Gpu>,
	model: Model,
	surface: wgpu::Surface<'static>,
	surface_format: wgpu::TextureFormat,
	size: (u32, u32),
	blit: Blit,
	/// The frame on the canvas, given back to the renderer once the next is drawn
	shown: Option<wgpu::Texture>,
	stats: RenderStats,
	/// The pipelines every model needs, compiled ahead of the frames that draw with them, and those with the ones this model adds
	common: js_sys::Promise,
	ready: js_sys::Promise,
}

#[wasm_bindgen]
impl Viewer {
	/// A viewer that draws on `canvas`, on the GPU the browser gives. A canvas past what is drawn at ([`Viewer::resize`]) is made
	/// smaller.
	pub async fn create(canvas: web_sys::HtmlCanvasElement) -> Result<Viewer, JsValue> {
		Self::open(canvas).await.map_err(thrown)
	}

	/// Shows the model or place in `bytes` (`.rbxm`, `.rbxmx`, `.rbxl`, `.rbxlx`), framed whole. Its assets are asked for next
	/// ([`Viewer::wanted`]); the model before and its assets are let go of. Throws for a file it cannot read and for one that takes
	/// too much memory once it is unpacked (docs/web.md), and then still has the model before.
	pub fn load(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
		let quality = self.model.quality;
		self.model.load(bytes).map_err(thrown)?;
		let more = compiled_ahead(&self.model.renderer, self.model.scene(), quality);
		self.ready = js_sys::Promise::all(&js_sys::Array::of2(&self.common, &more));
		Ok(())
	}

	/// What of the model is not drawn as it is in Roblox, a line each: recorded terrain, which is left out here, and what
	/// r-object warns of anywhere.
	#[wasm_bindgen(getter)]
	pub fn warnings(&self) -> Vec<String> {
		self.model.warnings().to_vec()
	}

	/// The assets the model draws with that the page has not been asked for yet, by content URI: an asset once, whatever the
	/// model calls it by. The page fetches what it can, gives each ([`Viewer::provide`]) and asks again: a texture pack names
	/// more. Empty once there is nothing more to ask for. A model loaded again asks for everything again.
	pub fn wanted(&mut self) -> Vec<String> {
		self.model.wanted()
	}

	/// Gives the viewer the content of an asset the model asked for. Throws for one it did not ask for, and for one that takes
	/// too much memory once it is decoded (docs/web.md).
	pub fn provide(&mut self, uri: &str, bytes: Vec<u8>) -> Result<(), JsValue> {
		self.model.provide(uri, bytes).map_err(thrown)
	}

	/// The size to draw at, in the canvas's own pixels. One with a side past 8192 or what the GPU has, or with more pixels than
	/// 4096 x 4096, is made smaller in its own shape.
	pub fn resize(&mut self, width: u32, height: u32) {
		let size = drawn_size(width, height, self.gpu.device.limits().max_texture_dimension_2d);
		if size != self.size {
			self.size = size;
			self.configure();
		}
	}

	/// The Roblox graphics quality level to draw at (1-21), or none for everything at full detail.
	pub fn set_quality(&mut self, level: Option<u32>) {
		self.model.quality = level.map(|level| level.clamp(1, 21));
	}

	/// Turns the camera around the model, in degrees.
	pub fn turn(&mut self, yaw: f32, pitch: f32) {
		self.model.orbit.turn(yaw, pitch);
	}

	/// Moves the camera towards the model (`factor` below 1) or away from it.
	pub fn zoom(&mut self, factor: f32) {
		self.model.orbit.zoom(factor);
	}

	/// Moves what the camera looks at, by shares of the view's height.
	pub fn pan(&mut self, right: f32, up: f32) {
		self.model.orbit.pan(right, up);
	}

	/// Resolves once the browser is through with compiling ahead what the model draws with, which it starts as the viewer is made
	/// and goes on with as a model is loaded. It is a best effort: it resolves too where something did not compile or was not
	/// foreseen (a quality level chosen since), and a frame that needs that then waits for it, as one drawn before does.
	#[wasm_bindgen(getter)]
	pub fn ready(&self) -> js_sys::Promise {
		self.ready.clone()
	}

	/// Draws the model as it stands and shows it. False while its meshes and textures are still on their way to the GPU, in
	/// turns of a call each: call it again on the page's next frame.
	pub fn draw(&mut self) -> Result<bool, JsValue> {
		self.draw_frame().map_err(thrown)
	}

	/// What the last frame drew, as JSON (`r_object_render::render::RenderStats`).
	#[wasm_bindgen(getter)]
	pub fn stats(&self) -> String {
		serde_json::to_string(&self.stats).unwrap_or_default()
	}

	/// The GPU's name and limits a frame depends on, as one line.
	#[wasm_bindgen(getter)]
	pub fn gpu(&self) -> String {
		let (info, limits) = (&self.gpu.adapter_info, self.gpu.device.limits());
		format!(
			"{:?} {} {} ({:?}); textures per stage {}, storage buffers per stage {}; {:?}",
			info.backend, info.name, info.driver, info.device_type, limits.max_sampled_textures_per_shader_stage, limits.max_storage_buffers_per_shader_stage, self.gpu.features
		)
	}
}

impl Viewer {
	async fn open(canvas: web_sys::HtmlCanvasElement) -> Result<Viewer> {
		let (width, height) = (canvas.width(), canvas.height());
		let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::BROWSER_WEBGPU, ..Default::default() });
		let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).context("the canvas gives no WebGPU surface")?;
		let adapter = instance
			.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), force_fallback_adapter: false })
			.await
			.map_err(|error| anyhow!("this browser gives no WebGPU adapter: {error}"))?;
		let textures = adapter.limits().max_sampled_textures_per_shader_stage;
		if textures < TEXTURES {
			bail!("this browser gives a shader {textures} textures on this GPU, and r-object needs {TEXTURES}");
		}
		// (its values are sRGB-encoded already: the surface takes them as they are)
		let surface_format = surface.get_capabilities(&adapter).formats.first().context("the canvas takes no format")?.remove_srgb_suffix();
		let gpu = Arc::new(Gpu::on_adapter_async(&GpuAdapter { instance, adapter }).await?);
		gpu.device.on_uncaptured_error(Arc::new(|error| web_sys::console::error_1(&format!("r-object: WebGPU: {error}").into())));
		let model = Model::new(gpu.clone(), AssetConfig::new("/r-object"))?;
		let blit = Blit::new(&gpu.device, surface_format);
		let common = compiled_ahead(&model.renderer, None, None);
		let size = drawn_size(width, height, gpu.device.limits().max_texture_dimension_2d);
		let viewer = Viewer { gpu, model, surface, surface_format, size, blit, shown: None, stats: RenderStats::default(), ready: common.clone(), common };
		viewer.configure();
		Ok(viewer)
	}

	fn configure(&self) {
		self.surface.configure(
			&self.gpu.device,
			&wgpu::SurfaceConfiguration {
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
				format: self.surface_format,
				width: self.size.0,
				height: self.size.1,
				present_mode: wgpu::PresentMode::AutoVsync,
				desired_maximum_frame_latency: 2,
				alpha_mode: wgpu::CompositeAlphaMode::Opaque,
				view_formats: vec![],
			},
		);
	}

	fn draw_frame(&mut self) -> Result<bool> {
		let Some((image, stats)) = self.model.frame(self.size, true)? else { return Ok(false) };
		let drawn = image.texture.context("the renderer gave no texture")?;
		let target = self.surface.get_current_texture().context("the canvas has no frame to draw on")?;
		let commands = self.blit.encode(&self.gpu.device, &drawn, &target.texture);
		self.gpu.submit([commands]);
		target.present();
		if let Some(old) = self.shown.replace(drawn) {
			self.model.renderer.give_back(old);
		}
		self.stats = stats;
		Ok(true)
	}
}

/// Has the browser compile what any model draws with, or what `scene`'s parts add to that.
fn compiled_ahead(renderer: &Renderer, scene: Option<&Scene>, quality: Option<u32>) -> js_sys::Promise {
	let view = ViewRequest { quality, ..Default::default() };
	side_by_side(&mut || renderer.make_pipelines_apart(scene, &view))
}

/// The ID of the asset a URI names, for a page that has a file per asset. None for what such a file is not: an asset pinned to
/// a version (`rbxassetid://42&version=1`), a thumbnail (`rbxthumb://`), a file of a Roblox install or a local one.
#[wasm_bindgen]
pub fn asset_id(uri: &str) -> Option<String> {
	crate::model::asset_id(uri).map(|id| id.to_string())
}
