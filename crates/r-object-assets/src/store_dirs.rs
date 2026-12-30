/// The store's folder for a program that links the library (a host): `R_OBJECT_STORE` (`0`, `off` or
/// empty: none), else `%LOCALAPPDATA%\r-object\store` on Windows, `$XDG_CACHE_HOME/r-object/store` or
/// `~/.cache/r-object/store` elsewhere. r-object's own binary uses it too when it runs from a checkout, so a
/// store that checkout builds already have stays where it is.
pub fn default_dir() -> Option<PathBuf> {
	store_in(host_cache_dir)
}

/// The store's folder for r-object's binary outside a checkout: `R_OBJECT_STORE` as in [`default_dir`], else
/// `store/` in [`user_cache_dir`]. Hosts and binaries in a checkout use [`default_dir`] instead.
pub fn standalone_dir() -> Option<PathBuf> {
	store_in(user_cache_dir)
}

/// The per-user cache folder a host has always used. It is [`user_cache_dir`] except on macOS, where
/// it is `~/.cache/r-object` as on Linux, not `~/Library/Caches/r-object`.
fn host_cache_dir() -> Option<PathBuf> {
	host_cache_dir_for(std::env::consts::OS, |name| std::env::var_os(name).map(PathBuf::from))
}

/// [`host_cache_dir`] with an explicit operating system and environment for tests.
fn host_cache_dir_for(os: &str, env: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
	let base = if os == "windows" {
		env("LOCALAPPDATA")
	} else {
		env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|home| home.join(".cache")))
	};
	base.filter(|base| base.is_absolute()).map(|base| base.join("r-object"))
}

/// `R_OBJECT_STORE` when it is set (no store if it says `0`, `off`, `none` or is empty), else `store/` in
/// the cache folder that `cache_dir` finds.
fn store_in(cache_dir: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
	let Some(value) = std::env::var_os("R_OBJECT_STORE") else {
		return cache_dir().map(|cache| cache.join("store"));
	};
	let text = value.to_string_lossy();
	let text = text.trim();
	if text.is_empty() || matches!(text, "0" | "off" | "none") {
		return None;
	}
	Some(PathBuf::from(value))
}

/// r-object's per-user cache folder, which holds both the content store and a standalone binary's state dir.
/// `None` when the environment names no absolute home or cache folder.
pub fn user_cache_dir() -> Option<PathBuf> {
	cache_dir_for(std::env::consts::OS, |name| std::env::var_os(name).map(PathBuf::from))
}

/// [`user_cache_dir`] for operating system `os`, reading variables through `env` so a test can
/// stand in for the environment.
fn cache_dir_for(os: &str, env: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
	// a relative folder would follow the current directory, so it counts as unset
	let absolute = |name| env(name).filter(|path| path.is_absolute());
	let base = match os {
		"windows" => absolute("LOCALAPPDATA"),
		"macos" => absolute("HOME").map(|home| home.join("Library/Caches")),
		_ => absolute("XDG_CACHE_HOME").or_else(|| absolute("HOME").map(|home| home.join(".cache"))),
	};
	base.map(|base| base.join("r-object"))
}
