use std::collections::BTreeMap;
use serde::Serialize;

/// What a view drew under levels of detail (in summary.json, each view's `lod`).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LodView {
	/// The graphics quality level drawn for (1-21)
	pub quality: u32,
	/// Whether what the quality culls was left out (`--lod roblox`; `levels`: the levels alone)
	pub cull: bool,
	/// Asked for with `--quality`, not with `--lod` (both leave out the same parts)
	#[serde(skip_serializing_if = "std::ops::Not::not")]
	pub client: bool,
	/// MeshParts whose fidelity steps (Performance, Automatic with more than one high-quality level)
	/// at each level of their chain (0: full detail), those the view leaves out not counted
	pub levels: [usize; 5],
	/// Parts the quality leaves out for being too far or too small
	pub culled: usize,
	/// Performance MeshParts past full detail whose mesh has no chain: the file drawn is the upload, its
	/// level-of-detail representation (which holds the levels Roblox made) did not load, and r-object draws
	/// them at full detail
	pub unchained: usize,
	/// Per mesh (its content URI) whose copies step: copies at each level and left out (the sixth). Empty for a live view
	/// (levels::KeptView), which would name every mesh again in each frame
	pub meshes: BTreeMap<String, [usize; 6]>,
}
