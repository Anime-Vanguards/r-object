//! The calls a page makes ([`Viewer`]).

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use r_object::r_object_assets::{AssetConfig, Assets, ContentId};
use r_object::render::gpu::{Gpu, GpuAdapter};
use r_object::render::{Background, ClipKept, RenderStats, Renderer, ViewRequest};
use r_object::scene::{Scene, extract, load};
use wasm_bindgen::prelude::*;

use crate::blit::Blit;
use crate::orbit::Orbit;

/// The texture side a browser has to offer; no view is asked for past it
const MAX_SIDE: u32 = 8192;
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
	r_object::init_threads();
}

fn thrown(error: anyhow::Error) -> JsValue {
	js_sys::Error::new(&format!("{error:#}")).into()
}

/// A model on a canvas.
#[wasm_bindgen]
pub struct Viewer {
	gpu: Arc<Gpu>,
	assets: Assets,
	renderer: Renderer,
	/// What the renderer keeps of a frame for the next
	kept: ClipKept,
	surface: wgpu::Surface<'static>,
	surface_format: wgpu::TextureFormat,
	size: (u32, u32),
	blit: Blit,
	/// The frame on the canvas, given back to the renderer once the next is drawn
	shown: Option<wgpu::Texture>,
	scene: Option<Scene>,
	/// What the page was asked for already, so that an asset it cannot get is not asked for for ever
	asked: HashSet<String>,
	orbit: Orbit,
	quality: Option<u32>,
	stats: RenderStats,
	/// The pipelines the browser compiles ahead of the frames that draw with them
	ready: js_sys::Promise,
}

#[wasm_bindgen]
impl Viewer {
	/// A viewer that draws on `canvas`, on the GPU the browser gives.
	pub async fn create(canvas: web_sys::HtmlCanvasElement) -> Result<Viewer, JsValue> {
		Self::open(canvas).await.map_err(thrown)
	}

	/// Shows the model or place in `bytes` (`.rbxm`, `.rbxmx`, `.rbxl`, `.rbxlx`), framed whole. Its assets are asked for next
	/// ([`Viewer::wanted`]).
	pub fn load(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
		let document = load::read_bytes(bytes).map_err(thrown)?;
		let scene = extract::extract(&document);
		let more = compiled_ahead(&self.renderer, Some(&scene), self.quality);
		self.ready = js_sys::Promise::all(&js_sys::Array::of2(&self.ready, &more));
		self.scene = Some(scene);
		self.kept = ClipKept::new();
		self.orbit = Orbit::default();
		Ok(())
	}

	/// The assets the model draws with that the page has not been asked for yet, by content URI. The page fetches what it can,
	/// gives each ([`Viewer::provide`]) and asks again: a texture pack names more. Empty once there is nothing more to ask for.
	pub fn wanted(&mut self) -> Vec<String> {
		let Some(scene) = &self.scene else { return Vec::new() };
		let mut uris: Vec<String> = r_object::render::downloads(scene).into_iter().map(|r_object::r_object_assets::Download::Asset(uri)| uri).collect();
		for uri in uris.clone() {
			if self.assets.is_provided(&uri)
				&& let Ok(fetched) = self.assets.fetch(&uri)
				&& let Ok(pack) = r_object::render::texture_pack::parse(&fetched.bytes)
			{
				uris.extend(pack.maps().map(str::to_string));
			}
		}
		uris.retain(|uri| !self.assets.is_provided(uri) && self.asked.insert(uri.clone()));
		uris
	}

	/// Gives the viewer the content of an asset it asked for.
	pub fn provide(&self, uri: &str, bytes: Vec<u8>) -> Result<(), JsValue> {
		self.assets.provide(uri, bytes).map_err(|error| thrown(error.into()))
	}

