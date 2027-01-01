//! Upper-bound memory estimates in bytes for referenced authored mesh and texture assets in
//! `r-object cost`: every distinct mesh asset and authored texture asset referenced by a scene is
//! deduplicated by canonical asset ID / content URI and counted once, with measured encoded file
//! bytes, assumed GPU mesh buffer bytes (FileMesh 40 B vertex + 8 B skinning envelope layout,
//! assumed u16/u32 indices and once-per-mesh bone matrices), derived uncompressed RGBA8 base and
//! full mip-chain bytes, derived desktop BC1/BC3 full mip-chain bytes, and derived mobile ETC2
//! full mip-chain bytes (8 bytes a 4x4 block for opaque images, 16 with alpha).
//!
//! These totals are upper-bound asset estimates, not measured Roblox client VRAM residency: every
//! mip level of every referenced texture is counted whether drawn or streamed, and built-in
//! material texture packs, plain primitive part geometry, Terrain, UI, default Sky textures, and
//! per-instance posed skinning buffers are excluded.
//!
//! Beside them [`ClientTextures`] says what a desktop client has loaded of the textures: the maps of a SurfaceAppearance
//! or a MaterialVariant as one set, metalness and roughness together, each in the version its size on the screen asks for.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;
use rayon::prelude::*;
use r_object_assets::{Assets, ContentId, Download};
use r_object_image::PixelFormat;
use serde::Serialize;

use super::loading::{self, Loaded, LoadingReport, Moments};
use super::meshes::{self, MeshStats, Meshes};
use super::{Analysis, ViewCost};
use crate::render::camera::Camera;
use crate::scene::guis::in_scene::face_size;
use crate::scene::{Geometry, Part, Scene, props};

/// Heaviest entries kept in `top` for meshes and textures.
#[doc(hidden)]
pub const TOP_LIST: usize = 20;
/// How many of the largest uploads the spare buffers can account for.
const SPARE_MESHES: usize = 5;

/// Estimate the upload buffers still held after loading the meshes. Counting all five in full
/// overstates small batches. Fit a limit of a third of the payload, allowing room for two
/// buffers the size of the largest upload when one mesh dominates. Across three load orders
/// this brings 21 of 21 batch totals within 5% of GraphicsMeshParts, up from 19.
fn spare_mesh_bytes(uploads: &mut [u64]) -> u64 {
	uploads.sort_unstable_by(|a, b| b.cmp(a));
	let largest = uploads.first().copied().unwrap_or(0);
	let limit = (uploads.iter().sum::<u64>() / 3).max(2 * largest);
	uploads.iter().take(SPARE_MESHES).sum::<u64>().min(limit)
}

#[test]
fn spare_mesh_buffers_follow_the_payload_and_the_largest_upload() {
	assert_eq!(spare_mesh_bytes(&mut []), 0);
	assert_eq!(spare_mesh_bytes(&mut [528]), 528);
	assert_eq!(spare_mesh_bytes(&mut [120; 9]), 360);
	assert_eq!(spare_mesh_bytes(&mut [120, 120, 300, 120, 120]), 600);
	assert_eq!(spare_mesh_bytes(&mut [120; 24]), 600);
}

/// Built-in default Sky textures (left out when a place has a default Sky unchanged from Roblox's).
const DEFAULT_SKY_PREFIX: &str = "rbxasset://textures/sky/sky512_";
const DEFAULT_SUN: &str = "rbxasset://sky/sun.jpg";
const DEFAULT_MOON: &str = "rbxasset://sky/moon.jpg";

/// Explicit basis for one memory figure family (`measured`, `derived`, `assumed`, or `unrecorded`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BasisNote {
	pub basis: &'static str,
	pub detail: &'static str,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub settle_with: Option<&'static str>,
}

/// Basis recorded for every memory metric in [`MemoryReport`].
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryBasis {
	pub mesh_file_bytes: BasisNote,
	pub mesh_gpu_bytes: BasisNote,
	pub texture_file_bytes: BasisNote,
	pub texture_rgba8_bytes: BasisNote,
	pub texture_desktop_bc_bytes: BasisNote,
	pub texture_mobile_etc2_bytes: BasisNote,
	pub texture_mobile_astc_bytes: BasisNote,
}

impl Default for MemoryBasis {
	fn default() -> Self {
		Self {
			mesh_file_bytes: BasisNote {
				basis: "measured",
				detail: "exact encoded byte length of each unique loaded mesh file or inline union MeshData",
				settle_with: None,
			},
			mesh_gpu_bytes: BasisNote {
				basis: "measured",
				detail: "what the GraphicsMeshParts memory of Studio 0.751 grew by: of each unique mesh, all levels together, 40 B a vertex and 4 B an index, each in a heap block that rounds them up, and 1,904 B, which is 12 of 14 meshes to the byte. Retained upload buffers (spareBytes) are estimated from the five largest vertex and index payloads, capped at the greater of one third of all payloads and twice the largest. Skinning is assumed: 8 B a vertex, and 64 B/bone matrices counted once per unique mesh (not per posed instance)",
				settle_with: Some("Stats:GetMemoryUsageMbForTag(GraphicsMeshParts) of a place with skinned meshes, in Studio (a signed-out client reads 0)."),
			},
			texture_file_bytes: BasisNote {
				basis: "measured",
				detail: "exact encoded byte length of uploaded and local image files",
				settle_with: None,
			},
			texture_rgba8_bytes: BasisNote {
				basis: "derived",
				detail: "upper bound: full uncompressed RGBA8 base and mip chain down to 1x1 from decoded texture dimensions (ignores progressive mip streaming)",
				settle_with: None,
			},
			texture_desktop_bc_bytes: BasisNote {
				basis: "measured",
				detail: "full BC1/BC3 mip chain from decoded dimensions (a DDS file's own block format; BC1 for opaque non-normal uploads, BC3 for alpha or normal ones), which the GraphicsTexture memory of client 0.751 grew by for textures in the world once loaded in full (it loads fewer mips for what is small on screen, so this is the most they take); a GUI's image the full RGBA8 mip chain twice",
				settle_with: Some("Live client memory profiler capture to measure streamed mip residency."),
			},
			texture_mobile_etc2_bytes: BasisNote {
				basis: "derived",
				detail: "upper bound: full ETC2 mip chain at the upload's dimensions, ETC2 RGB8 (8 B a 4x4 block) for opaque images and ETC2 RGBA8 (16 B) for images with alpha",
				settle_with: None,
			},
			texture_mobile_astc_bytes: BasisNote {
				basis: "unrecorded",
				detail: "whether phones draw ASTC is not known here; no ASTC figure is emitted",
				settle_with: Some("Memory figures of a phone's client for the same place."),
			},
		}
	}
}

/// A memory category explicitly excluded from [`MemoryReport`] totals.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryUnmodeled {
	pub kind: &'static str,
	pub reason: &'static str,
	pub settle_with: &'static str,
}

fn default_unmodeled() -> Vec<MemoryUnmodeled> {
	vec![
		MemoryUnmodeled {
			kind: "builtInMaterialPacks",
			reason: "Authored totals omit built-in material maps. The client estimate includes their base maps when available.",
			settle_with: "Check the client's built-in map versions and detail textures in a place using the same materials.",
		},
		MemoryUnmodeled {
			kind: "primitivePartGeometry",
			reason: "Plain primitive parts (Block, Ball, Cylinder, Wedge, CornerWedge, Truss, non-FileMesh SpecialMesh) are omitted from mesh bytes.",
			settle_with: "Live client geometry memory counter capture.",
		},
		MemoryUnmodeled {
			kind: "terrainAndUi",
			reason: "Roblox Terrain voxels, Terrain Grass, GUI fonts, and default Sky textures are omitted.",
			settle_with: "Live client / Studio memory profiler capture.",
		},
		MemoryUnmodeled {
			kind: "streamingAndRuntimeResidency",
			reason: "Every mip level of every referenced texture is counted whether drawn or streamed; per-instance posed skinning buffers, render targets, shadow maps, and GPU driver padding are omitted.",
			settle_with: "Live client Developer Console / Stats memory capture on the same views.",
		},
		MemoryUnmodeled {
			kind: "mobileAstcFormat",
			reason: "Whether phones draw ASTC is not known here, so no mobile ASTC total is printed or emitted.",
			settle_with: "A phone's own memory figures (the Developer Console's) beside the ETC2 estimate.",
		},
	]
}

/// Where a loaded texture's dimensions and file bytes came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextureSource {
	/// Roblox uploaded image asset (`fetch` on `ContentId::Asset`), as downloaded (at most 1024 x 1024).
	Upload,
	/// Local filesystem image (`file://` or path).
	Local,
	/// Built-in Studio install texture (`rbxasset://`).
	Studio,
}

/// Byte subtotals for textures loaded from one [`TextureSource`].
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureSourceTotals {
	pub count: u64,
	pub file_bytes: u64,
	pub rgba8_mip_bytes: u64,
	pub desktop_bc_mip_bytes: u64,
	pub mobile_etc2_mip_bytes: u64,
}

/// Provenance breakdown showing how many unique textures and bytes came from each source.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureSources {
	pub upload: TextureSourceTotals,
	pub local: TextureSourceTotals,
	pub studio: TextureSourceTotals,
}

/// Assets whose bytes could not be read or decoded.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingMemory {
	pub meshes: u64,
	pub mesh_instances: u64,
	pub textures: u64,
	pub texture_references: u64,
	/// Total distinct missing assets (`meshes + textures`).
	pub assets: u64,
	/// Explanation of which bytes could not be counted (`None` when complete).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub uncounted_bytes: Option<String>,
	#[serde(skip_serializing_if = "Vec::is_empty")]
	pub mesh_ids: Vec<String>,
	#[serde(skip_serializing_if = "Vec::is_empty")]
	pub texture_ids: Vec<String>,
	/// Missing source keys explicitly excluded from delivery and unused by any delivered map set.
	#[serde(skip_serializing_if = "BTreeSet::is_empty")]
	pub excluded_texture_ids: BTreeSet<String>,
}

/// Complete deduplicated upper-bound memory estimate for a scene (or union of timeline scenes).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryReport {
	/// Always `"upper-bound-estimate"`: full asset chains, not measured client VRAM residency.
	pub kind: &'static str,
	/// True when any mesh or texture failed to load (totals exclude them).
	pub partial: bool,
	/// Deduplication key: canonical asset ID / content URI (two distinct files with identical bytes count twice).
	pub deduplicated_by: &'static str,
	pub basis: MemoryBasis,
	pub unmodeled: Vec<MemoryUnmodeled>,
	pub missing: MissingMemory,
	pub meshes: MeshMemory,
	pub textures: TextureMemory,
	pub total_gpu_bytes: TotalGpuBytes,
	/// What a desktop client has loaded of the textures, where the views are known.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub client: Option<ClientTextures>,
}

