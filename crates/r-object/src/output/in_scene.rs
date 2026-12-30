//! The asset resolver and sibling state directories.

use super::{checkout_dir, shared_state_dirs, state_dir, store_dir};
use std::path::PathBuf;

/// The other state dirs that used the content store (`r_object_assets::store::state_dirs`), looked in for
/// what neither this state dir nor the store keeps: texture files, GUI images.
pub fn other_state_dirs() -> &'static [PathBuf] {
	static DIRS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
	DIRS.get_or_init(|| store_dir().map(|store| r_object_assets::store::state_dirs(&store, &state_dir())).unwrap_or_default())
}

/// The asset resolver's settings for `state_dir`: its downloads shared with `R_OBJECT_SHARED_STATE_DIRS`'
/// and the content store's.
pub fn asset_config(state_dir: PathBuf, offline: bool) -> r_object_assets::AssetConfig {
	r_object_assets::AssetConfig { offline, repo_dir: checkout_dir(), shared: shared_state_dirs(), store: store_dir(), ..r_object_assets::AssetConfig::new(state_dir) }
}
