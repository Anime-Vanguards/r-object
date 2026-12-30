//! File identities shared by geometry, materials and environment maps.

use super::composite::in_draw as composite;

/// A content URI as the renderer's caches know it: a local file's URI with its length and modified
/// time appended, so a file rewritten under the same path is loaded again (the render service lives on
/// between jobs; r-object-assets re-reads such a file by the same stamp). Other URIs as they are.
/// Whether `uri` names a local file ([`content_key`] stamps its key with the file's).
#[doc(hidden)]
pub fn names_local_file(uri: &str) -> bool {
	if uri.starts_with(composite::KEY_PREFIX) {
		return composite::has_local_file(uri);
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return false;
	}
	matches!(r_object_assets::ContentId::parse(path), Ok(r_object_assets::ContentId::File(_)))
}

/// If `uri` (stripped of any `#fragment`) names a local file, takes its [`r_object_assets::FileSnapshot`].
#[doc(hidden)]
pub fn local_snapshot_for(uri: &str) -> Option<(std::path::PathBuf, r_object_assets::FileSnapshot)> {
	if uri.starts_with(composite::KEY_PREFIX) {
		return None;
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return None;
	}
	match r_object_assets::ContentId::parse(path) {
		Ok(r_object_assets::ContentId::File(file)) => r_object_assets::FileStamp::snapshot(&file).ok().map(|snap| (file, snap)),
		_ => None,
	}
}

#[doc(hidden)]
pub fn content_key(uri: &str) -> String {
	content_key_checked(uri).0
}

/// Like [`content_key`], also returning `true` when the file had to be hashed in full because its
/// volume provided no trusted OS change token.
#[doc(hidden)]
pub fn content_key_checked(uri: &str) -> (String, bool) {
	if uri.starts_with(composite::KEY_PREFIX) {
		let (keyed, untrusted) = composite::stamped_key_checked(uri);
		return (keyed, untrusted > 0);
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	// a URI with a scheme other than file: (rbxassetid://, a composite's key) names no
	// local file, and parsing a key no scheme matches looks for one on disk: 36,500 file probes in the
	// first frame of a 5,000-part map, 220 in every frame after it
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return (uri.to_string(), false);
	}
	match r_object_assets::ContentId::parse(path) {
		Ok(r_object_assets::ContentId::File(file)) => match r_object_assets::FileStamp::of(&file) {
			Some(stamp) => (stamp.stamp_uri(uri), stamp.is_untrusted_hash()),
			None => (uri.to_string(), false),
		},
		_ => (uri.to_string(), false),
	}
}