/// Properties that identify equivalent surface appearances in one loaded place.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfacePack {
	pub maps: [Option<String>; 5],
	pub alpha_mode: u32,
	pub pixelated: bool,
}

/// The textures a desktop client has in memory for the views (`Stats:GetMemoryUsageMbForTag(GraphicsTexture)`, over what it has for an empty view).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientTextures {
	/// Sets of maps the world shows, and those of them one of the views draws (a timeline's frames).
	pub sets: u64,
	pub seen_sets: u64,
	/// What these views load of them all: each in the version its largest size on the screen asks for, for nothing is dropped while it stays in the
	/// world, and what no view draws in the smallest one.
	pub seen_bytes: u64,
	/// Every set at full size, a timeline's at the moment that has the most in the world: what a client holds at most, and did hold of a battle map.
	pub world_bytes: u64,
	/// The most a client keeps beside them of what has left the world.
	pub kept_limit_bytes: u64,
	/// Image and processed pack IDs requested before excluding unavailable content.
	#[serde(skip_serializing_if = "BTreeSet::is_empty")]
	pub requested_asset_ids: BTreeSet<String>,
	/// Compare across scenes loaded into the same place before excluding inaccessible pack IDs.
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	pub surface_packs: BTreeMap<String, SurfacePack>,
	/// Subset known to be unavailable for this client.
	#[serde(skip_serializing_if = "BTreeSet::is_empty")]
	pub excluded_asset_ids: BTreeSet<String>,
	/// Built-in maps whose dimensions were unavailable, outside the authored inventory.
	#[serde(skip_serializing_if = "Vec::is_empty")]
	pub missing_builtin_maps: Vec<String>,
	pub basis: BasisNote,
}

impl Default for MemoryReport {
	fn default() -> Self {
		Self {
			kind: "upper-bound-estimate",
			partial: false,
			deduplicated_by: "canonical-asset-id",
			basis: MemoryBasis::default(),
			unmodeled: default_unmodeled(),
			missing: MissingMemory::default(),
			meshes: MeshMemory::default(),
			textures: TextureMemory::default(),
			total_gpu_bytes: TotalGpuBytes::default(),
			client: None,
		}
	}
}

