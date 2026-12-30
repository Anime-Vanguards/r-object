use std::path::{Path, PathBuf};
use std::process::Command;
use crate::output::plain_path as plain;

/// A path as r-interface names itself by it (its cli/paths.mjs `ROOT`, the path Node loaded r-interface.mjs from: absolute,
/// `..` taken out, then symbolic links resolved). r-interface's service has its ports from that name and answers
/// `/health` with it ([`direct::ports`], `direct::owns`), so a checkout named any other way finds no
/// service and every atlas goes through Node. Windows' absolute path ([`plain`]) has no `..` already;
/// elsewhere `std::path::absolute` keeps it, and the checkout beside r-object's is found through one
/// (`<r-object>/../r-interface`).
#[doc(hidden)]
pub fn named(path: &Path) -> PathBuf {
	let path = plain(path);
	#[cfg(not(windows))]
	{
		let mut direct = PathBuf::new();
		for component in path.components() {
			match component {
				std::path::Component::CurDir => {}
				std::path::Component::ParentDir => {
					direct.pop();
				}
				other => direct.push(other),
			}
		}
		std::fs::canonicalize(&direct).unwrap_or(direct)
	}
	#[cfg(windows)]
	path
}

/// Resolves a candidate checkout directory or `.../cli/r-interface.mjs` path to its r-interface checkout root, named as
/// r-interface names itself ([`named`]).
fn checkout_root(path: &Path) -> Option<PathBuf> {
	let candidate = named(path);
	if candidate.join("cli").join("r-interface.mjs").is_file() {
		return Some(candidate);
	}
	if candidate.is_file()
		&& candidate.file_name().is_some_and(|name| name.eq_ignore_ascii_case("r-interface.mjs"))
		&& candidate.parent().is_some_and(|parent| parent.file_name().is_some_and(|name| name.eq_ignore_ascii_case("cli")))
	{
		return candidate.parent().and_then(Path::parent).map(plain);
	}
	None
}

/// Checks whether an executable or script in a `PATH` folder lives inside (or symlinks into) an r-interface
/// checkout.
fn checkout_from_path_entry(dir: &Path) -> Option<PathBuf> {
	let names: &[&str] = if cfg!(windows) { &["r-interface.mjs", "r-interface.cmd", "r-interface.bat", "r-interface.exe", "r-interface"] } else { &["r-interface", "r-interface.mjs"] };
	for name in names {
		let entry = dir.join(name);
		if !entry.is_file() {
			continue;
		}
		let resolved = std::fs::canonicalize(&entry).unwrap_or(entry);
		if let Some(root) = checkout_root(&resolved) {
			return Some(root);
		}
		for ancestor in resolved.ancestors().skip(1).take(3) {
			if let Some(root) = checkout_root(ancestor) {
				return Some(root);
			}
		}
	}
	None
}

/// An r-interface found to draw with: a source checkout, drawn with through Node and its render service, or the release
/// program alone, whose own `render` and `sequence` commands draw without either. Reads as its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
	/// The checkout's root, or the program's file.
	path: PathBuf,
	program: bool,
	/// The folder the program is started in: the job's caller's, as the r-object service runs in its state dir and a tool
	/// manager's shim picks the version it runs by the folder it is started in. None: this process's own.
	folder: Option<PathBuf>,
}

impl Installation {
	#[doc(hidden)]
	pub fn checkout(path: PathBuf) -> Self {
		Self { path, program: false, folder: None }
	}

	#[doc(hidden)]
	pub fn program(path: PathBuf, folder: Option<&Path>) -> Self {
		Self { path, program: true, folder: folder.map(plain) }
	}

	/// Whether it is the release program on its own, not a checkout.
	pub fn is_program(&self) -> bool {
		self.program
	}

	/// Its program, to be started where its caller works. It finds its credentials itself, through the env files' paths it
	/// inherits: never the API key's value.
	#[doc(hidden)]
	pub fn command(&self) -> Command {
		let mut command = Command::new(&self.path);
		r_object_assets::hide_api_key(&mut command);
		if let Some(folder) = self.folder.as_deref().filter(|folder| folder.is_dir()) {
			command.current_dir(folder);
		}
		command
	}
}

impl std::ops::Deref for Installation {
	type Target = Path;

	fn deref(&self) -> &Path {
		&self.path
	}
}

/// The folders of a `PATH`, the relative ones taken from `cwd`. Its empty segments (such as a trailing `;` / `:`) are
/// left out, so the working directory is never probed for them.
fn path_folders(paths: &std::ffi::OsStr, cwd: Option<&Path>) -> Vec<PathBuf> {
	std::env::split_paths(paths)
		.filter(|dir| !dir.as_os_str().is_empty())
		.map(|dir| match cwd {
			Some(base) if dir.is_relative() => base.join(&dir),
			_ => dir,
		})
		.collect()
}

/// The first file called `name` in the `PATH`'s folders, as r-interface looks r-object up (its native/src/viewports.rs): on
/// Windows a name without an extension is an `.exe`'s first.
fn program_on_path(name: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
	let mut names = vec![name.to_path_buf()];
	if cfg!(windows) && name.extension().is_none() {
		names.insert(0, name.with_extension("exe"));
	}
	folders.iter().flat_map(|folder| names.iter().map(move |name| folder.join(name))).find(|file| file.is_file()).map(|file| plain(&file))
}

/// The program `R_OBJECT_R_INTERFACE` names: a file (from `cwd` when relative), else a bare name looked up on the `PATH`.
fn named_program(value: &Path, folders: &[PathBuf], cwd: Option<&Path>) -> Option<PathBuf> {
	// (a script outside a checkout is no program)
	if value.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("mjs")) {
		return None;
	}
	let file = cwd.map_or_else(|| value.to_path_buf(), |base| base.join(value));
	if file.is_file() {
		return Some(plain(&file));
	}
	(value.components().count() == 1).then(|| program_on_path(value, folders)).flatten()
}

