//! The complete frame belongs to the renderer. Passes receive their individual inputs.

use super::*;

/// The effects' textures and bind groups a frame drew with ([`Renderer::effect_bindings`]): the
/// next frame whose emitters, beams and trails name the same textures in the same order takes them as
/// they are. A recorded fight's 368 emitters and 71 beams (145 textures) looked their textures up
/// and made their bind groups again every frame, 1.1 ms of each frame's draw thread.
#[derive(Clone)]
#[doc(hidden)]
pub struct EffectBindings {
	/// Of the scene's effects' textures in order
	#[doc(hidden)]
	pub hash: u64,
	/// The textures, and the views their groups bind
	#[doc(hidden)]
	pub held: Vec<(Arc<GpuTexture>, wgpu::TextureView)>,
	#[doc(hidden)]
	pub particles: Vec<particles::ParticleGroup>,
	#[doc(hidden)]
	pub beams: Vec<Option<Arc<wgpu::BindGroup>>>,
	#[doc(hidden)]
	pub trails: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// Missing/stand-in reports replayed when these bindings are reused
	#[doc(hidden)]
	pub missing: Vec<String>,
	/// Why a beam's or a trail's texture is not drawn, or is drawn from a stand-in, by its URI
	#[doc(hidden)]
	pub ribbon_reasons: HashMap<String, String>,
	/// Until when failed effect loads stand for fresh loads
	#[doc(hidden)]
	pub retry: Option<prepared::Retry>,
	/// True when prepared by an offline view with missing or stand-in textures (never reused by online views)
	#[doc(hidden)]
	pub offline_only: bool,
}

/// A scene ready to draw from any camera.
#[doc(hidden)]
pub struct Prepared {
	#[doc(hidden)]
	pub geometry: Arc<prepared::PreparedGeometry>,
	/// Each view's light grid, and which of them is drawn now
	#[doc(hidden)]
	pub view_lights: Vec<ViewLight>,
	#[doc(hidden)]
	pub view: usize,
	/// While a view draws under levels of detail (`geometry` its copy, render::levels): the shared
	/// preparation, which its shadow maps draw from, at full detail as Studio draws shadows (a
	/// Performance mesh at its third level cast its full shadow, notes/cost.md "Levels of detail")
	#[doc(hidden)]
	pub casters: Option<Arc<prepared::PreparedGeometry>>,
	#[doc(hidden)]
	pub immutable: bool,
	/// Every local light (each view binds those it can see, `view_lights`)
	#[doc(hidden)]
	pub lights: Vec<LightData>,
	#[doc(hidden)]
	pub environment: Arc<EnvironmentMaps>,
	/// GlobalShadows with the sun or moon lighting: each view draws its cascades (`sun_cascades`)
	#[doc(hidden)]
	pub sun_shadows: bool,
	#[doc(hidden)]
	pub bounds: Option<(Vec3, Vec3)>,
	/// Lighting's directional light (environment::direct_light): towards it, and its strength as a
	/// share of Brightness
	#[doc(hidden)]
	pub sun_direction: Vec3,
	#[doc(hidden)]
	pub sun_strength: Vec3,
	/// Each beam's texture bind group (white where its texture cannot be loaded)
	#[doc(hidden)]
	pub beam_textures: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// Each trail's texture bind group (as beams')
	#[doc(hidden)]
	pub trail_textures: Vec<Option<Arc<wgpu::BindGroup>>>,
	/// The scene's Highlights, when any covers a drawn part.
	#[doc(hidden)]
	pub highlights: Option<Arc<highlights::PreparedHighlights>>,
	/// Every emitter's particles and texture
	#[doc(hidden)]
	pub particles: particles::PreparedParticles,
}

/// The light grid as one view reads it.
#[doc(hidden)]
pub struct ViewLight {
	#[doc(hidden)]
	pub light_box: Option<light_box::LightBox>,
	/// [`lightgrid::Place::sun_apart`]
	#[doc(hidden)]
	pub sun_apart: bool,
	#[doc(hidden)]
	pub grid: Option<(wgpu::TextureView, Vec3, Vec3, Option<Vec3>)>,
}

impl std::ops::Deref for Prepared {
	type Target = prepared::PreparedGeometry;

	fn deref(&self) -> &Self::Target {
		&self.geometry
	}
}

impl Prepared {
	/// The light grid of the view drawn now.
	#[doc(hidden)]
	pub fn light(&self) -> Option<&ViewLight> {
		self.view_lights.get(self.view)
	}

	/// What shadow maps draw (and the shadow cache keys on): the shared preparation, at full detail.
	#[doc(hidden)]
	pub fn casters(&self) -> &Arc<prepared::PreparedGeometry> {
		self.casters.as_ref().unwrap_or(&self.geometry)
	}
}