/// Upper-bound estimated GPU bytes across unique loaded meshes and full texture mip chains.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalGpuBytes {
	/// True when any mesh, texture, or pack failed to load; sums cover loaded assets only.
	pub partial: bool,
	/// Distinct meshes + textures whose bytes could not be counted.
	pub uncounted_assets: u64,
	/// Mesh bytes with their spare ones + derived uncompressed RGBA8 full mip-chain bytes.
	pub rgba8: u64,
	/// Mesh bytes with their spare ones + derived desktop BC1/BC3 full mip-chain bytes.
	pub desktop_bc: u64,
	/// Mesh bytes with their spare ones + derived mobile ETC2 full mip-chain bytes (`notes/image.md` vkFormat 147/151 at desktop/upload dimensions).
	pub mobile_etc2: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshMemory {
	/// Distinct mesh assets referenced by the scene (counted once each).
	pub unique: u64,
	/// Distinct meshes that loaded and are included in the byte totals.
	pub loaded: u64,
	/// Total part instances referencing those meshes.
	pub instances: u64,
	/// Encoded file bytes across unique loaded meshes.
	pub file_bytes: u64,
	/// Vertex buffer GPU bytes across unique loaded meshes.
	pub vertex_bytes: u64,
	/// Index buffer GPU bytes across unique loaded meshes.
	pub index_bytes: u64,
	/// Skinning GPU bytes across unique loaded meshes.
	pub skinning_bytes: u64,
	/// Total bytes across unique loaded meshes: those three and what a client keeps of each beside them.
	pub gpu_bytes: u64,
	/// Estimated upload buffer bytes retained beside `gpuBytes`.
	pub spare_bytes: u64,
	/// Distinct meshes that failed to load or decode (their bytes are uncounted).
	pub missing: u64,
	/// Part instances referencing missing meshes.
	pub missing_instances: u64,
	/// Heaviest unique meshes by GPU bytes (ties by id).
	pub top: Vec<MeshEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshEntry {
	pub id: String,
	pub instances: u64,
	pub vertices: u32,
	pub indices: u32,
	pub lods: usize,
	pub skinned: bool,
	pub file_bytes: u64,
	pub vertex_bytes: u64,
	pub index_bytes: u64,
	pub skinning_bytes: u64,
	pub gpu_bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureMemory {
	/// Distinct authored texture assets referenced by the scene (counted once each).
	pub unique: u64,
	/// Distinct textures that loaded and are included in the byte totals.
	pub loaded: u64,
	/// Total texture references across parts, decals, surface appearances, effects and custom skies.
	pub references: u64,
	/// Encoded bytes on disk / downloaded across unique loaded textures.
	pub file_bytes: u64,
	/// True when any texture failed to load (making `fileBytes` partial).
	pub file_bytes_partial: bool,
	/// Uncompressed RGBA8 level-0 (base mip) GPU bytes across unique loaded textures.
	pub rgba8_base_bytes: u64,
	/// Uncompressed RGBA8 full mip-chain GPU bytes across unique loaded textures.
	pub rgba8_mip_bytes: u64,
	/// Desktop block-compressed (BC1/BC3) full mip-chain GPU bytes (derived upper bound).
	pub desktop_bc_mip_bytes: u64,
	/// Mobile ETC2 full mip-chain GPU bytes (derived upper bound).
	pub mobile_etc2_mip_bytes: u64,
	/// Distinct textures that failed to load or decode (their bytes are uncounted).
	pub missing: u64,
	/// Scene references pointing to missing textures.
	pub missing_references: u64,
	/// Counts and byte subtotals broken down by where each loaded texture came from.
	pub sources: TextureSources,
	/// Heaviest unique textures by RGBA8 mip-chain GPU bytes (ties by id).
	pub top: Vec<TextureEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureEntry {
	pub id: String,
	pub references: u64,
	pub source: TextureSource,
	pub width: u32,
	pub height: u32,
	pub layers: u32,
	pub depth: u32,
	pub format: &'static str,
	pub desktop_bc_format: &'static str,
	pub mobile_etc2_format: &'static str,
	pub has_alpha: bool,
	pub file_bytes: u64,
	pub rgba8_base_bytes: u64,
	pub rgba8_mip_bytes: u64,
	pub desktop_bc_mip_bytes: u64,
	pub mobile_etc2_mip_bytes: u64,
}

/// Decoded metadata for one unique texture asset.
#[derive(Clone, Debug)]
pub struct TextureInfo {
	pub source: TextureSource,
	pub width: u32,
	pub height: u32,
	pub layers: u32,
	pub depth: u32,
	pub format: PixelFormat,
	pub has_alpha: bool,
	pub file_bytes: u64,
}

impl TextureInfo {
	fn desktop_block(&self, is_normal: bool) -> (u64, &'static str) {
		match self.format.block_bytes() {
			Some(bytes) => (bytes as u64, format_name(self.format)),
			None if !self.has_alpha && !is_normal => (8, "bc1"),
			None => (16, "bc3"),
		}
	}
}

/// What was read of each texture, by its key; `None` for one that did not load.
#[doc(hidden)]
pub type TextureInfos = HashMap<String, Option<TextureInfo>>;

#[derive(Clone, Debug)]
struct TextureWanted {
	/// Original URI for fetching.
	uri: String,
	/// Whether any reference uses this texture as a normal map.
	is_normal: bool,
	/// Whether any reference reads it Pixelated, so uncompressed (Decal.ResampleMode: "Pixelated mode uses uncompressed texture assets").
	uncompressed: bool,
	/// Whether a GUI draws it: a copy of its own, apart from the same image in the world.
	gui: bool,
	/// Reference count across the scene.
	references: u64,
}

/// The maps a client loads as one: a SurfaceAppearance's, a MaterialVariant's or a Decal's, or one image by itself.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MapSet {
	/// Colour, normal, metalness, roughness, emissive mask, by their keys in the [`TextureInfos`].
	pub maps: [Option<String>; 5],
	// The normal supplying a packed mask's footprint when its roughness has no streamable mips.
	mask_normal: Option<String>,
	packed: bool,
	uncompressed: bool,
	gui: bool,
}

impl MapSet {
	fn new(maps: [Option<&str>; 5], uncompressed: bool) -> Option<Self> {
		let maps = maps.map(|map| map.map(str::trim).filter(|map| !map.is_empty()).map(meshes::canonical));
		maps.iter().any(Option::is_some).then_some(Self { maps, mask_normal: None, packed: false, uncompressed, gui: false })
	}

	// Processed packs use the power of two below the upload. For direct uploads the
	// first resident mip aligns both axes to whole BC blocks. Client 0.751 promoted
	// 420 x 420 through 104, 208 and 416, and 521 x 1018 through 64 x 120 to 512 x 960.
	fn dimensions(&self, info: &TextureInfo, is_normal: bool) -> (u32, u32) {
		let (w, h) = (info.width, info.height);
		if self.packed {
			let power = |side: u32| 1 << side.max(1).ilog2();
			return (power(w), power(h));
		}
		if info.source != TextureSource::Upload || self.gui || self.uncompressed || (w.is_power_of_two() && h.is_power_of_two()) {
			return (w, h);
		}
		let (block, _) = info.desktop_block(is_normal);
		for level in 0..=16 {
			let bytes = mip_chain_bytes(w >> level, h >> level, info.depth, info.layers, |x, y| block_bytes_for(x, y, 4, 4, block));
			if bytes <= TAIL_BYTES {
				// Don't shrink an axis below one block, or resize an image with no promotions.
				let quantum = 4 << level;
				let align = |side: u32| if level == 0 || side < quantum { side } else { side / quantum * quantum };
				return (align(w), align(h));
			}
		}
		(w, h)
	}

	// Use the same dimensions for mip thresholds and charges, without changing the upload inventory.
	fn processed(&self, infos: &TextureInfos) -> [Option<TextureInfo>; 5] {
		std::array::from_fn(|channel| {
			let key = if channel == 3 { self.mask_normal.as_ref().or(self.maps[3].as_ref()) } else { self.maps[channel].as_ref() };
			let mut info = infos.get(key?)?.clone()?;
			if matches!(channel, 2 | 3) || (self.packed && channel == 4) {
				info.has_alpha = false;
			}
			(info.width, info.height) = self.dimensions(&info, channel == 1);
			Some(info)
		})
	}

	/// The bytes of each of its textures on a desktop where one picture stands `pixels` large on the screen (infinity: whole, 0: no view draws it).
	/// Metalness and roughness share one opaque texture. Processed surface packs include the emissive mask in it.
	fn images(&self, processed: &[Option<TextureInfo>; 5], pixels: f32) -> [u64; 4] {
		let bytes = |channel: usize| {
			let Some(info) = &processed[channel] else { return 0 };
			let is_normal = channel == 1;
			let wanted = TextureWanted { uri: String::new(), is_normal, uncompressed: self.uncompressed, gui: self.gui, references: 1 };
			let (width, height) = (info.width, info.height);
			let from = |level: u32| {
				let info = TextureInfo { width: (width >> level).max(1), height: (height >> level).max(1), ..info.clone() };
				build_texture_entry(String::new(), &wanted, &info).desktop_bc_mip_bytes
			};
			let level = level(width.max(height), pixels);
			(0..level).map(from).find(|&bytes| bytes <= TAIL_BYTES).unwrap_or_else(|| from(level))
		};
		let mask = bytes(2).max(bytes(3));
		let emissive = bytes(4);
		let (mask, separate) = if self.packed { (mask.max(emissive), 0) } else { (mask, emissive) };
		[bytes(0), bytes(1), mask, separate]
	}

	/// All of [`Self::images`].
	fn bytes(&self, infos: &TextureInfos, pixels: f32) -> u64 {
		self.images(&self.processed(infos), pixels).iter().sum()
	}

	/// [`Self::images`] at every size of a picture that changes them: from more than how many pixels on, the smallest first.
	fn steps(&self, infos: &TextureInfos) -> Vec<(f32, Vec<u64>)> {
		let processed = self.processed(infos);
		let sides = processed.iter().flatten().map(|info| info.width.max(info.height));
		// (where `level` goes from one version to the next)
		let mut from: Vec<f32> = sides.flat_map(|side| (1..=16).map(move |level| side as f32 / (MARGIN * (1u32 << level) as f32))).collect();
		from.sort_by(f32::total_cmp);
		from.dedup();
		let mut out = vec![(0.0, self.images(&processed, 0.0).to_vec())];
		for from in from {
			let images = self.images(&processed, from * 1.0001).to_vec();
			if out.last().is_some_and(|(_, last)| *last != images) {
				out.push((from, images));
			}
		}
		out
	}
}

/// Packs with different colours can share a normal or an identical combination of mask channels. Keep
/// images unique to one look together for eviction, and give shared images their own lifetime.
fn resident_images(mut sets: Vec<(MapSet, f32)>, moments: Moments, infos: &TextureInfos) -> (Vec<(MapSet, f32)>, Moments) {
	let mut owners = HashMap::<MapSet, Vec<usize>>::new();
	for (id, (set, _)) in sets.iter_mut().enumerate() {
		// With no roughness, or the same 49 x 58 roughness on two different normals,
		// each 1024 normal brought its own additional 0.664 MiB of opaque mips.
		if set.packed && !set.uncompressed && set.maps[1].is_some() && set.maps[2].is_none() && set.maps[4].is_none() {
			let tail_only = set.maps[3].as_ref().is_none_or(|key| {
				infos.get(key).and_then(Option::as_ref).is_some_and(|info| {
					let (w, h) = set.dimensions(info, false);
					mip_chain_bytes(w, h, 1, 1, |x, y| block_bytes_for(x, y, 4, 4, 8)) <= TAIL_BYTES
				})
			});
			if tail_only {
				set.mask_normal = set.maps[1].clone();
			}
		}
		let mask_end = if set.packed { 5 } else { 4 };
		for channels in [0..1, 1..2, 2..mask_end, mask_end..5] {
			let mask_normal = if channels.contains(&3) { set.mask_normal.clone() } else { None };
			if mask_normal.is_some() || set.maps[channels.clone()].iter().any(Option::is_some) {
				let maps = std::array::from_fn(|i| if channels.contains(&i) { set.maps[i].clone() } else { None });
				owners.entry(MapSet { maps, mask_normal, ..*set }).or_default().push(id);
			}
		}
	}
	if owners.values().all(|ids| ids.len() == 1) {
		return (sets, moments);
	}
	// Group by the sorted list of looks that use the image. Keep indices deterministic for the eviction queue.
	let mut groups = BTreeMap::<Vec<usize>, MapSet>::new();
	for (image, ids) in owners {
		let group = groups.entry(ids).or_insert_with(|| MapSet { maps: Default::default(), mask_normal: None, ..image });
		if image.mask_normal.is_some() {
			group.mask_normal = image.mask_normal;
		}
		for (target, key) in group.maps.iter_mut().zip(image.maps) {
			if key.is_some() {
				*target = key;
			}
		}
	}
	let mut images = vec![Vec::new(); sets.len()];
	let mut resident = Vec::with_capacity(groups.len());
	for (ids, set) in groups {
		let mut pixels = 0.0f32;
		for id in ids {
			images[id].push(resident.len());
			pixels = pixels.max(sets[id].1);
		}
		resident.push((set, pixels));
	}
	(resident, moments.by_image(&images))
}

/// A client loads the smallest version of a picture that is this many times as large as one of it stands on the screen (client 0.751: 1.527 to 1.543,
/// of Decals, Textures, meshes and beams in three window sizes; notes/cost.md "What a client has loaded of the textures").
const MARGIN: f32 = 1.535;

/// And never less of one than what fits in these bytes: from 64 x 64 down in BC1 (2,744 B), from 32 x 32 in BC3 (1,392 B).
const TAIL_BYTES: u64 = 4_096;

/// The version a client loads of a picture `side` pixels wide that stands `pixels` large on the screen: 0 is the image as uploaded, each after it half
/// as large.
fn level(side: u32, pixels: f32) -> u32 {
	(side as f32 / (MARGIN * pixels)).log2().floor().clamp(0.0, 16.0) as u32
}

/// What the views of a moment show.
#[derive(Clone, Debug, Default)]
pub struct Seen {
	/// Beam and Trail demand by instance. None preserves inputs that supply only the path summary.
	pub ribbon_pixels: Option<HashMap<rbx_dom_weak::types::Ref, f32>>,
	/// The parts the views draw, by their index in the scene. One a wall hides is as good as out of view: a client loads the smallest version of its
	/// pictures and the rest at once when the wall goes.
	pub parts: HashMap<usize, Sight>,
	/// The emitters, beams and trails in view, by path, each with how large one of its pictures stands on the screen, the most over the views (0: hidden).
	/// One out of view loads nothing: a battle map that came back 20 times behind the camera brought back its looks and not the 1.1 MB of its effects.
	pub effects: HashMap<String, f32>,
	/// Per-emitter demand by scene index. Siblings can share a path and wear different images.
	/// None means out of view, Some(0) hidden. An empty vector keeps path-only inputs usable.
	pub emitter_pixels: Vec<Option<f32>>,
}

/// A part some view draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
	/// The most pixels a stud takes on the screen over the views, using a lower bound on distance to the part.
	pub pixels: f32,
	/// The size of what it draws.
	pub size: Vec3,
	/// The studs one picture spans on its mesh (None: no mesh, or one without UVs).
	pub spans: Option<f32>,
}

/// Pixels a stud one stud from `camera` takes, as a client weighs its pictures by them in a window of `size`: by the window's area, as if it were 16:9,
/// and by less than a zoom enlarges.
#[doc(hidden)]
pub fn reach(camera: &Camera, size: (u32, u32)) -> f32 {
	/// Half the field of view the prices were read at.
	const WIDE: f32 = 35.0;
	/// At 24 and at 40 degrees .606 to .65 of the octaves a picture grows by.
	const ZOOM: f32 = 0.63;
	let height = (size.0 as f32 * size.1 as f32 * 9.0 / 16.0).sqrt();
	let wide = WIDE.to_radians().tan();
	// (an orthographic camera is no client's: its pictures as large as they stand)
	let zoom = if camera.pull > 0.0 { 1.0 } else { ZOOM };
	height / (2.0 * wide) * (wide / (camera.fov.to_radians() * 0.5).tan()).powf(zoom)
}

/// The studs one picture spans on a part's mesh: the root of its surface over the UVs' on it, so what a picture spreads over on average.
fn picture_studs(part: &Part, meshes: &Meshes) -> Option<f32> {
	let scale = match &part.geometry {
		Geometry::MeshPart { initial_size, .. } => part.size / initial_size.max(Vec3::splat(1e-6)),
		Geometry::Special { scale, .. } => scale.abs(),
		_ => return None,
	};
	let stats = meshes.of(&part.geometry).filter(|stats| stats.pictures > 0.0)?;
	// (a surface grows by the two of its scales that lie along it: their products' mean)
	Some(((scale.x * scale.y + scale.y * scale.z + scale.z * scale.x) / 3.0).sqrt() / stats.pictures)
}

/// The studs one picture spans along a ribbon `length` long and `width` wide: its area's root.
fn ribbon_studs(length: f32, width: f32, mode: u32, texture_length: f32) -> f32 {
	const STRETCH: u32 = 0;
	let along = if mode == STRETCH { length / texture_length.abs().max(1e-3) } else { texture_length.abs() };
	(along * width).sqrt()
}

/// How many studs one picture of an effect spans, and how near `eye` it comes.
fn effect_picture(analysis: &Analysis, item: usize, eye: Vec3) -> Option<(f32, f32)> {
	let to_edge = |a: Vec3, b: Vec3| eye.distance(a + (b - a) * ((eye - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0));
	if let Some(held) = analysis.emitters.get(&item) {
		let emitter = &held.emitter;
		let (columns, rows) = emitter.flipbook_grid();
		// At 720 lines a 1024 sheet of 8 x 8 particles of Size 3.555 promoted at 24.73 studs
		// from the flight box, but stayed at 512 at 26.39. That bounds the fraction of
		// twice Size between 0.282 and 0.301. A 4 x 4 sheet of Size 8.15 promoted at 30.96
		// studs, so use the narrower calibration only for the measured grid.
		let fraction = if (columns, rows) == (8, 8) { 0.30 } else { 0.32 };
		// A particle passing near the camera can promote the entire sheet even when its emitter stays far away.
		let from = emitter.cframe.inverse().transform_point3(eye);
		let (low, high) = emitter.flight_centers();
		return Some((fraction * 2.0 * emitter.largest_size() * columns.max(rows) as f32, from.distance(from.clamp(low, high))));
	}
	if let Some(beam) = analysis.beams.get(&item) {
		let width = beam.width0.abs().max(beam.width1.abs());
		let studs = ribbon_studs(super::beam_length(beam), width, beam.texture_mode, beam.texture_length);
		return Some((studs, to_edge(beam.attachment0.translation.into(), beam.attachment1.translation.into())));
	}
	let trail = analysis.trails.get(&item)?;
	let points = &trail.points;
	let length = points.windows(2).map(|ends| ((ends[1].position0 + ends[1].position1) * 0.5).distance((ends[0].position0 + ends[0].position1) * 0.5)).sum();
	let width = points.iter().map(|point| point.position0.distance(point.position1)).fold(0.0, f32::max);
	let near = points.iter().map(|point| to_edge(point.position0, point.position1)).fold(f32::INFINITY, f32::min);
	Some((ribbon_studs(length, width, trail.texture_mode, trail.texture_length), near))
}

// At a box corner the nearest point may be empty space. Project the cached FileMesh
// vertices on the direction from the box to the eye. The nearest supporting plane
// still bounds the distance from below, even for a nonuniform or mirrored Scale.
fn file_mesh_distance(hull: &super::cull::Hull, middle: Vec3, scale: Vec3, eye: Vec3, delta: Vec3) -> f32 {
	let distance = delta.length();
	let Some(axis) = delta.try_normalize() else { return distance };
	let direction = scale * axis;
	let Some(furthest) = hull.support(direction) else { return distance };
	distance.max(eye.dot(axis) + middle.dot(direction) - furthest)
}

#[test]
fn file_mesh_empty_corner_does_not_promote_a_decal() {
	let middle = Vec3::new(4.0, -2.0, 3.0);
	let hull = super::cull::Hull::new(&[[middle - Vec3::ONE, middle + Vec3::X, middle + Vec3::Y + Vec3::Z]]).unwrap();
	let scale = Vec3::new(-2.0, 1.0, 1.0);
	let eye = Vec3::new(-4.0, 3.0, 0.0);
	let delta = Vec3::new(-2.0, 2.0, 0.0);
	let distance = file_mesh_distance(&hull, middle, scale, eye, delta);
	assert!((distance - 5.0 / 2.0f32.sqrt()).abs() < 1e-5);
	assert_eq!(level(512, 514.0 / delta.length()), 0);
	assert_eq!(level(512, 514.0 / distance), 1);
	assert_eq!(file_mesh_distance(&hull, middle, scale, Vec3::ZERO, Vec3::ZERO), 0.0);
	assert_eq!(file_mesh_distance(&hull, middle, scale, -4.0 * Vec3::X, -2.0 * Vec3::X), 2.0);
}

/// [`Seen`] for `views`: each one's camera, width and height in pixels, and what it costs.
pub fn seen<'a>(scene: &Scene, analysis: &Analysis, views: impl IntoIterator<Item = (&'a Camera, (u32, u32), &'a ViewCost)>) -> Seen {
	/// Nothing counts as nearer than this, studs.
	const NEAREST: f32 = 0.1;
	let mut out = Seen { emitter_pixels: vec![None; scene.particles.len()], ..Default::default() };
	for (camera, size, cost) in views {
		let reach = reach(camera, size);
		for &(index, _, _) in &cost.drawn {
			let item = &analysis.items[index as usize];
			if let Some((studs, distance)) = effect_picture(analysis, index as usize, camera.eye) {
				let pixels = studs * reach / distance.max(NEAREST);
				let most = out.effects.entry(item.path.clone()).or_insert(0.0);
				*most = most.max(pixels);
				if let Some(held) = analysis.emitters.get(&(index as usize)) {
					let demand = out.emitter_pixels[held.scene_index].get_or_insert(0.0);
					*demand = demand.max(pixels);
				}
			}
			// (a Highlight shows through walls and wears no picture)
			let Some((index, part)) = item.part.filter(|_| item.kind != super::Kind::Highlight).and_then(|index| Some((index, scene.parts.get(index)?))) else { continue };
			let (at, size) = super::drawn_block(part, &analysis.meshes);
			let from = at.inverse().transform_point3(camera.eye);
			let delta = from - from.clamp(size * -0.5, size * 0.5);
			let mut distance = delta.length();
			let sight = out.parts.entry(index).or_insert_with(|| Sight { pixels: 0.0, size, spans: picture_studs(part, &analysis.meshes) });
			if let Geometry::Special { mesh_type: super::mesh_type::FILE_MESH, scale, .. } = &part.geometry
				&& reach / distance.max(NEAREST) > sight.pixels
				&& let Some(stats) = analysis.meshes.of(&part.geometry)
				&& let Some(hull) = &stats.occluder
			{
				distance = file_mesh_distance(hull, (stats.bounds.0 + stats.bounds.1) * 0.5, *scale, from, delta);
			}
			sight.pixels = sight.pixels.max(reach / distance.max(NEAREST));
		}
		// A path can name several ribbons, including some too short to get an analysis item.
		if !scene.beams.is_empty() || !scene.trails.is_empty() {
			let ribbons = out.ribbon_pixels.get_or_insert_with(HashMap::new);
			let drawn = cost.drawn.iter().map(|&(index, _, _)| (index, true));
			for (index, visible) in drawn.chain(cost.hidden.iter().map(|&index| (index, false))) {
				let index = index as usize;
				let referent = match analysis.items[index].kind {
					super::Kind::Beam => analysis.beams[&index].referent,
					super::Kind::Trail => analysis.trails[&index].referent,
					_ => continue,
				};
				let most = ribbons.entry(referent).or_insert(0.0);
				if visible && let Some((studs, distance)) = effect_picture(analysis, index, camera.eye) {
					*most = most.max(studs * reach / distance.max(NEAREST));
				}
			}
		}
		for &index in &cost.hidden {
			let item = &analysis.items[index as usize];
			if matches!(item.kind, super::Kind::Emitter | super::Kind::Beam | super::Kind::Trail) {
				out.effects.entry(item.path.clone()).or_insert(0.0);
				if let Some(held) = analysis.emitters.get(&(index as usize)) {
					out.emitter_pixels[held.scene_index].get_or_insert(0.0);
				}
			}
		}
	}
	out
}

fn is_asset_id(uri: &str) -> bool {
	matches!(ContentId::parse(uri), Ok(ContentId::Asset { .. }))
}

/// Whether Roblox's servers have it: an asset, or a thumbnail (rbxthumb://).
#[doc(hidden)]
pub fn is_downloaded(uri: &str) -> bool {
	matches!(ContentId::parse(uri), Ok(ContentId::Asset { .. } | ContentId::Thumbnail(_)))
}

fn is_default_sky_texture(uri: &str) -> bool {
	let trimmed = uri.trim();
	trimmed.starts_with(DEFAULT_SKY_PREFIX) || trimmed == DEFAULT_SUN || trimmed == DEFAULT_MOON
}

/// Measures deduplicated mesh and texture memory for one scene.
pub fn measure(scene: &Scene, meshes: &Meshes, assets: &Assets) -> MemoryReport {
	let mut collector = MemoryCollector::default();
	collector.add_scene(scene, assets);
	collector.finish(&meshes.stats, assets)
}

/// [`measure`], with what a client loads for the views `seen` is of.
pub fn measure_seen(scene: &Scene, meshes: &Meshes, assets: &Assets, seen: &Seen) -> MemoryReport {
	measure_client(scene, meshes, assets, &BTreeSet::new(), seen)
}

pub(super) fn measure_client(scene: &Scene, meshes: &Meshes, assets: &Assets, excluded: &BTreeSet<String>, seen: &Seen) -> MemoryReport {
	let mut collector = MemoryCollector::default().excluding(excluded);
	collector.add_scene(scene, assets);
	collector.add_seen(0.0, scene, seen);
	collector.finish(&meshes.stats, assets)
}

/// Incremental collector for deduplicated mesh and texture references across one or more scenes
/// (allows multi-frame timeline runs to accumulate memory without retaining every frame's `Scene`).
#[derive(Default)]
pub struct MemoryCollector {
	delivery: Delivery,
	mesh_instances: BTreeMap<String, u64>,
	wanted: BTreeMap<String, TextureWanted>,
	pack_cache: HashMap<String, Option<PackMaps>>,
	warmed_packs: std::collections::HashSet<String>,
	/// The sets of maps shown, each with how large one picture of it stood on the screen at most (0: no view drew it).
	#[doc(hidden)]
	pub sets: Vec<(MapSet, f32)>,
	set_ids: HashMap<MapSet, usize>,
	/// Those an effect has loaded.
	of_effects: HashSet<usize>,
	/// The paths whose looks the game had loaded whole ([`crate::scene::playback::Playback::preloaded`]).
	preloaded: Vec<String>,
	/// How many parts shared each path at the latest moment. Siblings can have the same name.
	parts: HashMap<u64, usize>,
	#[doc(hidden)]
	pub moments: Moments,
}

impl MemoryCollector {
	/// One for a world whose instances at `paths` the game preloads.
	pub fn preloading(paths: &[String]) -> Self {
		Self { preloaded: paths.to_vec(), ..Self::default() }
	}

	/// Apply delivery constraints before deduplicating the looks and tracking what leaves the world.
	pub fn excluding(mut self, excluded: &BTreeSet<String>) -> Self {
		self.delivery.excluded = excluded.clone();
		self
	}

	/// Records one scene's mesh and texture references into the collector.
	pub fn add_scene(&mut self, scene: &Scene, assets: &Assets) {
		let mut frame_counts: HashMap<String, u64> = HashMap::new();
		for part in &scene.parts {
			if let Some(key) = meshes::mesh_key(&part.geometry) {
				*frame_counts.entry(key).or_default() += 1;
			}
		}
		for (key, count) in frame_counts {
			let entry = self.mesh_instances.entry(key).or_default();
			*entry = (*entry).max(count);
		}

		if !assets.offline() {
			let offline_assets = assets.with_offline(true);
			let mut uncached_packs = Vec::new();
			for part in &scene.parts {
				let appearance = part.surface_appearance.as_ref().and_then(|a| a.texture_pack.as_deref());
				let variant = scene.materials.variant(part.material, &part.material_variant).and_then(|v| v.texture_pack.as_deref());
				let decals = part.decals.iter().filter_map(|decal| decal.drawn_pack().map(String::as_str));
				for pack in appearance.into_iter().chain(variant).chain(decals) {
					if is_asset_id(pack) && self.warmed_packs.insert(meshes::canonical(pack)) && offline_assets.fetch(pack).is_err() {
						uncached_packs.push(Download::Asset(pack.trim().to_string()));
					}
				}
			}
			if !uncached_packs.is_empty() {
				assets.warm(&uncached_packs);
			}
		}

		let mut frame_refs: BTreeMap<String, TextureWanted> = BTreeMap::new();
		collect_scene_textures(scene, assets, &mut self.pack_cache, &mut frame_refs);
		for (key, item) in frame_refs {
			self.wanted
				.entry(key)
				.and_modify(|existing| {
					existing.references = existing.references.max(item.references);
					existing.is_normal |= item.is_normal;
					existing.uncompressed |= item.uncompressed;
				})
				.or_insert(item);
		}
	}

	/// Records which sets of maps the world shows at `time`, and how large those in view are. After [`Self::add_scene`] of the same scene, which reads its packs.
	pub fn add_seen(&mut self, time: f64, scene: &Scene, seen: &Seen) {
		let mut shown: BTreeMap<usize, f32> = BTreeMap::new();
		// Once an effect has used its texture, switching it off alone does not take the texture out of the world.
		let loaded = |set: &MapSet| self.set_ids.get(set).is_some_and(|id| self.of_effects.contains(id) && self.moments.shows(*id));
		for Shown { set, pixels, effect } in map_sets(scene, &self.pack_cache, seen, &self.preloaded, &mut self.delivery, loaded) {
			let id = match self.set_ids.get(&set) {
				Some(&id) => id,
				None => {
					self.set_ids.insert(set.clone(), self.sets.len());
					self.sets.push((set, 0.0));
					self.sets.len() - 1
				}
			};
			if effect {
				self.of_effects.insert(id);
			}
			let most = shown.entry(id).or_insert(0.0);
			*most = most.max(pixels);
		}
		for (&id, &pixels) in &shown {
			self.sets[id].1 = self.sets[id].1.max(pixels);
			self.moments.size(time, id, pixels);
		}
		let mut parts = HashMap::<u64, usize>::with_capacity(scene.parts.len());
		for part in &scene.parts {
			*parts.entry(super::motion::hashed(&part.path)).or_default() += 1;
		}
		let came = parts.iter().map(|(path, count)| count.saturating_sub(self.parts.get(path).copied().unwrap_or(0))).sum();
		self.parts = parts;
		self.moments.add(time, shown.into_keys().collect(), came);
	}

	/// Inspects collected textures once and produces the honest upper-bound [`MemoryReport`].
	pub fn finish(self, mesh_stats: &HashMap<String, Arc<MeshStats>>, assets: &Assets) -> MemoryReport {
		self.finish_timeline(mesh_stats, assets).0
	}

	/// [`Self::finish`], and what the moments given to [`Self::add_seen`] load again.
	pub fn finish_timeline(self, mesh_stats: &HashMap<String, Arc<MeshStats>>, assets: &Assets) -> (MemoryReport, LoadingReport) {
		let Self { mesh_instances, wanted, sets, moments, delivery, .. } = self;
		let offline_assets = assets.with_offline(true);

		let mut mesh_mem = MeshMemory { unique: mesh_instances.len() as u64, ..Default::default() };
		let mut mesh_entries = Vec::with_capacity(mesh_instances.len());
		let mut mesh_data: Vec<u64> = Vec::with_capacity(mesh_instances.len());
		let mut missing_mesh_ids = Vec::new();
		for (id, instances) in mesh_instances {
			mesh_mem.instances += instances;
			if let Some(stats) = mesh_stats.get(&id) {
				mesh_mem.loaded += 1;
				mesh_mem.file_bytes += stats.file_bytes;
				mesh_mem.vertex_bytes += stats.vertex_bytes;
				mesh_mem.index_bytes += stats.index_bytes;
				mesh_mem.skinning_bytes += stats.skinning_bytes;
				mesh_mem.gpu_bytes += stats.gpu_bytes;
				mesh_data.push(40 * u64::from(stats.vertices) + 4 * u64::from(stats.indices));
				mesh_entries.push(MeshEntry {
					id,
					instances,
					vertices: stats.vertices,
					indices: stats.indices,
					lods: stats.lods.len(),
					skinned: stats.skinned,
					file_bytes: stats.file_bytes,
					vertex_bytes: stats.vertex_bytes,
					index_bytes: stats.index_bytes,
					skinning_bytes: stats.skinning_bytes,
					gpu_bytes: stats.gpu_bytes,
				});
			} else {
				mesh_mem.missing += 1;
				mesh_mem.missing_instances += instances;
				missing_mesh_ids.push(id);
			}
		}
		mesh_entries.sort_by(|a, b| b.gpu_bytes.cmp(&a.gpu_bytes).then_with(|| a.id.cmp(&b.id)));
		mesh_entries.truncate(TOP_LIST);
		mesh_mem.top = mesh_entries;
		mesh_mem.spare_bytes = spare_mesh_bytes(&mut mesh_data);

		// Phase 1: inspect every texture from disk/memory once, without the network.
		let mut infos = TextureInfos::new();
		let textures: Vec<(&String, &TextureWanted)> = wanted.iter().collect();
		let probed: Vec<(&String, &TextureWanted, Option<TextureInfo>)> = textures.into_par_iter().map(|(key, item)| (key, item, inspect(&item.uri, &offline_assets))).collect();
		let mut needs_network: Vec<(&String, &TextureWanted)> = Vec::new();
		for (key, item, info) in probed {
			if info.is_some() || assets.offline() || !is_downloaded(&item.uri) {
				infos.insert(key.clone(), info);
			} else {
				needs_network.push((key, item));
			}
		}

		// Phase 2: download and inspect the ones not on disk.
		if !needs_network.is_empty() {
			assets.warm(&needs_network.iter().map(|(_, item)| Download::Asset(item.uri.clone())).collect::<Vec<_>>());
			let fetched: Vec<(String, Option<TextureInfo>)> = needs_network.into_par_iter().map(|(key, item)| (key.clone(), inspect(&item.uri, assets))).collect();
			infos.extend(fetched);
		}

		let mut tex_mem = TextureMemory { unique: wanted.len() as u64, ..Default::default() };
		let mut tex_entries = Vec::with_capacity(wanted.len());
		let mut missing_tex_ids = Vec::new();
		let mut excluded_texture_ids = BTreeSet::new();
		for (id, item) in wanted {
			tex_mem.references += item.references;
			let Some(Some(info)) = infos.get(&id) else {
				tex_mem.missing += 1;
				tex_mem.missing_references += item.references;
				if !delivery.excluded.is_empty()
					&& let Ok(ContentId::Asset { id: asset, version: None }) = ContentId::parse(&item.uri)
					&& delivery.excluded.contains(&asset.to_string())
				{
					excluded_texture_ids.insert(id.clone());
				}
				missing_tex_ids.push(id);
				continue;
			};
			let entry = build_texture_entry(id, &item, info);
			tex_mem.loaded += 1;
			tex_mem.file_bytes += entry.file_bytes;
			tex_mem.rgba8_base_bytes += entry.rgba8_base_bytes;
			tex_mem.rgba8_mip_bytes += entry.rgba8_mip_bytes;
			tex_mem.desktop_bc_mip_bytes += entry.desktop_bc_mip_bytes;
			tex_mem.mobile_etc2_mip_bytes += entry.mobile_etc2_mip_bytes;
			let bucket = match entry.source {
				TextureSource::Upload => &mut tex_mem.sources.upload,
				TextureSource::Local => &mut tex_mem.sources.local,
				TextureSource::Studio => &mut tex_mem.sources.studio,
			};
			bucket.count += 1;
			bucket.file_bytes += entry.file_bytes;
			bucket.rgba8_mip_bytes += entry.rgba8_mip_bytes;
			bucket.desktop_bc_mip_bytes += entry.desktop_bc_mip_bytes;
			bucket.mobile_etc2_mip_bytes += entry.mobile_etc2_mip_bytes;
			tex_entries.push(entry);
		}
		tex_mem.file_bytes_partial = tex_mem.missing > 0;
		tex_entries.sort_by(|a, b| b.rgba8_mip_bytes.cmp(&a.rgba8_mip_bytes).then_with(|| a.id.cmp(&b.id)));
		tex_entries.truncate(TOP_LIST);
		tex_mem.top = tex_entries;

		let uncounted_assets = mesh_mem.missing + tex_mem.missing;
		let partial = uncounted_assets > 0;
		let uncounted_bytes = partial.then(|| {
			let mut parts = Vec::new();
			if mesh_mem.missing > 0 {
				parts.push(format!("{} missing meshes ({} instances)", mesh_mem.missing, mesh_mem.missing_instances));
			}
			if tex_mem.missing > 0 {
				parts.push(format!("{} missing textures ({} references)", tex_mem.missing, tex_mem.missing_references));
			}
			format!("unknown: bytes of {} could not be read; reported totals exclude them and are partial", parts.join(", "))
		});
		// A delivered pack may still need the dimensions of an excluded direct upload.
		if !excluded_texture_ids.is_empty() {
			for key in sets.iter().flat_map(|(set, _)| set.maps.iter().flatten()) {
				excluded_texture_ids.remove(key);
			}
		}
		let missing = MissingMemory {
			meshes: mesh_mem.missing,
			mesh_instances: mesh_mem.missing_instances,
			textures: tex_mem.missing,
			texture_references: tex_mem.missing_references,
			assets: uncounted_assets,
			uncounted_bytes,
			mesh_ids: missing_mesh_ids,
			texture_ids: missing_tex_ids,
			excluded_texture_ids,
		};
		let mesh_total = mesh_mem.gpu_bytes + mesh_mem.spare_bytes;
		let total_gpu_bytes = TotalGpuBytes {
			partial,
			uncounted_assets,
			rgba8: mesh_total + tex_mem.rgba8_mip_bytes,
			desktop_bc: mesh_total + tex_mem.desktop_bc_mip_bytes,
			mobile_etc2: mesh_total + tex_mem.mobile_etc2_mip_bytes,
		};
		// Built-ins are separate from authored assets. Read each map once even when many parts use it.
		let mut missing_builtin_maps = Vec::new();
		for key in delivery.builtins {
			if infos.entry(key.clone()).or_insert_with(|| inspect(&key, assets)).is_none() {
				missing_builtin_maps.push(key);
			}
		}
		let look_count = sets.len() as u64;
		let seen_looks = sets.iter().filter(|(_, pixels)| *pixels > 0.0).count() as u64;
		let (sets, moments) = resident_images(sets, moments, &infos);
		let bytes: Vec<u64> = sets.iter().map(|(set, _)| set.bytes(&infos, f32::INFINITY)).collect();
		let client = moments.peak(&bytes).map(|(_, total)| total).or_else(|| (!delivery.requested.is_empty()).then_some(0)).map(|world_bytes| {
			let mut client = client_textures(&sets, world_bytes, &infos);
			client.sets = look_count;
			client.seen_sets = seen_looks;
			client.excluded_asset_ids = delivery.requested.intersection(&delivery.excluded).cloned().collect();
			client.requested_asset_ids = delivery.requested;
			client.surface_packs = delivery.surface_packs;
			client.missing_builtin_maps = missing_builtin_maps;
			client
		});
		// (what a GUI's image does when it leaves was not measured)
		let named: Vec<Loaded> = sets
			.iter()
			.map(|(set, _)| Loaded { name: set.maps.iter().flatten().next().or(set.mask_normal.as_ref()).cloned().unwrap_or_default(), steps: if set.gui { Vec::new() } else { set.steps(&infos) } })
			.collect();
		let report = MemoryReport {
			partial,
			missing,
			meshes: mesh_mem,
			textures: tex_mem,
			total_gpu_bytes,
			client,
			..MemoryReport::default()
		};
		(report, loading::report(&moments, &named))
	}
}

#[doc(hidden)]
pub fn client_textures(sets: &[(MapSet, f32)], world_bytes: u64, infos: &TextureInfos) -> ClientTextures {
	ClientTextures {
		sets: sets.len() as u64,
		seen_sets: sets.iter().filter(|(_, pixels)| *pixels > 0.0).count() as u64,
		seen_bytes: sets.iter().map(|(set, pixels)| set.bytes(infos, *pixels)).sum(),
		world_bytes,
		kept_limit_bytes: loading::KEPT_BYTES,
		requested_asset_ids: BTreeSet::new(),
		surface_packs: BTreeMap::new(),
		excluded_asset_ids: BTreeSet::new(),
		missing_builtin_maps: Vec::new(),
		basis: BasisNote {
			basis: "derived",
			detail: "from the uploads' sizes and a client's GraphicsTexture memory: BC1/BC3 mip chains shared across looks, metalness and roughness in one, including the emissive mask on processed surface packs. Of each picture the smallest version 1.535 times as large as one of it stands on the screen, by how a mesh spreads it, its nearest point and the window's area; about a third of that for particles at the closest point of their flight bounds. What no view draws loads its smallest version, an effect out of view nothing. Built-in base maps count when available. seenBytes assumes delivery except for the IDs in excludedAssetIds. A client still loading images can hold less. Use worldBytes for all sets at full size.",
			settle_with: Some("Stats:GetMemoryUsageMbForTag(GraphicsTexture) of a client that has the place's images, at the same views."),
		},
	}
}

/// Concise single-line memory summary for `analysis.txt` and `cost` reports.
pub fn summary_line(memory: &MemoryReport, phone: bool) -> String {
	let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
	let m = &memory.meshes;
	let t = &memory.textures;
	let tot = &memory.total_gpu_bytes;
	let kind_label = if memory.partial { "PARTIAL upper-bound estimate" } else { "upper-bound estimate" };
	let mesh_part = if m.missing > 0 {
		format!("{} unique meshes ({} loaded, {} missing — bytes uncounted; {:.2} MB est GPU, {:.2} MB files)", m.unique, m.loaded, m.missing, mb(m.gpu_bytes + m.spare_bytes), mb(m.file_bytes))
	} else {
		format!("{} unique meshes ({:.2} MB est GPU, {:.2} MB files)", m.unique, mb(m.gpu_bytes + m.spare_bytes), mb(m.file_bytes))
	};
	let (format_tag, tex_compressed, tot_compressed) = if phone {
		("ETC2", t.mobile_etc2_mip_bytes, tot.mobile_etc2)
	} else {
		("BCn", t.desktop_bc_mip_bytes, tot.desktop_bc)
	};
	let source_bytes = |s: &TextureSourceTotals| if phone { s.mobile_etc2_mip_bytes } else { s.desktop_bc_mip_bytes };
	let mut prov = Vec::new();
	if t.sources.upload.count > 0 {
		prov.push(format!("{} uploads ({:.2} MB {format_tag})", t.sources.upload.count, mb(source_bytes(&t.sources.upload))));
	}
	if t.sources.local.count > 0 {
		prov.push(format!("{} local", t.sources.local.count));
	}
	if t.sources.studio.count > 0 {
		prov.push(format!("{} studio", t.sources.studio.count));
	}
	if t.missing > 0 {
		prov.push(format!("{} missing — bytes uncounted", t.missing));
	} else {
		prov.push("0 missing".into());
	}
	let total_prefix = if memory.partial { "PARTIAL total est GPU upper bound" } else { "total est GPU upper bound" };
	let tail = if memory.partial {
		format!("uncounted: {} meshes, {} textures; excludes built-in materials, primitives, terrain, UI", m.missing, t.missing)
	} else {
		"excludes built-in materials, primitives, terrain, UI".into()
	};
	let basis_desc = if phone {
		"measured files, assumed mesh layout, derived full-chain ETC2 & RGBA8, no ASTC"
	} else {
		"measured files, assumed mesh layout, derived full-chain BC1/BC3 & RGBA8"
	};
	format!(
		"memory ({kind_label}; {basis_desc}): {mesh_part}, {} unique textures ({}; {:.2} MB {format_tag}, {:.2} MB RGBA8, {:.2} MB files); {total_prefix} {:.2} MB {format_tag} / {:.2} MB RGBA8 ({tail})",
		t.unique,
		prov.join(", "),
		mb(tex_compressed),
		mb(t.rgba8_mip_bytes),
		mb(t.file_bytes),
		mb(tot_compressed),
		mb(tot.rgba8)
	)
}

/// What a desktop client has loaded of the textures, for `analysis.txt`.
pub fn client_line(memory: &MemoryReport) -> Option<String> {
	let client = memory.client.as_ref()?;
	let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
	Some(format!(
		"client textures (estimate): {:.1} MB loaded for these views ({} of {} sets of maps), {:.1} MB with all of the world loaded whole, and up to {:.0} MB more of what has left it",
		mb(client.seen_bytes),
		client.seen_sets,
		client.sets,
		mb(client.world_bytes),
		mb(client.kept_limit_bytes)
	))
}

/// Warn about the first [`TOP_LIST`] missing textures after delivery exclusions. The inventory keeps every missing key.
pub fn missing_texture_warnings(memory: &MemoryReport) -> Vec<String> {
	let missing = &memory.missing;
	let mut ids = missing.texture_ids.iter().filter(|id| !missing.excluded_texture_ids.contains(*id));
	let mut out: Vec<String> = ids
		.by_ref()
		.take(TOP_LIST)
		.map(|id| format!("texture not loaded (bytes uncounted): {id}"))
		.collect();
	let omitted = ids.count();
	if omitted > 0 {
		out.push(format!("texture not loaded (bytes uncounted): +{omitted} more missing textures (see memory.missing.textureIds)"));
	}
	out
}

struct PackMaps {
	color: Option<String>,
	normal: Option<String>,
	metalness: Option<String>,
	roughness: Option<String>,
	emissive: Option<String>,
}

fn parse_pack_xml(bytes: &[u8]) -> Option<PackMaps> {
	let text = std::str::from_utf8(bytes).ok()?;
	if !text.contains("<texturepack_version>") {
		return None;
	}
	let tag = |name: &str| -> Option<String> {
		let open = format!("<{name}");
		let mut from = 0;
		let start = loop {
			let at = text[from..].find(&open)? + from + open.len();
			match text[at..].chars().next() {
				Some('>') => break at + 1,
				Some(' ') => break text[at..].find('>')? + at + 1,
				_ => from = at,
			}
		};
		let end = text[start..].find('<')? + start;
		let value = text[start..end].trim();
		(!value.is_empty()).then(|| value.to_string())
	};
	let map = |name: &str| -> Option<String> {
		let value = tag(name)?;
		Some(if value.bytes().all(|byte| byte.is_ascii_digit()) { format!("rbxassetid://{value}") } else { value })
	};
	Some(PackMaps {
		color: map("color"),
		normal: map("normal"),
		metalness: map("metalness"),
		roughness: map("roughness"),
		emissive: map("emissive"),
	})
}

fn add_uri(out: &mut BTreeMap<String, TextureWanted>, uri: &str, is_normal: bool) {
	add_map(out, uri, is_normal, false);
}

/// [`add_uri`] for a map that may be read uncompressed (a Pixelated Decal, Texture or SurfaceAppearance).
fn add_map(out: &mut BTreeMap<String, TextureWanted>, uri: &str, is_normal: bool, uncompressed: bool) {
	if uri.trim().is_empty() {
		return;
	}
	let key = meshes::canonical(uri);
	out.entry(key)
		.and_modify(|item| {
			item.references += 1;
			item.is_normal |= is_normal;
			item.uncompressed |= uncompressed;
		})
		.or_insert_with(|| TextureWanted {
			uri: uri.to_string(),
			is_normal,
			uncompressed,
			gui: false,
			references: 1,
		});
}

/// The maps of a texture pack.
fn add_pack(out: &mut BTreeMap<String, TextureWanted>, packs: &mut HashMap<String, Option<PackMaps>>, assets: &Assets, pack: &str, uncompressed: bool) {
	let Some(maps) = packs.entry(meshes::canonical(pack)).or_insert_with(|| assets.fetch(pack).ok().and_then(|f| parse_pack_xml(&f.bytes))) else {
		// Pack XML could not be read; record the pack itself so it surfaces under `missing`.
		return add_uri(out, pack, false);
	};
	for (map, is_normal) in [(&maps.color, false), (&maps.normal, true), (&maps.metalness, false), (&maps.roughness, false), (&maps.emissive, false)] {
		if let Some(uri) = map {
			add_map(out, uri, is_normal, uncompressed);
		}
	}
}

/// The images the shown objects of a GUI draw, from `referent` down.
fn add_gui_images(out: &mut BTreeMap<String, TextureWanted>, dom: &rbx_dom_weak::WeakDom, referent: rbx_dom_weak::types::Ref) {
	let mut stack = vec![referent];
	while let Some(current) = stack.pop() {
		let Some(object) = dom.get_by_ref(current).filter(|object| props::bool(object, "Visible", true)) else { continue };
		if matches!(object.class.as_str(), "ImageLabel" | "ImageButton")
			&& props::f32(object, "ImageTransparency", 0.0) < 1.0
			&& let Some(image) = props::content(object, &["ImageContent", "Image"])
		{
			let wanted = out.entry(format!("{} (GUI)", meshes::canonical(&image))).or_insert_with(|| TextureWanted {
				uri: image,
				is_normal: false,
				uncompressed: true,
				gui: true,
				references: 0,
			});
			wanted.references += 1;
		}
		stack.extend(object.children().iter().rev());
	}
}

fn collect_scene_textures(
	scene: &Scene,
	assets: &Assets,
	pack_cache: &mut HashMap<String, Option<PackMaps>>,
	out: &mut BTreeMap<String, TextureWanted>,
) {
	for gui in scene.guis.iter().filter_map(|gui| gui.dom.as_ref()) {
		add_gui_images(out, &gui.dom, gui.root);
	}
	for part in &scene.parts {
		if let Some(texture) = &part.texture {
			add_uri(out, texture, false);
		}
		for decal in &part.decals {
			if !decal.texture.is_empty() {
				add_map(out, &decal.texture, false, decal.surface.pixelated);
			}
			for (map, is_normal) in [(&decal.surface.normal_map, true), (&decal.surface.metalness_map, false), (&decal.surface.roughness_map, false), (&decal.surface.emissive_mask, false)] {
				if let Some(uri) = map {
					add_map(out, uri, is_normal, decal.surface.pixelated);
				}
			}
			if let Some(pack) = decal.drawn_pack() {
				add_pack(out, pack_cache, assets, pack, decal.surface.pixelated);
			}
		}
		if let Some(appearance) = &part.surface_appearance {
			let explicit = [
				(&appearance.color_map, false),
				(&appearance.normal_map, true),
				(&appearance.metalness_map, false),
				(&appearance.roughness_map, false),
				(&appearance.emissive_mask, false),
			];
			{
				let mut any = false;
				for (map, is_normal) in explicit {
					if let Some(uri) = map {
						any = true;
						add_map(out, uri, is_normal, appearance.pixelated);
					}
				}
				if !any && let Some(pack) = appearance.texture_pack.as_deref() {
					add_pack(out, pack_cache, assets, pack, appearance.pixelated);
				}
			}
		}
		if let Some(composite) = &part.composite {
			for layer in composite.layers() {
				add_uri(out, &layer.image, false);
			}
		}
		if let Some(variant) = scene.materials.variant(part.material, &part.material_variant) {
			let mut any = false;
			for (map, is_normal) in [
				(&variant.color_map, false),
				(&variant.normal_map, true),
				(&variant.metalness_map, false),
				(&variant.roughness_map, false),
				(&variant.emissive_mask, false),
			] {
				if let Some(uri) = map {
					any = true;
					add_uri(out, uri, is_normal);
				}
			}
			if !any && let Some(pack) = variant.texture_pack.as_deref() {
				add_pack(out, pack_cache, assets, pack, false);
			}
		}
	}
	for emitter in &scene.particles {
		if let Some(texture) = &emitter.texture {
			add_uri(out, texture, false);
		}
		let (detail, warp) = emitter.layer_textures();
		for texture in detail.into_iter().chain(warp) {
			add_uri(out, texture, false);
		}
	}
	for beam in &scene.beams {
		if let Some(texture) = &beam.texture {
			add_uri(out, texture, false);
		}
	}
	for trail in &scene.trails {
		if let Some(texture) = &trail.texture {
			add_uri(out, texture, false);
		}
	}
	if let Some(sky) = &scene.environment.sky {
		for face in &sky.skybox {
			if !is_default_sky_texture(face) {
				add_uri(out, face, false);
			}
		}
		if !is_default_sky_texture(&sky.sun_texture) {
			add_uri(out, &sky.sun_texture, false);
		}
		if !is_default_sky_texture(&sky.moon_texture) {
			add_uri(out, &sky.moon_texture, false);
		}
	}
}

/// A cached component can be readable even though the client cannot fetch its processed pack.
/// Conversely a pack can be served without granting access to the individual uploads.
#[derive(Default)]
struct Delivery {
	surface_packs: BTreeMap<String, SurfacePack>,
	requested: BTreeSet<String>,
	excluded: BTreeSet<String>,
	builtins: BTreeSet<String>,
}

impl Delivery {
	fn available(&mut self, uri: &str) -> bool {
		let Ok(ContentId::Asset { id, version: None }) = ContentId::parse(uri) else { return true };
		let id = id.to_string();
		let available = !self.excluded.contains(&id);
		self.requested.insert(id);
		available
	}

	fn maps(&mut self, maps: [Option<&str>; 5], pack: Option<&str>, packs: &HashMap<String, Option<PackMaps>>, uncompressed: bool) -> Option<MapSet> {
		let Some(pack) = pack else {
			return MapSet::new(maps.map(|uri| uri.filter(|uri| self.available(uri))), uncompressed);
		};
		if !self.available(pack) {
			return None;
		}
		if maps.iter().flatten().any(|map| !map.is_empty()) {
			return MapSet::new(maps, uncompressed);
		}
		let pack = packs.get(&meshes::canonical(pack))?.as_ref()?;
		MapSet::new([&pack.color, &pack.normal, &pack.metalness, &pack.roughness, &pack.emissive].map(Option::as_deref), uncompressed)
	}

	fn image(&mut self, uri: &str) -> Option<MapSet> {
		MapSet::new([Some(uri), None, None, None, None], false).filter(|_| self.available(uri))
	}
}

/// A set of maps the world shows.
struct Shown {
	set: MapSet,
	/// How large one picture of it stands on the screen (0: no view draws it, infinity: loaded whole).
	pixels: f32,
	/// An effect's.
	effect: bool,
}

/// The sets of maps `scene` shows. Skies and GUIs count whole, and what the parts under the paths `preloaded` wear.
fn map_sets(scene: &Scene, packs: &HashMap<String, Option<PackMaps>>, seen: &Seen, preloaded: &[String], delivery: &mut Delivery, loaded: impl Fn(&MapSet) -> bool) -> Vec<Shown> {
	let mut materials = BTreeMap::<u32, f32>::new();
	let mut out = Vec::new();
	for (index, part) in scene.parts.iter().enumerate() {
		let sight = seen.parts.get(&index);
		let under = |path: &String| part.path.strip_prefix(path.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
		let whole = preloaded.iter().any(under);
		// a picture that spans so many studs of the part
		let mut wear = |set: Option<MapSet>, studs: f32| {
			let pixels = if whole { f32::INFINITY } else { sight.map_or(0.0, |sight| sight.pixels * studs) };
			out.extend(set.map(|set| Shown { set, pixels, effect: false }));
		};
		let size = sight.map_or(part.size, |sight| sight.size);
		for decal in part.decals.iter().filter(|decal| decal.transparency < 1.0) {
			let surface = &decal.surface;
			let maps = [Some(decal.texture.as_str()), surface.normal_map.as_deref(), surface.metalness_map.as_deref(), surface.roughness_map.as_deref(), surface.emissive_mask.as_deref()];
			let area = match &decal.tiling {
				Some(tiling) => tiling.studs_per_tile_u * tiling.studs_per_tile_v,
				None => face_size(size, decal.face).iter().zip(decal.uv_scale).map(|(studs, pictures)| studs / pictures.abs().max(1e-3)).product(),
			};
			wear(delivery.maps(maps, decal.drawn_pack().map(String::as_str), packs, surface.pixelated), area.abs().sqrt());
		}
		if part.transparency >= 1.0 || part.shadow_only {
			continue;
		}
		let longest = size.max_element();
		let on_mesh = sight.and_then(|sight| sight.spans).unwrap_or(longest);
		if let Some(look) = &part.surface_appearance {
			let maps = [&look.color_map, &look.normal_map, &look.metalness_map, &look.roughness_map, &look.emissive_mask];
			if let Some(pack) = &look.texture_pack
				&& let Ok(ContentId::Asset { id, version: None }) = ContentId::parse(pack)
				&& maps.iter().any(|map| map.is_some())
			{
				delivery.surface_packs.entry(id.to_string()).or_insert_with(|| SurfacePack {
					maps: maps.map(|map| map.as_deref().map(meshes::canonical)),
					alpha_mode: look.alpha_mode,
					pixelated: look.pixelated,
				});
			}
			let set = delivery.maps(maps.map(Option::as_deref), look.texture_pack.as_deref(), packs, look.pixelated);
			wear(set.map(|set| MapSet { packed: look.texture_pack.is_some(), ..set }), on_mesh);
		} else if let Some(texture) = &part.texture {
			wear(delivery.image(texture), on_mesh);
		} else if part.composite.is_none() && crate::scene::extract::mesh_type::shows_material(part) {
			if let Some(variant) = scene.materials.variant(part.material, &part.material_variant) {
				let maps = [&variant.color_map, &variant.normal_map, &variant.metalness_map, &variant.roughness_map, &variant.emissive_mask];
				wear(delivery.maps(maps.map(Option::as_deref), variant.texture_pack.as_deref(), packs, false), variant.studs_per_tile);
			} else {
				let most = materials.entry(part.material).or_default();
				*most = most.max(sight.map_or(0.0, |s| s.pixels));
			}
		}
		if let Some(composite) = &part.composite {
			for layer in composite.layers() {
				wear(delivery.image(&layer.image), longest);
			}
		}
	}
	for (material, pixels) in materials {
		let Some(base) = crate::render::materials::built_in_textures(material, scene.materials.use_2022) else { continue };
		let [color, normal, metalness, roughness] = base.maps;
		if let Some(set) = MapSet::new([color, normal, metalness, roughness, None], false) {
			delivery.builtins.extend(set.maps.iter().flatten().cloned());
			out.push(Shown { set, pixels: pixels * base.studs_per_tile, effect: false });
		}
	}
	let whole = |set: MapSet| Shown { set, pixels: f32::INFINITY, effect: false };
	for (index, emitter) in scene.particles.iter().enumerate() {
		// A disabled emitter can still show particles, including an explicit Emit. Its idle images still
		// count in the authored inventory (collect_scene_textures), but need not be loaded for the client.
		let pixels = seen.emitter_pixels.get(index).copied().unwrap_or_else(|| seen.effects.get(&emitter.path).copied());
		let active = pixels.is_some() && (emitter.enabled || emitter.births.as_ref().is_some_and(|births| !births.is_empty()) || emitter.bursts.iter().any(|&(_, count)| count > 0));
		let (detail, warp) = emitter.layer_textures();
		for texture in emitter.texture.as_deref().into_iter().chain(detail).chain(warp) {
			if let Some(set) = MapSet::new([Some(texture), None, None, None, None], false)
				&& (active || loaded(&set))
				&& delivery.available(texture)
			{
				out.push(Shown { set, pixels: pixels.unwrap_or(0.0), effect: true });
			}
		}
	}
	let beams = scene.beams.iter().filter_map(|beam| Some((beam.referent, &beam.path, beam.texture.as_deref()?)));
	let trails = scene.trails.iter().filter_map(|trail| Some((trail.referent, &trail.path, trail.texture.as_deref()?)));
	for (referent, path, texture) in beams.chain(trails) {
		let pixels = match &seen.ribbon_pixels {
			Some(ribbons) => ribbons.get(&referent),
			None => seen.effects.get(path),
		};
		if let Some(set) = MapSet::new([Some(texture), None, None, None, None], false)
			&& (pixels.is_some() || loaded(&set))
			&& delivery.available(texture)
		{
			out.push(Shown { set, pixels: pixels.copied().unwrap_or(0.0), effect: true });
		}
	}
	if let Some(sky) = &scene.environment.sky {
		for texture in sky.skybox.iter().chain([&sky.sun_texture, &sky.moon_texture]).filter(|texture| !is_default_sky_texture(texture)) {
			out.extend(delivery.image(texture).map(whole));
		}
	}
	let mut images = BTreeMap::new();
	for gui in scene.guis.iter().filter_map(|gui| gui.dom.as_ref()) {
		add_gui_images(&mut images, &gui.dom, gui.root);
	}
	out.extend(images.into_iter().filter(|(_, item)| delivery.available(&item.uri)).map(|(key, _)| whole(MapSet { maps: [Some(key), None, None, None, None], mask_normal: None, packed: false, uncompressed: true, gui: true })));
	out
}

#[test]
fn opaque_png_shortcut_obeys_the_decoders_side_limit() {
	use r_object_image::Origin;
	let accepted = |origin: Origin, width: u32, height: u32| {
		let mut header = [0u8; 45];
		header[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
		header[8..12].copy_from_slice(&13u32.to_be_bytes());
		header[12..16].copy_from_slice(b"IHDR");
		header[16..20].copy_from_slice(&width.to_be_bytes());
		header[20..24].copy_from_slice(&height.to_be_bytes());
		header[24] = 8;
		header[25] = 2;
		header[37..41].copy_from_slice(b"IDAT");
		parse_png_opaque_header(origin, &header).is_some()
	};
	for origin in [Origin::Download, Origin::File] {
		let side = origin.largest_side();
		assert!(accepted(origin, side, side));
		assert!(!accepted(origin, side + 1, 1));
		assert!(!accepted(origin, 1, side + 1));
		assert!(!accepted(origin, u32::MAX, u32::MAX));
	}
}

/// Fast header-only reader for opaque RGB/grayscale PNGs (no alpha channel and no `tRNS` chunk),
/// avoiding full zlib pixel decompression when dimensions and opacity are known from headers alone.
fn parse_png_opaque_header(origin: r_object_image::Origin, bytes: &[u8]) -> Option<(u32, u32, u32, u32, PixelFormat, bool)> {
	if bytes.len() < 33 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
		return None;
	}
	let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
	let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
	let color_type = bytes[25];
	if width == 0 || height == 0 || width.max(height) > origin.largest_side() || !matches!(color_type, 0 | 2) {
		return None;
	}
	let mut offset = 33usize;
	while offset + 12 <= bytes.len() {
		let len = u32::from_be_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]]) as usize;
		let kind = &bytes[offset + 4..offset + 8];
		if kind == b"tRNS" {
			return None;
		}
		if kind == b"IDAT" {
			return Some((width, height, 1, 1, PixelFormat::Rgba8, false));
		}
		offset = offset.checked_add(12)?.checked_add(len)?;
	}
	None
}