#[doc(hidden)]
pub fn locate_with_diagnosed(
	r_object_r_interface: Option<std::ffi::OsString>,
	r_interface_home: Option<std::ffi::OsString>,
	checkout: Option<PathBuf>,
	path_env: Option<std::ffi::OsString>,
	cwd: Option<&Path>,
) -> std::result::Result<Option<Installation>, String> {
	let folders = path_env.map(|paths| path_folders(&paths, cwd)).unwrap_or_default();
	if let Some(value) = r_object_r_interface.filter(|value| !value.is_empty()) {
		let value = Path::new(&value);
		return match checkout_root(value) {
			Some(root) => Ok(Some(Installation::checkout(root))),
			None => match named_program(value, &folders, cwd) {
				Some(program) => Ok(Some(Installation::program(program, cwd))),
				None => Err(format!("R_OBJECT_R_INTERFACE points at {}, which is neither an r-interface program nor an r-interface checkout (expected cli/r-interface.mjs)", value.display())),
			},
		};
	}
	if let Some(value) = r_interface_home.filter(|value| !value.is_empty())
		&& let Some(root) = checkout_root(Path::new(&value))
	{
		return Ok(Some(Installation::checkout(root)));
	}
	// A checkout found without being named (beside r-object, or on the PATH) is used only once it has a native build:
	// r-interface builds its native app on first use, a long Rust build no one asked for. Name it to have that happen.
	if let Some(sibling) = checkout.map(|dir| dir.join("..").join("r-interface"))
		&& let Some(root) = checkout_root(&sibling)
	{
		if built(&root) {
			return Ok(Some(Installation::checkout(root)));
		}
		note_unbuilt(&root);
	}
	// (a checkout anywhere on the PATH before a program on its own)
	if let Some(root) = folders.iter().find_map(|dir| checkout_from_path_entry(dir)) {
		if built(&root) {
			return Ok(Some(Installation::checkout(root)));
		}
		note_unbuilt(&root);
	}
	Ok(program_on_path(Path::new(if cfg!(windows) { "r-interface.exe" } else { "r-interface" }), &folders).map(|program| Installation::program(program, cwd)))
}

/// Whether an r-interface checkout has built its native app (a manifest in its state dir, [`native_manifest`]).
fn built(root: &Path) -> bool {
	native_manifest(root).is_some()
}

/// Says once a run that an r-interface checkout was found but left out, having no native build.
fn note_unbuilt(root: &Path) {
	static NOTED: std::sync::Once = std::sync::Once::new();
	NOTED.call_once(|| {
		eprintln!(
			"r-object: not using the r-interface checkout at {}: it has no native build yet, and building it is a long Rust build. \
			 Build it there (`node tools/native-app/build.mjs`), or name it in R_OBJECT_R_INTERFACE to build it on first use.",
			root.display()
		)
	});
}

/// The r-interface to use, if there is one: the checkout or program `R_OBJECT_R_INTERFACE` names, then the checkout
/// `R_INTERFACE_HOME` names, then a sibling `../r-interface` beside an `r-object` checkout, then an `r-interface` /
/// `r-interface.mjs` on `PATH` that is inside a checkout, then the `r-interface` program on `PATH`. A sibling or `PATH`
/// checkout counts only once it has a native build ([`built`]). `folder` is the job's
/// caller's working directory, when this process works elsewhere (the service): a program is started there.
/// Returns `Err` when `R_OBJECT_R_INTERFACE` is explicitly set to a path that is neither, instead of
/// silently falling through to another installation.
pub fn locate_from(folder: Option<&Path>) -> std::result::Result<Option<Installation>, String> {
	if let Some(name) = IN_PROCESS_NAME.get().and_then(|name| name()) {
		return Ok(Some(Installation::checkout(PathBuf::from(name))));
	}
	locate_with_diagnosed(std::env::var_os("R_OBJECT_R_INTERFACE"), std::env::var_os("R_INTERFACE_HOME"), crate::output::checkout_dir(), std::env::var_os("PATH"), folder)
}

/// The r-interface to use, if there is one (`None` when absent or when `R_OBJECT_R_INTERFACE` is invalid).
pub fn locate() -> Option<Installation> {
	locate_from(None).ok().flatten()
}

/// The native app's manifest (`native-app/manifest.json` in r-interface's state dir, R_INTERFACE_STATE_DIR or its
/// checkout's `.cache`), when there is one.
#[doc(hidden)]
pub fn native_manifest(r_interface: &Path) -> Option<serde_json::Value> {
	let state_dir = ["R_INTERFACE_STATE_DIR", "R_INTERFACE_CACHE_DIR"].into_iter().find_map(|name| std::env::var_os(name).filter(|value| !value.is_empty())).map(PathBuf::from);
	state_dir.into_iter().chain([r_interface.join(".cache")]).find_map(|directory| {
		let manifest = std::fs::read_to_string(directory.join("native-app").join("manifest.json")).ok()?;
		serde_json::from_str(&manifest).ok()
	})
}

/// The render service has no console: without this every program it starts gets a new one (400-500 ms a call).
#[doc(hidden)]
pub fn no_window(command: &mut Command) {
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	#[cfg(not(windows))]
	let _ = command;
}

// The service must resolve the same installation, including an in-process drawer.
#[doc(hidden)]
pub static IN_PROCESS_NAME: std::sync::OnceLock<fn() -> Option<String>> = std::sync::OnceLock::new();
