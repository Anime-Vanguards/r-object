//! The wgpu renderer.
//!
//! One [`Renderer`] per process holds the GPU device, the pipelines and the resource caches;
//! [`Renderer::render`] may be called from many threads at once. A render prepares the scene once
//! (geometry and textures from the caches, the instance buffer, the sun's shadow map, the sky
//! lighting) and then draws every requested view of it.

#[doc(hidden)]
pub mod ao;
pub use ao::AoHistory;

#[doc(hidden)]
pub use r_object_base::render::in_base;
#[doc(hidden)]
pub use r_object_scene::render::in_scene;
#[doc(hidden)]
pub use r_object_draw::render::in_draw;
#[doc(hidden)]
mod frame;
pub mod in_light {
    pub use r_object_light::render::in_light::*;
    pub use super::frame::{EffectBindings, Prepared, ViewLight};
}
pub(crate) use in_base::{distance_lod, run_test_read_hook};
use in_base::{INNER_POOL, TEST_READ_HOOKS};
pub(crate) use in_scene::{SUN_SHADOWS, SunShadowQuality};
pub use in_scene::{Background, ViewRequest};
pub(crate) use in_draw::{
    DrawFamilies, ShadowLight, SunPlace, content_key, content_key_checked, inner_pool, local_snapshot_for,
    names_local_file,
};
use in_draw::{DrawItem, HEAD_MESH, InstanceData, LOCAL_LIGHT_FAR_START, MaterialBinding, MaterialKey, MeshVariant, POINT_SHADOW_ACROSS, PartMaterial, SKY_RADIANCE, SUN_BLUR_WIDTH, SUN_DEPTH_AHEAD, SUN_WARP, SunCascade, TEX_DECAL, TEX_DECAL_FACE_ONLY, TEX_DECAL_MESH_UV, TEX_DECAL_TILED, TEX_MATERIAL, WANG_INDEX, decal_runs, decal_tiling, draw_lod, head_mesh, loaded_mesh_local, plain_head, thin_mesh_scale, light_grid_enabled, lod0_distinct_positions, normal_matrix, pack_maps, smooth_union, smoothed_key, sort_point, sun_caster_side, sun_texel, transformed_bounds, unclamped_opacity, view_focus};
pub(crate) use in_light::{SpecularChain, SpecularLevel, view_quality};
use in_light::{EffectBindings, LightData, LiveGrid, Prepared, SKY_CUBE_TEXELS, SKY_LIGHT_TEXELS, SkyAlpha, SkyFaceImages, SkyImages, ViewLight, build_specular_chain, cube_to_halves, decode_fetched_sky_face, decode_sky_face, environment_cache_key, fetch_sky_face, first_sky_level, grid_sun_for, linear, shared_sky_size, sky_stretch_bytes, sky_texels, sun_reach, view_planes};
pub use in_light::EnvironmentMaps;

/// A frame's preparation and what it holds until its views are submitted ([`Renderer::prepare_frame`]).
#[doc(hidden)]
pub struct FrameAhead<'r> {
	admission: Option<crate::budget::GpuAdmission>,
	lease: reuse::Lease<'r>,
	#[doc(hidden)]
	pub prepared: Prepared,
	stats: RenderStats,
}

/// World GUIs planned and being resolved on the dedicated GUI-ahead thread ([`Renderer::kick_world_guis`]),
/// so a live host can launch world-GUI rasterisation right after `Live::frame()` and hand the handle to
/// [`Renderer::render_kept_with_guis`].
pub struct PendingWorldGuis {
	found: std::sync::mpsc::Receiver<AheadGuis>,
}

/// A frame's GUIs found on a thread of their own while its scene was prepared ([`Renderer::render_kept`]): each view's
/// plan, as [`Renderer::finish_views`] would make it (a view placed without the scene's bounds), and what the call that
/// resolves all of their draws gave there (its textures, warnings and failures; None: no draws). finish_views takes
/// them in place of planning and resolving them itself.
struct AheadGuis {
	plans: Vec<(Vec<guis::GuiDraw>, Vec<crate::scene::guis::SkippedGui>)>,
	resolved: Option<guis::ResolvedGuis>,
	/// How long they took on their thread
	took: std::time::Duration,
}

/// What a clip keeps from frame to frame while its camera holds still: its occlusion
/// ([`AoHistory`]), the parts its residency feedback has seen (`residency::ClipResidency`), its
/// last frame's part preparation, its last effect bindings and any offline stand-in textures
/// decoded for this clip (dropped when the clip ends so the shared caches hold zero offline GPU
/// bytes at rest).
#[derive(Default)]
pub struct ClipKept {
	pub ao: AoHistory,
	#[doc(hidden)]
	pub residency: residency::ClipResidency,
	/// Its last frame's preparation, which the next frame's starts from (prepared::ClipGeometry)
	#[doc(hidden)]
	pub geometry: prepared::ClipGeometry,
	/// Its last frame's effect bindings (allows reusing offline stand-in bindings within this clip
	/// without keeping offline GPU values in the shared renderer cache)
	#[doc(hidden)]
	pub effects: Mutex<Option<Arc<EffectBindings>>>,
	/// Zero-alloc fast check for unchanged remote effect bindings
	#[doc(hidden)]
	pub effects_fast: Mutex<Option<live_gpu::FastEffectBindings>>,
	/// Cached `PreparedHighlights` so unchanged Highlights skip per-frame GPU buffer/bind-group creation
	#[doc(hidden)]
	pub highlights_cache: Mutex<Option<live_gpu::CachedHighlights>>,
	/// Persistent live-frame GPU scene state
	#[doc(hidden)]
	pub live_cache: Mutex<Option<live_gpu::LiveGpuCache>>,
	/// Its last view's draws at their levels of detail (levels)
	#[doc(hidden)]
	pub view_draws: Mutex<levels::KeptView>,
	#[doc(hidden)]
	pub maps: streaming::MapStream,
	#[doc(hidden)]
	pub window_guis: Mutex<guis::WindowGuis>,
	/// Persistent per-clip live particle simulation cache (birth-time invariants + LUTs)
	#[doc(hidden)]
	pub particle_sim: Mutex<particles::LiveParticleSimCache>,
	/// Uses the persistent live-frame `GpuScene` fast path ([`ClipKept::live`])
	#[doc(hidden)]
	pub live_gpu: bool,
	/// Its views' contact shade takes one frame's samples as a live scene's does, not a still picture's 24 ([`ClipKept::live`], ao.rs `FRAMES`)
	#[doc(hidden)]
	pub one_frame_shade: bool,
	/// Offline stand-in textures decoded during this clip, keyed by `(cache_key, usage)`
	#[doc(hidden)]
	pub stand_ins: ClipStandIns,
	/// PreparedPart IDs whose missing-asset reasons were already emitted on an earlier frame of this clip
	#[doc(hidden)]
	pub reported_parts: Mutex<std::collections::HashSet<u64, foldhash::fast::RandomState>>,
	/// Per-ViewportFrame clip state so animated ViewportFrame worlds reuse their own prepared parts
	#[doc(hidden)]
	pub worlds: Mutex<HashMap<String, Arc<ClipKept>>>,
	/// The pipelines made on the device when a frame last looked ([`Renderer::save_clip_pipelines`])
	#[doc(hidden)]
	pub pipelines_seen: std::sync::atomic::AtomicU64,
	/// A live view's shadow maps, kept where their casters and projection hold (kept_shadows)
	#[doc(hidden)]
	pub shadows: kept_shadows::KeptShadows,
	/// Its views hold their material maps whole ([`ClipKept::live`])
	#[doc(hidden)]
	pub whole_maps: bool,
	/// Its views keep their shadow maps where their casters held ([`ClipKept::live`])
	#[doc(hidden)]
	pub kept_shadows: bool,
	/// A frame of its the GPU has no room for draws what fits, the loads it refused left out and tried again on later
	/// frames, rather than failing ([`ClipKept::live`], [`Renderer::read_maps`])
	#[doc(hidden)]
	pub room_degrades: bool,
	/// The boxes its last frame's views read the light grid in, which the next frame's go on from
	#[doc(hidden)]
	pub light_boxes: Mutex<Vec<light_box::LightBox>>,
	/// Its last view's camera, to say whether it moved (R_OBJECT_PROFILE's note)
	#[doc(hidden)]
	pub last_camera: Mutex<Option<[u32; 14]>>,
	/// What a client's occlusion culling rasterizes of its parts, kept while they are (hidden_effects)
	#[doc(hidden)]
	pub occluders: KeptOccluders,
	/// Persistent GPU-driven draw metadata, indirect scratch buffers, and occluder cache (`render::indirect`)
	#[doc(hidden)]
	pub indirect: indirect::IndirectScene,
	/// Persistent `blend_order::Listed` and patch deltas kept across frames of a non-live clip (`ClipKept::new()`).
	#[doc(hidden)]
	pub blend_listed: blend_order::ClipListed,
}

/// Each part's occluder ([`crate::cost::part_occluder`], with the box its triangles lie in; None: it occludes nothing)
/// by the part's place in memory, kept with the part so that place is its own while it is kept.
#[doc(hidden)]
pub type KeptOccluders = Mutex<HashMap<usize, (Arc<Part>, Option<KeptOccluder>)>>;
#[doc(hidden)]
pub type KeptOccluder = Arc<(crate::cost::Occluder, (Vec3, Vec3))>;

#[derive(Default)]
#[doc(hidden)]
pub struct ClipStandIns(Mutex<HashMap<(String, resources::TextureUse), Arc<resources::GpuTexture>>>);

impl ClipKept {
	pub fn new() -> Self {
		Self::default()
	}

	/// What a live view keeps from frame to frame ([`Renderer::render_kept`]): its material maps held whole, so no
	/// frame waits for the GPU to say which of their levels its fragments pick (render::residency: a clip's still
	/// camera skips that wait, a player's moving one would not; the lobby of a game's maps read whole holds about
	/// 1.5 times what it samples, the same picture), and its shadow maps kept where their casters held, the lights and
	/// sun cascades a changed part reached drawn again (kept_shadows), a light's faces only where it reached
	/// (kept_shadows::SplitLight). `R_OBJECT_LIVE_RESIDENCY=1` reads the maps' levels as a clip's frames do,
	/// `R_OBJECT_LIVE_SHADOWS=0` draws every shadow map every frame, `R_OBJECT_STATIC_SHADOW_SPLIT=0` draws a light's faces whole
	/// when a part it reaches changed.
	///
	/// A live frame the GPU has no room for (past `R_OBJECT_GPU_ROOM_PERCENT` of the process's budget, [`GPU_FULL`]) is drawn
	/// with what fits, as a Roblox client goes on drawing when its GPU is full: a mesh or texture refused is left out (a
	/// material map stays at the levels it holds), said among the frame's missing assets and counted
	/// ([`RenderStats::room_refused`]), and loaded again on a later frame; what the renderer keeps unused is let go of
	/// to make room ([`Renderer::trim`]). A frame of any other render still fails, which keeps a batch from taking the
	/// machine's memory (`gpu_room`). `R_OBJECT_LIVE_GPU_ROOM=fail`: a live frame fails too, as before.
	pub fn live() -> Self {
		let switch = |name: &str, value: &str| std::env::var(name).is_ok_and(|set| set == value);
		Self {
			whole_maps: !switch("R_OBJECT_LIVE_RESIDENCY", "1"),
			kept_shadows: !switch("R_OBJECT_LIVE_SHADOWS", "0"),
			room_degrades: !switch("R_OBJECT_LIVE_GPU_ROOM", "fail"),
			shadows: kept_shadows::KeptShadows::new(!switch("R_OBJECT_STATIC_SHADOW_SPLIT", "0")),
			live_gpu: true,
			one_frame_shade: true,
			..Self::new()
		}
	}

	/// Whether its frames the GPU has no room for draw what fits ([`ClipKept::live`]) or fail.
	pub fn room_degrading(mut self, on: bool) -> Self {
		self.room_degrades = on;
		self
	}
}

pub mod beams {
    pub use r_object_effects::render::beams::*;
    #[doc(hidden)]
    pub mod in_render;
}
#[doc(hidden)]
pub use r_object_draw::render::blend_order;
#[doc(hidden)]
pub use r_object_light::render::bloom;
pub use r_object_scene::render::camera;
#[doc(hidden)]
pub use r_object_gui::render::chrome;
pub use r_object_draw::render::clouds;
pub mod composite {
    pub use r_object_draw::render::composite::*;
    #[doc(hidden)]
    pub mod in_render;
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::composite::in_draw::{from_key, has_local_file};
}
#[doc(hidden)]
pub use r_object_draw::render::culling;
#[doc(hidden)]
pub mod indirect;
#[doc(hidden)]
pub use r_object_draw::render::megabuffer;
#[doc(hidden)]
pub mod detail;
#[doc(hidden)]
pub use r_object_draw::render::downloads;
#[doc(hidden)]
pub use r_object_light::render::kept_skies;
pub mod environment {
    pub use r_object_light::render::environment::*;
}
pub use r_object_draw::render::geometry;
pub use r_object_draw::render::gpu;
pub use r_object_draw::render::gpu_lost;
pub use r_object_draw::render::gpu_scene;
pub use r_object_draw::render::software_turns;
#[doc(hidden)]
pub mod live_gpu;
pub mod guis {
    pub use r_object_gui::render::guis::*;
    pub use r_object_effects::render::gui_pass::{GuiPipelines, WindowUniform};
    #[doc(hidden)]
    pub mod in_render;
    pub(crate) use crate::render::Renderer;
    pub(crate) use crate::render::guis::in_render::WindowGuis;
    pub use crate::render::guis::in_render::FrameGuis;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::camera::Camera;
    #[allow(unused_imports)]
    pub(crate) use r_object_gui::render::gui_fit::Fit;
    #[allow(unused_imports)]
    pub(crate) use r_object_gui::render::gui_files::{GUI_CHUNK, GuiImage};
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::resources::GpuTexture;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::guis::in_scene::{Gui, GuiKind, TextPanel, ViewportKind};
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::pipelines::OUTPUT_FORMAT;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::Scene;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::in_scene::ViewRequest;
    #[allow(unused_imports)]
    pub(crate) use crate::render::r_interface;
}
#[doc(hidden)]
pub use r_object_gui::render::gui_files;
#[doc(hidden)]
pub use r_object_gui::render::gui_fit;
#[doc(hidden)]
pub use r_object_gui::render::gui_letters;
#[doc(hidden)]
pub use r_object_draw::render::highlights;
#[doc(hidden)]
pub mod kept_shadows;
#[doc(hidden)]
pub use r_object_draw::render::ids;
#[doc(hidden)]
pub use r_object_draw::render::levels;
#[doc(hidden)]
pub use r_object_light::render::light_box;
#[doc(hidden)]
pub use r_object_draw::render::light_clusters;
#[doc(hidden)]
pub use r_object_light::render::nv12;
pub(crate) use nv12::VideoReadback;
#[doc(hidden)]
pub use r_object_draw::render::organic_noise;
#[doc(hidden)]
pub use r_object_draw::render::own_art;
#[doc(hidden)]
pub use r_object_draw::render::own_sky;
#[doc(hidden)]
pub use r_object_draw::render::plastic_grain;
pub mod lightgrid {
    pub use r_object_light::render::lightgrid::*;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::lightgrid::in_scene::{is_filler, is_local_filler};
}
pub use r_object_draw::render::materials;
pub use r_object_draw::render::scene_scale;
pub mod particles {
    pub use r_object_effects::render::particles::*;
    #[doc(hidden)]
    pub mod in_render;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::camera::Camera;
    #[allow(unused_imports)]
    pub(crate) use r_object_effects::render::particles::in_light::{LoadedAs, ParticleGroup};
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::particles::in_scene::NORMALS;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::particles::ParticleEmitter;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::Scene;
}
#[doc(hidden)]
pub use r_object_draw::render::pipelines;
#[doc(hidden)]
pub use r_object_light::render::post;
#[doc(hidden)]
pub use r_object_draw::render::prepared;
pub mod prewarm;
pub use prewarm::{CpuPrewarm, CpuPrewarmStats};
#[doc(hidden)]
pub use r_object_draw::render::profile;
#[doc(hidden)]
pub mod readback;
#[doc(hidden)]
pub use r_object_draw::render::renderdoc;
#[doc(hidden)]
pub mod residency;
pub use readback::PendingView;
pub use r_object_draw::render::resources;
#[doc(hidden)]
pub use r_object_draw::render::reuse;
#[doc(hidden)]
pub use r_object_draw::render::runs;
#[doc(hidden)]
pub mod shadow_reuse;
pub use r_object_draw::render::shader_dir;
pub use r_object_gui::render::r_interface;
#[doc(hidden)]
pub mod skinning {
    pub use r_object_draw::render::skinning::*;
    #[doc(hidden)]
    pub mod in_render;
    pub(crate) use crate::render::Renderer;
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::resources::{GpuMesh, PooledVertexBuffer, StampProof};
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::bones::Skeleton;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::skinning::in_scene::bind_cframe;
}
#[doc(hidden)]
pub mod streaming;
#[doc(hidden)]
pub use r_object_draw::render::surface_atlas;
pub use streaming::ReadAhead;
#[doc(hidden)]
pub mod texels {
    pub use r_object_draw::render::texels::*;
    #[doc(hidden)]
    pub mod in_render;
}
#[doc(hidden)]
pub use r_object_draw::render::wang_index;
#[doc(hidden)]
pub mod texture_files {
    pub use r_object_draw::render::texture_files::*;
    #[doc(hidden)]
    pub mod in_render;
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::resources::GpuTexture;
    #[allow(unused_imports)]
    pub(crate) use r_object_draw::render::texels::TextureUse;
}
pub use r_object_draw::render::texture_pack;
pub mod trails {
    pub use r_object_effects::render::trails::*;
    #[doc(hidden)]
    pub mod in_render;
}
#[doc(hidden)]
pub use r_object_light::render::voxel_field;
pub use downloads::{downloads, name_bytes, texture_packs, view_downloads};

use std::collections::HashMap;
use std::sync::Arc;
use web_time::Instant;

use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, DMat4, DVec2, DVec3, Mat4, Vec2, Vec3, Vec4};
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::Serialize;
use wgpu::util::DeviceExt;

use crate::scene::guis::fnv1a;
use crate::scene::terrain::old_materials;
use crate::scene::{Geometry, LightKind, Materials, Part, Scene, is_editable_image_uri};
use crate::render::in_light::lit_ribbons;
use camera::Camera;
use environment::CubeImage;
use gpu::Gpu;
use materials::MaterialParams;
use pipelines::{DEPTH_FORMAT, HDR_FORMAT, Key, Lazy, OPAQUE_SHARE_FORMAT, OUTPUT_FORMAT, Pipelines, SHADOW_FORMAT, SUN_MOMENTS_FORMAT};
use resources::{Cache, GpuMesh, GpuTexture, LoadError, TextureUse, Weighed};
use texture_pack::TexturePack;
use scene_scale::SCENE_CAP;

pub struct ViewImage {
	pub width: u32,
	pub height: u32,
	/// RGBA8, sRGB-encoded, straight alpha (empty with [`ViewRequest::texture`]).
	pub rgba: Vec<u8>,
	/// With [`ViewRequest::texture`]: the image on the GPU, `Rgba8Unorm` holding sRGB-encoded values
	/// (as egui-wgpu takes a native texture), straight alpha, its passes submitted. Given back
	/// ([`Renderer::give_back`]) once no longer shown, a later view draws into it.
	pub texture: Option<wgpu::Texture>,
	/// With [`ViewRequest::opaque_share`]: per pixel the share of its samples an opaque surface covers
	/// (`R8Unorm`, the image's size), given back like `texture`.
	pub opaque_share: Option<wgpu::Texture>,
	pub camera: Camera,
	/// With [`ViewRequest::ids`]: per pixel, the frontmost part's index in `Scene::parts` + 1 (0 for
	/// none; decals count as their part).
	pub ids: Option<Vec<u32>>,
	/// With [`ViewRequest::ids`]: per pixel, the depth of the surface `ids` names, see-through parts
	/// alike: as [`Layers::depth`] (`near / distance along the view`; 0 where the
	/// ids pass drew nothing).
	pub depth: Option<Vec<f32>>,
	/// With [`ViewRequest::layers`]: the opaque part and its depth at every pixel and the see-through
	/// layers in front of it.
	pub layers: Option<ids::Layers>,
	/// With [`ViewRequest::lod`]: the levels its meshes drew at and the parts left out.
	pub lod: Option<levels::LodView>,
}

#[cfg(not(target_arch = "wasm32"))]
mod analysis_adapter;

pub use ids::Layers;
pub use levels::LodView;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderStats {
	pub prepare_ms: f64,
	/// The immutable part preparation matched an earlier render's current inputs exactly.
	pub geometry_reused: bool,
	/// CPU time obtaining shadow maps, including encoding and submitting them on a cache miss.
	pub sun_shadow_ms: f64,
	pub light_shadow_ms: f64,
	pub assets_ms: f64,
	/// Building the light grid (part of prepare)
	pub light_grid_ms: f64,
	pub draw_ms: f64,
	pub readback_ms: f64,
	/// Skinned meshes posed this render (not found posed in the cache, or a live part's pose changed):
	/// their CPU skinning, and their vertices' upload to the GPU (part of prepare).
	pub skinned: usize,
	pub skin_ms: f64,
	pub skin_upload_ms: f64,
	pub skin_upload_bytes: u64,
	pub parts: usize,
	pub draws: usize,
	pub triangles: u64,
	/// Assets that could not be loaded, with the reason (the part draws without them), each reason once
	/// however many views met it.
	pub missing: Vec<String>,
	/// When some of `missing` need a Roblox account: one line saying which account r-object used, or why it
	/// had none, and what to do ([`r_object_assets::Assets::account_advice`]).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub account: Option<String>,
	/// Local files hashed in full because their volume provided no trusted OS change token
	/// (docs/local-files.md).
	pub untrusted_stamp_hashes: usize,
	/// GUI quads drawn (over every view) and the time spent getting their textures (r-interface's renders
	/// included).
	pub guis: usize,
	pub gui_ms: f64,
	/// The effects: particles drawn at the moment drawn, and the scene's ParticleEmitters (the legacy
	/// effects' among them), beams and trails.
	pub particles: usize,
	pub emitters: usize,
	pub beams: usize,
	pub trails: usize,
	/// The box orbit views framed: the parts as they draw, without a large ground under much smaller things, or, no part drawn, what the effects draw
	/// (None: nothing to frame, the views look at the origin).
	pub framed: Option<[[f32; 3]; 2]>,
	/// What the job should report: GUIs not drawn and why, r-interface's diagnostics.
	#[serde(skip)]
	pub warnings: Vec<String>,
	/// Which GUIs drew and which were skipped (with reasons) across the views rendered.
	#[serde(skip)]
	pub gui_report: crate::scene::guis::GuiReport,
	/// Texture residency (render::residency): its feedback passes' time and the whole step's, and the
	/// material maps whose levels it read and the bytes they added.
	#[serde(skip)]
	pub residency_ms: f64,
	#[serde(skip)]
	pub residency_total_ms: f64,
	#[serde(skip)]
	pub residency_reads: usize,
	#[serde(skip)]
	pub residency_read_bytes: u64,
	/// Waiting for the GPU memory the draw's targets add ([`crate::budget::GpuGate`])
	#[serde(skip)]
	pub gpu_wait_ms: f64,
	/// True when any reused clip part had missing assets already reported on an earlier frame
	#[serde(skip)]
	#[doc(hidden)]
	pub any_missing: bool,
	/// A live view's frame the GPU had no room for: how many of its missing assets were refused for room, the frame
	/// drawn without them ([`ClipKept::live`]). Any other render fails instead.
	#[serde(skip)]
	pub room_refused: usize,
}

impl RenderStats {
	/// Takes over what a ViewportFrame's world, drawn for this picture, warned of and could not load.
	pub(crate) fn take_world(&mut self, world: RenderStats) {
		self.warnings.extend(world.warnings);
		self.missing.extend(world.missing);
		self.any_missing |= world.any_missing;
	}
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct FrameUniform {
	#[doc(hidden)]
	pub view_proj: [[f32; 4]; 4],
	#[doc(hidden)]
	pub inv_view_proj: [[f32; 4]; 4],
	#[doc(hidden)]
	pub shadow_view_proj: [[f32; 4]; 4],
	#[doc(hidden)]
	pub camera_position: [f32; 4],
	#[doc(hidden)]
	pub sun_direction: [f32; 4],
	#[doc(hidden)]
	pub sun_color: [f32; 4],
	#[doc(hidden)]
	pub ambient: [f32; 4],
	#[doc(hidden)]
	pub outdoor_ambient: [f32; 4],
	#[doc(hidden)]
	pub sky_cube: [[f32; 4]; 6],
	#[doc(hidden)]
	pub environment: [f32; 4],
	#[doc(hidden)]
	pub shadow: [f32; 4],
	#[doc(hidden)]
	pub fog_color: [f32; 4],
	#[doc(hidden)]
	pub fog: [f32; 4],
	#[doc(hidden)]
	pub counts: [u32; 4],
	#[doc(hidden)]
	pub viewport: [f32; 4],
	/// The light grid: xyz its minimum corner, w 1 when there is one
	#[doc(hidden)]
	pub light_grid: [f32; 4],
	/// xyz 1 / its size in studs, w OutdoorAmbient's factor where the sky is open
	#[doc(hidden)]
	pub light_grid_scale: [f32; 4],
	/// The sun's shadow cascades: where a point reads each one's map ([`SunCascade::lookup`]), its sphere (centre, radius; 0
	/// unused) and square in the moment atlas (column, side in texels)
	#[doc(hidden)]
	pub shadow_cascades: [[[f32; 4]; 4]; 4],
	#[doc(hidden)]
	pub shadow_spheres: [[f32; 4]; 4],
	#[doc(hidden)]
	pub shadow_regions: [[f32; 4]; 4],
	/// The texels of each cascade's square the atlas holds ([`SunPlace`]): the first's column and row, the last's
	#[doc(hidden)]
	pub shadow_rects: [[f32; 4]; 4],
	/// The way to the sun each cascade's map is drawn along ([`sun_from`])
	#[doc(hidden)]
	pub shadow_axes: [[f32; 4]; 4],
	#[doc(hidden)]
	pub atmosphere: [f32; 4],
	/// The metalness and the sky specular fading with the view depth ([`materials::SPECULAR_FADE`])
	#[doc(hidden)]
	pub specular_fade: [f32; 4],
	/// The sky specular's colour ([`materials::SKY_SPECULAR_COLOUR`]), and w 1 where the sky mirrored is dimmer than the one drawn
	#[doc(hidden)]
	pub sky_specular_colour: [f32; 4],
	/// What the haze surfaces fade into adds to the sky chain's ([`EnvironmentMaps`]'s `haze`): per
	/// cube face (rgb), and w of `haze_shape` 1 when there is any
	#[doc(hidden)]
	pub haze_light: [[f32; 4]; 6],
	#[doc(hidden)]
	pub haze_shape: [f32; 4],
	/// The lights' voxels baked for the view ([`voxel_field`]): xyz its first voxel's index, w 1 when
	/// there is one; xyz its voxels along each axis
	#[doc(hidden)]
	pub voxel_field: [f32; 4],
	#[doc(hidden)]
	pub voxel_field_size: [f32; 4],
	/// Terrain Clouds' dimming of the sun ([`clouds::sun_cover`]): x the share they take off, yz the
	/// camera's X and Z; w the scene's time in seconds (a ForceField's texture moves with it)
	#[doc(hidden)]
	pub cloud_sun: [f32; 4],
	/// The view's lights by cluster ([`light_clusters`]): the tile side, tiles across and down, u32s a
	/// cluster (0: none); the camera's forward axis and the slices per unit of ln(depth)
	#[doc(hidden)]
	pub light_clusters: [f32; 4],
	#[doc(hidden)]
	pub light_cluster_view: [f32; 4],
	/// Where surfaces start taking the local lights' voxels instead of per pixel and where they take
	/// them alone, from the camera, at the view's graphics quality ([`local_light_far`]); both 0: level
	/// 21's 580 and 600 studs (common.wgsl LOCAL_LIGHT_FAR_START, LOCAL_LIGHT_FAR_END)
	#[doc(hidden)]
	pub local_light_far: [f32; 2],
	/// Render pixels per line handle pixel, before the aspect correction.
	#[doc(hidden)]
	pub line_scale: f32,
	/// Samples in the scene colour and depth targets, after the device fallback.
	#[doc(hidden)]
	pub scene_samples: u32,
	/// The view's graphics quality shading ([`quality_shading`]): where the high-quality shading starts fading and
	/// has gone from the camera, how far a part's box may be from the focus to be lit per pixel, the terms left out
	#[doc(hidden)]
	pub quality_shading: [f32; 4],
	/// The view's focus ([`view_focus`]), and how far a part's cluster may be from it with faces turned from the sun
	/// unlit (crate::quality::Quality::back_light_radius)
	#[doc(hidden)]
	pub quality_focus: [f32; 4],
	/// `sun_color` without ColorShift_Top's tint: the light a joint's back takes (mesh.wgsl SHADING_JOINT); w how far the water's
	/// ripples are between their two maps ([`crate::scene::terrain::ripples_between`])
	#[doc(hidden)]
	pub sun_untinted: [f32; 4],
	/// Where the view reads the light grid ([`light_box::uniform`])
	#[doc(hidden)]
	pub light_box_low: [f32; 4],
	#[doc(hidden)]
	pub light_box_high: [f32; 4],
	/// The light ColorShift_Bottom adds to surfaces that face away from the sun or moon.
	#[doc(hidden)]
	pub color_shift_bottom: [f32; 4],
	/// x the camera's near plane over its far one ([`Camera::far_share`]), yzw a ViewportFrame's background drawn under its picture already
	/// ([`Background::Frame`])
	#[doc(hidden)]
	pub planes: [f32; 4],
	/// Water mirror pruning (mesh.wgsl `fs_water`): x conservative world-Y ceiling above which no opaque surface in
	/// reach can be hit, w 1 when active.
	#[doc(hidden)]
	pub water_mirror: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterDepthParams {
	origin_grid: [u32; 4],
	extent: [u32; 4],
}

const WATER_DEPTH_HEADER_WORDS: u32 = 8;

fn water_depth_grid_layout(width: u32, height: u32) -> (u32, u32, u64) {
	let w16 = width.div_ceil(16);
	let h16 = height.div_ceil(16);
	let total_words = WATER_DEPTH_HEADER_WORDS + w16 * h16;
	(w16, h16, u64::from(total_words) * 4)
}

struct WaterMirrorPlan {
	active: bool,
	y_cutoff: Option<f32>,
	wg_rect: Option<[u32; 4]>,
	demote_water_mirrors: bool,
}

#[allow(clippy::too_many_arguments)]
fn plan_water_mirror(
	prepared: &Prepared,
	visible_draws: &[&DrawItem],
	synced: Option<&indirect::SyncedIndirect>,
	camera: &Camera,
	view_proj: Mat4,
	frustum: &culling::Frustum,
	render_width: u32,
	render_height: u32,
	mirror_reach: f32,
	depth_of_field: bool,
	opaque_share: bool,
) -> WaterMirrorPlan {
	let w_row = view_proj.row(3);
	let w_xyz = w_row.truncate();
	let w_abs = w_xyz.abs();
	let z_range = |bounds: &culling::Bounds| {
		let (center, extent) = bounds.center_extent();
		let z_center = w_xyz.dot(center) + w_row.w;
		let z_half = w_abs.dot(extent);
		(z_center - z_half, z_center + z_half)
	};

	let mut has_water_mirrors_visible = false;
	let mut has_non_water_mirror_glass = false;
	let mut has_with_glass = false;
	let mut has_reflecting_water_in_reach = false;
	let mut min_water_y = f32::INFINITY;
	let mut min_water_z = f32::INFINITY;

	let mut inspect_glass = |draw: &DrawItem| {
		if draw.indices.is_empty() {
			return;
		}
		if draw.water_mirrors {
			has_water_mirrors_visible = true;
		} else if draw.glass {
			has_non_water_mirror_glass = true;
		}
		if draw.with_glass {
			has_with_glass = true;
		}
		if draw.water_reflects && mirror_reach > 0.0 {
			if !draw.bounded() || draw.line_handle {
				has_reflecting_water_in_reach = true;
				min_water_y = f32::NEG_INFINITY;
				min_water_z = 0.0;
			} else {
				let (min_z, _) = z_range(&draw.drawn_bounds);
				if min_z < mirror_reach {
					has_reflecting_water_in_reach = true;
					let (center, extent) = draw.drawn_bounds.center_extent();
					min_water_y = min_water_y.min(center.y - extent.y);
					min_water_z = min_water_z.min(min_z);
				}
			}
		}
	};

	if let Some(synced) = synced {
		for &i in &synced.side.glass_draws {
			let draw = &prepared.draws[i as usize];
			if draw.in_frustum(frustum) {
				inspect_glass(draw);
			}
		}
		if has_water_mirrors_visible && !has_non_water_mirror_glass {
			for &i in &synced.side.transparent_draws {
				let draw = &prepared.draws[i as usize];
				if draw.with_glass && !draw.indices.is_empty() && draw.in_frustum(frustum) {
					has_with_glass = true;
					break;
				}
			}
		}
	} else {
		for &draw in visible_draws {
			if draw.glass || draw.with_glass || draw.water_reflects {
				inspect_glass(draw);
			}
		}
	}

	let can_demote = has_water_mirrors_visible && !has_non_water_mirror_glass && !has_with_glass && !depth_of_field && !opaque_share;
	if mirror_reach <= 0.0 || !has_reflecting_water_in_reach {
		return WaterMirrorPlan { active: false, y_cutoff: None, wg_rect: None, demote_water_mirrors: can_demote };
	}

	if let Some(synced) = synced
		&& !synced.side.has_opaque_or_coverage
		&& !synced.side.has_depth_cutout
	{
		return WaterMirrorPlan { active: false, y_cutoff: None, wg_rect: None, demote_water_mirrors: can_demote };
	}

	let rw = render_width as f32;
	let rh = render_height as f32;
	// (past the farthest water: its ray, 166 studs at most, and what shows at its end, up to 11 studs and 0.07 of 350 behind that)
	let reach_limit = mirror_reach + 202.0;
	let turn = camera.world.matrix3.transpose();
	let orthonormal = (turn * camera.world.matrix3).abs_diff_eq(glam::Mat3A::IDENTITY, 1e-4);
	let mut y_valid = orthonormal && camera.pull == 0.0 && min_water_z > camera.near * 1.05;
	let tan_y = (camera.fov.to_radians() * 0.5).tan();
	let tan_x = tan_y * (rw / rh);
	let cam_right = Vec3::from(camera.world.matrix3.x_axis);
	let cam_up = Vec3::from(camera.world.matrix3.y_axis);
	let y_per_stud = (4.0 / rw) * tan_x * cam_right.y.abs() + (4.0 / rh) * tan_y * cam_up.y.abs();

	let mut any_in_reach = false;
	let mut full_screen = false;
	let mut max_y_padded = f32::NEG_INFINITY;
	let mut min_px_x = f32::INFINITY;
	let mut min_px_y = f32::INFINITY;
	let mut max_px_x = f32::NEG_INFINITY;
	let mut max_px_y = f32::NEG_INFINITY;
	let mut scanned = 0usize;
	const MAX_OPAQUE_SCAN: usize = 2048;

	let mut inspect_opaque = |draw: &DrawItem| -> bool {
		if draw.indices.is_empty() || !((!draw.transparent && !draw.decal) || draw.write_depth) {
			return true;
		}
		if !draw.bounded() || draw.line_handle {
			any_in_reach = true;
			full_screen = true;
			y_valid = false;
			return false;
		}
		let (min_z, max_z) = z_range(&draw.drawn_bounds);
		if min_z > reach_limit {
			return true;
		}
		any_in_reach = true;
		scanned += 1;
		if scanned > MAX_OPAQUE_SCAN {
			full_screen = true;
			y_valid = false;
			return false;
		}
		if y_valid {
			let (center, extent) = draw.drawn_bounds.center_extent();
			let z_bound = max_z.min(reach_limit).max(0.0);
			max_y_padded = max_y_padded.max(center.y + extent.y + z_bound * y_per_stud);
		}
		if !full_screen {
			for corner in draw.drawn_bounds.corners() {
				let clip = view_proj * corner.extend(1.0);
				if clip.w <= camera.near || !clip.is_finite() {
					full_screen = true;
					break;
				}
				let ndc_x = clip.x / clip.w;
				let ndc_y = clip.y / clip.w;
				let sx = (ndc_x * 0.5 + 0.5) * rw;
				let sy = (0.5 - ndc_y * 0.5) * rh;
				min_px_x = min_px_x.min(sx);
				min_px_y = min_px_y.min(sy);
				max_px_x = max_px_x.max(sx);
				max_px_y = max_px_y.max(sy);
			}
		}
		true
	};

	if synced.is_some() {
		for draw in &prepared.draws {
			if ((!draw.transparent && !draw.decal) || draw.write_depth) && draw.in_frustum(frustum) && !inspect_opaque(draw) {
				break;
			}
		}
	} else {
		for &draw in visible_draws {
			if !inspect_opaque(draw) {
				break;
			}
		}
	}

	if !any_in_reach {
		return WaterMirrorPlan { active: false, y_cutoff: None, wg_rect: None, demote_water_mirrors: can_demote };
	}

	if y_valid && max_y_padded < min_water_y.min(camera.eye.y) {
		return WaterMirrorPlan { active: false, y_cutoff: None, wg_rect: None, demote_water_mirrors: can_demote };
	}

	let wg_rect = if full_screen {
		[0, 0, render_width.div_ceil(16) - 1, render_height.div_ceil(16) - 1]
	} else {
		if max_px_x + 2.0 < 0.0 || min_px_x - 2.0 >= rw || max_px_y + 2.0 < 0.0 || min_px_y - 2.0 >= rh {
			return WaterMirrorPlan { active: false, y_cutoff: None, wg_rect: None, demote_water_mirrors: can_demote };
		}
		let x0 = (min_px_x - 2.0).floor().clamp(0.0, (render_width - 1) as f32) as u32;
		let y0 = (min_px_y - 2.0).floor().clamp(0.0, (render_height - 1) as f32) as u32;
		let x1 = (max_px_x + 2.0).ceil().clamp(0.0, (render_width - 1) as f32) as u32;
		let y1 = (max_px_y + 2.0).ceil().clamp(0.0, (render_height - 1) as f32) as u32;
		[x0 / 16, y0 / 16, x1 / 16, y1 / 16]
	};

	let y_cutoff = (y_valid && max_y_padded < camera.eye.y && max_y_padded.is_finite()).then_some(max_y_padded);
	WaterMirrorPlan { active: true, y_cutoff, wg_rect: Some(wg_rect), demote_water_mirrors: false }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SunBlurUniform {
	params: [f32; 4],
	depth: [f32; 4],
	region: [f32; 4],
	place: [f32; 4],
	weights: [[[f32; 4]; 4]; 2],
}

/// `R_OBJECT_MOBILE_FAST=1`, and always on Android: lean shaders where they cover what a view draws (mesh.wgsl
/// `fs_opaque_simple`, sky.wgsl `fs_sky_simple`, bloom.wgsl `fs_extract_fast`, resolve.wgsl
/// `fs_resolve_opaque`), the occlusion at [`ao::MOBILE_HEIGHT`] with one sample, and the legacy path. A phone's GPU
/// spills registers on the full shaders (Mali-G71: 154 ms a frame for 8 parts, 30 ms lean). It draws differently from
/// Studio (docs/rendering.md "Choices of our own"), so a service started with it serves only clients that set it
/// (service::changes_output); a desktop with it draws what the phone does.
pub(crate) fn mobile_fast_from_env() -> bool {
	cfg!(target_os = "android") || std::env::var("R_OBJECT_MOBILE_FAST").is_ok_and(|value| value == "1")
}

/// How high a step of a Roblox client's scene target is, in √light after the exposure: it holds 1023 of them up to the root of
/// [`SCENE_CAP`]. Its surfaces
/// get up to half a step of fixed noise either way (mesh.wgsl `grain`), about a third of a level of 255 on a dark surface and an eighth
/// on a bright one: enough to choose the level of a pixel near the middle between two. Recorded the same in windows of 644 x 404 at
/// quality 8, 1000 x 620 at 21 and 1600 x 900; a phone's window and quality 3 are not recorded yet.
#[doc(hidden)]
pub const SCENE_STEP: f32 = 2.785_498 / 1023.0;
const _: () = {
	let top = SCENE_STEP * 1023.0;
	assert!(top * top > SCENE_CAP - 1e-5 && top * top < SCENE_CAP + 1e-5);
};

/// Whether surfaces get the noise of a Roblox client's scene target ([`SCENE_STEP`]): `R_OBJECT_SCENE_STEPS=0` leaves it out. The tests
/// leave it out too, as they compare exact values; the noise's own ask for it ([`Renderer::with_scene_steps`]).
fn scene_steps_from_env() -> bool {
	!crate::testing::on() && !std::env::var("R_OBJECT_SCENE_STEPS").is_ok_and(|value| value == "0")
}

/// The texture flags `fs_opaque_simple` draws as `fs_opaque` does: maps, a material's tiling, vertex colours, how its
/// normal maps and colours are stored, and a texture's alpha where it is ignored. A draw with any other flag (one
/// added later too) draws with the full shader.
#[doc(hidden)]
pub const SIMPLE_OPAQUE_FLAGS: u32 = TEX_COLOR | TEX_NORMAL | TEX_METALNESS | TEX_ROUGHNESS | TEX_MATERIAL | TEX_VERTEX_COLOR | TEX_VERTEX_TINT | TEX_NORMAL_DXT5NM | TEX_NORMAL_RG | TEX_PACK_NORMAL | TEX_SRGB | TEX_ALPHA_IGNORED;

/// Whether `fs_opaque_simple` draws an opaque instance as `fs_opaque` would (within the render test's bounds,
/// `mobile_tests`): standard shading, or Neon without maps (its full branch applies them first); only
/// [`SIMPLE_OPAQUE_FLAGS`]; no surface types (studs and the rest, a SpecialMesh's too: the lean shader reads no
/// surface atlas); no Reflectance, far tiling or detail normals; no terrain, which mixes three places of its maps.
#[doc(hidden)]
pub fn is_simple_opaque(instance: &InstanceData) -> bool {
	let [shading, textures, surfaces, mode] = instance.flags;
	let maps = textures & (TEX_COLOR | TEX_NORMAL | TEX_METALNESS | TEX_ROUGHNESS) != 0;
	let shaded = match shading {
		materials::SHADING_STANDARD => true,
		materials::SHADING_NEON => !maps,
		_ => false,
	};
	shaded && textures & !SIMPLE_OPAQUE_FLAGS == 0 && surfaces == 0 && mode != UV_TERRAIN && instance.params[2] == 0.0 && instance.texture[0] == 0.0 && instance.lobe[2] == 0.0
}

/// Whether a view's opaque parts can draw with `fs_opaque_simple` (those [`is_simple_opaque`], their bounding spheres
/// `simple_bounds`): it covers no local lights, Atmosphere or ViewportFrame, and shades every part at the high quality,
/// per pixel, with no sun on the faces turned from it, so each of those parts must lie wholly within the quality's
/// radii (`Frame.quality_shading`, `quality_focus`): the high quality's from the camera, the per-pixel one from the camera
/// and from the focus (either may be the one measured from: [`EYE_TIERS`]), the faces turned from the sun's from the focus.
/// Unbounded radii (held to 1e9 studs) hold every part; at level 21 the per-pixel radius is 1,200 studs and the
/// back-light one 599.5, so a view reaching past them draws its parts the full way.
#[doc(hidden)]
pub fn lean_opaque_view(frame: &FrameUniform, simple_bounds: impl IntoIterator<Item = (Vec3, f32)>) -> bool {
	let camera = Vec3::new(frame.camera_position[0], frame.camera_position[1], frame.camera_position[2]);
	let focus = Vec3::new(frame.quality_focus[0], frame.quality_focus[1], frame.quality_focus[2]);
	let (high_quality, per_pixel, back_light) = (frame.quality_shading[0], frame.quality_shading[2], frame.quality_focus[3]);
	let within = |(center, radius): (Vec3, f32)| {
		let (from_camera, from_focus) = (center.distance(camera) + radius, center.distance(focus) + radius);
		from_camera < high_quality && from_camera < per_pixel && from_focus < per_pixel && from_focus < back_light
	};
	frame.counts[0] == 0 && frame.atmosphere[3] == 0.0 && frame.counts[3] & 8 == 0 && simple_bounds.into_iter().all(within)
}

/// Which lean mobile shaders a view draws with ([`mobile_fast_from_env`]), decided before its pipelines are listed so
/// that a phone makes the ones it draws with and none of the full ones they stand in for.
#[derive(Clone, Copy, Default)]
struct LeanView {
	/// the opaque parts [`is_simple_opaque`] ([`lean_opaque_view`])
	opaque: bool,
	/// the sky without stars, clouds or an Atmosphere's haze
	sky: bool,
	/// the bloom's extract from a view without supersampling: one load, nothing to average
	bloom_extract: bool,
	/// the display transform without supersampling or effects past the bloom ([`ResolveUniform::pipeline`])
	resolve: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkyUniform {
	params: [f32; 4],
	background: [f32; 4],
	sun: [f32; 4],
	moon: [f32; 4],
	bodies: [f32; 4],
	/// The skybox's images: x 1 when drawn from them, y sample count, z SKY_RADIANCE
	images: [f32; 4],
	/// SkyboxOrientation's rotation, by columns
	rotation: [[f32; 4]; 3],
	/// The time of day's display tints above and below (w 1 when tinted)
	tint_above: [f32; 4],
	tint_below: [f32; 4],
	/// The Atmosphere ([`environment::AtmosphereParams`])
	haze: [f32; 4],
	haze_color: [f32; 4],
	haze_light: [[f32; 4]; 6],
	glare: [f32; 4],
	decay: [f32; 4],
	glare_sun: [f32; 4],
	/// The camera's rays ([`Camera::ray_unprojection`])
	rays: [[f32; 4]; 4],
	/// Terrain Clouds ([`clouds::sky_uniform`])
	clouds: [[f32; 4]; 6],
	/// The stars ([`star_uniform`])
	stars: [f32; 4],
}

/// The stars for the sky pass (shaders/sky.wgsl `under_stars`): x how many (StarCount up to
/// [`environment::STARS_MAX`], 0 without), y the scale of their opacity
/// ([`environment::star_light`]), z the side of a star in the target's pixels (the supersampling
/// factor: Studio draws each star one pixel across, whatever the field of view), w which stars
/// ([`environment::Stars`]). A Sky draws them only with CelestialBodiesShown, and the default sky without a Sky draws
/// 3,000 (sim client: the same count as a Sky at StarCount 3,000); a ViewportFrame's sky draws none (not measured).
#[doc(hidden)]
pub fn star_uniform(environment: &crate::scene::Environment, supersample: u32) -> [f32; 4] {
	let sky = match &environment.sky {
		Some(sky) => sky,
		None => &Default::default(),
	};
	if !sky.celestial_bodies_shown || environment.viewport.is_some() || sky.star_count <= 0 {
		return [0.0; 4];
	}
	let Some((scale, stars)) = environment::star_light(environment.clock_time, environment.geographic_latitude, environment.environment_diffuse_scale) else {
		return [0.0; 4];
	};
	let which = match stars {
		environment::Stars::Night => 0.0,
		environment::Stars::Twilight => 1.0,
		environment::Stars::Day => 2.0,
	};
	[sky.star_count.min(environment::STARS_MAX) as f32, scale, supersample as f32, which]
}

/// The sun's and the moon's discs (sky-sun, sky-elements): their texture, a square of
/// Sun / MoonAngularSize facing the viewer, adds its value times a weight to the scene's √ radiance;
/// the sun 1.11 (its centre (√sky + 1.11)² over skyboxes of gray 0 to 255, at -3 to 0 EV, whatever the
/// Brightness), the moon 1.392 (the disc's pixels against its picture's over a black sky, studio-automation studio-greys
/// 3d-light/lane-discs-south-43 and -90: 1.3919 to 1.3925 at nine hours from 18:12 to 4:00), of which the hour shows a share
/// ([`environment::moon_disc`]). With an Atmosphere the sun is far brighter and follows Brightness:
/// 2.82 per unit (Brightness 1 and 2: centres 7.96 and 34 over black), 0.61 of that behind full haze
/// (Haze 5).
const SUN_WEIGHT: f32 = 1.109;
const MOON_WEIGHT: f32 = 1.392;
const SUN_ATMOSPHERE_WEIGHT: f32 = 2.82;
const SUN_HAZE_LOSS: f32 = 0.39;
/// The widest SunAngularSize and MoonAngularSize, in degrees.
const BODY_WIDEST: f32 = 60.0;

/// The moon's weight at a Lighting's hour. The hour is the clock's: the sun's direction gives it only north of latitude -66.5,
/// south of which the sun turns the other way round and the hour read off it is 12 hours out.
#[doc(hidden)]
pub fn moon_weight(lighting: &crate::scene::Environment) -> f32 {
	MOON_WEIGHT * environment::moon_disc(lighting.clock_time, lighting.environment_diffuse_scale)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct ResolveUniform {
	#[doc(hidden)]
	pub params: [f32; 4],
	#[doc(hidden)]
	pub correction: [f32; 4],
	#[doc(hidden)]
	pub tint: [f32; 4],
	#[doc(hidden)]
	pub bloom: [f32; 4],
	/// x 1 with SunRaysEffect's rays to add, y 1 to show non-finite light in magenta (`R_OBJECT_NAN_CHECK`)
	#[doc(hidden)]
	pub rays: [f32; 4],
	/// A flat background's colour, where the alpha mode is 3
	#[doc(hidden)]
	pub background: [f32; 4],
}

impl ResolveUniform {
	/// The display transform's pipeline: on the mobile path `fs_resolve_opaque` where it draws what `fs_resolve` would
	/// (no supersampling, the tone curve, an opaque background, no colour correction's saturation, sun rays, NaN check
	/// or glow of its own).
	#[doc(hidden)]
	pub fn pipeline(&self, mobile: bool) -> Key {
		let [_, curve, samples, alpha_mode] = self.params;
		if mobile && samples == 1.0 && curve == 1.0 && alpha_mode == 0.0 && self.correction[3] == 0.0 && self.rays[..3] == [0.0; 3] {
			Key::ResolveOpaque
		} else {
			Key::Resolve
		}
	}
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct BloomUniform {
	#[doc(hidden)]
	pub source: [f32; 4],
	#[doc(hidden)]
	pub footprint: [f32; 4],
	#[doc(hidden)]
	pub chain: [f32; 4],
	/// A flat background's colour, which glows nowhere itself
	#[doc(hidden)]
	pub background: [f32; 4],
}

/// Roblox holds Lighting.FogEnd to 100000: a client draws FogEnd 200000, 500000, 10⁶, 10⁷ and 10⁸ as
/// 100000, to the pixel (fixtures/tone-bloom.luau: black panels 60-2,000 studs away under each, and
/// FogStart 1000 with FogEnd 10⁸ fogging as (d - 1000) / (100000 - 1000)), so a FogEnd meant to switch
/// the fog off still leaves the default fog: x 0.0009 60 studs away, 2 of 255 on black at +2 EV.
const FOG_END_LIMIT: f32 = 100000.0;

/// How many studs further than its centre a see-through part (and its decals) sorts among what blends:
/// in a Roblox client (part-sort-back) a half-transparent plate draws over a particle square at the
/// same spot only once more than 0.09-0.11 studs nearer, and over a half-clear SurfaceGui of ZOffset z
/// only once nearer than the face by more than z + 0.01-0.03 (a particle or a Beam by z - 0.08), alike
/// at 20, 40 and 80 studs, for ZOffset -2, 0 and 3 and Transparency 0.2 and 0.5; a thick part counts
/// from its centre, not its near face.
pub(crate) const PART_SORT_BACK: f32 = 0.10;
/// How far beyond a cascade's sphere towards the sun a part can cast into it, in studs. The client's limit is 2,000: of 120 small plates up the
/// sun, 0.4 to 1.4 studs apart, the last to shadow the floor lay within 1.2 studs of it in six views of the second map and five of the third
/// (studio-public-api sun-maps/caster-reach, Studio 0.751, quality 21); in a sixth of the third it lay 15 studs short, not explained. A part that the limit cuts
/// casts whole: the last of a row of 5-stud cubes to cast into the third map (studio-automation far-parts/20261221-214051) lay across it. So parts are left out
/// by their bounds ([`SunCascade::reaches`], the depth pass's planes), and the depth pass itself cuts none (pipelines::sun_depth_primitive).
const SUN_CASTER_REACH: f32 = 2_000.0;
/// The sun's maps lie along the world's Z with the sun's direction higher than this (its Y), along the world's Y with it
/// lower. The scene board's recordings (Studio 0.751) at 172 suns other than the default, each drawn both ways: at all
/// 100 where one is nearer by half or more, Z from 0.702 up and Y to 0.683; the nearest weaker ones are Y at 0.695, Z at 0.701.
#[doc(hidden)]
pub const SUN_AXIS_TURN: f32 = 0.7;
/// Lit shares up to this go black, the rest rescaled (Studio's leak reduction: shadow-cascades' edge
/// profiles are a Gaussian's CDF rescaled from 0.16-0.18 up). The scene board's
/// recordings (Studio 0.751, quality 21, a 644 x 404 view; studio-automation, 2026-12-18) fix the cut: on 317,000
/// pixels of open floor in the penumbra of 83 scenes, away from ambient occlusion, the recorded shadow factor
/// (through the inverse tone curve) is r-object's lit share before this cut, rescaled from 0.201 up (the median;
/// 0.206 once each scene's lit floor level is regressed out). Over 715 board scenes whose misses lie mostly on
/// the floor and shadow edges (Studio Edit takes of 230 of them match the recordings within 2/255 on 97.9 % of
/// the pixels where r-object differs), 0.20 draws 1.7 % fewer pixels past the board's floor than 0.22,
/// and 2.8 % fewer with a leak of 0.45 studs in the first cascade (0.39 now); the 150 matching scenes held as a guard still match. With the first
/// cascade's blur as measured, the penumbras of fifteen scenes put the cut at 0.199, and plates 6 studs over a floor (studio-automation
/// obj-board/side/shadow-probe) at 0.200 to 0.202.
const SUN_DARKEN: f32 = 0.20;

/// `R_OBJECT_TUNE_SUN_SHADOWS` replaces quality 21's splits, texels, the darkening and the squares, for fits:
/// `splits;texels;darken;squares`, each list comma-separated, a part left empty kept as it is.
fn tuned_sun_shadows() -> &'static (SunShadowQuality<'static>, f32) {
	static TUNED: std::sync::OnceLock<(SunShadowQuality<'static>, f32)> = std::sync::OnceLock::new();
	TUNED.get_or_init(|| {
		let mut tuned = (SUN_SHADOWS, SUN_DARKEN);
		let Ok(text) = std::env::var("R_OBJECT_TUNE_SUN_SHADOWS") else { return tuned };
		let lists: Vec<Vec<f32>> = text.split(';').map(|list| list.split(',').filter_map(|number| number.trim().parse().ok()).collect()).collect();
		let list = |index: usize| lists.get(index).filter(|list| !list.is_empty());
		if let Some(splits) = list(0) {
			tuned.0.splits = Box::leak(splits.clone().into_boxed_slice());
		}
		if let Some(texels) = list(1) {
			tuned.0.texels = Box::leak(texels.iter().map(|texels| *texels as u32).collect::<Vec<_>>().into_boxed_slice());
		}
		if let Some(&[darken]) = list(2).map(Vec::as_slice) {
			tuned.1 = darken;
		}
		if let Some(squares) = list(3) {
			tuned.0.squares = Box::leak(squares.clone().into_boxed_slice());
		}
		let splits = tuned.0.splits.len();
		assert!(tuned.0.texels.len() == splits && tuned.0.squares.len() == splits, "R_OBJECT_TUNE_SUN_SHADOWS: as many texels and squares as splits");
		assert!(splits <= 4, "R_OBJECT_TUNE_SUN_SHADOWS: four splits at most");
		tuned
	})
}

/// The texels of a cascade's square its depth pass can draw to (first and last, both in), from the boxes
/// round what `casters` draw ([`DrawItem::drawn_bounds`]) and a texel more each way; none without casters,
/// the whole square where one's box is not known (as [`DrawItem::in_frustum`] keeps it).
fn sun_caster_texels<'a>(cascade: &SunCascade, casters: impl Iterator<Item = &'a DrawItem>) -> Option<([u32; 2], [u32; 2])> {
	let side = cascade.texels as f32;
	let last = cascade.texels - 1;
	let whole = Some(([0; 2], [last; 2]));
	let mut covered: Option<(Vec2, Vec2)> = None;
	for draw in casters {
		if !draw.bounded() {
			return whole;
		}
		let (least, most) = draw.drawn_bounds.span(cascade.view_proj);
		// (clip y up, texel rows down)
		let (low, high) = (Vec2::new((least.x * 0.5 + 0.5) * side, (0.5 - most.y * 0.5) * side), Vec2::new((most.x * 0.5 + 0.5) * side, (0.5 - least.y * 0.5) * side));
		if !low.is_finite() || !high.is_finite() {
			return whole;
		}
		covered = Some(covered.map_or((low, high), |(a, b)| (a.min(low), b.max(high))));
	}
	let (low, high) = covered?;
	let texel = |at: f32, by: f32| (at.floor() + by).clamp(0.0, last as f32) as u32;
	Some(([texel(low.x, -1.0), texel(low.y, -1.0)], [texel(high.x, 1.0), texel(high.y, 1.0)]))
}

/// The atlas and row targets' sides round up to this many texels: a camera moving over a scene changes its
/// casters' texels by a few a frame, and targets of one size go round the pool (reuse) instead of a new
/// pair made each frame.
const SUN_TARGET_STEP: u32 = 128;

/// The sides of the sun's maps on a device whose textures are at most `limit` texels wide. The maps lie side by side in one atlas
/// ([`lay_out_sun`]), so they have to fit there with every one of them full: the largest (of equals the last) is halved until they do.
/// SUN_SHADOWS' four take 4,608 texels, so on a device that stops at 4,096 the fourth has 1,024 texels a side in place of 2,048. The
/// sizes go by the device alone and not by what a frame draws, so that no shadow changes its sharpness as a camera moves.
#[doc(hidden)]
pub fn sun_texels_within(texels: &[u32], limit: u32) -> Vec<u32> {
	let mut texels = texels.to_vec();
	while texels.iter().sum::<u32>().next_multiple_of(SUN_TARGET_STEP) > limit {
		match texels.iter_mut().max_by_key(|side| **side) {
			Some(side) if *side > 1 => *side /= 2,
			_ => break,
		}
	}
	texels
}

/// Lays the cascades' `places` side by side in the atlas; returns its size.
#[doc(hidden)]
pub fn lay_out_sun(places: &mut [SunPlace]) -> (u32, u32) {
	let (mut column, mut rows) = (0, 0);
	for place in places {
		place.column = column;
		let [width, height] = place.size();
		column += width;
		rows = rows.max(height);
	}
	let step = |texels: u32| texels.max(1).next_multiple_of(SUN_TARGET_STEP);
	(step(column), step(rows))
}

/// Draws every cascade's whole square, for the tests' comparing with the squares' drawn texels alone.
fn sun_atlas_whole() -> bool {
	SUN_ATLAS_WHOLE.load(std::sync::atomic::Ordering::Relaxed)
}
#[doc(hidden)]
pub static SUN_ATLAS_WHOLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A view's sun cascades at its graphics quality (crate::quality): none where the level draws no shadow maps
/// (or `RObjectNoSunShadowMaps` says so), else 21's (splits, texels and filter below 21 not measured: the client's
/// edges within the reach read as 21's) less those whose sphere lies wholly past the level's reach, which no
/// point takes. `limit`: the widest texture the device takes ([`sun_texels_within`]).
fn view_sun_cascades(camera: &Camera, aspect: f32, prepared: &Prepared, environment: &crate::scene::Environment, quality: &crate::quality::Quality, receivers: impl Iterator<Item = culling::Bounds> + Clone, limit: u32) -> Vec<SunCascade> {
	let (Some(reach), true) = (sun_reach(quality, environment), prepared.sun_shadows) else {
		return Vec::new();
	};
	let tuned = tuned_sun_shadows().0;
	let texels = sun_texels_within(tuned.texels, limit);
	let maps = SunShadowQuality { reach: reach.gone, texels: &texels, ..tuned };
	let mut cascades = sun_cascades(camera, aspect, prepared.sun_direction, receivers, environment.shadow_softness, &maps);
	cascades.retain(|cascade| camera.distance(cascade.center) - cascade.holds < reach.gone);
	cascades
}

/// Which terms the shadings below the high-quality one leave out ([`quality_shading`], mesh.wgsl `shading_tier`):
/// bit 1 the low-quality shading's sky specular, 2 its normal maps, 4 its sky diffuse light giving up what the sky
/// specular reflects (kept when set), 8 its Part.Reflectance; 16 the lowest shading's sky light the same from every
/// direction, 32 its direct specular; 64 metalness below the high-quality shading (metals drawn as any surface); 128 the
/// lowest shading's sky light giving up what the sky specular reflects; 256 the lowest shading's sun glint lit by vertex;
/// 512 the sun's and local lights' diffuse below the high-quality shading keeping what the sky specular it leaves out would
/// reflect ([`LOW_DIFFUSE_KEEP`]); 1024 the per-pixel tier and the faces turned from the sun decided by a part's cluster's
/// distance from the camera, not the view's focus ([`EYE_TIERS`]). `R_OBJECT_TUNE_SHADING_TERMS` replaces them, for fits.
const SHADING_TERMS: u32 = 1 | 2 | 16 | 32 | 64 | 256 | LOW_DIFFUSE_KEEP | EYE_TIERS;

/// The shading terms' bit for the lower shadings' full sun diffuse: a client's open Plastic floor drawn at levels 1-5
/// reads 2 of 255 brighter than r-object's had it give up the 0.04 that the sky specular takes at 21, where that specular is
/// not drawn (the board's quality group, notes/render.md "Shading").
const LOW_DIFFUSE_KEEP: u32 = 512;

/// The shading terms' bit for the tiers measured from the camera: a Roblox client (0.747) lights a part per pixel, and
/// leaves its faces turned from the sun dark, by its cluster's distance from the camera, wherever Camera.Focus is (the
/// board's quality group at 5, taken again with Focus held on the view's target every frame to the capture: pixel for pixel
/// the stored frames, the floors past level 5's radius of the camera by vertex; notes/render.md "Shading"). P23b's
/// sessions (2026-11-27) followed the focus, before the engine flags the sim reads changed on 2026-12-01.
/// Without it they are measured from the focus. The light grid's sun chunks keep the focus (shadow.wgsl).
#[doc(hidden)]
pub const EYE_TIERS: u32 = 1024;

#[doc(hidden)]
pub fn shading_terms() -> u32 {
	static TERMS: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
	*TERMS.get_or_init(|| std::env::var("R_OBJECT_TUNE_SHADING_TERMS").ok().and_then(|text| text.trim().parse().ok()).unwrap_or(SHADING_TERMS))
}

/// A graphics quality level's shading for the shader (`Frame.quality_shading`): the high-quality shading fades
/// linearly from 3/4 of its radius from the camera to 5/4 of it (crate::quality::Quality::shading_radius), a part is
/// lit per pixel within its focus radius of the camera ([`EYE_TIERS`], else the view's focus;
/// crate::quality::Quality::lit_radius), and the terms the
/// lower shadings leave out. Infinite radii are held to 1e9 studs.
#[doc(hidden)]
pub fn quality_shading(quality: &crate::quality::Quality) -> [f32; 4] {
	let finite = |studs: f32| studs.min(1e9);
	[finite(quality.shading_radius * 0.75), finite(quality.shading_radius * 1.25), finite(quality.lit_radius), shading_terms() as f32]
}

/// Each instance's cluster box (`InstanceData::cluster_low`, `cluster_high`; mesh.wgsl `near_sun`): the box round every
/// part's box whose middle shares its part's cell ([`culling::cluster_boxes`]); decals take their part's. A box that is
/// not finite stands alone, as wide as the world (always near the focus).
#[doc(hidden)]
pub fn cluster_boxes(instances: &mut [InstanceData]) {
	let parts: Vec<(Vec3, Vec3, Vec3)> = instances
		.iter()
		.map(|instance| {
			let part = Mat4::from_cols_array_2d(&instance.part_inverse).inverse();
			let centre = part.w_axis.truncate();
			let half = (part.x_axis.truncate().abs() + part.y_axis.truncate().abs() + part.z_axis.truncate().abs()) * 0.5;
			(centre, centre - half, centre + half)
		})
		.collect();
	for (instance, (low, high)) in instances.iter_mut().zip(culling::cluster_boxes(&parts)) {
		instance.cluster_low = [low.x, low.y, low.z, 0.0];
		instance.cluster_high = [high.x, high.y, high.z, 0.0];
	}
}

/// The samples a view draws with: the fewer of `msaa` and its graphics quality level's anti-aliasing
/// (crate::quality::Quality::msaa: none at levels 1-16, 2 samples at 17, 4 from 18). A request for 3
/// counts as 2. A device without 2-sample support (`two` false) draws 4 in place of 2.
#[doc(hidden)]
pub fn view_samples(request: &ViewRequest, two: bool) -> u32 {
	let level = request.quality.map_or(4, |level| crate::quality::Quality::new(level, false, true).msaa);
	match level.min(request.msaa) {
		0 | 1 => 1,
		2 | 3 if two => 2,
		_ => 4,
	}
}

/// The way to the sun as the shadow map round `center` has it: from the sphere's middle to that middle with the sun's direction added, both in 32
/// bits. The further from the world's origin, the coarser the two points and the more the way between them turns, and a map's texels, which lie at
/// whole ones from the origin, move with it: by 0.2 texels at 1,000 studs, by whole ones from 10,000. Read from the first map's texels in 57 views up to
/// 100,000 studs out, at three hours and two latitudes (studio-automation fleet-1224 camera/sungrid); the other maps, taken to do the same, weren't
/// measured. (Where the points are too coarse to give a way at all, past some millions of studs, the sun's own direction.)
#[doc(hidden)]
pub fn sun_from(center: Vec3, sun: Vec3, up: Vec3) -> DVec3 {
	sun_way(center, sun, up).as_dvec3().normalize()
}

/// [`sun_from`] before it is made 1 long
fn sun_way(center: Vec3, sun: Vec3, up: Vec3) -> Vec3 {
	let way = (center + sun) - center;
	if way.as_dvec3().cross(up.as_dvec3()).length_squared() > 1e-6 { way } else { sun }
}

/// The matrix a caster's corners go through into a sun map as the client works it out, all in 32 bits: the way to the sun and the map's two axes across it, each made 1 long
/// by multiplying it with 1 over its length, over `square`, half the side of the client's own map (studs), less `middle`, the map's middle from the world's origin in such
/// halves. The last bits of these numbers decide where a corner goes that lies next to the middle between two of the steps a card rounds it to (mesh.wgsl `sun_corner`). Of
/// the 90 read ones (SUN_DEPTH_PLACE) all go the client's way so; two to four go another way where the axes are divided by their length, one or two with axes in 64 bits.
/// They aren't the client's exact steps yet: in two scenes recorded later to test them, 25 of 233 and 29 of 235 edges go another way (studio-automation 3d-light/lane-ladder-a and -b).
/// A corner's depth is [`sun_depths`]'.
fn sun_casters(center: Vec3, sun: Vec3, up: Vec3, square: f32, middle: DVec2) -> Mat4 {
	let towards = sun_way(center, sun, up).normalize();
	let across = up.cross(towards).normalize();
	let [right, above] = [across, towards.cross(across)].map(|axis| axis * square.recip());
	Mat4::from_cols(right.extend(-middle.x as f32), above.extend(-middle.y as f32), sun_depths(center, towards, square), Vec4::W).transpose()
}

/// The row of that matrix which gives a corner's depth: 0 at the near side of the client's map, `square` and twice SUN_DEPTH_AHEAD studs from `center` towards the sun, and 1 at its
/// far one, `square` behind it, in 32 bits. One last bit more or less puts 1 texel in 256 of a floor on another of the 65,535 steps the map keeps. Of the ways
/// apart to work it out (`square` 20 less 3, 4 or 5 last bits, `center` with it or as at 20, the shift one last bit off, the way to the sun over or times 1 over the whole, the
/// two orders of the sum that begin with the shift and x, each sum in one step or two) these numbers draw the five fields of poles studio-automation 3d-light/lane-sun-map-1-s000,
/// -s005, -s020, -s050 and -s100 best together, each within 2 % of the wrong pixels its own best way leaves; `square` at 20 leaves up to a fifth more. Moved by a part
/// of a last bit, floor or poles, all five fit best within a quarter of one of it.
fn sun_depths(center: Vec3, towards: Vec3, square: f32) -> Vec4 {
	let whole = 2.0 * (square + SUN_DEPTH_AHEAD);
	let near = center.as_dvec3().dot(towards.as_dvec3()) + f64::from(square) + 2.0 * f64::from(SUN_DEPTH_AHEAD);
	(towards * -whole.recip()).extend((near / f64::from(whole)) as f32)
}

/// The sun's cascades at `quality` whose spheres reach a receiver. The first's middle is its radius ahead of the camera (20 studs
/// up to a field of view of 52), less half the blur's width, so that the sphere holds the camera and the blur round it. A point reads a map
/// up to half the blur's width inside its sphere's rim: of the first the second map takes over 0.3 to 0.4 studs inside it at ShadowSoftness 0.2 (0.39 by this rule),
/// read from the step between the two on the floor of studio-automation board/neon-fuzz-00, -09, -11, -17 and -18, and of the second 0.05, 0.39 and 0.56 studs inside it at 0, 0.2
/// and 0.3, to 0.02, where poles' shadows leave it (3d-light/lane-sun-map-2-hard, -soft and -s030). The third and fourth are taken to do the same. The others' middles lie at their splits, each of their three
/// coordinates along the light (its map's two axes and the sun) at the nearest of its steps ([`SunCascade::step`]). The middles were read from the
/// recordings SUN_WARP names, to 0.0002 studs in the first map and 0.002 in the others. That the shadow of a view takes the first of
/// these spheres that holds a point was not fitted. On a floor under a camera with a field of view of 70 the second map gives way to the third on a circle of 53.4
/// studs, 3.0 studs further towards the sun than the camera, and the third to the last on one of 166.1 studs, 9.3 further (studio-automation
/// 3d-light/lane-sun-map-end: 53.3 and 3; lane-sun-map-end3: 165.5 and 9.5).
#[doc(hidden)]
pub fn sun_cascades(camera: &Camera, aspect: f32, sun: Vec3, receivers: impl Iterator<Item = culling::Bounds> + Clone, softness: f32, quality: &SunShadowQuality) -> Vec<SunCascade> {
	let forward = -Vec3::from(camera.world.matrix3.z_axis).normalize();
	// the frustum's corner: tan of the half field of view (vertical) times the diagonal
	// (in 64 bits: with 32 a map's radius is up to 1e-7 of it off, and that alone moves a corner at the map's rim by 0.03 of the 1/256 texel a card rounds it to)
	let corner = (f64::from(camera.fov).to_radians() * 0.5).tan() * f64::from(aspect).hypot(1.0);
	// (an orthographic view is as wide at every depth)
	let across = |far: f32| f64::from(if camera.pull > 0.0 { camera.pull } else { far }) * corner;
	let up = if sun.y.abs() > SUN_AXIS_TURN { Vec3::Z } else { Vec3::Y };
	let mut near = 0.0;
	let mut cascades: Vec<SunCascade> = Vec::new();
	for (index, &far) in quality.splits.iter().enumerate() {
		let wide = across(far).max(f64::from(far - near).hypot(across(near)));
		let radius = wide as f32;
		near = far;
		let texels = quality.texels[index];
		let half = radius * quality.squares[index];
		let texel = 2.0 * half / texels as f32;
		// in 64 bits, as the map's matrix below: its eye stands 2,000 studs off, and with 32 bits a lookup lands up to half a step beside its place
		// (a step is 1/256 of a texel), which shows in the grain of a shadow's edge
		let sphere_axes = DMat4::look_at_rh(DVec3::ZERO, -sun.as_dvec3(), up.as_dvec3());
		let step = SunCascade::step(wide);
		let rim = 0.5 * (SUN_BLUR_WIDTH.0 + SUN_BLUR_WIDTH.1 * softness.max(0.0));
		let holds = radius - rim;
		let center = if index == 0 {
			camera.stand() + forward * holds
		} else {
			sphere_axes.inverse().transform_vector3((sphere_axes.transform_vector3((camera.stand() + forward * far).as_dvec3()) / step).round() * step).as_vec3()
		};
		// The shader picks the first sphere containing the point. Skip this map if every receiver misses
		// the sphere (nearest point on its box) or fits in an earlier sphere (farthest corner).
		let needed = receivers.clone().any(|bounds| {
			let (at, extent) = bounds.center_extent();
			let nearest = ((at - center).abs() - extent).max(Vec3::ZERO);
			nearest.length_squared() <= holds * holds && !cascades.iter().any(|earlier| ((at - earlier.center).abs() + extent).length_squared() < earlier.holds * earlier.holds)
		});
		if !needed {
			continue;
		}
		// the depth pass's square moves over the scene a whole texel at a time (centred on the sphere's
		// centre snapped across the sun's view), so a caster lands in the same texels from frame to
		// frame: sliding with the camera by fractions of one, a thin caster's shadow drew a little
		// darker and lighter in turn (a map's tree trunks, their long shadows across the track
		// flickering as a camera turned). The sphere, which picks the cascade, stays where the client's is
		let towards = sun_from(center, sun, up);
		let axes = DMat4::look_at_rh(DVec3::ZERO, -towards, up.as_dvec3());
		let across = axes.transform_vector3(center.as_dvec3());
		// (half the side of the client's own map, and of ours, whose texels are the client's and which is a third wider in the first two)
		let client = SunCascade::client_texels(index, texels);
		let own = wide * sun_texel(index);
		let square = own * client.map_or(f64::from(quality.squares[index]), |client| f64::from(texels) / client);
		let apart = 2.0 * square / f64::from(texels);
		let line = |at: f64| (at / apart).round() * apart;
		let snapped = axes.inverse().transform_vector3(DVec3::new(line(across.x), line(across.y), across.z));
		let (weights, taps) = SunCascade::kernel(texel, softness);
		// A corner of the scene a billion studs away used to put the eye there too. At that depth f32 loses the
		// separation between the floor and a block on it, even when the distant part casts no shadow.
		let reach = radius + SUN_CASTER_REACH;
		// (its map's far side: nothing past it is drawn. The sum stays in 64 bits: rounded to 32 it lies up to 0.12 thousandths of a stud beside the sphere's end, and
		// every caster's depth with it, up to a fortieth of a step in the third map)
		let far_plane = f64::from(reach) + f64::from(radius);
		// (the way to the sun has length 1 in 64 bits, sun_from: in 32 bits it's up to 7e-8 off, and over 2,000 studs that moved the eye, and so every caster's
		// depth in the first map, by up to a tenth of one of its 65,535 steps)
		let view = DMat4::look_at_rh(snapped + towards * f64::from(reach), snapped, up.as_dvec3());
		// (1 at the eye, 0 at the far side)
		let placed = DMat4::orthographic_rh(-square, square, -square, square, far_plane, 0.0) * view;
		let (view_proj, lookup) = (placed.as_mat4(), SunCascade::lookup(&placed, index, texels));
		let side = sun_caster_side(index, wide);
		let casters = match client {
			Some(client) => sun_casters(center, sun, up, side, (across.truncate() / apart).round() * 2.0 / client),
			None => Mat4::from_cols(view_proj.row(0), view_proj.row(1), sun_depths(center, towards.as_vec3(), side), Vec4::W).transpose(),
		};
		// (an orthographic view's eye stands far behind it: its sphere alone)
		let balls = [(center, holds), (camera.eye, quality.reach)];
		let read = SunCascade::read_texels(&view_proj, half, texels, &balls[..if camera.pull > 0.0 { 1 } else { 2 }]);
		cascades.push(SunCascade {
			index,
			center,
			radius,
			holds,
			texels,
			towards: towards.as_vec3(),
			view_proj,
			casters,
			lookup,
			far: far_plane as f32,
			reach,
			weights,
			taps,
			half,
			read,
		});
	}
	cascades
}

/// The Atmosphere's extinction per stud at Density 1: a surface d studs away shows through by
/// exp(-0.1 · Density⁴ · d) (atmosphere-distance: Density 0.2-1 fit 0.0995-0.0999).
const ATMOSPHERE_EXTINCTION: f32 = 0.0997;
/// The specular chain level a surface fades into: ATMOSPHERE_TOP_LEVEL · transmission^ATMOSPHERE_LEVEL_POWER,
/// at least the top level times Offset^ATMOSPHERE_OFFSET_POWER, i.e. 5 · max(transmission, Offset).
/// Fitted on the tile rows of atmosphere-objects2, -mips and -distance (black tiles' mean error in
/// levels of 255: 6.3 / 8.4 / 3.4 with 5 · √transmission and Offset^0.6, 4.3 / 3.8 / 2.9 linear; the
/// powers 0.85-1.2 and the top 4.75-5 are within 0.2 of it).
const ATMOSPHERE_LEVEL_POWER: f32 = 1.0;
const ATMOSPHERE_TOP_LEVEL: f32 = 5.0;
const ATMOSPHERE_OFFSET_POWER: f32 = 1.0;

/// The sky light's radiance over the sky's own (notes/render.md "Sky").
const SKY_LIGHT_SCALE: f32 = 1.046;

/// How much longer than wide a surface's texture footprint is read (mesh.wgsl ANISOTROPY too): a texture of one
/// level of grey a mip on Decals tilted 50-78 degrees reads 7.1 of 255 off a client's at 8, 7.6 at 7, 7.5 at 9,
/// 8.1 at 16 (fixtures/oblique-textures.luau)
const ANISOTROPY: u16 = 8;

/// Neon emits 25.75 · c⁴ per channel (c the colour in 0..1), unlit (notes/render.md "Neon"); the
/// shader squares the instance colour (c²), this is the multiplier. 3 % over the first 25 fit:
/// next to beams and lit SmoothPlastic of known radiance Neon reads 1.028-1.031 times its model at
/// EV -2 and -1, and its bloom then starts at the same threshold (bloom-threshold).
const NEON_EMISSION: f32 = 25.75;

#[doc(hidden)]
pub const TEX_COLOR: u32 = 1;
#[doc(hidden)]
pub const TEX_NORMAL: u32 = 2;
#[doc(hidden)]
pub const TEX_METALNESS: u32 = 4;
#[doc(hidden)]
pub const TEX_ROUGHNESS: u32 = 8;
const TEX_ALPHA_TRANSPARENCY: u32 = 32;
const TEX_ALPHA_OVERLAY: u32 = 64;
#[doc(hidden)]
pub const TEX_ALPHA_TINTMASK: u32 = 128;
const TEX_VERTEX_COLOR: u32 = 256;
const TEX_NORMAL_DXT5NM: u32 = 512;
#[doc(hidden)]
pub const TEX_ORGANIC: u32 = 4096;
const TEX_EMISSIVE: u32 = 8192;
#[doc(hidden)]
pub const TEX_SRGB: u32 = 16384;
#[doc(hidden)]
pub const TEX_DECAL_CENTERED: u32 = 65536;
/// On a terrain, which has no decals (common.wgsl)
const TEX_TERRAIN_SHIFT: u32 = TEX_DECAL_CENTERED;
const TEX_NORMAL_RG: u32 = 131072;
const TEX_WANG: u32 = 262144;
const TEX_VERTEX_TINT: u32 = 524288;
const TEX_CUSTOM_METAL_MASK: u32 = 1048576;
const TEX_PACK_NORMAL: u32 = 2097152;
const TEX_VERTEX_ALPHA: u32 = 8388608;
#[doc(hidden)]
pub const TEX_DECAL_BIND: u32 = 16777216;
const TEX_DECAL_UV: u32 = 33554432;
#[doc(hidden)]
pub const TEX_DECAL_DOMINANT: u32 = 67108864;
const TEX_EMISSIVE_RED: u32 = 134217728;
const TEX_ALPHA_IGNORED: u32 = 268435456;
const TEX_ISOTROPIC: u32 = 536870912;
const TEX_GLASS_VERTEX: u32 = 1073741824;
/// ResampleMode Pixelated: every map is read at the colour map's nearest pixel, its edges smoothed over one pixel of the screen.
const TEX_PIXELATED: u32 = 2147483648;

/// Colour textures land this much darker than their decode (texture-decode; the shader's
/// TEXTURE_ALBEDO_SCALE), and so do the colours of Humanoid body parts a client draws through their composited texture
/// ([`drawn_composited`]).
const COMPOSITED_ALBEDO: f32 = materials::TEXTURE_ALBEDO;

/// Whether a client draws a Humanoid's body part through its composited texture, darker by [`COMPOSITED_ALBEDO`] and
/// without Plastic's grain: an R6 rig's limbs, an R15 rig's MeshParts, and a head wearing a mesh (a SpecialMesh or a
/// MeshPart's). A Part-built R15 rig's limbs and a plain block head draw as any Plastic block (notes/render.md
/// "Characters"; the scene board's composited-* scenes in a 0.751 client: white composited parts at 180.8 to 181.0 of 255
/// beside others at 182.2 to 182.3, which r-object draws at 180 and 182 in the same places).
#[doc(hidden)]
pub fn drawn_composited(part: &Part) -> bool {
	let Some(rig) = part.body_part else {
		return false;
	};
	if part.is_head() {
		return !matches!(part.geometry, Geometry::Block);
	}
	rig == 0 || part.class == "MeshPart"
}

pub use r_object_scene::render::classic_head_material;

/// Where an R6 face's image lies on its head's own uv: [scale, scale, offset, offset]. The head is 116 x 112 texels of its
/// character's composited texture (mesh.wgsl `R6_HEAD_TEXELS`) and the image is drawn over them from half a texel left of the first
/// to one short of the last. Fitted on the scene board's R6-face-close (studio-automation sim-53d9d2c) by the face's 3,389 pixels:
/// 0.72 of 255 off (RMS), where the image read straight is 6.9 off, and other grids at least 1.9 (116 x 108, 116 x 116, 120 x 112,
/// 112 x 112) with their own best offsets and scales.
const R6_FACE: [f32; 4] = [116.0 / 115.5, 1.0, 0.5 / 115.5, 0.0];

/// The size, in studs, that a built-in material's start on `part` goes by ([`materials::texture_start`], [`materials::noise_start`]): that of the
/// block, SpecialMesh or cylinder as drawn, the part's Size times the mesh's Scale. Recorded on Pebble with a BlockMesh (the test
/// `a_start_goes_by_the_size_a_mesh_draws`). Not measured: a CylinderMesh whose Scale differs along X and Z, drawn round at the smaller.
#[doc(hidden)]
pub fn start_size(part: &Part) -> [f32; 3] {
	match &part.geometry {
		Geometry::Special { scale, .. } => (part.size * scale.abs()).to_array(),
		_ => part.size.to_array(),
	}
}

/// Whether a Plastic part shows a file's mesh through a SpecialMesh with no texture on it: it shines as SmoothPlastic does. The hats
/// of the scene board's characters (studio-automation sim-53d9d2c) are 14.4 and 9.9 levels of 255 off (RMS) with Plastic's roughness
/// and 0.9 and 0.8 with SmoothPlastic's (1.7 and 1.5 at 0.38, 1.5 and 1.2 at 0.42). In the same pictures the blocks a character wears,
/// its limbs, its head and a hat with a TextureId keep Plastic's. Every one of these meshes is worn; one on a part alone is not recorded.
fn plain_file_mesh(part: &Part) -> bool {
	part.material == materials::PLASTIC
		&& part.material_variant.is_empty()
		&& part.texture.is_none()
		&& part.surface_appearance.is_none()
		&& matches!(part.geometry, Geometry::Special { mesh_type: crate::scene::extract::mesh_type::FILE_MESH, .. })
}

/// A single plain face can use the head's own UVs and colour map slot. Keep projected, layered and
/// independently mapped decals on their usual path.
fn composite_face(part: &Part, decal: &crate::scene::Decal) -> bool {
	part.is_head()
		&& matches!(part.material, materials::PLASTIC | materials::NEON)
		&& part.material_variant.is_empty()
		&& part.transparency == 0.0
		&& part.reflectance == 0.0
		&& part.texture.is_none()
		&& part.surface_appearance.is_none()
		&& part.decals.len() == 1
		&& decal.face == 5
		&& !decal.texture.is_empty()
		&& decal.transparency >= 0.0
		&& decal.tiling.is_none()
		&& decal.uv_offset == [0.0; 2]
		&& decal.uv_scale == [1.0; 2]
		&& decal.surface == crate::scene::DecalSurface::default()
}

/// The Organic pattern's noise: Studio's 32 x 32 gray noise (notes/materials.md "Organic pattern").
const ORGANIC_NOISE: &str = "rbxasset://textures/noise.dds";
/// Roblox's surface atlas (Studs, Glue / Weld, Inlet, Universal), albedo and DXT5nm normal
/// (notes/render.md "Surfaces").
#[doc(hidden)]
pub const SURFACE_ALBEDO: &str = "rbxasset://textures/plastic/diffuse.dds";
const SURFACE_NORMAL: &str = "rbxasset://textures/plastic/normal.dds";


/// A MeshPart without a mesh draws its box at this share of its albedo, as a vertex colour of 0.8
/// would (a Roblox client 0.747 and Studio alike: blue (60, 160, 230) 15, 82, 133 against a block's
/// 22, 112, 167 under flat Ambient, white 149 against 182, red 112 / 146, gray 58 / 82, Plastic and
/// SmoothPlastic).
const MESHLESS_BOX_ALBEDO: f32 = 0.64;

/// `Enum.SurfaceType` values drawn as geometry of their own ([`Renderer::push_joints`]).
#[doc(hidden)]
pub const SURFACE_HINGE: u32 = 6;
#[doc(hidden)]
pub const SURFACE_MOTOR: u32 = 7;
const SURFACE_STEPPING_MOTOR: u32 = 8;
/// A joint's pieces: (length along the face normal, diameter, linear colour). The client's pin reads
/// 127, 127, 0 and its disc 44 where a white face reads 182 under flat Ambient 0.7: (0.7, 0.7, 0) and
/// 0.35 gray as shown, lit as no part is (mesh.wgsl SHADING_JOINT). The scene board's Hinge, Motor and SteppingMotor
/// scenes in a 0.751 client: their edges within 0.02 pixels of r-object's, close up 99.6 % of pixels within 2 of 255.
const JOINT_PIN: (f32, f32, Vec3) = (1.0, 0.4, Vec3::new(0.49, 0.49, 0.0));
const JOINT_DISC: (f32, f32, Vec3) = (0.25, 0.8, Vec3::splat(0.1225));

/// The surface types a part shows (`InstanceData.flags.z`): per NormalId face 4 bits, 0 for none or
/// 1 + the atlas group (Studs, Glue / Weld, Inlet, Universal). Only Plastic primitives draw them, on
/// every face but a cylinder's caps (surfaces, surfaces-shapes: other materials, meshes and caps
/// show nothing), and a SpecialMesh of MeshType Sphere, Cylinder or Brick as the Ball, Cylinder and Block do
/// (automation/3d-surface/audit-special-mesh/2026-12-18-182125-c03890: Plastic parts with studs on top; its Head,
/// Torso and Wedge, a BlockMesh and a CylinderMesh show none); Hinge, Motor and SteppingMotor are geometry of their own.
/// A part drawn through a MaterialVariant shows none either ([`PartMaterial::varied`]).
#[doc(hidden)]
pub fn surface_groups(part: &Part) -> u32 {
	use crate::scene::extract::mesh_type as kind;
	let primitive = matches!(part.geometry, Geometry::Block | Geometry::Wedge | Geometry::CornerWedge | Geometry::Cylinder | Geometry::Ball | Geometry::Special { mesh_type: kind::SPHERE | kind::CYLINDER | kind::BRICK, .. });
	if part.material != 256 || !primitive {
		return 0;
	}
	let cylinder = matches!(part.geometry, Geometry::Cylinder | Geometry::Special { mesh_type: kind::CYLINDER, .. });
	let mut packed = 0;
	for (face, surface) in part.surfaces.iter().enumerate() {
		if cylinder && (face == 0 || face == 3) {
			continue;
		}
		let group = match surface {
			3 => 1,
			1 | 2 => 2,
			4 => 3,
			5 => 4,
			_ => 0,
		};
		packed |= group << (4 * face);
	}
	packed
}

/// How a part's material textures and surface types map onto the drawn shape: planar per face on
/// primitives, projected on meshes, the mesh's own uv without either. Surface types tile the
/// face's frame also on a Plastic without a texture pack (the pre-2022 Plastic: Studio 0.747 puts its studs
/// where the 2022 Plastic's are, r-interface's viewport-models in a place without Use2022Materials; with the mesh's
/// uv a cylinder's and a ball's studs came out larger and shifted).
#[doc(hidden)]
pub fn uv_mode(flags: u32, is_mesh: bool, surfaces: u32) -> u32 {
	if flags & TEX_MATERIAL == 0 && surfaces == 0 {
		UV_MESH
	} else if is_mesh {
		UV_BOX
	} else {
		UV_PLANAR
	}
}

/// How material textures map onto the drawn shape (`UV_*` in shaders/common.wgsl).
#[doc(hidden)]
pub const UV_MESH: u32 = 0;
#[doc(hidden)]
pub const UV_PLANAR: u32 = 1;
const UV_BOX: u32 = 3;
const UV_TERRAIN: u32 = 4;
#[doc(hidden)]
pub const UV_DECAL_LOCAL: u32 = 5;

#[doc(hidden)]
pub fn decal_projection_box(local: &Affine3A, (min, max): (Vec3, Vec3)) -> (Affine3A, Vec3) {
	// Adding a SpecialMesh's Offset to both corners can round away part of its width
	// and lose the exact match in decal_uv_mode. Measure centered meshes before translation.
	let (center, size) = if min == -max {
		// Scale the half-extents first. The unscaled width can overflow even for a finite box.
		let half = Vec3::from(local.matrix3.abs() * glam::Vec3A::from(max));
		(Vec3::from(local.translation), half * 2.0)
	} else {
		// A union can be recentered from large object coordinates. Keep the corner
		// transforms here so the midpoint is taken after recentering.
		let (low, high) = transformed_bounds(local, (min, max));
		((low + high) * 0.5, high - low)
	};
	let size = size.max(Vec3::splat(1e-4));
	(Affine3A::from_translation(center) * Affine3A::from_scale(size), size)
}

#[doc(hidden)]
pub fn decal_uv_mode(flags: u32, local: &Affine3A, box_local: &Affine3A) -> u32 {
	// Compare before the part's CFrame. A recentered mesh can have large object coordinates
	// even when its projected face is near the world origin.
	if flags & TEX_DECAL_MESH_UV == 0 && local == box_local { UV_DECAL_LOCAL } else { UV_MESH }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Primitive {
	Block,
	Wedge,
	CornerWedge,
	Prism,
	Pyramid,
	ParallelRamp,
	Sphere,
	Cylinder,
	/// A CylinderMesh's (geometry::cylinder_mesh)
	CylinderMesh,
	/// A joint surface's pin and disc (geometry::joint_cylinder)
	Joint,
	/// A ConeHandleAdornment's piece (geometry::cone)
	Cone,
}

/// A stable pseudo-random offset in tiles for a part's Plastic grain, standing in for the random one Studio picks (the
/// other materials': [`materials::texture_start`]): from its seed, never from where it is now, so that it travels with
/// the part as it moves (a moment's position, rounded to its last bit by a lerp between equal keys, drew new cracks on
/// still CrackedLava rocks frame after frame).
#[doc(hidden)]
pub fn part_offset(part: &Part) -> [f32; 2] {
	let hash = part.seed;
	[(hash & 0xffff) as f32 / 65536.0, ((hash >> 16) & 0xffff) as f32 / 65536.0]
}


struct EnvironmentUpload<'a> {
	sky_size: u32,
	sky_halves: &'a [u16],
	chain_size: u32,
	specular_levels: &'a [SpecularLevel],
	faded_chain: Option<(u32, &'a [SpecularLevel])>,
	images: Option<SkyImages>,
	cube_light: [Vec3; 6],
	haze: Option<[Vec3; 6]>,
}

/// The sky's maps for a scene's Lighting, made ahead of its render ([`Renderer::prepare_environment`]),
/// what was missing making them, and the scene's preparation key.
pub struct PreparedSky {
	maps: Arc<EnvironmentMaps>,
	#[doc(hidden)]
	pub missing: Vec<String>,
	key: Option<Arc<prepared::SceneKey>>,
	/// Every emitter's particles, made with the rest ahead of the draw thread (`particles::simulate_all`)
	particles: Option<Vec<Vec<particles::Particle>>>,
	/// Local skybox faces hashed in full because their volume provided no trusted OS stamp.
	untrusted_hashes: usize,
	/// CPU time building environment maps and the scene preparation key.
	#[doc(hidden)]
	pub env_ms: f64,
	/// CPU time running [`particles::simulate_all`] for this frame.
	#[doc(hidden)]
	pub particle_sim_ms: f64,
}

/// Effect bindings kept (a clip's, a few clips' at once)
const EFFECT_BINDINGS_KEPT: usize = 4;

/// The effects' textures in order (`EffectBindings::hash`), stamping any local files and returning
/// the observed `(uri -> stamped_uri)` map so `effect_bindings` only caches bindings whose loaded
/// textures match the stamps hashed into `hash`.
fn effect_hash(scene: &Scene) -> (u64, HashMap<String, String>, usize) {
	use std::hash::{Hash, Hasher};
	let mut hasher = std::collections::hash_map::DefaultHasher::new();
	let mut local_keys: HashMap<String, String> = HashMap::new();
	let mut untrusted = 0usize;
	let mut hash_uri = |uri: Option<&str>, hasher: &mut std::collections::hash_map::DefaultHasher| match uri {
		None => false.hash(hasher),
		Some(uri) => {
			true.hash(hasher);
			if names_local_file(uri) {
				let stamped = local_keys.entry(uri.to_string()).or_insert_with(|| {
					let (stamped, is_untrusted) = content_key_checked(uri);
					untrusted += usize::from(is_untrusted);
					stamped
				});
				stamped.hash(hasher);
			} else {
				uri.hash(hasher);
			}
		}
	};
	scene.particles.len().hash(&mut hasher);
	for emitter in &scene.particles {
		hash_uri(emitter.texture.as_deref(), &mut hasher);
		// each layer in its own slot: a texture as the detail binds otherwise than as the warp
		let (detail, warp) = emitter.layer_textures();
		hash_uri(detail, &mut hasher);
		hash_uri(warp, &mut hasher);
	}
	scene.beams.len().hash(&mut hasher);
	for beam in &scene.beams {
		hash_uri(beam.texture.as_deref(), &mut hasher);
	}
	scene.trails.len().hash(&mut hasher);
	for trail in &scene.trails {
		hash_uri(trail.texture.as_deref(), &mut hasher);
	}
	(hasher.finish(), local_keys, untrusted)
}

/// The preparation key of frames whose parts are all the same ([`Renderer::prepare_environment_sharing`]).
#[derive(Default)]
pub struct PartsKey(#[doc(hidden)] pub std::sync::OnceLock<Option<Arc<prepared::SceneKey>>>);

/// What a sky's maps start from, decoded once per skybox and orientation: the skybox as a cube at
/// the sky's resolution and at the sky light's, and its own images for the sky pass. A clip whose
/// Lighting changes (the time of day, the Atmosphere) makes its maps again every frame from these.
#[doc(hidden)]
#[derive(Clone)]
pub struct SkyBase {
	/// Why it is the default sky's images and not the skybox's own (`Renderer::sky_base`)
	instead: Option<Arc<str>>,
	cube: environment::CubeImage,
	light: environment::CubeImage,
	/// The same two cubes without SkyboxOrientation's turn, when it turns the skybox: what the sky
	/// light and the Atmosphere's fade read (environment_maps)
	upright: Option<(environment::CubeImage, environment::CubeImage)>,
	alpha: SkyAlpha,
	/// The sky pass's images
	#[doc(hidden)]
	pub images: Option<SkyTexture>,
	bytes: u64,
	/// True when every local skybox face was proven to match its snapshot (`false` if any moved).
	stable: bool,
}

/// A sky's images on the GPU: their size in bytes, and what counts them ([`gpu::Gpu::count_held`]).
#[derive(Clone)]
#[doc(hidden)]
pub struct SkyTexture {
	view: wgpu::TextureView,
	bytes: u64,
	counted: Option<Arc<gpu::HeldBytes>>,
}

impl Weighed for SkyBase {
	fn bytes(&self) -> u64 {
		self.bytes
	}
}

/// A texture made once, always held whole, and its view.
struct Solid {
	view: wgpu::TextureView,
	_texture: GpuTexture,
}

impl From<GpuTexture> for Solid {
	fn from(texture: GpuTexture) -> Self {
		Self { view: texture.view(), _texture: texture }
	}
}

struct Defaults {
	no_bloom: wgpu::TextureView,
	/// A 1 x 1 array of six: no skybox images (the sky pass draws its cube)
	no_sky_images: wgpu::TextureView,
	white: Solid,
	normal: Solid,
	black: Solid,
	material_sampler: wgpu::Sampler,
	/// The material sampler clamped at the edges (Decals)
	clamped_sampler: wgpu::Sampler,
	/// The same two without anisotropy (repeating, clamped): a MeshPart's or SpecialMesh's own texture's
	own_samplers: [wgpu::Sampler; 2],
	linear_sampler: wgpu::Sampler,
	brdf_lut: wgpu::TextureView,
	empty_shadow: wgpu::TextureView,
	/// A one-texel moment atlas: no sun shadow
	empty_moments: wgpu::TextureView,
	/// A one-layer array: no local light shadow maps
	empty_point_moments: wgpu::TextureView,
	/// One identity matrix: no local light shadow faces
	no_light_matrices: wgpu::Buffer,
	/// A view's light clusters when it sorts none ([`light_clusters`])
	no_light_clusters: wgpu::Buffer,
	/// A zeroed header when no water mirror depth grid is built for the view (`water_depth.wgsl`)
	no_water_depth: wgpu::Buffer,
	/// One unlit voxel: no baked voxel field
	no_voxel_field: wgpu::TextureView,
	/// A 1 x 1 x 1 open sky: no light grid
	no_light_grid: wgpu::TextureView,
	/// A 1 x 1 x 1 cloud volume: no clouds
	no_clouds: wgpu::TextureView,
	/// The cloud volume's sampler, repeating every way
	cloud_sampler: wgpu::Sampler,
	/// Studio's wang index, or without an install r-object's own (own_art); 1x1 should neither load: Wang materials then
	/// tile regularly.
	wang_index: Solid,
	/// Why it did not load, reported with every render of a scene that has such a material
	wang_missing: Option<String>,
}

pub struct Renderer {
	pub gpu: Arc<Gpu>,
	pub assets: r_object_assets::Assets,
	#[doc(hidden)]
	pub inner: Arc<RendererInner>,
	#[doc(hidden)]
	pub stream: Option<Arc<streaming::Loads>>,
	/// Whether the sky pass takes BC1 skybox images as their blocks: the GPU's BC support, which a test can turn off
	/// ([`Renderer::without_sky_blocks`]) to draw them as texels, as a GPU without BC compression does.
	#[doc(hidden)]
	pub sky_blocks: bool,
	/// Draws with the lean mobile shaders where they cover a view ([`mobile_fast_from_env`]), on the legacy path
	#[doc(hidden)]
	pub mobile_fast: bool,
	/// Gives surfaces the noise of a Roblox client's scene target ([`scene_steps_from_env`])
	#[doc(hidden)]
	pub scene_steps: bool,
}

#[doc(hidden)]
pub struct CachedCostMesh {
	stats: Arc<crate::cost::meshes::MeshStats>,
	bytes: u64,
}

impl resources::Weighed for CachedCostMesh {
	fn bytes(&self) -> u64 {
		self.bytes
	}
}

/// Shared GPU pipelines and caches behind [`Renderer`], so online and offline handles on one service
/// share every compiled pipeline and cached GPU resource while differing only in [`Renderer::assets`].
#[doc(hidden)]
pub struct RendererInner {
	#[doc(hidden)]
	pub pipelines: Arc<Pipelines>,
	defaults: Defaults,
	primitives: HashMap<Primitive, Arc<GpuMesh>>,
	#[doc(hidden)]
	pub meshes: Cache<String, GpuMesh>,
	#[doc(hidden)]
	pub cost_meshes: Cache<String, CachedCostMesh>,
	#[doc(hidden)]
	pub textures: Cache<(String, TextureUse), GpuTexture>,
	#[doc(hidden)]
	pub packs: Cache<String, TexturePack>,
	#[doc(hidden)]
	pub environments: Cache<String, EnvironmentMaps>,
	#[doc(hidden)]
	pub skies: Cache<String, SkyBase>,
	#[doc(hidden)]
	pub materials: Mutex<HashMap<MaterialKey, std::sync::Weak<MaterialBinding>>>,
	/// Skinned meshes posed by their Bones (skinning.rs)
	#[doc(hidden)]
	pub skins: skinning::Skins,
	#[doc(hidden)]
	pub beams: Arc<Lazy<beams::BeamPipelines>>,
	/// Per-part id and Highlight mask pipelines, built lazily the first time a scene draws
	/// Highlights, `--ids`, or `--layers` so plain renders neither compile nor cache them.
	#[doc(hidden)]
	pub ids: std::sync::OnceLock<ids::IdPipelines>,
	/// The Highlights laid over a kept image, or any under a colour correction, on the GPU (highlights::GpuComposite), made the first time one has them
	highlight_composite: std::sync::OnceLock<highlights::GpuComposite>,
	#[doc(hidden)]
	pub particles: Arc<Lazy<particles::ParticlePipelines>>,
	/// Image-space post effects (post.rs)
	#[doc(hidden)]
	pub post: Arc<Lazy<post::PostPipelines>>,
	#[doc(hidden)]
	pub guis: Arc<Lazy<guis::GuiPipelines>>,
	/// SurfaceGui / BillboardGui content drawn by r-interface (guis.rs)
	#[doc(hidden)]
	pub gui_textures: Cache<guis::GuiKey, guis::GuiTexture>,
	gui_failures: guis::GuiFailures,
	gui_reaches: guis::GuiReaches,
	/// A clip's GUI uploads' staging and its frames' own GUI textures, kept between frames
	#[doc(hidden)]
	pub gui_uploads: Arc<guis::GuiUploads>,
	/// The targets and buffers of finished renders, for the renders after them (reuse.rs), shared by the device's renderers
	#[doc(hidden)]
	pub reuse: Arc<reuse::Reuse>,
	/// Whether clips keep their ambient occlusion between frames: on an adapter that draws on a GPU
	/// ([`ao::keeps`]; a test sets it to draw either way)
	#[doc(hidden)]
	pub ao_keeps: std::sync::atomic::AtomicBool,
	/// Whether the device draws 2 samples a pixel into the colour and depth targets (graphics quality level 17's
	/// anti-aliasing, [`view_samples`]): an adapter's own, as 8 is; WebGPU promises 1 and 4
	#[doc(hidden)]
	pub two_samples: bool,
	#[doc(hidden)]
	pub preparations: prepared::Preparations,
	#[doc(hidden)]
	pub shadows: shadow_reuse::Shadows,
	nv12: std::sync::OnceLock<nv12::Conversion>,
	/// The see-through layers' pipelines ([`ViewRequest::layers`]), made when first asked for
	layers: std::sync::OnceLock<ids::LayerPipelines>,
	/// The lights' voxels' bake, made the first time a view has lit effects ([`voxel_field`])
	voxel_field: std::sync::OnceLock<voxel_field::Baker>,
	/// Studio's cloud volume, loaded the first time a view draws Terrain Clouds ([`clouds`]), or why it
	/// could not be
	clouds: std::sync::OnceLock<Result<clouds::Volumes, String>>,
	/// The same on the CPU, for the sun they cover
	cloud_cover: clouds::CpuVolumes,
	/// The pre-2022 materials' detail normal maps, made the first time a scene draws one ([`detail`])
	#[doc(hidden)]
	pub detail_maps: Mutex<Option<detail::DetailCache>>,
	/// What kept textures' levels go up through (texture_files)
	#[doc(hidden)]
	pub staging: texture_files::Staging,
	/// The bytes of material maps a render's views must be able to save for their levels to be read
	/// by the views' feedback (render::residency), not whole
	#[doc(hidden)]
	pub residency_from: std::sync::atomic::AtomicU64,
	/// The effects' bindings of the last frames drawn ([`EffectBindings`])
	#[doc(hidden)]
	pub effect_bindings: Mutex<Vec<Arc<EffectBindings>>>,
	/// Scene keys frames made ahead still hold ([`Renderer::prepare_environment`]), shared by equal ones
	recent_keys: Mutex<Vec<std::sync::Weak<prepared::SceneKey>>>,
	/// Shared geometry megabuffer for GPU-driven indirect drawing (`render::megabuffer`)
	#[doc(hidden)]
	pub megabuffer: megabuffer::GeometryMegabuffer,
	/// Bindless sampled-texture descriptor array and material table (`None` when adapter lacks bindless)
	bindless: Option<megabuffer::BindlessTable>,
	/// Separate minimal bindless table for alpha-cutout & coverage depth/shadow passes only
	/// (keeps shadow/AO/depth `encoder.finish()` from scanning the full opaque texture array)
	cutout_bindless: Option<megabuffer::BindlessTable>,
	/// Lazily compiled compute & render pipelines for GPU culling, effect occlusion, and particle/beam expansion
	indirect_pipelines: Arc<indirect::IndirectPipelines>,
	/// Optional CPU-only prewarmed resources consumed once on wake (`R_OBJECT_CPU_PREWARM=0` leaves empty)
	#[doc(hidden)]
	pub prewarm: prewarm::CpuPrewarm,
	/// When a live frame the GPU had no room for last let go of what the renderer keeps ([`Renderer::make_room`])
	room_made: Mutex<Option<Instant>>,
	/// The gradient sky, held from the start where uploads have a budget: a sky that finds no room is then drawn as it without
	/// writing anything ([`gpu::Gpu::upload_room`])
	gradient: std::sync::OnceLock<Arc<EnvironmentMaps>>,
	/// Every load refused as if the GPU were full ([`Renderer::refuse_room_for_tests`])
	refuse_room: std::sync::atomic::AtomicBool,
}

impl std::ops::Deref for Renderer {
	type Target = RendererInner;
	fn deref(&self) -> &Self::Target {
		&self.inner
	}
}

/// The share of the GPU's memory budget a process's renders may fill (`R_OBJECT_GPU_ROOM_PERCENT`, default 90).
fn gpu_room_percent() -> u64 {
	static PERCENT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
	*PERCENT.get_or_init(|| std::env::var("R_OBJECT_GPU_ROOM_PERCENT").ok().and_then(|value| value.trim().parse().ok()).unwrap_or(90).clamp(1, 100))
}

/// The start of a load's error when the GPU has no room left for it ([`Renderer::gpu_room`]).
pub const GPU_FULL: &str = "GPU memory nearly full: this scene needs more than this GPU holds; render fewer parts at a time";

/// Why a client cannot ask for one of `variant`'s maps (`rbxassetid://1/`), which it then makes no pack of any of, as with an
/// asset that does not exist. `None` where it can, and for a map it takes for none at all ([`names_no_map`]).
fn variant_unaskable(variant: &crate::scene::MaterialVariant) -> Option<String> {
	let maps = [&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask];
	maps.into_iter().flatten().filter(|uri| uri.starts_with("rbxassetid://")).find_map(|uri| r_object_assets::ContentId::parse(uri).err()).map(|error| error.to_string())
}

/// Whether a MaterialVariant with a map whose asset id Roblox will not give draws as a client draws it, without its maps at
/// half its colour (unless `R_OBJECT_VARIANT_REFUSED_MAPS=0`: in its whole colour, as before).
/// [`Renderer::variant_refused`]
fn variant_refused_maps() -> bool {
	static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ON.get_or_init(|| std::env::var("R_OBJECT_VARIANT_REFUSED_MAPS").map_or(true, |value| value != "0"))
}

/// Whether the asset store's answer for an asset id is Roblox's own that it will not give it: not found, or refused (401,
/// 403, 409). Asked through [`r_object_assets::Assets::local_only`], which never downloads, it gives those only for a
/// refusal the store remembers, which it does once the refusal is final; offline, not downloaded yet, timed out or rate
/// limited (429) is no such answer. A spelling that no client can ask for ([`r_object_assets::ContentId::parse`]) is never
/// given either.
#[doc(hidden)]
pub fn refused_for_good(error: &r_object_assets::AssetError) -> bool {
	matches!(error, r_object_assets::AssetError::InvalidUri(_) | r_object_assets::AssetError::NotFound(_) | r_object_assets::AssetError::Http { status: 401 | 403 | 404 | 409, .. })
}

/// Whether a map of a SurfaceAppearance or a MaterialVariant is an asset id a client takes for no map at all: its scheme is not
/// in lower case, or has white space before it. The surface draws as one without that map, where any other id it gets nothing
/// for (`rbxassetid://1/`, an asset that does not exist) leaves it without its look (notes/assets.md, "Asset ids").
fn names_no_map(uri: &str) -> bool {
	const SCHEME: &str = "rbxassetid://";
	!uri.starts_with(SCHEME) && uri.trim_start().get(..SCHEME.len()).is_some_and(|scheme| scheme.eq_ignore_ascii_case(SCHEME))
}

/// `of`, a SurfaceAppearance or a MaterialVariant, without the maps a client takes for none ([`names_no_map`]): `missing` says why for
/// each. `maps` are its maps, `own` the same of a copy.
fn with_read_maps<'a, T: Clone>(of: &'a T, maps: [&Option<String>; 5], own: fn(&mut T) -> [&mut Option<String>; 5], path: &str, missing: &mut Vec<String>) -> std::borrow::Cow<'a, T> {
	if !maps.into_iter().flatten().any(|uri| names_no_map(uri)) {
		return std::borrow::Cow::Borrowed(of);
	}
	let mut read = of.clone();
	for map in own(&mut read) {
		if let Some(error) = map.take_if(|uri| names_no_map(uri)).and_then(|uri| r_object_assets::ContentId::parse(&uri).err()) {
			missing.push(format!("{path}: {error}"));
		}
	}
	std::borrow::Cow::Owned(read)
}

/// Whether `error` is the GPU's refusal of a load it has no room for ([`GPU_FULL`]).
fn gpu_full(error: &anyhow::Error) -> bool {
	format!("{error:#}").contains(GPU_FULL)
}

/// The bytes [`GpuMesh::upload`] writes of a mesh.
fn mesh_bytes(mesh: &geometry::CpuMesh) -> u64 {
	(std::mem::size_of_val(mesh.vertices.as_slice()) + std::mem::size_of_val(mesh.indices.as_slice())) as u64
}

/// `items` without repeats, in the order they first come.
fn unique<T: Copy + Eq + std::hash::Hash>(items: impl IntoIterator<Item = T>) -> Vec<T> {
	let mut seen = std::collections::HashSet::new();
	items.into_iter().filter(|&item| seen.insert(item)).collect()
}

/// The texture key of `uri`, the image or a map of `decal`.
fn decal_map_key(decal: &crate::scene::Decal, uri: &str) -> String {
	if decal.surface.pixelated { texels::raw_key(uri) } else { uri.to_string() }
}

/// The texture key of `decal`'s own image.
fn decal_image_key(decal: &crate::scene::Decal) -> String {
	decal_map_key(decal, &texels::image_key(&decal.texture))
}

/// The textures `decal` is drawn with: its own, or those of the `pack` it draws ([`crate::scene::Decal::drawn_pack`]).
#[doc(hidden)]
pub fn decal_key(decal: &crate::scene::Decal, pack: Option<&TexturePack>) -> MaterialKey {
	let surface = &decal.surface;
	let key = |uri: &str| decal_map_key(decal, uri);
	let (color, [normal, metalness, roughness, emissive]) = match pack {
		// (a pack's colour is a map as a SurfaceAppearance's, the decal's own image an image)
		Some(pack) => (pack.color.as_deref().filter(|map| !map.is_empty()).map(key), [&pack.normal, &pack.metalness, &pack.roughness, &pack.emissive]),
		None => ((!decal.texture.is_empty()).then(|| decal_image_key(decal)), [&surface.normal_map, &surface.metalness_map, &surface.roughness_map, &surface.emissive_mask]),
	};
	MaterialKey {
		color,
		normal: normal.as_deref().map(key),
		metalness: metalness.as_deref().map(key),
		roughness: roughness.as_deref().map(key),
		emissive: emissive.as_deref().map(|mask| key(&texels::mask_key(mask))),
		// a Decal's image does not repeat past its edges, a Texture's tiles (decal-shapes: blockUpperLeft
		// on a ball's face, whose far edges r-object's repeating sampler drew red)
		clamped: decal.tiling.is_none(),
	}
}

/// What [`Renderer::prefetch_held`] loaded, which no cache lets go of while this is held.
#[derive(Default)]
pub struct Prefetched {
	/// Whether it went through all the scene draws with, and did not stop for uploads the GPU has yet to do
	/// (`Gpu::upload_room`)
	pub whole: bool,
	#[doc(hidden)]
	pub meshes: Vec<Arc<GpuMesh>>,
	#[doc(hidden)]
	pub textures: Vec<Arc<GpuTexture>>,
}

/// What [`Renderer::release_idle`] let go of, in bytes.
pub struct Released {
	/// Targets, buffers, preparations and shadow maps kept for later renders
	pub kept: u64,
	pub guis: u64,
	pub skins: u64,
	/// Downloaded files' bytes kept in memory (what the GPU holds came from them; the disk cache has
	/// them again)
	pub assets: u64,
}

/// A resource cache's byte budget: `R_OBJECT_<NAME>_CACHE_MB` megabytes when set, else `default_mb`.
fn cache_budget(name: &str, default_mb: u64) -> u64 {
	std::env::var(format!("R_OBJECT_{name}_CACHE_MB")).ok().and_then(|value| value.trim().parse::<u64>().ok()).unwrap_or(default_mb) << 20
}

/// Whether a part that casts no shadow of its own casts the sun's and local lights' through its Decals and Textures (`fs_decal_shadow`):
/// on unless `R_OBJECT_DECAL_SHADOWS=0`.
fn decal_shadows_on() -> bool {
	static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ON.get_or_init(|| std::env::var_os("R_OBJECT_DECAL_SHADOWS").is_none_or(|value| value != "0"))
}

/// How far back a see-through part sorts: one drawn over the world comes after everything in it, a higher order after a lower.
fn part_depth(camera: &camera::Camera, draw: &DrawItem) -> f32 {
	let depth = camera.depth(draw.blend_point()) + PART_SORT_BACK;
	draw.on_top.map_or(depth, |order| -1e6 * (order + 2) as f32 + depth.clamp(0.0, 1e5))
}

/// Client quality limits ribbons by their nearest point in the submission box, before any ZOffset.
/// An unrestricted view (including a mesh-only LOD request) keeps the whole ribbon.
fn ribbon_out_of_range(camera: &Camera, quality: Option<u32>, bounds: impl FnOnce() -> (Vec3, Vec3)) -> bool {
	quality.is_some_and(|level| {
		let (low, high) = bounds();
		crate::lod::box_distance(camera.stand(), low, high) > crate::quality::view_distance(level)
	})
}

#[test]
fn client_ribbon_distance_uses_the_box_and_only_explicit_quality() {
	let camera = Camera::perspective(Vec3::ZERO, Affine3A::IDENTITY, 70.0, camera::CLIENT_NEAR);
	let outside = |quality, depth: f32| ribbon_out_of_range(&camera, quality, || (Vec3::new(-4.0, -20.0, -depth - 4.0), Vec3::new(4.0, 20.0, -depth + 4.0)));
	assert!(!outside(Some(5), 32.0));
	assert!(!outside(Some(5), 1604.0));
	assert!(outside(Some(5), 1604.25));
	assert!(outside(Some(5), 1680.0));
	assert!(!outside(Some(21), 1680.0));
	assert!(!outside(None, 1680.0));
	let ortho = Camera::orthographic(Affine3A::IDENTITY, 64.0);
	let end = Vec3::new(0.0, 0.0, -32.0);
	assert!(!ribbon_out_of_range(&ortho, Some(5), || (end, end)));
}

/// A blended draw: a transparent part, a beam, a trail, an emitter's particles, a legacy effect's or a GUI.
#[derive(Clone, Copy)]
enum Blended<'a> {
	Part(&'a DrawItem),
	/// a see-through part's decal, after its part
	Decal(&'a DrawItem),
	Beam(&'a beams::BeamDraw),
	Trail(&'a trails::TrailDraw),
	Particles(&'a particles::ParticleDraw),
	/// a legacy effect's particles, blended in linear light in a layer of their own composited at their
	/// place in the order (render::particles)
	Legacy(&'a particles::ParticleDraw),
	Gui(&'a guis::ViewGui),
}

/// A run of the blend order drawn together: what blends as the scene takes it, or legacy effects in their
/// linear-light layer.
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub enum BlendRun {
	Blended(std::ops::Range<usize>),
	Legacy(std::ops::Range<usize>),
}

/// Of `effects` (an emitter's or a beam's index and its box), those whose box lies wholly behind what a
/// Roblox client's occlusion culling rasterizes from `camera` (cost::occluding, of the scene's parts that
/// stand in the view nearer than the farthest effect; `meshes` loads their meshes).
///
/// Only the pixels the effects' boxes are tested by are rasterized, of the occluders that may change what a test finds
/// there ([`crate::cost::occluding_for`]: each test finds what it does with every one), and a clip keeps its parts' occluders
/// (`kept`) while the parts are: an occluder is its part's and its mesh's alone, and a part kept is unchanged (a
/// changed part is another). Not kept: one whose mesh is not had (it may be later) or is a local file (which may change).
fn hidden_effects(scene: &Scene, effects: &[(usize, (Vec3, Vec3))], camera: &Camera, aspect: f32, meshes: impl FnOnce(&[Arc<Part>]) -> crate::cost::meshes::Meshes, kept: Option<&KeptOccluders>, spans: &profile::Spans) -> Vec<usize> {
	if effects.is_empty() {
		return Vec::new();
	}
	let forward = -Vec3::from(camera.world.matrix3.z_axis);
	let depths = |(low, high): (Vec3, Vec3)| {
		(0..8).map(|corner| Vec3::new(if corner & 1 == 0 { low.x } else { high.x }, if corner & 2 == 0 { low.y } else { high.y }, if corner & 4 == 0 { low.z } else { high.z })).map(|point| (point - camera.eye).dot(forward)).fold((f32::INFINITY, f32::NEG_INFINITY), |(near, far), depth| (near.min(depth), far.max(depth)))
	};
	let farthest = effects.iter().map(|(_, bounds)| depths(*bounds).1).fold(f32::NEG_INFINITY, f32::max);
	let view = crate::cost::cull::Culler::new(camera, aspect);
	let near: Vec<&Arc<Part>> = scene
		.parts
		.iter()
		.filter(|part| {
			// Match `cost::part_occluder` + `cost::ranked_occluders` eligibility before loading mesh stats.
			let cutout = scene.materials.cuts_out(part);
			if part.transparency > 0.0 || cutout || part.material == crate::cost::FORCEFIELD || part.blends_opaque || part.skeleton.is_some() || part.body_part.is_some() || crate::scene::adornments::is_piece(part) {
				return false;
			}
			let bounds = crate::cost::cull::world_box(&part.cframe, part.size);
			if !view.in_frustum(bounds) || depths(bounds).0 >= farthest {
				return false;
			}
			let local = part.cframe.inverse().transform_point3(camera.stand()).abs();
			if local.cmple(part.size * 0.5).all() {
				return false;
			}
			view.screen_extent(bounds).1 >= crate::cost::OCCLUDER_MIN_PIXELS
		})
		.collect();
	spans.mark("hidden scan");
	if near.is_empty() {
		return Vec::new();
	}
	let mut kept = kept.map(|kept| kept.lock());
	let key = |part: &Arc<Part>| Arc::as_ptr(part) as usize;
	// each near part's occluder: kept, or made below
	let mut found: Vec<Option<KeptOccluder>> = vec![None; near.len()];
	let mut make = Vec::new();
	for (index, part) in near.iter().enumerate() {
		match kept.as_ref().and_then(|kept| kept.get(&key(part))) {
			Some((_, occluder)) => found[index] = occluder.clone(),
			None => make.push(index),
		}
	}
	let made = make.len();
	let meshes = meshes(&make.iter().map(|&index| near[index]).filter(|part| matches!(part.geometry, Geometry::MeshPart { .. })).map(Arc::clone).collect::<Vec<_>>());
	spans.mark("hidden meshes");
	for index in make {
		let part = near[index];
		let occluder = crate::cost::part_occluder(part, &meshes).map(|occluder| {
			let shape = crate::cost::triangles_box(&occluder);
			Arc::new((occluder, shape))
		});
		let settled = match &part.geometry {
			Geometry::MeshPart { mesh, .. } => meshes.of(&part.geometry).is_some() && local_snapshot_for(mesh).is_none(),
			_ => true,
		};
		if settled && let Some(kept) = kept.as_mut() {
			kept.insert(key(part), (Arc::clone(part), occluder.clone()));
		}
		found[index] = occluder;
	}
	// (the parts gone from the scene: the clip held them alone)
	if let Some(kept) = kept.as_mut() {
		kept.retain(|_, (part, _)| Arc::strong_count(part) > 1);
	}
	drop(kept);
	let occluders: Vec<&(crate::cost::Occluder, (Vec3, Vec3))> = found.iter().flatten().map(|occluder| occluder.as_ref()).collect();
	spans.mark("hidden occluders");
	if occluders.is_empty() {
		return Vec::new();
	}
	let boxes: Vec<(Vec3, Vec3)> = effects.iter().map(|(_, bounds)| *bounds).collect();
	let (culler, rasterized) = crate::cost::occluding_for(&occluders, camera, aspect, &boxes);
	spans.mark("hidden raster");
	spans.note_more(|| format!(", {} parts near, {} occluders ({made} made, {rasterized} rasterized), {} effects tested", near.len(), occluders.len(), effects.len()));
	effects.iter().filter(|(_, bounds)| !culler.visible(*bounds)).map(|(index, _)| *index).collect()
}

/// The draws of each depth-of-field layer (`steps`, the far blur's step it holds), of `count` draws that blend whose
/// far blur rounds to `far_steps` (0 past its end): those of its step, in blend order, found in one pass over them.
#[doc(hidden)]
pub fn layer_draws(far_steps: &[u8], count: usize, steps: &[u8]) -> Vec<Vec<usize>> {
	let mut layer_of = [usize::MAX; 256];
	for (layer, step) in steps.iter().enumerate() {
		layer_of[*step as usize] = layer;
	}
	let mut draws: Vec<Vec<usize>> = vec![Vec::new(); steps.len()];
	if !steps.is_empty() {
		for index in 0..count {
			if let Some(layer) = draws.get_mut(layer_of[far_steps.get(index).copied().unwrap_or(0) as usize]) {
				layer.push(index);
			}
		}
	}
	draws
}

/// Whether a part, see-through, draws after everything else that blends, what is before it too, as a Roblox client draws all that is in a
/// Humanoid's model but ForceField (studio-automation parity-char-heads: a Torso at Transparency 0.5 covers the sheets, the Beam, the particle, the
/// SurfaceGui, the BillboardGui and the Decal before it, and an accessory's Handle, a Part that is no limb, a Head without a mesh, an R15 limb
/// and Torsos of Wood and Neon cover a sheet). Among themselves, one character's or two, they go by their distance.
#[doc(hidden)]
pub fn drawn_last(part: &Part) -> bool {
	part.in_character && part.material != crate::cost::FORCEFIELD
}

/// `items` with those that are `late` behind the last of the `others`, each lot in its order; one behind them already stays where it is.
#[doc(hidden)]
pub fn moved_behind<T>(mut items: Vec<T>, late: impl Fn(&T) -> bool, others: impl Fn(&T) -> bool) -> Vec<T> {
	let Some(last) = items.iter().rposition(others) else {
		return items;
	};
	if !items[..last].iter().any(&late) {
		return items;
	}
	let rest = items.split_off(last + 1);
	let (moved, mut order): (Vec<T>, Vec<T>) = items.into_iter().partition(late);
	order.extend(moved);
	order.extend(rest);
	order
}

/// The blend order cut into runs (`legacy[i]`: whether its i-th draw is a legacy effect's): what blends up
/// to the first legacy effect (drawn with the scene, perhaps nothing), then each run of legacy effects and
/// each run of what blends after one, in order.
#[doc(hidden)]
pub fn blend_runs(legacy: &[bool]) -> Vec<BlendRun> {
	let first = legacy.iter().position(|&is| is).unwrap_or(legacy.len());
	let mut runs = vec![BlendRun::Blended(0..first)];
	let mut start = first;
	while start < legacy.len() {
		let kind = legacy[start];
		let end = legacy[start..].iter().position(|&is| is != kind).map_or(legacy.len(), |offset| start + offset);
		runs.push(if kind { BlendRun::Legacy(start..end) } else { BlendRun::Blended(start..end) });
		start = end;
	}
	runs
}

/// Shadow maps a frame draws that the shadow cache keeps, once the frame is submitted.
struct PendingShadows {
	key: Vec<u8>,
	maps: shadow_reuse::Maps,
	/// What the cache keeps of them: a local light's depth faces (unless only point and spot lights cast,
	/// which read their moments alone) and moments, or the sun's atlas
	textures: Vec<wgpu::Texture>,
}

/// Pre-planned GPU-driven sun shadow cascades passed from `plan_sun_shadows_indirect` to `render_sun_shadows_indirect`.
struct SunIndirectPlan {
	key: Vec<u8>,
	whole: bool,
	keep: bool,
	places: Vec<SunPlace>,
	atlas_size: (u32, u32),
	using: Option<kept_shadows::SunUse>,
	cascade_mask: u32,
}

/// What a frame bind group gives the shader of local lights: a view's lights, their shadow maps
/// (a layer a face) and those maps' view-projections.
#[doc(hidden)]
pub struct LightBindings<'a> {
	lights: &'a wgpu::Buffer,
	/// Their shadow maps' warped moments ([`Renderer::render_light_shadow_maps`])
	point_moments: &'a wgpu::TextureView,
	shadow_matrices: &'a wgpu::Buffer,
	/// Their voxels baked for the view ([`voxel_field`])
	voxel_field: &'a wgpu::TextureView,
	/// Their clusters of the view ([`light_clusters`])
	clusters: &'a wgpu::Buffer,
}

/// The thread a kept frame's GUIs are found on beside its preparation ([`Renderer::submit_views_guis_ahead`]) when an
/// in-process r-interface draws them in memory ([`r_interface::drawn_in_memory`]): one thread kept for every frame (its parallel work
/// stays on it: what such a frame's GUIs do in parallel is trivial). None otherwise, and when it cannot start: a thread
/// started for each frame then.
fn guis_ahead_pool() -> Option<&'static rayon::ThreadPool> {
	static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
	if !r_interface::drawn_in_memory() {
		return None;
	}
	POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(1).thread_name(|_| "r-object-guis-ahead".into()).build().ok()).as_ref()
}

fn spawn_gui_work(run: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
	if let Some(pool) = guis_ahead_pool() {
		pool.spawn(run);
	} else {
		std::thread::Builder::new().name("r-object-guis-ahead".into()).spawn(run)?;
	}
	Ok(())
}

/// Whether [`inner_pool`]'s threads run (a test's look at what starts them).
#[doc(hidden)]
pub fn inner_pool_started() -> bool {
	INNER_POOL.get().is_some()
}

/// Runs `f` on every worker thread of [`inner_pool`] if it has been started (never starting it).
/// Used by standby hosts to run allocator collection (`mi_collect`) on `inner_pool` worker threads.
pub fn broadcast_inner_pool(f: impl Fn() + Sync) {
	if let Some(pool) = INNER_POOL.get() {
		pool.broadcast(|_| f());
	}
}

/// Drops the process-wide interned `PART_KEYS` table (used by standby hosts after shedding `KeptWalk`,
/// where every weak `Part` reference in `PART_KEYS` is already dead). Returns estimated freed bytes.
pub fn release_part_keys() -> u64 {
	prepared::release_part_keys()
}

/// What a surface past FogEnd shows, the light of Lighting.FogColor alone: a skybox texel's, SKY_RADIANCE · c², with c as the scene
/// gives it, not rounded to 255ths as a part's Color is (tone_tests `white_fog_is_half_of_what_the_scene_target_holds`)
#[doc(hidden)]
pub fn fog_light(color: Vec3) -> Vec3 {
	linear(color) * SKY_RADIANCE
}

/// Studio's ambient occlusion (render::ao); `R_OBJECT_NO_AO` turns it off (decomposing renders).
fn ambient_occlusion_enabled() -> bool {
	static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ENABLED.get_or_init(|| std::env::var("R_OBJECT_NO_AO").is_err())
}

/// `R_OBJECT_NAN_CHECK`: a pixel whose light is not a finite number shows magenta (resolve.wgsl), for
/// finding what makes one (examples/vfx_fuzz.rs).
fn nan_check() -> bool {
	static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ENABLED.get_or_init(|| std::env::var_os("R_OBJECT_NAN_CHECK").is_some())
}

/// The key a scene's preparation is kept under (`Preparations`), none for a live scene: live skinning
/// writes its vertex buffers in place, and such meshes must never enter an immutable preparation or
/// shadow cache, even if a frame's pose matches an older one.
#[doc(hidden)]
pub fn scene_key(scene: &Scene) -> Option<Arc<prepared::SceneKey>> {
	scene_key_with(scene, scene.environment.global_shadows && light_grid_enabled())
}

fn scene_key_with(scene: &Scene, light_grid: bool) -> Option<Arc<prepared::SceneKey>> {
	let neon_share = scene.environment.viewport.as_ref().map_or(1.0, |_| environment::viewport_neon());
	(!scene.live).then(|| prepared::key(scene, neon_share, light_grid))
}

/// Whether every view draws its layers and nothing else ([`ViewRequest::layers_only`]): they are counted from the parts'
/// shapes alone, so the sky, the light grid, the effects and the material maps are not made for them (a cost report of an
/// ultimate made all of them for its first frame, 110 MB of it the sky). `R_OBJECT_LAYERS_PLAIN=0` makes them as before.
fn layers_plain(views: &[ViewRequest]) -> bool {
	static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	!views.is_empty() && views.iter().all(ViewRequest::layers_alone) && *ENABLED.get_or_init(|| std::env::var("R_OBJECT_LAYERS_PLAIN").as_deref() != Ok("0"))
}

/// What a Roblox client's light grid reads in the open, with GlobalShadows: 252 of 255. The sky's light and OutdoorAmbient pass by that
/// much, and the closed grid's grey and Ambient by the rest (studio-automation ro-sky-1224/takeD, takeE and takeH: 0.9883 of the sky's
/// light and 0.9890 of OutdoorAmbient, on a white floor and box far from anything).
const LIGHT_GRID_OPEN: f32 = 252.0 / 255.0;

fn resident_grid_enabled() -> bool {
	static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ENABLED.get_or_init(|| std::env::var("R_OBJECT_RESIDENT_GRID").as_deref() != Ok("0"))
}

#[doc(hidden)]
pub fn resident_grid(gpu: &Gpu, lease: &reuse::Lease, scene: &Scene, sun: Option<Vec3>, light_box: Option<light_box::LightBox>, previous: Option<Box<LiveGrid>>) -> Option<Box<LiveGrid>> {
	resident_grid_with_prewarm(gpu, lease, None, scene, sun, light_box, previous, None, None)
}

/// Starts to build a live view's next grid, of the parts as they are, and its texture.
fn next_grid(gpu: &Arc<Gpu>, scene: &Scene, place: lightgrid::Place, sun: Option<Vec3>, light_box: light_box::LightBox) -> in_light::NextGrid {
	let (gpu, scene) = (gpu.clone(), Scene { parts: scene.parts.clone(), ..Default::default() });
	in_light::NextGrid::start(place, move || {
		let state = lightgrid::build_at(&scene, place, sun, light_box)?;
		let mut texture = None;
		let make = |desc: &wgpu::TextureDescriptor| texture.insert(gpu.device.create_texture(desc)).clone();
		let view = light_grid_texture(&gpu, make, state.dims.map(|voxels| voxels as u32), &state.values, state.sun.as_deref(), None);
		let drawn = prepared::PreparedGrid { texture: texture?, view, origin: state.origin, size: lightgrid::size(state.dims), sun: state.sun.as_ref().and(sun), bytes: state.values.len() as u64 * 2 };
		Some(LiveGrid { state, drawn: Arc::new(drawn), key: None })
	})
}

#[allow(clippy::too_many_arguments)]
fn resident_grid_with_prewarm(
	gpu: &Gpu,
	lease: &reuse::Lease,
	prewarm: Option<&CpuPrewarm>,
	scene: &Scene,
	sun: Option<Vec3>,
	light_box: Option<light_box::LightBox>,
	previous: Option<Box<LiveGrid>>,
	choose: Option<lightgrid::Choose>,
	fillers: Option<&mut lightgrid::LiveFillers>,
) -> Option<Box<LiveGrid>> {
	if let Some(prev) = previous.as_ref()
		&& !prev.state.kept()
		&& let Some(prev_key) = prev.key.as_deref()
		&& lightgrid::key(scene, sun, light_box).as_slice() == prev_key
	{
		lease.hand_out(&prev.drawn.texture);
		return previous;
	}
	let (previous_state, drawn) = previous.map(|grid| (grid.state, grid.drawn)).unzip();
	let mut patches = lightgrid::Patches::default();
	let mut prewarm_key: Option<Vec<u8>> = None;
	let mut state = if previous_state.is_none()
		&& let Some(prewarm) = prewarm
	{
		let key = lightgrid::key(scene, sun, light_box);
		if let Some(prewarmed) = prewarm.take_light_grid(&key) {
			if !prewarmed.kept() {
				prewarm_key = Some(key);
			}
			prewarmed
		} else {
			lightgrid::build_live(scene, None, sun, light_box, choose, &mut patches, fillers)?
		}
	} else {
		let prev_with_detail = previous_state.filter(lightgrid::GridState::kept);
		lightgrid::build_live(scene, prev_with_detail, sun, light_box, choose, &mut patches, fillers)?
	};
	static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	if *CHECK.get_or_init(|| std::env::var("R_OBJECT_CHECK_GRID").as_deref() == Ok("1")) && state.kept() {
		state.check(scene, sun, light_box);
	}
	let drawn = draw_grid(gpu, lease, &state, sun, drawn, Some(&patches))?;
	lease.hand_out(&drawn.texture);
	if prewarm_key.is_some() {
		state.forget();
	}
	Some(Box::new(LiveGrid { state, drawn, key: prewarm_key }))
}

fn draw_grid(gpu: &Gpu, lease: &reuse::Lease, state: &lightgrid::GridState, sun: Option<Vec3>, drawn: Option<Arc<prepared::PreparedGrid>>, patches: Option<&lightgrid::Patches>) -> Option<Arc<prepared::PreparedGrid>> {
	let dims = [state.dims[0] as u32, state.dims[1] as u32, state.dims[2] as u32];
	let size = lightgrid::size(state.dims);
	let carried = state.sun.as_ref().and(sun);
	// (the grid drawn from the state this one was updated from holds its values outside the change)
	let drawn = drawn.filter(|drawn| drawn.sun == carried && state.change != lightgrid::Change::Anew);
	Some(match drawn {
		// (the grid drawn from a kept one of its size elsewhere: its texture at this grid's place)
		Some(drawn) if state.change.none() && drawn.origin != state.origin => Arc::new(prepared::PreparedGrid { texture: drawn.texture.clone(), view: drawn.view.clone(), origin: state.origin, size, sun: carried, bytes: drawn.bytes }),
		Some(drawn) if state.change.none() => drawn,
		drawn => {
			let from = match (&drawn, state.change) {
				(Some(drawn), lightgrid::Change::Within { min, max }) => Some((&drawn.texture, min, max, patches)),
				_ => None,
			};
			let mut texture = None;
			let view = light_grid_texture(gpu, |desc| {
				let made = lease.texture(desc);
				texture = Some(made.clone());
				made
			}, dims, &state.values, state.sun.as_deref(), from);
			Arc::new(prepared::PreparedGrid { texture: texture?, view, origin: state.origin, size, sun: carried, bytes: state.values.len() as u64 * 2 })
		}
	})
}

#[doc(hidden)]
pub type GridCopy<'a> = (&'a wgpu::Texture, [usize; 3], [usize; 3], Option<&'a lightgrid::Patches>);

/// The light grid's voxels as a 3D texture (RG8: the sky's visibility, the sun's light where its shadow maps are not
/// drawn or 1; X fastest, then Y, then Z), sampled trilinearly, in a texture `make` gives (a render's lease's, or a
/// new one). With `from` (a texture holding the grid a state was updated from and the box of voxels whose values may
/// differ: lightgrid::Change) that texture is copied on the GPU, then patched in one box or in smaller live tiles.
#[doc(hidden)]
pub fn light_grid_texture(gpu: &Gpu, make: impl FnOnce(&wgpu::TextureDescriptor) -> wgpu::Texture, dims: [u32; 3], values: &[u8], sun: Option<&[u8]>, from: Option<GridCopy<'_>>) -> wgpu::TextureView {
	let size = wgpu::Extent3d { width: dims[0], height: dims[1], depth_or_array_layers: dims[2] };
	let texture = make(&wgpu::TextureDescriptor {
		label: Some("light grid"),
		size,
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D3,
		format: wgpu::TextureFormat::Rg8Unorm,
		usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
		view_formats: &[],
	});
	match from {
		Some((from, min, max, patches)) => {
			// (submitted before the voxels are written: a queue's writes go before the next submission's commands)
			let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light grid kept") });
			encoder.copy_texture_to_texture(from.as_image_copy(), texture.as_image_copy(), size);
			gpu.submit([encoder.finish()]);
			if let Some(patches) = patches.filter(|p| !p.boxes.is_empty()) {
				for &region in patches.boxes.values() {
					if let lightgrid::Change::Within { min, max } = region {
						write_grid(gpu, &texture, values, sun, min, max);
					}
				}
			} else {
				write_grid(gpu, &texture, values, sun, min, max);
			}
		}
		None => write_grid(gpu, &texture, values, sun, [0; 3], dims.map(|n| n as usize)),
	};
	texture.create_view(&Default::default())
}

fn write_grid(gpu: &Gpu, texture: &wgpu::Texture, values: &[u8], sun: Option<&[u8]>, min: [usize; 3], max: [usize; 3]) {
	let dims = [texture.width(), texture.height(), texture.depth_or_array_layers()];
	let texel = |index: usize| [values[index], sun.map_or(255, |sun| sun[index])];
	if (0..3).all(|axis| min[axis] < max[axis]) {
		lightgrid::worked((0..3).map(|axis| max[axis] - min[axis]).product());
		let [nx, ny, _] = dims.map(|n| n as usize);
		let mut texels = Vec::with_capacity((max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2]) * 2);
		for z in min[2]..max[2] {
			for y in min[1]..max[1] {
				let row = nx * (y + ny * z);
				texels.extend((row + min[0]..row + max[0]).flat_map(texel));
			}
		}
		gpu.write_texture(
			wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: min[0] as u32, y: min[1] as u32, z: min[2] as u32 }, aspect: wgpu::TextureAspect::All },
			&texels,
			wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((max[0] - min[0]) as u32 * 2), rows_per_image: Some((max[1] - min[1]) as u32) },
			wgpu::Extent3d { width: (max[0] - min[0]) as u32, height: (max[1] - min[1]) as u32, depth_or_array_layers: (max[2] - min[2]) as u32 },
		);
	}
}

/// A local light at full strength gives x = 1.98 · Brightness · Color^2.2 · albedo · n·l (notes/render.md
/// "Local lights": light-falloff, light-range); `direct_light` divides the albedo by π.
#[doc(hidden)]
pub const LIGHT_SCALE: f32 = 1.98;
/// What a white surface reaches under a white Ambient (ambient-cubes: 1.98). To the fourth figure from a grey wall in 8 strengths of flat light
/// (studio-automation crease1), pixel by pixel in the scene target's whole steps: 0.6 % of the pixels are another level, with 1.98 9 %.
#[doc(hidden)]
pub const AMBIENT_SCALE: f32 = 1.9832;

/// How far a light's voxels reach (studs; common.wgsl `voxel_light`): its fade ends at Range,
/// and a voxel's neighbours and the trilinear read take it two voxels further along each axis.
fn voxel_reach(range: f32) -> f32 {
	range + 8.0 * 3f32.sqrt()
}

/// Shadow maps of local lights with Shadows: six faces around the light (its position, behind a
/// SurfaceLight's face) for every shadowed light a view reaches, up to MAX_SHADOW_LIGHTS (each costs
/// a pixel it reaches four texels). Studio shadows all of them (light-many: 24 in view, each over
/// its own slab), so past 16 lights their maps get fewer texels ([`point_shadow_side`]).
const MAX_SHADOW_LIGHTS: usize = 64;
/// How far from its middle to a side (the tangent of 50°) a light's face takes casters ([`light_face_cone`]): past the 45° where the
/// next face begins and the texels its blur reaches there.
const LIGHT_SHADOW_ACROSS: f32 = 1.191_753_6;

/// The texels a side of a light's map, by the light's size on the picture ([`light_shadow_side`])
const POINT_SHADOW_SIDES: [u32; 3] = [384, 256, 128];

/// The texels a side of a view's lights' shadow maps, for `lights` shadowed lights: a map's most for up to 16, and past
/// that the most of which as many lights take no more memory than 16 of those (226 MB).
fn point_shadow_side(lights: usize) -> u32 {
	let [most, .., least] = POINT_SHADOW_SIDES;
	let texels = |lights: usize, side: u32| lights * (side * side) as usize;
	POINT_SHADOW_SIDES.into_iter().find(|&side| texels(lights, side) <= texels(16, most)).unwrap_or(least)
}

/// Sets how far each of a view's shadowed lights' maps see ([`ShadowLight`] `across`) and returns the texels a side of them all. A
/// light's maps are drawn at its own texel's width, a texel's edge on their middle, as wide as the array is.
fn lay_out_light_shadows(lights: &mut [ShadowLight]) -> u32 {
	let size = point_shadow_side(lights.len());
	for light in lights {
		light.side = light.side.min(size);
		light.across = 0.5 * size as f32 * light.texel();
	}
	size
}

/// The layers of a view's lights' moments: room for a power of two of lights of six faces, as the depth faces
/// (render_light_shadow_maps).
fn point_moment_layers(lights: &[ShadowLight]) -> u32 {
	let faces: u32 = lights.iter().map(ShadowLight::faces).sum();
	6 * faces.div_ceil(6).next_power_of_two()
}
/// A SurfaceLight's six faces' near plane, of the way from its shadow's point to the face (shadow_light): just short of 1 / √3.
const SIX_FACES_NEAR: f32 = 0.99 / 1.732_050_8;
/// From this distance to the camera surfaces take local light from the lights' voxels alone, which
/// no part shadows (light-far; common.wgsl LOCAL_LIGHT_FAR_END): a light whose reach lies wholly
/// beyond it needs no shadow maps.
const LOCAL_LIGHT_FAR_END: f32 = 600.0;

/// Whether every surface takes its local light from the lights' voxels, near and far, as under
/// LightingStyle Soft and at a graphics quality level that lights none per pixel (below 13, 17 under
/// PrioritizeLightingQuality false: crate::quality::Quality::light_reach; mesh.wgsl `lights_from_voxels`,
/// frame.counts.w bit 1): then no light gets shadow maps, a light's clusters reach its voxels' reach, and
/// the view's baked field holds the voxels where surfaces read them ([`voxel_field::surfaces`]).
fn lights_from_voxels(environment: &crate::scene::Environment, quality: &crate::quality::Quality) -> bool {
	environment.soft_lighting() || quality.light_reach[1] <= 0.0
}

/// Where a view's surfaces start taking the local lights' voxels and where they take them alone, from the
/// camera: LOCAL_LIGHT_FAR_START and _END at a level lighting them per pixel to level 21's reach (and at one
/// lighting none per pixel, where every surface takes the voxels: [`lights_from_voxels`]), else the level's own
/// (crate::quality::Quality::light_reach).
fn local_light_far(quality: &crate::quality::Quality) -> (f32, f32) {
	let [start, end] = quality.light_reach;
	if end.is_finite() && end > 0.0 {
		(start, end)
	} else {
		(LOCAL_LIGHT_FAR_START, LOCAL_LIGHT_FAR_END)
	}
}

/// The most local lights a view shades with: every pixel loops over them, so this bounds its cost.
const MAX_VIEW_LIGHTS: usize = 1024;

/// The lights whose reach (Range around the light, past a SurfaceLight's face corners) meets the
/// view frustum, nearest first, at most MAX_VIEW_LIGHTS, each with its place among `lights`.
fn view_lights(lights: &[LightData], view_projection: Mat4, eye: Vec3) -> Vec<(usize, LightData)> {
	let planes = view_planes(view_projection);
	let mut visible: Vec<(f32, usize, LightData)> = lights
		.iter()
		.enumerate()
		.filter_map(|(index, light)| {
			let center = Vec3::new(light.position[0], light.position[1], light.position[2]);
			// parts within Range, particles, beams and trails within the voxels' reach
			let reach = light.color[3].max(light.voxel_color[3]) + glam::Vec2::new(light.right[3], light.up[3]).length();
			let outside = planes.iter().any(|plane| plane.truncate().dot(center) + plane.w < -reach * plane.truncate().length());
			(!outside).then(|| ((center.distance(eye) - reach).max(0.0), index, *light))
		})
		.collect();
	visible.sort_by(|a, b| a.0.total_cmp(&b.0));
	visible.truncate(MAX_VIEW_LIGHTS);
	visible.into_iter().map(|(_, index, light)| (index, light)).collect()
}

/// The shadow casters a live view's frame draws from which its shadows' command buffer is finished on another thread,
/// beside the frame's (render_view)
const SHADOWS_FINISHED_APART: usize = 128;

/// A light's shadow faces' directions, in their layers' order ([`light_shadow_matrices_at`]).
const LIGHT_FACE_AXES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

/// What a light's shadow face is read for lies within 59.3 degrees of its axis (the corners of a 100-degree square): that
/// angle's cosine and sine ([`light_face_holds`]).
#[doc(hidden)]
pub fn light_face_cone() -> (f32, f32) {
	let face_cos = (LIGHT_SHADOW_ACROSS * std::f32::consts::SQRT_2).atan().cos();
	(face_cos, (1.0 - face_cos * face_cos).max(0.0).sqrt())
}

/// Whether a caster may reach the face of the light at `origin` along `axis` (`cone`: [`light_face_cone`]): its
/// bounding sphere taken twice as wide, the angle to its centre less its
/// half angle inside the face's. An aimed light's one face takes every caster.
#[doc(hidden)]
pub fn light_face_holds(origin: Vec3, aimed: bool, axis: Vec3, (face_cos, face_sin): (f32, f32), draw: &DrawItem) -> bool {
	let (center, radius) = draw.shadow_bound();
	let offset = center - origin;
	let distance = offset.length();
	let radius = radius * 2.0;
	if distance <= radius || aimed {
		return true;
	}
	let inv_distance = 1.0 / distance;
	let cos_center = offset.dot(axis) * inv_distance;
	let sin_half = radius * inv_distance;
	let cos_half = (1.0 - sin_half * sin_half).max(0.0).sqrt();
	// cos(face_angle + half) = face_cos * cos_half - face_sin * sin_half; face_angle + half < pi
	cos_center >= face_cos * cos_half - face_sin * sin_half - 1e-5
}

/// The view-projections of a light's six shadow faces (+X, -X, +Y, -Y, +Z, -Z, the order the mesh
/// shader picks them in by the major axis), or of its one aimed face (in each layer; the shader reads
/// the first).
#[doc(hidden)]
pub fn light_shadow_matrices_at(light: &ShadowLight) -> [Mat4; 6] {
	light_shadow_matrices(light, false)
}

/// [`light_shadow_matrices_at`] as far out as the maps are read, by which a light's casters are chosen: a light's maps are drawn
/// as wide as the array is ([`lay_out_light_shadows`]), up to three times their own width, of which only their own texels
/// and those its blur reaches past them count.
fn light_shadow_matrices_read(light: &ShadowLight) -> [Mat4; 6] {
	let read = (0.5 * light.side as f32 + light.reach_texels() as f32 + 1.0) * light.texel();
	light_shadow_matrices_at(&ShadowLight { across: light.across.min(read), ..*light })
}

/// [`light_shadow_matrices_at`] for places given from the light's own origin, as mesh.wgsl `vs_point_shadow` draws its casters.
#[doc(hidden)]
pub fn light_shadow_matrices_about(light: &ShadowLight) -> [Mat4; 6] {
	light_shadow_matrices(light, true)
}

/// A light's shadow faces' matrices, for places in the world or (`about`) given from the light's origin: the maps are drawn with the
/// one and read with the other, so both take the light's place as rounded to the same texel.
fn light_shadow_matrices(light: &ShadowLight, about: bool) -> [Mat4; 6] {
	let projection = Mat4::perspective_rh(2.0 * light.across.atan(), 1.0, light.near, light.reach.max(light.near + 0.1));
	let face = |direction: Vec3, up: Vec3| {
		let placed = Mat4::look_at_rh(light.origin, light.origin + direction, up);
		let mut view = if about { Mat4::look_at_rh(Vec3::ZERO, direction, up) } else { placed };
		// the light's place counts rounded to its texels along the face's two axes, not along its depth (POINT_SHADOW_ACROSS)
		let texel = light.texel();
		for axis in 0..2 {
			let rounded = (placed.w_axis[axis] / texel).round() * texel;
			view.w_axis[axis] = if about { rounded - placed.w_axis[axis] } else { rounded };
		}
		projection * view
	};
	if light.aim.w > 0.0 {
		let direction = light.aim.truncate();
		let up = if direction.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
		return [face(direction, up); 6];
	}
	let faces = [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::Z), (Vec3::Z, Vec3::Y), (Vec3::NEG_Z, Vec3::Y)];
	faces.map(|(direction, up)| face(direction, up))
}

/// The Brightness a local light lights with at most. A client draws a SpotLight of Brightness 1e4, 1e8, 1e20, 1e38 and
/// infinity alike, within 1 level (the scene board's tricks/spot-brightness-*, two Studio Edit takes), where r-object's grew
/// with it and flooded the floor from 1e38 on. Up to there it still grows (tricks/spot-brightness-cap-*: 10,209 pixels at 250 or
/// more at Brightness 100, 12,631 at 300, 13,735 at 1000, 14,240 at 3000 and 14,529 at 1e4; r-object's 10,110, 12,564, 13,687,
/// 14,214 and 14,522), so the cap lies between 3000 and 1e4 or a little past it, where the picture no longer tells.
#[doc(hidden)]
pub const LIGHT_BRIGHTNESS_CAP: f32 = 1e4;

/// Which channels of a local light's Color a client cannot light with: one below 0, or too large to decode (its
/// Color^2.2 times the Brightness past a float), or NaN, while the light is on (Brightness above 0). Each such channel reads
/// 0 wherever the light reaches a surface facing it, a hard-edged black: a SpotLight of Color (-1, -1, -1) or (1e30, 1e30,
/// 1e30) at Brightness 5 over a sunlit floor blacks out its whole footprint to 0, 0, 0, the two alike to the pixel (the scene
/// board's tricks/spot-color-negative and -huge), where r-object took the colour as 0 or as infinite. So does a light of
/// Brightness 0.05; a channel of -1, -0.001 or 1e30 alone goes, the others light as they would; what the light's own shadow
/// covers stays as it is without the light; a SurfaceLight blacks out the sides its size reaches round to (tricks/spot-color-*,
/// surface-color-negative). A PointLight in a client also blacks out the rest of the screen tiles it falls in, past its Range, in
/// steps of 48 pixels (tricks/point-color-negative): r-object stops at the Range.
#[doc(hidden)]
pub fn light_void(color: Vec3, brightness: f32) -> Vec3 {
	let on = brightness > 0.0;
	let one = |c: f32| {
		let decoded = c.max(0.0).powf(2.2) * (brightness * LIGHT_SCALE * std::f32::consts::PI);
		if on && (c.is_nan() || c < 0.0 || !decoded.is_finite()) { 1.0 } else { 0.0 }
	};
	Vec3::new(one(color.x), one(color.y), one(color.z))
}

/// What of a channel of a local light's Color its voxels take, of 1: its whole 256ths, 255 at most, taken of 255 (studio-automation
/// 3d-light/lane-voxel-colors: 0.3, 0.5, 0.7 and 0.9 light as 76, 128, 179 and 230 of 255), and nothing at all from 2^23 on, where they pass
/// a 32-bit integer, or of NaN. Red of 1, 1.2, 1.5, 2, 3, 8, 20, 100, 8e6, 8,388,607 and 8,388,607.5 lights a floor under LightingStyle Soft
/// alike, 8,388,608, 8,388,609, 8.4e6 and more, up to infinity, not at all (soft-lights lamp-colors and lamp-edge), and particles too, under
/// Realistic as well, where a surface near the camera takes the whole of it.
fn voxel_channel(channel: f32) -> f32 {
	if channel < 8_388_608.0 { (channel.max(0.0) * 256.0).floor().min(255.0) / 255.0 } else { 0.0 }
}

/// A local light for the shader: its position (a SurfaceLight's face centre), the direction it faces
/// (the parent's `Face` normal), the cone's cos(Angle / 2), its radiance and Range, a SurfaceLight's
/// face axes with their half extents, and whether it has Shadows (each view gives shadow map layers
/// to the nearest few).
#[doc(hidden)]
pub fn light_data(light: &crate::scene::Light) -> LightData {
	let normals = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z];
	let face = normals[light.face.min(5) as usize];
	let world = |axis: Vec3| Vec3::from(light.cframe.matrix3 * glam::Vec3A::from(axis)).normalize_or_zero();
	let direction = world(face);
	let kind = match light.kind {
		LightKind::Point => 0.0,
		LightKind::Spot => 1.0,
		LightKind::Surface => 2.0,
	};
	let mut position = Vec3::from(light.cframe.translation);
	let mut right = [0.0; 4];
	let mut up = [0.0; 4];
	let mut apex = 0.0;
	let mut aim = 0.0;
	if light.kind == LightKind::Surface {
		let size = light.part_size.abs();
		position += direction * (size.dot(face.abs()) * 0.5);
		let (a, b) = match light.face.min(5) % 3 {
			0 => (Vec3::Y, Vec3::Z),
			1 => (Vec3::X, Vec3::Z),
			_ => (Vec3::X, Vec3::Y),
		};
		let (a_world, b_world) = (world(a), world(b));
		right = [a_world.x, a_world.y, a_world.z, size.dot(a) * 0.5];
		up = [b_world.x, b_world.y, b_world.z, size.dot(b) * 0.5];
		// its shadow is cast from behind the face, where a frustum of its Angle just spans the face's
		// longer side; past 120 degrees as if at 90 (light-surface-rect, -apex: a slab's shadow edge
		// puts the point 3.46 / 2.00 / 1.70 / 1.39 behind a 4-stud face at Angle 60 / 90 / 100 / 110,
		// 1.14 at 120 (light-shadows surface), 2.00 at 130, 140, 150, 170 and 180, also on a carrier 3
		// studs thick; 4.1 behind 8 x 2, 2 x 8 and 8 x 8 faces at 90, 4.0 at 180), no narrower than 10
		// degrees: a narrower face's shadow is not nearly parallel (a Roblox client, 0.748: the sides of
		// blocks before 8-100-stud faces of Angle 0 lit from the edge facing the light by as far into its
		// shadow as that apex puts them)
		let angle = if light.angle > 120.0 { 90.0 } else { light.angle.max(10.0) };
		apex = right[3].max(up[3]) / (angle * 0.5).to_radians().tan();
		// up to 120 degrees what it lights lies in that frustum: one face aimed down it, exactly as wide
		// (shadow_width), keeps Studio's crisp narrow shadows (light-surface-apex-small: Angle 0-60), where six
		// 100-degree faces from an apex hundreds of studs back blurred them away (a cutscene's Angle-0 rim light, 489
		// studs back: 1.1-stud texels)
		if light.angle <= 120.0 {
			aim = (angle * 0.5).to_radians().tan();
		}
	} else if light.kind == LightKind::Spot && light.angle <= 120.0 {
		aim = (light.angle.max(1.0) * 0.5).to_radians().tan();
	}
	// Color decodes with a 2.2 power (light-range: (0.2, 0.5, 0.8) reads 0.028, 0.215, 0.613); Range
	// is not clamped to 60 (light-range: Range 120 fades at 120)
	// a negative Brightness lights nothing, here as in the voxels particles read (light-negative; OBJ-TRICKS Edit takes,
	// board tricks/spot-brightness--1/-5/-100 with Shadows and without, point- and surface-brightness--5: as no light), and
	// a Brightness of NaN nothing either (tricks/spot-brightness-nan); past LIGHT_BRIGHTNESS_CAP it lights as at the cap
	// (clamp alone would keep the NaN)
	let brightness = if light.brightness.is_nan() { 0.0 } else { light.brightness.clamp(0.0, LIGHT_BRIGHTNESS_CAP) };
	let void = light_void(light.color, brightness);
	let finite = |v: Vec3| Vec3::select(v.is_finite_mask(), v, Vec3::ZERO);
	let color = finite(light.color.max(Vec3::ZERO).powf(2.2) * (brightness * LIGHT_SCALE * std::f32::consts::PI));
	// what its voxels give decodes with a square (light-particle-voxels orange: green 0.105-0.115 of
	// red where Color² gives 0.111, Color^2.2 0.089)
	let voxel_color = light.color.map(voxel_channel).powf(2.0) * (brightness * LIGHT_SCALE);
	LightData {
		position: [position.x, position.y, position.z, kind],
		direction: [direction.x, direction.y, direction.z, (light.angle.clamp(0.0, 180.0).to_radians() * 0.5).cos()],
		color: [color.x, color.y, color.z, light.range],
		right,
		up,
		shadow: [-1.0, if light.shadows { 1.0 } else { 0.0 }, apex, 0.0],
		voxel_color: [voxel_color.x, voxel_color.y, voxel_color.z, voxel_reach(light.range.max(0.0))],
		extra: [if light.placed { 0.0 } else { 1.0 }, light.range + apex, aim, 0.0],
		blackout: [void.x, void.y, void.z, 0.0],
	}
}

/// Where `light`'s shadow maps are drawn from ([`ShadowLight`]).
#[doc(hidden)]
pub fn shadow_light(light: &LightData) -> ShadowLight {
	let direction = Vec3::new(light.direction[0], light.direction[1], light.direction[2]);
	let origin = Vec3::new(light.position[0], light.position[1], light.position[2]) - direction * light.shadow[2];
	// nothing behind the face casts (fixtures/local-lights.luau "carriers": an opaque carrier, or a plate
	// between the face and this point, shadows nothing in a Roblox client): the aimed face's near plane
	// lies on the face, six faces cut it in the shadow pass (ShadowLight::clip_plane). What lies before
	// the face is at least 1 / √3 of the way to it along the axis of the face it falls in, which is
	// its depth there: six faces' near plane sits just short of that (a point light's at 0.05), where
	// at 0.05 the depth of a board 75 studs out came back to within 0.007 studs alone
	let aim = light.extra[2];
	let near = if aim > 0.0 { light.shadow[2].max(0.05) } else { (light.shadow[2] * SIX_FACES_NEAR).max(0.05) };
	ShadowLight {
		origin,
		reach: light.color[3] + light.shadow[2],
		aim: Vec4::from((direction, aim)),
		near,
		face: light.shadow[2],
		range: light.extra[1].max(light.color[3] + light.shadow[2]),
		side: POINT_SHADOW_SIDES[0],
		blur: shadow_width(light.position[3]),
		across: if aim > 0.0 { aim } else { POINT_SHADOW_ACROSS },
	}
}

/// The texels a side of a local light's shadow map by the light's size on the picture: 128 up to a quarter, 256 up to a
/// half, 384 from there on.
///
/// The size is half the diagonal of the box round the lit volume over √3, so a PointLight's is its Range, against the half height the view
/// spans at the light's distance: 1 for a PointLight whose Range reaches from the middle of the picture to its top. A SpotLight's box is its
/// Range long and 2 sin(Angle / 2) Ranges wide both ways. `cos_half`: a SpotLight's cos(Angle / 2).
///
/// Measured with our own automation tool (studio-automation, Studio 0.751): the maps' texels themselves in the recordings of
/// [`POINT_SHADOW_ACROSS`], and before those the shadows' softness, which goes by the root of the texels ([`ShadowLight::sigma`]), on white walls
/// facing the camera, a light before each or along it. PointLights (3d-light/lane-lamp-size-*) of sizes 0.10 to 0.22, 0.27 to 0.45 and 0.5 to
/// 1.1 were alike each, and the same picture from twice as far through half the field of view, or with walls all 60 studs off and the
/// Range making the size, or of one lamp alone, gave the same: neither the distance, the Range nor the other lamps count. SpotLights
/// (lane-spot-size-*, lane-spot-angle-*, lane-spot-large-*, Angles 30, 60, 90 and 120, 26 lights along their walls) step at the same two
/// sizes, which no other measure of them gives: by the Range alone Angle 30 has no step yet at 0.5 and by the sphere round the cone Angle
/// 120 steps too late. SurfaceLights step as SpotLights of their Angle, by the Range from the face and its distance (3d-light/lane-surface-shadow-small
/// and -narrow, 18 lights).
#[doc(hidden)]
pub fn light_shadow_side(spot: bool, range: f32, cos_half: f32, distance: f32, fov: f32) -> u32 {
	let [most, middle, least] = POINT_SHADOW_SIDES;
	let cos_half = cos_half.clamp(0.0, 1.0);
	let reach = if spot { range * ((2.0 * (1.0 - cos_half * cos_half) + 0.25) / 3.0).sqrt() } else { range };
	let size = reach / (distance * (fov.to_radians() * 0.5).tan()).max(1e-3);
	if size < 0.25 {
		least
	} else if size < 0.5 {
		middle
	} else {
		most
	}
}

/// How wide the blur of a light's shadows is, in the tangent of its map's faces, by its `kind` (LightData position w). In its map's texels it is
/// the steps of the blur, whose weights and reach are the sun's but for [`add_outermost`] ([`blur_steps`], [`blur_reach`]).
///
/// Read from the shadows of boards 2 studs from a lamp on a wall 10 studs from it (studio-automation, Studio 0.751; 3d-light/lane-point-shadow-texels-*
/// and lane-spot-shadow-texels-*), whose edges come out within 0.3 to 0.6 % of the light: a PointLight's are 5, 10 and 15 steps wide on
/// maps of 128, 256 and 384 texels, so 0.0796 to 0.0851; a SpotLight's 24 at Angle 30 on all three, 16 at Angle 60 and 5 at 120 on 128,
/// 10 at 120 on 256, so 0.1398 to 0.1421. On 384 texels a PointLight's edges along its map's rows have a reach of 7 texels, those along its columns 6.
/// A SurfaceLight's are 0.6 texels of its map wide whatever the map and its Angle (3d-light/lane-surface-shadow-narrow, -wide and -small, Angles 0
/// to 180, faces of 1 to 4 studs), as the blur of fewer than two steps is (0.577). Its map is a SpotLight's from its point behind the face,
/// over exactly its Angle, that point rounded to whole texels as a SpotLight's place is ([`POINT_SHADOW_ACROSS`]), the depth over its Range from there.
#[doc(hidden)]
pub fn shadow_width(kind: f32) -> f32 {
	if kind > 1.5 {
		0.0
	} else if kind > 0.5 {
		0.141
	} else {
		0.0823
	}
}

/// What a shadowed light's own shadow darkens (lights.wgsl `point_light_shadow`) goes by the longest Range of the
/// shadowed lights at its very position (light-graze-pairs: a shadowed PointLight of Range 25 darkens
/// a grazed floor to 0.91 22 studs out alone, beside a shadowed one of Range 25 or an unshadowed one of
/// Range 42 alike, to 0.97 beside a shadowed one of Range 40 on the same part, as the rule at Range 40
/// gives, and not at all beside one of Range 120, on one part or two Attachments together; 0.5 studs
/// apart, on parts or Attachments, each its own. An effect's clash puts its Range 25 light beside a Range
/// 120 one).
fn shared_graze_ranges(lights: &mut [LightData]) {
	let at = |light: &LightData| Vec3::new(light.position[0], light.position[1], light.position[2]);
	for index in 0..lights.len() {
		if lights[index].shadow[1] <= 0.0 {
			continue;
		}
		let here = at(&lights[index]);
		let range = lights.iter().filter(|other| other.shadow[1] > 0.0 && at(other).distance(here) < 0.01).map(|other| other.color[3]).fold(lights[index].color[3], f32::max);
		lights[index].extra[1] = range + lights[index].shadow[2];
	}
}

/// The pipelines a [`Renderer`] draws with, on its device. Renderers made on one [`Gpu`] share them: the device
/// keeps them only while a renderer holds them (a renderer's pipelines hold its device, which goes with the last
/// of them), and a renderer made beside a living one finds made what the others drew with. A device's first
/// renderer makes their layouts alone: each pipeline is compiled the first time a view draws with it
/// ([`pipelines::Key`], [`Lazy`]). Every one of the 82 was compiled for it before, whatever its views drew: on a
/// software adapter, as on CI's runners, they compile on the CPU (28 s on four of a desktop's cores, 30-50 s on a
/// runner; a service's first still and clip took 8.5 min where the system's shader cache held none of them, and
/// 38 s once two views of fixtures/shapes.rbxmx made the 17 they draw with).
/// They are the compiled shaders and their layouts alone: what a renderer caches stays its own.
#[doc(hidden)]
pub struct DevicePipelines {
	#[doc(hidden)]
	pub pipelines: std::sync::Weak<Pipelines>,
	#[doc(hidden)]
	pub post: std::sync::Weak<Lazy<post::PostPipelines>>,
	#[doc(hidden)]
	pub beams: std::sync::Weak<Lazy<beams::BeamPipelines>>,
	#[doc(hidden)]
	pub particles: std::sync::Weak<Lazy<particles::ParticlePipelines>>,
	#[doc(hidden)]
	pub guis: std::sync::Weak<Lazy<guis::GuiPipelines>>,
	#[doc(hidden)]
	pub indirect: std::sync::Weak<indirect::IndirectPipelines>,
}

/// [`DevicePipelines`] held
#[doc(hidden)]
pub type SharedPipelines = (
	Arc<Pipelines>,
	Arc<Lazy<post::PostPipelines>>,
	Arc<Lazy<beams::BeamPipelines>>,
	Arc<Lazy<particles::ParticlePipelines>>,
	Arc<Lazy<guis::GuiPipelines>>,
	Arc<indirect::IndirectPipelines>,
);

impl DevicePipelines {
	/// The pipelines of the renderers on `gpu`: their layouts, made when no renderer holds them
	#[doc(hidden)]
	pub fn take(gpu: &Gpu) -> SharedPipelines {
		let mut kept = gpu.pipelines.lock();
		if let Some(kept) = kept.downcast_ref::<Self>()
			&& let (Some(pipelines), Some(post), Some(beams), Some(particles), Some(guis), Some(indirect)) =
				(kept.pipelines.upgrade(), kept.post.upgrade(), kept.beams.upgrade(), kept.particles.upgrade(), kept.guis.upgrade(), kept.indirect.upgrade())
		{
			return (pipelines, post, beams, particles, guis, indirect);
		}
		let pipelines = Pipelines::new(&gpu.device, gpu.pipeline_cache.as_ref(), gpu.pipelines_made.clone(), gpu.bindless_texture_capacity(), gpu.is_software());
		// each kind of effect's, the first time a view draws one, over the frame's layout
		let maker = pipelines::Maker::new(gpu);
		let frame_layout = pipelines.frame_layout.clone();
		let post = {
			let maker = maker.clone();
			Lazy::new(move || post::PostPipelines::new(maker.clone()))
		};
		let beams = {
			let (maker, frame_layout) = (maker.clone(), frame_layout.clone());
			Lazy::new(move || beams::BeamPipelines::new(maker.clone(), &frame_layout))
		};
		let particles = {
			let (maker, frame_layout) = (maker.clone(), frame_layout.clone());
			Lazy::new(move || particles::ParticlePipelines::new(maker.clone(), &frame_layout))
		};
		let guis = {
			let maker = maker.clone();
			Lazy::new(move || guis::GuiPipelines::new(maker.clone(), &frame_layout))
		};
		let indirect = indirect::IndirectPipelines::new(maker);
		let shared = (Arc::new(pipelines), Arc::new(post), Arc::new(beams), Arc::new(particles), Arc::new(guis), Arc::new(indirect));
		*kept = Box::new(Self {
			pipelines: Arc::downgrade(&shared.0),
			post: Arc::downgrade(&shared.1),
			beams: Arc::downgrade(&shared.2),
			particles: Arc::downgrade(&shared.3),
			guis: Arc::downgrade(&shared.4),
			indirect: Arc::downgrade(&shared.5),
		});
		shared
	}
}

/// One device for the tests that only draw, with its pipelines ([`DevicePipelines`]) and the targets they draw into
/// ([`reuse::Reuse::of`]) kept from test to test: their renderers are fresh but for those, so they draw and report what
/// renderers on devices of their own do, the software adapter compiles the pipelines once a process instead of once a
/// test, and tests running side by side draw into one set of targets. Tests of the device's memory, its counters, its
/// targets or its end make their own.
#[doc(hidden)]
pub fn test_gpu() -> Arc<Gpu> {
	static SHARED: std::sync::OnceLock<(Arc<Gpu>, SharedPipelines, Arc<reuse::Reuse>)> = std::sync::OnceLock::new();
	let (gpu, _, _) = SHARED.get_or_init(|| {
		// (in small blocks: a block of the allocator's stays whole while one small thing of a test's lies in it)
		let blocks = wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: (4 << 20)..(32 << 20) };
		let gpu = Arc::new(Gpu::with_memory_hints(blocks).expect("a GPU (or the software adapter)"));
		gpu.hold_uploads_to(gpu::SMALL_UPLOAD_BYTES);
		gpu.shared_by_tests.store(true, std::sync::atomic::Ordering::Relaxed);
		let (pipelines, reuse) = (DevicePipelines::take(&gpu), reuse::Reuse::of_tests(&gpu));
		(gpu, pipelines, reuse)
	});
	gpu.clone()
}

impl Renderer {
	/// This renderer drawing skybox images as texels whatever the GPU supports: the form a GPU without BC compression
	/// draws them in (sky_image_tests).
	#[doc(hidden)]
	pub fn without_sky_blocks(mut self) -> Self {
		self.sky_blocks = false;
		self
	}

	pub fn new(gpu: Arc<Gpu>, assets: r_object_assets::Assets) -> Result<Self> {
		Self::new_with_prewarm(gpu, assets, None)
	}

	/// Creates a renderer on `gpu`, optionally consuming zero-VRAM CPU resources prepared ahead of
	/// device creation by [`CpuPrewarm::build`]. Passing `None` (or setting `R_OBJECT_CPU_PREWARM=0`) is
	/// identical to [`Renderer::new`].
	pub fn new_with_prewarm(gpu: Arc<Gpu>, assets: r_object_assets::Assets, prewarm: Option<CpuPrewarm>) -> Result<Self> {
		r_object_assets::set_stand_ins(own_art::file);
		let mut prewarm = if prewarm::enabled() { prewarm.unwrap_or_else(CpuPrewarm::empty) } else { CpuPrewarm::empty() };
		let device = &gpu.device;
		let (pipelines, post, beams, particles, guis, indirect_pipelines) = DevicePipelines::take(&gpu);
		let white = GpuTexture::solid(&gpu, "white", [255, 255, 255, 255], TextureUse::Color);
		let normal = GpuTexture::solid(&gpu, "flat normal", [128, 128, 255, 255], TextureUse::Data);
		let black = GpuTexture::solid(&gpu, "black", [0, 0, 0, 255], TextureUse::Data);
		let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("material"),
			address_mode_u: wgpu::AddressMode::Repeat,
			address_mode_v: wgpu::AddressMode::Repeat,
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			mipmap_filter: wgpu::FilterMode::Linear,
			anisotropy_clamp: ANISOTROPY,
			..Default::default()
		});
		let clamped_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("material, clamped"),
			address_mode_u: wgpu::AddressMode::ClampToEdge,
			address_mode_v: wgpu::AddressMode::ClampToEdge,
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			mipmap_filter: wgpu::FilterMode::Linear,
			anisotropy_clamp: ANISOTROPY,
			..Default::default()
		});
		let own_samplers = [wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge].map(|mode| {
			device.create_sampler(&wgpu::SamplerDescriptor {
				label: Some("a part's own texture"),
				address_mode_u: mode,
				address_mode_v: mode,
				mag_filter: wgpu::FilterMode::Linear,
				min_filter: wgpu::FilterMode::Linear,
				mipmap_filter: wgpu::FilterMode::Linear,
				..Default::default()
			})
		});
		let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
			label: Some("linear"),
			mag_filter: wgpu::FilterMode::Linear,
			min_filter: wgpu::FilterMode::Linear,
			mipmap_filter: wgpu::FilterMode::Linear,
			..Default::default()
		});
		let brdf_texture = gpu.create_texture_with_data(
			&wgpu::TextureDescriptor {
				label: Some("brdf lut"),
				size: wgpu::Extent3d { width: environment::BRDF_TEXELS, height: environment::BRDF_TEXELS, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rg16Float,
				usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
				view_formats: &[],
			},
			wgpu::util::TextureDataOrder::LayerMajor,
			bytemuck::cast_slice(environment::brdf_table()),
		);
		let empty_shadow = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("no shadow"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: SHADOW_FORMAT,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&Default::default());
		let empty_moments = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("no sun moments"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: SUN_MOMENTS_FORMAT,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&Default::default());
		let empty_point_moments = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("no point light moments"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: pipelines::POINT_MOMENTS_FORMAT,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
		let no_bloom = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("no bloom"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: HDR_FORMAT,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&Default::default());
		let no_sky_images = device
			.create_texture(&wgpu::TextureDescriptor {
				label: Some("no sky images"),
				size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 6 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rgba8Unorm,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
			.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
		let wang_index = prewarm
			.wang_index
			.take()
			.map_or_else(
				|| -> Result<r_object_image::Image> {
					let fetched = assets.fetch(WANG_INDEX)?;
					Ok(r_object_image::to_rgba8(&r_object_image::Origin::of(fetched.downloaded()).decode(&fetched.bytes)?))
				},
				Ok,
			)
			.and_then(|image| GpuTexture::upload(&gpu, WANG_INDEX, &image, TextureUse::Data));
		let (wang_index, wang_missing) = match wang_index {
			Ok(index) => (index, None),
			Err(error) => (GpuTexture::solid(&gpu, "no wang index", [0, 0, 0, 0], TextureUse::Data), Some(format!("{WANG_INDEX}: {error:#} (Brick's, Grass's and the other older materials' textures tile regularly)"))),
		};
		let defaults = Defaults {
			no_bloom,
			no_sky_images,
			white: white.into(),
			normal: normal.into(),
			black: black.into(),
			material_sampler,
			clamped_sampler,
			own_samplers,
			linear_sampler,
			brdf_lut: brdf_texture.create_view(&Default::default()),
			empty_shadow,
			empty_moments,
			empty_point_moments,
			no_light_matrices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
				label: Some("no light shadow matrices"),
				contents: bytemuck::cast_slice(&Mat4::IDENTITY.to_cols_array_2d()),
				usage: wgpu::BufferUsages::STORAGE,
			}),
			no_light_clusters: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("no light clusters"), contents: &[0; 16], usage: wgpu::BufferUsages::STORAGE }),
			no_water_depth: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("no water depth"), contents: &[0; 64], usage: wgpu::BufferUsages::STORAGE }),
			no_light_grid: light_grid_texture(&gpu, |desc| gpu.device.create_texture(desc), [1, 1, 1], &[255], None, None),
			no_clouds: clouds::empty(&gpu),
			cloud_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
				label: Some("clouds"),
				address_mode_u: wgpu::AddressMode::Repeat,
				address_mode_v: wgpu::AddressMode::Repeat,
				address_mode_w: wgpu::AddressMode::Repeat,
				mag_filter: wgpu::FilterMode::Linear,
				min_filter: wgpu::FilterMode::Linear,
				mipmap_filter: wgpu::FilterMode::Linear,
				..Default::default()
			}),
			no_voxel_field: gpu
				.create_texture_with_data(
					&wgpu::TextureDescriptor {
						label: Some("no voxel field"),
						size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
						mip_level_count: 1,
						sample_count: 1,
						dimension: wgpu::TextureDimension::D3,
						format: voxel_field::FORMAT,
						usage: wgpu::TextureUsages::TEXTURE_BINDING,
						view_formats: &[],
					},
					wgpu::util::TextureDataOrder::LayerMajor,
					&[0; 8],
				)
				.create_view(&Default::default()),
			wang_missing,
			wang_index: wang_index.into(),
		};
		let megabuffer = megabuffer::GeometryMegabuffer::new();
		let bindless = gpu.supports_gpu_driven().then(|| {
			megabuffer::BindlessTable::new(
				gpu.bindless_texture_capacity(),
				gpu.partially_bound_binding_array(),
				false,
				defaults.white.view.clone(),
				defaults.normal.view.clone(),
				defaults.black.view.clone(),
			)
		});
		let cutout_bindless = gpu.supports_gpu_driven().then(|| {
			megabuffer::BindlessTable::new(
				gpu.bindless_texture_capacity(),
				gpu.partially_bound_binding_array(),
				true,
				defaults.white.view.clone(),
				defaults.normal.view.clone(),
				defaults.black.view.clone(),
			)
		});
		let mut primitives = HashMap::new();
		for (kind, mesh) in [
			(Primitive::Block, geometry::block()),
			(Primitive::Wedge, geometry::wedge()),
			(Primitive::CornerWedge, geometry::corner_wedge()),
			(Primitive::Prism, geometry::prism()),
			(Primitive::Pyramid, geometry::pyramid()),
			(Primitive::ParallelRamp, geometry::parallel_ramp()),
			(Primitive::Sphere, geometry::sphere(6)),
			(Primitive::Cylinder, geometry::cylinder(6)),
			(Primitive::CylinderMesh, geometry::cylinder_mesh(6)),
			(Primitive::Cone, geometry::cone(32)),
			(Primitive::Joint, geometry::joint_cylinder()),
		] {
			let uploaded = Arc::new(GpuMesh::upload(&gpu, &format!("{kind:?}"), &mesh));
			if gpu.supports_gpu_driven() {
				megabuffer.register(&gpu, &uploaded, &mesh, 0);
			}
			primitives.insert(kind, uploaded);
		}
		let reuse = reuse::Reuse::of(&gpu);
		let ao_keeps = ao::keeps(gpu.adapter_info.device_type).into();
		let two_samples = gpu.device.features().contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
			&& [HDR_FORMAT, DEPTH_FORMAT].iter().all(|format| gpu.adapter.get_texture_format_features(*format).flags.sample_count_supported(2));
		let textures_cache = Cache::new(cache_budget("TEXTURE", 384));
		let packs_cache = Cache::new(cache_budget("PACK", 64));
		for (key, pack) in prewarm.packs.get_mut().drain() {
			packs_cache.insert_cached(key, pack);
		}
		if prewarm.supports_bc == gpu.supports_bc() {
			for (key, tex) in prewarm.textures.get_mut().drain().filter(|(_, tex)| tex.fits(&gpu).is_ok()) {
				textures_cache.insert_cached(key, tex);
			}
		} else {
			prewarm.textures.get_mut().clear();
		}
		let renderer = Self {
			sky_blocks: gpu.supports_bc(),
			gpu,
			assets,
			stream: None,
			mobile_fast: mobile_fast_from_env(),
			scene_steps: scene_steps_from_env(),
			inner: Arc::new(RendererInner {
				pipelines,
				defaults,
				primitives,
				// what stays between renders on a machine shared with Studios and games (a render's own may
				// go past it while it draws): a large place seen whole takes 1.6 GB of textures and 44 MB of
				// meshes, a map 200-300 MB and 4 MB, a character 40-80 MB and 1 MB, an attack's effects
				// 234 MB; the disk cache gives the rest back in a few seconds
				meshes: Cache::new(cache_budget("MESH", 256)),
				cost_meshes: Cache::new(64 << 20),
				textures: textures_cache,
				packs: packs_cache,
				// a sky's maps take ~4 MB over its images (in `skies`, once per sky); a clip whose Lighting
				// changes makes them every frame, so few are kept
				environments: Cache::new(cache_budget("ENVIRONMENT", 64)),
				skies: Cache::new(cache_budget("SKY", 64)),
				materials: Mutex::new(HashMap::new()),
				skins: skinning::Skins::default(),
				beams,
				ids: std::sync::OnceLock::new(),
				highlight_composite: std::sync::OnceLock::new(),
				particles,
				post,
				guis,
				gui_textures: Cache::new(128 << 20),
				gui_failures: guis::GuiFailures::default(),
				gui_reaches: guis::GuiReaches::default(),
				gui_uploads: Default::default(),
				effect_bindings: Default::default(),
				reuse,
				ao_keeps,
				two_samples,
				preparations: prepared::Preparations::new(cache_budget("PREPARED", 256)),
				// a view's sun atlas is at most 68 MiB (4352 x 2048 moments of four 16-bit floats): the first two cascades'
				// spheres cover three quarters of their maps' sides and the others' the whole, so of the four maps' 4,608 columns a surface
				// reads at most 448 + 832 + 1024 + 2048 (SunCascade::read_texels), and 2048 rows. In 144 MiB a still camera's frames draw the sun's shadows once (with less
				// room than one atlas none is ever kept)
				shadows: shadow_reuse::Shadows::new(cache_budget("SHADOW", 144)),
				nv12: std::sync::OnceLock::new(),
				layers: std::sync::OnceLock::new(),
				voxel_field: std::sync::OnceLock::new(),
				clouds: std::sync::OnceLock::new(),
				cloud_cover: Default::default(),
				detail_maps: Mutex::new(None),
				staging: texture_files::Staging::new(),
				recent_keys: Mutex::default(),
				residency_from: std::sync::atomic::AtomicU64::new(residency::FEEDBACK_FROM),
				megabuffer,
				bindless,
				cutout_bindless,
				indirect_pipelines,
				prewarm,
				room_made: Mutex::new(None),
				gradient: Default::default(),
				refuse_room: Default::default(),
			}),
		};
		if renderer.gpu.upload_budget().is_some() {
			let _ = renderer.gradient.set(renderer.gradient_environment());
		}
		Ok(renderer)
	}

	/// Makes the pipelines a view as `request` draws with, in a set of its own that is dropped again: what any model's view
	/// needs, or with a `scene` what its parts need beyond that. For a program that can have its driver compile them apart
	/// from a frame and find them again by what they are (r-object-web, in a browser); this renderer still makes its own,
	/// the first time a view draws with each.
	pub fn make_pipelines_apart(&self, scene: Option<&Scene>, request: &ViewRequest) {
		self.pipelines_apart(scene, request);
	}

	#[doc(hidden)]
	pub fn pipelines_apart(&self, scene: Option<&Scene>, request: &ViewRequest) -> Pipelines {
		let pipelines = Pipelines::new(&self.gpu.device, self.gpu.pipeline_cache.as_ref(), Default::default(), self.gpu.bindless_texture_capacity(), self.gpu.is_software());
		for key in in_draw::keys_apart(scene, view_samples(request, self.two_samples)) {
			pipelines.get(key);
		}
		if scene.is_none() {
			pipelines.ao_history(&self.gpu.device);
		}
		pipelines
	}

	/// Pre-compiles the pipelines a live view draws with on up to eight worker threads in parallel,
	/// eliminating serial first-frame shader translation and driver cache lookups on the main draw
	/// thread. Kill switch: `R_OBJECT_PARALLEL_PREWARM=0`.
	pub fn prewarm_live_pipelines(&self, samples: u32) {
		if std::env::var("R_OBJECT_PARALLEL_PREWARM").is_ok_and(|value| value == "0") {
			return;
		}
		let samples = if samples == 2 && !self.two_samples { 4 } else { samples };
		let keys = [
			Key::SunDepth,
			Key::SunDepthFront,
			Key::SunMoments,
			Key::SunMomentsArray,
			Key::SunBlur,
			Key::AoResolve,
			Key::AoHalf,
			Key::Ao,
			Key::AoBlur,
			Key::AoUp,
			Key::BloomExtract,
			Key::BloomDown,
			Key::BloomUp,
			Key::Resolve,
			Key::SceneDepth(false),
			Key::SceneDepth(true),
			Key::SceneDepthCoverage(false),
			Key::SceneDepthCoverage(true),
			Key::AoPrepassSamples(false),
			Key::AoPrepassSamples(true),
			Key::AoPrepassCoverageSamples(false),
			Key::AoPrepassCoverageSamples(true),
			Key::Opaque(samples, false),
			Key::Opaque(samples, true),
			Key::Transparent(samples, false),
			Key::Transparent(samples, true),
			Key::Coverage(samples, false),
			Key::Coverage(samples, true),
			Key::Decal(samples, false),
			Key::Sky(samples),
		];
		let gpu_driven = self.gpu.supports_gpu_driven();
		let point_compute = self.gpu.supports_point_moments_storage();
		let mut jobs: Vec<Box<dyn FnOnce() + Send + Sync + '_>> = Vec::with_capacity(keys.len() + 24);
		for key in keys {
			jobs.push(Box::new(move || {
				let _ = self.pipelines.get(key);
			}));
		}
		jobs.push(Box::new(move || {
			let _ = self.pipelines.kept_light_depth(&self.gpu.device);
		}));
		jobs.push(Box::new(move || {
			for of in [pipelines::DecalShadowPass::Sun, pipelines::DecalShadowPass::Light] {
				let _ = self.pipelines.decal_shadow(&self.gpu.device, of);
			}
		}));
		jobs.push(Box::new(move || {
			let _ = self.pipelines.point_shadow(&self.gpu.device);
		}));
		jobs.push(Box::new(move || {
			if point_compute {
				let _ = self.pipelines.point_shadow_moments(&self.gpu.device);
			} else {
				let _ = self.pipelines.point_shadow_blur(&self.gpu.device);
			}
		}));
		jobs.push(Box::new(move || {
			for double_sided in [false, true] {
				let _ = self.pipelines.shadow_cutout(&self.gpu.device, double_sided);
			}
		}));
		jobs.push(Box::new(move || {
			let _ = self.pipelines.ao_history(&self.gpu.device);
		}));
		jobs.push(Box::new(move || {
			let _ = self.id_pipelines();
		}));
		jobs.push(Box::new(move || {
			let _ = self.voxel_field.get_or_init(|| {
				let _making = pipelines::making(&self.gpu.pipelines_made, &"voxel field");
				voxel_field::Baker::new(&self.gpu.device, self.gpu.pipeline_cache.as_ref())
			});
		}));
		jobs.push(Box::new(move || {
			let _ = self.particles.pipeline(samples, false, false);
			let _ = self.particles.pipeline(samples, true, false);
			let _ = self.particles.target_cap(samples);
			let _ = self.particles.target_cap_quad(samples);
			let _ = self.particles.light_pictures();
		}));
		jobs.push(Box::new(move || {
			let _ = self.beams.pipeline(samples);
		}));
		jobs.push(Box::new(move || {
			self.post.prewarm_live();
		}));
		jobs.push(Box::new(move || {
			self.guis.prewarm_live(samples);
		}));
		if gpu_driven {
			for double_sided in [false, true] {
				jobs.push(Box::new(move || {
					let _ = self.pipelines.opaque_bindless(samples, double_sided);
				}));
				jobs.push(Box::new(move || {
					let _ = self.pipelines.coverage_bindless(samples, double_sided);
				}));
				jobs.push(Box::new(move || {
					let _ = self.pipelines.ao_prepass_coverage_bindless(true, double_sided);
				}));
				jobs.push(Box::new(move || {
					let _ = self.pipelines.scene_depth_cutout_bindless(true, double_sided);
				}));
				jobs.push(Box::new(move || {
					let _ = self.pipelines.shadow_cutout_bindless(double_sided);
				}));
			}
			jobs.push(Box::new(move || {
				let _ = self.indirect_pipelines.cull();
			}));
			jobs.push(Box::new(move || {
				let _ = self.indirect_pipelines.occlude();
			}));
		}
		let threads = crate::worker_threads().min(8).min(jobs.len());
		let queue = Mutex::new(jobs.into_iter());
		let run = || loop {
			let next = queue.lock().next();
			match next {
				Some(job) => job(),
				None => break,
			}
		};
		if threads < 2 {
			run();
			return;
		}
		std::thread::scope(|scope| {
			for _ in 1..threads {
				scope.spawn(run);
			}
			run();
		});
	}

	/// Builds (once) the per-part id and Highlight mask pipelines on first use so renders with no
	/// Highlights, `--ids`, or `--layers` never compile or cache them.
	fn id_pipelines(&self) -> &ids::IdPipelines {
		self.ids.get_or_init(|| {
			let _making = pipelines::making(&self.gpu.pipelines_made, &"ids");
			ids::IdPipelines::new(&self.gpu, &self.pipelines.frame_layout)
		})
	}

	/// A view of this renderer sharing the GPU device, pipelines and every GPU cache, using `assets`
	/// for asset lookups (e.g. an offline handle on one shared render service).
	pub fn with_assets(&self, assets: r_object_assets::Assets) -> Self {
		Self { gpu: self.gpu.clone(), assets, inner: self.inner.clone(), stream: None, sky_blocks: self.sky_blocks, mobile_fast: self.mobile_fast, scene_steps: self.scene_steps }
	}

	/// This renderer drawing with the lean mobile shaders or without them, whatever `R_OBJECT_MOBILE_FAST` says: its
	/// pipelines and caches shared.
	pub fn with_mobile_fast(&self, mobile_fast: bool) -> Self {
		Self { gpu: self.gpu.clone(), assets: self.assets.clone(), inner: self.inner.clone(), stream: self.stream.clone(), sky_blocks: self.sky_blocks, mobile_fast, scene_steps: self.scene_steps }
	}

	/// This renderer giving surfaces the noise of a Roblox client's scene target or not, whatever `R_OBJECT_SCENE_STEPS` says: its
	/// pipelines and caches shared.
	pub fn with_scene_steps(&self, scene_steps: bool) -> Self {
		Self { gpu: self.gpu.clone(), assets: self.assets.clone(), inner: self.inner.clone(), stream: self.stream.clone(), sky_blocks: self.sky_blocks, mobile_fast: self.mobile_fast, scene_steps }
	}

	/// A texture a view handed out ([`ViewRequest::texture`]) that its holder is done with: a later
	/// view draws into it instead of a new one.
	pub fn give_back(&self, texture: wgpu::Texture) {
		self.reuse.give_back(texture);
	}

	#[doc(hidden)]
	pub fn prune_bindless(&self) {
		if !megabuffer::bindless_prune_enabled() {
			return;
		}
		if let Some(table) = &self.bindless {
			table.prune();
		}
		if let Some(table) = &self.cutout_bindless {
			table.prune();
		}
	}

	/// Lets go of the GPU memory kept from renders that has gone unused a while (each render does so
	/// itself): for a caller gone idle, a window between previews.
	pub fn trim(&self) {
		self.reuse.trim();
		self.preparations.trim();
		self.shadows.trim(&self.reuse);
		self.gui_uploads.trim(false);
		// what the preparations let go of past the caches' budgets
		self.textures.fit();
		self.meshes.fit();
		self.cost_meshes.fit();
		self.megabuffer.prune();
		self.prune_bindless();
	}

	/// Lets go of what only the renders just before drew with, for a service gone quiet: the targets
	/// and buffers kept for the next render, preparations and shadow maps (each kept 30 s unused
	/// anyway), the GUI images (each a frame's: an animated GUI is a new image every frame, and the
	/// disk cache gives back the rest as fast), the posed skins (a pose per frame of an animation) and
	/// the downloaded files' bytes the asset cache keeps in memory.
	/// Textures, meshes and sky maps stay: the next render of the same models finds them. What the
	/// GPU still owes from dropped resources is collected too.
	pub fn release_idle(&self) -> Released {
		let guis = self.gui_textures.shrink_to(0);
		let kept = self.reuse.clear() + self.preparations.clear() + prepared::release_part_keys() + self.shadows.clear() + self.staging.release() + self.gui_uploads.trim(true);
		self.effect_bindings.lock().clear();
		let skins = self.skins.release_posed();
		let assets = self.assets.release_memory() as u64;
		self.materials.lock().retain(|_, material| material.strong_count() > 0);
		// the textures and meshes the dropped draws held past the caches' budgets
		self.textures.fit();
		self.meshes.fit();
		self.megabuffer.prune();
		self.prune_bindless();
		self.gpu.free_let_go();
		let _ = self.gpu.poll(wgpu::PollType::Poll);
		Released { kept, guis, skins, assets }
	}

	/// Lets go of the textures, meshes and their bones, texture packs and sky maps too, for a service quiet a while
	/// longer: idle after a map's views and clip, 786-791 -> 348-356 MB of commit. The next job
	/// loads them again from the disk cache (those views 0.47-0.54 s -> 0.58 s). Returns their bytes.
	/// Also for a program whose assets are other files from now on ([`r_object_assets::Assets::forget_provided`]).
	pub fn release_assets(&self) -> u64 {
		let freed = self.textures.shrink_to(0) + self.meshes.shrink_to(0) + self.cost_meshes.shrink_to(0) + self.packs.shrink_to(0) + self.environments.shrink_to(0) + self.skies.shrink_to(0) + self.skins.release_sources();
		self.materials.lock().retain(|_, material| material.strong_count() > 0);
		self.megabuffer.prune();
		self.prune_bindless();
		self.gpu.free_let_go();
		let _ = self.gpu.poll(wgpu::PollType::Poll);
		freed
	}

	/// Forgets what could not be loaded, which is otherwise tried again only [`resources::FAILURE_TTL`] later: for a program
	/// that has since been given it. The preparations made without it go too ([`Renderer::release_idle`]).
	pub fn forget_failures(&self) {
		self.textures.forget_failures();
		self.meshes.forget_failures();
		self.cost_meshes.forget_failures();
		self.packs.forget_failures();
		self.environments.forget_failures();
		self.skies.forget_failures();
		self.skins.sources.forget_failures();
		self.release_idle();
	}

	/// Refuses a mesh or texture of `bytes` that would take this process past 90 % of the GPU memory
	/// the system gives it ([`gpu::Gpu::vram`]): past the budget, Windows backs GPU memory with the
	/// system's (a render of 932 models at once took 47.6 GB of it, the machine's RAM down to 1 GB,
	/// and the driver then failed allocations anyway). The job fails with [`GPU_FULL`].
	fn gpu_room(&self, bytes: u64) -> Result<()> {
		if self.refuse_room.load(std::sync::atomic::Ordering::Relaxed) {
			return Err(anyhow!("{GPU_FULL} (a test's: no room)"));
		}
		self.gpu.upload_room(bytes)?;
		if let Some(vram) = self.gpu.vram()
			&& vram.budget > 0
			&& vram.usage + bytes > vram.budget / 100 * gpu_room_percent()
		{
			return Err(anyhow!("{GPU_FULL} ({} of {} MB in use)", vram.usage >> 20, vram.budget >> 20));
		}
		Ok(())
	}

	/// Refuses every load from now on as a full GPU does ([`Renderer::gpu_room`]), or none again.
	#[doc(hidden)]
	pub fn refuse_room_for_tests(&self, refuse: bool) {
		self.refuse_room.store(refuse, std::sync::atomic::Ordering::Relaxed);
	}

	/// After a live frame the GPU had no room for ([`ClipKept::live`]): lets go of what the renderer keeps unused a while
	/// and of the targets no view holds ([`Renderer::trim`]), so what was left out can load on a later frame. At most
	/// once a second: a full GPU's frames come one after another.
	fn make_room(&self) {
		let now = Instant::now();
		{
			let mut made = self.room_made.lock();
			if made.is_some_and(|made| now.duration_since(made) < std::time::Duration::from_secs(1)) {
				return;
			}
			*made = Some(now);
		}
		self.trim();
		self.release_unheld_targets();
	}

	/// Puts `whole`'s material maps on the GPU whole (texture_files::Staging): whether all of them went up. A refusal for
	/// room in a live view's frame (`degrade`, [`ClipKept::live`]) leaves them at the levels they hold, its reason among
	/// the frame's missing assets; any other failure, or any other render's, fails the frame.
	fn read_maps(&self, whole: &[(&Arc<GpuTexture>, u32)], scene: &Scene, stats: &mut RenderStats, degrade: bool) -> Result<bool> {
		match self.staging.read(&self.gpu, whole, &|bytes| self.gpu_room(bytes)) {
			Ok(()) => Ok(true),
			Err(error) => {
				let error = anyhow!("{} parts: {error:#}", scene.parts.len());
				if !(degrade && gpu_full(&error)) {
					return Err(error);
				}
				stats.missing.push(format!("{error:#}"));
				Ok(false)
			}
		}
	}

	/// [`crate::memory_checkpoint`] with the GPU memory this process uses beside it.
	fn memory_checkpoint(&self, label: &str) {
		if std::env::var_os("R_OBJECT_MEMORY_REPORT").is_some() {
			let gpu = self.gpu.vram().map(|vram| format!(", GPU {} MB", vram.usage >> 20)).unwrap_or_default();
			crate::memory_checkpoint(&format!("{label}{gpu}"));
		}
	}

	/// What the renderer holds after a job, by kind, as each cache counts its bytes (`R_OBJECT_MEMORY_REPORT`).
	pub fn memory_breakdown(&self) -> String {
		let mb = |bytes: u64| bytes >> 20;
		let (_, kept_textures, _, kept_buffers) = self.reuse.stats();
		let (_, preparations) = self.preparations.stats();
		let (_, shadows) = self.shadows.stats();
		let vram = self.gpu.vram().map(|vram| format!("; GPU {} MB in use", vram.usage >> 20)).unwrap_or_default();
		let kinds: Vec<String> = self.reuse.kinds().into_iter().take(14).map(|(name, count, bytes)| format!("{count} x {name} = {} MB", bytes >> 20)).collect();
		format!(
			"textures {} MB, meshes {} MB, packs {} MB, sky maps {} + {} MB, GUI images {} MB, kept targets {} MB and buffers {} MB, preparations {} MB, shadow maps {} MB, downloads in memory {} MB{vram}\n  kept targets by kind: {}",
			mb(self.textures.bytes()),
			mb(self.meshes.bytes()),
			mb(self.packs.bytes()),
			mb(self.environments.bytes()),
			mb(self.skies.bytes()),
			mb(self.gui_textures.bytes()),
			mb(kept_textures),
			mb(kept_buffers),
			mb(preparations),
			mb(shadows),
			mb(self.assets.memory_cache_bytes() as u64),
			kinds.join("; "),
		)
	}

	/// Keeps this process within both the adapter's measured free GPU memory ([`gpu::Gpu::free_memory`],
	/// every program counted) and this process's budget ([`gpu::Gpu::vram`]): in every mode, when
	/// adapter-wide free memory drops below [`crate::budget::GPU_HEADROOM_PERCENT`] (10 %) or process
	/// usage passes 85 % of its budget (down to 70 %), what renders keep for later goes — unheld targets
	/// and buffers, preparations, shadow maps, posed skins, then least recently used GUI images,
	/// textures, meshes and sky maps. Only idle caches are released: no draw waits and no picture
	/// changes. Returns this process's budget reading before relief, if available.
	pub fn fit_vram(&self) -> Option<gpu::Vram> {
		self.fit_vram_with(self.gpu.vram(), self.gpu.free_memory())
	}

	#[doc(hidden)]
	pub fn fit_vram_with(&self, vram: Option<gpu::Vram>, free: Option<crate::budget::GpuFree>) -> Option<gpu::Vram> {
		let adapter_short = free.map_or(0, |free| {
			let headroom = free.total / 100 * crate::budget::GPU_HEADROOM_PERCENT;
			headroom.saturating_sub(free.free)
		});
		let budget_short = vram.map_or(0, |vram| if vram.usage > vram.budget / 100 * 85 { vram.usage.saturating_sub(vram.budget / 100 * 70) } else { 0 });
		let goal = adapter_short.max(budget_short);
		if goal > 0 {
			let freed = self.relieve(goal);
			if adapter_short >= budget_short
				&& let Some(free) = free
			{
				let headroom = free.total / 100 * crate::budget::GPU_HEADROOM_PERCENT;
				eprintln!("r-object: {} MB of the GPU free, under the {} MB headroom: let go of {} MB kept for later renders", free.free >> 20, headroom >> 20, freed >> 20);
			} else if let Some(vram) = vram {
				eprintln!("r-object: GPU memory {} MB in use of a {} MB budget: let go of {} MB kept for later renders", vram.usage >> 20, vram.budget >> 20, freed >> 20);
			}
		}
		vram
	}

	/// Lets go of what renders keep for later ones until `goal` bytes are freed, while renders draw (none
	/// of it is in use): the targets and buffers kept between renders, preparations, shadow maps and posed
	/// skins, then the least recently used GUI images, textures, meshes and sky maps no render holds. For
	/// the GPU's budget ([`Renderer::fit_vram`]) and the machine's memory (a job queued for memory,
	/// [`crate::budget::admit`], or a service short of it): each byte kept on the GPU commits one of system
	/// memory too. Returns the bytes freed. The scratch targets a draw holds stay (`Reuse::release_unheld`):
	/// taken from the pool, the next draw of their size made a second set beside them, and beside a game
	/// the relief each second did so to every clip's frames.
	pub fn relieve(&self, goal: u64) -> u64 {
		let mut freed = self.reuse.release_unheld() + self.preparations.clear() + self.shadows.clear() + self.skins.release_posed();
		let caches: [&dyn Fn(u64) -> u64; 5] = [
			&|cut| self.gui_textures.shrink_to(self.gui_textures.idle_bytes().saturating_sub(cut)),
			&|cut| self.textures.shrink_to(self.textures.idle_bytes().saturating_sub(cut)),
			&|cut| self.meshes.shrink_to(self.meshes.idle_bytes().saturating_sub(cut)),
			&|cut| self.environments.shrink_to(self.environments.idle_bytes().saturating_sub(cut)),
			&|cut| self.skies.shrink_to(self.skies.idle_bytes().saturating_sub(cut)),
		];
		for shrink in caches {
			if freed >= goal {
				break;
			}
			freed += shrink(goal - freed);
		}
		self.materials.lock().retain(|_, material| material.strong_count() > 0);
		// the dropped resources' memory goes back once the GPU is done with them
		let _ = self.gpu.poll(wgpu::PollType::Poll);
		freed
	}

	/// For a draw short of GPU memory beside others ([`crate::budget::GpuGate`]): the targets and buffers
	/// kept from earlier draws that none draws into now, made again in a moment when needed. Textures and
	/// meshes stay (read again from disk, a map's took seconds), as do the scratch targets draws use now
	/// (taken from the pool, the next draw of their size would make a second set). Returns their bytes.
	pub fn release_unheld_targets(&self) -> u64 {
		let freed = self.reuse.release_unheld();
		let _ = self.gpu.poll(wgpu::PollType::Poll);
		freed
	}

	/// The targets `views` draw into ([`crate::budget::GpuGate`]): a set per size drawn (views of one size
	/// draw one after another into the same targets, each view's given back once it is submitted), whether
	/// one is kept, and its GPU memory. Measured after one view on a fresh service (2026-11-02, `/health`'s
	/// kinds, 4x MSAA): a unit at 1024², 1920 x 1080, 3840 x 2160 and 3840 x 2160 supersampled twice 189,
	/// 290, 828 and 2442 MB, a large place at 1080p 354 MB (a larger sun atlas and a light's cube). That is
	/// per pixel drawn the colour and depth at its samples and two colour and a depth target at one, per
	/// pixel shown 24 bytes (the image, its bloom), and shadow maps and a quarter-size pass, under 192 MB
	/// (that place's: a 4096 x 1280 sun atlas, a 1280² light's map, a 512² cube of 48 layers): this gave
	/// 284, 374, 920 and 2534 MB for them, over each. 192 MB more since the sun's last map had 2,560 texels a side (2,048 now), worked out and
	/// not measured: the atlas (up to 4352 x 2048), the rows and the depth passes take up to 114 MB more than with 1,280, and up to
	/// 183 where the GPU culls the casters, whose depth passes are layers of one texture and whose rows lie side by side. (That was with 16 bytes
	/// a texel in the atlas and the rows; they have 8 now, and the room is left as it was.)
	pub fn target_sets(&self, views: &[ViewRequest]) -> Vec<crate::budget::TargetSet> {
		let (hdr, depth) = (pipelines::HDR_FORMAT.block_copy_size(None).unwrap_or(8) as u64, 4u64);
		let mut sets: Vec<crate::budget::TargetSet> = Vec::new();
		for view in views {
			let supersample = view.supersample.clamp(1, 4);
			let samples = view_samples(view, self.two_samples);
			let (width, height) = (view.width.max(1), view.height.max(1));
			let key = (width * supersample, height * supersample, samples);
			let (drawn, shown) = (key.0 as u64 * key.1 as u64, width as u64 * height as u64);
			// (what the scene hides of a flat background is a colour target more)
			let share = if view.flat_background().is_some() { hdr } else { 0 };
			let bytes = (384u64 << 20) + drawn * ((hdr + depth) * samples as u64 + 2 * hdr + depth + share) + shown * 24;
			if let Some(set) = sets.iter_mut().find(|set| set.key == key) {
				set.bytes = set.bytes.max(bytes);
				continue;
			}
			let kept = self.reuse.holds_scratch(key.0, key.1, pipelines::HDR_FORMAT, samples);
			sets.push(crate::budget::TargetSet { key, bytes, kept });
		}
		sets
	}

	/// Makes the sky's maps for `scene`'s Lighting before its render needs them, for
	/// [`Renderer::render_with`]: a clip's frames whose Lighting changes have theirs made on every core
	/// ahead of the draws (held here, whatever the cache lets go of meanwhile).
	pub fn prepare_environment(&self, scene: &Scene) -> PreparedSky {
		self.prepare_environment_sharing(scene, &PartsKey::default())
	}

	/// [`Renderer::prepare_environment`] for a clip's frames whose parts are all the same (a playback that
	/// changes nothing): their preparation key made by the first, shared by the rest (a map's
	/// 3,710 parts encoded 1.5 MB a frame, 12 % of a busy service's samples under eight clips). With a
	/// terrain's water or grass in it, which move by themselves, each frame has its own.
	pub fn prepare_environment_sharing(&self, scene: &Scene, parts: &PartsKey) -> PreparedSky {
		let env_start = Instant::now();
		let mut missing = Vec::new();
		let mut untrusted_hashes = 0usize;
		let maps = self.environment(scene, &mut missing, &mut untrusted_hashes);
		// the key its preparation is found by, made here too, off the thread that draws (a map clip's
		// 3,710 parts encode 1.5 MB, 0.6-0.8 ms of each frame): unless the render draws a copy of the
		// scene instead (submit_views)
		let own = || scene_key(scene).map(|key| self.shared_key(key));
		let key = if scene.environment.viewport.is_some() && scene.has_more_than_parts() {
			None
		} else if crate::scene::terrain::moving(scene) {
			own()
		} else {
			parts.0.get_or_init(own).clone()
		};
		let env_ms = env_start.elapsed().as_secs_f64() * 1000.0;
		let particle_start = Instant::now();
		let particles = particles::simulate_all(scene);
		let particle_sim_ms = particle_start.elapsed().as_secs_f64() * 1000.0;
		PreparedSky { maps, missing, key, particles: Some(particles), untrusted_hashes, env_ms, particle_sim_ms }
	}

	/// `key`, or an equal one an earlier frame made still holds: a clip's frames of an unchanging
	/// scene share one (each made ahead holding its own, a map's 1.5 MB, added 100 MB to its
	/// clip's peak).
	fn shared_key(&self, key: Arc<prepared::SceneKey>) -> Arc<prepared::SceneKey> {
		let mut recent = self.recent_keys.lock();
		recent.retain(|known| known.strong_count() > 0);
		if let Some(known) = recent.iter().filter_map(std::sync::Weak::upgrade).find(|known| known.same(&key)) {
			return known;
		}
		recent.push(Arc::downgrade(&key));
		if recent.len() > 8 {
			recent.remove(0);
		}
		key
	}

	/// [`Renderer::render`] with the sky's maps made ahead for the scene's Lighting.
	pub fn render_with(&self, scene: &Scene, views: &[ViewRequest], sky: PreparedSky) -> Result<(Vec<ViewImage>, RenderStats)> {
		self.render_views(scene, views, Some(sky))
	}

	/// Submits views without waiting for their readbacks, for a bounded video pipeline.
	pub fn submit_with(&self, scene: &Scene, views: &[ViewRequest], sky: PreparedSky) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		self.submit_views(scene, views, Some(sky), None, None, None, None)
	}

	/// A video frame: [`Renderer::submit_with`] (or, with `readback`, MP4's compact NV12, retaining
	/// lossless RGBA only for contact-sheet moments or overlays), drawing its GUIs
	/// with `guis` (resolved and uploaded before it is admitted: [`Renderer::resolve_frame_guis`]); a GUI
	/// they miss is found as any render finds it. Admitted within the GPU's free memory by `gate`
	/// ([`crate::budget::GpuGate`]): the frames of several clips record side by side into the same
	/// targets (reuse::Lease::scratch), the first of a size reserving them for the rest.
	///
	/// `kept` is what the clip keeps between frames: its occlusion and its residency's (`keep`: the next
	/// frame's camera is this one's).
	#[allow(clippy::too_many_arguments)]
	#[doc(hidden)]
	pub fn submit_frame(
		&self,
		scene: &Scene,
		views: &[ViewRequest],
		sky: PreparedSky,
		readback: Option<VideoReadback>,
		guis: (guis::GuiTextures, HashMap<guis::GuiKey, String>),
		gate: Option<&crate::budget::GpuGate>,
		kept: Option<(&ClipKept, bool)>,
	) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		self.submit_views(scene, views, Some(sky), readback, Some(guis), gate, kept)
	}

	/// Sizes and hit counts of the resource caches.
	pub fn cache_stats(&self) -> serde_json::Value {
		use std::sync::atomic::Ordering;
		let (reused_textures, reused_texture_bytes, reused_buffers, reused_buffer_bytes) = self.reuse.stats();
		let (prepared_entries, prepared_bytes) = self.preparations.stats();
		let (prepared_parts, prepared_part_bytes, prepared_grids, prepared_grid_bytes) = self.preparations.part_stats();
		let (shadow_entries, shadow_bytes) = self.shadows.stats();
		let counters = self.gpu.device.get_internal_counters();
		let hal = &counters.hal;
		let wgpu_counters = serde_json::json!({"buffers": hal.buffers.read(), "textures": hal.textures.read(), "views": hal.texture_views.read(), "bindGroups": hal.bind_groups.read(), "encoders": hal.command_encoders.read(), "bufferMemory": hal.buffer_memory.read(), "textureMemory": hal.texture_memory.read(), "allocations": hal.memory_allocations.read()});
		serde_json::json!({
			"meshes": {"entries": self.meshes.len(), "bytes": self.meshes.bytes(), "hits": self.meshes.hits.load(Ordering::Relaxed), "misses": self.meshes.misses.load(Ordering::Relaxed)},
			"textures": {"entries": self.textures.len(), "bytes": self.textures.bytes(), "hits": self.textures.hits.load(Ordering::Relaxed), "misses": self.textures.misses.load(Ordering::Relaxed)},
			"environments": {"entries": self.environments.len(), "bytes": self.environments.bytes()},
			"skies": {"entries": self.skies.len(), "bytes": self.skies.bytes()},
			"guis": {"entries": self.gui_textures.len(), "bytes": self.gui_textures.bytes(), "hits": self.gui_textures.hits.load(Ordering::Relaxed), "misses": self.gui_textures.misses.load(Ordering::Relaxed)},
			"materials": self.materials.lock().len(),
			"skins": self.skins.stats(),
			"prepared": {"entries": prepared_entries, "bytes": prepared_bytes, "parts": prepared_parts, "partBytes": prepared_part_bytes, "grids": prepared_grids, "gridBytes": prepared_grid_bytes},
			"shadows": {"entries": shadow_entries, "bytes": shadow_bytes},
			"reused": {"textures": reused_textures, "texture_bytes": reused_texture_bytes, "buffers": reused_buffers, "buffer_bytes": reused_buffer_bytes, "kinds": self.reuse.kinds().into_iter().take(16).map(|(kind, count, bytes)| serde_json::json!([kind, count, bytes >> 20])).collect::<Vec<_>>()},
			"vram": self.gpu.vram(),
			"assets": {"memoryBytes": self.assets.memory_cache_bytes()},
			"wgpu": wgpu_counters,
		})
	}

	/// Renders every view of a scene.
	pub fn render(&self, scene: &Scene, views: &[ViewRequest]) -> Result<(Vec<ViewImage>, RenderStats)> {
		self.render_gated(scene, views, None)
	}

	/// Whether a frame draws its views on the GPU-driven path, which fills a kept view's indirect draw caches: the device
	/// supports it (a software adapter such as a CI runner's WARP does not), `R_OBJECT_GPU_DRIVEN` allows it, and the bindless
	/// tables and their layout were made.
	#[doc(hidden)]
	pub fn draws_gpu_driven(&self) -> bool {
		!self.mobile_fast
			&& self.gpu.supports_gpu_driven()
			&& indirect::gpu_driven_enabled()
			&& self.bindless.is_some()
			&& self.cutout_bindless.is_some()
			&& self.pipelines.bindless_material_layout().is_some()
	}

	/// [`Renderer::render`] for a frame of a view drawn frame after frame (a live scene's: [`crate::scene::live::Live`]),
	/// starting from what `kept` keeps of the frame before: the parts prepared then that did not change, the
	/// occlusion where its depths and normals held, the material maps' levels while the camera holds, and the
	/// shadow maps whose casters and projection held. The same picture as [`Renderer::render`] draws.
	pub fn render_kept(&self, scene: &Scene, views: &[ViewRequest], kept: &ClipKept) -> Result<(Vec<ViewImage>, RenderStats)> {
		let (pending, mut stats) = self.submit_kept(scene, views, kept)?;
		let images = pending.into_iter().map(|view| view.finish(&mut stats)).collect::<Result<Vec<_>>>()?;
		if stats.room_refused > 0 {
			self.make_room();
		}
		Ok((images, stats))
	}

	/// Submit the same view as `render_kept`, returning the readback for another thread.
	/// The returned stats cover submission. The reader waits for this frame and applies any
	/// highlights and overlays before returning its pixels.
	pub fn capture_kept(&self, scene: &Scene, view: ViewRequest, kept: &ClipKept) -> Result<(impl FnOnce() -> Result<ViewImage> + Send + use<>, RenderStats)> {
		let (mut pending, stats) = self.submit_kept(scene, &[view], kept)?;
		let view = pending.pop().context("capture drew no view")?;
		Ok((view.into_reader(stats.room_refused > 0), stats))
	}

	fn gui_stream(&self) -> Option<&streaming::Loads> {
		static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
		self.stream.as_deref().filter(|_| *ENABLED.get_or_init(|| std::env::var("R_OBJECT_STREAM_GUIS").as_deref() != Ok("0")))
	}

	fn submit_kept(&self, scene: &Scene, views: &[ViewRequest], kept: &ClipKept) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		// (its GUIs on a thread of their own while the scene is prepared, a frame's longest wait (r-interface drawing an animated
		// GUI) beside its preparation: where no view's camera is placed by the scene's bounds, which the preparation finds,
		// and the scene is drawn as it is)
		let ahead = !Self::draws_apart(scene) && views.iter().all(|view| view.layers_alone() || matches!(view.camera, camera::CameraSpec::CFrame { .. } | camera::CameraSpec::LookAt { .. }));
		if ahead && self.gui_stream().is_none() { self.submit_views_guis_ahead(scene, views, kept) } else { self.submit_views(scene, views, None, None, None, None, Some((kept, true))) }
	}

	/// Starts planning and resolving `scene`'s GUIs for `views` on the dedicated GUI-ahead thread so they overlap
	/// host work before [`Renderer::render_kept_with_guis`]. Returns `None` when the views require scene bounds or
	/// the scene draws apart (in which case [`Renderer::render_kept_with_guis`] resolves them as [`Renderer::render_kept`] does).
	pub fn kick_world_guis(self: &Arc<Self>, scene: &Scene, views: &[ViewRequest]) -> Option<PendingWorldGuis> {
		let ahead = !Self::draws_apart(scene) && views.iter().all(|view| view.layers_alone() || matches!(view.camera, camera::CameraSpec::CFrame { .. } | camera::CameraSpec::LookAt { .. }));
		if !ahead {
			return None;
		}
		// Only `guis`, `play` and `folder` are read by `guis_ahead` (never `parts`, `particles`, `beams`, etc.).
		let gui_scene = Scene {
			guis: scene.guis.clone(),
			play: scene.play,
			folder: scene.folder.clone(),
			..Scene::default()
		};
		let views = views.to_vec();
		let renderer = Arc::clone(self);
		let (send, found) = std::sync::mpsc::sync_channel(1);
		let run = move || {
			let _ = send.send(renderer.guis_ahead(&gui_scene, &views));
		};
		spawn_gui_work(run).ok()?;
		Some(PendingWorldGuis { found })
	}

	/// [`Renderer::render_kept`], taking GUIs already started by [`Renderer::kick_world_guis`] when `Some`
	/// (and falling back to [`Renderer::render_kept`] when `None`). Produces the same picture as
	/// [`Renderer::render_kept`].
	pub fn render_kept_with_guis(&self, scene: &Scene, views: &[ViewRequest], kept: &ClipKept, guis: Option<PendingWorldGuis>) -> Result<(Vec<ViewImage>, RenderStats)> {
		let Some(PendingWorldGuis { found }) = guis else {
			return self.render_kept(scene, views, kept);
		};
		let ahead = self.prepare_views(scene, views, None, None, Some(kept));
		let waiting = Instant::now();
		let Ok(guis) = found.recv() else {
			anyhow::bail!("the GUIs ahead ended without their textures");
		};
		let (pending, mut stats) = self.finish_guis_ahead(ahead, scene, views, kept, Some(guis), waiting.elapsed())?;
		let images = pending.into_iter().map(|view| view.finish(&mut stats)).collect::<Result<Vec<_>>>()?;
		if stats.room_refused > 0 {
			self.make_room();
		}
		Ok((images, stats))
	}

	/// [`Renderer::submit_views`] of a kept frame, its GUIs planned and resolved on a thread of their own while its scene is
	/// prepared ([`AheadGuis`]): the same plans and the same call for the same draws as finish_views makes them.
	fn submit_views_guis_ahead(&self, scene: &Scene, views: &[ViewRequest], kept: &ClipKept) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		// (an in-process r-interface's frames, drawn one after another in memory: on the thread kept for them, not one started for
		// each frame)
		if let Some(pool) = guis_ahead_pool() {
			return pool.in_place_scope(|scope| {
				let (send, found) = std::sync::mpsc::sync_channel(1);
				scope.spawn(move |_| {
					let _ = send.send(self.guis_ahead(scene, views));
				});
				let ahead = self.prepare_views(scene, views, None, None, Some(kept));
				let waiting = Instant::now();
				// (none when its job panicked: the scope's end raises the panic)
				let Ok(guis) = found.recv() else { anyhow::bail!("the GUIs ahead ended without their textures") };
				self.finish_guis_ahead(ahead, scene, views, kept, Some(guis), waiting.elapsed())
			});
		}
		std::thread::scope(|scope| {
			let found = std::thread::Builder::new().name("r-object-guis-ahead".into()).spawn_scoped(scope, || self.guis_ahead(scene, views));
			let ahead = self.prepare_views(scene, views, None, None, Some(kept));
			let waiting = Instant::now();
			let guis = match found {
				Ok(found) => Some(found.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))),
				// (no thread: finish_views finds them)
				Err(_) => None,
			};
			self.finish_guis_ahead(ahead, scene, views, kept, guis, waiting.elapsed())
		})
	}

	/// The end of [`Renderer::submit_views_guis_ahead`]: the frame prepared (`ahead`) finished with the GUIs found beside
	/// it, `waited` for after its preparation.
	fn finish_guis_ahead(&self, ahead: Result<FrameAhead<'_>>, scene: &Scene, views: &[ViewRequest], kept: &ClipKept, guis: Option<AheadGuis>, waited: std::time::Duration) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		if let Some(guis) = guis.as_ref().filter(|_| std::env::var_os("R_OBJECT_PROFILE").is_some()) {
			eprintln!("profile: GUIs ahead {:.2} ms on their thread, {:.2} ms waited for", guis.took.as_secs_f64() * 1000.0, waited.as_secs_f64() * 1000.0);
		}
		let (pending, mut stats) = self.finish_views(ahead?, scene, views, None, None, Some((kept, true)), &mut || {}, guis)?;
		stats.gui_ms += waited.as_secs_f64() * 1000.0;
		Ok((pending, stats))
	}

	/// The GUIs [`Renderer::finish_views`] plans and resolves first, for views placed without the scene's bounds
	/// ([`AheadGuis`])
	fn guis_ahead(&self, scene: &Scene, views: &[ViewRequest]) -> AheadGuis {
		let started = Instant::now();
		let plans: Vec<(Vec<guis::GuiDraw>, Vec<crate::scene::guis::SkippedGui>)> =
			views.iter().filter(|view| !view.layers_alone()).map(|view| guis::plan_with_skips(scene, &view.camera.place(None, view.width.max(1), view.height.max(1)), view)).collect();
		let draws: Vec<&guis::GuiDraw> = plans.iter().flat_map(|(draws, _)| draws).collect();
		let resolved = (!draws.is_empty()).then(|| {
			let (mut warnings, mut failures) = (Vec::new(), HashMap::new());
			let textures = self.gui_textures_reported(scene, &draws, &mut warnings, &mut failures);
			(textures, warnings, failures)
		});
		AheadGuis { plans, resolved, took: started.elapsed() }
	}

	/// [`Renderer::render`], admitted within the GPU's free memory by `gate` from its start until its views
	/// are submitted ([`crate::budget::GpuGate`]); their readbacks wait outside. Where the adapter takes
	/// only so many draws at once, until they are read back
	/// ([`crate::budget::GpuGate::holds_through_readback`]).
	pub fn render_gated(&self, scene: &Scene, views: &[ViewRequest], gate: Option<&crate::budget::GpuGate>) -> Result<(Vec<ViewImage>, RenderStats)> {
		self.render_read(scene, views, gate, |pending, stats| pending.into_iter().map(|view| view.finish(stats)).collect())
	}

	/// [`Renderer::render_gated`], its submitted views read back by `read`.
	#[doc(hidden)]
	pub fn render_read<'a>(
		&'a self,
		scene: &Scene,
		views: &[ViewRequest],
		gate: Option<&crate::budget::GpuGate>,
		read: impl FnOnce(Vec<PendingView<'a>>, &mut RenderStats) -> Result<Vec<ViewImage>>,
	) -> Result<(Vec<ViewImage>, RenderStats)> {
		// a draw that keeps its place through its readback is admitted here, not as its views are submitted
		// within the GPU's free memory, until its views are submitted (what they took shows in its use then)
		let relieve = |_| self.release_unheld_targets();
		let held = match gate {
			Some(gate) if gate.holds_through_readback() => Some(gate.admit(&self.target_sets(views), &|| self.gpu.free_memory(), &relieve)?),
			_ => None,
		};
		let (pending, mut stats) = self.submit_views(scene, views, None, None, None, gate.filter(|_| held.is_none()), None)?;
		if let Some(held) = &held {
			stats.gpu_wait_ms = held.waited.as_secs_f64() * 1000.0;
		}
		let images = read(pending, &mut stats)?;
		drop(held);
		Ok((images, stats))
	}

	fn render_views(&self, scene: &Scene, views: &[ViewRequest], sky: Option<PreparedSky>) -> Result<(Vec<ViewImage>, RenderStats)> {
		let (pending, mut stats) = self.submit_views(scene, views, sky, None, None, None, None)?;
		let images = pending.into_iter().map(|view| view.finish(&mut stats)).collect::<Result<Vec<_>>>()?;
		Ok((images, stats))
	}

	#[doc(hidden)]
	pub fn render_viewport(&self, scene: &Scene, view: &ViewRequest, clip: Option<&ClipKept>) -> Result<(Vec<ViewImage>, RenderStats)> {
		let (pending, mut stats) = self.submit_views(scene, std::slice::from_ref(view), None, None, None, None, clip.map(|clip| (clip, false)))?;
		let images = pending.into_iter().map(|view| view.finish(&mut stats)).collect::<Result<Vec<_>>>()?;
		Ok((images, stats))
	}

	#[allow(clippy::too_many_arguments)]
	#[doc(hidden)]
	pub fn submit_views(
		&self,
		scene: &Scene,
		views: &[ViewRequest],
		sky: Option<PreparedSky>,
		video: Option<VideoReadback>,
		guis: Option<(guis::GuiTextures, HashMap<guis::GuiKey, String>)>,
		gate: Option<&crate::budget::GpuGate>,
		kept: Option<(&ClipKept, bool)>,
	) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		if !self.gpu.draws() {
			anyhow::bail!("nothing can be drawn by a run that only counts (Gpu::counting)");
		}
		// a ViewportFrame draws its parts alone: no local lights, Highlights, GUIs, particles, beams,
		// trails, adornments, visible attachments or constraints (notes/render.md "ViewportFrames"; Scene::in_viewport_frame
		// leaves them out once, a scene given its lighting otherwise is copied without them here)
		let parts_only;
		let scene = if scene.environment.viewport.is_some() && scene.has_more_than_parts() {
			let mut copy = scene.clone();
			copy.keep_parts_only();
			parts_only = copy;
			&parts_only
		} else {
			scene
		};
		let ahead = self.prepare_views(scene, views, sky, gate, kept.map(|(kept, _)| kept))?;
		self.finish_views(ahead, scene, views, video, guis, kept, &mut || {}, None)
	}

	/// A clip frame's preparation made apart from its drawing ([`Renderer::finish_frame`]): the next frame's while
	/// this one's commands are recorded (video::run). Not for a ViewportFrame's scene, which [`Renderer::submit_views`]
	/// draws a copy of.
	#[doc(hidden)]
	pub fn prepare_frame(&self, scene: &Scene, views: &[ViewRequest], sky: PreparedSky, kept: &ClipKept) -> Result<FrameAhead<'_>> {
		debug_assert!(!Self::draws_apart(scene), "a ViewportFrame's scene is prepared through submit_views");
		self.prepare_views(scene, views, Some(sky), None, Some(kept))
	}

	/// Whether a scene's views draw a copy of it ([`Renderer::submit_views`]): a ViewportFrame's with more than parts.
	#[doc(hidden)]
	pub fn draws_apart(scene: &Scene) -> bool {
		scene.environment.viewport.is_some() && scene.has_more_than_parts()
	}

	/// The frame [`Renderer::prepare_frame`] prepared, drawn as [`Renderer::submit_frame`] draws it: `before_draw` is
	/// called once its views' maps are read (render::residency), before its commands are recorded.
	#[allow(clippy::too_many_arguments)]
	#[doc(hidden)]
	pub fn finish_frame(
		&self,
		ahead: FrameAhead<'_>,
		scene: &Scene,
		views: &[ViewRequest],
		readback: Option<VideoReadback>,
		guis: (guis::GuiTextures, HashMap<guis::GuiKey, String>),
		kept: (&ClipKept, bool),
		before_draw: &mut dyn FnMut(),
	) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		self.finish_views(ahead, scene, views, readback, Some(guis), Some(kept), before_draw, None)
	}

	/// What [`Renderer::submit_views`] does before the GUIs and the views: the GPU's admission, the lease and the
	/// scene's preparation.
	#[doc(hidden)]
	pub fn prepare_views(&self, scene: &Scene, views: &[ViewRequest], sky: Option<PreparedSky>, gate: Option<&crate::budget::GpuGate>, kept: Option<&ClipKept>) -> Result<FrameAhead<'_>> {
		// The shared test device draws many unrelated sizes in quick succession. Keep the targets
		// between pictures of a row, but drop the idle set before a view that cannot draw into it.
		if self.gpu.shared_by_tests.load(std::sync::atomic::Ordering::Relaxed) && self.reuse.stats().1 > self.reuse.kept_bytes && !self.target_sets(views).iter().any(|set| set.kept) {
			self.release_unheld_targets();
		}
		// within the GPU's free memory, until its views are submitted (what they took shows in its use then)
		let relieve = |_| self.release_unheld_targets();
		let admission = gate.map(|gate| gate.admit(&self.target_sets(views), &|| self.gpu.free_memory(), &relieve)).transpose()?;
		let mut stats = RenderStats { parts: scene.parts.len(), gpu_wait_ms: admission.as_ref().map_or(0.0, |admission| admission.waited.as_secs_f64() * 1000.0), ..Default::default() };
		let start = Instant::now();
		// what the render draws with, given back when it returns (after its submissions)
		let lease = self.reuse.lease(&self.gpu);
		let skins_before = self.skins.totals();
		// a clip frame under a view its residency has seen: the views decide its maps' levels
		// (residency::ClipResidency), no estimate here
		let defer_maps = kept.is_some_and(|clip| clip.residency.has_seen());
		let prepared = self.prepare(scene, &mut stats, &lease, sky, views, defer_maps, kept)?;
		stats.prepare_ms = start.elapsed().as_secs_f64() * 1000.0;
		let skins = self.skins.totals();
		stats.skinned = (skins[0] - skins_before[0]) as usize;
		stats.skin_ms = (skins[1] - skins_before[1]) as f64 / 1e6;
		stats.skin_upload_ms = (skins[2] - skins_before[2]) as f64 / 1e6;
		stats.skin_upload_bytes = skins[3] - skins_before[3];
		stats.draws = prepared.draws.len();
		stats.triangles = prepared.draws.iter().map(|draw| (draw.indices.len() / 3) as u64).sum();
		Ok(FrameAhead { admission, lease, prepared, stats })
	}

	/// What [`Renderer::submit_views`] does after [`Renderer::prepare_views`]: the GUIs, the maps' levels, the views'
	/// commands and their submission. `before_draw`: as [`Renderer::finish_frame`]. GUIs planned and resolved ahead
	/// (`found`, none given in `guis`) are taken in place of its own.
	#[allow(clippy::too_many_arguments)]
	fn finish_views(
		&self,
		ahead: FrameAhead<'_>,
		scene: &Scene,
		views: &[ViewRequest],
		video: Option<VideoReadback>,
		guis: Option<(guis::GuiTextures, HashMap<guis::GuiKey, String>)>,
		kept: Option<(&ClipKept, bool)>,
		before_draw: &mut dyn FnMut(),
		found: Option<AheadGuis>,
	) -> Result<(Vec<PendingView<'_>>, RenderStats)> {
		debug_assert!(found.is_none() || guis.is_none(), "GUIs found ahead and given");
		let (mut found_plans, mut found_resolved) = match found {
			Some(AheadGuis { plans, resolved, .. }) => (Some(plans.into_iter()), resolved),
			None => (None, None),
		};
		let FrameAhead { admission, lease: _lease, mut prepared, mut stats } = ahead;
		let ao = kept.map(|(kept, keep)| ao::HistoryUse { history: &kept.ao, keep });
		// a frame of one view keeps its shadow maps (kept_shadows); of more, none
		let kept_shadows = kept.map(|(kept, _)| kept).filter(|kept| {
			let one = views.len() == 1;
			if !one {
				kept.shadows.forget();
				kept.view_draws.lock().forget();
			}
			one
		});
		let residency = kept.map(|(kept, keep)| (&kept.residency, keep));
		let mut before_draw = Some(before_draw);
		// every view's GUIs first: one batch of textures for all of them
		let gui_start = Instant::now();
		for skip in &scene.skipped_guis {
			stats.gui_report.record_skipped(skip.path.clone(), skip.reason.clone());
		}
		let mut gui_plans: Vec<Vec<guis::GuiDraw>> = Vec::with_capacity(views.len());
		// views of their layers alone (ViewRequest::layers_only) draw no GUI and bind no material
		let layers_alone = !views.is_empty() && views.iter().all(ViewRequest::layers_alone);
		for view in views {
			if view.layers_alone() {
				gui_plans.push(Vec::new());
				continue;
			}
			let (draws, skips) = match found_plans.as_mut().map(|plans| plans.next().expect("a plan found ahead for each view drawing GUIs")) {
				Some(plan) => plan,
				None => guis::plan_with_skips(scene, &view.camera.place(prepared.bounds, view.width.max(1), view.height.max(1)), view),
			};
			for skip in skips {
				stats.gui_report.record_skipped(skip.path, skip.reason);
			}
			gui_plans.push(draws);
		}
		// Window views use the same current plan, including cameras placed from
		// prepared bounds. Only complete renders join the GUI worker.
		if let (Some(loads), Some((clip, true))) = (self.gui_stream(), kept) {
			found_resolved = Some(clip.window_guis.lock().resolve(self, scene, &mut gui_plans, loads, Instant::now()));
		}
		let gui_draws: Vec<&guis::GuiDraw> = gui_plans.iter().flatten().collect();
		if !gui_draws.is_empty() {
			let mut untrusted_gui = std::collections::HashSet::new();
			for draw in &gui_draws {
				draw.untrusted_paths(&mut untrusted_gui);
			}
			stats.untrusted_stamp_hashes += untrusted_gui.len();
		}
		let (mut ready, mut gui_failures) = guis.unwrap_or_default();
		let gui_textures = if gui_draws.is_empty() {
			HashMap::new()
		} else {
			// What was resolved ahead (a video frame's), plus any missing keys retried at draw time
			// (restoring recovery for GUIs that failed transiently during prefetch while never
			// retrying permanent environment causes like missing/invalid `r-interface` and avoiding duplicate
			// warnings; persistent `r-interface` call failures stay cached in `self.gui_failures`).
			let rest: Vec<&guis::GuiDraw> = gui_draws
				.iter()
				.copied()
				.filter(|draw| {
					draw.keys().any(|key| {
						!ready.contains_key(&key)
							&& !gui_failures.get(&key).is_some_and(|reason| guis::is_unrecoverable_gui_skip(reason))
					})
				})
				.collect();
			if !rest.is_empty() {
				// (resolved ahead: every draw, none given in `guis`)
				let (recovered, retry_warnings, retry_failures) = match found_resolved.take() {
					Some(resolved) => {
						debug_assert_eq!(rest.len(), gui_draws.len(), "GUIs resolved ahead for every draw");
						resolved
					}
					None => {
						let mut retry_warnings = Vec::new();
						let mut retry_failures = HashMap::new();
						let recovered = self.gui_textures_reported(scene, &rest, &mut retry_warnings, &mut retry_failures);
						(recovered, retry_warnings, retry_failures)
					}
				};
				for key in recovered.keys() {
					gui_failures.remove(key);
				}
				ready.extend(recovered);
				gui_failures.extend(retry_failures);
				for warning in retry_warnings {
					if !stats.warnings.contains(&warning) {
						stats.warnings.push(warning);
					}
				}
			}
			ready
		};
		if !gui_draws.is_empty() {
			stats.gui_ms = gui_start.elapsed().as_secs_f64() * 1000.0;
		}
		// the material maps' levels the views sample, read before any of them draws (render::residency):
		// one wait for the GPU for all of them, not one per view
		let groups = if layers_alone {
			residency::ViewGroups::none()
		} else {
			let mut report = residency::Report::default();
			// views under levels of detail draw other triangles than the feedback would: their maps whole; a live
			// view's too (ClipKept::live)
			let whole = views.iter().any(|view| view.lod.is_some() || view.quality.is_some()) || kept.is_some_and(|(kept, _)| kept.whole_maps);
			let degrade = kept.is_some_and(|(kept, _)| kept.room_degrades);
			let groups = if whole
				&& let Some((clip_residency, _)) = residency
			{
				self.view_groups_whole(&prepared, clip_residency, &mut report, degrade)?
			} else {
				let plans: Vec<residency::ViewPlan> = views.iter().map(|view| self.residency_plan(scene, &prepared, view)).collect();
				self.view_groups(&prepared, &plans, &mut report, residency, whole, degrade)?
			};
			(stats.residency_total_ms, stats.residency_ms, stats.residency_reads, stats.residency_read_bytes) = (report.ms, report.feedback_ms, report.read, report.read_bytes);
			stats.missing.append(&mut report.refused);
			groups
		};
		let mut images = Vec::with_capacity(views.len());
		for (index, (view, gui_plan)) in views.iter().zip(&gui_plans).enumerate() {
			// a view's targets go back once it is submitted, and the next view draws into them (the GPU
			// runs the submissions in order): each with a set of its own, a unit's three views at 1024²
			// held three sets, 410 MB, and a group of eight a map's eight
			self.memory_checkpoint("view");
			let view_lease = self.reuse.lease(&self.gpu);
			// the worlds their ViewportFrames show: a window's drawn by this view's camera, a framed one's by
			// its own
			let worlds = self.render_worlds(scene, gui_plan, &gui_textures, view, prepared.bounds, kept.map(|(kept, _)| kept), &mut stats);
			let view_guis = self.gui_geometry(scene, gui_plan, &gui_textures, &worlds, &view_lease);
			for draw in gui_plan {
				let Some(gui) = scene.guis.get(draw.gui) else {
					continue;
				};
				if gui_textures.contains_key(&draw.key) {
					stats.gui_report.record_drawn(gui.path.clone());
				} else {
					let reason = gui_failures.get(&draw.key).cloned().unwrap_or_else(|| "texture unavailable".into());
					stats.gui_report.record_skipped(gui.path.clone(), reason);
				}
			}
			stats.guis += view_guis.draws.len();
			// Roblox's levels of detail from this view's camera, without the parts too far or too small at its graphics
			// quality level: its own copy of the draws while it draws
			let client = view.quality.filter(|_| view.lod.is_none()).map(|level| crate::lod::Lod { quality: level.clamp(1, crate::quality::TOP), cull: true });
			// (an orthographic view is drawn at full detail: which its distances leave out is not documented)
			// (a live clip's one view goes on from its last frame's)
			let view_draws = kept.map(|(kept, _)| kept).filter(|kept| kept.live_gpu && views.len() == 1).map(|kept| &kept.view_draws);
			let lod = view.lod.or(client).map(|lod| (lod, view.camera.place(prepared.bounds, view.width.max(1), view.height.max(1)))).filter(|(_, camera)| camera.pull == 0.0).map(|(lod, camera)| {
				let mirrors = view_quality(view, &scene.environment).water_mirror > 0.0;
				let (geometry, report) = match view_draws {
					Some(kept) => kept.lock().view(scene, &prepared.geometry, &camera, lod, client.is_some(), mirrors),
					None => levels::for_view(scene, &prepared.geometry, &camera, lod, client.is_some(), mirrors),
				};
				if let Some(geometry) = geometry {
					prepared.casters = Some(std::mem::replace(&mut prepared.geometry, Arc::new(geometry)));
				}
				report
			});
			if let (Some(kept), None) = (view_draws, &lod) {
				kept.lock().forget();
			}
			if let Some(before_draw) = before_draw.take() {
				before_draw();
			}
			prepared.view = index;
			let pending = self.render_view(scene, &prepared, view, &view_guis, &groups, &mut stats, (&view_lease, video, ao, kept_shadows));
			if let Some(shared) = prepared.casters.take() {
				let drawn = std::mem::replace(&mut prepared.geometry, shared);
				if let (Some(kept), Ok(drawn)) = (view_draws, Arc::try_unwrap(drawn)) {
					kept.lock().give_back(drawn);
				}
			}
			let pending = match lod {
				Some(report) => pending.map(|pending| pending.with_lod(report)),
				None => pending,
			};
			images.push(pending?);
			drop(view_guis);
			for (_, worlds) in worlds {
				if let Some(window) = worlds.window {
					self.give_back(window.texture);
					if let Some(share) = window.share {
						self.give_back(share);
					}
				}
				for texture in worlds.pictures.into_iter().filter_map(|picture| picture.texture) {
					self.give_back(texture);
				}
			}
			drop(view_lease);
		}
		drop(admission);
		// the driver's compiles of the pipelines these views were the first to draw with, for the next process
		// (render::gpu), and what compiling them left free on this thread back to the system: a clip's frame
		// leaves the cache to its clip's end (Renderer::save_clip_pipelines), the driver copying its whole
		// cache out each time (45 ms a time on a clip whose first frames each made some)
		let made = match kept {
			Some((clip, _)) => {
				let made = self.gpu.pipelines_made.load(std::sync::atomic::Ordering::Acquire);
				clip.pipelines_seen.swap(made, std::sync::atomic::Ordering::AcqRel) != made
			}
			None => self.gpu.save_pipeline_cache(),
		};
		if made {
			crate::release_thread_memory();
		}
		if std::env::var_os("R_OBJECT_PROFILE").is_some() {
			eprintln!("profile: frame prepare {:.3} ms (reused={}) grid {:.3} ms sun {:.3} ms local {:.3} ms encode {:.3} ms readback {:.3} ms guis {:.3} ms", stats.prepare_ms, stats.geometry_reused, stats.light_grid_ms, stats.sun_shadow_ms, stats.light_shadow_ms, stats.draw_ms, stats.readback_ms, stats.gui_ms);
			eprintln!("profile: residency {:.3} ms (feedback {:.3} ms), {} maps read, {} MB", stats.residency_total_ms, stats.residency_ms, stats.residency_reads, stats.residency_read_bytes >> 20);
		}
		// each failure once, however many views met it: every view loads the sun's and the moon's textures
		// and the clouds for itself, and a render of two views reported a sun that could not load twice
		if stats.missing.len() > 1 {
			let first: Vec<bool> = {
				let mut seen: std::collections::HashSet<&str, foldhash::fast::RandomState> = std::collections::HashSet::with_capacity_and_hasher(stats.missing.len(), Default::default());
				stats.missing.iter().map(|reason| seen.insert(reason.as_str())).collect()
			};
			let mut first = first.into_iter();
			stats.missing.retain(|_| first.next() == Some(true));
		}
		// as prepare_geometry's, for what loads after the parts (effects' textures, GUIs); a live view's frame is drawn
		// without them (ClipKept::live)
		if kept.is_some_and(|(kept, _)| kept.room_degrades) {
			stats.room_refused = stats.missing.iter().filter(|reason| reason.contains(GPU_FULL)).count();
		} else if let Some(full) = stats.missing.iter().find(|reason| reason.contains(GPU_FULL)) {
			return Err(anyhow!("{} parts: {full}", scene.parts.len()));
		}
		Ok((images, stats))
	}

	/// A mesh by its content URI (a local file's by its contents' stamp too, [`content_key`]);
	/// `<uri>#lod=N` draws the file's level N (its lowest when it has
	/// fewer), placed as the full mesh is (MeshPart scale comes from InitialSize): what a
	/// Performance-fidelity copy shows at a distance (notes/cost.md "Levels of detail").
	/// Loads cached mesh occlusion stats for `parts` (used by `hidden_effects`), respecting local
	/// file stamps and offline isolation so occluder meshes are not re-decoded from disk every frame.
	fn load_cost_meshes(&self, parts: &[Arc<Part>]) -> crate::cost::meshes::Meshes {
		let mut stats = HashMap::new();
		for part in parts {
			let Geometry::MeshPart { mesh: uri, .. } = &part.geometry else {
				continue;
			};
			let canonical = crate::cost::meshes::canonical(uri);
			if stats.contains_key(&canonical) {
				continue;
			}
			let loaded = self.cost_mesh(uri, &canonical);
			if let Ok(entry) = loaded {
				stats.insert(canonical, entry.stats.clone());
			}
		}
		crate::cost::meshes::Meshes { stats, missing: Vec::new(), absent: Default::default() }
	}

	#[doc(hidden)]
	pub fn cost_mesh(&self, uri: &str, canonical: &str) -> Result<Arc<CachedCostMesh>> {
		let local_snap = local_snapshot_for(uri);
		let stamped = match &local_snap {
			Some((_, snap)) => snap.stamp.stamp_uri(uri),
			None => canonical.to_owned(),
		};
		if let Some(stream) = self.mesh_stream() {
			return self.cost_meshes.ready(&stamped).unwrap_or_else(|| Err(stream.occluder(self, uri)));
		}
		self.cost_meshes.get_or_load_checked(&stamped, &self.assets, || {
			use resources::{LoadError, LoadOutcome};
			let (fetched, keep) = match &local_snap {
				Some((path, snap)) => {
					run_test_read_hook(path);
					match self.assets.fetch_local_with_snapshot(uri, path, *snap) {
						Ok((fetched, verified)) => (fetched, verified),
						Err(error) => {
							return Err(if snap.still_unchanged(path) { LoadError::Cached(anyhow!("{error}")) } else { LoadError::Uncached(anyhow!("{error}")) });
						}
					}
				}
				None => match self.assets.fetch(uri) {
					Ok(fetched) => (fetched, true),
					Err(error) => return Err(LoadError::Cached(anyhow!("{error}"))),
				},
			};
			let len = fetched.bytes.len() as u64;
			let decoded = match r_object_mesh::decode_mesh(&fetched.bytes) {
				Ok(mesh) => mesh,
				Err(error) => {
					let err = anyhow!("{uri}: {error}");
					return Err(if keep { LoadError::Cached(err) } else { LoadError::Uncached(err) });
				}
			};
			let mesh_stats = Arc::new(crate::cost::meshes::stats_of(&decoded, len));
			let bytes = mesh_stats.occluder.as_ref().map_or(0, |hull| hull.bytes()) as u64 + 256;
			Ok(LoadOutcome { value: CachedCostMesh { stats: mesh_stats, bytes }, keep })
		})
	}

	#[doc(hidden)]
	pub fn load_mesh(&self, uri: &str) -> Result<Arc<GpuMesh>> {
		let (source, variant) = MeshVariant::source(uri)?;
		let local_snap = local_snapshot_for(source);
		let stamped = match &local_snap {
			Some((_, snap)) => snap.stamp.stamp_uri(uri),
			None => content_key(uri),
		};
		let mut fresh_cpu: Option<(geometry::CpuMesh, u32)> = None;
		let cache_key = format!("mesh:{stamped}");
		if let Some(stream) = self.mesh_stream() {
			// (one on disk is read here when the draw's budget allows: drawn in this frame)
			let ready = self.meshes.ready(&cache_key).or_else(|| stream.inline_mesh(self, uri).then(|| self.meshes.ready(&cache_key)).flatten().filter(Result::is_ok));
			return ready.unwrap_or_else(|| Err(stream.mesh(self, uri)));
		}
		let loaded = self.meshes.get_or_load_checked(&cache_key, &self.assets, || {
			use resources::{LoadError, LoadOutcome, StampProof};
			if local_snap.is_none()
				&& let Some(pre) = self.prewarm.take_mesh(&cache_key)
			{
				if let Err(err) = self.gpu_room((std::mem::size_of_val(pre.cpu.vertices.as_slice()) + std::mem::size_of_val(pre.cpu.indices.as_slice())) as u64) {
					return Err(LoadError::Uncached(err));
				}
				let mut uploaded = GpuMesh::upload_prewarmed(&self.gpu, uri, &pre.cpu, pre.hollow, pre.shadow_clusters, pre.decal_faces, pre.vertex_alpha);
				uploaded.proof = StampProof::Remote;
				if self.gpu.supports_gpu_driven() {
					fresh_cpu = Some((pre.cpu, pre.lod0_distinct));
				}
				return Ok(LoadOutcome { value: uploaded, keep: true });
			}
			let (fetched, proof, keep) = match &local_snap {
				Some((path, snap)) => {
					run_test_read_hook(path);
					match self.assets.fetch_local_with_snapshot(source, path, *snap) {
						Ok((fetched, verified)) => (fetched, if verified { StampProof::Proven(stamped.clone()) } else { StampProof::Moved }, verified),
						Err(error) => {
							return Err(if snap.still_unchanged(path) { LoadError::Cached(anyhow!("{error}")) } else { LoadError::Uncached(anyhow!("{error}")) });
						}
					}
				}
				None => match self.assets.fetch(source) {
					Ok(fetched) => (fetched, StampProof::Remote, true),
					Err(error) => return Err(LoadError::Cached(anyhow!("{error}"))),
				},
			};
			let mesh = match r_object_mesh::decode_mesh(&fetched.bytes) {
				Ok(mesh) => mesh,
				Err(error) => {
					let err = anyhow!("{uri}: {error}");
					return Err(if keep { LoadError::Cached(err) } else { LoadError::Uncached(err) });
				}
			};
			let cpu = variant.geometry(mesh);
			if let Err(err) = self.gpu_room(mesh_bytes(&cpu)) {
				return Err(LoadError::or_no_room(err, LoadError::Uncached));
			}
			let mut uploaded = GpuMesh::upload(&self.gpu, uri, &cpu);
			uploaded.proof = proof;
			if self.gpu.supports_gpu_driven() {
				let lod0_pos = lod0_distinct_positions(&cpu);
				fresh_cpu = Some((cpu, lod0_pos));
			}
			Ok(LoadOutcome { value: uploaded, keep })
		})?;
		if let Some((cpu, lod0_pos)) = fresh_cpu {
			self.megabuffer.register(&self.gpu, &loaded, &cpu, lod0_pos);
		}
		Ok(loaded)
	}

	/// A union's mesh, its normals smoothed at `smoothing` degrees (PartOperation.SmoothingAngle).
	#[doc(hidden)]
	pub fn load_union(&self, asset: Option<&str>, data: Option<&Arc<Vec<u8>>>, smoothing: f32) -> Result<Arc<GpuMesh>> {
		let local_snap = match (data, asset) {
			(None, Some(asset)) => local_snapshot_for(asset),
			_ => None,
		};
		let stamped_asset = match (&local_snap, asset) {
			(Some((_, snap)), Some(asset)) => Some(snap.stamp.stamp_uri(asset)),
			(None, Some(asset)) => Some(content_key(asset)),
			_ => None,
		};
		let key = match (data, stamped_asset.as_deref()) {
			(Some(data), _) => smoothed_key(format!("union-data:{:016x}", fnv1a(data)), smoothing),
			(None, Some(stamped)) => smoothed_key(format!("union:{stamped}"), smoothing),
			(None, None) => return Err(anyhow!("union without mesh data or AssetId")),
		};
		if let Some(stream) = self.union_stream() {
			return self.meshes.ready(&key).unwrap_or_else(|| Err(stream.union(self, asset, data, smoothing)));
		}
		let mut fresh_cpu: Option<geometry::CpuMesh> = None;
		let loaded = self.meshes.get_or_load_checked(&key, &self.assets, || {
			use resources::{LoadError, LoadOutcome, StampProof};
			if local_snap.is_none()
				&& let Some(pre) = self.prewarm.take_mesh(&key)
			{
				if let Err(err) = self.gpu_room((std::mem::size_of_val(pre.cpu.vertices.as_slice()) + std::mem::size_of_val(pre.cpu.indices.as_slice())) as u64) {
					return Err(LoadError::Uncached(err));
				}
				let mut uploaded = GpuMesh::upload_prewarmed(&self.gpu, "union", &pre.cpu, pre.hollow, pre.shadow_clusters, pre.decal_faces, pre.vertex_alpha);
				uploaded.proof = StampProof::Remote;
				if self.gpu.supports_gpu_driven() {
					fresh_cpu = Some(pre.cpu);
				}
				return Ok(LoadOutcome { value: uploaded, keep: true });
			}
			let (bytes, proof, keep) = match (data, asset, &local_snap) {
				(Some(data), _, _) => (data.as_ref().clone(), StampProof::Remote, true),
				(None, Some(asset), Some((path, snap))) => {
					run_test_read_hook(path);
					match self.assets.fetch_local_with_snapshot(asset, path, *snap) {
						Ok((fetched, verified)) => {
							let stamped = stamped_asset.clone().unwrap_or_default();
							(fetched.bytes.clone(), if verified { StampProof::Proven(stamped) } else { StampProof::Moved }, verified)
						}
						Err(error) => {
							return Err(if snap.still_unchanged(path) { LoadError::Cached(anyhow!("{error}")) } else { LoadError::Uncached(anyhow!("{error}")) });
						}
					}
				}
				(None, Some(asset), None) => match self.assets.fetch(asset) {
					Ok(fetched) => (fetched.bytes.clone(), StampProof::Remote, true),
					Err(error) => return Err(LoadError::Cached(anyhow!("{error}"))),
				},
				(None, None, _) => unreachable!(),
			};
			let mut mesh = match r_object_mesh::decode_union(&bytes) {
				Ok(mesh) => mesh,
				Err(error) => {
					let err = anyhow!("union: {error}");
					return Err(if keep { LoadError::Cached(err) } else { LoadError::Uncached(err) });
				}
			};
			// (before it is smoothed, which takes the longest and is for nothing without room)
			if let Err(err) = self.gpu_room((mesh.vertex_count() * std::mem::size_of::<geometry::Vertex>() + mesh.indices.len() * 4) as u64) {
				return Err(LoadError::or_no_room(err, LoadError::Uncached));
			}
			smooth_union(&mut mesh, smoothing, &key);
			let cpu = geometry::from_mesh(&mesh);
			let mut uploaded = GpuMesh::upload(&self.gpu, "union", &cpu);
			uploaded.proof = proof;
			if self.gpu.supports_gpu_driven() {
				fresh_cpu = Some(cpu);
			}
			Ok(LoadOutcome { value: uploaded, keep })
		})?;
		if let Some(cpu) = fresh_cpu {
			self.megabuffer.register(&self.gpu, &loaded, &cpu, 0);
		}
		Ok(loaded)
	}

	/// A texture by its URI (a local file's by its contents' stamp too, [`content_key`]): what it is and
	/// its levels' source; one kept on disk goes to the GPU only once asked for (a material map's levels
	/// from the finest a view samples, render::residency; [`Renderer::load_whole`]).
	fn load_texture(&self, uri: &str, usage: TextureUse) -> Result<Arc<GpuTexture>> {
		self.load_texture_in(uri, usage, None)
	}

	/// The average of a material's roughness or metalness map ([`GpuTexture::mean`]); None while it streams in, which `streaming` then says, and
	/// where it can't be had.
	#[doc(hidden)]
	pub fn map_mean(&self, map: &str, stand_ins: Option<&ClipStandIns>, streaming: &mut bool) -> Option<f32> {
		match self.averaged_map(map, stand_ins) {
			Ok(map) => map.mean().filter(|_| map.stand_in.is_none()),
			Err(error) => {
				*streaming |= error.is::<streaming::Pending>();
				None
			}
		}
	}

	/// [`Renderer::load_texture`], reusing offline stand-in textures already decoded during `stand_ins`'s
	/// clip so a texture standing in for another is decoded once per clip rather
	/// than on every part or frame, while keeping the shared texture cache free of offline GPU bytes.
	fn load_texture_in(&self, uri: &str, usage: TextureUse, stand_ins: Option<&ClipStandIns>) -> Result<Arc<GpuTexture>> {
		let composite_snaps = uri.starts_with(composite::KEY_PREFIX).then(|| composite::snapshot_layers(uri));
		let local_snap = if composite_snaps.is_none() {
			local_snapshot_for(uri).map(|(path, snap)| {
				let stamped = snap.stamp.stamp_uri(uri);
				(path, snap, stamped)
			})
		} else {
			None
		};
		let cache_key = match (&composite_snaps, &local_snap) {
			(Some((stamped, _)), _) => stamped.clone(),
			(_, Some((_, _, stamped))) => stamped.clone(),
			_ => content_key(uri),
		};
		let offline_view = self.assets.is_offline_view();
		if offline_view && let Some(stand_ins) = stand_ins {
			// Prefer any promoted shared-cache entry (e.g. an online fetch finished concurrently).
			if let Some(hit) = self.textures.get(&(cache_key.clone(), usage)) {
				return Ok(hit);
			}
			if let Some(hit) = stand_ins.0.lock().get(&(cache_key.clone(), usage)).cloned() {
				return Ok(hit);
			}
		}
		let result = self.textures.get_or_load_checked(&(cache_key.clone(), usage), &self.assets, || self.make_texture_verified(uri, usage, local_snap.as_ref(), composite_snaps.as_ref()));
		if offline_view
			&& let (Ok(texture), Some(stand_ins)) = (&result, stand_ins)
			&& texture.stand_in.is_some()
		{
			stand_ins.0.lock().entry((cache_key, usage)).or_insert_with(|| texture.clone());
		}
		result
	}

	/// [`Renderer::load_texture`] with every level on the GPU (what effects, the sky's bodies and the
	/// like draw with: [`GpuTexture::view`]).
	#[doc(hidden)]
	pub fn load_whole(&self, uri: &str, usage: TextureUse) -> Result<Arc<GpuTexture>> {
		self.load_whole_in(uri, usage, None)
	}

	fn load_whole_in(&self, uri: &str, usage: TextureUse, stand_ins: Option<&ClipStandIns>) -> Result<Arc<GpuTexture>> {
		let texture = self.load_texture_in(uri, usage, stand_ins)?;
		texture.levels_from(&self.gpu, 0, &|bytes| self.gpu_room(bytes)).with_context(|| uri.to_string())?;
		Ok(texture)
	}

	/// A texture pack (SurfaceAppearance / MaterialVariant TexturePack, a built-in material's pack).
	#[doc(hidden)]
	pub fn texture_pack(&self, uri: &str) -> Result<Arc<TexturePack>> {
		let local_snap = local_snapshot_for(uri);
		let stamped = match &local_snap {
			Some((_, snap)) => snap.stamp.stamp_uri(uri),
			None => content_key(uri),
		};
		self.packs.get_or_load_checked(&stamped, &self.assets, || {
			use resources::{LoadError, LoadOutcome, StampProof};
			let (fetched, proof, keep) = match &local_snap {
				Some((path, snap)) => {
					run_test_read_hook(path);
					match self.assets.fetch_local_with_snapshot(uri, path, *snap) {
						Ok((fetched, verified)) => (fetched, if verified { StampProof::Proven(stamped.clone()) } else { StampProof::Moved }, verified),
						Err(error) => {
							return Err(if snap.still_unchanged(path) { LoadError::Cached(anyhow!("{error}")) } else { LoadError::Uncached(anyhow!("{error}")) });
						}
					}
				}
				None => match self.assets.fetch(uri) {
					Ok(fetched) => (fetched, StampProof::Remote, true),
					Err(error) => return Err(LoadError::Cached(anyhow!("{error}"))),
				},
			};
			let mut pack = match texture_pack::parse(&fetched.bytes).with_context(|| format!("{uri}: texture pack")) {
				Ok(pack) => pack,
				Err(err) => return Err(if keep { LoadError::Cached(err) } else { LoadError::Uncached(err) }),
			};
			pack.proof = proof;
			Ok(LoadOutcome { value: pack, keep })
		})
	}

	#[doc(hidden)]
	pub fn material_bind_group(&self, key: &MaterialKey, missing: &mut Vec<String>) -> Arc<MaterialBinding> {
		self.bind_material(key, missing, None, None)
	}

	#[doc(hidden)]
	pub fn bind_material(&self, key: &MaterialKey, missing: &mut Vec<String>, stand_ins: Option<&ClipStandIns>, color: Option<Arc<GpuTexture>>) -> Arc<MaterialBinding> {
		// kept by its files' stamps: the binding of a rewritten image's first version lives on in the
		// geometry prepared with it, and each later preparation that found it by its path kept it alive
		let kept = key.stamped();
		if let Some(material) = self.materials.lock().get(kept.as_ref()).and_then(std::sync::Weak::upgrade) {
			return material;
		}
		if let Some(texture) = &color {
			missing.extend(texture.stand_in.as_deref().map(str::to_string));
		}
		let mut load = |uri: &Option<String>, usage: TextureUse| -> Option<Arc<GpuTexture>> {
			let uri = uri.as_ref()?;
			match self.load_texture_in(uri, usage, stand_ins) {
				Ok(texture) => {
					// one drawn in place of another: drawn, and reported
					missing.extend(texture.stand_in.as_deref().map(str::to_string));
					Some(texture)
				}
				Err(error) => {
					missing.push(format!("{error:#}"));
					None
				}
			}
		};
		let color = color.or_else(|| load(&key.color, TextureUse::Color));
		let maps = [color, load(&key.normal, TextureUse::Normal), load(&key.metalness, TextureUse::Scalar), load(&key.roughness, TextureUse::Scalar), load(&key.emissive, TextureUse::Color)];
		// each map's full size, what the shader picks its mips by, and its residency slot (mesh.wgsl
		// MaterialInfo); a missing map's fallback is 1 x 1, held whole
		let mut info = [0u32; 20];
		for (index, map) in maps.iter().enumerate() {
			let (width, height, id) = map.as_ref().map_or((1.0f32, 1.0f32, 0), |map| (map.width as f32, map.height as f32, map.id));
			info[index * 2] = width.to_bits();
			info[index * 2 + 1] = height.to_bits();
			info[12 + index] = id;
		}
		let info = self.gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("material info"), contents: bytemuck::cast_slice(&info), usage: wgpu::BufferUsages::UNIFORM });
		let sampler = if key.clamped { &self.defaults.clamped_sampler } else { &self.defaults.material_sampler };
		let feedback = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("material residency"),
			layout: &self.pipelines.residency_material_layout,
			entries: &[wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(sampler) }, wgpu::BindGroupEntry { binding: 6, resource: info.as_entire_binding() }],
		});
		// only fully loaded materials whose local textures match `kept`'s stamps are kept; one with a
		// failed or moving texture, or one standing in for another, asks the texture cache
		// again next time
		let uris = [&key.color, &key.normal, &key.metalness, &key.roughness, &key.emissive];
		let kept_uris = [&kept.color, &kept.normal, &kept.metalness, &kept.roughness, &kept.emissive];
		let complete = uris.iter().zip(&maps).all(|(uri, texture)| uri.is_none() || texture.as_ref().is_some_and(|texture| texture.stand_in.is_none()));
		let stable = uris.iter().zip(kept_uris).zip(&maps).all(|((raw, kept_uri), texture)| match (raw, kept_uri, texture) {
			(Some(raw), Some(ku), Some(tex)) => match &tex.proof {
				resources::StampProof::Remote => !names_local_file(raw),
				resources::StampProof::Proven(actual) => actual == ku,
				resources::StampProof::Moved => false,
			},
			_ => true,
		});
		let binding = Arc::new(MaterialBinding { maps, clamped: key.clamped, info, feedback, group: Mutex::new(None) });
		if complete && stable {
			self.materials.lock().insert(kept.into_owned(), Arc::downgrade(&binding));
		}
		binding
	}

	/// A material's bind group as its maps are held now (made again once they hold more levels than
	/// when it was last made).
	#[doc(hidden)]
	pub fn material_group(&self, material: &MaterialBinding) -> wgpu::BindGroup {
		let held: [Option<resources::Held>; 5] = std::array::from_fn(|index| material.maps[index].as_ref().and_then(|map| map.held()));
		let bases = held.each_ref().map(|held| held.as_ref().map_or(u32::MAX, |held| held.base));
		let mut group = material.group.lock();
		if let Some((made, group)) = group.as_ref()
			&& *made == bases
		{
			return group.clone();
		}
		let fallbacks = [&self.defaults.white, &self.defaults.normal, &self.defaults.black, &self.defaults.white, &self.defaults.black];
		let views: [wgpu::TextureView; 5] = std::array::from_fn(|index| held[index].as_ref().map_or_else(|| fallbacks[index].view.clone(), |held| held.view.clone()));
		let made = self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("material"),
			layout: &self.pipelines.material_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
				wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[2]) },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[3]) },
				wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(if material.clamped { &self.defaults.clamped_sampler } else { &self.defaults.material_sampler }) },
				wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&views[4]) },
				wgpu::BindGroupEntry { binding: 6, resource: material.info.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(&self.defaults.own_samplers[material.clamped as usize]) },
			],
		});
		*group = Some((bases, made.clone()));
		made
	}

	#[doc(hidden)]
	pub fn environment(&self, scene: &Scene, missing: &mut Vec<String>, untrusted: &mut usize) -> Arc<EnvironmentMaps> {
		let sky = scene.environment.sky.clone().unwrap_or_default();
		if scene.environment.default_sky_unused() {
			return self.coloured_environment("viewport white", environment::VIEWPORT_WHITE, environment::VIEWPORT_WHITE, environment::VIEWPORT_WHITE);
		}
		let lighting = &scene.environment;
		let sky_snaps: [Option<(std::path::PathBuf, r_object_assets::FileSnapshot)>; 6] = std::array::from_fn(|index| local_snapshot_for(&sky.skybox[index]));
		let mut untrusted_sky = std::collections::HashSet::new();
		for (path, snap) in sky_snaps.iter().flatten() {
			if snap.is_untrusted_hash() {
				untrusted_sky.insert(path.clone());
			}
		}
		*untrusted += untrusted_sky.len();
		let (sky_key, key, tint, atmosphere, glare_light, glare_tint) = environment_cache_key(scene, &sky_snaps);
		if let Some(maps) = self.environments.get(&key) {
			missing.extend(maps.instead.as_deref().map(str::to_string));
			return maps;
		}
		if let Some(stream) = self.sky_stream() {
			if self.environments.failed(&key) {
				return self.gradient_environment();
			}
			return stream.sky(self, scene);
		}
		if let Some(pre) = self.prewarm.take_environment(&key) {
			let maps = self.upload_prewarmed_environment(pre);
			self.environments.insert_cached(key.clone(), maps);
			if let Some(cached) = self.environments.get(&key) {
				return cached;
			}
		}
		// Made on a thread of its own, its parallel work on a pool of its own. A rayon worker waiting
		// for another pool (or for its own pool's par_iter) runs its pool's queued work meanwhile: a
		// worker making these maps took on another frame of the clip, which asked for the same maps
		// and waited on the initialiser its own thread was running (four videos started together on a
		// new service hung so, at 0 % CPU). And a sky's work on the main pool could find every worker
		// waiting for these maps. Here neither the initialiser's thread nor the inner pool's work
		// waits on a cache.
		let result = crate::par::apart(|| {
			let base = self.skies.get_or_load_checked(&sky_key, &self.assets, || self.sky_base_or_kept(&sky, &sky_snaps));
			self.environments.get_or_load_checked(&key, &self.assets, || {
				let base = match base {
					Ok(base) => base,
					Err(error) => {
						let moved = sky_snaps.iter().any(|snap| snap.as_ref().is_some_and(|(path, s)| !s.still_unchanged(path)));
						return Err(if moved { LoadError::Uncached(error) } else { LoadError::or_no_room(error, LoadError::Cached) });
					}
				};
				let stable = base.stable;
				// (the sky at half floats and up to two chains of its size, each a third more than it)
				let cube = u64::from(base.cube.size).pow(2) * 6 * 8;
				self.gpu.upload_room(cube * 4)?;
				let maps = inner_pool().install(|| self.environment_maps(&sky, &base, tint, atmosphere, glare_light, glare_tint, lighting.brightness));
				Ok(resources::LoadOutcome { value: maps, keep: stable })
			})
		})
		.unwrap_or_else(|_| Err(anyhow!("making the sky's maps panicked")));
		match result {
			Ok(maps) => {
				missing.extend(maps.instead.as_deref().map(str::to_string));
				maps
			}
			Err(error) => {
				missing.push(format!("{error:#} (using a gradient sky)"));
				self.gradient_environment()
			}
		}
	}

	/// The sky's maps bound where nothing reads them, one black texel a face: views of their layers alone ([`layers_plain`]).
	fn plain_environment(&self) -> Result<Arc<EnvironmentMaps>> {
		self.environments.get_or_load(&"layers alone".to_string(), || {
			let texel = [0u16; 24];
			Ok(self.upload_environment_halves(EnvironmentUpload {
				sky_size: 1,
				sky_halves: &texel,
				chain_size: 1,
				specular_levels: &[(1, texel.to_vec())],
				faded_chain: None,
				images: None,
				cube_light: [Vec3::ZERO; 6],
				haze: None,
			}))
		})
	}

	/// The gradient sky drawn where a skybox's maps cannot be made, made once as those maps are
	/// ([`Renderer::environment`]): on a thread of its own, its prefiltering on the inner pool. Made on
	/// the frame's rayon worker, the prefiltering's par_iter took on another frame whose sky failed
	/// too, which waited on the gradient its own thread was making (every frame then waiting, 0 % CPU).
	#[doc(hidden)]
	pub fn gradient_environment(&self) -> Arc<EnvironmentMaps> {
		self.coloured_environment("gradient", own_sky::ZENITH, own_sky::HORIZON, own_sky::GROUND)
	}

	/// A sky of three colours, kept as `name`.
	fn coloured_environment(&self, name: &str, zenith: Vec3, horizon: Vec3, ground: Vec3) -> Arc<EnvironmentMaps> {
		let key = name.to_string();
		if let Some(maps) = self.environments.get(&key) {
			return maps;
		}
		let made = crate::par::apart(|| {
			self.environments.get_or_load(&key, || {
				Ok(inner_pool().install(|| {
					let fallback = environment::gradient_cube(64, zenith, horizon, ground);
					let mut light = fallback.clone();
					while light.size > SKY_LIGHT_TEXELS {
						light = light.downsample();
					}
					self.upload_environment(&fallback, &fallback, None, None, &SkyAlpha::default(), SkyLight { cube: light.ambient_cube(), haze: None })
				}))
			})
		});
		made.expect("making the gradient sky panicked").expect("gradient sky")
	}

	/// A Lighting's sky maps from its skybox's base ([`Renderer::environment`]).
	#[allow(clippy::too_many_arguments)]
	fn environment_maps(&self, sky: &crate::scene::environment::Sky, base: &SkyBase, tint: Option<(Vec3, Vec3)>, atmosphere: Option<crate::scene::environment::Atmosphere>, glare_light: (Vec3, Vec3), glare_tint: Vec3, brightness: f32) -> EnvironmentMaps {
		// SkyboxOrientation turns the skybox drawn and reflected, a ViewportFrame's as Lighting's: one rule.
		// environment/skybox: "Only the skybox surfaces rotate", and a ViewportFrame's Sky "will reflect the
		// global SkyboxOrientation values"; the one reflection it leaves unturned is an indoor one ("that
		// specific reflected view will not be rotated"), which r-object does not draw. The sky light and what
		// distant surfaces fade into keep the unturned skybox: our own choice, read from the same page's "Only
		// the skybox surfaces rotate".
		fn tinted(cube: &environment::CubeImage, tint: Option<(Vec3, Vec3)>) -> std::borrow::Cow<'_, environment::CubeImage> {
			match tint {
				Some(tint) => std::borrow::Cow::Owned(cube.tinted(tint)),
				None => std::borrow::Cow::Borrowed(cube),
			}
		}
		let light = base.upright.as_ref().map_or(&base.light, |(_, light)| light);
		let untinted = light.ambient_cube();
		let ambient_cube = |tint: Option<(Vec3, Vec3)>| tint.map_or(untinted, |tint| environment::tinted_light(untinted, tint));
		let ambient = ambient_cube(tint);
		let drawn_sky = tinted(&base.cube, tint);
		let cube = drawn_sky.as_ref();
		let upright = base.upright.as_ref().map(|(upright, _)| tinted(upright, tint));
		// the sky light stays the skybox's own (atmosphere-light: the sky diffuse is the same with
		// and without haze); what is drawn and reflected is the sky through the haze
		let hazed = atmosphere.map(|atmosphere| environment::AtmosphereSky::new(&atmosphere, ambient, glare_light, brightness, glare_tint));
		// surfaces mirror the sky dimmed further than it is drawn (CubeImage::mirrored), through the same haze
		let mirrored = tint.map(|tint| base.cube.mirrored(tint));
		let mirrored = mirrored.as_ref().unwrap_or(cube);
		let shown = hazed.as_ref().map(|hazed| environment::atmosphere_cube(mirrored, hazed));
		// by the time of day's tint the haze drawn, and what distant surfaces fade into, is lit by the
		// skybox's untinted light, the haze reflected by the tinted (light-night-lobby, -haze: a
		// place's Atmosphere at midnight drawn nearly as bright as at 14.5 below the horizon and
		// above, whatever Brightness, EnvironmentDiffuseScale and skybox; a floor 30-70 studs off
		// fading into it as r-object's untinted haze gives with EnvironmentSpecularScale 0, while the sky
		// specular takes 0.02 of the floor's light where reflecting the untinted haze added up to
		// 0.09 of blue)
		let drawn = match (tint, atmosphere) {
			(Some(_), Some(atmosphere)) => Some(environment::AtmosphereSky::new(&atmosphere, ambient_cube(None), glare_light, brightness, glare_tint)),
			_ => None,
		};
		let drawn_cube = drawn.as_ref().map(|drawn| environment::atmosphere_cube(&drawn_sky, drawn));
		let haze = hazed.as_ref().zip(drawn.as_ref()).map(|(hazed, drawn)| (hazed.light_over(drawn), *hazed));
		let drawn_params = drawn.as_ref().or(hazed.as_ref()).map(|drawn| drawn.shader_params());
		// the images are the sky base's, counted with it
		let images = base.images.clone().map(|SkyTexture { view, counted, .. }| SkyImages { view, bytes: 0, _counted: counted, rotation: environment::sky_rotation(sky.skybox_orientation), tint, atmosphere: drawn_params, see_through: base.alpha.faces });
		let reflected = shown.as_ref().unwrap_or(mirrored);
		// what distant surfaces fade into is the sky that lights them: a chain of its own where the one mirrored differs from it
		let faded = upright.as_deref().or(tint.map(|_| cube)).map(|drawn| match &hazed {
			Some(hazed) => environment::atmosphere_cube(drawn, hazed),
			None => drawn.clone(),
		});
		let drawn_cube = drawn_cube.as_ref().unwrap_or(if tint.is_some() { &drawn_sky } else { reflected });
		let maps = self.upload_environment(drawn_cube, reflected, faded.as_ref(), images, &base.alpha, SkyLight { cube: ambient, haze });
		EnvironmentMaps { instead: base.instead.clone(), ..maps }
	}

	/// [`Renderer::sky_base`], for the renderers on the tests' device the one another of them made of the same six files: most of
	/// them draw the same few skies, and eight tests side by side held 40 MB of decoded images each. Every test still reads
	/// its files, and every sky is decoded by the code a program runs, once while it is kept.
	fn sky_base_or_kept(&self, sky: &crate::scene::environment::Sky, snaps: &[Option<(std::path::PathBuf, r_object_assets::FileSnapshot)>; 6]) -> std::result::Result<resources::LoadOutcome<SkyBase>, resources::LoadError> {
		/// The last ones asked for, the last of them last: 1 MB each and their images on the GPU
		static KEPT: Mutex<Vec<(blake3::Hash, SkyBase)>> = Mutex::new(Vec::new());
		const MOST: usize = 2;
		if !self.gpu.shared_by_tests.load(std::sync::atomic::Ordering::Relaxed) {
			return inner_pool().install(|| self.sky_base(sky, snaps, sky.skybox.par_iter().enumerate().map(|(index, uri)| decode_sky_face(&self.assets, uri, snaps[index].as_ref())).collect()));
		}
		let files: Vec<Result<(Arc<r_object_assets::Fetched>, bool)>> = inner_pool().install(|| sky.skybox.par_iter().enumerate().map(|(index, uri)| fetch_sky_face(&self.assets, uri, snaps[index].as_ref())).collect());
		let mut hash = blake3::Hasher::new();
		// (what the images may take, past which the default sky stands in for them, all but its own)
		let budget = self.gpu.upload_budget().filter(|_| sky.skybox != crate::scene::environment::Sky::default().skybox);
		hash.update(&budget.unwrap_or(u64::MAX).to_le_bytes());
		hash.update(&[u8::from(self.sky_blocks)]);
		hash.update(bytemuck::bytes_of(&sky.skybox_orientation));
		let mut stable = true;
		for (fetched, verified) in files.iter().flatten() {
			stable &= *verified;
			hash.update(&[u8::from(fetched.downloaded())]);
			hash.update(bytemuck::bytes_of(&own_sky::light_scale(fetched)));
			hash.update(&(fetched.bytes.len() as u64).to_le_bytes());
			hash.update(&fetched.bytes);
		}
		let whole = files.iter().all(Result::is_ok);
		let key = hash.finalize();
		// (held while one is made, so one set of images is decoded at a time: by the thread the maps are made on, never by a
		// worker of the inner pool, which could take on another sky meanwhile)
		let mut kept = KEPT.lock();
		if whole && let Some(index) = kept.iter().position(|(from, _)| *from == key) {
			let found = kept.remove(index);
			let base = SkyBase { stable, ..found.1.clone() };
			kept.push(found);
			return Ok(resources::LoadOutcome { value: base, keep: stable });
		}
		let made = inner_pool().install(|| self.sky_base(sky, snaps, sky.skybox.par_iter().zip(files).map(|(uri, file)| decode_fetched_sky_face(uri, file?)).collect()))?;
		if kept.len() >= MOST {
			kept.remove(0);
		}
		kept.push((key, made.value.clone()));
		Ok(made)
	}

	/// A skybox's six images decoded: the cubes its maps start from and the images the sky pass draws. Images too large for a
	/// browser together, whatever each of them is, give way to the default sky's ([`SkyBase::instead`]).
	fn sky_base(
		&self,
		sky: &crate::scene::environment::Sky,
		snaps: &[Option<(std::path::PathBuf, r_object_assets::FileSnapshot)>; 6],
		faces: Vec<Result<SkyFaceImages>>,
	) -> std::result::Result<resources::LoadOutcome<SkyBase>, resources::LoadError> {
		if !faces.iter().all(|face| face.is_ok()) {
			let reasons: Vec<String> = faces.into_iter().filter_map(|face| face.err()).map(|error| format!("{error:#}")).collect();
			let moved = snaps.iter().any(|snap| snap.as_ref().is_some_and(|(path, s)| !s.still_unchanged(path)));
			let err = anyhow!("sky: {}", reasons.join("; "));
			return Err(if moved { resources::LoadError::Uncached(err) } else { resources::LoadError::Cached(err) });
		}
		let mut cubes = Vec::new();
		let mut mirrors = Vec::new();
		let mut lights = Vec::new();
		let mut sizes = Vec::new();
		let mut blocks = Vec::new();
		let mut below = Vec::new();
		let mut stable = true;
		for face in faces.into_iter().flatten() {
			stable &= face.verified;
			cubes.push(face.radiance);
			mirrors.push(face.mirror);
			lights.push(face.light);
			sizes.push((face.width, face.height));
			blocks.push(face.blocks);
			below.push(face.below);
		}
		let faces: [environment::SkyFace; 6] = cubes.try_into().map_err(|_| resources::LoadError::Cached(anyhow!("six sky faces")))?;
		let mirrors: [environment::SkyFace; 6] = mirrors.try_into().map_err(|_| resources::LoadError::Cached(anyhow!("six sky faces")))?;
		let lights: [environment::SkyFace; 6] = lights.try_into().map_err(|_| resources::LoadError::Cached(anyhow!("six sky faces")))?;
		// the sky pass draws the images themselves: BC1 images of one square size (the default sky's
		// DXT1 .tex files) as their blocks and mips, which the GPU decodes as it does Studio's (decoded
		// here, the same mips, for a GPU without BC compression); any
		// other images stretched over their faces whatever their size, as a Roblox client draws them
		// (fixtures/sky-images.luau "faces": 256 x 128, 128 x 256, 2 x 7 and 7 x 2 images and six of
		// six sizes, each bilinear on its stored values across its whole face, within 0.13-0.36 of 255
		// of the client's scene target), all at one size (in_light::shared_sky_size)
		let size = sizes[0].0;
		let square = sizes.iter().all(|(width, height)| *width == size && *height == size);
		let levels = blocks.first().and_then(|first| first.as_ref()).map(|first| first.len());
		let default_images = sky.skybox == crate::scene::environment::Sky::default().skybox;
		let budget = self.gpu.upload_budget().filter(|_| !default_images).unwrap_or(u64::MAX);
		let default_sky = |takes: u64| -> Result<resources::LoadOutcome<SkyBase>, LoadError> {
			let default = crate::scene::environment::Sky { skybox: crate::scene::environment::Sky::default().skybox, ..sky.clone() };
			let faces = default.skybox.par_iter().map(|uri| decode_sky_face(&self.assets, uri, None)).collect();
			let mut base = self.sky_base(&default, &[const { None }; 6], faces)?;
			base.value.instead = Some(format!("sky: its six images take {} MB together, of {} at most (using the default sky)", takes >> 20, budget >> 20).into());
			Ok(base)
		};
		let images = if square && self.sky_blocks && levels.is_some() && blocks.iter().all(|face| face.as_ref().map(|face| face.len()) == levels) {
			let blocks: Vec<Vec<Vec<u8>>> = blocks.into_iter().flatten().collect();
			self.gpu.upload_room(blocks.iter().flat_map(|face| &face[first_sky_level(face.len(), size)..]).map(|level| level.len() as u64).sum())?;
			Some(self.upload_sky_blocks(&blocks, size))
		} else {
			let (width, height) = shared_sky_size(&sizes);
			let takes = sky_stretch_bytes(&sizes, width, height);
			if takes > budget {
				return default_sky(takes);
			}
			let (width, height, levels) = sky_texels(&faces, below, &sizes);
			self.gpu.upload_room(levels.iter().flatten().map(|face| face.len() as u64).sum())?;
			Some(self.upload_sky_rgba_levels(&levels, width, height))
		};
		let cube = environment::mirrored_sky_cube(&mirrors, SKY_CUBE_TEXELS, sky.skybox_orientation);
		let light = environment::sky_cube(&lights, SKY_LIGHT_TEXELS, sky.skybox_orientation);
		let upright = (sky.skybox_orientation != Vec3::ZERO).then(|| (environment::mirrored_sky_cube(&mirrors, SKY_CUBE_TEXELS, Vec3::ZERO), environment::sky_cube(&lights, SKY_LIGHT_TEXELS, Vec3::ZERO)));
		let alpha = SkyAlpha::of(&faces, sky.skybox_orientation);
		let cubes = [Some(&cube), Some(&light), upright.as_ref().map(|(cube, _)| cube), upright.as_ref().map(|(_, light)| light), alpha.turned.as_ref(), alpha.upright.as_ref()];
		let bytes = cubes.iter().flatten().map(|cube| cube.faces.iter().map(|face| face.len() as u64 * 12).sum::<u64>()).sum::<u64>() + images.as_ref().map_or(0, |images| images.bytes);
		Ok(resources::LoadOutcome { value: SkyBase { instead: None, cube, light, upright, alpha, images, bytes, stable }, keep: stable })
	}

	/// The skybox's six images as stored, [level][face] ([`sky_texels`]: the first level `width` x `height`), in a 2D
	/// array for the sky pass; returns the array and its size in bytes.
	fn upload_sky_rgba_levels(&self, levels: &[Vec<Vec<u8>>], width: u32, height: u32) -> SkyTexture {
		let device = &self.gpu.device;
		let texture = device.create_texture(&wgpu::TextureDescriptor {
			label: Some("sky images"),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: 6 },
			mip_level_count: levels.len() as u32,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Rgba8Unorm,
			usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
			view_formats: &[],
		});
		for (level, faces) in levels.iter().enumerate() {
			let (wide, high) = ((width >> level).max(1), (height >> level).max(1));
			for (layer, face) in faces.iter().enumerate() {
				self.gpu.write_texture(
					wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
					face,
					wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide * 4), rows_per_image: Some(high) },
					wgpu::Extent3d { width: wide, height: high, depth_or_array_layers: 1 },
				);
			}
		}
		self.sky_texture(texture, levels.iter().flatten().map(|face| face.len() as u64).sum())
	}

	/// The sky images just written to `texture`, of `bytes`.
	fn sky_texture(&self, texture: wgpu::Texture, bytes: u64) -> SkyTexture {
		self.gpu.count_upload(bytes);
		let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
		SkyTexture { view, bytes, counted: self.gpu.count_held(bytes, [gpu::Owned::Texture(texture)]) }
	}

	/// The skybox's six BC1 images (all `size` square, the same number of levels) in a 2D array of
	/// their own blocks and mips, from the first level of at most SKY_IMAGE_TEXELS a side; returns the
	/// array and its size in bytes.
	fn upload_sky_blocks(&self, images: &[Vec<Vec<u8>>], size: u32) -> SkyTexture {
		let device = &self.gpu.device;
		let levels = images[0].len();
		let first = first_sky_level(levels, size);
		let side = (size >> first).max(1);
		let texture = device.create_texture(&wgpu::TextureDescriptor {
			label: Some("sky images"),
			size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 6 },
			mip_level_count: (levels - first) as u32,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Bc1RgbaUnorm,
			usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
			view_formats: &[],
		});
		for level in first..levels {
			let width = (size >> level).max(1);
			let blocks = width.div_ceil(4);
			for (layer, face) in images.iter().enumerate() {
				// levels below 4 x 4 still occupy whole blocks: the copy is the block-rounded size
				self.gpu.write_texture(
					wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: (level - first) as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
					&face[level],
					wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(blocks * 8), rows_per_image: Some(blocks) },
					wgpu::Extent3d { width: blocks * 4, height: blocks * 4, depth_or_array_layers: 1 },
				);
			}
		}
		self.sky_texture(texture, images.iter().flat_map(|face| &face[first..]).map(|level| level.len() as u64).sum())
	}

	/// Uploads the sky shown (the skybox, or the skybox through the Atmosphere) and the specular chain
	/// of the sky `reflected` (the one shown but for the haze's light at night); `images` are the
	/// skybox's own images the sky pass draws instead when there are, `light` is the sky light: its ambient cube and
	/// its `haze`, what the shown haze adds to the reflected one's ([`environment::AtmosphereSky::light_over`])
	/// with the reflected Atmosphere, whose haze share the chain's alpha holds, blurred as its colour;
	/// `faded`, when it differs from `reflected` (the skybox unturned, or not dimmed as a mirror's), gets a chain of its own that
	/// distant surfaces fade into; `alpha` is the skybox images', which dims what the chains hold.
	fn upload_environment(&self, cube: &CubeImage, reflected: &CubeImage, faded: Option<&CubeImage>, images: Option<SkyImages>, alpha: &SkyAlpha, light: SkyLight) -> EnvironmentMaps {
		let sky_halves = cube_to_halves(cube, None);
		let levels = 6;
		let haze_sky = light.haze.as_ref().map(|(_, hazed)| hazed);
		let (chain_size, specular_levels) = build_specular_chain(reflected, alpha.turned.as_ref(), haze_sky, levels);
		let faded_chain = faded.map(|faded| build_specular_chain(faded, alpha.faded(), haze_sky, levels));
		self.upload_environment_halves(EnvironmentUpload {
			sky_size: cube.size,
			sky_halves: &sky_halves,
			chain_size,
			specular_levels: &specular_levels,
			faded_chain: faded_chain.as_ref().map(|(s, l)| (*s, l.as_slice())),
			images,
			cube_light: light.cube,
			haze: light.haze.map(|(haze, _)| haze),
		})
	}

	fn upload_prewarmed_environment(&self, mut pre: prewarm::PrewarmedEnvironment) -> EnvironmentMaps {
		pre.decompress_in_place();
		let images = pre.images.map(|img| {
			let SkyTexture { view, bytes, counted } = match img {
				prewarm::PrewarmedSkyImages::Blocks { blocks, size } => self.upload_sky_blocks(&blocks, size),
				prewarm::PrewarmedSkyImages::Rgba { levels, width, height } => self.upload_sky_rgba_levels(&levels, width, height),
				prewarm::PrewarmedSkyImages::CompressedBlocks { .. } | prewarm::PrewarmedSkyImages::CompressedRgba { .. } => {
					unreachable!("decompressed above")
				}
			};
			SkyImages { view, bytes, _counted: counted, rotation: pre.rotation, tint: pre.tint, atmosphere: pre.atmosphere, see_through: pre.see_through }
		});
		let sky_halves = pre.sky_halves.into_raw();
		let specular_levels: Vec<SpecularLevel> = pre.specular_levels.into_iter().map(|(s, h)| (s, h.into_raw())).collect();
		let faded: Option<SpecularChain> = pre.faded.map(|(s, lvls)| (s, lvls.into_iter().map(|(sz, h)| (sz, h.into_raw())).collect()));
		self.upload_environment_halves(EnvironmentUpload {
			sky_size: pre.sky_size,
			sky_halves: &sky_halves,
			chain_size: pre.specular_size,
			specular_levels: &specular_levels,
			faded_chain: faded.as_ref().map(|(s, l)| (*s, l.as_slice())),
			images,
			cube_light: pre.cube,
			haze: pre.haze,
		})
	}

	fn upload_environment_halves(&self, data: EnvironmentUpload<'_>) -> EnvironmentMaps {
		let EnvironmentUpload { sky_size, sky_halves, chain_size, specular_levels, faded_chain, images, cube_light, haze } = data;
		let device = &self.gpu.device;
		let sky_texture = self.gpu.create_texture_with_data(
			&wgpu::TextureDescriptor {
				label: Some("sky"),
				size: wgpu::Extent3d { width: sky_size, height: sky_size, depth_or_array_layers: 6 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rgba16Float,
				usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
				view_formats: &[],
			},
			wgpu::util::TextureDataOrder::LayerMajor,
			bytemuck::cast_slice(sky_halves),
		);
		let upload_chain = |base_size: u32, chain: &[(u32, Vec<u16>)]| -> wgpu::Texture {
			let texture = device.create_texture(&wgpu::TextureDescriptor {
				label: Some("specular"),
				size: wgpu::Extent3d { width: base_size, height: base_size, depth_or_array_layers: 6 },
				mip_level_count: chain.len() as u32,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rgba16Float,
				usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
				view_formats: &[],
			});
			for (level, (size, halves)) in chain.iter().enumerate() {
				self.gpu.write_texture(
					wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
					bytemuck::cast_slice(halves),
					wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(*size * 8), rows_per_image: Some(*size) },
					wgpu::Extent3d { width: *size, height: *size, depth_or_array_layers: 6 },
				);
			}
			texture
		};
		let specular_texture = upload_chain(chain_size, specular_levels);
		let faded_texture = faded_chain.map(|(size, chain)| upload_chain(size, chain));
		let cube_view = |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::Cube), ..Default::default() });
		let image_bytes = images.as_ref().map_or(0, |images| images.bytes);
		let chain_bytes = (chain_size * chain_size * 6 * 8 * 4 / 3) as u64 * if faded_texture.is_some() { 2 } else { 1 };
		let specular = cube_view(&specular_texture);
		let bytes = (sky_size * sky_size * 6 * 8) as u64 + chain_bytes;
		self.gpu.count_upload(bytes);
		let owned = [Some(&sky_texture), Some(&specular_texture), faded_texture.as_ref()].into_iter().flatten().map(|texture| gpu::Owned::Texture(texture.clone()));
		EnvironmentMaps {
			_counted: self.gpu.count_held(bytes, owned),
			instead: None,
			sky: cube_view(&sky_texture),
			images,
			faded: faded_texture.as_ref().map_or_else(|| specular.clone(), cube_view),
			specular,
			specular_levels: specular_levels.len() as u32,
			cube: cube_light,
			haze,
			bytes: bytes + image_bytes,
		}
	}

	/// The unit mesh and its local transform (into the part's space) for a part's geometry.
	#[doc(hidden)]
	pub fn part_mesh(&self, part: &Part) -> Result<(Arc<GpuMesh>, Affine3A, bool)> {
		let primitive = |kind: Primitive| self.primitives[&kind].clone();
		let size = part.size;
		Ok(match &part.geometry {
			Geometry::Block => (primitive(Primitive::Block), Affine3A::from_scale(size), false),
			// its lattice in the box it draws (a scene's trusses are that box already: scene::truss_box)
			Geometry::Truss { style } => {
				let (drawn, offset, axis, segments) = crate::scene::truss_box(size);
				let mut fresh_cpu: Option<geometry::CpuMesh> = None;
				let gpu_mesh = self.meshes.get_or_try(&format!("truss:{style}:{axis}:{segments}"), || {
					let cpu = geometry::truss(segments, axis, *style);
					self.gpu.upload_room(mesh_bytes(&cpu))?;
					let uploaded = GpuMesh::upload(&self.gpu, "truss", &cpu);
					if self.gpu.supports_gpu_driven() {
						fresh_cpu = Some(cpu);
					}
					Ok(uploaded)
				})?;
				if let Some(cpu) = fresh_cpu {
					self.megabuffer.register(&self.gpu, &gpu_mesh, &cpu, 0);
				}
				let mut along = Vec3::ZERO;
				along[axis] = offset;
				(gpu_mesh, Affine3A::from_translation(along) * Affine3A::from_scale(drawn), false)
			}
			// (a character's Ball fills its whole Size, an ellipsoid; any other is round, as wide as its smallest side)
			Geometry::Ball => (primitive(Primitive::Sphere), Affine3A::from_scale(if part.in_character { size } else { Vec3::splat(size.min_element()) }), false),
			Geometry::Cylinder => {
				let diameter = size.y.min(size.z);
				(primitive(Primitive::Cylinder), Affine3A::from_scale(Vec3::new(size.x, diameter, diameter)), false)
			}
			Geometry::Wedge => (primitive(Primitive::Wedge), Affine3A::from_scale(size), false),
			Geometry::CornerWedge => (primitive(Primitive::CornerWedge), Affine3A::from_scale(size), false),
			Geometry::Cone => (primitive(Primitive::Cone), Affine3A::from_scale(size), false),
			Geometry::MeshPart { mesh, .. } => {
				let gpu_mesh = self.load_mesh(mesh)?;
				if self.mesh_stream().is_some() && part.skeleton.is_some()
					&& let Err(error) = self.load_skin_source(mesh)
					&& error.is::<streaming::Pending>()
				{
					return Err(error);
				}
				let local = loaded_mesh_local(part, gpu_mesh.bounds);
				(gpu_mesh, local, true)
			}
			Geometry::Union { asset, mesh_data, smoothing, .. } => {
				let gpu_mesh = self.load_union(asset.as_deref(), mesh_data.as_ref(), *smoothing)?;
				let local = loaded_mesh_local(part, gpu_mesh.bounds);
				(gpu_mesh, local, true)
			}
			// collision data is centred on the part, in the mesh's unscaled space (scene::collision)
			Geometry::Collision { mesh, key, initial_size } => {
				let mut fresh_cpu: Option<geometry::CpuMesh> = None;
				let gpu_mesh = self.meshes.get_or_try(&format!("collision:{key:016x}"), || {
					let triangles = r_object_mesh::Mesh {
						positions: mesh.positions.clone(),
						normals: mesh.normals.clone(),
						colors: mesh.colors.clone(),
						indices: mesh.indices.clone(),
						lods: std::iter::once(0..mesh.indices.len() as u32).collect(),
						..Default::default()
					};
					let mut cpu = geometry::from_mesh(&triangles);
					for (vertex, (uv, tangent)) in cpu.vertices.iter_mut().zip(&mesh.corners) {
						(vertex.uv, vertex.tangent) = (*uv, *tangent);
					}
					self.gpu.upload_room(mesh_bytes(&cpu))?;
					let uploaded = GpuMesh::upload(&self.gpu, "collision", &cpu);
					if self.gpu.supports_gpu_driven() {
						fresh_cpu = Some(cpu);
					}
					Ok(uploaded)
				})?;
				if let Some(cpu) = fresh_cpu {
					self.megabuffer.register(&self.gpu, &gpu_mesh, &cpu, 0);
				}
				let reference = Vec3::select(initial_size.cmpgt(Vec3::splat(1e-6)), *initial_size, Vec3::ONE);
				(gpu_mesh, Affine3A::from_scale(size / reference), true)
			}
			Geometry::Special { mesh_type, mesh, scale, offset } => {
				use crate::scene::extract::mesh_type as kind;
				// Measured on Roblox client 0.748.0.7481526: built-in primitive SpecialMeshes
				// (Brick, Sphere, Cylinder, Wedge, Head) apply `abs(Scale)` (never mirrored or
				// inverted), whereas FileMesh applies signed `Scale` with standard back-face
				// culling (odd negative axes intentionally invert winding across main, Highlight,
				// and occlusion passes).
				let abs_scale = scale.abs();
				match *mesh_type {
					kind::FILE_MESH => match mesh {
						Some(uri) => {
							let mesh = self.load_mesh(uri)?;
							let local = loaded_mesh_local(part, mesh.bounds);
							(mesh, local, true)
						}
						// without a MeshId: a cube 1 stud a side times the mesh's Scale, at the part's middle moved by its Offset,
						// whatever the part's size (automation/3d-surface/audit-empty-meshes/2026-12-19-081701-7bb713: a FileMesh
						// and a SpecialMesh of type FileMesh in 4-stud parts, each a cube a quarter of the part across, with its shadow)
						None => (primitive(Primitive::Block), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(*scale)), false),
					},
					kind::SPHERE => (primitive(Primitive::Sphere), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(size * abs_scale)), false),
					// a Part Cylinder of the mesh's box: along X, round at the smaller of its Y and Z (specialmesh-sizes: its top
					// view is a rectangle; fixtures/special-cylinders.luau in a Roblox client, 0.747: a 10 x 10 x 1 part draws
					// a bar 1 across, Size 4 x 2 x 6 at Scale (1, 2, 0.5) one 3 across, as the Part Cylinder 4 x 4 x 3 beside it)
					kind::CYLINDER => {
						let scaled = size * abs_scale;
						let diameter = scaled.y.min(scaled.z);
						(primitive(Primitive::Cylinder), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(Vec3::new(scaled.x, diameter, diameter))), false)
					}
					// a CylinderMesh: the same cylinder stood up along Y, round at the smaller of X and Z
					// (board meshes/cylindermesh in a Roblox client)
					kind::CYLINDER_MESH => {
						let scaled = size * abs_scale;
						let diameter = scaled.x.min(scaled.z);
						(primitive(Primitive::CylinderMesh), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(Vec3::new(diameter, scaled.y, diameter))) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), false)
					}
					kind::PRISM | kind::PYRAMID | kind::PARALLEL_RAMP | kind::CORNER_WEDGE => {
						let shape = match *mesh_type {
							kind::PRISM => Primitive::Prism,
							kind::PYRAMID => Primitive::Pyramid,
							kind::PARALLEL_RAMP => Primitive::ParallelRamp,
							_ => Primitive::CornerWedge,
						};
						(primitive(shape), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(size * abs_scale)), false)
					}
					kind::WEDGE | kind::RIGHT_ANGLE_RAMP => (primitive(Primitive::Wedge), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(size * abs_scale)), false),
					kind::HEAD if plain_head(size * abs_scale) => {
						let horizontal = (size.x * abs_scale.x).min(size.z * abs_scale.z);
						(primitive(Primitive::Cylinder), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(Vec3::new(horizontal, size.y * abs_scale.y, horizontal))) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), false)
					}
					kind::HEAD => {
						match self.load_mesh(&head_mesh(part, *scale).0) {
							Ok(mesh) => {
								let local = loaded_mesh_local(part, mesh.bounds);
								(mesh, local, false)
							}
							Err(error) if error.is::<streaming::Pending>() => return Err(error),
							// (prepare_part says why)
							Err(_) => {
								let horizontal = (size.x * abs_scale.x).min(size.z * abs_scale.z);
								let vertical = size.y * abs_scale.y;
								(primitive(Primitive::Cylinder), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(Vec3::new(horizontal * 0.958, vertical * 0.962, horizontal * 0.958))) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2), false)
							}
						}
					}
					_ => (primitive(Primitive::Block), Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(size * abs_scale)), false),
				}
			}
		})
	}

	/// Loads what `scene` draws with into the caches (meshes; material, decal, particle, beam and trail
	/// textures) without drawing it: for a caller that readies its next scene on another thread while
	/// this renderer draws the current one. Failures are left for the render to report.
	pub fn prefetch(&self, scene: &Scene) {
		self.load_ahead(scene, None);
	}

	/// [`Renderer::prefetch`] that gives back what it loaded, so that nothing of it is let go of before a frame draws it. Where
	/// nothing can wait for the GPU, as in a browser, it may stop short ([`Prefetched::whole`]): called again in a later task,
	/// with what it loaded still held, it goes on from there. What the GPU then has no memory for ([`gpu::Gpu::count_held`]) stays
	/// out of the scene's frames, and they say so.
	pub fn prefetch_held(&self, scene: &Scene) -> Prefetched {
		self.gpu.take_held_back();
		let held = Mutex::default();
		self.load_ahead(scene, Some(&held));
		if !self.gpu.held_back() && self.gpu.take_full() {
			// the caches keep what nothing draws with any more: without it there may be room
			let before = self.gpu.held_bytes();
			self.release_assets();
			if self.gpu.held_bytes() < before {
				self.forget_failures();
				self.load_ahead(scene, Some(&held));
			}
		}
		Prefetched { whole: !self.gpu.take_held_back(), ..held.into_inner() }
	}

	/// What `scene` draws with, loaded and let go of to the caches, or put in `held` until an upload finds no room. In one order
	/// every time: a turn after such an upload comes by all that the turns before it loaded, and holds it, before it loads more.
	fn load_ahead(&self, scene: &Scene, held: Option<&Mutex<Prefetched>>) {
		let stopped = || held.is_some() && self.gpu.held_back();
		let keep = |texture: &Arc<GpuTexture>| {
			if let Some(held) = held {
				held.lock().textures.push(texture.clone());
			}
		};
		let load = |uri: &str, usage: TextureUse| {
			if !stopped()
				&& let Ok(texture) = self.load_texture(uri, usage)
			{
				keep(&texture);
			}
		};
		// each part's mesh and, where that is a posed copy, the mesh it was made from: the next turn and the frame ask for that one
		// first, and would upload it again each time had the cache let go of it
		let meshes: Vec<Result<[Option<Arc<GpuMesh>>; 2]>> = scene
			.parts
			.par_iter()
			.enumerate()
			.filter(|_| !stopped())
			.map(|(index, part)| {
				let drawn = self.part_mesh(part)?;
				let made_from = drawn.0.clone();
				let (mesh, ..) = self.skinned(part, drawn, scene.live.then_some(index));
				let made_from = (!Arc::ptr_eq(&made_from, &mesh)).then_some(made_from);
				Ok([Some(mesh), made_from])
			})
			.collect();
		match held {
			Some(held) => held.lock().meshes.extend(meshes.into_iter().flatten().flatten().flatten()),
			None => drop(meshes),
		}
		let materials: Vec<PartMaterial> = scene.parts.par_iter().map(|part| self.part_material(part, &scene.materials, &mut Vec::new(), None, None)).collect();
		let decals = scene.parts.par_iter().filter(|part| !part.shadow_only).flat_map_iter(|part| part.decals.iter().filter(|decal| decal.transparency < 1.0));
		// (one whose pack is not there is not drawn)
		let decals: Vec<MaterialKey> = decals.filter_map(|decal| Some(decal_key(decal, decal.drawn_pack().map(|pack| self.texture_pack(pack)).transpose().ok()?.as_deref()))).collect();
		let keys: Vec<&MaterialKey> = unique(materials.iter().map(|material| &material.key).chain(&decals));
		keys.par_iter().for_each(|key| {
			// (and the roughness map by itself, whose average a frame reads: `map_mean`)
			let plain = key.roughness.as_deref().and_then(texels::rough_maps).map(|(_, roughness)| (roughness, TextureUse::Scalar));
			for (uri, usage) in key.textures().chain(plain) {
				load(uri, usage);
			}
		});
		let images: Vec<&str> = unique(scene.particles.iter().filter_map(|emitter| emitter.texture.as_deref()).chain(scene.particles.iter().filter_map(|emitter| emitter.layer_textures().0)));
		images.par_iter().for_each(|uri| load(uri, TextureUse::Color));
		// the particles' warps, read as data
		let warps: Vec<&str> = unique(scene.particles.iter().filter_map(|emitter| emitter.layer_textures().1));
		warps.par_iter().for_each(|uri| load(uri, TextureUse::Data));
		// the beams' and trails', whole as they are drawn
		let ribbons: Vec<&String> = unique(scene.beams.iter().filter_map(|beam| beam.texture.as_ref()).chain(scene.trails.iter().filter_map(|trail| trail.texture.as_ref())));
		let mut loaded = HashMap::new();
		for uri in ribbons {
			if stopped() {
				return;
			}
			if let Ok(texture) = self.effect_image(uri, TextureUse::Color) {
				keep(&texture);
				loaded.insert(uri.clone(), texture);
			}
		}
		let (mut missing, mut reasons) = (Vec::new(), HashMap::new());
		let _ = self.beam_textures_with(scene, &loaded, &mut missing, &mut reasons);
		let _ = self.trail_textures_with(scene, &loaded, &mut missing, &mut reasons);
	}

	/// The bounds a view's orbit frames for this scene, as [`Renderer::render`] frames them: the
	/// parts' boxes widened by what their meshes draw, a large ground left out ([`crate::scene::Framing::camera`]; loads
	/// the meshes).
	pub fn framing_bounds(&self, scene: &Scene) -> Option<(Vec3, Vec3)> {
		scene.framing_drawn(&self.drawn_boxes(scene)).camera
	}

	/// Each part's box as it draws, in its own space (`None`: its mesh did not load, it draws its
	/// box), as [`Scene::framing_drawn`] takes them (loads the meshes).
	pub fn drawn_boxes(&self, scene: &Scene) -> Vec<Option<(Vec3, Vec3)>> {
		let meshes: Vec<Result<(Arc<GpuMesh>, Affine3A, bool)>> = each_part(scene, |index, part| self.part_mesh(part).map(|drawn| self.skinned(part, drawn, scene.live.then_some(index))));
		drawn_boxes(&meshes)
	}

	#[allow(clippy::too_many_arguments)]
	#[doc(hidden)]
	pub fn prepare(&self, scene: &Scene, stats: &mut RenderStats, lease: &reuse::Lease, sky: Option<PreparedSky>, views: &[ViewRequest], defer_maps: bool, clip: Option<&ClipKept>) -> Result<Prepared> {
		self.memory_checkpoint("prepare");
		let prepare_start = Instant::now();
		let neon_share = scene.environment.viewport.as_ref().map_or(1.0, |_| environment::viewport_neon());
		let plain = sky.is_none() && clip.is_none() && layers_plain(views);
		let (sky, key, ahead) = match sky {
			Some(PreparedSky { maps, missing, key, particles, untrusted_hashes, .. }) => (Some((maps, missing, untrusted_hashes)), key, particles),
			None => (None, None, None),
		};
		let fast_geometry = if sky.is_none()
			&& let Some(clip) = clip
		{
			self.prepare_live_fast(scene, stats, neon_share, lease, views, defer_maps, clip)?
		} else {
			None
		};
		let (keyed, has_key, geometry) = if let Some(geometry) = fast_geometry {
			(prepare_start, false, geometry)
		} else {
			// (the last view's draws hold meshes and materials that this one may not have, and the GPU may need their room)
			if let Some(clip) = clip {
				clip.view_draws.lock().forget();
			}
			// Streaming geometry can be incomplete. Never share it with a capture
			// through an immutable scene key, even when the scene itself isn't mutable.
			// (a ViewportFrame's world keeps what it prepared completely: prepare_geometry)
			// (one made for views of their layers alone has no light grid: kept as a scene without one is)
			let own = || if plain { scene_key_with(scene, false) } else { scene_key(scene) };
			let key = if scene.environment.viewport.is_none() && clip.is_some_and(|clip| clip.maps.active()) { None } else { key.or_else(own) };
			let keyed = Instant::now();
			let has_key = key.is_some();
			stats.untrusted_stamp_hashes += key.as_ref().map_or(0, |key| key.untrusted_hashes);
			// a clip's frame after one that moved starts from that frame (prepared::ClipGeometry): it is not
			// a scene kept whole (moving scenes are not), and looking for one compared its whole key
			let clip_geometry = clip.map(|clip| &clip.geometry);
			let last = clip_geometry.and_then(|clip| clip.last.lock().take());
			let offline_view = self.assets.is_offline_view();
			let found = if last.as_ref().is_some_and(|last| last.moving) { None } else { key.as_ref().and_then(|key| self.preparations.get(key, self.dropped_failures(offline_view), offline_view)) };
			let geometry = match found {
				Some(geometry) => {
					stats.geometry_reused = true;
					// what its loads could not load, reported as its fresh preparation reported it
					stats.missing.extend(geometry.missing.iter().cloned());
					if let (Some(clip), Some(mut last)) = (clip_geometry, last) {
						last.moving = false;
						*clip.last.lock() = Some(last);
					}
					geometry
				}
				None => {
					let failures = self.failures(offline_view);
					let missing_before = stats.missing.len();
					let any_missing_before = stats.any_missing;
					let (mut geometry, moving, frame, remembered, offline_fallback, all_stable, skipped_missing, live_grid) = self.prepare_geometry(scene, stats, neon_share, key.as_deref(), lease, views, defer_maps, last, clip, plain)?;
					let had_failures = stats.missing.len() > missing_before || (stats.any_missing && !any_missing_before) || offline_fallback;
					let retry = (had_failures && remembered).then(|| prepared::Retry::of(failures, self.failures(offline_view))).flatten();
					let offline_only = offline_view && had_failures;
					let keep = all_stable && (!had_failures || retry.is_some()) && key.as_ref().is_some_and(|key| !moving || self.preparations.repeated(key));
					if keep && moving {
						geometry.held = Self::held_by(&geometry.draws, geometry.organic_noise.as_ref(), geometry.surface_maps.as_ref());
					}
					if keep && (moving || skipped_missing) {
						if skipped_missing {
							let mut full = Vec::new();
							for part in &geometry.parts {
								full.extend(part.material_missing.iter().cloned());
								full.extend(part.missing.iter().cloned());
							}
							full.extend(stats.missing[missing_before..].iter().cloned());
							geometry.missing = full;
						} else {
							geometry.missing = stats.missing[missing_before..].to_vec();
						}
					}
					let (seeded_live, geometry) = if all_stable
						&& let (Some(clip_ref), Some(frame)) = (clip.filter(|c| c.live_gpu), frame.as_ref())
					{
						let maps_ready = !defer_maps
							&& geometry
								.draws
								.iter()
								.flat_map(|draw| draw.material.maps.iter().flatten())
								.all(|map| map.id == 0 || map.held().is_some_and(|held| held.base == 0));
						let last_grid_sun = (scene.environment.global_shadows && light_grid_enabled()).then(|| grid_sun_for(scene, views, &geometry.framing)).flatten();
						if let Some(texture) = &geometry.light_grid_texture {
							lease.hand_out(texture);
						}
						let (mut cache, geometry) = live_gpu::LiveGpuCache::seed(
							&self.gpu,
							scene,
							geometry,
							frame.instances.clone(),
							frame.drawn.clone(),
							frame.offsets.clone(),
							neon_share,
							offline_view,
							retry,
							self.dropped_failures(offline_view),
							frame.flags.clone(),
							frame.reusable.clone(),
							frame.had_failures.clone(),
							maps_ready,
							last_grid_sun,
						);
						if let Some(grid) = &live_grid {
							cache.grid_lies.built(&grid.state);
						}
						cache.grid = live_grid;
						*clip_ref.live_cache.lock() = Some(cache);
						(true, geometry)
					} else {
						(false, Arc::new(geometry))
					};
					if !seeded_live {
						if all_stable
							&& let (Some(clip), Some(frame), Some(key)) = (clip_geometry, frame, key.clone())
						{
							*clip.last.lock() = Some(frame.finish(key, geometry.clone(), moving, retry));
						}
						if keep && let Some(key) = key && self.preparations.insert(key, geometry.clone(), retry, offline_only) {
							lease.forget_buffer(&geometry.instances);
							lease.forget_buffer(&geometry.no_lights);
							if let Some(texture) = &geometry.light_grid_texture {
								lease.hand_out(texture);
							}
						}
					}
					geometry
				}
			};
			(keyed, has_key, geometry)
		};
		let view_lights = if plain {
			views.iter().map(|_| ViewLight { light_box: None, sun_apart: false, grid: None }).collect()
		} else {
			self.view_lights(scene, &geometry, views, lease, clip)
		};
		let assets_start = Instant::now();
		let environment = match sky {
			Some((maps, missing, untrusted_hashes)) => {
				stats.missing.extend(missing);
				stats.untrusted_stamp_hashes += untrusted_hashes;
				maps
			}
			None if plain => self.plain_environment()?,
			None => self.environment(scene, &mut stats.missing, &mut stats.untrusted_stamp_hashes),
		};
		let environment_at = Instant::now();
		// (a scene with no part to frame is framed by its effects' bounds, below: those with a texture)
		let effects = if plain && geometry.framing.camera.is_some() {
			Arc::new(EffectBindings {
				hash: 0,
				held: Vec::new(),
				particles: Vec::new(),
				beams: Vec::new(),
				trails: Vec::new(),
				missing: Vec::new(),
				ribbon_reasons: HashMap::new(),
				retry: None,
				offline_only: false,
			})
		} else {
			self.effect_bindings(scene, &mut stats.missing, &mut stats.untrusted_stamp_hashes, clip)
		};
		stats.missing.extend(scene.particles.iter().zip(&effects.particles).filter_map(|(emitter, group)| particles::flipbook_incompatible(emitter, group)));
		let wang = |part: &Arc<Part>| materials::part_textures(&part.class, part.material, &part.material_variant, scene.materials.use_2022).is_some_and(|textures| textures.wang);
		stats.missing.extend(self.defaults.wang_missing.iter().filter(|_| scene.parts.iter().any(wang)).cloned());
		let effects_at = Instant::now();
		let (beam_textures, trail_textures) = (effects.beams.clone(), effects.trails.clone());
		// views of their layers alone draw no particle: none is simulated for them (ViewRequest::layers_only),
		// unless the scene has no part to frame and its effects' bounds frame it
		let live_serial = scene.live || clip.is_some_and(|c| c.live_gpu);
		let particles = if geometry.framing.camera.is_some() && !views.is_empty() && views.iter().all(ViewRequest::layers_alone) {
			let empty = Some(effects.particles.iter().map(|_| Vec::new()).collect());
			self.prepare_particles(scene, &effects.particles, empty, live_serial)
		} else if ahead.is_none()
			&& let Some(clip) = clip.filter(|c| c.live_gpu)
			&& geometry.framing.camera.is_some()
			&& let Some(prepared) = live_gpu::frustum_prepare_particles(scene, &effects.particles, views, geometry.framing.camera, &clip.particle_sim)
		{
			prepared
		} else {
			self.prepare_particles(scene, &effects.particles, ahead, live_serial)
		};
		let particles_at = Instant::now();
		drop(effects);
		(stats.particles, stats.emitters, stats.beams, stats.trails) = (particles.drawn(), scene.particles.len(), scene.beams.len(), scene.trails.len());
		stats.assets_ms += assets_start.elapsed().as_secs_f64() * 1000.0;
		let bounds = geometry.framing.camera.or_else(|| effect_bounds(scene, &particles));
		stats.framed = bounds.map(|(min, max)| [min.into(), max.into()]);
		if bounds.is_none() {
			stats.warnings.push("nothing to frame: no part draws and no effect is in the scene (orbit views look at the origin)".to_string());
		}
		let mut lights: Vec<LightData> = scene.lights.iter().filter(|light| light.brightness > 0.0 && light.range > 0.0).map(light_data).collect();
		shared_graze_ranges(&mut lights);
		let direct = match &scene.environment.viewport {
			Some(viewport) => environment::viewport_light(viewport),
			None => environment::direct_light(scene.environment.clock_time, scene.environment.geographic_latitude, scene.environment.environment_diffuse_scale),
		};
		let highlights = if scene.highlights.is_empty() {
			None
		} else if let Some(clip) = clip.filter(|c| c.live_gpu) {
			let mut guard = clip.highlights_cache.lock();
			live_gpu::CachedHighlights::get_or_build(&mut guard, lease.device(), self.id_pipelines(), &scene.highlights, &geometry.part_draws, geometry.instance_count)
		} else {
			highlights::PreparedHighlights::new(lease.device(), self.id_pipelines(), &scene.highlights, &geometry.part_draws, geometry.instance_count).map(Arc::new)
		};
		static PROFILE_PREPARE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
		if *PROFILE_PREPARE.get_or_init(|| std::env::var_os("R_OBJECT_PROFILE").is_some()) {
			let ms = |from: Instant, to: Instant| (to - from).as_secs_f64() * 1000.0;
			eprintln!(
				"profile: prepare split key {:.2} (kept {}), geometry {:.2}, environment {:.2}, effects {:.2}, particles {:.2} ({} drawn), rest {:.2}",
				ms(prepare_start, keyed),
				has_key,
				ms(keyed, assets_start),
				ms(assets_start, environment_at),
				ms(environment_at, effects_at),
				ms(effects_at, particles_at),
				stats.particles,
				ms(particles_at, Instant::now())
			);
		}
		let immutable = !(scene.live || clip.is_some_and(|c| c.live_gpu));
		Ok(Prepared { geometry, view_lights, view: 0, casters: None, immutable, lights, environment, sun_shadows: scene.environment.global_shadows && scene.environment.sun_shadow_maps && direct.strength.max_element() > 0.0, bounds, sun_direction: direct.direction, sun_strength: direct.strength, beam_textures, trail_textures, highlights, particles })
	}

	/// The effects' textures and bind groups ([`EffectBindings`]): the last frames' when they drew the
	/// same textures in the same order, else loaded (on every core) and made now, and kept unless a
	/// local file moved between hashing and reading or a failure was not remembered by the texture
	/// cache. Offline views with missing or stand-in textures stay offline-only (and offline stand-ins
	/// live only on `clip` so the shared cache holds no offline GPU values at rest).
	fn effect_bindings(&self, scene: &Scene, missing: &mut Vec<String>, untrusted: &mut usize, clip: Option<&ClipKept>) -> Arc<EffectBindings> {
		let offline_view = self.assets.is_offline_view();
		let now = Instant::now();
		let dropped = self.dropped_failures(offline_view);
		let levels_now = resources::levels_version();
		if let Some(clip) = clip {
			let mut guard = clip.effects_fast.lock();
			if let Some(fast) = guard.as_mut()
				&& let Some(found) = fast.try_reuse_fast(scene, levels_now, offline_view, now, dropped)
			{
				missing.extend(found.missing.iter().cloned());
				return found;
			}
		}
		let fast_sig = clip.and_then(|_| live_gpu::effect_fast_signature(scene));
		let (hash, local_keys, untrusted_effects) = effect_hash(scene);
		*untrusted += untrusted_effects;
		let matches = |effects: &EffectBindings| {
			effects.hash == hash
				&& (!effects.offline_only || offline_view)
				&& effects.retry.is_none_or(|retry| retry.holds(now, dropped))
				&& effects.held.iter().all(|(texture, view)| texture.held().is_some_and(|held| held.base == 0 && held.view == *view))
		};
		if let Some(clip) = clip
			&& let Some(found) = clip.effects.lock().as_ref().filter(|effects| matches(effects)).cloned()
		{
			if let Some(sig) = fast_sig {
				let mut guard = clip.effects_fast.lock();
				live_gpu::FastEffectBindings::merge_into(&mut guard, scene, sig, levels_now, offline_view, None, found.clone());
				if clip.live_gpu {
					*clip.effects.lock() = None;
				}
			}
			missing.extend(found.missing.iter().cloned());
			return found;
		}
		if let Some(found) = self.effect_bindings.lock().iter().find(|effects| matches(effects)).cloned() {
			if let (Some(clip), Some(sig)) = (clip, fast_sig) {
				let mut guard = clip.effects_fast.lock();
				live_gpu::FastEffectBindings::merge_into(&mut guard, scene, sig, levels_now, offline_view, None, found.clone());
			}
			missing.extend(found.missing.iter().cloned());
			return found;
		}
		let stand_ins = clip.map(|clip| &clip.stand_ins);
		let failures_before = self.failures(offline_view);
		let offline_errors_before = offline_view.then(|| self.offline_errors());
		let failed_before = missing.len();
		// the effects' textures loaded on every core first (as the parts' are, prepare_geometry), held
		// until their bind groups hold them; one after another, a recorded fight's 145 particle and beam
		// textures took 160 ms of its first frame. A failed one fails again below, where it is reported
		let mut waiting = false;
		let mut preload = |uris: std::collections::HashSet<String>, usage: TextureUse| -> HashMap<String, Arc<GpuTexture>> {
			if let Some(stream) = self.effect_stream() {
				return uris.into_iter().filter_map(|uri| {
					match stream.image(self, &uri, usage) {
						Ok(texture) => Some((uri, texture)),
						Err(error) => {
							waiting |= error.is::<streaming::Pending>();
							None
						}
					}
				}).collect();
			}
			// those already loaded found here, the rest loaded together (a clip's frames find them all)
			let mut found: Vec<(String, Arc<GpuTexture>)> = Vec::new();
			let wanted: Vec<&String> = uris
				.iter()
				.filter(|uri| {
					let lookup = local_keys.get(uri.as_str()).cloned().unwrap_or_else(|| content_key(uri));
					let hit = self.textures.get(&(lookup.clone(), usage)).or_else(|| {
						offline_view.then(|| stand_ins.and_then(|s| s.0.lock().get(&(lookup, usage)).cloned())).flatten()
					});
					match hit.filter(|texture| texture.held().is_some_and(|held| held.base == 0)) {
						Some(texture) => {
							found.push(((*uri).clone(), texture));
							false
						}
						None => true,
					}
				})
				.collect();
			let load = |uri: &&String| self.load_whole_in(uri, usage, stand_ins).ok().map(|texture| ((*uri).clone(), texture));
			if live_serial(scene, wanted.len()) || wanted.len() < 2 || !crate::par::spread(wanted.len(), 8) {
				found.extend(wanted.iter().filter_map(load));
			} else {
				found.par_extend(wanted.par_iter().filter_map(load));
				// the decodes' buffers freed on rayon's workers, given back (as prepare_geometry's): kept by
				// their heaps they held 240 MB through a GUI still's view
				crate::release_free_memory();
			}
			found.into_iter().collect()
		};
		let loaded_by_uri = preload(
			scene
				.particles
				.iter()
				.filter_map(|emitter| emitter.texture.clone())
				.chain(scene.particles.iter().filter_map(|emitter| emitter.layer_textures().0).map(str::to_string))
				.chain(scene.beams.iter().filter_map(|beam| beam.texture.as_deref()).chain(scene.trails.iter().filter_map(|trail| trail.texture.as_deref())).map(str::to_string))
				.collect(),
			TextureUse::Color,
		);
		// the particles' warps, read as data
		let warps_by_uri = preload(scene.particles.iter().filter_map(|emitter| emitter.layer_textures().1).map(str::to_string).collect(), TextureUse::Data);
		let all_stable = loaded_by_uri.iter().chain(&warps_by_uri).all(|(uri, texture)| proof_matches(uri, &texture.proof, &local_keys));
		let has_offline_stand_in = offline_view && loaded_by_uri.values().chain(warps_by_uri.values()).any(|texture| texture.stand_in.is_some());
		let mut ribbon_reasons = HashMap::new();
		let beams = self.beam_textures_with(scene, &loaded_by_uri, missing, &mut ribbon_reasons);
		let trails = self.trail_textures_with(scene, &loaded_by_uri, missing, &mut ribbon_reasons);
		let particles = self.particle_groups_with(scene, &loaded_by_uri, &warps_by_uri, missing);
		let held = loaded_by_uri.values().chain(warps_by_uri.values()).filter_map(|texture| texture.held().map(|held| (texture.clone(), held.view))).collect();
		let effect_missing = missing[failed_before..].to_vec();
		let offline_fallback = offline_errors_before.is_some_and(|before| self.offline_errors() > before) || has_offline_stand_in;
		let had_failures = !effect_missing.is_empty() || offline_fallback;
		let retry = had_failures.then(|| prepared::Retry::of(failures_before, self.failures(offline_view))).flatten();
		let offline_only = offline_view && had_failures;
		let made = Arc::new(EffectBindings { hash, held, particles, beams, trails, missing: effect_missing, ribbon_reasons, retry, offline_only });
		// An absent image is not a failed image. Never memoize a partial set in the
		// per-URI, clip or renderer caches, even if an unrelated failure has a retry time.
		if all_stable && !waiting {
			let mut stored_in_fast = false;
			if let Some(clip) = clip {
				let keep_in_clip = !had_failures || retry.is_some() || offline_view;
				if let Some(sig) = fast_sig
					&& (keep_in_clip || clip.live_gpu)
				{
					let live_retry = (had_failures && retry.is_none() && !offline_view)
						.then(|| (Instant::now() + crate::testing::kept_for(resources::FAILURE_TTL), self.dropped_failures(offline_view)));
					let mut guard = clip.effects_fast.lock();
					live_gpu::FastEffectBindings::merge_into(
						&mut guard,
						scene,
						sig,
						resources::levels_version(),
						offline_view,
						live_retry,
						made.clone(),
					);
					stored_in_fast = clip.live_gpu;
				}
				if keep_in_clip && !stored_in_fast {
					*clip.effects.lock() = Some(made.clone());
				} else if stored_in_fast {
					*clip.effects.lock() = None;
				}
			}
			if !stored_in_fast && !has_offline_stand_in && (!had_failures || retry.is_some()) {
				let mut kept = self.effect_bindings.lock();
				kept.retain(|existing| !(existing.hash == hash && (!offline_only || existing.offline_only)));
				if kept.len() >= EFFECT_BINDINGS_KEPT {
					kept.remove(0);
				}
				kept.push(made.clone());
			}
		}
		made
	}

	/// The parts' draws, instance buffer and light grid, whether the scene is moving (some of its parts
	/// were kept from an earlier scene, others changed), and whether every load that failed is a failure
	/// the resource caches remember (prepared::Retry). A part kept from an earlier scene under the same
	/// material configuration (`prepared::Preparations::parts`) is laid out again as it was prepared;
	/// the others are prepared now and kept when their assets loaded. A live scene's parts are not
	/// kept: its skinned meshes are written over in place. `plain_maps`: neither material maps nor a light grid
	/// are made; the caller's `key` says so, as the geometry is kept under it.
	#[allow(clippy::too_many_arguments)]
	fn prepare_geometry(&self, scene: &Scene, stats: &mut RenderStats, neon_share: f32, key: Option<&prepared::SceneKey>, lease: &reuse::Lease, views: &[ViewRequest], defer_maps: bool, last: Option<prepared::LastFrame>, clip: Option<&ClipKept>, plain_maps: bool) -> Result<GeometryOutcome> {
		let stand_ins = clip.map(|clip| &clip.stand_ins);
		let assets_start = Instant::now();
		let requests_before = clip.map(|clip| clip.maps.requests());
		let profile = std::env::var_os("R_OBJECT_PROFILE").is_some();
		let missing_before = stats.missing.len();
		let offline_view = self.assets.is_offline_view();
		let offline_errors_before = offline_view.then(|| self.offline_errors());
		// the textures loaded whole below whose levels could not be read: not a failure the texture
		// cache remembers
		let mut remembered = true;
		// (without a Studio install, r-object's own art: own_art)
		let mut surface_missing = None;
		let surface_maps = scene
			.parts
			.iter()
			.any(|part| surface_groups(part) != 0)
			.then(|| {
				let albedo = self.surface_image(SURFACE_ALBEDO);
				let normal = self.surface_image(SURFACE_NORMAL);
				remembered &= self.remembered(&albedo, SURFACE_ALBEDO) && self.remembered(&normal, SURFACE_NORMAL);
				albedo.and_then(|albedo| normal.map(|normal| (albedo, normal))).map_err(|error| surface_missing = Some(format!("surface atlas: {error:#}"))).ok()
			})
			.flatten();
		let highlighted: std::collections::HashSet<usize> = scene.highlights.iter().flat_map(|highlight| highlight.parts.iter().copied()).collect();
		let kept_glass: std::collections::HashSet<usize> = scene.kept_glass.iter().copied().collect();
		let flags: Vec<u8> = (0..scene.parts.len()).map(|position| u8::from(highlighted.contains(&position)) | (u8::from(kept_glass.contains(&position)) << 1)).collect();
		let context = PartContext { neon_share, use_2022: scene.materials.use_2022, viewport: scene.environment.viewport.is_some(), surface_maps: surface_maps.is_some(), play: scene.play, stand_ins, local_keys: key.map(|key| &key.local_keys), unfinished: Default::default() };
		let table = (key.is_some() || clip.is_some_and(|c| c.live_gpu))
			.then(|| prepared::part_context(&scene.materials, neon_share, context.viewport, context.surface_maps, context.play));
		// the parts the last frame of a clip prepared the same (prepared::ClipGeometry), the others looked
		// for among the kept ones. When the part count changed (parts spawned or despawned mid-clip),
		// unchanged parts are still taken from the last clip frame by key so they are not prepared anew.
		let last = last.filter(|_| prepared::clip_geometry() != prepared::ClipGeometryMode::Off);
		let failures_hold = last.as_ref().is_some_and(|last| last.retry.map_or(offline_view, |retry| retry.holds(Instant::now(), self.dropped_failures(offline_view))));
		let same_count = matches!((&last, key, &table), (Some(last), Some(key), Some(table)) if last.key.parts.len() == key.parts.len() && last.context == *table);
		let reused: Vec<bool> = match (&last, key, &table) {
			(Some(last), Some(key), Some(_)) if same_count => (0..scene.parts.len()).map(|position| last.same_part(position, key, &flags, failures_hold)).collect(),
			_ => vec![false; scene.parts.len()],
		};
		let mut from_last: Vec<Option<Arc<prepared::PreparedPart>>> = match (&last, key, &table) {
			(Some(last), _, _) if same_count => (0..scene.parts.len()).map(|position| reused[position].then(|| last.geometry.parts[position].clone())).collect(),
			(Some(last), Some(key), Some(table)) if last.context == *table => last.lookup_by_key(key, &flags, failures_hold),
			_ => vec![None; scene.parts.len()],
		};
		let mut kept: Vec<Option<Arc<prepared::PreparedPart>>> = match (key, &table) {
			(Some(key), Some(table)) => self.preparations.parts_where(table, key, &flags, |position| from_last[position].is_none()),
			_ => vec![None; scene.parts.len()],
		};
		let mut kept_had_failures = vec![false; scene.parts.len()];
		let mut skipped_missing = false;
		{
			let mut reported_guard = clip.map(|clip| clip.reported_parts.lock());
			for (position, (slot, last_part)) in kept.iter_mut().zip(from_last.drain(..)).enumerate() {
				if let Some(part) = last_part {
					if !part.material_missing.is_empty() || !part.missing.is_empty() {
						kept_had_failures[position] = true;
						stats.any_missing = true;
						let already = reported_guard.as_mut().is_some_and(|seen| !seen.insert(part.id));
						if already {
							skipped_missing = true;
						} else {
							stats.missing.extend(part.material_missing.iter().cloned());
							stats.missing.extend(part.missing.iter().cloned());
						}
					} else if same_count && let Some(last) = &last {
						kept_had_failures[position] = last.had_failures.get(position).copied().unwrap_or(false);
					}
					*slot = Some(part);
				}
			}
		}
		let fresh: Vec<usize> = kept.iter().enumerate().filter(|(_, part)| part.is_none()).map(|(position, _)| position).collect();

		// Load every new part's mesh and textures in parallel (the caches de-duplicate concurrent loads).
		// Skinned meshes perform substantial per-vertex CPU skinning with no shared lock contention, so
		// parallelize across parts whenever two or more fresh parts have skeletons even on clip threads.
		let loads_before = self.meshes.misses.load(std::sync::atomic::Ordering::Relaxed) + self.textures.misses.load(std::sync::atomic::Ordering::Relaxed);
		let looked_up = Instant::now();
		let phase = Instant::now();
		let mesh_for = |index: usize, part: &Part| self.part_mesh(part).map(|drawn| self.skinned_checked(part, drawn, scene.live.then_some(index)));
		let parallel_meshes = !live_serial(scene, fresh.len()) && (crate::par::spread(fresh.len(), CLIP_PARTS) || fresh.iter().filter(|&&index| scene.parts[index].skeleton.is_some()).count() >= 2);
		let meshes: Vec<PartMesh> = if parallel_meshes {
			fresh.par_iter().map(|&index| mesh_for(index, &scene.parts[index])).collect()
		} else {
			fresh.iter().map(|&index| mesh_for(index, &scene.parts[index])).collect()
		};
		if profile {
			eprintln!("profile: meshes {:.1} ms", phase.elapsed().as_secs_f64() * 1000.0);
		}
		self.memory_checkpoint("meshes");
		let phase = Instant::now();
		// what the preload (and playable checks) load is held until the parts' materials hold it: past the
		// texture cache's budget, a texture let go of before its parts were prepared was loaded again for them
		let preloaded: Mutex<Vec<Arc<GpuTexture>>> = Mutex::default();
		let streaming = clip.map(|clip| (&clip.maps, &preloaded));
		// (a part drawn without its appearance in a recording of play is settled: reported, but kept for
		// later frames as a part whose assets loaded, not prepared again each frame)
		let mut resolved = each_of(scene, &fresh, |_, part| {
			let mut missing = Vec::new();
			let material = self.part_material(part, &scene.materials, &mut missing, stand_ins, streaming);
			(material, missing, None::<(Part, String)>)
		});
		if scene.play {
			// Check each unique SurfaceAppearance MaterialKey's textures once across all fresh parts rather than
			// repeating failed offline lookups for every shared foliage/effect card.
			let mut part_key: Vec<Option<usize>> = Vec::with_capacity(resolved.len());
			let key_errors: Vec<Option<String>> = {
				let mut unique_keys: Vec<&MaterialKey> = Vec::new();
				let mut key_index: HashMap<&MaterialKey, usize> = HashMap::new();
				for (&pos, (material, ..)) in fresh.iter().zip(&resolved) {
					if scene.parts[pos].surface_appearance.is_some() {
						let idx = *key_index.entry(&material.key).or_insert_with(|| {
							let idx = unique_keys.len();
							unique_keys.push(&material.key);
							idx
						});
						part_key.push(Some(idx));
					} else {
						part_key.push(None);
					}
				}
				if unique_keys.is_empty() {
					Vec::new()
				} else {
					type CheckedTexture = Result<Arc<GpuTexture>, String>;
					let checked: Mutex<HashMap<(String, TextureUse), CheckedTexture>> = Mutex::default();
					let check_key = |key: &&MaterialKey| -> Option<String> {
						key.textures().find_map(|(uri, usage)| {
							let k = (uri.to_string(), usage);
							if let Some(prev) = checked.lock().get(&k) {
								return prev.as_ref().err().cloned();
							}
							let res = self.load_texture_in(uri, usage, stand_ins).map_err(|e| format!("{e:#}"));
							if let Ok(tex) = &res {
								preloaded.lock().push(tex.clone());
							}
							let err = res.as_ref().err().cloned();
							checked.lock().entry(k).or_insert(res);
							err
						})
					};
					if live_serial(scene, unique_keys.len()) || !crate::par::spread(unique_keys.len(), 8) {
						unique_keys.iter().map(check_key).collect()
					} else {
						unique_keys.par_iter().map(check_key).collect()
					}
				}
			};
			if !key_errors.is_empty() {
				for ((&pos, key_idx), (material, missing, without)) in fresh.iter().zip(part_key).zip(&mut resolved) {
					if let Some(idx) = key_idx
						&& let Some(error) = &key_errors[idx]
					{
						let part = &scene.parts[pos];
						let appearance = part.surface_appearance.as_ref().expect("key_idx set only with surface_appearance");
						let (plain, reason) = Self::unplayable_part(part, appearance, error);
						*material = self.part_material(&plain, &scene.materials, missing, stand_ins, streaming);
						*without = Some((plain, reason));
					}
				}
			}
		}
		if profile {
			eprintln!("profile: materials {:.1} ms", phase.elapsed().as_secs_f64() * 1000.0);
		}
		self.memory_checkpoint("materials");
		// the decodes' buffers, freed on rayon's workers, stay with each worker's heap until it allocates
		// again: given back now (a map's textures left 400 MB so, through every later view); not when
		// nothing was loaded (a clip's moved parts prepared again, every frame, waited for a collect on
		// every pool thread)
		if !fresh.is_empty() && self.meshes.misses.load(std::sync::atomic::Ordering::Relaxed) + self.textures.misses.load(std::sync::atomic::Ordering::Relaxed) > loads_before {
			crate::release_free_memory();
		}
		let phase = Instant::now();
		let mut keys = Vec::with_capacity(resolved.len());
		let mut complete = Vec::with_capacity(resolved.len());
		let mut material_missing: Vec<Vec<String>> = Vec::with_capacity(resolved.len());
		let mut plain: Vec<Option<Part>> = Vec::with_capacity(resolved.len());
		for (material, mut missing, without) in resolved {
			complete.push(missing.is_empty());
			stats.missing.extend(missing.iter().cloned());
			keys.push(material);
			plain.push(without.map(|(part, reason)| {
				stats.missing.push(reason.clone());
				missing.push(reason);
				part
			}));
			material_missing.push(missing);
		}
		{
			let unique: Vec<&MaterialKey> = keys.iter().map(|material| &material.key).collect::<std::collections::HashSet<_>>().into_iter().collect();
			if profile {
				eprintln!("profile: {} unique material keys", unique.len());
			}
			let load = |key: &&MaterialKey| {
				for (uri, usage) in key.textures() {
					let start = Instant::now();
					let result = self.load_texture_in(uri, usage, stand_ins);
					let elapsed = start.elapsed().as_secs_f64() * 1000.0;
					if profile && elapsed > 20.0 {
						eprintln!("profile: slow texture {elapsed:.1} ms {uri} ok={}", result.is_ok());
					}
					if let Ok(texture) = result {
						preloaded.lock().push(texture);
					}
				}
			};
			// as each_part
			if live_serial(scene, unique.len()) || !crate::par::spread(unique.len(), 8) {
				unique.iter().for_each(load);
			} else {
				unique.par_iter().for_each(load);
			}
			// Also preload unique decal textures across fresh parts in parallel: a single part carrying
			// hundreds or thousands of decals otherwise loads them one by one inside prepare_part.
			let decals: Vec<String> = fresh
				.iter()
				.filter_map(|&position| {
					let part = &scene.parts[position];
					(!part.shadow_only && !part.decals.is_empty()).then_some(&part.decals)
				})
				.flatten()
				.filter(|decal| decal.transparency < 1.0 && !decal.texture.is_empty())
				.map(decal_image_key)
				.collect::<std::collections::HashSet<_>>()
				.into_iter()
				.collect();
			if !decals.is_empty() {
				let load_decal = |uri: &String| {
					if let Ok(texture) = self.decal_texture(uri, stand_ins) {
						preloaded.lock().push(texture);
					}
				};
				if live_serial(scene, decals.len()) || !crate::par::spread(decals.len(), 8) {
					decals.iter().for_each(load_decal);
				} else {
					decals.par_iter().for_each(load_decal);
				}
			}
		}
		if clip.is_none() || self.materials.lock().len() > 2048 {
			self.materials.lock().retain(|_, material| material.strong_count() > 0);
		}
		if profile {
			eprintln!("profile: textures {:.1} ms", phase.elapsed().as_secs_f64() * 1000.0);
		}
		self.memory_checkpoint("textures");
		// (without a Studio install, r-object's own noise: own_art; should it not load, Organic materials tile regularly)
		let organic = kept.iter().flatten().any(|part| part.organic) || keys.iter().any(|material| material.flags & TEX_ORGANIC != 0);
		let organic_noise = organic.then(|| self.surface_image(ORGANIC_NOISE)).and_then(|noise| {
			remembered &= self.remembered(&noise, ORGANIC_NOISE);
			noise.map_err(|error| stats.missing.push(format!("Organic pattern noise: {error:#}"))).ok()
		});
		stats.missing.extend(surface_missing);
		stats.assets_ms = assets_start.elapsed().as_secs_f64() * 1000.0;

		let phase = Instant::now();
		let inputs: Vec<PartInput> =
			fresh.iter().copied().zip(meshes).zip(keys).zip(material_missing).zip(plain).map(|((((position, mesh), material), mat_missing), plain)| (position, mesh, material, mat_missing, plain)).collect();
		let prepare = |(position, mesh, material, mat_missing, plain): PartInput| {
			let (part, stable) = self.prepare_part(plain.as_ref().unwrap_or(&scene.parts[position]), mesh, material, mat_missing, flags[position], &context);
			(Arc::new(part), stable)
		};
		// as each_part
		let prepared_results: Vec<(Arc<prepared::PreparedPart>, bool)> = if live_serial(scene, inputs.len()) || !crate::par::spread(inputs.len(), CLIP_PARTS) { inputs.into_iter().map(&prepare).collect() } else { inputs.into_par_iter().map(&prepare).collect() };
		let mut prepared: Vec<Arc<prepared::PreparedPart>> = Vec::with_capacity(prepared_results.len());
		let mut fresh_stable: Vec<bool> = Vec::with_capacity(prepared_results.len());
		{
			let mut reported_guard = clip.map(|clip| clip.reported_parts.lock());
			for (part, stable) in prepared_results {
				if !part.material_missing.is_empty() || !part.missing.is_empty() {
					stats.any_missing = true;
					if let Some(seen) = reported_guard.as_mut() {
						seen.insert(part.id);
					}
				}
				stats.missing.extend(part.missing.iter().cloned());
				fresh_stable.push(stable && !(part.streaming && key.is_some()));
				prepared.push(part);
			}
		}
		let all_stable = fresh_stable.iter().all(|&stable| stable);
		// a scene the GPU cannot hold fails as a whole, rather than drawing what fit; a live view's frame draws what fit
		// (ClipKept::live)
		if !clip.is_some_and(|clip| clip.room_degrades)
			&& let Some(full) = stats.missing.iter().find(|reason| reason.contains(GPU_FULL))
		{
			return Err(anyhow!("{} parts: {full}", scene.parts.len()));
		}
		// a part whose assets all loaded and matched the key's stamps is kept for later scenes (a
		// missing or moving one may load cleanly next time); a skinned part's pose is cached by the
		// skins themselves. Skip publishing parts to the shared table when an offline view hit any
		// offline miss or silent fallback (e.g. pack layers, Head mesh).
		let offline_fallback = offline_errors_before.is_some_and(|before| self.offline_errors() > before);
		if !offline_fallback && let (Some(key), Some(table)) = (key, &table) {
			let keep = fresh
				.iter()
				.zip(&prepared)
				.zip(&complete)
				.zip(&fresh_stable)
				.filter(|(((position, part), complete), stable)| **stable && **complete && part.missing.is_empty() && scene.parts[**position].skeleton.is_none());
			self.preparations.keep_parts(table, keep.map(|(((position, part), _), _)| (&key.parts[*position][..], flags[*position], part.clone())));
		}
		let moving = !prepared.is_empty() && prepared.len() < scene.parts.len();
		// which parts a later frame of this clip may take as they are (`ClipGeometry` is clip-private
		// and never shared with online views): parts whose assets loaded cleanly, skinned parts in
		// recorded clips, and parts with remembered failures (guarded by `had_failures` + `LastFrame::retry`
		// so expired or dropped failures retry on schedule).
		let mut reusable: Vec<bool> = kept.iter().map(Option::is_some).collect();
		let mut had_failures = kept_had_failures;
		for (((position, part), complete), stable) in fresh.iter().zip(&prepared).zip(&complete).zip(&fresh_stable) {
			let material_offline_fallback = offline_fallback && !*complete;
			reusable[*position] = !material_offline_fallback && *stable && (scene.parts[*position].skeleton.is_none() || !scene.live);
			had_failures[*position] = !*complete || !part.missing.is_empty() || !part.material_missing.is_empty() || offline_fallback;
		}

		// the frame's parts in order, each part's instances and draws after those before it: the last
		// frame's with the parts that changed written over, where those draw as much as they did there
		let mut prepared = prepared.into_iter();
		let parts: Vec<Arc<prepared::PreparedPart>> = kept.into_iter().map(|part| part.unwrap_or_else(|| prepared.next().expect("a part prepared for each one not kept"))).collect();
		let last_geom_id = last.as_ref().map_or(0, |last| last.geometry.clip_geom_id);
		let (laid, patched_ok) = match (last.as_ref().and_then(|last| last.patched(&parts, &reused)), prepared::clip_geometry()) {
			(Some(patched), prepared::ClipGeometryMode::Check) => {
				if let Some(difference) = prepared::Layout::of(&parts).difference(&patched) {
					panic!("a clip frame's layout patched from the last frame's differs from the one laid out anew: {difference}");
				}
				(patched, true)
			}
			(Some(patched), _) => (patched, true),
			(None, _) => (prepared::Layout::of(&parts), false),
		};
		drop(last);
		let prepared::Layout { mut instances, draws, part_draws, draw_parts, drawn, offsets } = laid;
		cluster_boxes(&mut instances);
		// the detail normal maps where a part draws one (pre-2022 Plastic, Concrete, Slate and Wood)
		let detail_maps = (!scene.materials.use_2022 && instances.iter().any(|instance| instance.lobe[2] > 0.0)).then(|| self.draw_detail_maps(&mut stats.missing)).flatten();
		if profile {
			eprintln!("profile: parts {:.1} ms ({} of {} prepared)", phase.elapsed().as_secs_f64() * 1000.0, fresh.len(), scene.parts.len());
		}
		let parts_at = Instant::now();
		drop(preloaded);
		// (one zeroed for a buffer that holds none; not the layout's, which the next frame starts from)
		let none = instances.is_empty();
		if none {
			instances.push(InstanceData::zeroed());
		}
		// the material maps whole now, as the meshes went up, unless the views could sample much less
		// of them: then each view's feedback says what (render::residency); or a clip's residency
		// decides at the views (the estimate took 1.15 ms of a 5,053-part map's frame)
		let framing = scene.framing_drawn(&drawn);
		// (views of their layers alone bind none: `layers_plain`)
		if !defer_maps && !plain_maps && !residency::worth_feedback(&draws, &instances, views, framing.camera, self.residency_from.load(std::sync::atomic::Ordering::Relaxed)) {
			let mut seen = std::collections::HashSet::new();
			let whole: Vec<(&Arc<GpuTexture>, u32)> = draws
				.iter()
				.flat_map(|draw| draw.material.maps.iter().flatten())
				.filter(|map| map.id != 0 && map.held().is_none_or(|held| held.base > 0) && seen.insert(map.id))
				.map(|map| (map, 0))
				.collect();
			self.read_maps(&whole, scene, stats, clip.is_some_and(|clip| clip.room_degrades))?;
			self.memory_checkpoint("maps whole");
		}
		let maps_at = Instant::now();
		// A cached preparation takes these out of the lease before it returns. Uncached renders
		// still give their memory back to the pool, including live scenes and failed asset loads.
		let instance_buffer = lease.buffer("instances", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&instances));
		let no_lights = lease.buffer("no lights", wgpu::BufferUsages::STORAGE, bytemuck::bytes_of(&LightData::zeroed()));
		// the light grid only exists with GlobalShadows (lg-terms: OutdoorAmbient lights a roofed
		// floor fully without them)
		let buffers_at = Instant::now();
		self.memory_checkpoint("parts prepared");
		let light_grid_start = Instant::now();
		let mut live_grid = None;
		let mut grid_for = None;
		let mut grid_place = None;
		let grid = if scene.environment.global_shadows && light_grid_enabled() && !plain_maps {
			let sun = grid_sun_for(scene, views, &framing);
			let light_box = light_box::first(scene, views, framing.camera, clip.map(|clip| &clip.light_boxes));
			grid_for = Some(lightgrid::MadeFor::new(scene, light_box, sun));
			grid_place = lightgrid::place_in(scene, light_box, sun);
			if clip.is_some_and(|clip| clip.live_gpu) && resident_grid_enabled() {
				live_grid = resident_grid_with_prewarm(&self.gpu, lease, Some(&self.prewarm), scene, sun, light_box, None, None, None);
				live_grid.as_ref().map(|grid| grid.drawn.clone())
			} else {
				self.light_grid(scene, lease, sun, light_box, clip.is_some())
			}
		} else {
			None
		};
		self.memory_checkpoint("light grid");
		stats.light_grid_ms = light_grid_start.elapsed().as_secs_f64() * 1000.0;

		let instance_count = instances.len();
		// what it owns, and what it holds that its caches own too (prepared::Preparations::insert)
		let bytes = grid.as_ref().map_or(0, |grid| grid.bytes) + instance_buffer.size() + no_lights.size() + std::mem::size_of_val(draws.as_slice()) as u64;
		// (counted for a scene kept whole: a moving one is not, prepare)
		let held = if moving { 0 } else { Self::held_by(&draws, organic_noise.as_ref(), surface_maps.as_ref()) };
		let clip_geom_id = if let Some(clip_ref) = clip.filter(|clip| !clip.live_gpu) {
			let to_id = blend_order::next_clip_geom_id();
			let edits = (patched_ok && last_geom_id != 0).then(|| {
				reused
					.iter()
					.enumerate()
					.filter(|&(_, &same)| !same)
					.map(|(pos, _)| blend_order::PendingEdit {
						part: pos as u32,
						first_draw: offsets[pos].1,
						draw_count: parts[pos].draws.len() as u32,
						full: false,
					})
					.collect()
			});
			clip_ref.blend_listed.record_delta(last_geom_id, to_id, edits, parts.len());
			to_id
		} else {
			0
		};
		let prepared = prepared::PreparedGeometry {
			draws,
			instances: instance_buffer,
			no_lights,
			light_grid: grid.as_ref().map(|grid| (grid.view.clone(), grid.origin, grid.size, grid.sun)),
			light_grid_texture: grid.as_ref().map(|grid| grid.texture.clone()),
			grid_for,
			grid_place,
			framing,
			organic_noise,
			surface_maps,
			detail_maps,
			part_draws,
			parts,
			draw_parts,
			instance_count,
			bytes,
			held,
			missing: if moving { Vec::new() } else { stats.missing[missing_before..].to_vec() },
			families: std::sync::OnceLock::new(),
			local_fillers: Arc::new(std::sync::OnceLock::new()),
			listed: Arc::new(std::sync::OnceLock::new()),
			clip_geom_id,
			frame_views: Arc::new(std::sync::OnceLock::new()),
			since: prepared::Since::new(0, Vec::new(), Vec::new()),
		};
		if none {
			instances.clear();
		}
		// (kept as the parts laid them, which a later frame's changed parts are: the boxes come anew each frame)
		for instance in &mut instances {
			(instance.cluster_low, instance.cluster_high) = ([0.0; 4], [0.0; 4]);
		}
		let frame = table.map(|context| prepared::FramePieces { context, flags, reusable, had_failures, instances, drawn, offsets });
		if profile {
			let ms = |from: Instant, to: Instant| (to - from).as_secs_f64() * 1000.0;
			eprintln!(
				"profile: geometry split lookup {:.2}, loads and parts {:.2}, maps {:.2}, buffers {:.2}, grid {:.2}, rest {:.2}",
				ms(assets_start, looked_up),
				ms(looked_up, parts_at),
				ms(parts_at, maps_at),
				ms(maps_at, buffers_at),
				stats.light_grid_ms,
				(Instant::now() - buffers_at).as_secs_f64() * 1000.0 - stats.light_grid_ms
			);
		}
		// What it asked for may be shared by every part (an atlas): the next frame prepares it again.
		let whole = key.is_none() || clip.is_none_or(|clip| !clip.maps.active()) || clip.map(|clip| clip.maps.requests()) == requests_before;
		Ok((prepared, moving, frame, remembered, offline_fallback, all_stable && whole, skipped_missing, live_grid))
	}

	/// The pipeline cache to disk at a clip's end, its frames having left it ([`ClipKept`]).
	pub fn save_clip_pipelines(&self) {
		if self.gpu.save_pipeline_cache() {
			crate::release_thread_memory();
		}
	}

	/// Monotonic count of offline-view misses across the preparation caches.
	fn offline_errors(&self) -> u64 {
		self.meshes.offline_errors() + self.textures.offline_errors() + self.packs.offline_errors() + self.skins.sources.offline_errors()
	}

	/// Whether a texture [`Renderer::load_whole`] gave (`loaded`) loaded, or failed as the texture cache
	/// remembers (not its levels: the GPU's memory, its file), so a kept preparation may stand on the
	/// failure until it is retried (prepared::Retry).
	fn remembered<T>(&self, loaded: &Result<T>, uri: &str) -> bool {
		if self.surface_stream().is_some() {
			return loaded.is_ok() || self.textures.failed(&(content_key(uri), TextureUse::Data));
		}
		loaded.is_ok() || self.load_texture(uri, TextureUse::Data).is_err()
	}

	/// What the resource caches a scene's preparation loads through remember of failed loads now
	/// (prepared::Failures).
	fn failures(&self, offline_view: bool) -> prepared::Failures {
		prepared::Failures::default().and(self.meshes.failures_for(offline_view)).and(self.textures.failures_for(offline_view)).and(self.packs.failures_for(offline_view))
	}

	/// The failures those caches let go of before their time, so far ([`Renderer::failures`]).
	#[doc(hidden)]
	pub fn dropped_failures(&self, offline_view: bool) -> u64 {
		self.meshes.dropped_failures_for(offline_view) + self.textures.dropped_failures_for(offline_view) + self.packs.dropped_failures_for(offline_view)
	}

	/// Each view's light grid: the preparation's, where it lies in the view's box and carries the sun these views read. A
	/// kept preparation may have neither (made for another camera; [`grid_sun_for`]: for views that saw nothing past their
	/// sun shadow maps, or under another sun, a clip's ClockTime moving), and one for several views is cut to the first's:
	/// such a view draws the grid made for it (kept by its own key), and the preparation stays as kept.
	fn view_lights(&self, scene: &Scene, geometry: &prepared::PreparedGeometry, views: &[ViewRequest], lease: &reuse::Lease, clip: Option<&ClipKept>) -> Vec<ViewLight> {
		let boxes = light_box::of_views(scene, views, geometry.framing.camera, clip.map(|clip| &clip.light_boxes));
		let sun = geometry.grid_for.and_then(|_| grid_sun_for(scene, views, &geometry.framing));
		let sunlit = geometry.light_grid.as_ref().is_none_or(|(_, _, _, carried)| sun.is_none() || *carried == sun);
		boxes
			.into_iter()
			.map(|light_box| {
				let place = geometry.placed_in(scene, light_box, sun);
				let sun_apart = place.is_some_and(|place| place.sun_apart);
				let grid = if sunlit && (light_box.is_none() || geometry.grid_place == place) {
					geometry.light_grid.clone()
				} else {
					self.light_grid(scene, lease, sun, light_box, clip.is_some()).map(|grid| (grid.view.clone(), grid.origin, grid.size, grid.sun))
				};
				ViewLight { light_box, sun_apart, grid }
			})
			.collect()
	}

	/// The light grid (`lightgrid::build`), kept by the parts that fill it: a clip whose moving parts
	/// do not fill it (meshes, invisible or shadowless parts) builds it once. A scene following one
	/// with as many fillers (a clip's next frame, its limbs moved) is updated from that one's grid
	/// where they differ (`lightgrid::build_in`, exactly the grid built anew), and drawn as that grid
	/// was where none of its voxels changed, else from a copy of its texture with the voxels that changed
	/// written over it. A scene's first grid keeps only what tells the next one so, a clip's (`clip`) what
	/// updates it.
	fn light_grid(&self, scene: &Scene, lease: &reuse::Lease, sun: Option<Vec3>, light_box: Option<light_box::LightBox>, clip: bool) -> Option<Arc<prepared::PreparedGrid>> {
		let key = lightgrid::key(scene, sun, light_box);
		if let Some(grid) = self.preparations.grid(&key) {
			return Some(grid);
		}
		let (moving, drawn, mut state) = if let Some(prewarmed) = self.prewarm.take_light_grid(&key) {
			(false, None, prewarmed)
		} else {
			let (previous, drawn) = self.preparations.take_grid_state(lightgrid::filler_count(scene)).unzip();
			let moving = previous.is_some();
			let state = lightgrid::build_in(scene, previous, moving || clip, sun, light_box)?;
			(moving, drawn, state)
		};
		let prepared = draw_grid(&self.gpu, lease, &state, sun, drawn.flatten(), None)?;
		// a moving scene's grid is not kept by its parts
		if !moving && self.preparations.keep_grid(key, prepared.clone()) {
			lease.hand_out(&prepared.texture);
		}
		if !state.kept() {
			state.forget();
		}
		// one kept to update holds the grid drawn from it, out of the lease's pool: the next grid starts from its texture
		let drawn = state.kept().then(|| {
			lease.hand_out(&prepared.texture);
			prepared.clone()
		});
		self.preparations.keep_grid_state(state, drawn);
		Some(prepared)
	}

	/// One part's draws and instances, indexed from its own first instance and draw
	/// ([`Renderer::prepare_geometry`] lays them out after the parts before it). Also returns
	/// whether every local resource loaded for the part matched `context.local_keys` (the stamps
	/// encoded into `SceneKey`).
	#[doc(hidden)]
	pub fn prepare_part(&self, part: &Part, mesh: PartMesh, material: PartMaterial, material_missing: Vec<String>, place: u8, context: &PartContext<'_>) -> (prepared::PreparedPart, bool) {
		let local_keys = context.local_keys;
		let mut out = prepared::PreparedPart {
			id: prepared::PreparedPart::next_id(),
			streaming: material.streaming,
			instances: Vec::new(),
			draws: Vec::new(),
			main: None,
			drawn: mesh.as_ref().ok().map(|((mesh, local, _), ..)| transformed_bounds(local, mesh.drawn)),
			organic: material.flags & TEX_ORGANIC != 0,
			plain: !material.varied && matches!(part.material, materials::PLASTIC | materials::SMOOTH_PLASTIC),
			material_missing,
			missing: Vec::new(),
			local: Affine3A::IDENTITY,
			box_local: Affine3A::IDENTITY,
			mesh_bounds: (Vec3::ZERO, Vec3::ZERO),
			transform_only_ok: false,
		};
		let mut stable = true;
		// a SpecialMesh of MeshType Prism, Pyramid, ParallelRamp or RightAngleRamp (deprecated) draws nothing, no shadow either
		if crate::scene::extract::mesh_type::draws_nothing(&part.geometry) {
			return (out, stable);
		}
		let (instances, draws, missing) = (&mut out.instances, &mut out.draws, &mut out.missing);
		let neon_share = context.neon_share;
		{
			let PartMaterial {
				mut key, mut flags, params, studs_per_tile, emissive: mut emission, offset, noise_offset, noise_frequency,
				normal_strength, normal_falloff, albedo, own_color, far, detail, pack_proofs, varied,
				local_appearance, ..
			} = material;
			if detail.is_some() {
				// a detail map lies in the material's face frame, from its texture offset, maps or none
				flags |= TEX_MATERIAL;
			}
			if let Some(local_keys) = local_keys {
				for (uri, proof) in &pack_proofs {
					stable &= proof_matches(uri, proof, local_keys);
				}
			}
			let mesh_uri: Option<&str> = match &part.geometry {
				Geometry::MeshPart { mesh, .. } => Some(mesh.as_str()),
				Geometry::Union { asset: Some(asset), mesh_data: None, .. } => Some(asset.as_str()),
				Geometry::Special { mesh_type: crate::scene::extract::mesh_type::FILE_MESH, mesh: Some(uri), .. } => Some(uri.as_str()),
				_ => None,
			};
			let local_mesh = mesh_uri.is_some_and(names_local_file);
			// a MeshPart without a mesh draws its box darker (MESHLESS_BOX_ALBEDO)
			let box_albedo = if part.class == "MeshPart" && matches!(part.geometry, Geometry::Block) { MESHLESS_BOX_ALBEDO } else { 1.0 };
			// a constraint's piece is lit as a part is without its specular (SHADING_ADORN) and leaves the occlusion out
			// (constraint-visuals in a 0.747 client: the wall behind the pieces stays as bright beside them as away from them)
			let adornment = crate::scene::constraints::is_piece(part);
			// a SelectionBox's, SelectionSphere's or HandleAdornment's piece is unlit, its Color² at a skybox texel's radiance
			// (SHADING_UNLIT, scene::adornments), and leaves the occlusion out
			let piece = crate::scene::adornments::is_piece(part);
			let adorned = part.adorned.unwrap_or_default();
			let (unlit, on_top) = (piece && !adorned.lit, adorned.on_top);
			let line_handle = unlit && part.class == "LineHandleAdornment" && adorned.pixels > 0.0;
			let ball_outline = unlit && adorned.outline.is_some();
			if piece {
				flags &= !TEX_VERTEX_COLOR;
			}
			let (mesh, local, is_mesh) = match mesh {
				Ok((mesh, skin_stable, unposed)) => {
					stable &= skin_stable;
					// (a head whose mesh did not load is drawn as a cylinder: part_mesh)
					if let Geometry::Special { mesh_type: crate::scene::extract::mesh_type::HEAD, scale, .. } = &part.geometry
						&& Arc::ptr_eq(&mesh.0, &self.primitives[&Primitive::Cylinder])
						&& !plain_head(part.size * scale.abs())
					{
						match self.load_mesh(&head_mesh(part, *scale).0) {
							Ok(_) => stable = false,
							Err(error) => missing.push(format!("{}: {error:#} (its head drawn as a cylinder)", part.path)),
						}
					}
					missing.extend(unposed.map(|why| format!("{}: {why}", part.path)));
					if let (Some(local_keys), Some(uri)) = (local_keys, mesh_uri) {
						stable &= proof_matches(uri, &mesh.0.proof, local_keys);
					}
					mesh
				}
				Err(error) if error.is::<streaming::Pending>() => {
					out.streaming = true;
					return (out, stable);
				}
				// a MeshPart's, a FileMesh's or a union's mesh the client cannot load draws nothing, decals and
				// all (texture-missing "meshpart-no-mesh", "specialmesh-no-mesh"; a Roblox client 0.747: a
				// union whose asset fails, an R15 limb whose MeshId fails)
				Err(error) if matches!(&part.geometry, Geometry::Union { .. } | Geometry::Special { mesh_type: crate::scene::extract::mesh_type::FILE_MESH, mesh: Some(_), .. }) || (part.class == "MeshPart" && matches!(&part.geometry, Geometry::MeshPart { .. })) => {
					missing.push(format!("{}: {error:#} (not drawn)", part.path));
					return (out, stable && !local_mesh);
				}
				Err(error) => {
					missing.push(format!("{}: {error:#}", part.path));
					stable &= !local_mesh;
					// an R6 limb's mesh (Studio's own, or a CharacterMesh's) that fails: the part's box, so the shape
					// is still there (a Roblox client drew a limb whose CharacterMesh fails as its box, plain in one
					// session and darker in another; a FileMesh without a MeshId is a cube of its own, part_mesh)
					(self.primitives[&Primitive::Block].clone(), Affine3A::from_scale(part.size), false)
				}
			};
			// a SurfaceAppearance any of whose maps Studio cannot load hides its part, decals and all
			// (texture-missing "sa-*": a ColorMap, NormalMap, MetalnessMap, RoughnessMap or EmissiveMask
			// missing, refused (HTTP 403) or no image; one whose TexturePack fails draws as without maps)
			// (in a recording of play such a part comes here without its appearance: Renderer::playable)
			if part.surface_appearance.is_some()
				&& let Some((uri, error)) = key.textures().find_map(|(uri, usage)| self.load_texture_in(uri, usage, context.stand_ins).err().map(|error| (uri, error)))
			{
				missing.push(format!("{}: {error:#} (its SurfaceAppearance hides it)", part.path));
				return (out, stable && !names_local_file(uri));
			}
			// a MaterialVariant's map in AlphaMode Overlay that is not here (nor, in a single picture, refused for good: Renderer::variant_refused) leaves
			// the part's colour, as in the other modes: the white that stands in for a missing map would be laid over it. Studio 0.751
			// shows the whole colour in every mode until it has its answer (studio-public-api variant-missing-map)
			if varied
				&& flags & TEX_ALPHA_OVERLAY != 0
				&& let Some(color) = &key.color
				&& let Err(error) = self.load_texture_in(color, TextureUse::Color, context.stand_ins)
			{
				missing.push(format!("{}: {error:#} (drawn in its colour)", part.path));
				if names_local_file(color) {
					stable = false;
				}
				key.color = None;
				flags &= !(TEX_COLOR | TEX_SRGB | TEX_ALPHA_OVERLAY);
				// (the glow takes the overlaid colour from the shader, and here there is none: part_material)
				emission *= linear(part.color);
			}
			// a mesh texture the client cannot load draws as an image all of (128, 128, 128) does, whatever the part's Color (studio-automation
			// ro-issues-1223/loose missing-*, Roblox 0.751: a file that is not there, one that is no image and an asset that is not there, on a
			// MeshPart, a FileMesh and a Neon MeshPart, 5, 90 and 900 frames after they are made; an older Studio drew black: texture-missing); a ForceField, whose texture
			// is no colour of its, as one without a texture
			let mut grey = false;
			if let (Some(texture), Some(color)) = (&part.texture, &key.color)
				&& part.surface_appearance.is_none()
				&& *color == texels::image_key(texture)
				&& let Err(error) = self.load_texture_in(color, TextureUse::Color, context.stand_ins)
			{
				grey = part.forcefield_texture().is_none();
				missing.push(format!("{}: {error:#} ({})", part.path, if grey { "drawn grey" } else { "drawn without it" }));
				if names_local_file(color) {
					stable = false;
				}
				key.color = None;
				flags &= !(TEX_COLOR | TEX_ALPHA_OVERLAY);
			}
			// a terrain's older picture that is not here (offline before the maps are in the store, or a download that failed) leaves
			// the slot's colour, without the glow: the white that stands in for a missing map is no picture to move to that colour (own).
			// TEX_TERRAIN_SHIFT stays, as while the map is on its way: it lays the other two maps, and does nothing to a colour of no map
			if flags & TEX_TERRAIN_SHIFT != 0
				&& let Some(color) = &key.color
				&& let Err(error) = self.load_texture_in(color, TextureUse::Color, context.stand_ins)
			{
				missing.push(format!("{}: {error:#} (drawn in its colour)", part.path));
				key.color = None;
				flags &= !(TEX_COLOR | TEX_SRGB);
			}
			// Studio's head mesh (not the cylinder drawn while it is unavailable)
			let is_head_mesh = matches!(part.geometry, Geometry::Special { mesh_type: crate::scene::extract::mesh_type::HEAD, .. }) && !Arc::ptr_eq(&mesh, &self.primitives[&Primitive::Cylinder]);
			// decals project onto the box of what is drawn (a SpecialMesh head's mesh, not the part's
			// 2-stud box), normalised to -0.5..0.5
			let (box_local, box_size) = decal_projection_box(&local, mesh.bounds);
			out.local = local;
			out.box_local = box_local;
			out.mesh_bounds = mesh.bounds;
			let projection_box = part.cframe * box_local;
			let part_inverse = Mat4::from(projection_box).inverse();
			let special_mesh = match &part.geometry {
				Geometry::Special { mesh_type, .. } => Some(*mesh_type),
				_ => None,
			};
			// a classic head's and a file mesh's decals wrap with the mesh's uv, whichever face they are on
			// (vfx-decals faces: Studio's head mesh, whose uv covers only its front, shows Top and Back
			// decals on its front; one cone mesh shows decals on all six faces alike round its
			// walls; decal-meshes: a character's face on a classic head, whose Back decal shows nothing from
			// behind); a file mesh that could not be loaded projects them from its box's faces
			let mesh_uv = is_head_mesh || (special_mesh == Some(crate::scene::extract::mesh_type::FILE_MESH) && is_mesh);
			// a Ball's and a Cylinder's decals map through the face of the shape they name alone, by its own
			// coordinates: the cube-sphere's face, the cylinder's side or cap (decal-shapes: a Front image
			// fills the ball's front cube face, 0.71 of its radius from the middle seen head-on, where r-object's
			// projection of the box face reached the silhouette; a Bottom one lies turned half round from the
			// box's, as the material textures' faces are; a Texture tiles that face in its studs), a SpecialMesh's of those
			// shapes too (recorded_round_mesh_decal_tests)
			let face_only = !mesh_uv
				&& (matches!(part.geometry, Geometry::Ball | Geometry::Cylinder) || matches!(special_mesh, Some(crate::scene::extract::mesh_type::SPHERE | crate::scene::extract::mesh_type::CYLINDER)));
			let mut face_layer = None;
			// how an image without maps of its own shines on the part, once one asks
			let mut substance: Option<(f32, f32)> = None;
			let bare_head = matches!(&part.geometry, Geometry::Special { mesh_type: crate::scene::extract::mesh_type::HEAD, scale, .. } if plain_head(part.size * scale.abs()));
			for (decal_index, decal) in part.decals.iter().enumerate().filter(|(_, decal)| !part.shadow_only && !bare_head && decal.transparency < 1.0) {
				use crate::scene::extract::mesh_type;
				// without the head mesh (a cylinder) a classic head shows its Front decal only
				if !mesh_uv && matches!(special_mesh, Some(mesh_type::HEAD | mesh_type::FILE_MESH)) && decal.face != 5 {
					continue;
				}
				let surface = &decal.surface;
				// a decal whose maps the engine packed, with no image or map of its own, draws the pack's (Decal.TexturePackContent:
				// "the engine packs its color, normal, roughness, metalness, and emissive maps into a single texture-pack asset and
				// references it here")
				let packed = match decal.drawn_pack() {
					Some(pack) => match self.decal_pack(pack) {
						Ok(pack) => Some(pack),
						Err(error) if error.is::<streaming::Pending>() => {
							out.streaming = true;
							continue;
						}
						Err(error) => {
							missing.push(format!("{}: {error:#} (its decal is not drawn)", part.path));
							continue;
						}
					},
					_ => None,
				};
				let decal_key = decal_key(decal, packed.as_deref());
				// Pin the ready texture through binding. A second cache lookup could start a new load.
				let maps = decal_key.textures().skip(usize::from(decal_key.color.is_some()));
				// (each is asked for, also after one that isn't here yet)
				if maps.fold(false, |waits, (map, usage)| self.decal_map(map, usage, context.stand_ins).is_err_and(|error| error.is::<streaming::Pending>()) || waits) {
					out.streaming = true;
					continue;
				}
				let texture = match decal_key.color.as_deref().map(|uri| self.decal_texture(uri, context.stand_ins)).transpose() {
					Ok(texture) => texture,
					Err(error) if error.is::<streaming::Pending>() => {
						out.streaming = true;
						continue;
					}
					Err(error) => {
						missing.push(format!("{}: {error:#} (its decal is not drawn)", part.path));
						stable &= !decal_key.color.as_deref().is_some_and(names_local_file);
						continue;
					}
				};
				let decal_material = self.bind_material(&decal_key, missing, context.stand_ins, texture);
				// Blend the face into the skin before lighting. In Studio Edit 0.751, avatars R6-face-half
				// and R15-face-half show the black eye at half skin colour with the full reflection.
				if is_head_mesh && !context.viewport && composite_face(part, decal) {
					key = decal_key;
					// The overlay alone samples the face. Keep TEX_COLOR as it was for the skin's sun highlight.
					flags |= TEX_ALPHA_OVERLAY;
					face_layer = Some((decal_material, decal));
					continue;
				}
				if let (Some(local_keys), Some(uri), Some(tex)) = (local_keys, decal_key.color.as_deref(), decal_material.maps[0].as_ref()) {
					stable &= proof_matches(uri, &tex.proof, local_keys);
				}
				let color = linear(decal.color);
				let mut decal_flags = TEX_DECAL;
				for (map, flag) in [(&decal_key.color, TEX_COLOR), (&decal_key.normal, TEX_NORMAL), (&decal_key.metalness, TEX_METALNESS), (&decal_key.roughness, TEX_ROUGHNESS), (&decal_key.emissive, TEX_EMISSIVE | TEX_EMISSIVE_RED)] {
					if map.is_some() {
						decal_flags |= flag;
					}
				}
				if decal_material.maps[1].as_ref().is_some_and(|texture| texture.dxt5nm) {
					decal_flags |= TEX_NORMAL_DXT5NM;
				}
				if decal_material.maps[1].as_ref().is_some_and(|texture| texture.normal_rg) {
					decal_flags |= TEX_NORMAL_RG;
				}
				if surface.pixelated && decal_key.color.is_some() {
					decal_flags |= TEX_PIXELATED;
				}
				let emission = color * surface.emissive_tint * surface.emissive_strength * materials::VARIANT_EMISSION;
				let mut tiling = [0.0; 4];
				if mesh_uv {
					decal_flags |= TEX_DECAL_MESH_UV;
				}
				if face_only {
					decal_flags |= TEX_DECAL_MESH_UV | TEX_DECAL_FACE_ONLY;
				}
				// a MeshPart's decals, and a union's ("boxmapped": each face takes one direction's), draw on the faces whose normal
				// points most nearly their way in the part
				// (decal-meshes: the MeshPart runs 99.24-99.99 → 99.79-100 % within 2; a face turned the
				// decal's way but more another way took it too), a posed skinned mesh's as its bind pose put
				// them (`vs_decal_bind`)
				if is_mesh && matches!(part.geometry, Geometry::MeshPart { .. } | Geometry::Union { .. }) {
					decal_flags |= TEX_DECAL_DOMINANT;
				}
				if mesh.bind.is_some() {
					decal_flags |= TEX_DECAL_BIND;
				}
				// a Texture tiles in studs from the face's centre on a MeshPart, not at all on a file mesh, and on a classic head
				// through its uv (decal_tiling)
				if let Some(t) = decal.tiling.filter(|_| special_mesh != Some(mesh_type::FILE_MESH)) {
					decal_flags |= TEX_DECAL_TILED;
					if matches!(part.geometry, Geometry::MeshPart { .. }) {
						decal_flags |= TEX_DECAL_CENTERED;
					}
					tiling = decal_tiling(part, decal.face, &t, mesh_uv);
				} else if decal.uv_offset != [0.0; 2] || decal.uv_scale != [1.0; 2] {
					// a Decal's UVOffset and UVScale: its image at uv * scale + offset (notes/render.md
					// "Decals": 4-stud blocks with one Front decal, the image at half size in the face's
					// top-left quarter at scale 2, moved left by a quarter of the face at offset 0.25)
					decal_flags |= TEX_DECAL_UV;
					tiling = [decal.uv_scale[0], decal.uv_scale[1], decal.uv_offset[0], decal.uv_offset[1]];
				}
				let instance_index = instances.len() as u32;
				// the image is of its part's substance, the averages of its MaterialVariant's or its material's maps; how it shines over a
				// SurfaceAppearance isn't recorded: as over a material without maps. Maps of its own say how metallic it is themselves
				let (shine, metalness) = *substance.get_or_insert_with(|| {
					if varied {
						// (the roughness map's plain average, without its normal map's relief)
						let roughness = key.roughness.as_deref().map(texels::plain_rough);
						let [roughness, metalness] =
							[roughness, key.metalness.as_deref()].map(|map| map.and_then(|map| self.map_mean(map, context.stand_ins, &mut out.streaming)));
						return materials::variant_decal_shine(roughness, metalness);
					}
					if part.surface_appearance.is_some() && !matches!(part.decal_material(), materials::PLASTIC | materials::SMOOTH_PLASTIC) {
						return (materials::DECAL_ROUGHNESS, 0.0);
					}
					let mean = |map: &str| self.map_mean(&format!("rbxassetid://{map}"), context.stand_ins, &mut out.streaming);
					materials::decal_shine(part.decal_material(), materials::shows_2022(&part.class, context.use_2022), mean)
				});
				let own_maps = decal_key.normal.is_some() || decal_key.metalness.is_some() || decal_key.roughness.is_some();
				// (an ImageHandleAdornment's over the finished picture, as the other handles there: `fs_finished_image`)
				let finished = part.adorned.is_some_and(|adorned| adorned.finished);
				let metalness = if own_maps { 0.0 } else { metalness };
				let world = part.cframe * local;
				// below Transparency 0 the opacity keeps growing as 1 - Transparency times the texel's alpha,
				// at most 1 (`fs_decal`; vfx-decal-negative: an effect's ring, alpha at most 0.45, shows
				// opaque at -2 and -10; an opaque gray square reads the same at -10 as at 0 over black and
				// white, no extrapolation)
				instances.push(InstanceData {
					model: Mat4::from(world).to_cols_array_2d(),
					normal_matrix: normal_matrix(part, &world),
					color: [color.x, color.y, color.z, 1.0 - decal.transparency.min(1.0)],
					params: [shine, metalness, 0.0, if finished { 1.0 } else { 0.0 }],
					size: [box_size.x, box_size.y, box_size.z, 4.0],
					flags: [if finished { materials::SHADING_UNLIT } else { materials::SHADING_STANDARD }, decal_flags, decal.face.min(5), decal_uv_mode(decal_flags, &local, &box_local)],
					tiling,
					part_inverse: part_inverse.to_cols_array_2d(),
					specular: [materials::F0, 0.0, 0.0, 0.0],
					material: [emission.x, emission.y, emission.z, 0.0],
					texture: [0.0, surface.rotation.to_radians(), 0.0, 0.0],
					tint: [1.0; 4],
					lobe: [shine, 0.0, 0.0, 0.0],
					cluster_low: [0.0; 4],
					cluster_high: [0.0; 4],
				});
				let runs = decal_runs(&mesh, &local, &projection_box, &instances[instance_index as usize]).cloned();
				// A part that casts no shadow of its own (Transparency past scene::SHADOW_CUT_TRANSPARENCY) still casts the sun's
				// and the shadowed local lights' through its Decals and Textures, where their image's alpha times 1 - Transparency is over the cut
				// (`fs_decal_shadow`). Two Studio Edit takes (tricks board, caster-t-1-with-*): a floating block at Transparency 1
				// casts a full square under a Top Texture of an opaque image, faint shadows of a face Decal's strokes, nothing
				// under a Decal at Transparency 1. Not measured, r-object's first model: the cut at the SurfaceAppearance's
				// opacity, a part between the cut and 1, a decal on a face turned from the sun, CastShadow false (the gate stays
				// on CastShadow), an image-less Decal (casts nothing here), a decal on a posed skinned mesh (none here). Local lights:
				// pairs/row09, row10, row25 and row27 of the scene board (parts at Transparency 0.8, two takes each). A part that casts its own shadow covers its decals' with it.
				// (kill switch: R_OBJECT_DECAL_SHADOWS=0)
				let decal_casts = part.cast_shadow && !crate::scene::casts_shadow(part.transparency) && decal_key.color.is_some() && mesh.bind.is_none() && decal_shadows_on();
				// (a casting decal's sphere is its part's: which sun cascades it reaches, as its part's draw would)
				let bound = if decal_casts {
					let (low, high) = mesh.bounds;
					let scale = world.matrix3.x_axis.length().max(world.matrix3.y_axis.length()).max(world.matrix3.z_axis.length());
					(world.transform_point3((low + high) * 0.5), (high - low).length() * 0.5 * scale)
				} else {
					(Vec3::from(part.cframe.translation), 0.0)
				};
				draws.push(DrawItem {
					mesh: mesh.clone(),
					indices: draw_lod(&mesh),
					runs,
					instance: instance_index,
					material: decal_material,
					// a see-through part's decals sort with it among the transparent things, drawn right
					// after it (particle-decal-order); a ForceField is one at Transparency 0 too
					// (recorded_forcefield_decal_tests)
					transparent: part.transparency > 0.0 || part.material == crate::cost::FORCEFIELD || part.blends_opaque,
					double_sided: false,
					casts_shadow: decal_casts,
					casts_light_shadow: decal_casts,
					shadow_cutout: decal_casts,
					// with a posed skinned part, where its Bones put it (as the part sorts, below)
					center: if mesh.bind.is_some() { world.transform_point3((mesh.drawn.0 + mesh.drawn.1) * 0.5) } else { sort_point(part) },
					file_mesh: special_mesh == Some(crate::scene::extract::mesh_type::FILE_MESH),
					bound,
					drawn_bounds: culling::Bounds::new(mesh.drawn, world),
					line_handle: false,
					ball_outline: false,
					hollow: culling::hollow_in(mesh.hollow, world),
					decal: true,
					forcefield: false,
					write_depth: false,
					cuts_highlight: false,
					glass: false,
					water: false,
					water_mirrors: false,
					water_reflects: false,
					with_glass: false,
					by_size: false,
					drawn_last: drawn_last(part),
					// (the layout adds the part's first draw)
					decal_order: (0, decal.z_index, decal_index as u32),
					highlight_only: false,
					on_top: part.adorned.and_then(|adorned| adorned.on_top),
					finished,
					occludes: true,
					simple_opaque: false,
				});
			}
			// an invisible part draws nothing, but a Highlight on it still draws (an invisible Glass part:
			// scene::extract keeps those only for their Highlights), and draws it as Glass (`fs_glass`)
			let highlight_only = part.transparency >= 1.0 && !part.shadow_only;
			// (under a SurfaceAppearance it is no Glass, so past Transparency 1 there is nothing of it)
			let kept_glass = highlight_only && place & 2 != 0 && params.shading == materials::SHADING_GLASS;
			if highlight_only && !kept_glass && place & 1 == 0 {
				out.transform_only_ok = part.skeleton.is_none() && mesh.bind.is_none();
				return (out, stable);
			}
			// a shadow-only part (scene::SHADOW_ONLY) is here for the shadow maps alone
			if part.shadow_only && !part.cast_shadow {
				out.transform_only_ok = part.skeleton.is_none() && mesh.bind.is_none();
				return (out, stable);
			}
			let (material, face) = match face_layer {
				Some((binding, decal)) => (binding, Some(decal)),
				None => (context.unfinished.bind(&key, missing, |missing| self.bind_material(&key, missing, context.stand_ins, None)), None),
			};
			if let Some(local_keys) = local_keys {
				let uris = [&key.color, &key.normal, &key.metalness, &key.roughness, &key.emissive];
				for (uri, tex) in uris.iter().zip(&material.maps) {
					if let (Some(uri), Some(tex)) = (uri, tex) {
						stable &= proof_matches(uri, &tex.proof, local_keys);
					}
				}
			}
			let normal_dxt5nm = material.maps[1].as_ref().is_some_and(|texture| texture.dxt5nm);
			let normal_rg = material.maps[1].as_ref().is_some_and(|texture| texture.normal_rg);
			let roughness_in_green = material.maps[3].as_ref().is_some_and(|texture| texture.in_green);
			let world = part.cframe * local;
			let model = Mat4::from(world);
			let surfaces = if context.surface_maps && !varied { surface_groups(part) } else { 0 };
			let uv_mode = if matches!(&part.geometry, Geometry::Collision { mesh, .. } if !mesh.corners.is_empty()) {
				UV_TERRAIN
			} else {
				uv_mode(flags, is_mesh, surfaces)
			};
			// the drawn shape's size (a ball's diameter, a cylinder's length and diameter); meshes
			// project onto the part's box
			let drawn_size = if is_mesh { part.size } else { Vec3::new(local.matrix3.x_axis.length(), local.matrix3.y_axis.length(), local.matrix3.z_axis.length()) };
			if normal_rg {
				flags |= TEX_NORMAL_RG;
			}
			if normal_dxt5nm {
				flags |= TEX_NORMAL_DXT5NM;
			}
			// ForceField scales its alpha by 1 - Transparency, negative Transparency included
			// (forcefield-blend, forcefield-angles); the shader caps it. Glass a Highlight keeps past
			// Transparency 1 bends what is behind it the other way (`fs_glass`)
			let forcefield = params.shading == materials::SHADING_FORCEFIELD;
			// Transparency up to 0.01 draws opaque, in the ambient occlusion too (ao-transparency: bars at
			// 0.005 and 0.01 show none of the black panel behind them, 182.3 of 255 as at 0, and occlude
			// and take the occlusion; from 0.015 they blend, 180.3, and do neither); a part of a Humanoid's model
			// only at 0 (scene::opaque_transparency), and in a ViewportFrame's world every part only at 0
			// (fixtures/character-transparency.luau "viewport" in a 0.747 client: a MeshPart's and a SpecialMesh's
			// own texture of alpha 0 or 128, alone, shows the frame behind it at 0.005 and 0.01, as past 0.015)
			let opaque = if context.viewport { 0.0 } else { crate::scene::opaque_transparency(part) };
			let transparency = if part.transparency <= opaque { 0.0 } else { part.transparency };
			// a MeshPart's or SpecialMesh's own texture (TextureID, TextureContent, TextureId: part_material), not
			// a SurfaceAppearance's map, a material's pack or a body part's composite
			// (a ForceField's is neither its colour nor its coverage)
			let part_texture = !forcefield && part.surface_appearance.is_none() && flags & TEX_COLOR != 0 && flags & (TEX_MATERIAL | TEX_ALPHA_OVERLAY | TEX_ALPHA_TRANSPARENCY | TEX_ALPHA_TINTMASK) == 0;
			// A Neon MeshPart with a texture of its own does not glow either: it is lit, and shines, as a Plastic one with that
			// texture, a texture that cannot be loaded included (issue 72, recorded with our own automation tool, studio-automation
			// ro-issues-1223/neon and loose: in the dark it is black, and under a flat light it reads as SmoothPlastic with the image; under the
			// sun a ball's highlight is wider than SmoothPlastic's, 162 / 155 / 127 beside it where SmoothPlastic shows 154 / 147 / 115
			// and Plastic 164 / 158 / 131).
			let own_texture_neon =
				(part_texture || grey) && params.shading == materials::SHADING_NEON && part.class == "MeshPart" && matches!(part.geometry, Geometry::MeshPart { .. });
			let head_material = classic_head_material(part);
			let (texture_material, params) = if own_texture_neon {
				(materials::PLASTIC, materials::params(materials::PLASTIC))
			} else {
				(head_material.unwrap_or(part.material), params)
			};
			// an R15 character's MeshPart Head shows the stored colour at Transparency 0 as any part does, but its shadow is cut
			// by the alpha there as past it (automation/rules/texture-alpha, a 0.751 client: a red Head's MeshPart under
			// a tan image at alpha 0, 128 or 255 reads the image's 147 / 103.8 / 56, and at alpha 0 casts no shadow,
			// where an Accessory's Handle casts the whole one). A Head drawn by a SpecialMesh casts the whole one too (studio-public-api
			// character-head-textures, all three takes: the wall behind a clear picture's head at 76 / 120 / 146, lit at 192 / 202 / 209)
			let special_head = matches!(part.geometry, Geometry::Special { .. }) && part.is_head();
			let head_cutout = transparency == 0.0 && part.body_part == Some(1) && !special_head && part.is_head();
			// a character's Head shows its SpecialMesh's texture over its Color by the alpha at Transparency 0, as a
			// SurfaceAppearance in AlphaMode Overlay does (TEX_ALPHA_OVERLAY), VertexColor tinting both; the same
			// SpecialMesh on a part alone, and an R6 or R15 Head's MeshPart (texture-alpha r6-*, r15-*), show the stored colour
			// (R6: the scene board's tricks/head-mesh-texture-*, two Studio Edit takes in 0.751; R15: studio-public-api
			// character-head-textures, two Edit sessions and a play test's client in 0.751.0.7511605, a clear texel at 132 / 147 / 140 where
			// the Color alone shows 136 / 151 / 144 and the part alone 9 / 17 / 22)
			let head_overlay = part_texture && transparency == 0.0 && special_head;
			// its alpha is coverage past the part's opaque Transparency alone, there times 1 - Transparency (the
			// shadows' cut too: shadow_cutout); up to it a Roblox client draws the stored colour under any alpha,
			// alpha 0 included, and Color nowhere (fixtures/texture-alpha.luau in a 0.747 client: (204, 153, 102)
			// at alpha 0, 64, 128 and 192 in image files, EditableImages and an uploaded face, MeshParts and
			// SpecialMeshes alike, the texel at Transparency 0 and 0.01, faded by the alpha from 0.02)
			if head_overlay {
				flags |= TEX_ALPHA_OVERLAY;
			} else if part_texture && transparency == 0.0 {
				flags |= TEX_ALPHA_IGNORED;
			}
			// and it is read without anisotropy, as Decals, Textures, SurfaceAppearances and materials are not
			// (fixtures/oblique-textures.luau in a 0.747 client; the catalog items' parity close-ups in Studio)
			if part_texture {
				flags |= TEX_ISOTROPIC;
			}
			// a MeshPart's FileMesh vertex alpha: in a ViewportFrame the image's (render::guis windows); in
			// the world it scales a transparent part's opacity and does nothing to an opaque one
			// (vertex-alpha: a map's GlowCard, white with alpha fading out from its middle, is a soft
			// glow at Transparency 0.06 and 0.5 and a solid disc at 0, Neon and Plastic alike; an effect's
			// Destruction's opaque mask mesh in the Workspace draws opaque)
			if is_mesh && matches!(part.geometry, Geometry::MeshPart { .. }) && (context.viewport || transparency > 0.0) {
				flags |= TEX_VERTEX_ALPHA;
			}
			// a Glass MeshPart's in the world scales its opacity at any Transparency, 0 too (glass-order in Studio
			// 0.751: past 0 alpha 0 shows the wall behind it as it is, 0.35 and 0.6 what Transparency 1 - (1 - T) a
			// does; at 0 it has only its own last picture behind it: mesh.wgsl settled_glass)
			if is_mesh && matches!(part.geometry, Geometry::MeshPart { .. }) && !context.viewport && params.shading == materials::SHADING_GLASS {
				flags |= TEX_GLASS_VERTEX;
			}
			let opacity = if forcefield || kept_glass { unclamped_opacity(part.transparency) } else { 1.0 - transparency.clamp(0.0, 1.0) };
			let emissive = if unlit && adorned.finished {
				// (as it is shown, whatever the exposure: `fs_finished`)
				1.0
			} else if unlit {
				SKY_RADIANCE
			} else if params.shading == materials::SHADING_NEON {
				NEON_EMISSION * neon_share
			} else if flags & TEX_TERRAIN_SHIFT != 0 {
				old_materials::glow(part.material)
			} else {
				params.emissive
			};
			let colour = match (&part.surface_appearance, &part.geometry) {
				(Some(appearance), _) if local_appearance => linear(appearance.color * 0.5),
				_ if unlit => linear(part.color),
				(Some(appearance), _) if appearance.alpha_mode != 0 => linear(appearance.color),
				// a SpecialMesh texture replaces the part colour, tinted by VertexColor decoded like a
				// colour (squared; specialmesh-placement "vc-*"); without a texture VertexColor does nothing; a
				// character's Head's shows over the part colour, which VertexColor tints too (head_overlay; studio-public-api
				// character-head-textures)
				// as a ForceField it shows the part colour alone, whatever its VertexColor is (studio-automation parity-inbox-155
				// "field-0" and "field-2", R15 and R6 under a white image, VertexColor -1 to 2)
				(None, Geometry::Special { .. }) if forcefield && special_head => linear(part.color),
				(None, Geometry::Special { .. }) if head_overlay => linear(part.color * part.vertex_color) * COMPOSITED_ALBEDO,
				(None, Geometry::Special { .. }) if part.texture.is_some() => linear(part.vertex_color),
				// Plastic body parts, R6 and R15, heads too, draw their colour as a colour texture would,
				// 2.9 % darker (character-light: r-object / Studio 0.996-1.002 with it, 1.023-1.032 without,
				// under flat Ambient, OutdoorAmbient and the sun alone; humanoid-parts: "Torso" flat-lit
				// 143.8 against a Plastic block's 146.0)
				// a character's classic Head so in any Material but ForceField, at Transparency 0 (studio-automation parity-inbox-155
				// "materials-1" and "types2": SmoothPlastic, Metal and Wood as Plastic on a FileMesh, and SmoothPlastic on a
				// MeshType Head, 199 / 157.9 / 97 beside a part alone's 200 / 159.5 / 99)
				_ if drawn_composited(part) && (texture_material == materials::PLASTIC || head_material.is_some() && !forcefield && part.transparency <= 0.0) => linear(part.color) * COMPOSITED_ALBEDO,
				_ => linear(Vec3::splat(own_color[0]) + part.color * own_color[1]) * albedo,
			} * box_albedo;
			// a MeshPart's own texture replaces its colour, its box's too (its vertex colours tint the texture:
			// mesh.wgsl)
			let base = if grey {
				// (tinted by a SpecialMesh's VertexColor as an image is)
				linear(Vec3::splat(128.0 / 255.0)) * if matches!(part.geometry, Geometry::Special { .. }) { linear(part.vertex_color) } else { Vec3::ONE }
			} else if part_texture && part.class == "MeshPart" {
				Vec3::ONE
			} else {
				colour
			};
			// SurfaceAppearance.Color tints the colour map in AlphaMode Overlay too, squared like any
			// colour (a ship model's SA parts: Studio / r-object radiance 0.66-0.68 at Color 0.82 (0.672), 0.49-0.53
			// at 0.71 (0.504)); a SpecialMesh's VertexColor a character's Head's texture (head_overlay)
			let tint = match (&part.surface_appearance, &part.geometry) {
				_ if flags & TEX_TERRAIN_SHIFT != 0 => old_materials::shift(part.material, part.color),
				(Some(appearance), _) if appearance.alpha_mode == 0 => linear(appearance.color),
				(None, Geometry::Special { .. }) if head_overlay => linear(part.vertex_color),
				_ => face.map_or(Vec3::ONE, |decal| linear(decal.color)),
			};
			// Normally the material and Organic noise offsets. An R6 face's place on the head's texels (R6_FACE).
			let tiling = if face.is_some() && part.body_part == Some(0) {
				flags |= TEX_DECAL_MESH_UV | TEX_DECAL_UV;
				R6_FACE
			} else {
				[offset[0], offset[1], noise_offset[0], noise_offset[1]]
			};
			// Only built-in material maps use normal falloff. Overlays use w for opacity.
			let tint_w = if flags & TEX_ALPHA_OVERLAY != 0 { face.map_or(1.0, |decal| 1.0 - decal.transparency) } else { normal_falloff.0 };
			// a mesh texture turns Part.Reflectance's mirror off (reflectance-meshes: a SpecialMesh or
			// MeshPart with a TextureId at Reflectance 0.5 reads 0.98-1.03 of itself at 0, untextured
			// ones 0.63-0.94; the Linked Sword's 0.4 shows its texture, no sky), and so does any
			// SurfaceAppearance, one without maps too (recorded_appearance_reflectance_tests)
			// most built-in materials show none either (materials::shows_reflectance); one drawn through a MaterialVariant keeps it, not
			// measured, and a character's classic Head, which has none of its Material's maps, shows it in Wood as in SmoothPlastic
			// (studio-automation parity-inbox-134 "mirror")
			let covered = part.texture.is_some() || part.surface_appearance.is_some();
			let reflectance = if covered || (!varied && head_material.is_none() && !materials::shows_reflectance(part.material, materials::shows_2022(&part.class, context.use_2022))) { 0.0 } else { part.reflectance };
			// A character's see-through Plastic part drawn through its composited texture is the more solid the more it reflects: only 1 - Reflectance of its
			// Transparency counts, so at Reflectance 1 it hides what is behind it. It is still drawn with the see-through parts (no contact shade falls
			// from it). The same head or block alone, and one of SmoothPlastic, keep theirs (studio-automation parity-char-heads: R15 and R6 heads
			// and an R6 Torso at Transparency 0.25, 0.5 and 0.75 and Reflectance 0 to 1, two takes). A live view's quick path for Transparency leaves
			// such a part to this one (can_fast_patch_transparency_from_old)
			let solid = if reflectance > 0.0 && part.material == materials::PLASTIC && !varied && !forcefield && drawn_composited(part) { 1.0 - (1.0 - opacity) * (1.0 - reflectance.clamp(0.0, 1.0)) } else { opacity };
			if reflectance > 0.0 && flags & TEX_METALNESS != 0 && varied {
				flags |= TEX_CUSTOM_METAL_MASK;
			}
			let index = instances.len() as u32;
			let specular = specular_params(&params);
			// (a mesh's own texture is of the material's substance, as a Texture on the part is. A character's classic Head shows none of its
			// Material's maps: it shines by the Material's own numbers, bare or under its mesh's texture, SmoothPlastic as sharply as a Decal on it)
			let (roughness, metalness) = if head_material.is_some() {
				let smooth = texture_material == materials::SMOOTH_PLASTIC && (part_texture || part.transparency <= 0.0);
				(if smooth { materials::DECAL_ROUGHNESS_SMOOTH } else { params.roughness }, params.metalness)
			} else if part_texture {
				let mean = |map: &str| self.map_mean(&format!("rbxassetid://{map}"), context.stand_ins, &mut out.streaming);
				materials::decal_shine(texture_material, materials::shows_2022(&part.class, context.use_2022), mean)
			} else {
				(params.roughness, params.metalness)
			};
			let vertex_roughness = if part_texture {
				roughness
			} else {
				// the roughness map by its own key: the relief its smaller levels take in (texels::rough_key) has no part in this
				let map_mean = key.roughness.as_deref().map(texels::plain_rough).and_then(|map| self.map_mean(map, context.stand_ins, &mut out.streaming));
				materials::vertex_roughness(texture_material, params.roughness, map_mean)
			};
			instances.push(InstanceData {
				model: model.to_cols_array_2d(),
				normal_matrix: normal_matrix(part, &world),
				color: [base.x, base.y, base.z, solid],
				params: [roughness, metalness, reflectance, emissive],
				size: [drawn_size.x, drawn_size.y, drawn_size.z, studs_per_tile],
				flags: [
					if unlit && adorned.facing {
						materials::SHADING_FACING
					} else if unlit {
						materials::SHADING_UNLIT
					} else if adornment {
						materials::SHADING_ADORN
					} else {
						params.shading
					},
					flags,
					surfaces,
					uv_mode,
				],
				tiling,
				part_inverse: part_inverse.to_cols_array_2d(),
				// y: a detail normal map's layer (render::detail); z: 1 where the normal map's levels mix linearly
				specular: [specular[0], detail.map_or(0.0, |detail| detail.layer as f32), 0.0, normal_strength],
				material: [emission.x, emission.y, emission.z, noise_frequency],
				// what of it shadows (`fs_shadow_cutout`): 1 - Transparency, a shadow-only part's whole
				texture: [if unlit { adorned.pixels } else { far[0] }, if line_handle { -1.0 } else if unlit { adorned.outline.unwrap_or(0.0) } else { far[1] }, if part.shadow_only { 1.0 } else { 1.0 - part.transparency }, if unlit { adorned.steady as u8 as f32 } else { normal_falloff.1 }],
				tint: [tint.x, tint.y, tint.z, tint_w],
				lobe: [vertex_roughness, if roughness_in_green { 1.0 } else { 0.0 }, detail.map_or(0.0, |detail| detail.studs_per_tile), detail.map_or(0.0, |detail| detail.strength)],
				cluster_low: [0.0; 4],
				cluster_high: [0.0; 4],
			});
			let lod = draw_lod(&mesh);
			// a posed skinned mesh sorts by where its Bones put it, not by its part (skin-sort: a character
			// moved 4 studs before a panel or SurfaceGui, its MeshPart 6 behind it, draws over it in
			// Studio, and under it the other way round; a cutscene dragon's crown, its part
			// before the portal, drew over the portal's window in r-object)
			let center = if mesh.bind.is_some() { world.transform_point3((mesh.drawn.0 + mesh.drawn.1) * 0.5) } else { sort_point(part) };
			let mesh_bounds = mesh.bounds;
			// a part's own texture's alpha counts only on a part transparent already (TEX_ALPHA_IGNORED); up to
			// OPAQUE_TRANSPARENCY it draws like any part, a SpecialMesh's triangles depth-tested among themselves
			// (the classic red cap's raised logo before the patch behind it, drawn later in its mesh)
			let texture_alpha = flags & TEX_ALPHA_TRANSPARENCY != 0;
			// A SelectionSphere's outline draws with what blends, opaque or not, and writes no depth: its surface, a smaller ball
			// behind it, shows over it when see-through (scene::adornments)
			// opaque water that reflects something mirrors the parts too, so it draws after them (DrawItem::water_mirrors)
			let water_mirrors = params.shading == materials::SHADING_WATER && opacity >= 1.0 && reflectance > 0.0 && !part.shadow_only;
			let transparent = water_mirrors || forcefield || part.blends_opaque || opacity < 1.0 || texture_alpha || part.shadow_only || on_top.is_some() || line_handle || ball_outline;
			// the sun's and local lights' shadows alike (scene::casts_shadow); a shadow-only part's at any
			// Transparency
			// a terrain's material over another (scene::terrain::layers), drawn as a decal is
			let over = matches!(&part.geometry, Geometry::Collision { mesh, .. } if mesh.over);
			let casts = part.cast_shadow && (part.shadow_only || (crate::scene::casts_shadow(part.transparency) && !highlight_only));
			// a SurfaceAppearance in AlphaMode Transparency casts them where its colour map's alpha times
			// 1 - Transparency is over the cut in Transparency alone (fixtures/leaf-shadows.luau in a
			// Roblox 0.747 client: alpha 65 of 255 casts the full shadow and 64 none, 129 and 128 at
			// Transparency 0.5, 215 and 214 at 0.7; the sun's and shadowed PointLights' alike, texel by
			// texel; Overlay and TintMask by Transparency alone)
			// A part's own texture with alpha does the same past OPAQUE_TRANSPARENCY, and up to it casts the part's
			// shadow whole, a SpecialMesh's too (fixtures/texture-alpha.luau in a 0.747 client: MeshParts and
			// SpecialMeshes under the tan image at alpha 0 to 255 cast the full shadow at Transparency 0, at 0.3
			// alpha 0 and 64 none and 128 and 255 the full one, at 0.5 alpha 128 none and 192 the full one; a
			// checkerboard at 0.5 in squares from the sun and a shadowed PointLight, whole at 0)
			// (a shadow-only part's whole, as at Transparency 0; an R15 Head's MeshPart's by it at 0 too, head_cutout)
			let texture_cutout = part_texture && (transparency > 0.0 || head_cutout) && !part.shadow_only && material.maps[0].as_ref().is_some_and(|texture| texture.has_alpha);
			// and a MeshPart's vertex alpha past it, times the texture's (TEX_VERTEX_ALPHA; the vertex alpha quad of
			// fixtures/texture-alpha.luau, cells at alpha 255, 128, 64 and 0: all four cast at Transparency 0, the
			// first two alone at 0.3)
			let vertex_cutout = flags & TEX_VERTEX_ALPHA != 0 && !context.viewport && !part.shadow_only && mesh.vertex_alpha;
			let shadow_cutout = casts && ((flags & TEX_MATERIAL == 0 && (flags & TEX_ALPHA_TRANSPARENCY != 0 || texture_cutout)) || vertex_cutout);
			let no_mesh_bind = mesh.bind.is_none();
			out.main = Some((index, draws.len()));
			draws.push(DrawItem {
				drawn_bounds: culling::Bounds::new(mesh.drawn, world),
				line_handle,
				ball_outline,
				hollow: culling::hollow_in(mesh.hollow, world),
				mesh,
				indices: lod,
				runs: None,
				instance: index,
				material,
				transparent,
				// ForceField draws both faces (a quad shows from behind, a closed part two layers:
				// forcefield-geometry). A part casts a full shadow below the cut in its Transparency and
				// none from it up, whatever its Material (glass-shadows: Glass and SmoothPlastic blocks at
				// 0.7 to 0.745 shadow the floor as an opaque block does, 129 / 182 / 210 against 124 / 177 /
				// 206 on a floor lit at 221 / 231 / 238; at 0.75, 0.8 and up nothing; ForceField the same,
				// where r-object cast its full shadow up to Transparency 1)
				double_sided: part.double_sided || forcefield,
				casts_shadow: casts,
				// local lights' shadows follow the sun's cut (light-transparency: SmoothPlastic at
				// Transparency 0.25 and 0.5, Glass at 0 and 0.5 and ForceField at 0 shadow the floor fully,
				// 0.75, 0.9, 0.98 and Glass at 0.9 not at all; r-object cast them all, 9 of 255 too dark there)
				casts_light_shadow: casts,
				shadow_cutout,
				center,
				file_mesh: special_mesh == Some(crate::scene::extract::mesh_type::FILE_MESH),
				bound: {
					let (low, high) = mesh_bounds;
					let scale = world.matrix3.x_axis.length().max(world.matrix3.y_axis.length()).max(world.matrix3.z_axis.length());
					(world.transform_point3((low + high) * 0.5), (high - low).length() * 0.5 * scale)
				},
				decal: over,
				forcefield: forcefield && !part.shadow_only,
				// a SurfaceAppearance in AlphaMode Transparency on a part at Transparency 0 hides what is
				// behind its opaque texels, even what sorts after it: Studio shows none of the NPC aura's
				// particles inside its legs' clothes, but the sparks pulled out in front of them
				// (particle-model on a character; particle-occlusion still to be captured)
				write_depth: !forcefield && opacity >= 1.0 && flags & TEX_ALPHA_TRANSPARENCY != 0 && !part.shadow_only,
				cuts_highlight: !forcefield && opacity >= 1.0 && flags & (TEX_ALPHA_TRANSPARENCY | TEX_MATERIAL) == TEX_ALPHA_TRANSPARENCY && !part.shadow_only,
				// (the terrain's water too: it mixes with what is behind it in linear light, which it reads as Glass does)
				glass: matches!(params.shading, materials::SHADING_GLASS | materials::SHADING_WATER) && (opacity < 1.0 || water_mirrors) && !part.shadow_only,
				water: params.shading == materials::SHADING_WATER,
				water_mirrors,
				water_reflects: params.shading == materials::SHADING_WATER && reflectance > 0.0 && !part.shadow_only,
				with_glass: part.decal_material() == materials::GLASS && params.shading != materials::SHADING_GLASS && opacity < 1.0 && !part.shadow_only && on_top.is_none(),
				by_size: piece,
				drawn_last: drawn_last(part),
				decal_order: (0, 0, 0),
				highlight_only: highlight_only || part.shadow_only,
				on_top,
				finished: adorned.finished,
				occludes: !adornment && !piece,
				simple_opaque: !transparent && instances.get(index as usize).is_some_and(is_simple_opaque),
			});
			let draws_before_joints = draws.len();
			if !highlight_only && !part.shadow_only {
				self.push_joints(part, instances, draws, missing);
			}
			out.transform_only_ok = part.skeleton.is_none() && no_mesh_bind && draws.len() == draws_before_joints;
		}
		(out, stable)
	}

	/// The geometry of a part's Hinge, Motor and SteppingMotor surfaces (notes/render.md "Surfaces"):
	/// on each such face of the part's box, at its centre, a yellow pin 0.4 studs across reaching
	/// 0.5 studs out of the face (and as far into it), and for a motor a dark disc 0.8 across standing
	/// 0.125 studs out; opaque and the same size on every part (a Roblox client 0.747, fixture
	/// geo1: blocks of 1 to 16 studs, a 0.2-stud plate the pin shows under, Balls, Cylinders and
	/// wedges at their box's faces, every material, a part at Transparency 0.5; nothing at 1).
	fn push_joints(&self, part: &Part, instances: &mut Vec<InstanceData>, draws: &mut Vec<DrawItem>, missing: &mut Vec<String>) {
		// on a TrussPart and a part with a SpecialMesh too, on the part's box (a client, 0.747: a 2 x 4 x 2 truss
		// and a Sphere SpecialMesh at Scale 1 in a 4-stud block, 2026-12-03)
		if part.transparency >= 1.0 || !matches!(part.geometry, Geometry::Block | Geometry::Ball | Geometry::Cylinder | Geometry::Wedge | Geometry::CornerWedge | Geometry::Truss { .. } | Geometry::Special { .. }) {
			return;
		}
		if !part.surfaces.iter().any(|&surface| matches!(surface, SURFACE_HINGE | SURFACE_MOTOR | SURFACE_STEPPING_MOTOR)) {
			return;
		}
		let mesh = self.primitives[&Primitive::Joint].clone();
		let material = self.material_bind_group(&MaterialKey::default(), missing);
		let params = materials::params(272);
		for (face, surface) in part.surfaces.iter().enumerate() {
			let pieces: &[(f32, f32, Vec3)] = match *surface {
				SURFACE_HINGE => &[JOINT_PIN],
				SURFACE_MOTOR | SURFACE_STEPPING_MOTOR => &[JOINT_PIN, JOINT_DISC],
				_ => continue,
			};
			// NormalId order: Right, Top, Back, Left, Bottom, Front
			let normal = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z][face];
			let center = normal * (part.size * 0.5).dot(normal.abs());
			let turn = glam::Quat::from_rotation_arc(Vec3::X, normal);
			for &(length, diameter, color) in pieces {
				// the joint's cylinder lies along X, 1 stud long and across, centred on the face
				let world = part.cframe * Affine3A::from_scale_rotation_translation(Vec3::new(length, diameter, diameter), turn, center);
				let index = instances.len() as u32;
				instances.push(InstanceData {
					model: Mat4::from(world).to_cols_array_2d(),
					normal_matrix: Mat4::from_mat3(glam::Mat3::from(world.matrix3).inverse().transpose()).to_cols_array_2d(),
					color: [color.x, color.y, color.z, 1.0],
					params: [params.roughness, params.metalness, 0.0, 0.0],
					size: [length, diameter, diameter, 4.0],
					flags: [materials::SHADING_JOINT, 0, 0, UV_MESH],
					tiling: [0.0; 4],
					// its part's box, as a decal's: the part's shading tier and cluster (cluster_boxes)
					part_inverse: Mat4::from(part.cframe * Affine3A::from_scale(part.size)).inverse().to_cols_array_2d(),
					specular: specular_params(&params),
					material: [0.0; 4],
					texture: [0.0, 0.0, 1.0, 0.0],
					tint: [1.0; 4],
					lobe: [0.0; 4],
					cluster_low: [0.0; 4],
					cluster_high: [0.0; 4],
				});
				draws.push(DrawItem {
					drawn_bounds: culling::Bounds::new(mesh.drawn, world),
					line_handle: false,
					ball_outline: false,
					hollow: culling::hollow_in(mesh.hollow, world),
					mesh: mesh.clone(),
					indices: draw_lod(&mesh),
					runs: None,
					instance: index,
					material: material.clone(),
					transparent: false,
					double_sided: false,
					// nor do they cast shadows, from the sun or a light (joint-surfaces "shadowed": a Part cylinder of the
					// pin's size shades the face, the pin nothing)
					casts_shadow: false,
					casts_light_shadow: false,
					shadow_cutout: false,
					center: world.translation.into(),
					file_mesh: false,
					bound: (world.translation.into(), 0.5 * length.max(diameter) * std::f32::consts::SQRT_2),
					decal: false,
					forcefield: false,
					write_depth: false,
					cuts_highlight: false,
					glass: false,
					water: false,
					water_mirrors: false,
					water_reflects: false,
					with_glass: false,
					by_size: false,
					drawn_last: false,
					decal_order: (0, 0, 0),
					highlight_only: false,
					on_top: None,
					finished: false,
					// the client's occlusion leaves joints out: the face round a pin stays as bright as the
					// rest of it, and the pin as its top (geo1 top and side views: 182 and 127 to the edge)
					occludes: false,
					simple_opaque: false,
				});
			}
		}
	}

	/// What a preparation of these draws holds that its caches own too (prepared::PreparedGeometry::held).
	fn held_by(draws: &[DrawItem], organic_noise: Option<&Arc<GpuTexture>>, surface_maps: Option<&(Arc<GpuTexture>, Arc<GpuTexture>)>) -> u64 {
		Self::held_bytes(draws) + organic_noise.map_or(0, |texture| texture.bytes()) + surface_maps.map_or(0, |(albedo, normal)| albedo.bytes() + normal.bytes())
	}

	/// The meshes and the material textures `draws` hold, each once (the textures whole: what their
	/// views may come to read of them).
	fn held_bytes(draws: &[DrawItem]) -> u64 {
		let mut meshes = std::collections::HashSet::new();
		let mesh_bytes: u64 = draws.iter().filter(|draw| meshes.insert(Arc::as_ptr(&draw.mesh))).map(|draw| draw.mesh.bytes).sum();
		let mut textures = std::collections::HashSet::new();
		let texture_bytes: u64 = draws.iter().flat_map(|draw| draw.material.maps.iter().flatten()).filter(|texture| textures.insert(Arc::as_ptr(texture))).map(|texture| texture.full_bytes).sum();
		mesh_bytes + texture_bytes
	}

	/// Depth from shadowed local lights (each its origin and reach) through their six faces of `size`
	/// texels, one layer per face: the faces of parts with CastShadow turned towards the light, those
	/// below the shadow cut in Transparency (light-shadows, light-transparency), and of them only what reaches the
	/// light's sphere and the face's view.
	#[allow(clippy::too_many_arguments)]
	fn render_light_shadow_maps(&self, prepared: &Prepared, lights: &[ShadowLight], size: u32, groups: &residency::ViewGroups, lease: &reuse::Lease, profile: &profile::Profile, encoder: &mut wgpu::CommandEncoder, publish: &mut Vec<PendingShadows>, kept: Option<&kept_shadows::Frame<'_>>) -> wgpu::TextureView {
		let key = shadow_reuse::local_key(lights, size);
		if prepared.immutable && kept.is_none() && let Some(maps) = self.shadows.get(prepared.casters(), &key, &self.reuse) {
			let found = maps.view.clone();
			lease.hold(maps);
			return found;
		}
		// a live view's lights with their static casters kept apart (kept_shadows::SplitLight)
		if let Some(frame) = kept.filter(|frame| frame.split()) {
			return self.render_split_light_shadows(prepared, lights, size, groups, lease, profile, encoder, frame);
		}
		let keep = prepared.immutable && kept.is_none() && self.shadows.repeated(prepared.casters(), &key);
		let read: Vec<Mat4> = lights.iter().flat_map(light_shadow_matrices_read).collect();
		// room for a power of two of lights: a clip whose lights come and go draws into a few arrays
		// kept between its frames, not one per count (a barrage clip kept nine, 567 MB; the faces past
		// the lights drawn are never read)
		let most = self.gpu.device.limits().max_texture_array_layers / 6 * 6;
		let layers = (6 * lights.len().next_power_of_two() as u32).min(most);
		let desc = wgpu::TextureDescriptor {
			label: Some("light shadow maps"),
			size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: SHADOW_FORMAT,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
			view_formats: &[],
		};
		// a live frame's: the maps kept from the frame before, the lights whose casters and projection held not drawn
		// again (kept_shadows). Surfaces read the moments alone (point_light_moments): the cache keeps no depth
		let point_shape = (point_moment_layers(lights), point_shadow_side(lights.len()));
		let mut using = kept.map(|frame| frame.lights(&self.gpu.device, prepared.casters(), lights, size, layers, point_shape, SHADOW_FORMAT));
		let texture = match &using {
			Some(using) => using.depth.clone(),
			None => lease.scratch(&desc),
		};
		let no_lights = self.no_light_bindings(prepared);
		let (face_cos, face_sin) = light_face_cone();
		// into the frame's encoder (render_view): a submission per light took 0.5 ms of CPU each
		// (which faces draw a caster: a point light's empty face takes the empty moments, point_light_moments)
		let mut drawn = vec![false; lights.len() * 6];
		let mut single: Vec<&DrawItem> = Vec::new();
		let mut double: Vec<&DrawItem> = Vec::new();
		for (light_index, shadow) in lights.iter().enumerate() {
			if let Some(using) = &using
				&& !using.dirty[light_index]
			{
				drawn[light_index * 6..light_index * 6 + 6].copy_from_slice(&using.drawn[light_index]);
				continue;
			}
			let (origin, reach, aimed) = (shadow.origin, shadow.reach, shadow.aim.w > 0.0);
			// its faces are drawn about it (mesh.wgsl vs_point_shadow)
			let origin_matrices = light_shadow_matrices_about(shadow);
			let casters: Vec<&DrawItem> = prepared
				.casters()
				.draws
				.iter()
				.filter(|draw| draw.shadows_light(origin, reach))
				.collect();
			let cutouts = self.shadow_cutouts(groups, casters.iter().copied());
			// (decals of parts that cast no shadow of their own: `draw_decal_shadows`)
			let decals: Vec<&DrawItem> = casters.iter().copied().filter(|draw| draw.decal).collect();
			if let (Some(frame), Some(using)) = (kept, using.as_mut()) {
				frame.drew_light(using, light_index, shadow, prepared.casters(), casters.iter().copied());
			}
			let mut cut_single: Vec<(&DrawItem, &wgpu::BindGroup)> = Vec::new();
			let mut cut_double: Vec<(&DrawItem, &wgpu::BindGroup)> = Vec::new();
			for (face, axis) in LIGHT_FACE_AXES.into_iter().enumerate() {
				// an aimed light's one face (the shader reads no other)
				if aimed && face > 0 {
					continue;
				}
				let frustum = culling::Frustum::new(read[light_index * 6 + face]);
				let in_face = |draw: &DrawItem| light_face_holds(origin, aimed, axis, (face_cos, face_sin), draw);
				single.clear();
				double.clear();
				for &draw in &casters {
					if !draw.shadow_cutout && draw.in_frustum(&frustum) && in_face(draw) {
						if draw.double_sided {
							double.push(draw);
						} else {
							single.push(draw);
						}
					}
				}
				cut_single.clear();
				cut_double.clear();
				for (draw, group) in &cutouts {
					if draw.in_frustum(&frustum) && in_face(draw) {
						if draw.double_sided {
							cut_double.push((draw, group));
						} else {
							cut_single.push((draw, group));
						}
					}
				}
				let face_decals: Vec<&DrawItem> = decals.iter().copied().filter(|draw| draw.in_frustum(&frustum) && in_face(draw)).collect();
				let any_caster = !(single.is_empty() && double.is_empty() && cut_single.is_empty() && cut_double.is_empty() && face_decals.is_empty());
				// an empty face takes empty moments without a depth clear pass
				if !any_caster {
					continue;
				}
				let layer = (light_index * 6 + face) as u32;
				let view = texture.create_view(&wgpu::TextureViewDescriptor {
					label: Some("light shadow face"),
					dimension: Some(wgpu::TextureViewDimension::D2),
					base_array_layer: layer,
					array_layer_count: Some(1),
					..Default::default()
				});
				let mut frame = self.frame_uniform(None, 1, 1, 0);
				frame.shadow_view_proj = origin_matrices[face].to_cols_array_2d();
				frame.camera_position = [origin.x, origin.y, origin.z, 1.0];
				// a SurfaceLight's six faces: the plane behind which nothing casts (mesh.wgsl `behind_light_face`)
				frame.sun_direction = shadow.clip_plane().into();
				let frame_buffer = lease.buffer("light shadow frame", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&frame));
				let bind_group = self.frame_bind_group(prepared, &frame_buffer, &no_lights, self.plain_frame_views());
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("light shadow"),
					color_attachments: &[],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
						view: &view,
						depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
						stencil_ops: None,
					}),
					timestamp_writes: profile.pass("light shadow"),
					occlusion_query_set: None,
				});
				drawn[light_index * 6 + face] = true;
				pass.set_bind_group(0, &bind_group, &[]);
				for (double_sided, sided) in [(false, &single), (true, &double)] {
					if sided.is_empty() {
						continue;
					}
					pass.set_pipeline(&self.pipelines.point_shadow(&self.gpu.device)[double_sided as usize]);
					let mut runs = runs::Runs::new(1);
					for &draw in sided {
						runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, None);
					}
					runs.finish(&mut pass);
				}
				if !cut_single.is_empty() || !cut_double.is_empty() {
					let pipelines = self.pipelines.point_shadow(&self.gpu.device);
					for (pipeline, list) in [(&pipelines[2], &cut_single), (&pipelines[3], &cut_double)] {
						if list.is_empty() {
							continue;
						}
						pass.set_pipeline(pipeline);
						let mut runs = runs::Runs::new(1);
						for &(draw, group) in list {
							runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(group));
						}
						runs.finish(&mut pass);
					}
				}
				self.draw_decal_shadows(&mut pass, groups, face_decals.into_iter(), pipelines::DecalShadowPass::Light);
			}
		}
		let view = texture.create_view(&wgpu::TextureViewDescriptor { label: Some("light shadow maps"), dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
		let (point_view, point_texture, point_bytes) = match using.as_mut() {
			Some(using) => self.point_light_moments(lights, &drawn, &view, size, keep, lease, profile, encoder, Some((&using.dirty, &mut using.points)), None),
			None => self.point_light_moments(lights, &drawn, &view, size, keep, lease, profile, encoder, None, None),
		};
		if let (Some(frame), Some(using)) = (kept, using) {
			frame.lights_done(using, &drawn);
		}
		if keep {
			let maps = shadow_reuse::Maps { view: point_view.clone(), places: Vec::new(), bytes: point_bytes };
			publish.push(PendingShadows { key, maps, textures: vec![point_texture] });
		}
		point_view
	}

	/// The lights' shadow moments (lights.wgsl `point_light_shadow`): a layer for each of their faces
	/// ([`point_moment_layers`]), a texel for each of the middle [`point_shadow_side`] of the depth faces' (7 MB for six
	/// while there are 16 lights at most), each light's blurred by its steps ([`ShadowLight::steps`]). Runs in one fused
	/// shared-memory compute pass over all faces in parallel (`point_shadow_moments.wgsl`) when the adapter supports
	/// `Rgba16Float` storage textures, falling back to two fragment passes per face (shadow_blur.wgsl `fs_point_shadow_rows`, `fs_point_shadow_cols`,
	/// `fs_point_shadow_empty`).
	///
	/// `kept`: a live frame's lights drawn again and its kept moments (made here when there are none), the others'
	/// moments as the frame before left them (kept_shadows).
	#[allow(clippy::type_complexity)]
	///
	/// `faces`: with the static casters kept apart, what each light's face (by layer) takes again
	/// (kept_shadows::FaceMoments); it then decides alone.
	#[allow(clippy::too_many_arguments)]
	fn point_light_moments(&self, lights: &[ShadowLight], drawn: &[bool], maps: &wgpu::TextureView, size: u32, keep: bool, lease: &reuse::Lease, profile: &profile::Profile, encoder: &mut wgpu::CommandEncoder, mut kept: Option<(&[bool], &mut Option<wgpu::Texture>)>, faces: Option<&[kept_shadows::FaceMoments]>) -> (wgpu::TextureView, wgpu::Texture, u64) {
		#[repr(C)]
		#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
		struct PointShadowFace {
			params: [f32; 4],
			layers: [u32; 4],
			tile: [u32; 4],
		}
		let moment_size = point_shadow_side(lights.len());
		let layers = point_moment_layers(lights);
		let use_compute = self.gpu.supports_point_moments_storage();
		let desc = |label, width, height, layers, usage| wgpu::TextureDescriptor {
			label: Some(label),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: layers },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: pipelines::POINT_MOMENTS_FORMAT,
			usage,
			view_formats: &[],
		};
		let usage = if use_compute { wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING };
		let moments_desc = desc("point shadow moments", moment_size, moment_size, layers, usage);
		let moments = match kept.as_mut() {
			Some((_, held)) => held.get_or_insert_with(|| self.gpu.device.create_texture(&moments_desc)).clone(),
			None if keep => lease.kept(&moments_desc),
			None => lease.scratch(&moments_desc),
		};
		let dirty_lights = kept.as_ref().map(|(dirty, _)| *dirty);
		let dirty = |light_index: usize| dirty_lights.is_none_or(|dirty| dirty[light_index]);
		// what a face takes again: None kept as it is, Some(None) whole, Some(Some(tiles)) those tiles alone (x, y)
		let taken = |light_index: usize, face: usize| -> Option<Option<Vec<(u32, u32)>>> {
			match faces.map(|faces| faces[light_index * 6 + face]) {
				None => dirty(light_index).then_some(None),
				Some(kept_shadows::FaceMoments::Kept) => None,
				Some(kept_shadows::FaceMoments::Whole) => Some(None),
				Some(kept_shadows::FaceMoments::Texels(rects)) => {
					let mut tiles: Vec<(u32, u32)> = rects.iter().flat_map(|rect| kept_shadows::moment_tiles(*rect, size, moment_size, lights[light_index].reach_texels(), (32, 64))).collect();
					tiles.sort_unstable();
					tiles.dedup();
					Some(Some(tiles))
				}
			}
		};
		let device = &self.gpu.device;
		let view = moments.create_view(&wgpu::TextureViewDescriptor { label: Some("point shadow moments"), dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
		if use_compute {
			let mut drawn_faces = Vec::with_capacity(layers as usize);
			let mut empty_faces = Vec::new();
			let mut tile_faces = Vec::new();
			let mut layer = 0u32;
			for (light_index, light) in lights.iter().enumerate() {
				let far = light.reach.max(light.near + 0.1);
				for face in 0..light.faces() {
					let entry = PointShadowFace {
						params: [light.near, far, light.range, light.steps()],
						layers: [size, moment_size, (light_index * 6) as u32 + face, layer],
						tile: [0; 4],
					};
					match taken(light_index, face as usize) {
						// (kept)
						None => {}
						Some(_) if !drawn[light_index * 6 + face as usize] => empty_faces.push(entry),
						Some(None) => drawn_faces.push(entry),
						Some(Some(tiles)) => tile_faces.extend(tiles.into_iter().map(|(x, y)| PointShadowFace { tile: [x, y, 0, 0], ..entry })),
					}
					layer += 1;
				}
			}
			let compute = self.pipelines.point_shadow_moments(device);
			let bind = |faces: &[PointShadowFace], label: &str| {
				let buffer = lease.buffer(label, wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(faces));
				device.create_bind_group(&wgpu::BindGroupDescriptor {
					label: Some(label),
					layout: &compute.layout,
					entries: &[
						wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
						wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(maps) },
						wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
					],
				})
			};
			let drawn_group = (!drawn_faces.is_empty()).then(|| bind(&drawn_faces, "point shadow moments"));
			let empty_group = (!empty_faces.is_empty()).then(|| bind(&empty_faces, "point shadow empty"));
			let tile_group = (!tile_faces.is_empty()).then(|| bind(&tile_faces, "point shadow tiles"));
			if faces.is_some() && drawn_group.is_none() && empty_group.is_none() && tile_group.is_none() {
				let bytes = moment_size as u64 * moment_size as u64 * layers as u64 * pipelines::POINT_MOMENTS_FORMAT.block_copy_size(None).unwrap() as u64;
				return (view, moments, bytes);
			}
			let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
				label: Some("point shadow moments"),
				timestamp_writes: profile.compute_pass("point shadow moments"),
			});
			if let Some(group) = &drawn_group {
				pass.set_pipeline(&compute.moments);
				pass.set_bind_group(0, group, &[]);
				pass.dispatch_workgroups(moment_size.div_ceil(32), moment_size.div_ceil(64), drawn_faces.len() as u32);
			}
			if let Some(group) = &tile_group {
				pass.set_pipeline(&compute.moments);
				pass.set_bind_group(0, group, &[]);
				pass.dispatch_workgroups(1, 1, tile_faces.len() as u32);
			}
			if let Some(group) = &empty_group {
				pass.set_pipeline(&compute.empty);
				pass.set_bind_group(0, group, &[]);
				pass.dispatch_workgroups(moment_size.div_ceil(16), moment_size.div_ceil(8), empty_faces.len() as u32);
			}
		} else {
			let rows = lease.scratch(&desc("point shadow rows", moment_size, moment_size, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING));
			let rows_view = rows.create_view(&Default::default());
			let passes = self.pipelines.point_shadow_blur(device);
			let mut layer = 0u32;
			for (light_index, light) in lights.iter().enumerate() {
				for face in 0..light.faces() {
					// (the tiles taken as the whole face: these passes draw faces whole)
					if taken(light_index, face as usize).is_none() {
						layer += 1;
						continue;
					}
					let uniform = SunBlurUniform {
						params: [light.near, light.reach.max(light.near + 0.1), light.range, (light_index * 6) as f32 + face as f32],
						depth: [light.steps(), 0.0, 0.0, 0.0],
						region: [size as f32, moment_size as f32, 0.0, 0.0],
						place: [0.0; 4],
						weights: [[[0.0; 4]; 4]; 2],
					};
					let uniform_buffer = lease.buffer("point shadow blur", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&uniform));
					let rows_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
						label: Some("point shadow rows"),
						layout: &self.pipelines.depth_layers_layout,
						entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }, wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(maps) }],
					});
					let target = moments.create_view(&wgpu::TextureViewDescriptor { label: Some("point shadow moments layer"), dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: layer, array_layer_count: Some(1), ..Default::default() });
					let cols_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
						label: Some("point shadow cols"),
						layout: &self.pipelines.sun_blur_layout,
						entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buffer.as_entire_binding() }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&rows_view) }],
					});
					let empty = !drawn[light_index * 6 + face as usize];
					let blur = [(&passes[0], &rows_group, &rows_view, "point shadow rows"), (&passes[1], &cols_group, &target, "point shadow cols")];
					let fill = [(&passes[2], &cols_group, &target, "point shadow empty")];
					for &(pipeline, group, view, label) in if empty { &fill[..] } else { &blur[..] } {
						let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
							label: Some(label),
							color_attachments: &[Some(wgpu::RenderPassColorAttachment {
								view,
								depth_slice: None,
								resolve_target: None,
								ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
							})],
							depth_stencil_attachment: None,
							timestamp_writes: profile.pass(label),
							occlusion_query_set: None,
						});
						pass.set_pipeline(pipeline);
						pass.set_bind_group(0, group, &[]);
						pass.draw(0..3, 0..1);
					}
					layer += 1;
				}
			}
		}
		let bytes = moment_size as u64 * moment_size as u64 * layers as u64 * pipelines::POINT_MOMENTS_FORMAT.block_copy_size(None).unwrap() as u64;
		(view, moments, bytes)
	}

	/// The draws among `casters` whose colour map's alpha cuts their shadow, each with its material's
	/// bind group: the views' (render::residency holds their colour maps for the shadow maps too), else
	/// one made from what its maps hold.
	/// A view's layers ([`ViewRequest::layers`]) into its encoder: each instance owned by its part (a decal's
	/// by the part it is on), drawn under `frame_group`'s camera.
	fn encode_view_layers(&self, scene: &Scene, prepared: &Prepared, encoder: &mut wgpu::CommandEncoder, frame_group: &wgpu::BindGroup, (width, height): (u32, u32), profile: &profile::Profile) -> ids::LayersReadback {
		let device = &self.gpu.device;
		let mut owners = vec![0u32; prepared.instance_count.max(1)];
		for (part, draw) in prepared.part_draws.iter().enumerate() {
			if let Some((instance, _)) = draw {
				owners[*instance as usize] = part as u32 + 1;
			}
		}
		// (a decal's order starts with its part's main draw: that draw's part owns it)
		for draw in prepared.draws.iter().filter(|draw| draw.decal) {
			if let (Some(owner), Some(&part)) = (owners.get_mut(draw.instance as usize), prepared.draw_parts.get(draw.decal_order.0 as usize)) {
				*owner = part + 1;
			}
		}
		let id_pipelines = self.id_pipelines();
		let pipelines = self.layers.get_or_init(|| {
			let _making = pipelines::making(&self.gpu.pipelines_made, &"layers");
			ids::LayerPipelines::new(&self.gpu, &self.pipelines.frame_layout)
		});
		ids::encode_layers(device, encoder, id_pipelines, pipelines, &owners, prepared.part_draws.len(), scene, frame_group, &prepared.draws, width, height, profile)
	}

	fn shadow_cutouts<'a>(&self, groups: &residency::ViewGroups, casters: impl Iterator<Item = &'a DrawItem>) -> Vec<(&'a DrawItem, wgpu::BindGroup)> {
		casters.filter(|draw| draw.shadow_cutout && !draw.decal).map(|draw| (draw, groups.get(&draw.material).cloned().unwrap_or_else(|| self.material_group(&draw.material)))).collect()
	}

	/// Draws the decals among the `casters` of a sun cascade or a local light's face (`fs_decal_shadow`: a Decal or Texture on
	/// a part that casts no shadow of its own, DrawItem::decal with casts_shadow) into its depth pass, on their face's runs.
	fn draw_decal_shadows<'a>(&self, pass: &mut wgpu::RenderPass<'_>, groups: &residency::ViewGroups, casters: impl Iterator<Item = &'a DrawItem>, of: pipelines::DecalShadowPass) {
		let mut decals = casters.filter(|draw| draw.decal && draw.casts_shadow).peekable();
		if decals.peek().is_none() {
			return;
		}
		pass.set_pipeline(self.pipelines.decal_shadow(&self.gpu.device, of));
		for draw in decals {
			let group = groups.get(&draw.material).cloned().unwrap_or_else(|| self.material_group(&draw.material));
			pass.set_bind_group(1, &group, &[]);
			pass.set_vertex_buffer(0, draw.mesh.vertex_buffer.slice(..));
			pass.set_index_buffer(draw.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
			draw.draw_indexed(pass);
		}
	}

	/// A view's sun cascades: per cascade, depth from the sun, then its warped moments blurred along
	/// rows and along columns into the cascade's column of one atlas, all into the frame's encoder
	/// (render_view): a submission each took 0.5 ms of CPU, 2 of a map clip's 6 ms frames.
	/// Every cascade draws its depth into the top-left of one target as big as the largest (a viewport of
	/// its side) and its rows into one as big as the most rows any of them blurs, so they take no more
	/// memory than when each submission gave them back to the next. The blurs draw only the texels the
	/// cascade's casters can reach, and the atlas holds no others ([`SunPlace`]). Returns the atlas and
	/// each cascade's place in it.
	#[allow(clippy::too_many_arguments)]
	fn render_sun_shadows(&self, prepared: &Prepared, cascades: &[SunCascade], groups: &residency::ViewGroups, lease: &reuse::Lease, profile: &profile::Profile, encoder: &mut wgpu::CommandEncoder, publish: &mut Vec<PendingShadows>, kept: Option<&kept_shadows::Frame<'_>>) -> (wgpu::TextureView, Vec<SunPlace>) {
		let whole = sun_atlas_whole();
		let mut key = shadow_reuse::sun_key(cascades, prepared.sun_direction);
		key.push(whole as u8);
		if prepared.immutable && kept.is_none() && let Some(maps) = self.shadows.get(prepared.casters(), &key, &self.reuse) {
			let found = (maps.view.clone(), maps.places.clone());
			lease.hold(maps);
			return found;
		}
		let keep = prepared.immutable && kept.is_none() && self.shadows.repeated(prepared.casters(), &key);
		// the passes' pipelines made side by side where these cascades are the first the device draws
		// (Pipelines::ensure): the moments' two, and the depth's for each side a caster of one of them has
		// each cascade's casters (by draw, in their order), found once: those whose sphere reaches its square
		// (SunCascade::reaches) within its depth pass's clip volume
		let draws = &prepared.casters().draws;
		let casters: Vec<Vec<u32>> = cascades
			.iter()
			.map(|cascade| {
				let frustum = culling::Frustum::new(cascade.view_proj);
				// (decals among them: those of a part that casts no shadow of its own, `draw_decal_shadows`)
				draws.iter().enumerate().filter(|(_, draw)| draw.casts_shadow && cascade.reaches(draw, prepared.sun_direction) && draw.in_frustum(&frustum)).map(|(index, _)| index as u32).collect()
			})
			.collect();
		let mut wanted = vec![Key::SunMoments, Key::SunBlur];
		for (double_sided, pipeline) in [(false, Key::SunDepthFront), (true, Key::SunDepth)] {
			let drawn = |list: &Vec<u32>| list.iter().any(|&index| !draws[index as usize].shadow_cutout && draws[index as usize].double_sided == double_sided);
			if !self.pipelines.is_made(pipeline) && casters.iter().any(drawn) {
				wanted.push(pipeline);
			}
		}
		self.pipelines.ensure(&wanted);
		let device = &self.gpu.device;
		let target = |lease: &reuse::Lease, label: &str, (width, height): (u32, u32), format: wgpu::TextureFormat| {
			lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some(label),
				size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
		};
		// each cascade's texels the blurs draw, side by side in the atlas: those round what its depth pass
		// draws (the casters whose sphere reaches its square, SunCascade::reaches, within the pass's clip volume)
		let mut places: Vec<SunPlace> = Vec::with_capacity(cascades.len());
		for (cascade, list) in cascades.iter().zip(&casters) {
			let place = if whole {
				SunPlace::whole(cascade.texels)
			} else {
				SunPlace::of(sun_caster_texels(cascade, list.iter().map(|&index| &draws[index as usize])), cascade.taps, cascade.texels).within(cascade.read)
			};
			places.push(place);
		}
		let (width, height) = lay_out_sun(&mut places);
		let step = |texels: u32| texels.max(1).next_multiple_of(SUN_TARGET_STEP);
		let side = cascades.iter().map(|cascade| cascade.texels).max().unwrap_or(1);
		// (the rows a cascade blurs: its place's and the taps above and below)
		let row_count = |(place, cascade): (&SunPlace, &SunCascade)| {
			let (first, last) = place.rows(cascade.taps, cascade.texels);
			last - first + 1
		};
		let rows_size = (step(places.iter().map(|place| place.size()[0]).max().unwrap_or(1)).min(side), step(places.iter().zip(cascades).map(row_count).max().unwrap_or(1)).min(side));
		let atlas_desc = wgpu::TextureDescriptor {
			label: Some("sun moments"),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: SUN_MOMENTS_FORMAT,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
			view_formats: &[],
		};
		// an atlas the cache keeps is its alone; the rest are this frame's scratch; a live frame's, the atlas kept from the
		// frame before, the cascades whose casters and projection held not drawn again (kept_shadows)
		let sun = prepared.sun_direction;
		let mut using = kept.map(|frame| frame.sun(&self.gpu.device, prepared.casters(), cascades, &places, (width, height), sun, whole, SUN_MOMENTS_FORMAT));
		let atlas_texture = match &using {
			Some(using) => using.atlas.clone(),
			None if keep => lease.kept(&atlas_desc),
			None => lease.scratch(&atlas_desc),
		};
		let atlas = atlas_texture.create_view(&Default::default());
		let depth = target(lease, "sun depth", (side, side), SHADOW_FORMAT);
		let rows = target(lease, "sun moment rows", rows_size, SUN_MOMENTS_FORMAT);
		let unclipped = pipelines::sun_unclipped(&self.gpu.device);
		for (index, (cascade, place)) in cascades.iter().zip(&places).enumerate() {
			if let Some(using) = using.as_mut() {
				if !using.dirty[index] {
					continue;
				}
				kept_shadows::Frame::drew_cascade(using, index, cascade, sun, whole, prepared.casters(), &casters[index]);
			}
			let side = cascade.texels as f32;
			let [place_width, place_height] = place.size();
			let (first_row, last_row) = place.rows(cascade.taps, cascade.texels);
			let mut frame = self.frame_uniform(None, 1, 1, 1);
			let (through, [part, more]) = cascade.drawn(unclipped);
			frame.shadow_view_proj = through.to_cols_array_2d();
			frame.viewport = cascade.corners();
			let frame_buffer = lease.buffer("sun depth frame", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&frame));
			let frame_group = self.frame_bind_group(prepared, &frame_buffer, &self.no_light_bindings(prepared), self.plain_frame_views());
			// (the row target's first texel holds the place's first column and the first row blurred; the atlas
			// holds the place's first texel at its column and row 0)
			let [blur_step, blur_row] = cascade.blur_rows();
			let blur = SunBlurUniform {
				params: [0.0, cascade.taps as f32, SUN_WARP, 0.0],
				depth: [part, more, 0.0, 0.0],
				region: [cascade.texels as f32, blur_step, place.low[0] as f32, first_row as f32],
				place: [place.low[0] as f32 - place.column as f32, place.low[1] as f32, 0.0, blur_row],
				weights: bytemuck::cast(cascade.weights),
			};
			let blur_buffer = lease.buffer("sun blur", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&blur));
			let moments_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("sun moments"),
				layout: &self.pipelines.sun_moments_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: blur_buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&depth) },
				],
			});
			let blur_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("sun blur"),
				layout: &self.pipelines.sun_blur_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: blur_buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&rows) },
				],
			});
			let list = &casters[index];
			if let Some(frame) = kept {
				frame.drew_shadows(list.len());
			}
			{
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("sun depth"),
					color_attachments: &[],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
						view: &depth,
						depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(pipelines::sun_depth_order(&self.gpu.device).1), store: wgpu::StoreOp::Store }),
						stencil_ops: None,
					}),
					timestamp_writes: profile.pass("sun depth"),
					occlusion_query_set: None,
				});
				pass.set_viewport(0.0, 0.0, side, side, 0.0, 1.0);
				let [x, y, w, h] = place.depth_rect(cascade.taps, cascade.texels);
				pass.set_scissor_rect(x, y, w, h);
				pass.set_bind_group(0, &frame_group, &[]);
				// its casters (`casters`)
				let in_cascade = || list.iter().map(|&index| &draws[index as usize]);
				for (double_sided, pipeline) in [(false, Key::SunDepthFront), (true, Key::SunDepth)] {
					// (a pipeline no caster of the cascade draws with is not made: Pipelines::get)
					let mut sided = in_cascade().filter(|draw| !draw.shadow_cutout && draw.double_sided == double_sided).peekable();
					if sided.peek().is_none() {
						continue;
					}
					pass.set_pipeline(self.pipelines.get(pipeline));
					let mut runs = runs::Runs::new(1);
					for draw in sided {
						runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, None);
					}
					runs.finish(&mut pass);
				}
				// those whose colour map's alpha cuts their shadow, through it (`fs_shadow_cutout`)
				let cutouts = self.shadow_cutouts(groups, in_cascade());
				for double_sided in [false, true] {
					let mut sided = cutouts.iter().filter(|(draw, _)| draw.double_sided == double_sided).peekable();
					if sided.peek().is_none() {
						continue;
					}
					pass.set_pipeline(self.pipelines.shadow_cutout(&self.gpu.device, double_sided));
					let mut runs = runs::Runs::new(1);
					for (draw, group) in sided {
						runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(group));
					}
					runs.finish(&mut pass);
				}
				self.draw_decal_shadows(&mut pass, groups, in_cascade(), pipelines::DecalShadowPass::Sun);
			}
			let color_pass = |encoder: &mut wgpu::CommandEncoder, label: &str, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>| {
				encoder
					.begin_render_pass(&wgpu::RenderPassDescriptor {
						label: Some(label),
						color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
						depth_stencil_attachment: None,
						timestamp_writes: profile.pass(label),
						occlusion_query_set: None,
					})
					.forget_lifetime()
			};
			{
				let mut pass = color_pass(encoder, "sun moment rows", &rows, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
				pass.set_scissor_rect(0, 0, place_width, last_row - first_row + 1);
				pass.set_pipeline(self.pipelines.get(Key::SunMoments));
				pass.set_bind_group(0, &moments_group, &[]);
				pass.draw(0..3, 0..1);
			}
			{
				// into the cascade's place in the atlas, keeping the others' (the first clears what an earlier render
				// left in the atlas)
				// (a live frame's drawing some of them keeps the rest)
				let load = if place.column == 0 && using.as_ref().is_none_or(|using| using.all) { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
				let mut pass = color_pass(encoder, "sun moment columns", &atlas, load);
				pass.set_scissor_rect(place.column, 0, place_width, place_height);
				pass.set_pipeline(self.pipelines.get(Key::SunBlur));
				pass.set_bind_group(0, &blur_group, &[]);
				pass.draw(0..3, 0..1);
			}
		}
		if keep {
			publish.push(PendingShadows { key, maps: shadow_reuse::Maps { view: atlas.clone(), places: places.clone(), bytes: width as u64 * height as u64 * SUN_MOMENTS_FORMAT.block_copy_size(None).unwrap() as u64 }, textures: vec![atlas_texture] });
		}
		if let (Some(frame), Some(using)) = (kept, using) {
			frame.sun_done(using);
		}
		(atlas, places)
	}

	/// Pre-plans GPU-driven sun shadow cascades so `cull_indirect.wgsl` culls only dirty cascades in
	/// the same compute pass as view frustum culling.
	#[allow(clippy::too_many_arguments)]
	fn plan_sun_shadows_indirect(
		&self,
		prepared: &Prepared,
		cascades: &[SunCascade],
		lease: &reuse::Lease,
		kept: Option<&kept_shadows::Frame<'_>>,
		synced: &indirect::SyncedIndirect,
	) -> Result<(wgpu::TextureView, Vec<SunPlace>), Box<SunIndirectPlan>> {
		let whole = sun_atlas_whole();
		let mut key = shadow_reuse::sun_key(cascades, prepared.sun_direction);
		key.push(whole as u8);
		if prepared.immutable && kept.is_none() && let Some(maps) = self.shadows.get(prepared.casters(), &key, &self.reuse) {
			let found = (maps.view.clone(), maps.places.clone());
			lease.hold(maps);
			return Ok(found);
		}
		let keep = prepared.immutable && kept.is_none() && self.shadows.repeated(prepared.casters(), &key);
		let mut places: Vec<SunPlace> = Vec::with_capacity(cascades.len());
		for cascade in cascades {
			let place = if whole {
				SunPlace::whole(cascade.texels)
			} else {
				let covered = match synced.side.caster_bounds {
					indirect::CasterBounds::Empty => None,
					indirect::CasterBounds::Unbounded => Some(([0; 2], [cascade.texels - 1; 2])),
					indirect::CasterBounds::Box(low, high) => {
						let bounds = culling::Bounds::new((low, high), Affine3A::IDENTITY);
						let (least, most) = bounds.span(cascade.view_proj);
						let side = cascade.texels as f32;
						let last = cascade.texels - 1;
						let (lo, hi) = (
							glam::Vec2::new((least.x * 0.5 + 0.5) * side, (0.5 - most.y * 0.5) * side),
							glam::Vec2::new((most.x * 0.5 + 0.5) * side, (0.5 - least.y * 0.5) * side),
						);
						if !lo.is_finite() || !hi.is_finite() {
							Some(([0; 2], [last; 2]))
						} else {
							let texel = |at: f32, by: f32| (at.floor() + by).clamp(0.0, last as f32) as u32;
							Some(([texel(lo.x, -1.0), texel(lo.y, -1.0)], [texel(hi.x, 1.0), texel(hi.y, 1.0)]))
						}
					}
				};
				SunPlace::of(covered, cascade.taps, cascade.texels).within(cascade.read)
			};
			places.push(place);
		}
		let (width, height) = lay_out_sun(&mut places);
		let sun = prepared.sun_direction;
		let using = kept.map(|frame| frame.sun(&self.gpu.device, prepared.casters(), cascades, &places, (width, height), sun, whole, SUN_MOMENTS_FORMAT));
		let mut cascade_mask = 0u32;
		for index in 0..cascades.len().min(4) {
			if using.as_ref().is_none_or(|u| u.dirty[index]) {
				cascade_mask |= 1u32 << index;
			}
		}
		Err(Box::new(SunIndirectPlan { key, whole, keep, places, atlas_size: (width, height), using, cascade_mask }))
	}

	/// Renders dirty sun shadow cascades using GPU-culled indirect draws from `cull_indirect.wgsl`
	/// (buckets `8..24`), plus any rare fallback casters not in the megabuffer.
	#[allow(clippy::too_many_arguments)]
	fn render_sun_shadows_indirect(
		&self,
		prepared: &Prepared,
		cascades: &[SunCascade],
		groups: &residency::ViewGroups,
		lease: &reuse::Lease,
		profile: &profile::Profile,
		encoder: &mut wgpu::CommandEncoder,
		publish: &mut Vec<PendingShadows>,
		kept: Option<&kept_shadows::Frame<'_>>,
		mut plan: SunIndirectPlan,
		synced: &indirect::SyncedIndirect,
		indirect_scene: &indirect::IndirectScene,
		mega_vb: &wgpu::Buffer,
		mega_ib: &wgpu::Buffer,
		bindless_bg: &wgpu::BindGroup,
	) -> (wgpu::TextureView, Vec<SunPlace>) {
		let device = &self.gpu.device;
		let (width, height) = plan.atlas_size;
		let atlas_desc = wgpu::TextureDescriptor {
			label: Some("sun moments"),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: SUN_MOMENTS_FORMAT,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
			view_formats: &[],
		};
		let atlas_texture = match &plan.using {
			Some(using) => using.atlas.clone(),
			None if plan.keep => lease.kept(&atlas_desc),
			None => lease.scratch(&atlas_desc),
		};
		let atlas = atlas_texture.create_view(&Default::default());
		let sun = prepared.sun_direction;
		let stride_bytes = synced.bucket_stride as u64 * indirect::INDIRECT_INDEXED_STRIDE;
		let caster_draws = &prepared.casters().draws;

		// Render dirty cascades into layers of a shared D32Float Texture2DArray at origin (0, 0)
		// (bit-exact depth rasterization vs standalone 2D targets), then batch all cascades'
		// horizontal moment rows into 1 pass (`SunMomentsArray`) and vertical blur into 1 pass (`SunBlur`).
		struct DirtyCascade {
			index: usize,
			rx: u32,
			place_width: u32,
			place_height: u32,
			first_row: u32,
			row_height: u32,
			column: u32,
			low0: u32,
			low1: u32,
		}
		let mut dirty_list: Vec<DirtyCascade> = Vec::with_capacity(cascades.len());
		let mut max_side = 0u32;
		let (mut cur_rx, mut rows_h) = (0u32, 0u32);

		for (index, (cascade, place)) in cascades.iter().zip(&plan.places).enumerate() {
			if let Some(using) = plan.using.as_mut() {
				if !using.dirty[index] {
					continue;
				}
				kept_shadows::Frame::drew_cascade(using, index, cascade, sun, plan.whole, prepared.casters(), &synced.side.all_sun_caster_draws);
			}
			let s = cascade.texels;
			max_side = max_side.max(s);
			let [place_width, place_height] = place.size();
			let (first_row, last_row) = place.rows(cascade.taps, s);
			let row_height = last_row - first_row + 1;
			let rx = cur_rx;
			cur_rx += place_width;
			rows_h = rows_h.max(row_height);

			dirty_list.push(DirtyCascade {
				index,
				rx,
				place_width,
				place_height,
				first_row,
				row_height,
				column: place.column,
				low0: place.low[0],
				low1: place.low[1],
			});
		}

		if !dirty_list.is_empty() {
			let mut wanted = vec![Key::SunMomentsArray, Key::SunBlur];
			if synced.side.has_sun_depth[0] {
				wanted.push(Key::SunDepthFront);
			}
			if synced.side.has_sun_depth[1] {
				wanted.push(Key::SunDepth);
			}
			wanted.retain(|key| !self.pipelines.is_made(*key));
			if !wanted.is_empty() {
				self.pipelines.ensure(&wanted);
			}

			let depth_array = lease.scratch(&wgpu::TextureDescriptor {
				label: Some("sun depth array"),
				size: wgpu::Extent3d { width: max_side.max(1), height: max_side.max(1), depth_or_array_layers: dirty_list.len() as u32 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: SHADOW_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			});
			let depth_array_view = depth_array.create_view(&wgpu::TextureViewDescriptor {
				label: Some("sun depth array view"),
				dimension: Some(wgpu::TextureViewDimension::D2Array),
				..Default::default()
			});
			let rows = lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some("sun moment rows atlas"),
				size: wgpu::Extent3d { width: cur_rx.max(1), height: rows_h.max(1), depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: SUN_MOMENTS_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			});
			let no_lights = self.no_light_bindings(prepared);

			let mut frame_groups: Vec<wgpu::BindGroup> = Vec::with_capacity(dirty_list.len());
			let mut moments_groups: Vec<wgpu::BindGroup> = Vec::with_capacity(dirty_list.len());
			let mut blur_groups: Vec<wgpu::BindGroup> = Vec::with_capacity(dirty_list.len());
			let unclipped = pipelines::sun_unclipped(&self.gpu.device);
			for (k, dc) in dirty_list.iter().enumerate() {
				let cascade = &cascades[dc.index];
				let mut frame = self.frame_uniform(None, 1, 1, 1);
				let (through, [part, more]) = cascade.drawn(unclipped);
				frame.shadow_view_proj = through.to_cols_array_2d();
				frame.viewport = cascade.corners();
				let frame_buffer = indirect_scene.write_sun_frame_uniform(&self.gpu, dc.index, bytemuck::bytes_of(&frame));
				frame_groups.push(self.frame_bind_group(prepared, &frame_buffer, &no_lights, self.plain_frame_views()));
				let [blur_step, blur_row] = cascade.blur_rows();
				let blur = SunBlurUniform {
					params: [0.0, cascade.taps as f32, SUN_WARP, 0.0],
					depth: [part, more, 0.0, 0.0],
					region: [cascade.texels as f32, blur_step, (dc.low0 as i32 - dc.rx as i32) as f32, dc.first_row as f32],
					place: [(dc.low0 as i32 - dc.column as i32) as f32, dc.low1 as f32, k as f32, blur_row],
					weights: bytemuck::cast(cascade.weights),
				};
				let blur_buffer = indirect_scene.write_sun_blur_uniform(&self.gpu, dc.index, bytemuck::bytes_of(&blur));
				moments_groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
					label: Some("sun moments array"),
					layout: &self.pipelines.depth_layers_layout,
					entries: &[
						wgpu::BindGroupEntry { binding: 0, resource: blur_buffer.as_entire_binding() },
						wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&depth_array_view) },
					],
				}));
				blur_groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
					label: Some("sun blur"),
					layout: &self.pipelines.sun_blur_layout,
					entries: &[
						wgpu::BindGroupEntry { binding: 0, resource: blur_buffer.as_entire_binding() },
						wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&rows) },
					],
				}));
			}

			// Depth passes: 1 per dirty cascade into its own layer at origin (0, 0) for bit-exact snapping.
			let has_cutout = synced.side.has_sun_cutout_sided[0] || synced.side.has_sun_cutout_sided[1];
			for (k, dc) in dirty_list.iter().enumerate() {
				let cascade = &cascades[dc.index];
				let side = cascade.texels as f32;
				let layer_view = depth_array.create_view(&wgpu::TextureViewDescriptor {
					label: Some("sun depth layer"),
					dimension: Some(wgpu::TextureViewDimension::D2),
					base_array_layer: k as u32,
					array_layer_count: Some(1),
					..Default::default()
				});
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("sun depth"),
					color_attachments: &[],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
						view: &layer_view,
						depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(pipelines::sun_depth_order(&self.gpu.device).1), store: wgpu::StoreOp::Store }),
						stencil_ops: None,
					}),
					timestamp_writes: profile.pass("sun depth"),
					occlusion_query_set: None,
				});
				if cascade.texels < max_side {
					pass.set_viewport(0.0, 0.0, side, side, 0.0, 1.0);
				}
				let [x, y, w, h] = plan.places[dc.index].depth_rect(cascade.taps, cascade.texels);
				pass.set_scissor_rect(x, y, w, h);
				pass.set_bind_group(0, &frame_groups[k], &[]);
				pass.set_vertex_buffer(0, mega_vb.slice(..));
				pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
				for (double_sided, pipeline) in [(false, Key::SunDepthFront), (true, Key::SunDepth)] {
					if !synced.side.has_sun_depth[double_sided as usize] {
						continue;
					}
					let bucket = indirect::bucket_sun_depth(dc.index, double_sided);
					pass.set_pipeline(self.pipelines.get(pipeline));
					pass.multi_draw_indexed_indirect_count(
						&synced.indirect_args_buf,
						bucket as u64 * stride_bytes,
						&synced.draw_counts_buf,
						bucket as u64 * 4,
						synced.draw_count,
					);
				}
				if has_cutout {
					pass.set_bind_group(1, bindless_bg, &[]);
					for double_sided in [false, true] {
						if !synced.side.has_sun_cutout_sided[double_sided as usize] {
							continue;
						}
						let bucket = indirect::bucket_sun_cutout(dc.index, double_sided);
						pass.set_pipeline(self.pipelines.shadow_cutout_bindless(double_sided));
						pass.multi_draw_indexed_indirect_count(
							&synced.indirect_args_buf,
							bucket as u64 * stride_bytes,
							&synced.draw_counts_buf,
							bucket as u64 * 4,
							synced.draw_count,
						);
					}
				}
				if !synced.side.fallback_sun_casters.is_empty() {
					let frustum = culling::Frustum::new(cascade.view_proj);
					let in_cascade: Vec<&DrawItem> = synced
						.side
						.fallback_sun_casters
						.iter()
						.map(|&i| &caster_draws[i as usize])
						.filter(|draw| cascade.reaches(draw, sun) && draw.in_frustum(&frustum))
						.collect();
					for (double_sided, pipeline) in [(false, Key::SunDepthFront), (true, Key::SunDepth)] {
						let mut sided = in_cascade.iter().copied().filter(|draw| !draw.shadow_cutout && draw.double_sided == double_sided).peekable();
						if sided.peek().is_none() {
							continue;
						}
						pass.set_pipeline(self.pipelines.get(pipeline));
						let mut runs = runs::Runs::new(1);
						for draw in sided {
							runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, None);
						}
						runs.finish(&mut pass);
					}
					let cutouts = self.shadow_cutouts(groups, in_cascade.iter().copied());
					for double_sided in [false, true] {
						let mut sided = cutouts.iter().filter(|(draw, _)| draw.double_sided == double_sided).peekable();
						if sided.peek().is_none() {
							continue;
						}
						pass.set_pipeline(self.pipelines.shadow_cutout(device, double_sided));
						let mut runs = runs::Runs::new(1);
						for (draw, group) in sided {
							runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(group));
						}
						runs.finish(&mut pass);
					}
					self.draw_decal_shadows(&mut pass, groups, in_cascade.iter().copied(), pipelines::DecalShadowPass::Sun);
				}
			}

			// Batched horizontal moment rows across all dirty cascades in 1 RenderPass.
			{
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("sun moment rows"),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment {
						view: &rows,
						resolve_target: None,
						depth_slice: None,
						ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
					})],
					depth_stencil_attachment: None,
					timestamp_writes: profile.pass("sun moment rows"),
					occlusion_query_set: None,
				});
				pass.set_pipeline(self.pipelines.get(Key::SunMomentsArray));
				for (k, dc) in dirty_list.iter().enumerate() {
					pass.set_scissor_rect(dc.rx, 0, dc.place_width, dc.row_height);
					pass.set_bind_group(0, &moments_groups[k], &[]);
					pass.draw(0..3, 0..1);
				}
			}

			// Batched vertical moment blur into atlas across all dirty cascades in 1 RenderPass.
			{
				let load = if plan.using.as_ref().is_none_or(|using| using.all) { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("sun moment columns"),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment {
						view: &atlas,
						resolve_target: None,
						depth_slice: None,
						ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
					})],
					depth_stencil_attachment: None,
					timestamp_writes: profile.pass("sun moment columns"),
					occlusion_query_set: None,
				});
				pass.set_pipeline(self.pipelines.get(Key::SunBlur));
				for (k, dc) in dirty_list.iter().enumerate() {
					pass.set_scissor_rect(dc.column, 0, dc.place_width, dc.place_height);
					pass.set_bind_group(0, &blur_groups[k], &[]);
					pass.draw(0..3, 0..1);
				}
			}
		}
		if plan.keep {
			publish.push(PendingShadows {
				key: plan.key,
				maps: shadow_reuse::Maps {
					view: atlas.clone(),
					places: plan.places.clone(),
					bytes: width as u64 * height as u64 * SUN_MOMENTS_FORMAT.block_copy_size(None).unwrap() as u64,
				},
				textures: vec![atlas_texture],
			});
		}
		if let (Some(frame), Some(using)) = (kept, plan.using) {
			frame.sun_done(using);
		}
		(atlas, plan.places)
	}

	#[doc(hidden)]
	pub fn frame_uniform(&self, camera: Option<&Camera>, width: u32, height: u32, light_count: u32) -> FrameUniform {
		let mut frame = FrameUniform::zeroed();
		if let Some(camera) = camera {
			let view_proj = camera.view_projection(width as f32 / height as f32);
			frame.view_proj = view_proj.to_cols_array_2d();
			frame.inv_view_proj = camera.inverse_view_projection(width as f32 / height as f32).to_cols_array_2d();
			frame.camera_position = Vec4::from((camera.eye, camera.near)).into();
			frame.fog[3] = camera.pull;
			frame.light_cluster_view = Vec4::from((-Vec3::from(camera.world.z_axis).normalize_or(Vec3::Z), 0.0)).into();
			frame.planes[0] = camera.far_share();
		}
		frame.counts = [light_count, light_count, 0, 0];
		frame.viewport = [width as f32, height as f32, 1.0 / width as f32, 1.0 / height as f32];
		frame.sky_specular_colour = sky_specular_colour();
		frame.specular_fade = specular_fade();
		// level 21: the high-quality shading everywhere, and the sun as round the focus (faces turned from it unlit)
		frame.quality_shading = quality_shading(&crate::quality::Quality::top());
		frame.quality_focus = [0.0, 0.0, 0.0, 1e9];
		frame
	}

	/// Local light bindings for passes that shade nothing.
	#[doc(hidden)]
	pub fn no_light_bindings<'a>(&'a self, prepared: &'a Prepared) -> LightBindings<'a> {
		LightBindings { lights: &prepared.no_lights, point_moments: &self.defaults.empty_point_moments, shadow_matrices: &self.defaults.no_light_matrices, voxel_field: &self.defaults.no_voxel_field, clusters: &self.defaults.no_light_clusters }
	}

	/// The views of a frame without the sun's shadow, a depth copy, occlusion or glass.
	#[doc(hidden)]
	pub fn plain_frame_views(&self) -> FrameViews<'_> {
		FrameViews {
			shadow: &self.defaults.empty_moments,
			scene_depth: &self.defaults.empty_shadow,
			occlusion: &self.defaults.white.view,
			scene_color: &self.defaults.black.view,
			water_depth: &self.defaults.no_water_depth,
		}
	}

	#[doc(hidden)]
	pub fn frame_bind_group(&self, prepared: &Prepared, frame_buffer: &wgpu::Buffer, lights: &LightBindings, views: FrameViews<'_>) -> wgpu::BindGroup {
		let FrameViews { shadow, scene_depth, occlusion, scene_color, water_depth } = views;
		let [organic_view, surface_albedo_view, surface_normal_view] = prepared.frame_views.get_or_init(|| {
			[
				prepared.organic_noise.as_ref().map_or_else(|| self.defaults.black.view.clone(), |noise| noise.view()),
				prepared.surface_maps.as_ref().map_or_else(|| self.defaults.black.view.clone(), |(albedo, _)| albedo.view()),
				prepared.surface_maps.as_ref().map_or_else(|| self.defaults.black.view.clone(), |(_, normal)| normal.view()),
			]
		});
		self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("frame"),
			layout: &self.pipelines.frame_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 1, resource: prepared.instances.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(shadow) },
				wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&prepared.environment.specular) },
				wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
				wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&self.defaults.brdf_lut) },
				wgpu::BindGroupEntry { binding: 7, resource: lights.lights.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(scene_depth) },
				// black: level 0 everywhere, the plain tiling (shifted by a part's texture offset)
				wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(organic_view) },
				wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(surface_albedo_view) },
				wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(surface_normal_view) },
				wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&self.defaults.wang_index.view) },
				wgpu::BindGroupEntry { binding: 14, resource: lights.shadow_matrices.as_entire_binding() },
				wgpu::BindGroupEntry {
					binding: 15,
					resource: wgpu::BindingResource::TextureView(prepared.light().and_then(|light| light.grid.as_ref()).map(|(view, _, _, _)| view).unwrap_or(&self.defaults.no_light_grid)),
				},
				wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::TextureView(occlusion) },
				wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::TextureView(scene_color) },
				wgpu::BindGroupEntry { binding: 19, resource: wgpu::BindingResource::TextureView(&prepared.environment.faded) },
				wgpu::BindGroupEntry { binding: 18, resource: wgpu::BindingResource::TextureView(lights.voxel_field) },
				wgpu::BindGroupEntry { binding: 20, resource: lights.clusters.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 21, resource: water_depth.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 22, resource: wgpu::BindingResource::TextureView(lights.point_moments) },
				// (a placeholder array where no part has a detail normal map: never read)
				wgpu::BindGroupEntry {
					binding: 23,
					resource: wgpu::BindingResource::TextureView(prepared.detail_maps.as_ref().map_or(&self.defaults.no_sky_images, |maps| &maps.view)),
				},
			],
		})
	}

	/// Draws a decal over its part (the frame bind group and `Key::Decal(samples, bind)`'s pipeline for
	/// its mesh are set); on a posed skinned mesh projected from its bind pose (`vs_decal_bind`).
	fn draw_decal(&self, pass: &mut wgpu::RenderPass<'_>, groups: &residency::ViewGroups, draw: &DrawItem) {
		pass.set_bind_group(1, groups.of(&draw.material), &[]);
		pass.set_vertex_buffer(0, draw.mesh.vertex_buffer.slice(..));
		if let Some(bind) = &draw.mesh.bind {
			pass.set_vertex_buffer(1, bind.slice(..));
		}
		pass.set_index_buffer(draw.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
		draw.draw_indexed(pass);
	}

	#[allow(clippy::too_many_arguments)]
	#[allow(clippy::type_complexity)]
	fn render_view(&self, scene: &Scene, prepared: &Prepared, request: &ViewRequest, view_guis: &guis::ViewGuis, groups: &residency::ViewGroups, stats: &mut RenderStats, output: (&reuse::Lease, Option<VideoReadback>, Option<ao::HistoryUse<'_>>, Option<&ClipKept>)) -> Result<PendingView<'_>> {
		let (lease, video, ao_history, clip) = output;
		let draw_start = Instant::now();
		let capture = renderdoc::view();
		let profile = profile::Profile::new(&self.gpu);
		let spans = profile::Spans::default();
		let device = &self.gpu.device;
		// the frame's one submission: its shadows, the occlusion, the scene and its effects
		let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("view") });
		// shadow maps to keep, kept once the frame is submitted (shadow_reuse: published read-only)
		let mut publish: Vec<PendingShadows> = Vec::new();
		let supersample = request.supersample.clamp(1, 4);
		let samples = view_samples(request, self.two_samples);
		let (width, height) = (request.width.max(1), request.height.max(1));
		let (render_width, render_height) = (width * supersample, height * supersample);
		// The same display scale spans different view heights (audit-adornments and the
		// scene board's adorn-line cases). Supersampling scales the render grid once.
		let line_scale = request.gui_scale.filter(|scale| scale.is_finite() && *scale > 0.0).unwrap_or(1.0) * supersample as f32;
		let limit = device.limits().max_texture_dimension_2d;
		if render_width > limit || render_height > limit {
			return Err(anyhow!("{render_width}x{render_height} exceeds the GPU's texture limit {limit}"));
		}
		let camera = request.camera.place(prepared.bounds, width, height);
		if request.layers_alone() {
			// its layers alone (ViewRequest::layers_only): their passes read the frame's camera and the parts'
			// instances, nothing a shadow map, a light or the sky gives
			let mut frame = self.frame_uniform(Some(&camera), render_width, render_height, 0);
			frame.line_scale = line_scale;
			let frame_buffer = lease.buffer("layers frame", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&frame));
			let frame_group = self.frame_bind_group(prepared, &frame_buffer, &self.no_light_bindings(prepared), self.plain_frame_views());
			let layers = self.encode_view_layers(scene, prepared, &mut encoder, &frame_group, (width, height), &profile);
			let profile_readback = profile.resolve(device, &mut encoder);
			let submission = self.gpu.submit([encoder.finish()]);
			if let Some(capture) = capture {
				capture.end();
			}
			profile.report(&self.gpu, submission, profile_readback, width, height);
			stats.draw_ms += draw_start.elapsed().as_secs_f64() * 1000.0;
			let image = ViewImage { width, height, rgba: Vec::new(), texture: None, opaque_share: None, camera, ids: None, depth: None, layers: None, lod: None };
			return Ok(PendingView::new(self, image, submission, None, None, None, None).with_layers(Some(layers)));
		}
		let coverage = samples > 1;
		let temp_indirect;
		let indirect_scene = match clip {
			Some(clip) => &clip.indirect,
			None => {
				temp_indirect = indirect::IndirectScene::new();
				&temp_indirect
			}
		};
		let gpu_driven = self
			.draws_gpu_driven()
			.then(|| {
				let bindless = self.bindless.as_ref()?;
				let cutout_bindless = self.cutout_bindless.as_ref()?;
				let layout = self.pipelines.bindless_material_layout()?;
				let synced = indirect_scene.sync(&self.gpu, prepared, &self.megabuffer, bindless, cutout_bindless, coverage, stats.residency_reads > 0)?;
				let (mega_vb, mega_ib, cube_slice) = self.megabuffer.buffers(&self.gpu);
				let samplers = [&self.defaults.material_sampler, &self.defaults.clamped_sampler, &self.defaults.own_samplers[0], &self.defaults.own_samplers[1]];
				let bindless_bg = bindless.bind_group(&self.gpu, layout, &synced.instance_materials_buf, samplers);
				let cutout_bindless_bg = cutout_bindless.bind_group(&self.gpu, layout, &synced.cutout_instance_materials_buf, samplers);
				Some((synced, mega_vb, mega_ib, cube_slice, bindless_bg, cutout_bindless_bg))
			})
			.flatten();
		// the shadow maps, the frame's first commands: on the legacy path in a command buffer of their own
		// finished beside the frame's; on the GPU-driven path everything records into one encoder with zero Rayon
		let mut shadow_encoder = gpu_driven.is_none().then(|| device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("view shadows") }));
		let view_proj = camera.view_projection(width as f32 / height as f32);
		let frustum = culling::Frustum::new(view_proj);
		let visible_draws: Vec<&DrawItem> = if gpu_driven.is_some() {
			Vec::new()
		} else {
			prepared.draws.iter().filter(|draw| draw.in_frustum(&frustum)).collect()
		};
		// a live view's frame keeps its shadow maps where their casters held (kept_shadows; other renders of a scene kept
		// whole keep its maps whole: shadow_reuse)
		let kept_frame = clip.filter(|clip| clip.kept_shadows).map(|clip| clip.shadows.frame(prepared.casters()));
		spans.mark("cull");
		let environment = &scene.environment;
		// what the view's graphics quality level draws (crate::quality; level 21 without one)
		let quality = view_quality(request, environment);
		// the lights this view reaches, nearest first; the nearest MAX_SHADOW_LIGHTS with Shadows within the
		// level's per-pixel reach get shadow maps, of a size for how many there are (none where every surface
		// takes the lights' voxels: lights_from_voxels)
		let soft = lights_from_voxels(environment, &quality);
		let (far_start, far_end) = local_light_far(&quality);
		let (places, mut lights): (Vec<usize>, Vec<LightData>) = view_lights(&prepared.lights, camera.view_projection(width as f32 / height as f32), camera.stand()).into_iter().unzip();
		let casts = |light: &LightData| {
			let position = Vec3::new(light.position[0], light.position[1], light.position[2]);
			!soft && light.shadow[1] > 0.0 && camera.distance(position) - light.color[3] - light.shadow[2] - light.right[3].max(light.up[3]) < far_end
		};
		// six array layers a light: as many as the device holds (any GPU holds 42)
		let most = MAX_SHADOW_LIGHTS.min(self.gpu.device.limits().max_texture_array_layers as usize / 6);
		let mut shadowed: Vec<usize> = (0..lights.len()).filter(|&index| casts(&lights[index])).take(most).collect();
		// their maps' layers in the scene's order, not the camera's: a camera that moves draws with the
		// maps kept for the last frame while the same lights cast (shadow_reuse::local_key); in its
		// order, an orbit around a lit place drew every light's six faces again every frame
		shadowed.sort_by_key(|&index| places[index]);
		let mut shadow_lights: Vec<ShadowLight> = Vec::with_capacity(shadowed.len());
		let mut moment_layer = 0u32;
		for index in shadowed {
			let light = &mut lights[index];
			light.shadow[0] = (shadow_lights.len() * 6) as f32;
			// from behind a SurfaceLight's face (light_data)
			let mut sl = shadow_light(light);
			// (by the light's own place, a SurfaceLight's by its face's)
			sl.side = light_shadow_side(light.position[3] > 0.5, light.color[3], light.direction[3], camera.distance(Vec3::new(light.position[0], light.position[1], light.position[2])), camera.fov);
			// render_light_shadow_maps' moments, a layer a face in this order
			light.extra[3] = moment_layer as f32;
			moment_layer += sl.faces();
			shadow_lights.push(sl);
		}
		let shadow_size = lay_out_light_shadows(&mut shadow_lights);
		for light in lights.iter_mut().filter(|light| light.shadow[0] >= 0.0) {
			light.shadow[3] = shadow_size as f32;
		}
		let shadow_matrices: Vec<Mat4> = shadow_lights.iter().flat_map(light_shadow_matrices_at).collect();
		spans.mark("lights");
		let shadow_start = Instant::now();
		let shadow_maps = (!shadow_lights.is_empty()).then(|| {
			let shadow_enc = shadow_encoder.as_mut().unwrap_or(&mut encoder);
			self.render_light_shadow_maps(prepared, &shadow_lights, shadow_size, groups, lease, &profile, shadow_enc, &mut publish, kept_frame.as_ref())
		});
		stats.light_shadow_ms += shadow_start.elapsed().as_secs_f64() * 1000.0;
		spans.mark("light shadows");
		let shadow_matrices_buffer = (!shadow_matrices.is_empty()).then(|| lease.buffer("light shadow matrices", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&shadow_matrices)));

		let mut frame = self.frame_uniform(Some(&camera), render_width, render_height, lights.len() as u32);
		frame.line_scale = line_scale;
		frame.scene_samples = samples;
		// bit 1: every surface from the voxels; bit 2: LightingStyle Soft's ambient occlusion; bit 3: Glass
		// moves nothing behind it, below quality level 16; bit 4: a ViewportFrame's world, whose Glass blends as a
		// frame's (mesh.wgsl fs_glass); bit 5: one drawn on its frame's background; bit 6: with none of it under the
		// picture already (fs_opaque); bit 7: its surfaces in the steps a frame's picture holds (below); bits 9 to 16: the
		// render's pixels along one of the picture's (soft_shade.wgsl); from bit 17 on: how far ahead water mirrors the parts
		let framed = environment.viewport.is_some();
		let grounded = matches!(request.background, Background::Frame { .. });
		frame.counts[3] = u32::from(soft) | u32::from(environment.soft_lighting()) << 1 | u32::from(!quality.glass_refraction || framed) << 2 | u32::from(framed) << 3 | u32::from(grounded) << 4 | supersample << 8 | if framed { 0 } else { (quality.water_mirror as u32) << 16 };
		match request.background {
			Background::Frame { color: [r, g, b], under: true, .. } => frame.planes = [frame.planes[0], r, g, b],
			Background::Frame { .. } => frame.counts[3] |= 1 << 5,
			_ => {}
		}
		if (far_start, far_end) != (LOCAL_LIGHT_FAR_START, LOCAL_LIGHT_FAR_END) {
			frame.local_light_far = [far_start, far_end];
		}
		// the level's shading: high quality within its radius of the camera, per pixel within its radius of the
		// focus, the lowest shading past that (mesh.wgsl `shading_tier`)
		frame.quality_shading = quality_shading(&quality);
		// and where faces turned from the sun take some of it: past the level's radius of the focus, by cluster
		frame.quality_focus = Vec4::from((view_focus(&request.camera, &camera, prepared.bounds), quality.back_light_radius.min(1e9))).into();
		// which of them each cluster of the view's pixels can be lit by: the light within its Range (past
		// a SurfaceLight's face), the far surfaces' voxels 6 studs out within their reach (under Soft the
		// near surfaces' too, a light placed with a playback's as well, and past a lower level's per-pixel
		// reach, where it lights up to 580-600 studs)
		let placed_far = frame.local_light_far[1] > 0.0;
		let forward = -Vec3::from(camera.world.matrix3.z_axis).normalize();
		let reaches: Vec<light_clusters::Reach> = lights
			.iter()
			.map(|light| {
				let face = glam::Vec2::new(light.right[3], light.up[3]).length();
				let voxels = light.voxel_color[3] + 6.0 + face;
				light_clusters::Reach { centre: Vec3::new(light.position[0], light.position[1], light.position[2]), near: if soft { voxels } else { light.color[3] + face }, far: (light.extra[0] > 0.0 || placed_far).then_some(voxels) }
			})
			.collect();
		let clusters = light_clusters::build(&reaches, camera.view(), camera.projection(width as f32 / height as f32), camera.eye, forward, camera.fov.to_radians(), render_width, render_height, far_end + camera.pull, far_start + camera.pull);
		let clusters_buffer = clusters.as_ref().map(|clusters| {
			frame.light_clusters = clusters.grid;
			frame.light_cluster_view = clusters.view;
			lease.buffer("light clusters", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&clusters.masks))
		});
		spans.mark("clusters");
		let sun = prepared.sun_direction;
		// the sun's cascades for this camera at the view's graphics quality (notes/render.md "Shadows",
		// "Graphics quality levels")
		// Camera framing can discard the floor as an outlier when most parts are parked far away. Every drawn
		// surface can receive a shadow, including those that do not cast one, and so can a beam or a trail the world lights.
		let ribbons: Vec<culling::Bounds> = lit_ribbons(scene).map(|bounds| culling::Bounds::new(bounds, Affine3A::IDENTITY)).collect();
		let receivers = prepared.draws.iter().map(|draw| draw.drawn_bounds).chain(ribbons.iter().copied());
		let sun_cascades = view_sun_cascades(&camera, width as f32 / height as f32, prepared, environment, &quality, receivers, self.gpu.device.limits().max_texture_dimension_2d);
		let shadow_start = Instant::now();
		let sun_atlas = if let Some((synced, mega_vb, mega_ib, _, _, cutout_bindless_bg)) = &gpu_driven {
			let (cached_sun, sun_plan) = if !sun_cascades.is_empty() {
				match self.plan_sun_shadows_indirect(prepared, &sun_cascades, lease, kept_frame.as_ref(), synced) {
					Ok(cached) => (Some(cached), None),
					Err(plan) => (None, Some(plan)),
				}
			} else {
				(None, None)
			};
			let cascade_mask = sun_plan.as_ref().map_or(0u32, |p| p.cascade_mask);
			let mut sun_planes = [[0.0f32; 4]; 24];
			let mut sun_spheres = [[0.0f32; 4]; 4];
			for (i, cascade) in sun_cascades.iter().take(4).enumerate() {
				if (cascade_mask & (1u32 << i)) != 0 {
					let p = indirect::frustum_planes(cascade.view_proj);
					sun_planes[i * 6..(i + 1) * 6].copy_from_slice(&p);
					sun_spheres[i] = [cascade.center.x, cascade.center.y, cascade.center.z, cascade.radius];
				}
			}
			let cull_uniforms = indirect::CullUniforms {
				view_planes: indirect::frustum_planes(view_proj),
				sun_planes,
				sun_spheres,
				sun_dir_mask: [sun.x, sun.y, sun.z, f32::from_bits(cascade_mask)],
				counts: [synced.draw_count, synced.draw_count.div_ceil(256), synced.bucket_stride, cascade_mask],
			};
			indirect_scene.encode_cull_cached(&self.gpu, &mut encoder, self.indirect_pipelines.cull(), synced, &cull_uniforms, &profile);
			cached_sun.or_else(|| sun_plan.map(|plan| self.render_sun_shadows_indirect(prepared, &sun_cascades, groups, lease, &profile, &mut encoder, &mut publish, kept_frame.as_ref(), *plan, synced, indirect_scene, mega_vb, mega_ib, cutout_bindless_bg)))
		} else {
			(!sun_cascades.is_empty()).then(|| self.render_sun_shadows(prepared, &sun_cascades, groups, lease, &profile, shadow_encoder.as_mut().expect("shadow encoder"), &mut publish, kept_frame.as_ref()))
		};
		stats.sun_shadow_ms += shadow_start.elapsed().as_secs_f64() * 1000.0;
		let shadowed = shadow_maps.is_some() || sun_atlas.is_some();
		spans.mark("sun shadows");
		spans.note(|| {
			let mut note = if gpu_driven.is_some() {
				format!("{} draws (gpu-driven), {} lights, {} shadowed at {} texels, {} cascades", prepared.draws.len(), lights.len(), shadow_lights.len(), shadow_size, sun_cascades.len())
			} else {
				format!("{} of {} draws, {} triangles in view, {} lights, {} shadowed at {} texels, {} cascades", visible_draws.len(), prepared.draws.len(), visible_draws.iter().map(|draw| (draw.indices.len() / 3) as u64).sum::<u64>(), lights.len(), shadow_lights.len(), shadow_size, sun_cascades.len())
			};
			if let Some(clip) = clip {
				let mut bits = [0; 14];
				for (bit, value) in bits.iter_mut().zip(camera.world.to_cols_array().into_iter().chain([camera.fov, camera.near])) {
					*bit = value.to_bits();
				}
				let moved = clip.last_camera.lock().replace(bits) != Some(bits);
				note.push_str(if moved { ", camera moved" } else { ", camera still" });
				note.push_str(&format!(" at {:.2} {:.2} {:.2}", camera.eye.x, camera.eye.y, camera.eye.z));
			}
			if let Some(frame) = &kept_frame {
				note.push_str(", ");
				note.push_str(&frame.summary());
			}
			note
		});
		let shadows_on = sun_atlas.is_some();
		frame.sun_direction = [sun.x, sun.y, sun.z, if shadows_on { 1.0 } else { 0.0 }];
		// A white surface facing the sun reaches Brightness (in the tone curve's input units): the
		// Lambert term albedo / π · E needs E = π · Brightness (notes/render.md "Tone curve"), times
		// its strength (environment::direct_light), tinted by ColorShift_Top (environment::sun_tint), the
		// moon too (light-night-sky shift-top)
		let sun_strength = environment::sun_tint(prepared.sun_strength, environment.color_shift_top, environment.environment_diffuse_scale);
		let sun_radiance = sun_strength * (environment.brightness * std::f32::consts::PI);
		frame.sun_color = Vec4::from((sun_radiance, 0.0)).into();
		frame.sun_untinted = Vec4::from((prepared.sun_strength * (environment.brightness * std::f32::consts::PI), crate::scene::terrain::ripples_between(scene))).into();
		let shift_bottom = linear(environment.color_shift_bottom) * prepared.sun_strength * (environment.brightness * std::f32::consts::PI);
		frame.color_shift_bottom = Vec4::from((shift_bottom * if environment.global_shadows { COLOR_SHIFT_BOTTOM_SHADOWED } else { 1.0 }, 0.0)).into();
		// Terrain Clouds dim it by their cover towards it from the camera (notes/render.md "Clouds")
		if environment.viewport.is_none() {
			let stand = camera.stand();
			frame.cloud_sun = [clouds::sun_cover(&self.cloud_cover, &self.assets, stand, sun, environment.clouds.as_ref()), stand.x, stand.z, 0.0];
		}
		frame.cloud_sun[3] = scene.time;
		// Flat ambient: AMBIENT_SCALE · colour², Ambient and OutdoorAmbient combined by a per-channel maximum in
		// the open (notes/render.md "Ambient"); a ViewportFrame's own Ambient instead
		let ambient = environment.viewport.as_ref().map_or(linear(environment.ambient) * AMBIENT_SCALE, environment::viewport_ambient);
		let outdoor = linear(environment.outdoor_ambient) * AMBIENT_SCALE;
		// Without GlobalShadows nothing tells the open from the roofed, and one light lights both
		// (https://create.roblox.com/docs/reference/engine/classes/Lighting#OutdoorAmbient). Studio shows it as
		// OutdoorAmbient raised to Ambient, not as Ambient alone (studio-public-api 3d-light/fog/2026-12-16-115907-1d33a3:
		// Ambient 70, OutdoorAmbient 128). A ViewportFrame keeps its own Ambient.
		let (ambient, outdoor) = if environment.global_shadows || environment.viewport.is_some() { (ambient, outdoor) } else { (ambient.max(outdoor), ambient.max(outdoor)) };
		frame.ambient = ambient.extend(0.0).into();
		frame.outdoor_ambient = Vec4::from((outdoor, environment.ambient_occlusion_share())).into();
		// the sky light: Roblox lights with the sky 4.6 % brighter than it shows it (white skies light a white floor and box with
		// 1.034 of the sky's own light through the open grid's 252 of 255, and the default sky fits the same share: studio-automation
		// ro-sky-1224/takeE, takeF, takeA)
		for (index, light) in prepared.environment.cube.iter().enumerate() {
			let light = *light * SKY_LIGHT_SCALE;
			frame.sky_cube[index] = [light.x, light.y, light.z, 0.0];
		}
		// the time of day dims the sky: a mirror shows it dimmer than it is drawn (environment::CubeImage::mirrored)
		if environment::sky_tint(environment.clock_time, environment.environment_diffuse_scale).is_some() {
			frame.sky_specular_colour[3] = 1.0;
		}
		// a ViewportFrame's Sky reflects at its share of the light too, but for the image Reflectance mirrors (crate::scene::environment::VIEWPORT_SKY)
		if environment.viewport.as_ref().is_some_and(|viewport| viewport.sky.is_some()) {
			for channel in &mut frame.sky_specular_colour[..3] {
				*channel *= crate::scene::environment::VIEWPORT_SKY;
			}
		}
		frame.environment = [
			environment.environment_diffuse_scale,
			environment.environment_specular_scale,
			2f32.powf(environment.exposure_compensation.clamp(-5.0, 5.0)),
			(prepared.environment.specular_levels - 1) as f32,
		];
		let light = prepared.light();
		(frame.light_box_low, frame.light_box_high) = light_box::uniform(light.and_then(|light| light.light_box), light.is_some_and(|light| light.sun_apart), camera.stand());
		if let Some((_, origin, size, sun)) = light.and_then(|light| light.grid.as_ref()) {
			// (2: the grid carries the sun's light along its direction, which stops the sun past the view's
			// shadow maps: lightgrid::grid_sun)
			frame.light_grid = [origin.x, origin.y, origin.z, if sun.is_some() && *sun == lightgrid::grid_sun(scene) { 2.0 } else { 1.0 }];
			frame.light_grid_scale = [1.0 / size.x, 1.0 / size.y, 1.0 / size.z, LIGHT_GRID_OPEN];
		} else {
			frame.light_grid_scale = [0.0, 0.0, 0.0, if environment.global_shadows { LIGHT_GRID_OPEN } else { 1.0 }];
		}
		let reach = sun_reach(&quality, environment).unwrap_or(crate::quality::SunReach { full: 0.0, gone: 0.0 });
		if let Some((_, places)) = &sun_atlas {
			for (cascade, place) in sun_cascades.iter().zip(places) {
				frame.shadow_cascades[cascade.index] = cascade.lookup.to_cols_array_2d();
				frame.shadow_spheres[cascade.index] = [cascade.center.x, cascade.center.y, cascade.center.z, cascade.holds];
				// (the atlas column of the square's texel x: x plus the place's column less its first)
				frame.shadow_regions[cascade.index] = [place.column as f32 - place.low[0] as f32, cascade.texels as f32, SUN_DEPTH_AHEAD, cascade.span()];
				frame.shadow_rects[cascade.index] = [place.low[0] as f32, place.low[1] as f32, place.high[0] as f32, place.high[1] as f32];
				frame.shadow_axes[cascade.index] = cascade.towards.extend(0.0).to_array();
			}
		}
		// the shadow maps reach to `gone` from the camera, fading into the light grid's voxel sun from `full`
		// (mesh.wgsl sun_shade; both 0 at a level without the maps: the voxels everywhere)
		frame.shadow = [reach.full, SUN_WARP, reach.gone, tuned_sun_shadows().1];
		// Lighting's fog, also at the default FogEnd of 100000 (atmosphere-explore: black tiles 1024-4096
		// studs away read 6.6 / 13 / 25 of 255 without an Atmosphere); its colour shows like a sky texel
		// (fog_light). The sky is not fogged. A ViewportFrame has the default fog, whatever Lighting's, in a light of its own.
		let fog = if environment.viewport.is_some() { Vec3::splat(environment::VIEWPORT_FOG) } else { fog_light(environment.fog_color) };
		// (r-object's scene target holds √light before the exposure. No client draws a transparent background or a supersampled picture, and
		// linear_scale asks for the light itself: all without. A ViewportFrame's picture has steps and a noise of its own)
		let steps = self.scene_steps && supersample == 1 && request.linear_scale.is_none();
		let step = match request.background {
			Background::Sky | Background::Color(_) | Background::Light(_) if steps && !framed => SCENE_STEP / frame.environment[2].max(1e-6).sqrt(),
			Background::Frame { .. } if steps && framed => {
				frame.counts[3] |= 1 << 6;
				environment::VIEWPORT_NOISE
			}
			_ => 0.0,
		};
		frame.fog_color = [fog.x, fog.y, fog.z, step];
		frame.fog = [environment.fog_start, environment.fog_end.min(FOG_END_LIMIT), 1.0, camera.pull];
		// an Atmosphere with Density replaces the fog; one of Density 0 leaves it (fog: FogEnd 100 with an
		// Atmosphere of Density 0 fogs as without one, with Density 0.5 not at all)
		if let Some(atmosphere) = environment.drawn_atmosphere().filter(|atmosphere| atmosphere.density > 0.0) {
			frame.fog[2] = 0.0;
			let top = ATMOSPHERE_TOP_LEVEL.min(frame.environment[3]);
			frame.atmosphere = [ATMOSPHERE_EXTINCTION * atmosphere.density.max(0.0).powi(4), top, top * atmosphere.offset.clamp(0.0, 1.0).powf(ATMOSPHERE_OFFSET_POWER), ATMOSPHERE_LEVEL_POWER];
			if let Some(light) = prepared.environment.haze {
				frame.haze_light = light.map(|face| face.extend(0.0).to_array());
				frame.haze_shape = [0.0, 0.0, 0.0, 1.0];
			}
			frame.haze_shape[0] = environment.atmosphere_start();
		}

		// the effects this view shows (the particles' notes kept for where they were made before)
		spans.mark("uniforms");
		let mut particle_missing = Vec::new();
		let aspect = width as f32 / height as f32;
		let mut particle_view = self.particle_geometry_fast(scene, &prepared.particles, indirect_scene, &camera, aspect, quality.particle_budget, &mut particle_missing, lease);
		spans.mark("particles");
		let mut beam_view = self.beam_geometry_fast(scene, indirect_scene, &camera, aspect, request.quality);
		spans.mark("beams");
		let trail_view = self.trail_geometry(scene, &camera, aspect, request.quality, lease);
		spans.mark("trails");

		let (gated_effects, hidden_emitters, hidden_beams) = {
			let mut combined: Vec<(usize, (Vec3, Vec3))> = Vec::new();
			let mut em_draw_indices: Vec<usize> = Vec::new();
			let emitter_count = {
				for (di, draw) in particle_view.draws.iter().enumerate() {
					if scene.particles[draw.emitter].z_offset > 0.0
						&& let Some(summary) = prepared.particles.summary(draw.emitter)
					{
						// (where it stands before its ZOffset; a Speed that isn't finite gives no box to test, and the emitter shows)
						let (low, high) = (draw.center + summary.reach.0, draw.center + summary.reach.1);
						if low.is_finite() && high.is_finite() {
							combined.push((draw.emitter, (low, high)));
							em_draw_indices.push(di);
						}
					}
				}
				combined.len()
			};
			let mut bm_draw_indices: Vec<usize> = Vec::new();
			for (di, draw) in beam_view.draws.iter().enumerate() {
				if scene.beams[draw.beam].z_offset > 0.0 {
					combined.push((draw.beam, beams::bounds(&scene.beams[draw.beam])));
					bm_draw_indices.push(di);
				}
			}
			if combined.is_empty() {
				(None, Vec::new(), Vec::new())
			} else if let (Some((_, mega_vb, mega_ib, cube_slice, _, _)), true) = (&gpu_driven, indirect::gpu_occlude_enabled()) {
				if let Some(synced_occs) = indirect_scene.sync_occluders(&self.gpu, scene, prepared, &self.megabuffer, *cube_slice) {
					let effect_boxes: Vec<indirect::EffectBox> = combined
						.iter()
						.map(|&(_, (mn, mx))| indirect::EffectBox { box_min: [mn.x, mn.y, mn.z, 0.0], box_max: [mx.x, mx.y, mx.z, 0.0] })
						.collect();
					let farthest = combined
						.iter()
						.map(|&(_, (mn, mx))| {
							let mut best = 0.0f32;
							for c in 0..8 {
								let p = Vec3::new(if c & 1 == 0 { mn.x } else { mx.x }, if c & 2 == 0 { mn.y } else { mx.y }, if c & 4 == 0 { mn.z } else { mx.z });
								best = best.max((p - camera.eye).dot(forward));
							}
							best
						})
						.fold(0.0f32, f32::max);

					// Build indirect draw gates + pixel-snapped NDC cap quads (exact scissor match) for z_offset > 0 effects.
					let (rw, rh) = (render_width as f32, render_height as f32);
					let mut gates: Vec<indirect::EffectGateIn> = Vec::with_capacity(combined.len());
					let mut cap_verts: Vec<[f32; 2]> = Vec::new();
					let mut cap_count = 0u32;
					let mut push_cap = |area: [f32; 4]| -> Option<u32> {
						let x0 = ((area[0] * 0.5 + 0.5) * rw).floor().clamp(0.0, rw);
						let x1 = ((area[2] * 0.5 + 0.5) * rw).ceil().clamp(0.0, rw);
						let y0 = ((0.5 - area[3] * 0.5) * rh).floor().clamp(0.0, rh);
						let y1 = ((0.5 - area[1] * 0.5) * rh).ceil().clamp(0.0, rh);
						if x1 <= x0 || y1 <= y0 {
							return None;
						}
						let slot = cap_count;
						cap_count += 1;
						let nx0 = (x0 / rw) * 2.0 - 1.0;
						let nx1 = (x1 / rw) * 2.0 - 1.0;
						let ny1 = 1.0 - (y0 / rh) * 2.0;
						let ny0 = 1.0 - (y1 / rh) * 2.0;
						cap_verts.extend_from_slice(&[[nx0, ny0], [nx1, ny0], [nx1, ny1], [nx0, ny0], [nx1, ny1], [nx0, ny1]]);
						Some(slot)
					};
					for (occ_pos, &di) in em_draw_indices.iter().enumerate() {
						let draw = &mut particle_view.draws[di];
						let gate_slot = gates.len() as u32;
						let cap_slot = if draw.adds && !scene.particles[draw.emitter].linear { push_cap(draw.screen) } else { None };
						let (first_or_base, count, occ_slot_flags) = if draw.indexed {
							(draw.base_vertex as u32, draw.index_count, (occ_pos as u32) | indirect::GATE_INDEXED_FLAG)
						} else if draw.layers.is_some() {
							// counted from the emitter's first vertex, as its buffers are bound (particles::draw_particles)
							(0, draw.vertices.end - draw.vertices.start, occ_pos as u32)
						} else {
							(draw.vertices.start, draw.vertices.end - draw.vertices.start, occ_pos as u32)
						};
						gates.push(indirect::EffectGateIn {
							first_or_base,
							count,
							occ_slot_flags,
							cap_slot: cap_slot.unwrap_or(u32::MAX),
						});
						draw.indirect_slot = Some(gate_slot);
						draw.cap_slot = cap_slot;
					}
					for (idx, &di) in bm_draw_indices.iter().enumerate() {
						let occ_pos = emitter_count + idx;
						let draw = &mut beam_view.draws[di];
						let gate_slot = gates.len() as u32;
						let cap_slot = if draw.adds { push_cap(draw.screen) } else { None };
						let (first_or_base, count, occ_slot_flags) = if draw.indexed {
							(draw.base_vertex as u32, draw.index_count, (occ_pos as u32) | indirect::GATE_INDEXED_FLAG)
						} else {
							(draw.vertices.start, draw.vertices.end - draw.vertices.start, occ_pos as u32)
						};
						gates.push(indirect::EffectGateIn {
							first_or_base,
							count,
							occ_slot_flags,
							cap_slot: cap_slot.unwrap_or(u32::MAX),
						});
						draw.indirect_slot = Some(gate_slot);
						draw.cap_slot = cap_slot;
					}

					let (_, gated) = indirect_scene.encode_effect_occlusion_and_gate_cached(
						&self.gpu,
						&mut encoder,
						self.indirect_pipelines.occlude(),
						mega_vb,
						mega_ib,
						&synced_occs,
						&camera,
						aspect,
						&effect_boxes,
						farthest,
						&gates,
						&cap_verts,
						cap_count,
						&profile,
					);
					(gated, Vec::new(), Vec::new())
				} else {
					(None, Vec::new(), Vec::new())
				}
			} else {
				let tagged: Vec<(usize, (Vec3, Vec3))> = combined.iter().enumerate().map(|(pos, &(_, bounds))| (pos, bounds)).collect();
				let hidden = hidden_effects(scene, &tagged, &camera, aspect, |parts| self.load_cost_meshes(parts), clip.map(|clip| &clip.occluders), &spans);
				let mut hidden_emitters = Vec::new();
				let mut hidden_beams = Vec::new();
				for pos in hidden {
					if pos < emitter_count {
						hidden_emitters.push(combined[pos].0);
					} else {
						hidden_beams.push(combined[pos].0);
					}
				}
				(None, hidden_emitters, hidden_beams)
			}
		};
		spans.mark("hidden");
		// after them the lights out of the view that its particles take some from: only those read them, by the voxels
		let reached = lights.len();
		lights.extend(particles::lights_aside(&particle_view.pictures, &prepared.lights, &places, camera.stand(), camera.view_projection(aspect)));
		frame.counts[1] = lights.len() as u32;
		let lights_buffer = (!lights.is_empty()).then(|| lease.buffer("lights", wgpu::BufferUsages::STORAGE, bytemuck::cast_slice(&lights)));
		// the lights' voxels where those with LightInfluence read them, baked once (voxel_field), as far
		// from the camera as they take any (VOXEL_LIGHT_REACH)
		let lit = voxel_field::union(voxel_field::union(particle_view.lit, beam_view.lit), trail_view.lit).map(|(low, high)| {
			let reach = Vec3::splat(voxel_field::LIGHT_REACH + voxel_field::PARTICLE_READ);
			(low.max(camera.stand() - reach), high.min(camera.stand() + reach))
		});
		// and where surfaces read them: every one when none takes its local lights per pixel, else those past the level's
		// reach (6 studs out along their normal, short of the far surfaces' distance: mesh.wgsl `local_lights`), as far out as
		// one field holds them (voxel_field::view_extent)
		let surfaces_read = soft || far_start < LOCAL_LIGHT_FAR_START;
		let surfaces_lit = (surfaces_read && reached > 0).then(|| {
			let reads = |&(centre, radius): &(Vec3, f32)| soft || camera.distance(centre) + radius >= far_start;
			if gpu_driven.is_some() {
				voxel_field::surfaces(prepared.draws.iter().filter(|draw| draw.in_frustum(&frustum)).map(|draw| draw.bound).filter(reads), camera.stand())
			} else {
				voxel_field::surfaces(visible_draws.iter().map(|draw| draw.bound).filter(reads), camera.stand())
			}
		}).flatten();
		let extent_of = |lights: &[LightData]| voxel_field::view_extent(lit, surfaces_lit, |depth| {
			// grown by the read's offset: a surface at its edge reads 6 studs out of it
			let (low, high) = voxel_field::frustum_box(&camera, aspect, depth);
			(low - voxel_field::SURFACE_READ, high + voxel_field::SURFACE_READ)
		}, || lights.iter().map(LightData::voxel_reach));
		let extent = extent_of(&lights[..reached]);
		// (the ones out of the view grow the field, but take nothing in it from the view's own)
		let extent = if lights.len() > reached { voxel_field::grown(extent, extent_of(&lights)) } else { extent };
		let baked = extent.zip(lights_buffer.as_ref()).map(|(extent, lights_buffer)| {
			let baker = self.voxel_field.get_or_init(|| {
				let _making = pipelines::making(&self.gpu.pipelines_made, &"voxel field");
				voxel_field::Baker::new(device, self.gpu.pipeline_cache.as_ref())
			});
			frame.voxel_field = [extent.origin.x as f32, extent.origin.y as f32, extent.origin.z as f32, 1.0];
			frame.voxel_field_size = [extent.size.x as f32, extent.size.y as f32, extent.size.z as f32, 0.0];
			// where surfaces read them, a shadowed Point- or SpotLight's voxels keep what the parts round it let past
			// (voxel_field::visibility: the local lights' shadows there, in their time); a SurfaceLight's keep all of it. Recorded
			// behind blocks, walls, a ball and a plate: 1,924 of 1,935 voxels are on the step the light has with nothing in its way,
			// the others one off; shade like a PointLight's would take up to 28 steps there
			let shadowed = |light: &LightData| light.shadow[1] > 0.0 && light.position[3] < 1.5;
			let seen = (surfaces_read && lights.iter().any(shadowed)).then(|| {
				let start = Instant::now();
				let fillers = prepared.casters().local_fillers.get_or_init(|| lightgrid::LocalFillers::new(scene));
				let seen = voxel_field::visibility(fillers, lights.iter().map(|light| shadowed(light).then(|| (Vec3::new(light.position[0], light.position[1], light.position[2]), light.color[3]))));
				stats.light_shadow_ms += start.elapsed().as_secs_f64() * 1000.0;
				seen
			});
			baker.bake(&mut encoder, lease, lights_buffer, lights.len() as u32, seen.flatten().as_ref(), environment.soft_lighting(), extent, &profile)
		});
		spans.mark("voxels");
		let light_bindings = LightBindings {
			lights: lights_buffer.as_ref().unwrap_or(&prepared.no_lights),
			point_moments: shadow_maps.as_ref().unwrap_or(&self.defaults.empty_point_moments),
			shadow_matrices: shadow_matrices_buffer.as_ref().unwrap_or(&self.defaults.no_light_matrices),
			voxel_field: baked.as_ref().unwrap_or(&self.defaults.no_voxel_field),
			clusters: clusters_buffer.as_ref().unwrap_or(&self.defaults.no_light_clusters),
		};

		// post effects: DepthOfField and Blur on the scene's radiance (the bloom reads it between the two),
		// SunRays added to the radiance (over the sky only: not on flat or transparent backgrounds); a
		// graphics quality level below 16 draws no DepthOfField and no SunRays, Blur at every level
		let depth_of_field = post::depth_of_field(&environment.effects).filter(|_| quality.sun_rays_depth_of_field);
		// a window's world reads its opaque share from the depth after the opaque parts
		let opaque_share = request.opaque_share && request.texture && supersample == 1;
		let mirror_reach = if framed || (quality.water_mirror as u32) as f32 <= camera.near { 0.0 } else { (quality.water_mirror as u32) as f32 };
		let mirror_plan = plan_water_mirror(
			prepared,
			&visible_draws,
			gpu_driven.as_ref().map(|(synced, ..)| synced),
			&camera,
			view_proj,
			&frustum,
			render_width,
			render_height,
			mirror_reach,
			depth_of_field.is_some(),
			opaque_share,
		);
		if !mirror_plan.active {
			frame.counts[3] &= 0xFFFF;
		}
		if let Some(y_cutoff) = mirror_plan.y_cutoff {
			frame.water_mirror = [y_cutoff, 0.0, 0.0, 1.0];
		}
		let demote_water_mirrors = mirror_plan.demote_water_mirrors;

		let frame_buffer = indirect_scene.write_frame_uniform(&self.gpu, bytemuck::bytes_of(&frame));
		let shadow_view = sun_atlas.as_ref().map(|(atlas, _)| atlas).unwrap_or(&self.defaults.empty_moments);
		let blur = post::blur(&environment.effects, (width, height), quality.level);
		let sun_rays = post::sun_rays(&environment.effects).filter(|_| request.background == Background::Sky && quality.sun_rays_depth_of_field).and_then(|rays| {
			let sun = environment::sun_direction(environment.clock_time, environment.geographic_latitude);
			post::sun_rays_uniform(rays, sun, view_proj, camera.ray_unprojection(width as f32 / height as f32), height, supersample)
		});
		// ForceField's contact glow, soft particles, Glass's refraction, the depth of field and the sun
		// rays read the opaque parts' depth, drawn first (single-sampled): not for particles all off
		// the view
		let (has_forcefield_or_glass, has_ao_surface, has_glass) = if let Some((synced, ..)) = &gpu_driven {
			let glass = synced.side.glass_draws.iter().any(|&i| {
				let draw = &prepared.draws[i as usize];
				!(demote_water_mirrors && draw.water_mirrors) && draw.in_frustum(&frustum)
			});
			let ff = glass || synced.side.forcefield_draws.iter().any(|&i| prepared.draws[i as usize].in_frustum(&frustum));
			(ff, synced.side.has_opaque_or_coverage, glass)
		} else {
			let glass = visible_draws.iter().copied().any(|draw| draw.glass && !(demote_water_mirrors && draw.water_mirrors));
			let ff = glass || visible_draws.iter().copied().any(|draw| draw.forcefield);
			let ao = visible_draws.iter().copied().any(|draw| (!draw.transparent || (samples > 1 && draw.write_depth)) && !draw.decal);
			(ff, ao, glass)
		};
		let scene_depth_on = has_forcefield_or_glass || !particle_view.draws.is_empty() || depth_of_field.is_some() || sun_rays.is_some();
		// the ambient occlusion, when the flat ambient or the sky's diffuse light shows (not in a
		// ViewportFrame; from graphics quality level 20)
		// (LightingStyle Soft's occlusion acts on every light, so it is drawn whatever lights the scene)
		let ambient_lit = (environment.soft_lighting() || environment.ambient.max_element() > 0.0 || environment.outdoor_ambient.max_element() > 0.0 || environment.environment_diffuse_scale > 0.0) && environment.ambient_occlusion_share() > 0.0 && ambient_occlusion_enabled() && quality.ambient_occlusion && environment.viewport.is_none();
		let ao_on = ambient_lit && has_ao_surface;
		let scene_depth = scene_depth_on.then(|| {
			lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some("scene depth"),
				size: wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: DEPTH_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
		});
		// the depth the depth of field blurs by, where a pixel has more than one sample, and the one its near blur goes by
		// (field_depth.wgsl)
		let [field_depth, field_near_depth] = [depth_of_field.is_some(), depth_of_field.is_some_and(post::has_near_layer)].map(|wanted| {
			(wanted && samples > 1).then(|| lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some("field depth"),
				size: wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: DEPTH_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			}))
		});
		let ao_targets = ao_on.then(|| ao::AoTargets::new(lease, render_width, render_height, ao_history, self.ao_keeps.load(std::sync::atomic::Ordering::Relaxed), self.mobile_fast, scene.live || clip.is_some_and(|clip| clip.one_frame_shade)));
		let occlusion = ao_targets.as_ref().map(|targets| &targets.occlusion).unwrap_or(&self.defaults.white.view);
		// LightingStyle Soft's occlusion lies on the opaque picture once it is whole, by the light of a copy from before it
		// (soft_shade.wgsl). Not in an Atmosphere, where each surface takes its own under the haze: no recording shows the two together
		let shades_picture = ao_on && environment.soft_lighting() && frame.atmosphere[3] == 0.0;
		// Glass shows the opaque scene through it, bent (mesh.wgsl `fs_glass`): a copy of it, taken before
		// the transparent parts
		let scene_copy = (has_glass || shades_picture).then(|| {
			lease.scratch(&wgpu::TextureDescriptor {
				label: Some("opaque scene"),
				size: wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: HDR_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
				view_formats: &[],
			})
		});
		let scene_copy_view = scene_copy.as_ref().map(|texture| texture.create_view(&Default::default()));
		let glass_copy_view = scene_copy_view.as_ref().filter(|_| has_glass);
		let water_depth_layout = water_depth_grid_layout(render_width, render_height);
		let water_depth_grid = (mirror_plan.active && scene_depth.is_some()).then(|| {
			lease.empty_buffer("water depth grid", wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, water_depth_layout.2)
		});
		let frame_group = self.frame_bind_group(
			prepared,
			&frame_buffer,
			&light_bindings,
			FrameViews {
				shadow: shadow_view,
				scene_depth: scene_depth.as_ref().unwrap_or(&self.defaults.empty_shadow),
				occlusion,
				scene_color: glass_copy_view.unwrap_or(&self.defaults.black.view),
				water_depth: water_depth_grid.as_ref().unwrap_or(&self.defaults.no_water_depth),
			},
		);
		// the opaque parts' pass resolves into the copy, so it binds the frame without it, and without the occlusion that comes after
		let opaque_occlusion = if shades_picture { &self.defaults.white.view } else { occlusion };
		let opaque_group = scene_copy_view.as_ref().map(|_| {
			self.frame_bind_group(
				prepared,
				&frame_buffer,
				&light_bindings,
				FrameViews {
					shadow: shadow_view,
					scene_depth: scene_depth.as_ref().unwrap_or(&self.defaults.empty_shadow),
					occlusion: opaque_occlusion,
					scene_color: &self.defaults.black.view,
					water_depth: &self.defaults.no_water_depth,
				},
			)
		});
		// the depth pass binds the frame without the texture it draws into
		let depth_group = scene_depth.as_ref().map(|_| self.frame_bind_group(prepared, &frame_buffer, &light_bindings, FrameViews { shadow: shadow_view, ..self.plain_frame_views() }));
		// (with the group of the depth pass, which reads nothing the view has yet to draw)
		self.draw_light_pictures(&mut encoder, &mut particle_view, depth_group.as_ref().unwrap_or(&frame_group), lease, &profile);

		spans.mark("frame groups");
		let flat = request.flat_background();
		let (sky_on, background) = match request.background {
			Background::Sky => (1.0, [0.0, 0.0, 0.0, 1.0]),
			Background::Transparent => (0.0, [0.0, 0.0, 0.0, 0.0]),
			Background::Frame { color, alpha, .. } => {
				let color = linear(Vec3::from(color));
				(0.0, [color.x, color.y, color.z, alpha.clamp(0.0, 1.0)])
			}
			// (light behind the scene, its alpha what hides it: the resolve shows the colour itself where nothing does)
			Background::Color(color) | Background::Light(color) => {
				let light = linear(Vec3::from(color));
				(0.0, [light.x, light.y, light.z, if flat.is_some() { 0.0 } else { 1.0 }])
			}
		};
		let bodies = self.celestial_bodies(environment, &mut stats.missing);
		let mut sky_uniform = SkyUniform::zeroed();
		sky_uniform.params = [1.0, sky_on, if flat.is_some() || matches!(request.background, Background::Frame { .. }) { 1.0 } else { 0.0 }, 0.0];
		sky_uniform.background = background;
		sky_uniform.sun = bodies.sun;
		sky_uniform.moon = bodies.moon;
		sky_uniform.bodies = bodies.weights;
		sky_uniform.rays = camera.ray_unprojection(render_width as f32 / render_height as f32).to_cols_array_2d();
		sky_uniform.stars = star_uniform(environment, supersample);
		let see_through = |texture: &Option<Arc<GpuTexture>>, bit: u32| u32::from(texture.as_ref().is_some_and(|texture| texture.has_alpha)) << bit;
		sky_uniform.params[3] = (prepared.environment.images.as_ref().map_or(0, |images| images.see_through) | see_through(&bodies.sun_texture, 6) | see_through(&bodies.moon_texture, 7)) as f32;
		sky_uniform.images[1] = samples as f32;
		if let Some(images) = &prepared.environment.images {
			sky_uniform.images = [1.0, samples as f32, SKY_RADIANCE, 0.0];
			sky_uniform.rotation = [images.rotation.x_axis, images.rotation.y_axis, images.rotation.z_axis].map(|column| column.extend(0.0).to_array());
			if let Some((above, below)) = images.tint {
				sky_uniform.tint_above = above.extend(1.0).to_array();
				sky_uniform.tint_below = below.extend(1.0).to_array();
			}
			if let Some(atmosphere) = images.atmosphere {
				sky_uniform.haze = atmosphere.haze;
				sky_uniform.haze_color = atmosphere.color;
				sky_uniform.haze_light = atmosphere.light;
				sky_uniform.glare = atmosphere.glare;
				sky_uniform.decay = atmosphere.decay;
				sky_uniform.glare_sun = atmosphere.sun;
			}
		}
		let volume = match environment.clouds.filter(|_| sky_on > 0.5) {
			// (without room for them now, made by a later frame)
			Some(_) => match self.clouds.get().map_or_else(|| self.gpu.upload_room(clouds::VOLUME_BYTES), |_| Ok(())) {
				Ok(()) => self.clouds.get_or_init(|| clouds::load(&self.gpu, &self.assets)).as_ref().map_err(String::clone),
				Err(error) => Err(error.to_string()),
			}
			.map_err(|error| stats.missing.push(format!("Terrain Clouds: {error}")))
			.ok(),
			None => None,
		};
		let (buffer_width, buffer_height) = clouds::buffer_size(render_width, render_height, supersample);
		if volume.is_some() {
			// an Atmosphere fades them by its Density whatever its Haze, over a skybox drawn from its images
			let atmosphere = environment.drawn_atmosphere().filter(|_| prepared.environment.images.is_some());
			sky_uniform.clouds = clouds::sky_uniform(environment.clouds.as_ref(), atmosphere.as_ref(), environment::sun_raise(environment.clock_time).recip(), [width, height]);
		}
		let drawn_clouds = volume.is_some();
		let (volume, detail) = volume.map(|volumes| (&volumes.shape, &volumes.detail)).unwrap_or((&self.defaults.no_clouds, &self.defaults.no_clouds));
		let sky_buffer = lease.buffer("sky params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&sky_uniform));
		let body_view = |texture: &Option<Arc<GpuTexture>>| texture.as_ref().map(|texture| texture.view()).unwrap_or_else(|| self.defaults.black.view.clone());
		let (sun_view, moon_view) = (body_view(&bodies.sun_texture), body_view(&bodies.moon_texture));
		// the sky's bind group with `cloud_buffer` (binding 10) the clouds' buffer it reads
		let sky_group_with = |cloud_buffer: &wgpu::TextureView| {
			device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("sky"),
				layout: &self.pipelines.sky_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&prepared.environment.sky) },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
					wgpu::BindGroupEntry { binding: 3, resource: sky_buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&sun_view) },
					wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&moon_view) },
					wgpu::BindGroupEntry {
						binding: 6,
						resource: wgpu::BindingResource::TextureView(prepared.environment.images.as_ref().map(|images| &images.view).unwrap_or(&self.defaults.no_sky_images)),
					},
					wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(volume) },
					wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&self.defaults.cloud_sampler) },
					wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(detail) },
					wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(cloud_buffer) },
				],
			})
		};
		// Terrain Clouds: marched into a buffer at a reduced size, blurred there, and read by the sky pass
		// through a second blur (render::clouds::buffer_size, notes/render.md "Clouds")
		let cloud_view = if drawn_clouds {
			let (width, height) = (buffer_width, buffer_height);
			let buffer = |label: &str| {
				lease.scratch_view(&wgpu::TextureDescriptor {
					label: Some(label),
					size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
					mip_level_count: 1,
					sample_count: 1,
					dimension: wgpu::TextureDimension::D2,
					format: HDR_FORMAT,
					usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
					view_formats: &[],
				})
			};
			let (marched, blurred) = (buffer("clouds"), buffer("clouds blurred"));
			let [march, blur] = self.pipelines.clouds(device);
			for (pipeline, input, output, name) in [(march, &self.defaults.black.view, &marched, "clouds"), (blur, &marched, &blurred, "clouds blur")] {
				let group = sky_group_with(input);
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some(name),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment {
						view: output,
						depth_slice: None,
						resolve_target: None,
						ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
					})],
					depth_stencil_attachment: None,
					timestamp_writes: None,
					occlusion_query_set: None,
				});
				let time = profile.start(&mut pass, name);
				pass.set_pipeline(pipeline);
				pass.set_bind_group(0, &group, &[]);
				pass.draw(0..3, 0..1);
				profile.end(&mut pass, time);
			}
			blurred
		} else {
			self.defaults.black.view.clone()
		};
		let sky_group = sky_group_with(&cloud_view);

		// the occlusion first, its targets then the main pass's (same kinds: ao::AoTargets::release), the
		// frame's memory going round instead of doubling (a 1080p view's AO took 4-sample colour and depth
		// as big as the main pass's, 95 MB beside them)
		spans.mark("sky");
		let bloom = bloom::bloom_parameters(environment, &quality, width, height);
		let bloom_count = bloom.level_count();
		let bloom_on = request.bloom && request.linear_scale.is_none() && bloom_count > 0 && environment.viewport.is_none();
		let (mut correction, tint) = color_correction(environment);
		// calibration: the exposed radiance as it is, scaled, without the tone curve
		let (exposure, tonemapper) = match request.linear_scale {
			Some(scale) => {
				correction[3] = 0.0;
				(frame.environment[2] * scale, 0.0)
			}
			// a ViewportFrame shows its radiance as it is, clipped (notes/render.md "ViewportFrames")
			None if environment.viewport.is_some() => (frame.environment[2], 0.0),
			None => (frame.environment[2], tone_curve(environment)),
		};
		// (the bloom's weight and texel once its levels are set up)
		let mut resolve_uniform = ResolveUniform {
			params: [exposure, tonemapper, supersample as f32, match request.background {
				Background::Transparent => 1.0,
				Background::Frame { .. } => 2.0,
				_ if flat.is_some() => 3.0,
				_ => 0.0,
			}],
			correction,
			tint,
			bloom: [1.0, 1.0 / width as f32, if bloom_on { 1.0 } else { 0.0 }, 1.0 / height as f32],
			rays: [if sun_rays.is_some() && scene_depth.is_some() { 1.0 } else { 0.0 }, if nan_check() { 1.0 } else { 0.0 }, 0.0, 0.0],
			background: flat.map_or([0.0; 4], |[r, g, b]| [r, g, b, 1.0]),
		};
		// Studio lays Highlights over what a colour correction gives before that is cut to 0-1 (recorded_highlight_uncut_tests): a view
		// with both keeps what the cut takes off, and has its Highlights laid over the sum on the GPU
		let highlights_uncut = resolve_uniform.correction[3] > 0.5 && resolve_uniform.params[3] != 2.0 && prepared.highlights.is_some();
		let lean = LeanView {
			opaque: self.mobile_fast && lean_opaque_view(&frame, visible_draws.iter().filter(|draw| draw.simple_opaque && !draw.transparent && !draw.decal).map(|draw| draw.bound)),
			sky: self.mobile_fast && sky_uniform.stars[0] < 0.5 && !drawn_clouds && sky_uniform.haze[3] < 0.5,
			bloom_extract: self.mobile_fast && supersample == 1,
			resolve: resolve_uniform.pipeline(self.mobile_fast) == Key::ResolveOpaque,
		};
		let resolve_key = if lean.resolve {
			Key::ResolveOpaque
		} else if highlights_uncut {
			Key::ResolvePast
		} else {
			Key::Resolve
		};
		// the pipelines the passes from here on draw with, made side by side where this view is the first
		// the device draws with them (Pipelines::ensure): the occlusion's, the opaque parts' depth's, the main
		// pass's for the parts in view, the bloom's and the resolve. The rest (the effects', a window's opaque
		// share, decals that blend) are made as their draws come
		{
			let wanted_for = |families: &DrawFamilies| {
				let mut families = *families;
				if demote_water_mirrors {
					for side in 0..2 {
						if families.water[side] {
							families.water_opaque[side] = true;
							families.water[side] = false;
						}
					}
				}
				let mut wanted = Vec::new();
				families.keys(samples, scene_depth.is_some(), lean.opaque, &mut wanted);
				wanted.extend([if lean.sky { Key::SkySimple(samples) } else { Key::Sky(samples) }, resolve_key]);
				if bloom_on {
					wanted.push(if lean.bloom_extract { Key::BloomExtractFast } else { Key::BloomExtract });
					match (bloom.low, bloom_count > 1) {
						(false, false) => wanted.push(Key::BloomDown),
						(false, true) => wanted.extend([Key::BloomDown, Key::BloomUp]),
						(true, false) => wanted.extend([Key::BloomLowRead, Key::BloomLowUp]),
						(true, true) => wanted.extend([Key::BloomLowRead, Key::BloomLowDown, Key::BloomLowUp]),
					}
				}
				if flat.is_some() {
					wanted.push(Key::BackgroundShare);
				}
				if let Some(targets) = &ao_targets {
					targets.wanted(&mut wanted, families.occluding, families.covered);
				}
				if shades_picture {
					wanted.push(Key::SoftShade(samples));
				}
				wanted.extend([(&field_depth, false), (&field_near_depth, true)].into_iter().filter_map(|(target, nearest)| target.as_ref().map(|_| Key::FieldDepth(nearest))));
				wanted
			};
			// once the device has made every pipeline the scene's parts can draw with (all its parts' kinds, kept
			// with its preparation: a scene's later views, a warm service's every view), this view's own parts are
			// not gone through for theirs: what is in view draws with some of those
			if !self.pipelines.all_made(&wanted_for(prepared.families(coverage))) {
				if gpu_driven.is_some() {
					self.pipelines.ensure(&wanted_for(prepared.families(coverage)));
				} else {
					self.pipelines.ensure(&wanted_for(&DrawFamilies::of(visible_draws.iter().copied(), coverage)));
				}
			}
		}
		if let Some(targets) = &ao_targets {
			let ao_frame_group = opaque_group.as_ref().unwrap_or(&frame_group);
			if let Some((synced, mega_vb, mega_ib, _, _, cutout_bindless_bg)) = &gpu_driven {
				let fb_opaque = synced.side.fallback_opaque.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.occludes && draw.in_frustum(&frustum)).map(|draw| (&draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, draw.double_sided));
				let fb_cov = synced.side.fallback_coverage.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.in_frustum(&frustum)).map(|draw| (&draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, draw.double_sided, groups.of(&draw.material)));
				targets.encode_indirect(lease, &mut encoder, &self.pipelines, ao_frame_group, cutout_bindless_bg, &camera, mega_vb, mega_ib, synced, fb_opaque, fb_cov, &profile);
			} else {
				let opaque = visible_draws.iter().copied().filter(|draw| !draw.transparent && !draw.decal && draw.occludes).map(|draw| (&draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, draw.double_sided));
				// and the parts drawn by coverage where they cover every sample (particle-sa-coverage: Studio's
				// panel darkens beside the dome map's opaque texels 3 studs in front of it, not beside the cone
				// map's texels on 3 samples or fewer)
				let by_coverage = visible_draws.iter().copied().filter(|draw| coverage && draw.write_depth && !draw.highlight_only).map(|draw| (&draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, draw.double_sided, groups.of(&draw.material)));
				targets.encode(lease, &mut encoder, &self.pipelines, ao_frame_group, &camera, opaque, by_coverage, &profile);
			}
			targets.release(lease);
		}
		let target = |label: &str, format: wgpu::TextureFormat, sample_count: u32, usage: wgpu::TextureUsages| {
			lease.scratch(&wgpu::TextureDescriptor {
				label: Some(label),
				size: wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count,
				dimension: wgpu::TextureDimension::D2,
				format,
				usage,
				view_formats: &[],
			})
		};
		// sampled usage too, as the occlusion's targets of these kinds have
		let color_msaa = (samples > 1).then(|| target("color msaa", HDR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING));
		let color = target("color", HDR_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
		let depth = target("depth", DEPTH_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
		// the occlusion's prepass depth when it is this one (the view at the AO's size and samples): the
		// main pass starts from it, its hidden fragments rejected before they shade (ao::AoTargets::depth;
		// `R_OBJECT_MAIN_DEPTH=clear` clears it instead)
		let depth_drawn = ao_targets.as_ref().and_then(|targets| targets.depth()).is_some_and(|drawn| *drawn == depth) && std::env::var("R_OBJECT_MAIN_DEPTH").map_or(true, |value| value != "clear");
		let color_view = color.create_view(&Default::default());
		let color_msaa_view = color_msaa.as_ref().map(|texture| texture.create_view(&Default::default()));
		let depth_view = depth.create_view(&Default::default());
		// legacy effects blend in linear light in a layer of their own (its MSAA target, the layer, the
		// scene with it composited over), before the depth of field and the bloom (render::particles)
		let legacy_targets = scene.particles.iter().any(|emitter| emitter.linear).then(|| {
			let msaa = (samples > 1).then(|| target("legacy msaa", HDR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
			let layer = target("legacy layer", HDR_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
			let composited = target("legacy composite", HDR_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
			(msaa, layer, composited)
		});
		// transparent parts and beams together, back to front along this camera's forward axis, a part
		// PART_SORT_BACK further than its centre
		// (Camera::depth; beam-order: a transparent part in front of a beam covers it)
		// with multisampling, parts at Transparency 0 whose SurfaceAppearance is in AlphaMode Transparency
		// are drawn by alpha to coverage with the opaque parts, not blended in this order
		spans.mark("targets");
		// handles over the finished picture (`scene::Adorned::finished`), drawn once it is there
		let mut finished: Vec<(f32, &DrawItem)> = Vec::new();
		let mut any_by_size = false;
		let mut any_glass = false;
		let mut any_drawn_last = false;
		let (mut transparent, mut see_through_decals): (Vec<(f32, Blended)>, Vec<&DrawItem>) = if let Some((synced, ..)) = &gpu_driven {
			let mut trans = Vec::with_capacity(synced.side.transparent_draws.len());
			let mut st_decals = Vec::new();
			for &i in &synced.side.transparent_draws {
				let draw = &prepared.draws[i as usize];
				if (demote_water_mirrors && draw.water_mirrors) || !draw.in_frustum(&frustum) {
					continue;
				}
				if draw.finished {
					finished.push((part_depth(&camera, draw), draw));
				} else if draw.decal {
					any_drawn_last |= draw.drawn_last && !draw.write_depth && !draw.glass && !draw.with_glass;
					st_decals.push(draw);
				} else {
					any_by_size |= draw.by_size;
					any_glass |= draw.glass || draw.with_glass;
					any_drawn_last |= draw.drawn_last && !draw.write_depth && !draw.glass && !draw.with_glass;
					trans.push((part_depth(&camera, draw), Blended::Part(draw)));
				}
			}
			(trans, st_decals)
		} else {
			let mut trans = Vec::new();
			let mut st_decals = Vec::new();
			for &draw in &visible_draws {
				if !draw.transparent || (demote_water_mirrors && draw.water_mirrors) {
					continue;
				}
				if draw.finished {
					finished.push((part_depth(&camera, draw), draw));
				} else if draw.decal {
					any_drawn_last |= draw.drawn_last && !draw.write_depth && !draw.glass && !draw.with_glass;
					st_decals.push(draw);
				} else if (!draw.highlight_only || draw.glass) && !(coverage && draw.write_depth) {
					any_by_size |= draw.by_size;
					any_glass |= draw.glass || draw.with_glass;
					any_drawn_last |= draw.drawn_last && !draw.write_depth && !draw.glass && !draw.with_glass;
					trans.push((part_depth(&camera, draw), Blended::Part(draw)));
				}
			}
			(trans, st_decals)
		};
		let parts_only_len = transparent.len();
		// the higher orders last, in one order the nearer last, an image after what it lies on
		finished.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.decal.cmp(&b.1.decal)));
		see_through_decals.sort_by_key(|draw| draw.decal_order);
		transparent.extend(see_through_decals.into_iter().map(|draw| (part_depth(&camera, draw), Blended::Decal(draw))));
		transparent.extend(beam_view.draws.iter().filter(|draw| prepared.beam_textures[draw.beam].is_some() && !hidden_beams.contains(&draw.beam)).map(|draw| (camera.depth(draw.center), Blended::Beam(draw))));
		transparent.extend(trail_view.draws.iter().filter(|draw| prepared.trail_textures[draw.trail].is_some()).map(|draw| (camera.depth(draw.center), Blended::Trail(draw))));
		stats.missing.extend(particle_missing);
		// particles by their emitter's position moved towards the camera by ZOffset (particle-sort
		// glass-zoffset: a particle behind a glass block's centre pulled out in front of it draws over it)
		transparent.extend(particle_view.draws.iter().filter(|draw| !scene.particles[draw.emitter].linear && !hidden_emitters.contains(&draw.emitter)).map(|draw| (camera.depth(draw.center) - scene.particles[draw.emitter].z_offset, Blended::Particles(draw))));
		// legacy effects take their place in the order too (`fixtures/draw-order.luau` "legacy", "legacy2" in a
		// Roblox client: a Fire 2.5 studs behind a SmoothPlastic pane at Transparency 0.2, 0.5 or 0.8, a beam
		// or a ParticleEmitter square at 0.5 shows through it, one 2.5 studs in front over it, two either side
		// of one pane each so); under a depth of field they go into their layer, back to front among
		// themselves, before what blends
		let interleaved = depth_of_field.is_none() || scene_depth.is_none();
		let mut legacy_draws: Vec<(f32, &particles::ParticleDraw)> = Vec::new();
		let mut any_legacy = false;
		for draw in particle_view.draws.iter().filter(|draw| scene.particles[draw.emitter].linear) {
			if interleaved {
				any_legacy = true;
				transparent.push((camera.depth(draw.center), Blended::Legacy(draw)));
			} else {
				legacy_draws.push((camera.depth(draw.center), draw));
			}
		}
		legacy_draws.sort_by(|a, b| b.0.total_cmp(&a.0));
		// GUIs sort by their face's centre or their anchor, a SurfaceGui moved by its ZOffset in studs
		// (guis::surface_sort_offset): a SurfaceGui of ZOffset 3 draws over particles up to 2.9 studs in
		// front of its face, so a higher ZOffset on a shared face draws later too
		transparent.extend(view_guis.draws.iter().filter(|draw| !draw.overlay).map(|draw| (camera.depth(draw.center) - draw.sort_offset, Blended::Gui(draw))));
		let all_plain_parts = transparent.len() == parts_only_len && !any_glass && !any_by_size;
		// at one distance parts, beams and trails draw before particles and GUIs after them
		// (particle-part-ties: a white particle at the centre of a red ball, ForceField or
		// SmoothPlastic, draws over it whatever their sizes or their order in the file); emitters
		// there draw the one first whose box is nearest to the eye, under the others: the box round where its
		// properties could take a particle and round the places of those alive (`ParticleEmitter::reach`,
		// recorded_emitter_order_tests). So a burst flying every way goes under a still glow on its Attachment,
		// the larger of two still squares under the smaller, and one sent away from the camera over one that
		// stays; those whose boxes are as near, or both hold the eye, keep their order in the file. Only at one
		// place: an effect's fire, its emitters a few studs apart, keeps the order of their places, and 0.002
		// studs nearer wins over any box. This and the parts' order below hold for up to 32 see-through things in
		// view: from the 33rd on many pairs turn round (`blend_order`, after this sort).
		// Parts at one distance draw in the order they were made in, the one made last over the others, whatever their sizes, shapes
		// and materials, for a script's as for a file's (fleet-1224-worldtext/issue95-1, two sessions of our own automation tool: two parts on
		// one centre at Transparency 0.4, of two sizes or shapes or as crossed panes, SmoothPlastic, Plastic, Wood and Neon alone and
		// with one another, each pair made in both orders: 80 of 80, 60 made in an ordinary place and 20 in the frame that cleared a
		// place without see-through parts; `sorting/crossed-from-place`: two panes of a saved place, the later on top in a Studio 0.751
		// Edit view of it and in our own automation tool's client).
		// Only parts made in the very frame that destroys other see-through parts come out in another order: 12 of 40 there with the
		// later on top, and pairs that swap from one session to the next. No rule is known for it and none is drawn. The scene
		// board's sorting scenes with two parts on one centre were recorded that way, as were the 43 scenes of ties-1, which showed the
		// one made first on top (and switched Plastic, Wood and ForceField to SmoothPlastic before each picture, so they say nothing of
		// those materials).
		// Not known: ForceField made last (only some of its faces lie on top).
		// Glass draws before the rest, in a pass of its own, the larger first (an effect's rings: eight Glass spheres on one
		// centre, 7.42 to 4.67 studs across in no order in the file, each ring drawn where no smaller sphere covers it). An
		// adornment and the parts at its place go by size, as nothing was recorded for them. Decals tied in distance go by ZIndex, on parts of
		// their own as on one part (recorded_decal_order_tests). Beams tied in distance keep their order
		// in the file: Studio's order there follows no rule (beam-ties: the same pairs swap between a head-on and an oblique view)
		// A legacy effect goes by a box of its own (scene/legacy.rs `reckon`), one for all its systems, so they keep their own order, back to front: a
		// Fire's sparks over its flame. An Explosion's go one by one: its smoke over its fireball (recording expl-1 of 2026-12-24: from 10 to 27
		// frames the fireball shows half the light it has with the smoke behind it), and what stands at its place between them
		let mut tied_runs: Vec<std::ops::Range<usize>> = Vec::new();
		if transparent.len() > 1 {
			// Pack `(depth_desc_u32 << 32) | place` so LSD radix sort orders by descending `f32::total_cmp`
			// while preserving each item's original `place` for ties; resolve non-plain ties only within equal-depth runs.
			let mut keys: Vec<u64> = Vec::with_capacity(transparent.len());
			for (idx, &(depth, _)) in transparent.iter().enumerate() {
				keys.push((u64::from(blend_order::depth_desc_u32(depth)) << 32) | (idx as u64));
			}
			blend_order::sort_desc_keys_u64(&mut keys);
			if !all_plain_parts {
				let by_size: std::collections::HashSet<u32> = if any_by_size {
					transparent
						.iter()
						.filter(|(_, blended)| matches!(blended, Blended::Part(draw) if draw.by_size))
						.map(|(depth, _)| depth.to_bits())
						.collect()
				} else {
					std::collections::HashSet::new()
				};
				let tie = |(depth, blended): &(f32, Blended), place: usize| match blended {
					Blended::Part(draw) if draw.glass || draw.with_glass => (0, -1.0, -draw.bound.1, place as i64),
					Blended::Part(draw) if any_by_size && by_size.contains(&depth.to_bits()) => (0, 0.0, -draw.bound.1, place as i64),
					Blended::Part(_) => (0, 0.0, f32::NEG_INFINITY, place as i64),
					Blended::Decal(draw) => (0, 0.0, f32::MAX, i64::from(draw.decal_order.1)),
					Blended::Beam(_) | Blended::Trail(_) => (0, 0.0, 0.0, 0),
					Blended::Particles(draw) => (1, draw.reach, 0.0, 0),
					// a ForceField's rings and stars at one place keep their own order, over the emitters there
					Blended::Legacy(_) => (1, f32::MAX, 0.0, 0),
					Blended::Gui(_) => (2, 0.0, 0.0, 0),
				};
				let mut start = 0usize;
				while start + 1 < keys.len() {
					let hi = (keys[start] >> 32) as u32;
					let mut end = start + 1;
					while end < keys.len() && (keys[end] >> 32) as u32 == hi {
						end += 1;
					}
					if end - start > 1 {
						keys[start..end].sort_by(|&ka, &kb| {
							let (a_place, b_place) = (ka as u32 as usize, kb as u32 as usize);
							let (first, second) = (tie(&transparent[a_place], a_place), tie(&transparent[b_place], b_place));
							first.0.cmp(&second.0).then(first.1.total_cmp(&second.1)).then(first.2.total_cmp(&second.2)).then(first.3.cmp(&second.3))
						});
					}
					start = end;
				}
			}
			let mut next_transparent = Vec::with_capacity(transparent.len());
			for &k in &keys {
				next_transparent.push(transparent[k as u32 as usize]);
			}
			transparent = next_transparent;
			// parts at one distance, and emitters at one, in the order the whole list of see-through things gives them: from the 33rd thing on
			// that turns many pairs round. Only where all of it is recorded: with a beam, a trail, a GUI or a legacy effect in view, or a
			// ForceField, an adornment or a character's see-through part in a cell in view, they keep the order above
			if all_plain_parts {
				let mut prev_hi = (keys[0] >> 32) as u32;
				for (idx, &k) in keys.iter().enumerate().skip(1) {
					let cur_hi = (k >> 32) as u32;
					if blend_order::desc_u32_f32_eq(prev_hi, cur_hi) {
						if let Some(last) = tied_runs.last_mut()
							&& last.end == idx
						{
							last.end = idx + 1;
						} else {
							tied_runs.push(idx - 1..idx + 1);
						}
					}
					prev_hi = cur_hi;
				}
			} else {
				let alike = |(a_depth, a): &(f32, Blended), (b_depth, b): &(f32, Blended)| {
					a_depth == b_depth
						&& match (a, b) {
							(Blended::Part(a), Blended::Part(b)) => !a.glass && !a.with_glass && !b.glass && !b.with_glass,
							(Blended::Particles(_), Blended::Particles(_)) => true,
							_ => false,
						}
				};
				for idx in 1..transparent.len() {
					if alike(&transparent[idx - 1], &transparent[idx]) {
						if let Some(last) = tied_runs.last_mut()
							&& last.end == idx
						{
							last.end = idx + 1;
						} else {
							tied_runs.push(idx - 1..idx + 1);
						}
					}
				}
			}
		}
		let effect = |draw: &particles::ParticleDraw| scene.particles[draw.emitter].linear || scene.particles[draw.emitter].mount.is_some();
		if !tied_runs.is_empty()
			&& beam_view.draws.is_empty()
			&& trail_view.draws.is_empty()
			&& view_guis.draws.iter().all(|draw| draw.overlay)
			&& !particle_view.draws.iter().any(effect)
		{
			let casters = prepared.casters();
			let mut listed = if let Some(kept) = clip.filter(|kept| !kept.live_gpu && casters.clip_geom_id != 0) {
				kept.blend_listed.sync_for(scene, casters)
			} else {
				let live = clip.is_some_and(|kept| kept.live_gpu);
				let mut guard = casters.listed.get_or_init(|| Mutex::new(blend_order::Listed::new_for(scene, casters, live))).lock();
				guard.apply_pending(scene, casters);
				parking_lot::MutexGuard::map(guard, |listed| listed)
			};
			// (parts sort PART_SORT_BACK further back than they are, which the list takes off the emitters)
			let emitters = particle_view.draws.iter().map(|draw| (draw.emitter, draw.reach, camera.depth(draw.center) - scene.particles[draw.emitter].z_offset - PART_SORT_BACK));
			let draws_len = prepared.draws.len();
			listed.reorder_tied(
				scene,
				casters,
				&camera,
				&frustum,
				coverage,
				draws_len,
				emitters,
				&mut transparent,
				&tied_runs,
				|(_, blended)| match blended {
					Blended::Part(draw) => Some(residency::draw_index(prepared, draw)),
					Blended::Particles(draw) => Some(draws_len + draw.emitter),
					_ => None,
				},
			);
		}
		// a character's see-through parts after all of that but what is drawn over the world; Glass and the opaque parts whose alpha blends keep
		// their places. (Under a depth of field each stays in its far blur's layer.) A Trail and a Fire weren't recorded: they go as Beams do
		if any_drawn_last {
			let on_top = |blended: &Blended| matches!(blended, Blended::Part(draw) | Blended::Decal(draw) if draw.on_top.is_some());
			let last = |blended: &Blended| matches!(blended, Blended::Part(draw) | Blended::Decal(draw) if draw.drawn_last && !draw.write_depth && !draw.glass && !draw.with_glass);
			transparent = moved_behind(transparent, |(_, item)| last(item) && !on_top(item), |(_, item)| !last(item) && !on_top(item));
		}
		// the order's runs: what blends up to the first legacy effect goes with the scene; then each run of
		// legacy effects into their layer, composited over what is drawn so far, and each run of what blends
		// after one into a layer of its own (premultiplied in √x over transparent black, as the scene would
		// take it) laid over that, turn by turn
		let runs = if any_legacy {
			blend_runs(&transparent.iter().map(|(_, item)| matches!(item, Blended::Legacy(_))).collect::<Vec<_>>())
		} else {
			vec![BlendRun::Blended(0..transparent.len())]
		};
		let first_run = match runs.first() {
			Some(BlendRun::Blended(range)) => range.clone(),
			_ => 0..0,
		};
		// each run after the first writes the scene anew, into one of two targets in turn
		let composites: Vec<wgpu::TextureView> = match &legacy_targets {
			Some((_, _, composited)) if interleaved && runs.len() > 2 => {
				vec![composited.clone(), target("legacy composite 2", HDR_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default())]
			}
			Some((_, _, composited)) => vec![composited.clone()],
			None => Vec::new(),
		};
		let lit_view = match &legacy_targets {
			Some(_) if interleaved && runs.len() > 1 => composites[(runs.len() - 2) % composites.len()].clone(),
			Some((_, _, composited)) if !interleaved => composited.clone(),
			_ => color_view.clone(),
		};
		// the depth of field blurs the opaque scene; what blends (particles, beams, trails, transparent
		// parts and decals, GUIs; Glass goes with the scene) takes its far blur by its own depth, not the
		// depth behind it, and its near blur from the scene behind it (post-depth-blended: under Roblox's
		// default field a white Beam, particle and half-transparent part blur alike before a tile just
		// behind them and before a backdrop 600 studs out, as an opaque tile at their depth does; under a
		// near-only field those before the far backdrop stay sharp and those before a near tile blur with
		// it; post-depth-effects: a particle, a Beam and a half-transparent part 160 studs out stay sharp
		// under a cutscene's field, whose far blur starts at 115 studs). So they draw into
		// layers by their far blur (a step of a sixth of the largest), premultiplied in √x over
		// transparent black, as the scene would take them, each blurred by its step and laid over the
		// field's far image in turn, the field's near blur over all. Back to front the steps only fall
		// (the far blur grows with depth), so each layer holds a run of the order.
		spans.mark("sort");
		let far_steps: Vec<u8> = match depth_of_field {
			Some(focus) if scene_depth.is_some() => {
				transparent.iter().map(|(_, item)| {
					let center = match item {
						Blended::Part(draw) | Blended::Decal(draw) => draw.blend_point(),
						Blended::Beam(draw) => draw.center,
						Blended::Trail(draw) => draw.center,
						Blended::Particles(draw) | Blended::Legacy(draw) => draw.center,
						Blended::Gui(draw) => draw.center,
					};
					(post::far_blur_share(focus, camera.depth(center) - camera.pull, height) * post::FAR_STEPS as f32).round() as u8
				}).collect()
			}
			_ => Vec::new(),
		};
		let mut late_steps: Vec<u8> = far_steps.clone();
		late_steps.sort_unstable_by(|a, b| b.cmp(a));
		late_steps.dedup();
		if late_steps.is_empty() {
			late_steps.push(0);
		}
		let late_layers: Vec<(u8, Option<wgpu::TextureView>, wgpu::TextureView)> = if depth_of_field.is_some() && scene_depth.is_some() {
			late_steps
				.iter()
				.map(|&step| {
					let msaa = (samples > 1).then(|| target("late msaa", HDR_FORMAT, samples, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
					let layer = target("late layer", HDR_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
					(step, msaa, layer)
				})
				.collect()
		} else {
			Vec::new()
		};
		let mut dof_passes = post::PostPasses::new(&self.post, flat.is_some());
		// what the bloom and the resolve read: the scene, or the scene through the depth of field
		let scene_view = match (depth_of_field, &scene_depth) {
			(Some(focus), Some(scene_depth)) => {
				let late: Vec<(f32, &wgpu::TextureView)> = late_layers.iter().map(|(step, _, layer)| (*step as f32 / post::FAR_STEPS as f32, layer)).collect();
				let up = (camera.fov.to_radians() * 0.5).tan();
				let view = post::FieldView { near_plane: camera.near, far_share: camera.far_share(), pull: camera.pull, tangents: [up * width as f32 / height as f32, up], supersample };
				let index = dof_passes.depth_of_field(lease, &lit_view, field_depth.as_ref().unwrap_or(scene_depth), field_near_depth.as_ref().unwrap_or(scene_depth), (render_width, render_height), focus, view, &self.defaults.no_bloom, &late);
				dof_passes.view(index).clone()
			}
			_ => lit_view.clone(),
		};
		let rays_view = match (&sun_rays, &scene_depth) {
			(Some(uniform), Some(scene_depth)) => {
				let index = dof_passes.sun_rays(lease, uniform, scene_depth, (width, height), &self.defaults.no_bloom);
				Some(dof_passes.view(index).clone())
			}
			_ => None,
		};

		// a kept image is the caller's alone; any other is read back in this submission
		// its AlwaysOnTop GUIs, ScreenGuis and name tags are drawn straight onto it once it is finished. Over a picture with straight alpha,
		// which no blend lays a see-through one over, and over Highlights, which a read-back image has from the CPU, they come as a layer
		// of their own. A kept image (a window's: r-interface play draws the world so) has that layer drawn now: with one the image is
		// drawn into a scratch target and goes out in a texture of its own
		let straight_alpha = matches!(request.background, Background::Transparent | Background::Frame { .. });
		let guis_apart = (straight_alpha || prepared.highlights.is_some()) && view_guis.draws.iter().any(|draw| draw.overlay);
		let kept_overlay = (request.texture && guis_apart).then(|| self.encode_gui_overlay_texture(&mut encoder, lease, prepared, view_guis, &camera, width, height, &profile)).flatten();
		// a kept image's Highlights, laid over it on the GPU once it is finished, before its AlwaysOnTop GUIs (as a read-back
		// image's are on the CPU, but under a colour correction): the image is then drawn into a scratch target too
		let gpu_highlighted = prepared.highlights.as_ref().filter(|_| request.texture || highlights_uncut);
		// handles over a transparent background's picture, which holds straight alpha: no blend lays a see-through one over that, so
		// they are drawn into a layer of their own and that is laid over the picture, as the GUIs' is
		let finished_apart = !finished.is_empty() && matches!(request.background, Background::Transparent);
		let output_desc = wgpu::TextureDescriptor {
			label: Some("output"),
			size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: OUTPUT_FORMAT,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | if request.texture || video.is_some() || guis_apart || finished_apart || highlights_uncut { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() },
			view_formats: &[],
		};
		let hand_out = request.texture && kept_overlay.is_none() && gpu_highlighted.is_none();
		// a kept image leaves with the caller, back once it is done with it (Renderer::give_back)
		let last_output = || {
			if !hand_out {
				return lease.scratch(&output_desc);
			}
			let kept = lease.texture(&output_desc);
			lease.hand_out(&kept);
			kept
		};
		let mut output = if finished_apart { lease.scratch(&output_desc) } else { last_output() };
		let mut output_view = output.create_view(&Default::default());
		let bloom_target = |label: &str, (width, height): (u32, u32)| {
			lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some(label),
				size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: HDR_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			})
		};
		let step = |input: &wgpu::TextureView, addend: Option<&wgpu::TextureView>, uniform: BloomUniform| {
			let buffer = lease.buffer("bloom params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&uniform));
			device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("bloom"),
				layout: &self.pipelines.bloom_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(input) },
					wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(addend.unwrap_or(&self.defaults.no_bloom)) },
					wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
				],
			})
		};
		// the exposed scene clamped and averaged onto the working grid (the picture's own pixels), the chain
		// of half-resolution levels down (the first keeping the excess over the threshold), then back up:
		// each level adds the coarser one, blurred and enlarged, to its own texels; the resolve samples the
		// first level (shaders/bloom.wgsl)
		let mut bloom_views: Vec<wgpu::TextureView> = Vec::new();
		let mut bloom_steps: Vec<(wgpu::BindGroup, &wgpu::RenderPipeline, usize, &str)> = Vec::new();
		let mut bloom_output = usize::MAX;
		// the weight the resolve gives the first level (its own when it is the only one), and with it back from the levels' unit into light
		let mut bloom_weight = 1.0f32;
		if bloom_on {
			// (a supersampled render's pixels are averaged onto the picture's: the glow is the picture's, not the render's)
			let footprint = supersample as f32;
			let working = (width, height);
			let uniform = |threshold: bool, chain: [f32; 4]| BloomUniform {
				source: [frame.environment[2], bloom.threshold, bloom.cap, if threshold { 1.0 } else { 0.0 }],
				footprint: [footprint, footprint, 0.0, 0.0],
				chain,
				background: resolve_uniform.background,
			};
			// texels of `from` per texel of `to`
			let scale = |from: (u32, u32), to: (u32, u32)| [from.0 as f32 / to.0 as f32, from.1 as f32 / to.1 as f32];
			// the textures: the working grid, each level's texels, then for each level below the last its sum with the
			// coarser one. A level is half the finer one's size, rounded down: 644 x 404 has 322 x 202, 161 x 101, 80 x 50
			// (at graphics quality levels 6 to 11 the first is that third one, and the last level has a sum too: its blur)
			bloom_views.push(bloom_target("bloom source", working));
			let mut size = if bloom.low { (width / 4, height / 4) } else { working };
			let mut levels = Vec::new();
			for _ in 0..bloom_count {
				size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
				bloom_views.push(bloom_target("bloom level", size));
				levels.push((bloom_views.len() - 1, size));
			}
			let mut sums = Vec::new();
			for &(_, size) in &levels[..levels.len() - usize::from(!bloom.low)] {
				bloom_views.push(bloom_target("bloom up", size));
				sums.push(bloom_views.len() - 1);
			}
			bloom_steps.push((step(&scene_view, None, uniform(false, [0.0; 4])), self.pipelines.get(if lean.bloom_extract { Key::BloomExtractFast } else { Key::BloomExtract }), 0, "bloom extract"));
			let (mut previous, mut finer) = (0, working);
			for (index, &(level, size)) in levels.iter().enumerate() {
				let [across, down] = scale(finer, size);
				let key = match (bloom.low, index) {
					(false, _) => Key::BloomDown,
					(true, 0) => Key::BloomLowRead,
					(true, _) => Key::BloomLowDown,
				};
				bloom_steps.push((step(&bloom_views[previous], None, uniform(index == 0, [across, down, bloom.intensity, 0.0])), self.pipelines.get(key), level, "bloom down"));
				(previous, finer) = (level, size);
			}
			if bloom.low {
				// each level blurred at its weight, with the sum of the coarser ones; the resolve samples the first one's
				for index in (0..levels.len()).rev() {
					let (coarser, weight) = sums.get(index + 1).map_or((&self.defaults.no_bloom, 0.0), |&sum| (&bloom_views[sum], 1.0));
					let sum = uniform(false, [0.0, 0.0, bloom.levels[index], weight]);
					bloom_steps.push((step(coarser, Some(&bloom_views[levels[index].0]), sum), self.pipelines.get(Key::BloomLowUp), sums[index], "bloom up"));
				}
				bloom_output = sums[0];
			} else {
				// the last level enters with its weight
				let (mut upper, mut weight) = (previous, bloom.levels[levels.len() - 1]);
				for index in (0..levels.len() - 1).rev() {
					let (up, (level, size)) = (sums[index], levels[index]);
					let [across, down] = scale(levels[index + 1].1, size);
					let sum = uniform(false, [across, down, bloom.levels[index], weight]);
					bloom_steps.push((step(&bloom_views[upper], Some(&bloom_views[level]), sum), self.pipelines.get(Key::BloomUp), up, "bloom up"));
					(upper, weight) = (up, 1.0);
				}
				(bloom_output, bloom_weight) = (upper, weight);
			}
			bloom_weight *= bloom::LIGHT_UNIT;
		}
		spans.mark("post setup");
		resolve_uniform.bloom[0] = bloom_weight;
		debug_assert_eq!(resolve_uniform.rays[0] == 1.0, rays_view.is_some());
		// BlurEffect after the depth of field, over the scene with the bloom and the rays on it (post::Lit), which leaves the resolve
		// neither. Over a transparent background, which Roblox has not, light can lie where nothing covers and the blur of a
		// premultiplied picture would drop it: there the scene alone is blurred, and the resolve adds both.
		let resolve_layout = &self.pipelines.resolve_layout;
		// over a flat background: what each pixel and the glow on it hide of it, from here on in the scene's alpha
		let share = flat.map(|_| {
			let shared = lease.scratch_view(&wgpu::TextureDescriptor {
				label: Some("background share"),
				size: wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: HDR_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			});
			let params = lease.buffer("background share params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&resolve_uniform));
			let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("background share"),
				layout: resolve_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_view) },
					wgpu::BindGroupEntry { binding: 1, resource: params.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(bloom_views.get(bloom_output).unwrap_or(&self.defaults.no_bloom)) },
					wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
					wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&self.defaults.no_bloom) },
				],
			});
			(shared, group)
		});
		let scene_view = share.as_ref().map_or(scene_view, |(shared, _)| shared.clone());
		let mut blur_passes = post::PostPasses::new(&self.post, flat.is_some());
		let scene_view = match blur {
			Some(blur) => {
				let mut lit = post::Lit { glow: None, rays: None, exposure: frame.environment[2], cap: bloom.cap };
				if resolve_uniform.params[3] == 0.0 || flat.is_some() {
					lit.glow = bloom_views.get(bloom_output).map(|glow| (glow, bloom_weight));
					lit.rays = rays_view.as_ref();
					(resolve_uniform.bloom[2], resolve_uniform.rays[0]) = (0.0, 0.0);
				}
				let index = blur_passes.blur(lease, &scene_view, (render_width, render_height), blur, &lit, &self.defaults.no_bloom, &self.defaults.empty_shadow);
				blur_passes.view(index).clone()
			}
			None => scene_view,
		};
		let resolve_buffer = lease.buffer("resolve params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&resolve_uniform));
		let resolve_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("resolve"),
			layout: resolve_layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_view) },
				wgpu::BindGroupEntry { binding: 1, resource: resolve_buffer.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(bloom_views.get(bloom_output).unwrap_or(&self.defaults.no_bloom)) },
				wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
				wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(rays_view.as_ref().unwrap_or(&self.defaults.no_bloom)) },
			],
		});

		let mut decals: Vec<&DrawItem> = if let Some((synced, ..)) = &gpu_driven {
			synced.side.opaque_decal_draws.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.in_frustum(&frustum)).collect()
		} else {
			visible_draws.iter().copied().filter(|draw| draw.decal && !draw.transparent).collect()
		};
		decals.sort_by_key(|draw| draw.decal_order);

		spans.mark("resolve group");
		if let (Some(view), Some(group)) = (&scene_depth, &depth_group) {
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("scene depth"),
				color_attachments: &[],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view,
					depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
					stencil_ops: None,
				}),
				timestamp_writes: profile.pass("scene depth"),
				occlusion_query_set: None,
			});
			pass.set_bind_group(0, group, &[]);
			if let Some((synced, mega_vb, mega_ib, _, _, cutout_bindless_bg)) = &gpu_driven {
				let stride_bytes = synced.bucket_stride as u64 * indirect::INDIRECT_INDEXED_STRIDE;
				pass.set_vertex_buffer(0, mega_vb.slice(..));
				pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
				for (double_sided, bucket) in [(false, indirect::BUCKET_OPAQUE_SINGLE), (true, indirect::BUCKET_OPAQUE_DOUBLE)] {
					if !synced.side.has_opaque[double_sided as usize] {
						continue;
					}
					pass.set_pipeline(self.pipelines.get(Key::SceneDepth(double_sided)));
					pass.multi_draw_indexed_indirect_count(
						&synced.indirect_args_buf,
						bucket as u64 * stride_bytes,
						&synced.draw_counts_buf,
						bucket as u64 * 4,
						synced.draw_count,
					);
				}
				if !synced.side.fallback_opaque.is_empty() {
					for double_sided in [false, true] {
						let mut sided = synced.side.fallback_opaque.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.double_sided == double_sided && draw.in_frustum(&frustum)).peekable();
						if sided.peek().is_none() {
							continue;
						}
						pass.set_pipeline(self.pipelines.get(Key::SceneDepth(double_sided)));
						let mut runs = runs::Runs::new(1);
						for draw in sided {
							runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, None);
						}
						runs.finish(&mut pass);
					}
				}
				if synced.side.has_depth_cutout {
					pass.set_bind_group(1, cutout_bindless_bg, &[]);
					pass.set_vertex_buffer(0, mega_vb.slice(..));
					pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
					for (double_sided, bucket) in [(false, indirect::BUCKET_DEPTH_CUTOUT_SINGLE), (true, indirect::BUCKET_DEPTH_CUTOUT_DOUBLE)] {
						if !synced.side.has_depth_cutout_sided[double_sided as usize] {
							continue;
						}
						pass.set_pipeline(self.pipelines.scene_depth_cutout_bindless(samples > 1, double_sided));
						pass.multi_draw_indexed_indirect_count(
							&synced.indirect_args_buf,
							bucket as u64 * stride_bytes,
							&synced.draw_counts_buf,
							bucket as u64 * 4,
							synced.draw_count,
						);
					}
					if !synced.side.fallback_depth_cutout.is_empty() {
						for double_sided in [false, true] {
							let mut sided = synced.side.fallback_depth_cutout.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.double_sided == double_sided && draw.in_frustum(&frustum)).peekable();
							if sided.peek().is_none() {
								continue;
							}
							pass.set_pipeline(self.pipelines.get(if samples > 1 { Key::SceneDepthCoverage(double_sided) } else { Key::SceneDepthCutout(double_sided) }));
							let mut runs = runs::Runs::new(1);
							for draw in sided {
								runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
							}
							runs.finish(&mut pass);
						}
					}
				}
			} else {
				for double_sided in [false, true] {
					// (a pipeline no part in view draws with is not made: Pipelines::get)
					let mut sided = visible_draws.iter().copied().filter(|draw| !draw.transparent && !draw.decal && draw.double_sided == double_sided).peekable();
					if sided.peek().is_none() {
						continue;
					}
					pass.set_pipeline(self.pipelines.get(Key::SceneDepth(double_sided)));
					let mut runs = runs::Runs::new(1);
					for draw in sided {
						runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, None);
					}
					runs.finish(&mut pass);
				}
				// and the transparent parts that write depth where they are opaque (particle-sort
				// clothes-front: a particle half a Size in front of such a head shows at half opacity), drawn
				// by coverage where they cover at least half the samples (particle-sa-coverage)
				for double_sided in [false, true] {
					// (as above)
					let mut sided = visible_draws.iter().copied().filter(|draw| draw.write_depth && draw.double_sided == double_sided).peekable();
					if sided.peek().is_none() {
						continue;
					}
					pass.set_pipeline(self.pipelines.get(if samples > 1 { Key::SceneDepthCoverage(double_sided) } else { Key::SceneDepthCutout(double_sided) }));
					let mut runs = runs::Runs::new(1);
					for draw in sided {
						runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
					}
					runs.finish(&mut pass);
				}
			}
		}
		spans.mark("depth pass");
		if let (Some(sd), Some(grid_buf), Some(wg_rect)) = (&scene_depth, &water_depth_grid, mirror_plan.wg_rect) {
			let (w16, h16, grid_bytes) = water_depth_layout;
			encoder.clear_buffer(grid_buf, 0, Some(grid_bytes));
			let wd = self.pipelines.water_depth(device);
			let wd_params = WaterDepthParams {
				origin_grid: [wg_rect[0], wg_rect[1], w16, h16],
				extent: [render_width, render_height, 0, 0],
			};
			let wd_params_buf = lease.buffer("water depth params", wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&wd_params));
			let wd_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("water depth"),
				layout: &wd.layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wd_params_buf.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(sd) },
					wgpu::BindGroupEntry { binding: 2, resource: grid_buf.as_entire_binding() },
				],
			});
			let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
				label: Some("water depth"),
				timestamp_writes: profile.compute_pass("water depth"),
			});
			pass.set_pipeline(&wd.build);
			pass.set_bind_group(0, &wd_group, &[]);
			pass.dispatch_workgroups(wg_rect[2] - wg_rect[0] + 1, wg_rect[3] - wg_rect[1] + 1, 1);
		}
		// draws the transparent items onto a pass whose frame group is set: Glass first, back to front
		// among itself, writing its depth (the opaque scene's copy, bent and tinted, with its reflection),
		// then the rest in their order, depth-tested against it: what is behind a Glass surface is hidden
		// and what is in front draws over it, whatever their centres (glass-compose: parts, particles,
		// beams and Glass behind a pane hidden, those in front over it; glass-particles: a particle 0.5
		// studs behind a Glass Ball's centre hidden, behind an inside-out sphere's centre, in front of the
		// far half it draws, shown; an effect's black hole draws its particles over its eight spheres).
		// `glass` / `rest` say which of the two it draws (the depth of field's layers take the rest),
		// `step` the far blur step of the rest it draws (its layer), every one when None.
		// Before the Glass goes the see-through Glass under a SurfaceAppearance (DrawItem::with_glass), front to back among
		// itself (of two such sheets the farther shows over the nearer), writing no depth: whatever else is see-through draws
		// over it from behind as from in front, and Glass shows none of it (glass-order in Studio 0.751: SmoothPlastic, Neon,
		// Glass and Decal sheets 2 studs behind it and 2 before it read alike).
		// what blends, `indices` of it in blend order: Glass first where `glass`, the rest where `rest`
		let draw_transparent = |pass: &mut wgpu::RenderPass, glass: bool, rest: bool, indices: &mut dyn Iterator<Item = usize>| {
			let parts = transparent.iter().filter(|_| glass).filter_map(|(_, item)| match item {
				Blended::Part(draw) => Some(*draw),
				_ => None,
			});
			for draw in parts.clone().rev().filter(|draw| draw.with_glass) {
				pass.set_pipeline(self.pipelines.get(Key::Transparent(samples, draw.double_sided)));
				pass.set_bind_group(1, groups.of(&draw.material), &[]);
				pass.set_vertex_buffer(0, draw.mesh.vertex_buffer.slice(..));
				pass.set_index_buffer(draw.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
				pass.draw_indexed(draw.indices.clone(), 0, draw.instance..draw.instance + 1);
			}
			// Terrain water writes depth without blending: draw front faces front-to-back first so
			// hardware early-Z rejects hidden undersides (drawn second) and occluded chunks.
			let mut water_front = parts.clone().rev().filter(|draw| draw.glass && draw.water).peekable();
			if water_front.peek().is_some() {
				pass.set_pipeline(self.pipelines.get(Key::Water(samples, false)));
				let mut runs = runs::Runs::new(1);
				for draw in water_front {
					runs.draw(pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
				}
				runs.finish(pass);
			}
			let mut water_back = parts.clone().filter(|draw| draw.glass && draw.water && draw.double_sided).peekable();
			if water_back.peek().is_some() {
				pass.set_pipeline(self.pipelines.get(Key::WaterBack(samples)));
				let mut runs = runs::Runs::new(1);
				for draw in water_back {
					runs.draw(pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
				}
				runs.finish(pass);
			}
			for draw in parts.filter(|draw| draw.glass && !draw.water) {
				pass.set_pipeline(self.pipelines.get(Key::Glass(samples, draw.double_sided)));
				pass.set_bind_group(1, groups.of(&draw.material), &[]);
				pass.set_vertex_buffer(0, draw.mesh.vertex_buffer.slice(..));
				pass.set_index_buffer(draw.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
				pass.draw_indexed(draw.indices.clone(), 0, draw.instance..draw.instance + 1);
			}
			// a Roblox client's scene target stops what blends at its cap each time (particle.wgsl
			// `fs_target_cap`): where particles, beams or trails that add light drew, the target goes down to
			// it before anything blends over them, and at the end (stacked solid beams of LightEmission 1
			// under a black square of Transparency 0.5 read 224 in a Roblox client, 0.748, quality 21)
			let mut added: Option<[f32; 4]> = None;
			let mut pending_gpu_caps: Vec<u32> = Vec::new();
			#[derive(Clone, Copy, PartialEq, Eq)]
			enum TransState {
				None,
				Beam(bool),
				Particle(bool, bool),
				CapQuad,
			}
			let mut trans_state = TransState::None;
			let mut cur_bg1: usize = 0;

			let cap = |pass: &mut wgpu::RenderPass, area: [f32; 4]| {
				let (width, height) = (render_width as f32, render_height as f32);
				let x0 = ((area[0] * 0.5 + 0.5) * width).floor().clamp(0.0, width) as u32;
				let x1 = ((area[2] * 0.5 + 0.5) * width).ceil().clamp(0.0, width) as u32;
				let y0 = ((0.5 - area[3] * 0.5) * height).floor().clamp(0.0, height) as u32;
				let y1 = ((0.5 - area[1] * 0.5) * height).ceil().clamp(0.0, height) as u32;
				if x1 > x0 && y1 > y0 {
					pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
					pass.set_pipeline(self.particles.target_cap(samples));
					pass.draw(0..3, 0..1);
					pass.set_scissor_rect(0, 0, render_width, render_height);
				}
			};
			let flush_gpu_caps = |pass: &mut wgpu::RenderPass, pending: &mut Vec<u32>, state: &mut TransState, bg1: &mut usize| {
				if pending.is_empty() {
					return;
				}
				if let Some(g) = &gated_effects
					&& let (Some(vb), Some(ind)) = (&g.cap_vb, &g.cap_indirect)
				{
					pass.set_pipeline(self.particles.target_cap_quad(samples));
					pass.set_vertex_buffer(0, vb.slice(..));
					for &slot in pending.iter() {
						pass.draw_indirect(ind, slot as u64 * indirect::INDIRECT_NON_INDEXED_STRIDE);
					}
					*state = TransState::CapQuad;
					*bg1 = 0;
				}
				pending.clear();
			};
			for (_, item) in indices.take_while(|_| rest).map(|index| &transparent[index]) {
				let (adds, over, area, gpu_cap) = match item {
					Blended::Particles(draw) => (draw.adds, draw.over, draw.screen, draw.cap_slot),
					Blended::Beam(draw) => (draw.adds, draw.over, draw.screen, draw.cap_slot),
					Blended::Trail(draw) => (draw.adds, draw.over, draw.screen, None),
					Blended::Legacy(_) => (false, false, [0.0; 4], None),
					_ => (false, true, [-1.0, -1.0, 1.0, 1.0], None),
				};
				if over {
					if let Some(was) = added
						&& area[0] <= was[2]
						&& area[2] >= was[0]
						&& area[1] <= was[3]
						&& area[3] >= was[1]
					{
						cap(pass, was);
						added = None;
						trans_state = TransState::None;
						cur_bg1 = 0;
					}
					if !pending_gpu_caps.is_empty() {
						flush_gpu_caps(pass, &mut pending_gpu_caps, &mut trans_state, &mut cur_bg1);
					}
				}
				if adds {
					if let Some(gcap) = gpu_cap {
						pending_gpu_caps.push(gcap);
					} else {
						added = Some(added.map_or(area, |was| [was[0].min(area[0]), was[1].min(area[1]), was[2].max(area[2]), was[3].max(area[3])]));
					}
				}
				match item {
					Blended::Part(draw) if draw.glass || draw.with_glass => {}
					Blended::Part(draw) => {
						trans_state = TransState::None;
						cur_bg1 = 0;
						pass.set_bind_group(1, groups.of(&draw.material), &[]);
						pass.set_vertex_buffer(0, draw.mesh.vertex_buffer.slice(..));
						pass.set_index_buffer(draw.mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
						if draw.write_depth {
							pass.set_pipeline(self.pipelines.get(Key::CutoutDepth(samples, draw.double_sided)));
							pass.draw_indexed(draw.indices.clone(), 0, draw.instance..draw.instance + 1);
						}
						pass.set_pipeline(self.pipelines.get(if draw.on_top.is_some() {
							Key::OnTop(samples, draw.double_sided)
						} else if draw.ball_outline {
							Key::BallOutline(samples)
						} else {
							Key::Transparent(samples, draw.double_sided)
						}));
						pass.draw_indexed(draw.indices.clone(), 0, draw.instance..draw.instance + 1);
					}
					Blended::Decal(draw) => {
						trans_state = TransState::None;
						cur_bg1 = 0;
						pass.set_pipeline(self.pipelines.get(if draw.on_top.is_some() { Key::DecalOnTop(samples) } else { Key::Decal(samples, draw.mesh.bind.is_some()) }));
						self.draw_decal(pass, groups, draw);
					}
					Blended::Beam(draw) => {
						if let (Some(buffer), Some(group)) = (&beam_view.buffer, &prepared.beam_textures[draw.beam]) {
							let wanted = TransState::Beam(draw.indexed);
							if trans_state != wanted {
								pass.set_pipeline(self.beams.pipeline(samples));
								if !matches!(trans_state, TransState::Beam(_)) {
									pass.set_vertex_buffer(0, buffer.slice(..));
								}
								if draw.indexed && !matches!(trans_state, TransState::Beam(true)) {
									pass.set_index_buffer(self.beams.strip_ib().slice(..), wgpu::IndexFormat::Uint32);
								}
								trans_state = wanted;
								cur_bg1 = 0;
							}
							let ptr = Arc::as_ptr(group) as usize;
							if cur_bg1 != ptr {
								pass.set_bind_group(1, group.as_ref(), &[]);
								cur_bg1 = ptr;
							}
							if draw.indexed {
								if let (Some(g), Some(slot)) = (&gated_effects, draw.indirect_slot) {
									pass.draw_indexed_indirect(&g.draw_indirect, slot as u64 * indirect::GATE_STRIDE);
								} else {
									pass.draw_indexed(0..draw.index_count, draw.base_vertex, 0..1);
								}
							} else if let (Some(g), Some(slot)) = (&gated_effects, draw.indirect_slot) {
								pass.draw_indirect(&g.draw_indirect, slot as u64 * indirect::GATE_STRIDE);
							} else {
								pass.draw(draw.vertices.clone(), 0..1);
							}
						}
					}
					Blended::Trail(draw) => {
						trans_state = TransState::None;
						cur_bg1 = 0;
						self.draw_trail(pass, &trail_view, draw, &prepared.trail_textures, samples);
					}
					Blended::Particles(draw) if draw.layers.is_some() => {
						trans_state = TransState::None;
						cur_bg1 = 0;
						self.draw_particles(pass, &particle_view, draw, &prepared.particles, samples, false, gated_effects.as_ref());
					}
					Blended::Particles(draw) => {
						if let Some(buffer) = &particle_view.buffer {
							let wanted = TransState::Particle(draw.cross_fades, draw.indexed);
							if trans_state != wanted {
								pass.set_pipeline(self.particles.pipeline(samples, draw.cross_fades, false));
								if !matches!(trans_state, TransState::Particle(_, _)) {
									pass.set_bind_group(2, self.light_pictures_of(&particle_view), &[]);
									pass.set_vertex_buffer(0, buffer.slice(..));
								}
								if draw.indexed && !matches!(trans_state, TransState::Particle(_, true)) {
									pass.set_index_buffer(self.particles.quad_ib().slice(..), wgpu::IndexFormat::Uint32);
								}
								trans_state = wanted;
								cur_bg1 = 0;
							}
							let group = prepared.particles.group(draw.emitter);
							let ptr = group as *const wgpu::BindGroup as usize;
							if cur_bg1 != ptr {
								pass.set_bind_group(1, group, &[]);
								cur_bg1 = ptr;
							}
							if draw.indexed {
								if let (Some(g), Some(slot)) = (&gated_effects, draw.indirect_slot) {
									pass.draw_indexed_indirect(&g.draw_indirect, slot as u64 * indirect::GATE_STRIDE);
								} else {
									pass.draw_indexed(0..draw.index_count, draw.base_vertex, 0..1);
								}
							} else if let (Some(g), Some(slot)) = (&gated_effects, draw.indirect_slot) {
								pass.draw_indirect(&g.draw_indirect, slot as u64 * indirect::GATE_STRIDE);
							} else {
								pass.draw(draw.vertices.clone(), 0..1);
							}
						}
					}
					// in their own layer (`runs`)
					Blended::Legacy(_) => {}
					Blended::Gui(draw) => {
						trans_state = TransState::None;
						cur_bg1 = 0;
						self.draw_gui(pass, view_guis, draw, samples);
					}
				}
			}
			if let Some(area) = added {
				cap(pass, area);
			}
			if !pending_gpu_caps.is_empty() {
				flush_gpu_caps(pass, &mut pending_gpu_caps, &mut trans_state, &mut cur_bg1);
			}
		};
		// opaque parts of one side in their order, the terrain's water among them with its own entry
		let draw_opaque = |pass: &mut wgpu::RenderPass, draws: &mut dyn Iterator<Item = &DrawItem>, double_sided: bool| {
			let mut draws = draws.peekable();
			while let Some(water) = draws.peek().map(|draw| draw.water) {
				if water && double_sided {
					let mut water_draws: Vec<&DrawItem> = Vec::new();
					while let Some(draw) = draws.next_if(|draw| draw.water) {
						water_draws.push(draw);
					}
					pass.set_pipeline(self.pipelines.get(Key::WaterOpaque(samples, false)));
					let mut runs = runs::Runs::new(1);
					for &draw in &water_draws {
						runs.draw(pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
					}
					runs.finish(pass);
					pass.set_pipeline(self.pipelines.get(Key::WaterOpaqueBack(samples)));
					let mut runs = runs::Runs::new(1);
					for &draw in &water_draws {
						runs.draw(pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
					}
					runs.finish(pass);
				} else {
					pass.set_pipeline(self.pipelines.get(if water { Key::WaterOpaque(samples, double_sided) } else { Key::Opaque(samples, double_sided) }));
					let mut runs = runs::Runs::new(1);
					while let Some(draw) = draws.next_if(|draw| draw.water == water) {
						runs.draw(pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
					}
					runs.finish(pass);
				}
			}
		};
		let split = glass_copy_view.is_some() || !late_layers.is_empty();
		let (scene_view, opaque_resolve) = match &color_msaa_view {
			Some(msaa) => (msaa, Some(glass_copy_view.unwrap_or(&color_view))),
			None => (&color_view, None),
		};
		{
			let (view, opaque_resolve) = (scene_view, opaque_resolve.map(|resolve| if shades_picture { scene_copy_view.as_ref().unwrap_or(resolve) } else { resolve }));
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("main"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target: opaque_resolve,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &depth_view,
					// kept for the transparent pass after Glass's copy, for the legacy effects' layer and for
					// a window's opaque share
					depth_ops: Some(wgpu::Operations { load: if depth_drawn { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(0.0) }, store: if split || shades_picture || legacy_targets.is_some() || opaque_share { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
					stencil_ops: None,
				}),
				timestamp_writes: profile.pass("main"),
				occlusion_query_set: None,
			});
			let mesh_time = profile.start(&mut pass, "main meshes");
			pass.set_bind_group(0, opaque_group.as_ref().unwrap_or(&frame_group), &[]);
			if let Some((synced, mega_vb, mega_ib, _, bindless_bg, _)) = &gpu_driven {
				let stride_bytes = synced.bucket_stride as u64 * indirect::INDIRECT_INDEXED_STRIDE;
				pass.set_bind_group(1, bindless_bg, &[]);
				pass.set_vertex_buffer(0, mega_vb.slice(..));
				pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
				for (double_sided, bucket) in [(false, indirect::BUCKET_OPAQUE_SINGLE), (true, indirect::BUCKET_OPAQUE_DOUBLE)] {
					if !synced.side.has_opaque[double_sided as usize] {
						continue;
					}
					pass.set_pipeline(self.pipelines.opaque_bindless(samples, double_sided));
					pass.multi_draw_indexed_indirect_count(
						&synced.indirect_args_buf,
						bucket as u64 * stride_bytes,
						&synced.draw_counts_buf,
						bucket as u64 * 4,
						synced.draw_count,
					);
				}
				let mut rebound_fallback = false;
				if !synced.side.fallback_opaque.is_empty() {
					for double_sided in [false, true] {
						let mut sided = synced.side.fallback_opaque.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.double_sided == double_sided && draw.in_frustum(&frustum)).peekable();
						if sided.peek().is_none() {
							continue;
						}
						rebound_fallback = true;
						draw_opaque(&mut pass, &mut sided, double_sided);
					}
				}
				if coverage && synced.side.has_coverage {
					if rebound_fallback {
						pass.set_bind_group(1, bindless_bg, &[]);
						pass.set_vertex_buffer(0, mega_vb.slice(..));
						pass.set_index_buffer(mega_ib.slice(..), wgpu::IndexFormat::Uint32);
					}
					for (double_sided, bucket) in [(false, indirect::BUCKET_COVERAGE_SINGLE), (true, indirect::BUCKET_COVERAGE_DOUBLE)] {
						if !synced.side.has_coverage_sided[double_sided as usize] {
							continue;
						}
						pass.set_pipeline(self.pipelines.coverage_bindless(samples, double_sided));
						pass.multi_draw_indexed_indirect_count(
							&synced.indirect_args_buf,
							bucket as u64 * stride_bytes,
							&synced.draw_counts_buf,
							bucket as u64 * 4,
							synced.draw_count,
						);
					}
					if !synced.side.fallback_coverage.is_empty() {
						for double_sided in [false, true] {
							let mut sided = synced.side.fallback_coverage.iter().map(|&i| &prepared.draws[i as usize]).filter(|draw| draw.double_sided == double_sided && draw.in_frustum(&frustum)).peekable();
							if sided.peek().is_none() {
								continue;
							}
							pass.set_pipeline(self.pipelines.get(Key::Coverage(samples, double_sided)));
							let mut runs = runs::Runs::new(1);
							for draw in sided {
								runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
							}
							runs.finish(&mut pass);
						}
					}
				}
				if demote_water_mirrors {
					for double_sided in [false, true] {
						let mut sided = synced
							.side
							.glass_draws
							.iter()
							.map(|&i| &prepared.draws[i as usize])
							.filter(|draw| draw.water_mirrors && draw.double_sided == double_sided && draw.in_frustum(&frustum))
							.peekable();
						if sided.peek().is_none() {
							continue;
						}
						draw_opaque(&mut pass, &mut sided, double_sided);
					}
				}
			} else {
				for double_sided in [false, true] {
					// (a pipeline no part in view draws with is not made: Pipelines::get)
					if lean.opaque {
						let mut simple = visible_draws
							.iter()
							.copied()
							.filter(|draw| !draw.transparent && !draw.decal && draw.double_sided == double_sided && draw.simple_opaque)
							.peekable();
						if simple.peek().is_some() {
							pass.set_pipeline(self.pipelines.get(Key::OpaqueSimple(samples, double_sided)));
							let mut runs = runs::Runs::new(1);
							for draw in simple {
								runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
							}
							runs.finish(&mut pass);
						}
						let mut full = visible_draws
							.iter()
							.copied()
							.filter(|draw| !draw.transparent && !draw.decal && draw.double_sided == double_sided && !draw.simple_opaque)
							.peekable();
						if full.peek().is_some() {
							draw_opaque(&mut pass, &mut full, double_sided);
						}
					} else {
						let mut sided = visible_draws.iter().copied().filter(|draw| !draw.transparent && !draw.decal && draw.double_sided == double_sided).peekable();
						if sided.peek().is_none() {
							continue;
						}
						draw_opaque(&mut pass, &mut sided, double_sided);
					}
				}
				// a SurfaceAppearance in AlphaMode Transparency on a part at Transparency 0 covers its texels'
				// alpha's share of the samples, opaque, with its depth: the sky, the parts, particles and
				// beams behind show in the rest, whatever their order (particle-sa-coverage: Studio's light
				// through such a quad falls in steps with its alpha; an effect's sky dome)
				if coverage {
					for double_sided in [false, true] {
						// (as above)
						let mut sided = visible_draws.iter().copied().filter(|draw| draw.write_depth && !draw.highlight_only && draw.double_sided == double_sided).peekable();
						if sided.peek().is_none() {
							continue;
						}
						pass.set_pipeline(self.pipelines.get(Key::Coverage(samples, double_sided)));
						let mut runs = runs::Runs::new(1);
						for draw in sided {
							runs.draw(&mut pass, &draw.mesh.vertex_buffer, &draw.mesh.index_buffer, draw.indices.clone(), draw.instance, Some(groups.of(&draw.material)));
						}
						runs.finish(&mut pass);
					}
				}
				if demote_water_mirrors {
					for double_sided in [false, true] {
						let mut sided = visible_draws
							.iter()
							.copied()
							.filter(|draw| draw.water_mirrors && draw.double_sided == double_sided)
							.peekable();
						if sided.peek().is_none() {
							continue;
						}
						draw_opaque(&mut pass, &mut sided, double_sided);
					}
				}
			}
			profile.end(&mut pass, mesh_time);
			let sky_time = profile.start(&mut pass, "main sky");
			pass.set_pipeline(self.pipelines.get(if lean.sky { Key::SkySimple(samples) } else { Key::Sky(samples) }));
			pass.set_bind_group(0, &sky_group, &[]);
			pass.draw(0..3, 0..1);
			pass.set_bind_group(0, opaque_group.as_ref().unwrap_or(&frame_group), &[]);
			// decals after the sky: an invisible part's decals write no depth, and Studio shows them over
			// the sky (vfx-decals: white, Color3 2 and half transparent decals on Transparency 1 plates;
			// mesh effects, the comet of an effect's clash)
			profile.end(&mut pass, sky_time);
			let decal_time = profile.start(&mut pass, "main decals");
			let mut set = None;
			for draw in &decals {
				let bind_pose = draw.mesh.bind.is_some();
				if set != Some(bind_pose) {
					pass.set_pipeline(self.pipelines.get(Key::Decal(samples, bind_pose)));
					set = Some(bind_pose);
				}
				self.draw_decal(&mut pass, groups, draw);
			}
			profile.end(&mut pass, decal_time);
			if !split && !shades_picture {
				let transparent_time = profile.start(&mut pass, "main transparent");
				draw_transparent(&mut pass, true, true, &mut first_run.clone());
				profile.end(&mut pass, transparent_time);
			}
		}
		if let (true, Some(copy), Some(copy_view)) = (shades_picture, &scene_copy, &scene_copy_view) {
			if color_msaa_view.is_none() {
				encoder.copy_texture_to_texture(color.as_image_copy(), copy.as_image_copy(), wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 });
			}
			let (layout, pipeline) = self.pipelines.soft_shade(samples);
			let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("soft shade"),
				layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: frame_buffer.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(occlusion) },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(copy_view) },
					wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.defaults.linear_sampler) },
					wgpu::BindGroupEntry { binding: 4 + (samples > 1) as u32, resource: wgpu::BindingResource::TextureView(&depth_view) },
				],
			});
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("soft shade"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: scene_view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("soft shade"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
			drop(pass);
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("after soft shade"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: scene_view,
					depth_slice: None,
					resolve_target: opaque_resolve,
					ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &depth_view,
					depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: if split || legacy_targets.is_some() || opaque_share { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
					stencil_ops: None,
				}),
				timestamp_writes: profile.pass("after soft shade"),
				occlusion_query_set: None,
			});
			// adornments and constraints' pieces take none of it, and opaque water none that is measured: drawn over themselves again
			pass.set_bind_group(0, opaque_group.as_ref().unwrap_or(&frame_group), &[]);
			let unshaded = |draw: &&DrawItem| if draw.water_mirrors { demote_water_mirrors } else { !draw.transparent && !draw.decal && (!draw.occludes || draw.water) };
			let unshaded: Vec<&DrawItem> = if gpu_driven.is_some() {
				prepared.draws.iter().filter(unshaded).filter(|draw| draw.in_frustum(&frustum)).collect()
			} else {
				visible_draws.iter().copied().filter(unshaded).collect()
			};
			for double_sided in [false, true] {
				draw_opaque(&mut pass, &mut unshaded.iter().copied().filter(|draw| draw.double_sided == double_sided), double_sided);
			}
			if !split {
				pass.set_bind_group(0, &frame_group, &[]);
				draw_transparent(&mut pass, true, true, &mut first_run.clone());
			}
		}
		spans.mark("main pass");
		// (the depth of field always has a layer of what blends, so the main pass kept its depth, before any Glass)
		for (target, nearest) in [(&field_depth, false), (&field_near_depth, true)] {
			let (Some(target), Some(single)) = (target, &scene_depth) else { continue };
			let (layout, pipeline) = self.pipelines.field_depth(nearest);
			let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("field depth"),
				layout,
				entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&depth_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(single) }],
			});
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("field depth"),
				color_attachments: &[],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: target, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
				timestamp_writes: profile.pass("field depth"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		// a window's world: the share of each pixel's samples its opaque parts cover (opaque_share.wgsl),
		// kept with the image
		let share_texture = opaque_share.then(|| {
			let texture = lease.texture(&wgpu::TextureDescriptor {
				label: Some("opaque share"),
				size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: OPAQUE_SHARE_FORMAT,
				usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			});
			lease.hand_out(&texture);
			let (layout, pipeline) = self.pipelines.opaque_share(samples > 1);
			let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("opaque share"),
				layout,
				entries: &[wgpu::BindGroupEntry { binding: (samples > 1) as u32, resource: wgpu::BindingResource::TextureView(&depth_view) }],
			});
			let target = texture.create_view(&Default::default());
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("opaque share"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &target,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("opaque share"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
			drop(pass);
			texture
		});
		if let Some(copy) = scene_copy.as_ref().filter(|_| has_glass) {
			if color_msaa_view.is_none() {
				encoder.copy_texture_to_texture(color.as_image_copy(), copy.as_image_copy(), wgpu::Extent3d { width: render_width, height: render_height, depth_or_array_layers: 1 });
			}
			let (view, resolve_target) = match &color_msaa_view {
				Some(msaa) => (msaa, Some(&color_view)),
				None => (&color_view, None),
			};
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("transparent"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target,
					ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &depth_view,
					depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: if legacy_targets.is_some() || !late_layers.is_empty() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
					stencil_ops: None,
				}),
				timestamp_writes: profile.pass("transparent"),
				occlusion_query_set: None,
			});
			pass.set_bind_group(0, &frame_group, &[]);
			draw_transparent(&mut pass, true, late_layers.is_empty(), &mut first_run.clone());
		}
		spans.mark("glass");
		// what blends, into its layers for the depth of field, the farthest-blurred first, depth-tested
		// against the scene (and the depth its cut-out parts write, kept from layer to layer)
		let steps: Vec<u8> = late_layers.iter().map(|(step, _, _)| *step).collect();
		let late_draws = layer_draws(&far_steps, transparent.len(), &steps);
		for (index, ((_, msaa, layer), draws)) in late_layers.iter().zip(&late_draws).enumerate() {
			let last = index + 1 == late_layers.len();
			let (view, resolve_target) = match msaa {
				Some(msaa) => (msaa, Some(layer)),
				None => (layer, None),
			};
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("late transparent"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &depth_view,
					depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: if legacy_targets.is_some() || !last { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
					stencil_ops: None,
				}),
				timestamp_writes: if index == 0 { profile.pass("late transparent") } else { None },
				occlusion_query_set: None,
			});
			pass.set_bind_group(0, &frame_group, &[]);
			draw_transparent(&mut pass, false, true, &mut draws.iter().copied());
		}
		spans.mark("late layers");
		if let Some((msaa, layer, _)) = &legacy_targets
			&& interleaved
		{
			let (view, resolve_target) = match msaa {
				Some(msaa) => (msaa, Some(layer)),
				None => (layer, None),
			};
			let mut below = color_view.clone();
			for (turn, run) in runs.iter().skip(1).enumerate() {
				let legacy = matches!(run, BlendRun::Legacy(_));
				{
					let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
						label: Some(if legacy { "legacy effects" } else { "blended after legacy effects" }),
						color_attachments: &[Some(wgpu::RenderPassColorAttachment {
							view,
							depth_slice: None,
							resolve_target,
							// legacy effects: no light, everything behind seen; what blends: transparent black
							ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: if legacy { 1.0 } else { 0.0 } }), store: wgpu::StoreOp::Store },
						})],
						// what blends may write its cut-outs' depth for what comes after it
						depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
						timestamp_writes: if turn == 0 { profile.pass("legacy effects") } else { None },
						occlusion_query_set: None,
					});
					pass.set_bind_group(0, &frame_group, &[]);
					match run {
						BlendRun::Legacy(range) => {
							for (_, item) in &transparent[range.clone()] {
								if let Blended::Legacy(draw) = item {
									self.draw_particles(&mut pass, &particle_view, draw, &prepared.particles, samples, true, gated_effects.as_ref());
								}
							}
						}
						BlendRun::Blended(range) => draw_transparent(&mut pass, false, true, &mut range.clone()),
					}
				}
				let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
					label: Some("legacy composite"),
					layout: &self.particles.composite_layout,
					entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&below) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(layer) }],
				});
				let out = &composites[turn % composites.len()];
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("legacy composite"),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
					depth_stencil_attachment: None,
					timestamp_writes: if turn == 0 { profile.pass("legacy composite") } else { None },
					occlusion_query_set: None,
				});
				pass.set_pipeline(if legacy { self.particles.composite() } else { self.particles.over() });
				pass.set_bind_group(0, &group, &[]);
				pass.draw(0..3, 0..1);
				drop(pass);
				below = out.clone();
			}
		} else if let Some((msaa, layer, composited)) = &legacy_targets {
			{
				let (view, resolve_target) = match msaa {
					Some(msaa) => (msaa, Some(layer)),
					None => (layer, None),
				};
				let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
					label: Some("legacy effects"),
					color_attachments: &[Some(wgpu::RenderPassColorAttachment {
						view,
						depth_slice: None,
						resolve_target,
						// no light, everything behind seen
						ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }), store: wgpu::StoreOp::Store },
					})],
					depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }), stencil_ops: None }),
					timestamp_writes: profile.pass("legacy effects"),
					occlusion_query_set: None,
				});
				pass.set_bind_group(0, &frame_group, &[]);
				for (_, draw) in &legacy_draws {
					self.draw_particles(&mut pass, &particle_view, draw, &prepared.particles, samples, true, gated_effects.as_ref());
				}
			}
			let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("legacy composite"),
				layout: &self.particles.composite_layout,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color_view) },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(layer) },
				],
			});
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("legacy composite"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: composited,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("legacy composite"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(self.particles.composite());
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		spans.mark("legacy");
		dof_passes.encode(&mut encoder, &profile);
		for (group, pipeline, target, step) in &bloom_steps {
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("bloom"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &bloom_views[*target],
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass(step),
				occlusion_query_set: None,
			});
			pass.set_pipeline(pipeline);
			pass.set_bind_group(0, group, &[]);
			pass.draw(0..3, 0..1);
		}
		if let Some((shared, group)) = &share {
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("background share"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: shared,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("background share"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(self.pipelines.get(Key::BackgroundShare));
			pass.set_bind_group(0, group, &[]);
			pass.draw(0..3, 0..1);
		}
		blur_passes.encode(&mut encoder, &profile);
		let past_view = highlights_uncut.then(|| bloom_target("past the cut", (width, height)));
		{
			let attachment = |view| {
				Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})
			};
			let attachments = [attachment(&output_view), past_view.as_ref().and_then(attachment)];
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("resolve"),
				color_attachments: &attachments[..1 + usize::from(past_view.is_some())],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("resolve"),
				occlusion_query_set: None,
			});
			pass.set_pipeline(self.pipelines.get(resolve_key));
			pass.set_bind_group(0, &resolve_group, &[]);
			pass.draw(0..3, 0..1);
		}
		// (under a colour correction the layer also tells Highlights how much of the picture still is what was cut: the handles over an
		// opaque one are drawn onto it as always, and into the layer for that)
		let layer = (finished_apart || highlights_uncut && !finished.is_empty()).then(|| lease.scratch(&output_desc));
		let layer_view = layer.as_ref().map(|layer| layer.create_view(&Default::default()));
		let onto = (!finished.is_empty() && !finished_apart).then_some(&output_view);
		for (view, load) in onto.map(|view| (view, wgpu::LoadOp::Load)).into_iter().chain(layer_view.as_ref().map(|view| (view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)))) {
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("handles over the picture"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
				})],
				depth_stencil_attachment: None,
				timestamp_writes: profile.pass("handles over the picture"),
				occlusion_query_set: None,
			});
			pass.set_bind_group(0, &frame_group, &[]);
			for (_, draw) in &finished {
				pass.set_pipeline(self.pipelines.finished(draw.decal, draw.double_sided));
				self.draw_decal(&mut pass, groups, draw);
			}
		}
		if let Some(layer) = layer.as_ref().filter(|_| finished_apart) {
			let laid = last_output();
			let laid_view = laid.create_view(&Default::default());
			self.composite_overlay_layer(&mut encoder, &output_view, layer, &laid_view, &profile);
			(output, output_view) = (laid, laid_view);
		}
		spans.mark("post");
		// ViewRequest::texture: the image stays on the GPU, without what is composited after a readback
		let keep = request.texture;
		let material = |draw: &DrawItem| groups.get(&draw.material).cloned().unwrap_or_else(|| self.material_group(&draw.material));
		let cutouts = highlights::Cutouts { device, pipelines: &self.pipelines, material: &material };
		let highlight_mask = if gpu_highlighted.is_some() { None } else { prepared.highlights.as_ref().map(|prepared_highlights| highlights::encode_mask(device, &mut encoder, self.id_pipelines(), prepared_highlights, &frame_group, &prepared.draws, &cutouts, width, height, &profile)) };
		if let Some(prepared_highlights) = gpu_highlighted {
			// (a kept image's go into the texture that goes out, or, with AlwaysOnTop GUIs to lay over them, a scratch target)
			let highlighted = if !keep || kept_overlay.is_some() {
				lease.scratch(&output_desc)
			} else {
				let kept = lease.texture(&output_desc);
				lease.hand_out(&kept);
				kept
			};
			let highlighted_view = highlighted.create_view(&Default::default());
			let composite = self.highlight_composite.get_or_init(|| {
				let _making = pipelines::making(&self.gpu.pipelines_made, &"highlight composite");
				highlights::GpuComposite::new(device, self.gpu.pipeline_cache.as_ref())
			});
			let [past, handles] = [&past_view, &layer_view].map(|view| view.as_ref().unwrap_or(&self.defaults.no_bloom));
			composite.encode(lease, &mut encoder, self.id_pipelines(), prepared_highlights, &frame_group, &prepared.draws, &cutouts, (&output_view, past, handles, &highlighted_view), (width, height), &profile);
			// (nothing reads the picture without them any more: an AlwaysOnTop GUI's passes take its texture)
			lease.release(&output);
			(output, output_view) = (highlighted, highlighted_view);
		}
		// Without CPU Highlights between the scene and AlwaysOnTop GUIs, these are drawn on the GPU, so
		// that video frames keep the compact GPU NV12 readback path.
		let gui_layer = if keep {
			// (its AlwaysOnTop GUIs laid over its Highlights, into the texture that goes out)
			if let Some(overlay) = &kept_overlay {
				let kept = lease.texture(&output_desc);
				lease.hand_out(&kept);
				let kept_view = kept.create_view(&Default::default());
				self.composite_overlay_layer(&mut encoder, &output_view, overlay, &kept_view, &profile);
				(output, output_view) = (kept, kept_view);
			} else if !guis_apart {
				self.draw_gui_overlays(&mut encoder, lease, prepared, view_guis, &camera, (width, height), (&output_view, wgpu::LoadOp::Load), &profile);
			}
			None
		} else if !guis_apart {
			self.draw_gui_overlays(&mut encoder, lease, prepared, view_guis, &camera, (width, height), (&output_view, wgpu::LoadOp::Load), &profile);
			None
		} else if highlight_mask.is_none() {
			if let Some((composited, composited_view)) = self.composite_gui_overlays_gpu(&mut encoder, lease, prepared, view_guis, &camera, &output_view, width, height, &profile) {
				output = composited;
				output_view = composited_view;
			}
			None
		} else {
			self.encode_gui_overlays(&mut encoder, lease, prepared, view_guis, &camera, width, height, &profile)
		};
		let part_ids = (request.ids && !keep).then(|| {
			let mut ids = vec![0u32; prepared.instance_count.max(1)];
			for (part, draw) in prepared.part_draws.iter().enumerate() {
				if let Some((instance, _)) = draw {
					ids[*instance as usize] = part as u32 + 1;
				}
			}
			let id_pipelines = self.id_pipelines();
			let (group, _) = id_pipelines.bind_group(device, &ids);
			ids::encode_part_ids(device, &mut encoder, id_pipelines, (&frame_group, &group), &prepared.draws, (width, height), &profile)
		});
		let layers = (request.layers && !keep).then(|| self.encode_view_layers(scene, prepared, &mut encoder, &frame_group, (width, height), &profile));
		let bytes_per_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let readback_size = bytes_per_row as u64 * height as u64;
		// Highlights (but under a colour correction) and the AlwaysOnTop GUIs over them finish on the CPU; convert their fully composited RGBA there.
		let compact_size = (width as u64 * height as u64 * 3 / 2).next_multiple_of(4);
		let compact = video.filter(|_| !keep && highlight_mask.is_none() && gui_layer.is_none() && compact_size <= device.limits().max_storage_buffer_binding_size as u64);
		let nv12 = compact.map(|video| self.nv12.get_or_init(|| {
			let _making = pipelines::making(&self.gpu.pipelines_made, &"video NV12");
			nv12::Conversion::new(device, self.gpu.pipeline_cache.as_ref())
		}).encode(&mut encoder, lease, &output_view, (width, height), video.flatten, &profile));
		let readback = (!keep && compact.is_none_or(|video| video.rgba)).then(|| {
			let readback = lease.empty_buffer("readback", wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, readback_size);
			encoder.copy_texture_to_buffer(
				wgpu::TexelCopyTextureInfo { texture: &output, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
				wgpu::TexelCopyBufferInfo {
					buffer: &readback,
					layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(height) },
				},
				wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
			);
			readback
		});
		spans.mark("output");
		let profile_readback = profile.resolve(device, &mut encoder);
		let submission = if let Some(shadow_encoder) = shadow_encoder {
			// the shadows' command buffer finished beside the frame's on another thread, unless a live view's kept maps drew
			// few casters again (kept_shadows::SplitLight): then finishing it here takes less than handing it over
			let shadows_apart = shadowed && kept_frame.as_ref().is_none_or(|frame| !frame.split() || frame.shadow_draws() >= SHADOWS_FINISHED_APART);
			let (shadow_commands, commands) = if shadows_apart && rayon::current_thread_index().is_none() {
				// (handed to the pool alone: a rayon::join from outside it hands both over and waits on its latch for
				// both, this thread idle while the frame's buffer finishes on another)
				let (sender, receiver) = std::sync::mpsc::sync_channel(1);
				rayon::spawn(move || {
					let started = Instant::now();
					let finished = shadow_encoder.finish();
					let _ = sender.send((finished, started.elapsed()));
				});
				let commands = encoder.finish();
				let (shadow_commands, shadows_took) = receiver.recv().expect("the shadows' command buffer finishes");
				spans.note_more(|| format!(", shadows finished in {:.2} ms beside", shadows_took.as_secs_f64() * 1000.0));
				(shadow_commands, commands)
			} else if shadows_apart {
				let ((shadow_commands, shadows_took), commands) = rayon::join(
					|| {
						let started = Instant::now();
						(shadow_encoder.finish(), started.elapsed())
					},
					|| encoder.finish(),
				);
				spans.note_more(|| format!(", shadows finished in {:.2} ms beside", shadows_took.as_secs_f64() * 1000.0));
				(shadow_commands, commands)
			} else {
				(shadow_encoder.finish(), encoder.finish())
			};
			spans.mark("finish");
			self.gpu.submit([shadow_commands, commands])
		} else {
			let commands = encoder.finish();
			spans.mark("finish");
			self.gpu.submit([commands])
		};
		if let Some(frame) = kept_frame {
			frame.commit();
		}
		if let Some(capture) = capture {
			capture.end();
		}
		for PendingShadows { key, maps, textures } in publish {
			if self.shadows.insert(prepared.casters(), key, maps, textures.clone(), &self.reuse) {
				for texture in &textures {
					lease.hand_out(texture);
				}
			}
		}
		spans.mark("submit");
		profile.report(&self.gpu, submission, profile_readback, width, height);
		stats.draw_ms += draw_start.elapsed().as_secs_f64() * 1000.0;
		spans.print("view");
		if let Some(buffer) = &readback {
			// Render targets can be reused after submission; the staging buffer stays out until read.
			lease.forget_buffer(buffer);
		}
		if let Some(readback) = &nv12 {
			lease.forget_buffer(&readback.buffer);
		}
		let readback = readback.map(|buffer| ids::Readback { buffer, bytes_per_row });
		let highlight = highlight_mask.zip(prepared.highlights.as_ref().map(|highlight| highlight.styles.clone()));
		let image = ViewImage { width, height, rgba: Vec::new(), texture: keep.then_some(output), opaque_share: share_texture, camera, ids: None, depth: None, layers: None, lod: None };
		Ok(PendingView::new(self, image, submission, readback, highlight, gui_layer, part_ids).with_layers(layers).with_video(nv12, video.is_some_and(|video| video.flatten)))
	}
}

/// How large the moon is without a Sky, as a share of a Sky's default MoonAngularSize (11 degrees). Fitted on the whole disc of four
/// recorded scenes without a Sky from 18.2 to 6.2 o'clock (the scene board's sun/fuzz-10, -21, -25 and atmosphere-toward-sun-6.2):
/// against 0.963, which edges read to a pixel of 350 had given, it is 0.142 % smaller, 0.127 to 0.153 % in the four. In a scene
/// with a Sky (sky/fuzz-16) the same fit gives the size its MoonAngularSize says to 0.001 %.
const MOON_WITHOUT_SKY: f32 = 0.9617;

/// The sun's and the moon's discs for the sky pass (shaders/sky.wgsl).
#[doc(hidden)]
pub struct CelestialBodies {
	/// Direction and the tangent of half the angular size; w 0 when not drawn
	#[doc(hidden)]
	pub sun: [f32; 4],
	#[doc(hidden)]
	pub moon: [f32; 4],
	/// x the sun's weight, y the moon's
	weights: [f32; 4],
	#[doc(hidden)]
	pub sun_texture: Option<Arc<GpuTexture>>,
	moon_texture: Option<Arc<GpuTexture>>,
}

impl Renderer {
	/// The sun down to just under the horizon and the moon at every hour, faint by day, when the Sky shows them (CelestialBodiesShown; without a
	/// Sky, Studio's default sky shows both). None in a ViewportFrame's world: its Sky is "a cubemap for
	/// reflections, in which case only the Sky object's six Skybox[…] properties are used" (the ViewportFrame
	/// class page), so the sun and moon and their images are neither drawn nor loaded there.
	#[doc(hidden)]
	pub fn celestial_bodies(&self, lighting: &crate::scene::Environment, missing: &mut Vec<String>) -> CelestialBodies {
		let mut bodies = CelestialBodies { sun: [0.0; 4], moon: [0.0; 4], weights: [0.0; 4], sun_texture: None, moon_texture: None };
		let sky = lighting.sky.clone().unwrap_or_default();
		if !sky.celestial_bodies_shown || lighting.viewport.is_some() {
			return bodies;
		}
		let optional = lighting.default_sky_unused();
		let image = |uri: &str| match self.sky_stream() {
			Some(stream) => stream.image(self, uri, TextureUse::Color),
			None => self.load_whole(uri, TextureUse::Color),
		};
		let mut load = |uri: &str| match image(uri) {
			Err(error) if error.is::<streaming::Pending>() => None,
			Ok(texture) => Some(texture),
			Err(error) => {
				if !optional {
					missing.push(format!("{error:#}"));
				}
				None
			}
		};
		let sun = environment::sun_direction(lighting.clock_time, lighting.geographic_latitude);
		let sun_shown = environment::sun_disc(sun.y);
		if sun_shown > 0.0 && sky.sun_angular_size > 0.0 {
			bodies.weights[0] = sun_shown * match lighting.drawn_atmosphere() {
				Some(atmosphere) => {
					let haze = environment::AtmosphereSky::new(&atmosphere, [Vec3::ZERO; 6], (sun, Vec3::ONE), lighting.brightness, Vec3::ONE).haze(sun);
					SUN_ATMOSPHERE_WEIGHT * lighting.brightness.max(0.0) * (1.0 - SUN_HAZE_LOSS * haze)
				}
				None => SUN_WEIGHT,
			};
			bodies.sun = [sun.x, sun.y, sun.z, (sky.sun_angular_size.min(BODY_WIDEST) * 0.5).to_radians().tan()];
			bodies.sun_texture = load(&sky.sun_texture);
		}
		let moon = environment::moon_direction(lighting.clock_time, lighting.geographic_latitude);
		let moon_size = if lighting.sky.is_some() { sky.moon_angular_size } else { sky.moon_angular_size * MOON_WITHOUT_SKY };
		if moon_size > 0.0 {
			bodies.weights[1] = moon_weight(lighting);
			bodies.moon = [moon.x, moon.y, moon.z, (moon_size.min(BODY_WIDEST) * 0.5).to_radians().tan()];
			bodies.moon_texture = load(&sky.moon_texture);
		}
		bodies
	}
}

/// The resolve's tone curve: 1 the default one, 2 ColorGradingEffect's Retro (TonemapperPreset 1;
/// the last enabled effect's preset counts; tone-retro). Lighting.Technology Compatibility takes the default one: Studio
/// draws a Compatibility place as the Voxel place it migrates to (the scene board's yard and technology Compatibility
/// scenes against Studio's edit view 0.751.0.7511587, two takes each: 2.7 and 3.1 % of pixels more than 4/255 off without
/// the Retro curve, 88.7 and 99.7 % with it; Studio's Compatibility and Voxel yards identical), where only our automation
/// tool's client drew it through Retro.
fn tone_curve(environment: &crate::scene::Environment) -> f32 {
	let preset = environment.effects.iter().rev().find_map(|effect| match effect {
		crate::scene::environment::PostEffect::ColorGrading { tonemapper } => Some(*tonemapper),
		_ => None,
	});
	if preset == Some(1) { 2.0 } else { 1.0 }
}

/// The share of ColorShift_Bottom's light that is drawn under GlobalShadows, where the documentation calls it "very hard to
/// identify". Measured: the recorded lighting cases with ColorShift_Bottom red and green (recorded_lighting_tests.rs; our own
/// automation tool's recordings, Studio 0.751.0.7511587) show faces turned from the sun 0.6 of 255 off the same faces without
/// it, where 0.1 drew them 8 to 10 too bright; shares of 0 and 0.005 both put every point within 1. The scene board's three
/// ColorShift_Bottom scenes draw 12 % fewer pixels past its rule with 0.005. Its strength without GlobalShadows stays OUR OWN
/// CHOICE (as much light as the sun gives the faces towards it): the documentation gives none (docs/rendering.md, "Choices of
/// our own").
const COLOR_SHIFT_BOTTOM_SHADOWED: f32 = 0.005;

/// Every ColorCorrectionEffect as one: Brightness, Contrast and Saturation added, TintColor (as it is,
/// on the shown values) multiplied (post-color "two", "two-tints"; shaders/resolve.wgsl). Returns
/// ([brightness, contrast, saturation, on], [tint, 1]).
fn color_correction(environment: &crate::scene::Environment) -> ([f32; 4], [f32; 4]) {
	let mut correction = [0.0f32; 4];
	let mut tint = Vec3::ONE;
	for effect in &environment.effects {
		if let crate::scene::environment::PostEffect::ColorCorrection { brightness, contrast, saturation, tint: color } = effect {
			correction[0] += brightness;
			correction[1] += contrast;
			correction[2] += saturation;
			correction[3] = 1.0;
			tint *= *color;
		}
	}
	(correction, [tint.x, tint.y, tint.z, 1.0])
}

impl Renderer {
	/// A part's textures (SurfaceAppearance, MeshPart.TextureID, else its MaterialVariant or the
	/// built-in material's pack), how they apply, and its shading parameters.
	/// In a recording of play (Scene::play), a part whose SurfaceAppearance has a map that cannot be
	/// loaded, as a running game draws it: without the appearance's maps, in one flat grey under the
	/// appearance's Color, whatever the part's own Color and material (a playtest 2026-10-16 logs
	/// "Unable to generate ... due to some of the textures being unavailable"; edit mode hides the part).
	/// Measured in a Roblox client (0.747, quality 21): a missing or refused ColorMap or MetalnessMap
	/// alike, grey, red, white and dark parts all at a Color of 0.49 under flat light and the sun, a
	/// green-tinted appearance at 0.49 times its tint, Plastic, SmoothPlastic, Brick and Wood within a
	/// few levels, Neon without its glow, Transparency kept. The part to draw instead and why.
	fn unplayable_part(part: &Part, appearance: &crate::scene::SurfaceAppearance, error: &str) -> (Part, String) {
		const UNGENERATED_GREY: f32 = 0.49;
		// Enum.Material.SmoothPlastic: lit as a part with an appearance is, with no material texture
		const SMOOTH_PLASTIC: u32 = 272;
		let mut plain = part.clone();
		plain.color = UNGENERATED_GREY * appearance.color;
		plain.material = SMOOTH_PLASTIC;
		plain.material_variant.clear();
		plain.surface_appearance = None;
		(plain, format!("{}: {error} (its SurfaceAppearance cannot be generated: drawn in flat grey under its tint, as a running game does)", part.path))
	}

	/// Why one of `variant`'s maps, an asset id, will not load, when the asset store has Roblox's answer for good
	/// ([`refused_for_good`]): the map's failure as [`Renderer::bind_material`] reports it. `None` for a map that loads,
	/// and one that failed offline, before it was downloaded, timed out or was rate limited: a client draws the variant in
	/// its whole colour until it has the answer. Its maps load through the texture cache the part's material binds them
	/// from, once.
	fn variant_refused(&self, variant: &crate::scene::MaterialVariant, stand_ins: Option<&ClipStandIns>) -> Option<String> {
		// (the colour, normal and roughness maps by the keys the part's material binds them by)
		let [color, normal] = [&variant.color_map, &variant.normal_map].map(|map| map.as_deref().map(texels::material_key));
		let roughness = variant.roughness_map.as_deref().map(|map| texels::rough_key(variant.normal_map.as_deref(), variant.metalness_map.as_deref(), map));
		let maps = [
			(&variant.color_map, color, TextureUse::Color),
			(&variant.normal_map, normal, TextureUse::Normal),
			(&variant.metalness_map, None, TextureUse::Scalar),
			(&variant.roughness_map, roughness, TextureUse::Scalar),
			(&variant.emissive_mask, None, TextureUse::Color),
		];
		maps.into_iter().find_map(|(uri, key, usage)| {
			let uri = uri.as_deref()?;
			if !matches!(r_object_assets::ContentId::parse(uri), Ok(r_object_assets::ContentId::Asset { .. })) {
				return None;
			}
			let error = self.load_texture_in(key.as_deref().unwrap_or(uri), usage, stand_ins).err()?;
			refused_for_good(&self.assets.local_only().fetch(uri).err()?).then(|| format!("{error:#}"))
		})
	}

	#[doc(hidden)]
	pub fn part_material(&self, part: &Part, materials: &Materials, missing: &mut Vec<String>, stand_ins: Option<&ClipStandIns>, streaming: Option<streaming::FrameMaps<'_>>) -> PartMaterial {
		// a SurfaceAppearance turns Neon's glow off: the part is lit as Plastic is, in its appearance's
		// maps (particle-sa-blend: an effect's dark gray Neon cones in an orange appearance read exactly as
		// their Plastic copy, at Transparency 0 and 0.1, in AlphaMode Transparency and Overlay, white Neon
		// as a lit gray; r-object drew them at 4-5 times that light)
		// and so is Glass: it neither bends nor tints what is behind it, its Transparency and its mesh's vertex alpha
		// fade it as Plastic's do (DrawItem::with_glass: the one thing of Glass it keeps is its place in the order)
		let head_material = classic_head_material(part);
		let shading_material = if matches!(part.material, materials::NEON | materials::GLASS) && part.surface_appearance.is_some() {
			materials::PLASTIC
		} else if let Some(material) = head_material {
			material
		} else if plain_file_mesh(part) {
			materials::SMOOTH_PLASTIC
		} else {
			part.material
		};
		let mut params = if head_material == Some(materials::GLASS) { materials::HEAD_GLASS } else { materials::params(shading_material) };
		if crate::scene::terrain::is_grass(part) {
			(params.roughness, params.f0) = (1.0, 0.0);
		}
		let mut material = PartMaterial {
			local_appearance: false,
			streaming: false,
			key: MaterialKey::default(),
			flags: 0,
			params,
			studs_per_tile: materials::BUILT_IN_STUDS_PER_TILE,
			emissive: Vec3::ZERO,
			offset: [0.0; 2],
			noise_offset: [0.0; 2],
			noise_frequency: materials::VARIANT_ORGANIC_NOISE,
			normal_strength: 1.0,
			normal_falloff: (1.0, 0.0),
			albedo: 1.0,
			own_color: [0.0, 1.0],
			far: [0.0; 2],
			detail: None,
			pack_proofs: Vec::new(),
			varied: false,
		};
		if params.shading == materials::SHADING_FORCEFIELD {
			// its mesh's texture shows as a band of its values alone (mesh.wgsl `forcefield_band`), in the part's colour
			if let Some(texture) = part.forcefield_texture() {
				material.key.color = Some(texels::image_key(texture));
				material.flags |= TEX_COLOR;
			}
			return material;
		}
		// Reject the whole pack before any of its maps can load or stream. Keep the appearance on the part
		// so its own TextureID, material and reflectance stay covered.
		if let Some((name, uri)) = part.surface_appearance.as_ref().and_then(texture_pack::local_appearance_map) {
			missing.push(format!("{}: SurfaceAppearance.{name} uses local asset '{uri}', unsupported in a texture pack (drawn without its maps)", part.path));
			material.local_appearance = true;
			material.params = materials::params(materials::SMOOTH_PLASTIC);
			// The highlight in Studio 0.751 play matches an empty appearance's, wider than bare SmoothPlastic's.
			material.params.roughness = materials::SA_DEFAULT_ROUGHNESS;
			return material;
		}
		let waiting = |uri: &str| streaming.is_some_and(|(maps, _)| maps.pack_pending(self, uri));
		if let Some(pack) = part.surface_appearance.as_ref().and_then(|appearance| appearance.texture_pack.as_ref())
			&& waiting(pack)
		{
			material.streaming = true;
			return material;
		}
		let composite_key = part.composite.as_ref().map(composite::key).filter(|key| {
			if self.surface_stream().is_some() && streaming.is_some_and(|(maps, held)| maps.pending(self, key, TextureUse::Color, held)) {
				material.streaming = true;
				return false;
			}
			self.composite_loads(key, &part.path, missing, stand_ins)
		});
		let appearance = part.surface_appearance.as_ref().map(|appearance| {
			let maps = [&appearance.color_map, &appearance.normal_map, &appearance.metalness_map, &appearance.roughness_map, &appearance.emissive_mask];
			with_read_maps(appearance, maps, |own| [&mut own.color_map, &mut own.normal_map, &mut own.metalness_map, &mut own.roughness_map, &mut own.emissive_mask], &part.path, missing)
		});
		let mut pack_proofs: Vec<(String, resources::StampProof)> = Vec::new();
		let mut pack_or = |pack: Option<&String>, maps: [Option<String>; 5]| -> [Option<String>; 5] {
			// the per-map properties win; a published pack fills in when they are all empty
			if maps.iter().any(Option::is_some) {
				return maps;
			}
			match pack.map(|uri| (uri, self.texture_pack(uri))) {
				Some((uri, Ok(pack))) => {
					if names_local_file(uri) {
						pack_proofs.push((uri.clone(), pack.proof.clone()));
					}
					pack_maps(&pack)
				}
				Some((_, Err(error))) => {
					missing.push(format!("{}: {error:#}", part.path));
					maps
				}
				None => maps,
			}
		};
		if let Some(appearance) = &appearance {
			// its maps one by one, a published pack's where it names none of its own
			{
				let [color, normal, metalness, roughness, pack_emissive] =
					pack_or(appearance.texture_pack.as_ref(), [appearance.color_map.clone(), appearance.normal_map.clone(), appearance.metalness_map.clone(), appearance.roughness_map.clone(), None]);
				let emissive = appearance.emissive_mask.as_ref().and_then(|mask| pack_emissive.or_else(|| Some(texels::mask_key(mask))));
				// an uploaded normal map of its own lies in the blocks a material's does
				// (texels::tests `a_surface_appearance_s_normal_map_is_kept_as_a_materials`)
				let normal = appearance.normal_map.as_deref().map(texels::material_key).or(normal);
				// and a roughness map beside it widens by the relief it loses with distance (`lost_relief_widens_a_shine_as_recorded`)
				let widened = appearance.roughness_map.as_deref().map(|map| texels::appearance_rough_key(appearance.normal_map.as_deref(), map));
				let roughness = widened.or(roughness);
				let key = |map: Option<String>| if appearance.pixelated { map.map(|map| texels::raw_key(&map)) } else { map };
				let [color, normal, metalness, roughness, emissive] = [color, normal, metalness, roughness, emissive].map(key);
				// a mask image glows by its red channel alone, as a pack's third layer holds it (sa-emission-sweep:
				// the portal atlas, red 55 and blue 191 on average, glows gray under a white map, Studio 109 against
				// r-object's 116 / 39 / 211; a uniform (76, 18, 30) image as one of 76)
				if emissive.is_some() {
					material.flags |= TEX_EMISSIVE_RED;
				}
				material.key = MaterialKey { color, normal, metalness, roughness, emissive, clamped: false };
				// its normal map runs from -1 at 0 to 1 at 255, uploaded or an EditableImage, where a MaterialVariant's 127 is no slope
				// (direct_light_tests `a_surface_appearance_s_flat_byte_leans_by_half_a_step`)
				if material.key.normal.is_some() {
					material.flags |= TEX_PACK_NORMAL;
					material.normal_strength = materials::SURFACE_APPEARANCE_RELIEF;
				}
				if material.key.color.is_some() {
					// sRGB like the material maps (close-up comparisons: within 8 of 255 on 78 % of
					// a ship exterior's pixels instead of 70 %, 92 % instead of 88 % on a character);
					// EditableImage snapshots decode with the square (fixtures/vertex-colour-maps.luau:
					// saov-tan 0.615 / 0.347 / 0.156 against 0.621 / 0.350 / 0.155 squared, 0.586 /
					// 0.309 / 0.129 sRGB)
					material.flags |= TEX_COLOR;
					if !material.key.color.as_deref().is_some_and(is_editable_image_uri) {
						material.flags |= TEX_SRGB;
					}
				}
			}
			// the mask glows as a MaterialVariant's does (materials::VARIANT_EMISSION), in the appearance's
			// colour (its map and Color, squared) rather than the part's (sa-emission, in darkness: masks of
			// 255, 130 and 76 at strength 1 on a white map emit 1.937, 0.98 and 0.58, strength 0.5 0.966, a
			// tint (1, 0.5, 0.25) as stored, Color (1, 0.5, 0.25) squared, a map of 130 decoded with the sRGB
			// curve 0.434; a gray part under the white map as a white one)
			if appearance.emissive_mask.is_some() {
				// in AlphaMode Overlay and TintMask the shader takes Color with the overlaid or tinted colour
				// (mesh.wgsl)
				let color = if matches!(appearance.alpha_mode, 0 | 2) && material.key.color.is_some() { Vec3::ONE } else { linear(appearance.color) };
				material.emissive = color * appearance.emissive_tint * appearance.emissive_strength * materials::VARIANT_EMISSION;
			}
			if appearance.pixelated && material.key.color.is_some() {
				material.flags |= TEX_PIXELATED;
			}
			if material.key.color.is_some() {
				material.flags |= match appearance.alpha_mode {
					0 => TEX_ALPHA_OVERLAY,
					1 => TEX_ALPHA_TRANSPARENCY,
					2 => TEX_ALPHA_TINTMASK,
					_ => 0,
				};
			}
			// without a roughness map it reflects as at 127 / 255, a TexturePack's own constant where it
			// has no roughness map, not as its part material (sa-sun sa_nomap on a Plastic MeshPart: log
			// ratio rms 0.087 over 20 bins at 0.498, 0.38 at Plastic's 0.6)
			if material.key.roughness.is_none() {
				material.params.roughness = materials::SA_DEFAULT_ROUGHNESS;
			}
		} else if let Some(key) = composite_key {
			// a dressed character's body part draws its composited texture: the body colours under
			// the pants, shirt and T-shirt, a colour texture (decoded with a square), read without anisotropy as a
			// MeshPart's own is; without it (a template failed) the body colour
			material.key.color = Some(key);
			material.flags |= TEX_COLOR | TEX_ALPHA_OVERLAY | TEX_ISOTROPIC;
		} else if let Some(texture) = &part.texture {
			material.key.color = Some(texels::image_key(texture));
			// a MeshPart's or SpecialMesh's texture replaces its colour, Color showing nowhere (a MeshPart's
			// vertex colours tint it: TEX_VERTEX_TINT); its alpha is the part's coverage only past
			// OPAQUE_TRANSPARENCY (TEX_ALPHA_IGNORED, by instance)
			// decoded with the square, not sRGB (studio-automation sim-84ee404, maps3 meshtex: notes/materials.md "Sharpness and relief")
			material.flags |= TEX_COLOR;
		} else if in_draw::shows_material(part) {
			// material textures: the part's MaterialVariant (or the base material's override), else
			// the built-in material's maps; the colour map's texels sRGB-encoded
			let variant = materials.variant(part.material, &part.material_variant).map(|variant| {
				let maps = [&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask];
				with_read_maps(variant, maps, |own| [&mut own.color_map, &mut own.normal_map, &mut own.metalness_map, &mut own.roughness_map, &mut own.emissive_mask], &part.path, missing)
			});
			let variant = variant.as_deref();
			material.varied = variant.is_some();
			// (what the variant's colour map's alpha does: set with the map)
			let mut variant_alpha = 0;
			// a variant shades as its maps make it, whatever its base material: without a roughness map at 127 / 255 (the
			// constant layer a client gives the pack it makes of a variant's maps, as a SurfaceAppearance's), without a
			// metalness map not metal. A Roblox client 0.747 draws a cube of a variant on Metal exactly as on Plastic, Wood,
			// Brick, Concrete or Fabric, with maps or without (the scene board's material-variants, every pixel within the
			// client's own noise); r-object drew the Metal ones as metal, darker and bluer in the shade (up to 42 of 255). With a
			// colour map, 127 / 255 draws the board's variants closest (0.35, 0.42, 0.6-1.0 all further: Organic's share
			// of pixels past the client's noise 0.159 / 0.119 / 0.142-0.300 against 0.078)
			if variant.is_some() && params.shading == materials::SHADING_STANDARD {
				material.params.roughness = materials::SA_DEFAULT_ROUGHNESS;
				material.params.metalness = 0.0;
			}
			let local = variant.is_some_and(texture_pack::variant_unloadable);
			// (a live frame never waits for the store's answer: its maps stream in, the variant drawn whole meanwhile)
			let unaskable = variant.and_then(variant_unaskable);
			let refused = if unaskable.is_some() {
				unaskable
			} else if local || streaming.is_some() || !self.assets.allows_fetches() || !variant_refused_maps() {
				None
			} else {
				// (a terrain's older picture is the place's own, no pack a client makes of a MaterialVariant's maps: what it has, it shows)
				variant.filter(|_| old_materials::laid(part.material, &part.material_variant).is_none()).and_then(|variant| self.variant_refused(variant, stand_ins))
			};
			let maps = if local || refused.is_some() {
				// a map that is a local file a client never loads, or an asset id it can't ask for or Roblox will not give, and then makes no
				// pack of the variant's maps: it draws the part without any of them, in its colour at half
				// (materials::VARIANT_UNLOADED_ALBEDO names the recordings: a local ColorMap, an id that does not exist,
				// and a NormalMap that never loads with no ColorMap, draw alike)
				missing.extend(refused);
				material.albedo = materials::VARIANT_UNLOADED_ALBEDO;
				[None, None, None, None, None]
			} else if let Some(variant) = variant {
				material.studs_per_tile = variant.studs_per_tile.max(1e-3);
				if variant.pattern == 1 {
					material.flags |= TEX_ORGANIC;
				}
				// (a terrain's picture without the 2022 materials: its colour moves the map's, scene::terrain::old_materials)
				if let Some(laid) = old_materials::laid(part.material, &part.material_variant) {
					variant_alpha = TEX_TERRAIN_SHIFT;
					material.noise_offset = laid;
				}
				// the mask glows in the part colour times EmissiveTint (as stored) and EmissiveStrength
				// (materials::VARIANT_EMISSION)
				material.emissive = linear(part.color) * variant.emissive_tint * variant.emissive_strength * materials::VARIANT_EMISSION;
				// MaterialVariant.AlphaMode "determines how the alpha channel of the MaterialVariant.ColorMap is used", each mode as
				// Enum.AlphaMode says: Overlay lays the map over the part's colour by its alpha, Transparency takes it as the surface's
				// opacity, TintMask as how much of the part's colour tints it, and Opaque, the default, "ignores the ColorMap alpha
				// channel and assumes an opacity value of 1 everywhere"
				// (docs https://create.roblox.com/docs/reference/engine/classes/MaterialVariant#AlphaMode)
				if variant.color_map.is_some() {
					match variant.alpha_mode {
						0 => {
							variant_alpha = TEX_ALPHA_OVERLAY;
							// the glow takes the overlaid colour (mesh.wgsl)
							material.emissive = variant.emissive_tint * variant.emissive_strength * materials::VARIANT_EMISSION;
						}
						1 => variant_alpha = TEX_ALPHA_TRANSPARENCY,
						2 => variant_alpha = TEX_ALPHA_TINTMASK,
						_ => {}
					}
				}
				// Studio draws a variant's maps and only those, whatever its TexturePack (variant-pack: a pack alone draws
				// the plain part, a pack next to another colour map that map, a pack's emissive map nothing without the
				// variant's mask)
				let roughness = variant.roughness_map.as_deref().map(|map| texels::rough_key(variant.normal_map.as_deref(), variant.metalness_map.as_deref(), map));
				let [color, normal] = [&variant.color_map, &variant.normal_map].map(|map| map.as_deref().map(texels::material_key));
				[color, normal, variant.metalness_map.clone(), roughness, variant.emissive_mask.clone()]
			} else if part.material == 256 && drawn_composited(part) {
				// a Humanoid's composited Plastic body part shows no Plastic texture (humanoid-parts: R6 "Torso"
				// has no grain under a low sun, high-pass 0.21 against a "Block" beside it 6.70; R15's
				// MeshPart limbs in the R15 compare); other materials keep theirs ("Left Arm" in Brick)
				[None, None, None, None, None]
			} else if let Some(textures) = materials::part_textures(&part.class, part.material, &part.material_variant, materials.use_2022) {
				material.studs_per_tile = textures.studs_per_tile;
				// (a terrain's maps lie by its vertices: scene::terrain::layers)
				let on_terrain = part.class == "Terrain";
				if textures.random_offset && !on_terrain {
					material.offset = materials::texture_start(&textures, start_size(part), part.seed);
				}
				if textures.wang && self.defaults.wang_missing.is_none() {
					material.flags |= TEX_WANG;
				}
				// (a terrain has no larger copy: on the scene board's block of Cobblestone, studio-automation not-emulated/terrain-Cobblestone,
				// the map's contrast fell to 0.914 of Roblox's at 10 studs and to 0.835 at 18 with it, where its share leaves 0.917 and 0.854)
				if let Some(far) = textures.far.filter(|_| !on_terrain) {
					material.far = [far.scale, 1.0 / far.depth];
				}
				// Foil's: its normal map's (a negative scale; mesh.wgsl)
				if let Some(far) = textures.normal_far {
					material.far = [-far.scale, 1.0 / far.depth];
				}
				if let Some(frequency) = textures.organic.filter(|_| !on_terrain) {
					material.flags |= TEX_ORGANIC;
					// Leather and Plaster: frequency 0 and no random offsets (materials::ORGANIC_FIXED)
					if textures.random_offset {
						material.noise_offset = materials::noise_start(&textures, start_size(part), part.seed);
					}
					material.noise_frequency = frequency;
					// offsets measured from a Studio capture, for seeded comparisons
					if let Some([noise_u, noise_v, texture_u, texture_v]) = measured_organic_offsets().get(part.path.rsplit('.').next().unwrap_or_default()) {
						material.noise_offset = [*noise_u, *noise_v];
						material.offset = [*texture_u, *texture_v];
					}
				}
				let [color, normal, metalness, roughness] = textures.maps.map(|map| map.map(|id| format!("rbxassetid://{id}")));
				// CrackedLava's cracks glow in the part's colour, whatever the light (texels::LAVA_GLOW)
				let maps_that_glow = color.as_deref().zip(roughness.as_deref()).filter(|_| materials::glows(&part.class, part.material));
				let glow = maps_that_glow.map(|(color, roughness)| texels::lava_key(color, roughness));
				if glow.is_some() {
					material.emissive = linear(part.color) * materials::LAVA_EMISSION;
					// (its mask is one channel, texels::mask_layer)
					material.flags |= TEX_EMISSIVE_RED;
				}
				let roughness = roughness.map(|map| texels::rough_key(normal.as_deref(), metalness.as_deref(), &map));
				let use_2022 = materials::shows_2022(&part.class, materials.use_2022);
				if normal.is_some() && materials::normal_flat_between_bytes(part.material, use_2022) {
					material.flags |= TEX_PACK_NORMAL;
				}
				let color = color.map(|map| texels::color_key(&map, materials::older_colors(part.material, use_2022)));
				let normal = normal.as_deref().map(texels::material_key);
				let mut maps = [color, normal, metalness, roughness, glow];
				if textures.skip_color {
					maps[0] = None;
				}
				material.albedo = materials::color_level(part.material, use_2022);
				material.own_color = materials::own_color(part.material, use_2022);
				// the colour map's alpha masks where the part colour tints it: Brick's mortar and CrackedLava's cracks keep
				// their own colour on a coloured part (material-tint). Glass's colour map (alpha 0.002 on average) is
				// tinted all over.
				if textures.tint_mask {
					material.flags |= TEX_ALPHA_TINTMASK;
				}
				material.normal_strength = textures.normal_strength;
				material.normal_falloff = textures.normal_falloff;
				material.detail = materials::detail_normal(part.material, materials::shows_2022(&part.class, materials.use_2022));
				maps
			} else {
				// pre-2022 Plastic: its grain alone, from a random offset per part as the client's
				material.detail = materials::detail_normal(part.material, materials.use_2022);
				if material.detail.is_some() {
					material.offset = part_offset(part);
				}
				[None, None, None, None, None]
			};
			let [color, normal, metalness, roughness, emissive] = maps;
			material.key = MaterialKey { color, normal, metalness, roughness, emissive, clamped: false };
			if material.key != MaterialKey::default() {
				material.flags |= TEX_MATERIAL;
				if material.key.color.is_some() {
					material.flags |= TEX_COLOR;
				}
				if let Some(color) = &material.key.color {
					// a client's own packing of the map holds the square root of light, not sRGB
					material.flags |= variant_alpha | if texels::keeps_root_light(color) { 0 } else { TEX_SRGB };
				}
			} else {
				material.flags &= !(TEX_ORGANIC | TEX_WANG);
			}
		}
		let key = &material.key;
		if key.normal.is_some() {
			material.flags |= TEX_NORMAL;
		}
		if key.metalness.is_some() {
			material.flags |= TEX_METALNESS;
		}
		if key.roughness.is_some() {
			material.flags |= TEX_ROUGHNESS;
		}
		if key.emissive.is_some() {
			material.flags |= TEX_EMISSIVE;
		}
		// (a negated part's faces tint its pink so too: scene::extract NEGATE_TINT)
		// (a MeshPart solid modelling made, drawn as a union: its face colours tint its Color, as below; the parts/solid-modeling
		// page: "If the result is a MeshPart ... it will be mixed (multiplied) with the face colors")
		let tinted_faces = matches!(part.geometry, Geometry::Union { use_part_color: false, .. }) && (part.class == "MeshPart" || part.class == "NegateOperation");
		// (a terrain's materials: their tint is the part's colour, and the vertices' hold something else, scene::terrain::layers)
		let on_corners = matches!(&part.geometry, Geometry::Collision { mesh, .. } if !mesh.corners.is_empty());
		if matches!(part.geometry, Geometry::Union { use_part_color: false, .. } | Geometry::Collision { .. }) && !tinted_faces && !on_corners {
			material.flags |= TEX_VERTEX_COLOR;
		}
		// FileMesh vertex colours on MeshParts tint the part colour; under a SurfaceAppearance only in
		// AlphaMode Overlay (the colour its map reveals, with or without a ColorMap), and nothing in
		// Transparency or TintMask, where the appearance's Color and map make the colour
		// (fixtures/vertex-colour-maps.luau in a Roblox 0.747 client: EditableMesh quads under
		// EditableImage maps; docs/materials.md "MeshPart colour")
		let tinted = match &part.surface_appearance {
			None => true,
			Some(appearance) => appearance.alpha_mode == 0,
		};
		if (matches!(part.geometry, Geometry::MeshPart { .. }) || tinted_faces) && tinted {
			material.flags |= TEX_VERTEX_TINT;
		}
		if let Some(at) = part.ripples {
			// the water's ripples: the two maps of its loop it is between (mesh.wgsl `water_ripple`; how far is the frame's). Roblox publishes no
			// asset id for them, so they are read from the user's Studio install, and without one the water is smooth.
			let maps = crate::scene::terrain::ripple_maps(at);
			if maps.iter().all(|uri| self.load_texture_in(uri, TextureUse::Color, stand_ins).is_ok()) {
				let [from, to] = maps;
				material.key.color = Some(from);
				material.key.emissive = Some(to);
				material.offset = [0.0, 1.0];
			}
		}
		material.pack_proofs = pack_proofs;
		if let Some((maps, held)) = streaming {
			let overlaid = material.varied && material.flags & TEX_ALPHA_OVERLAY != 0;
			maps.stream(self, &mut material, held);
			// (the glow takes the overlaid colour from the shader, and until the map is here there is none)
			if overlaid && material.key.color.is_none() {
				material.emissive *= linear(part.color);
			}
		}
		material
	}
}

/// The instance's specular parameters: dielectric F0, the material normal map's strength set beside it.
fn specular_params(params: &MaterialParams) -> [f32; 4] {
	[params.f0, 0.0, 0.0, 0.0]
}

/// The sky specular's colour for the shader (`Frame.sky_specular_colour`):
/// `R_OBJECT_TUNE_SKY_SPECULAR_COLOUR="r,g,b"` overrides [`materials::SKY_SPECULAR_COLOUR`] for fits.
fn sky_specular_colour() -> [f32; 4] {
	static TUNE: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
	*TUNE.get_or_init(|| {
		let tuned: Option<[f32; 3]> = std::env::var("R_OBJECT_TUNE_SKY_SPECULAR_COLOUR").ok().and_then(|text| text.split(',').filter_map(|part| part.trim().parse::<f32>().ok()).collect::<Vec<f32>>().try_into().ok());
		let [r, g, b] = tuned.unwrap_or(materials::SKY_SPECULAR_COLOUR);
		[r, g, b, 0.0]
	})
}

/// The sky specular and metalness fade for the shader (`Frame.specular_fade`):
/// `R_OBJECT_TUNE_SPECULAR_FADE="level depth,metalness depth,level,metalness"` overrides
/// [`materials::SPECULAR_FADE`] for fits.
fn specular_fade() -> [f32; 4] {
	static TUNE: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
	*TUNE.get_or_init(|| {
		let tuned = std::env::var("R_OBJECT_TUNE_SPECULAR_FADE").ok().map(|text| text.split(',').filter_map(|part| part.trim().parse::<f32>().ok()).collect::<Vec<f32>>());
		let [level_depth, metalness_depth, level, metalness] = match tuned {
			Some(values) if values.len() == 4 => [values[0], values[1], values[2], values[3]],
			_ => materials::SPECULAR_FADE,
		};
		[1.0 / level_depth, 1.0 / metalness_depth, level, metalness]
	})
}

/// Whether a loaded resource's [`resources::StampProof`] agrees with the stamped keys recorded in a
/// `SceneKey` or `effect_hash`.
fn proof_matches(uri: &str, proof: &resources::StampProof, local_keys: &HashMap<String, String>) -> bool {
	match proof {
		resources::StampProof::Remote => !names_local_file(uri),
		resources::StampProof::Moved => false,
		resources::StampProof::Proven(actual) => {
			if uri.starts_with(composite::KEY_PREFIX) {
				composite::expected_stamped_key(uri, local_keys).is_some_and(|expected| expected == *actual)
			} else {
				local_keys.get(uri).is_some_and(|expected| expected == actual)
			}
		}
	}
}

/// Registers a one-shot hook that runs deterministically after stamping a local file and right
/// before its bytes are read, for race tests (no sleeps).
#[doc(hidden)]
pub fn set_test_read_hook(path: std::path::PathBuf, hook: impl FnMut() + Send + 'static) {
	TEST_READ_HOOKS.get_or_init(Default::default).lock().insert(path, Box::new(hook));
}

/// The local files `scene` draws from, each as it stands on disk now ([`content_key`]: its path with
/// its length, modified time and the system's change token): its parts' meshes and textures (as its
/// preparation's key stamps them, [`prepared::key`]), its effects' textures and its sky's faces, sun
/// and moon. Sorted, each file once; empty for a scene that names none. Two readings that are equal
/// found every file unchanged between them.
#[doc(hidden)]
pub fn local_stamps(scene: &Scene) -> Vec<String> {
	let mut stamps: Vec<String> = prepared::key(scene, 0.0, false).local_keys.values().cloned().collect();
	stamps.extend(effect_hash(scene).1.into_values());
	if let Some(sky) = &scene.environment.sky {
		for uri in sky.skybox.iter().chain([&sky.sun_texture, &sky.moon_texture]) {
			if !uri.is_empty() && names_local_file(uri) {
				stamps.push(content_key(uri));
			}
		}
	}
	stamps.sort_unstable();
	stamps.dedup();
	stamps
}

/// Built-in Organic parts' offsets measured from a Studio capture, for seeded comparisons:
/// `R_OBJECT_ORGANIC_OFFSETS` names a JSON file of part name → [noise u, noise v, texture u, texture v]
/// (`tools/analysis/organic.py offsets --json`). Studio draws them at random per part and load.
fn measured_organic_offsets() -> &'static HashMap<String, [f32; 4]> {
	static OFFSETS: std::sync::OnceLock<HashMap<String, [f32; 4]>> = std::sync::OnceLock::new();
	OFFSETS.get_or_init(|| {
		let Some(text) = std::env::var_os("R_OBJECT_ORGANIC_OFFSETS").and_then(|path| std::fs::read_to_string(path).ok()) else {
			return HashMap::new();
		};
		let parsed: HashMap<String, Vec<f32>> = serde_json::from_str(&text).unwrap_or_default();
		parsed.into_iter().filter(|(_, values)| values.len() >= 4).map(|(name, values)| (name, [values[0], values[1], values[2], values[3]])).collect()
	})
}

/// Axis-aligned bounds of a box after an affine transform.
/// Each part's drawn box in its own space (its mesh's bounds through the mesh's placement), `None`
/// where the mesh failed to load (the part's box is drawn then).
/// What a scene's effects draw at the rendered moment, for framing one that draws no part: the live
/// particles, the beams' and trails' ends, and (nothing alive yet) where the emitters are; at least a
/// stud across, so a lone emitter still frames.
fn effect_bounds(scene: &Scene, particles: &particles::PreparedParticles) -> Option<(Vec3, Vec3)> {
	let mut points: Vec<Vec3> = scene.beams.iter().flat_map(|beam| [Vec3::from(beam.attachment0.translation), Vec3::from(beam.attachment1.translation)]).collect();
	points.extend(scene.trails.iter().flat_map(|trail| [Vec3::from(trail.cframe0.translation), Vec3::from(trail.cframe1.translation)]));
	let mut bounds = particles.bounds();
	if bounds.is_none() && points.is_empty() {
		points.extend(scene.particles.iter().map(|emitter| Vec3::from(emitter.cframe.translation)));
	}
	for point in points {
		bounds = Some(bounds.map_or((point, point), |(low, high)| (low.min(point), high.max(point))));
	}
	bounds.map(|(low, high)| {
		let middle = (low + high) * 0.5;
		let half = ((high - low) * 0.5).max(Vec3::splat(0.5));
		(middle - half, middle + half)
	})
}

/// The parts a clip's frame prepares on its own thread ([`crate::par`]): 250 parts prepared again every frame
/// (a map's skinned tufts of grass, before a skinned part was kept from the last frame) took 1.3 ms there and
/// as long on the pool's eight threads, which spent 12 ms of CPU on them waiting for the texture cache's lock
/// and each other.
const CLIP_PARTS: usize = 1024;

/// `f` of each part of `scene`, in order: on the calling thread for a live scene (`Scene::live`),
/// across rayon's threads otherwise. A live scene's files are loaded by its first render (or a
/// prefetch), so each later lookup is a cache hit: handing a character's 51 parts to
/// rayon's threads took ~0.2 ms a pass against 0.01-0.03 here, its preview's frames 2.2 ms against 1.3.
/// A clip's frames keep the few parts that changed to their thread too ([`crate::par`]).
fn each_part<T: Send>(scene: &Scene, f: impl Fn(usize, &Part) -> T + Sync) -> Vec<T> {
	if scene.live || !crate::par::spread(scene.parts.len(), CLIP_PARTS) {
		scene.parts.iter().enumerate().map(|(index, part)| f(index, part)).collect()
	} else {
		scene.parts.par_iter().enumerate().map(|(index, part)| f(index, part)).collect()
	}
}

/// Minimum fresh item count on a live scene before Frame-1 parallel decode engages. Steady-state frames
/// (`< 16` changed items) stay single-threaded with zero Rayon overhead.
#[doc(hidden)]
pub const FRAME1_PARALLEL_MIN: usize = 16;

#[doc(hidden)]
pub fn live_serial(scene: &Scene, count: usize) -> bool {
	scene.live && count < FRAME1_PARALLEL_MIN
}

/// `f` of the parts of `scene` at `positions`, in their order, as [`each_part`].
fn each_of<T: Send>(scene: &Scene, positions: &[usize], f: impl Fn(usize, &Part) -> T + Sync) -> Vec<T> {
	if live_serial(scene, positions.len()) || !crate::par::spread(positions.len(), CLIP_PARTS) {
		positions.iter().map(|&index| f(index, &scene.parts[index])).collect()
	} else {
		positions.par_iter().map(|&index| f(index, &scene.parts[index])).collect()
	}
}

/// What a part's preparation reads of its scene beyond the part (its key: `prepared::part_context`,
/// with the scene's MaterialService).
#[doc(hidden)]
pub struct PartContext<'a> {
	#[doc(hidden)]
	pub neon_share: f32,
	/// The place has the 2022 materials (`Materials::use_2022`)
	#[doc(hidden)]
	pub use_2022: bool,
	/// In a ViewportFrame: MeshParts draw their vertex alpha
	#[doc(hidden)]
	pub viewport: bool,
	/// The surface types' atlas loaded
	#[doc(hidden)]
	pub surface_maps: bool,
	/// A recording of play: a SurfaceAppearance map that cannot be loaded is left out (Scene::play)
	#[doc(hidden)]
	pub play: bool,
	/// Clip-scoped cache of offline stand-in textures
	#[doc(hidden)]
	pub stand_ins: Option<&'a ClipStandIns>,
	/// The local resources' stamps the scene's key holds (`prepared::SceneKey::local_keys`), each loaded one
	/// checked against them
	#[doc(hidden)]
	pub local_keys: Option<&'a HashMap<String, String>>,
	#[doc(hidden)]
	pub unfinished: UnfinishedMaterials,
}

/// The materials with a texture that did not load, and why, that one preparation's parts share. [`Renderer::bind_material`]
/// keeps none of them, so that the next preparation asks for the texture again; made anew for every part, each part of a
/// place whose texture is gone was a draw of its own.
#[derive(Default)]
#[doc(hidden)]
pub struct UnfinishedMaterials(Mutex<HashMap<MaterialKey, UnfinishedMaterial>>);

/// The material and what is missing.
type UnfinishedMaterial = (Arc<MaterialBinding>, Vec<String>);

impl UnfinishedMaterials {
	/// `key`'s material as an earlier part got it, else `make`'s, kept if that reports something missing. Every part
	/// reports it.
	fn bind(&self, key: &MaterialKey, missing: &mut Vec<String>, make: impl FnOnce(&mut Vec<String>) -> Arc<MaterialBinding>) -> Arc<MaterialBinding> {
		if let Some((material, reasons)) = self.0.lock().get(key) {
			missing.extend(reasons.iter().cloned());
			return material.clone();
		}
		// (made without the lock: a texture may load on this thread's pool, whose other parts come here too)
		let mut reasons = Vec::new();
		let made = make(&mut reasons);
		if reasons.is_empty() {
			return made;
		}
		missing.extend(reasons.iter().cloned());
		self.0.lock().entry(key.clone()).or_insert((made, reasons)).0.clone()
	}
}

/// A part's mesh as [`Renderer::prepare_part`] takes it: [`Renderer::part_mesh`]'s, through
/// [`Renderer::skinned_checked`].
#[doc(hidden)]
pub type PartMesh = Result<((Arc<GpuMesh>, Affine3A, bool), bool, Option<String>)>;

/// A fresh part's position in the scene and the rest of its inputs to [`Renderer::prepare_part`].
type PartInput = (usize, PartMesh, PartMaterial, Vec<String>, Option<Part>);

/// [`Renderer::prepare_geometry`]'s geometry and, in order, whether it moves, the frame's pieces, whether it
/// was remembered, whether an offline stand-in drew, whether every part was stable and whether missing parts
/// were skipped.
type GeometryOutcome = (prepared::PreparedGeometry, bool, Option<prepared::FramePieces>, bool, bool, bool, bool, Option<Box<LiveGrid>>);

/// The sky's light for [`Renderer::upload_environment`]: its ambient cube, and what the shown haze adds to the
/// reflected sky's ([`environment::AtmosphereSky::light_over`]) with the reflected Atmosphere.
struct SkyLight {
	cube: [Vec3; 6],
	haze: Option<([Vec3; 6], environment::AtmosphereSky)>,
}

/// The views a frame's bind group reads besides the scene's own ([`Renderer::frame_bind_group`]): the sun's
/// shadow, the scene's depth, the ambient occlusion and the scene's colour behind glass.
#[doc(hidden)]
pub struct FrameViews<'a> {
	shadow: &'a wgpu::TextureView,
	scene_depth: &'a wgpu::TextureView,
	occlusion: &'a wgpu::TextureView,
	scene_color: &'a wgpu::TextureView,
	water_depth: &'a wgpu::Buffer,
}

fn drawn_boxes(meshes: &[Result<(Arc<GpuMesh>, Affine3A, bool)>]) -> Vec<Option<(Vec3, Vec3)>> {
	meshes.iter().map(|mesh| mesh.as_ref().ok().map(|(mesh, local, _)| transformed_bounds(local, mesh.drawn))).collect()
}