/// The pixels across and down of a picture: a PNG's by its header, another's decoded.
pub(super) fn picture_size(uri: &str, assets: &Assets) -> Option<[f32; 2]> {
	let fetched = assets.fetch(uri).ok()?;
	let header = fetched.bytes.get(..24).filter(|header| header.starts_with(b"\x89PNG\r\n\x1a\n") && header[12..16] == *b"IHDR");
	let (width, height) = match header {
		Some(header) => {
			let length = |at: usize| u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
			(length(16), length(20))
		}
		None => inspect(uri, assets).map(|info| (info.width, info.height))?,
	};
	(width > 0 && height > 0).then_some([width as f32, height as f32])
}

/// The width and height of a PNG and whether a texel of it is less than opaque, read a row at a time. `None` where the whole image
/// has to be decoded to say so, or to say what is wrong with it.
#[doc(hidden)]
pub fn png_size(origin: r_object_image::Origin, bytes: &[u8]) -> Option<(u32, u32, bool)> {
	let mut rows = origin.png_rows(bytes)?;
	while rows.next_row().ok()?.is_some() {}
	Some((rows.width(), rows.height(), rows.has_alpha()))
}

fn inspect(uri: &str, assets: &Assets) -> Option<TextureInfo> {
	let fetched = assets.fetch(uri).ok()?;
	let source = match ContentId::parse(uri) {
		Ok(ContentId::StudioAsset(_)) => TextureSource::Studio,
		Ok(ContentId::File(_)) => TextureSource::Local,
		_ => TextureSource::Upload,
	};
	let origin = r_object_image::Origin::of(fetched.downloaded());
	if let Some((width, height, layers, depth, format, has_alpha)) = parse_png_opaque_header(origin, &fetched.bytes) {
		return Some(TextureInfo {
			source,
			width,
			height,
			layers,
			depth,
			format,
			has_alpha,
			file_bytes: fetched.bytes.len() as u64,
		});
	}
	let ext = uri.rsplit('.').next().filter(|ext| ext.len() <= 8).unwrap_or("");
	if !crate::scene::load::whole_files()
		&& !ext.eq_ignore_ascii_case("tga")
		&& let Some((width, height, has_alpha)) = png_size(origin, &fetched.bytes)
	{
		return Some(TextureInfo { source, width, height, layers: 1, depth: 1, format: PixelFormat::Rgba8, has_alpha, file_bytes: fetched.bytes.len() as u64 });
	}
	let image = origin.decode_with_extension(&fetched.bytes, ext).ok()?;
	Some(TextureInfo {
		source,
		width: image.width,
		height: image.height,
		layers: image.layers.max(1),
		depth: image.depth.max(1),
		format: image.format,
		has_alpha: image.has_alpha,
		file_bytes: fetched.bytes.len() as u64,
	})
}

