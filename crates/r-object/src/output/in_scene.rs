//! The checkout, state and shared store used by r-object and its hosts.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::write_atomic;

/// The folder that holds the default `out/` and, for a host, the `.cache` state dir. For a host (a
/// program that links this library): what [`set_repo_dir`] set, else the nearest folder above the
/// executable that holds a `Cargo.lock` ([`checkout_of`]), else `.`. r-object's own binary replaces this at
/// startup ([`init_binary`]) with its checkout, or with its state dir when it runs from none.
pub fn repo_dir() -> PathBuf {
	REPO_DIR.get_or_init(|| std::env::current_exe().ok().and_then(|exe| checkout_of(&exe)).unwrap_or_else(|| PathBuf::from("."))).clone()
}

/// Where `r-object studio capture` writes: the explicit `--out`, else `out/studio-capture.png`, relative to
/// the working directory in a checkout (as it always was) or under the state dir for a standalone
/// binary, whose working directory is not ours to write into.
pub fn studio_capture_path(out: Option<PathBuf>) -> Result<PathBuf> {
	let default = Path::new("out/studio-capture.png");
	match out {
		Some(out) => Ok(out),
		None if checkout_dir().is_some() => Ok(default.to_path_buf()),
		None => Ok(repo_dir().join(default)),
	}
}

/// The checkout whose `.env`, r-interface and r-engine this process may use. A host always has one ([`repo_dir`]).
/// r-object's own binary has one only when it runs from an r-object checkout: `None` for a standalone binary,
/// which must not look in the working folder or beside itself.
pub fn checkout_dir() -> Option<PathBuf> {
	BINARY_CHECKOUT.get().cloned().unwrap_or_else(|| Some(repo_dir()))
}

/// For hosts: the checkout an executable belongs to, the nearest folder above it holding a
/// `Cargo.lock`. Any Cargo project counts, as a host is usually not r-object's own checkout.
pub fn checkout_of(exe: &Path) -> Option<PathBuf> {
	nearest_checkout(exe, |dir| dir.join("Cargo.lock").is_file())
}

/// For r-object's binary: the r-object checkout an executable belongs to, the nearest folder above it holding
/// a `Cargo.lock` and `crates/r-object/Cargo.toml`. Another Cargo project above a released binary is not
/// its checkout.
pub fn r_object_checkout_of(exe: &Path) -> Option<PathBuf> {
	nearest_checkout(exe, |dir| dir.join("Cargo.lock").is_file() && dir.join("crates/r-object/Cargo.toml").is_file())
}

/// The nearest folder above `exe` (not `exe` itself) that `is_checkout` accepts, canonical.
fn nearest_checkout(exe: &Path, is_checkout: impl Fn(&Path) -> bool) -> Option<PathBuf> {
	exe.ancestors().skip(1).find(|dir| is_checkout(dir))?.canonicalize().ok()
}

/// For hosts: sets [`repo_dir`] before anything reads it, such as a service's starter's checkout. It
/// does nothing once `repo_dir` has been read or set.
pub fn set_repo_dir(dir: PathBuf) {
	let _ = REPO_DIR.set(dir);
}

/// For r-object's binary: chooses its folders before anything reads them. A host never calls this and
/// keeps the defaults of [`repo_dir`] and [`state_dir`].
///
/// `source` is the executable whose checkout counts: the binary itself, or for a service (which runs
/// a copy from its state dir) the r-object that started it. `state` is `serve --state-dir`. The state dir
/// is that, else `R_OBJECT_STATE_DIR`, else `.cache` in the checkout, else `state/` in the per-user
/// cache, so a standalone binary never writes beside itself or into the working folder.
///
/// The only fallible step, finding the per-user cache, happens here so that the path getters stay
/// infallible. It must run first: it does nothing for what was already read or set.
pub fn init_binary(source: &Path, state: Option<PathBuf>) -> Result<()> {
	let checkout = r_object_checkout_of(source);
	let state = binary_state_dir(checkout.as_deref(), state)?;
	// without a checkout, the state dir also holds the default `out/`
	let repo = checkout.clone().unwrap_or_else(|| state.clone());
	set_repo_dir(repo);
	set_state_dir(state);
	let _ = BINARY_CHECKOUT.set(checkout);
	Ok(())
}