	/// The size to draw at, in the canvas's own pixels.
	pub fn resize(&mut self, width: u32, height: u32) {
		let side = self.gpu.device.limits().max_texture_dimension_2d.min(MAX_SIDE);
		let size = (width.clamp(1, side), height.clamp(1, side));
		if size != self.size {
			self.size = size;
			self.configure();
		}
	}

	/// The Roblox graphics quality level to draw at (1-21), or none for everything at full detail.
	pub fn set_quality(&mut self, level: Option<u32>) {
		self.quality = level.map(|level| level.clamp(1, 21));
	}

	/// Turns the camera around the model, in degrees.
	pub fn turn(&mut self, yaw: f32, pitch: f32) {
		self.orbit.turn(yaw, pitch);
	}

	/// Moves the camera towards the model (`factor` below 1) or away from it.
	pub fn zoom(&mut self, factor: f32) {
		self.orbit.zoom(factor);
	}

	/// Moves what the camera looks at, by shares of the view's height.
	pub fn pan(&mut self, right: f32, up: f32) {
		self.orbit.pan(right, up);
	}

	/// Settles once the browser has compiled what the model draws with, which it starts as the viewer is made and goes on with
	/// as a model is loaded. A frame drawn before that waits for all of it.
	#[wasm_bindgen(getter)]
	pub fn ready(&self) -> js_sys::Promise {
		self.ready.clone()
	}

	/// Draws the model as it stands and shows it.
	pub fn draw(&mut self) -> Result<(), JsValue> {
		self.draw_frame().map_err(thrown)
	}

	/// What the last frame drew, as JSON (`r_object::render::RenderStats`).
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
		let size = (canvas.width().max(1), canvas.height().max(1));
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
		let mut config = AssetConfig::new("/r-object");
		config.offline = true;
		let assets = Assets::new(config);
		let renderer = Renderer::new(gpu.clone(), assets.clone())?;
		let blit = Blit::new(&gpu.device, surface_format);
		let ready = compiled_ahead(&renderer, None, None);
		let viewer = Viewer {
			gpu,
			assets,
			renderer,
			kept: ClipKept::new(),
			surface,
			surface_format,
			size,
			blit,
			shown: None,
			scene: None,
			asked: HashSet::new(),
			orbit: Orbit::default(),
			quality: None,
			stats: RenderStats::default(),
			ready,
		};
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

	fn draw_frame(&mut self) -> Result<()> {
		let scene = self.scene.as_ref().context("no model is loaded")?;
		let (width, height) = self.size;
		if !self.orbit.is_framed() {
			self.orbit.frame(self.renderer.framing_bounds(scene), width, height);
		}
		let view = ViewRequest { width, height, camera: self.orbit.camera(), background: Background::Sky, texture: true, quality: self.quality, ..Default::default() };
		let (mut images, stats) = self.renderer.render_kept(scene, &[view], &self.kept)?;
		let drawn = images.pop().and_then(|image| image.texture).context("the renderer gave no texture")?;
		let target = self.surface.get_current_texture().context("the canvas has no frame to draw on")?;
		let commands = self.blit.encode(&self.gpu.device, &drawn, &target.texture);
		self.gpu.submit([commands]);
		target.present();
		if let Some(old) = self.shown.replace(drawn) {
			self.renderer.give_back(old);
		}
		self.stats = stats;
		Ok(())
	}
}

/// Has the browser compile what any model draws with, or what `scene`'s parts add to that.
fn compiled_ahead(renderer: &Renderer, scene: Option<&Scene>, quality: Option<u32>) -> js_sys::Promise {
	let view = ViewRequest { quality, ..Default::default() };
	side_by_side(&mut || renderer.make_pipelines_apart(scene, &view))
}

/// Whether a URI names something a page has to fetch: not a file of a Roblox install, nor a local one.
#[wasm_bindgen]
pub fn asset_id(uri: &str) -> Option<String> {
	match ContentId::parse(uri) {
		Ok(ContentId::Asset { id, .. }) => Some(id.to_string()),
		_ => None,
	}
}