fn format_name(format: PixelFormat) -> &'static str {
	match format {
		PixelFormat::Rgba8 => "rgba8",
		PixelFormat::Bc1 => "bc1",
		PixelFormat::Bc2 => "bc2",
		PixelFormat::Bc3 => "bc3",
		PixelFormat::Bc4 => "bc4",
		PixelFormat::Bc5 => "bc5",
		PixelFormat::Bc7 => "bc7",
	}
}

fn mip_chain_bytes(width: u32, height: u32, depth: u32, layers: u32, per_slice: impl Fn(u32, u32) -> u64) -> u64 {
	let mut w = width.max(1);
	let mut h = height.max(1);
	let mut d = depth.max(1);
	let layers = layers.max(1) as u64;
	let mut total = 0u64;
	loop {
		total += per_slice(w, h) * d as u64 * layers;
		if w == 1 && h == 1 && d == 1 {
			break;
		}
		w = (w >> 1).max(1);
		h = (h >> 1).max(1);
		d = (d >> 1).max(1);
	}
	total
}

fn block_bytes_for(w: u32, h: u32, bw: u32, bh: u32, bytes_per_block: u64) -> u64 {
	u64::from(w.div_ceil(bw)) * u64::from(h.div_ceil(bh)) * bytes_per_block
}