/// The absolute state dir of r-object's binary: `requested`, else `R_OBJECT_STATE_DIR`, else `.cache` in
/// `checkout`, else `state/` in the per-user cache.
fn binary_state_dir(checkout: Option<&Path>, requested: Option<PathBuf>) -> Result<PathBuf> {
	let state = match (requested.or_else(state_dir_from_env), checkout) {
		(Some(state), _) => state,
		(None, Some(checkout)) => checkout.join(".cache"),
		(None, None) => r_object_assets::store::user_cache_dir().context("no per-user cache directory; set R_OBJECT_STATE_DIR")?.join("state"),
	};
	std::path::absolute(state).context("resolving the state dir")
}

/// What [`repo_dir`] returns, once set or first read.
static REPO_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Set by [`init_binary`] and by nothing else: r-object's own checkout, `None` for a standalone binary.
/// Unset in a host.
static BINARY_CHECKOUT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

/// Where this process keeps its state: what [`set_state_dir`] fixed (r-object's binary does at startup, in
/// [`init_binary`]), else `R_OBJECT_STATE_DIR`, else `.cache` in a host's [`repo_dir`].
pub fn state_dir() -> PathBuf {
	if let Some(dir) = STATE_DIR.get() {
		return dir.clone();
	}
	state_dir_from_env().unwrap_or_else(|| repo_dir().join(".cache"))
}

