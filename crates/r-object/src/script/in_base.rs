//! Script inputs and the recording a run produces.

use std::path::PathBuf;

use serde_json::Value;

/// Whether an input names a script rather than a model, a place or an asset.
pub fn is_script(input: &str) -> bool {
	let lower = input.to_ascii_lowercase();
	lower.ends_with(".luau") || lower.ends_with(".lua")
}

/// What a script's run is given: `--context` (its Context fields, JSON), `--mount`
/// (`Service/Name=<dir|file>`, for its requires) and `--mode edit`.
#[derive(Default)]
pub struct Options<'a> {
	pub context: Option<&'a str>,
	pub mounts: &'a [String],
	/// Run as a plugin's code runs in Studio with no play test, not as a game's: it may write what only plugins may
	pub edit: bool,
	pub offline: bool,
}

/// A recorded run: the files r-object draws and what the run reported.
pub struct Recording {
	pub scene: PathBuf,
	pub playback: PathBuf,
	/// r-engine's summary (status, frames, instances, errors) with the error lines of `events.json`
	pub report: Value,
	pub errors: Vec<String>,
}