fn build_texture_entry(id: String, wanted: &TextureWanted, info: &TextureInfo) -> TextureEntry {
	let TextureWanted { is_normal, uncompressed, gui, references, .. } = *wanted;
	let rgba8_base_bytes = u64::from(info.width.max(1)) * u64::from(info.height.max(1)) * 4 * u64::from(info.depth.max(1)) * u64::from(info.layers.max(1));
	let rgba8_mip_bytes = mip_chain_bytes(info.width, info.height, info.depth, info.layers, |w, h| u64::from(w) * u64::from(h) * 4);
	let (bc_block_bytes, desktop_bc_format) = info.desktop_block(is_normal);
	let desktop_bc_mip_bytes = mip_chain_bytes(info.width, info.height, info.depth, info.layers, |w, h| block_bytes_for(w, h, 4, 4, bc_block_bytes));
	let (etc2_block_bytes, mobile_etc2_format) = if info.has_alpha { (16u64, "etc2_rgba8") } else { (8u64, "etc2_rgb8") };
	let mobile_etc2_mip_bytes = mip_chain_bytes(info.width, info.height, info.depth, info.layers, |w, h| block_bytes_for(w, h, 4, 4, etc2_block_bytes));
	let (desktop_bc_format, desktop_bc_mip_bytes, mobile_etc2_format, mobile_etc2_mip_bytes) =
		if uncompressed && info.format.block_bytes().is_none() { ("rgba8", rgba8_mip_bytes, "rgba8", rgba8_mip_bytes) } else { (desktop_bc_format, desktop_bc_mip_bytes, mobile_etc2_format, mobile_etc2_mip_bytes) };
	// (client 0.751, the GraphicsTexture memory before and after one ImageLabel showed an image nothing had loaded: 2.00 times
	// its RGBA8 mip chain for 17 of 25 images, 128 x 128 to 1024 x 1024 and 512 x 256 among them, on the screen and on a
	// BillboardGui, with alpha and without. A phone's was not measured.)
	let (desktop_bc_format, desktop_bc_mip_bytes, mobile_etc2_format, mobile_etc2_mip_bytes) =
		if gui { ("rgba8 twice", 2 * rgba8_mip_bytes, "rgba8 twice", 2 * rgba8_mip_bytes) } else { (desktop_bc_format, desktop_bc_mip_bytes, mobile_etc2_format, mobile_etc2_mip_bytes) };
	TextureEntry {
		id,
		references,
		source: info.source,
		width: info.width,
		height: info.height,
		layers: info.layers,
		depth: info.depth,
		format: format_name(info.format),
		desktop_bc_format,
		mobile_etc2_format,
		has_alpha: info.has_alpha,
		file_bytes: info.file_bytes,
		rgba8_base_bytes,
		rgba8_mip_bytes,
		desktop_bc_mip_bytes,
		mobile_etc2_mip_bytes,
	}
}