/// `R_OBJECT_STATE_DIR`, unless it is unset or empty.
fn state_dir_from_env() -> Option<PathBuf> {
	std::env::var_os("R_OBJECT_STATE_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

/// Fixes the state dir for the rest of this process, so a service's pipeline, texture and GUI caches
/// follow its `--state-dir` and not the environment. It does nothing once the state dir has been set.
pub fn set_state_dir(dir: PathBuf) {
	let _ = STATE_DIR.set(dir);
}

static STATE_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The content store every build, checkout and state dir of the user shares (r_object_assets::store):
/// `R_OBJECT_STORE` (`0`: none), else `store/` in the per-user cache; none in unit tests. r-object's binary
/// uses `r_object_assets::store::standalone_dir` outside a checkout, else `default_dir` as a host does.
/// They differ in where macOS keeps the cache. The first call decides, so r-object's binary calls
/// [`init_binary`] before it.
pub fn store_dir() -> Option<PathBuf> {
	if crate::testing::on() {
		return None;
	}
	static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
	DIR.get_or_init(|| {
		let host = r_object_assets::store::default_dir;
		let standalone = r_object_assets::store::standalone_dir;
		default_store(BINARY_CHECKOUT.get(), host, standalone)
	})
	.clone()
}

/// Picks the store folder from what [`init_binary`] decided. `checkout` is `None` when it never ran
/// (a host), `Some(None)` for a standalone binary and `Some(Some(_))` for a binary in a checkout.
/// Only a standalone binary takes the new per-user folder; the others keep the store they have.
fn default_store(checkout: Option<&Option<PathBuf>>, host: impl FnOnce() -> Option<PathBuf>, standalone: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
	match checkout {
		Some(None) => standalone(),
		Some(Some(_)) | None => host(),
	}
}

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

/// A state dir's file `name` (what one learnt about this machine: the GPU its services start on, its
/// pipeline cache), else the content store's of the same name, which a state dir without one starts
/// from. A state dir's own goes to a store that has none (a state dir made before the store, whose
/// file is written again only when it changes, would otherwise never give it).
pub fn read_state_file(state_dir: &Path, name: &str) -> Option<Vec<u8>> {
	let store = store_dir().map(|store| store.join(name));
	match std::fs::read(state_dir.join(name)) {
		Ok(bytes) => {
			if let Some(store) = store.filter(|store| !store.is_file()) {
				let _ = write_atomic(&store, &bytes);
			}
			Some(bytes)
		}
		Err(_) => std::fs::read(store?).ok(),
	}
}

/// Writes a state dir's file `name` whole, and the content store's.
pub fn write_state_file(state_dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
	if let Some(store) = store_dir() {
		let _ = write_atomic(&store.join(name), bytes);
	}
	write_atomic(&state_dir.join(name), bytes)
}

/// `R_OBJECT_SHARED_STATE_DIRS` (paths separated by `;`, `:` off Windows): other state dirs whose
/// downloads this one shares (`r_object_assets::AssetConfig::shared`), such as another tool's `.cache`.
pub fn shared_state_dirs() -> Vec<PathBuf> {
	std::env::var_os("R_OBJECT_SHARED_STATE_DIRS").map(|dirs| std::env::split_paths(&dirs).filter(|dir| !dir.as_os_str().is_empty()).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_a_binary_without_a_checkout_uses_the_standalone_store() {
		// Distinct cache folders, as on macOS, even when this test runs on another platform.
		let root = std::env::temp_dir().join("r-object-store-selection");
		let host = || Some(root.join("home/.cache/r-object/store"));
		let standalone = || Some(root.join("home/Library/Caches/r-object/store"));
		let in_checkout = Some(root.join("checkout"));
		// init_binary never ran: a host
		assert_eq!(default_store(None, host, standalone), host());
		assert_eq!(default_store(Some(&in_checkout), host, standalone), host());
		assert_eq!(default_store(Some(&None), host, standalone), standalone());
	}

	#[test]
	fn studio_capture_keeps_the_checkout_default_and_explicit_paths() {
		// The unit tests run from a checkout; tests/standalone.rs covers the standalone default.
		assert!(checkout_dir().is_some());
		let default = PathBuf::from("out/studio-capture.png");
		assert_eq!(studio_capture_path(None).unwrap(), default);
		for explicit in [default, std::env::temp_dir().join("capture.png")] {
			assert_eq!(studio_capture_path(Some(explicit.clone())).unwrap(), explicit);
		}
	}

	#[test]
	fn an_executable_belongs_to_the_nearest_checkout_above_it_wherever_it_runs() {
		let root = std::env::temp_dir().join(format!("r-object-checkout-test-{}", std::process::id()));
		let repo = root.join("r-object");
		std::fs::create_dir_all(&repo).unwrap();
		std::fs::write(repo.join("Cargo.lock"), "").unwrap();
		let canonical = repo.canonicalize().unwrap();
		assert_eq!(checkout_of(&repo.join("target/release/host.exe")), Some(canonical.clone()));
		assert_eq!(r_object_checkout_of(&repo.join("target/release/r-object.exe")), None);
		std::fs::create_dir_all(repo.join("crates/r-object")).unwrap();
		std::fs::write(repo.join("crates/r-object/Cargo.toml"), "").unwrap();
		for exe in ["target/release/r-object.exe", "target/release/deps/r-object-0a1b.exe", "target-dist/release/r-object.exe", ".cache/bin/r-object-0.1.0-1-2.exe"] {
			assert_eq!(checkout_of(&repo.join(exe)), Some(canonical.clone()), "{exe}");
			assert_eq!(r_object_checkout_of(&repo.join(exe)), Some(canonical.clone()), "{exe}");
		}
		// a service copy in a state dir outside any checkout has none: serve takes its starter's (--source)
		assert_eq!(checkout_of(&root.join("state/bin/r-object-0.1.0-1-2.exe")), None);
		std::fs::remove_dir_all(&root).unwrap();
	}
}
