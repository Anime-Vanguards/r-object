//! A renderer fixture owns its state from creation, even if setting up the renderer fails.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Absolute measurements that depend on a built-in file only apply with that file installed.
/// The fixture still draws and checks the rules shared with the stand-in.
pub(super) fn compare_installed(assets: &r_object_assets::Assets, path: &str, what: &str) -> bool {
	if assets.studio_file(path).is_some() {
		return true;
	}
	assert!(std::env::var_os("R_OBJECT_REQUIRE_INSTALL").is_none_or(|value| value != "1"), "{what} needs an install with {path}");
	eprintln!("not compared: {what} needs an install with {path}");
	false
}

/// Escape a literal percent before adding escapes. A raw '#' starts a renderer key suffix.
pub(super) fn file_uri(path: &Path) -> String {
	let path = path.to_str().expect("a UTF-8 fixture path");
	#[cfg(windows)]
	let path = path.replace('\\', "/");
	let encoded = path.replace('%', "%25").replace(' ', "%20").replace('#', "%23").replace('?', "%3F");
	if encoded.starts_with('/') {
		format!("file://{encoded}")
	} else {
		format!("file:///{encoded}")
	}
}

pub(super) struct FixtureState(PathBuf);

impl FixtureState {
	pub(super) fn new(name: &str) -> Self {
		static NEXT: AtomicUsize = AtomicUsize::new(0);
		Self::create_in(&std::env::temp_dir(), &NEXT).unwrap_or_else(|error| panic!("creating renderer state for {name}: {error}"))
	}

	fn create_in(parent: &Path, next: &AtomicUsize) -> io::Result<Self> {
		let mut builder = fs::DirBuilder::new();
		builder.recursive(false);
		#[cfg(unix)]
		{
			use std::os::unix::fs::DirBuilderExt;
			builder.mode(0o700);
		}
		for _ in 0..128 {
			let id = next.fetch_add(1, Ordering::Relaxed);
			let path = parent.join(format!("r-object-render-{}-{id}", std::process::id()));
			match builder.create(&path) {
				Ok(()) => return Ok(Self(path)),
				Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
				Err(error) => return Err(error),
			}
		}
		Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free renderer state directory"))
	}

	pub(super) fn path(&self) -> &Path {
		&self.0
	}
}

impl Drop for FixtureState {
	fn drop(&mut self) {
		let _ = fs::remove_dir_all(&self.0);
	}
}

#[test]
fn a_collision_leaves_the_first_fixture_alone() {
	let parent = FixtureState::new("collision");
	let first = FixtureState::create_in(parent.path(), &AtomicUsize::new(0)).unwrap();
	let marker = first.path().join("marker");
	fs::write(&marker, b"first").unwrap();

	let second = FixtureState::create_in(parent.path(), &AtomicUsize::new(0)).unwrap();
	assert_ne!(first.path(), second.path());
	let path = second.path().to_owned();
	fs::write(path.join("marker"), b"second").unwrap();
	drop(second);
	assert!(!path.try_exists().unwrap());
	assert_eq!(fs::read(marker).unwrap(), b"first");
}

#[test]
fn failed_setup_removes_the_fixture_state() {
	fn setup(state: FixtureState) -> Result<(), &'static str> {
		fs::create_dir(state.path().join("images")).unwrap();
		fs::write(state.path().join("images/test"), b"test").unwrap();
		Err("setup failed")
	}

	let state = FixtureState::new("failed setup");
	let path = state.path().to_owned();
	assert_eq!(setup(state), Err("setup failed"));
	assert!(!path.try_exists().unwrap());
}

#[test]
fn file_uri_round_trips_literal_escapes_and_fragments() {
	let state = FixtureState::new("local file");
	let path = state.path().join("image %20#1.png");
	fs::write(&path, b"fixture").unwrap();
	let uri = file_uri(&path);
	assert!(uri.ends_with("/image%20%2520%231.png"));
	let r_object_assets::ContentId::File(decoded) = r_object_assets::ContentId::parse(&uri).unwrap() else {
		panic!("expected a local file");
	};
	assert_eq!(decoded, path);
	assert_eq!(fs::read(decoded).unwrap(), b"fixture");
}
