//! Resolve only the Windows profile supplied by the WSL session. Never list profiles.

use super::{Lookup, StudioInstall, installed_in};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

#[cfg(target_os = "linux")]
pub(super) fn is_wsl() -> bool {
	std::env::var_os("WSL_DISTRO_NAME").is_some_and(|s| !s.is_empty())
		|| std::env::var_os("WSL_INTEROP").is_some_and(|s| !s.is_empty())
}

pub(super) fn installed(mount: &Path, local: Option<&OsStr>, profile: Option<&OsStr>) -> Option<StudioInstall> {
	let local = match local.filter(|s| !s.is_empty()) {
		Some(dir) => local_dir(mount, dir.to_str()?, true)?,
		None => local_dir(mount, profile?.to_str()?, false)?,
	};
	let versions = local.join("Roblox/Versions");
	if !Lookup::Wsl.is_dir(&versions) {
		return None;
	}
	installed_in(&versions, Lookup::Wsl)
}

// Accept the standard profile layout on default drive mounts only. A redirected profile
// or a custom mount can still name its content directory explicitly.
fn local_dir(mount: &Path, value: &str, local: bool) -> Option<PathBuf> {
	let (drive, rest, separator) = if let Some(mounted) = value.strip_prefix("/mnt/") {
		let (drive, rest) = mounted.split_once('/')?;
		if !matches!(drive.as_bytes(), [b'a'..=b'z']) {
			return None;
		}
		(drive, rest, '/')
	} else {
		let (drive, rest) = value.split_once(':')?;
		if !matches!(drive.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z']) {
			return None;
		}
		(drive, rest.strip_prefix(['/', '\\'])?, rest.chars().next()?)
	};
	let mut parts = rest.split(separator);
	let users = parts.next()?;
	let name = parts.next()?;
	if !users.eq_ignore_ascii_case("Users") || !profile_name(name) {
		return None;
	}
	let mut path = mount.join(drive.to_ascii_lowercase()).join(users).join(name);
	if local {
		let app_data = parts.next()?;
		let local = parts.next()?;
		if !app_data.eq_ignore_ascii_case("AppData") || !local.eq_ignore_ascii_case("Local") {
			return None;
		}
		path.push(app_data);
		path.push(local);
	} else {
		path.push("AppData/Local");
	}
	parts.next().is_none().then_some(path)
}

fn profile_name(name: &str) -> bool {
	if name.is_empty() || name.trim() != name || name.ends_with('.')
		|| name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.chars().any(char::is_control)
	{
		return false;
	}
	let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
	let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
	!matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
		&& !matches!(port, Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

// Check each component before descending, including the roots of a cached install.
// The final component must be a regular file or directory at the call site.
pub(super) fn metadata(path: &Path) -> Option<std::fs::Metadata> {
	let mut current = PathBuf::new();
	let mut parts = path.components().peekable();
	while let Some(part) = parts.next() {
		match part {
			Component::Prefix(_) | Component::RootDir => current.push(part),
			Component::Normal(_) => {
				current.push(part);
				let meta = std::fs::symlink_metadata(&current).ok()?;
				if parts.peek().is_none() {
					return Some(meta);
				}
				if !meta.is_dir() {
					return None;
				}
			}
			_ => return None,
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::detect_with;
	use std::fs;

	#[test]
	fn only_unambiguous_drive_paths() {
		let mount = Path::new("mount");
		let expected = mount.join("d/Users/your-name here/AppData/Local");
		for profile in [r"D:\Users\your-name here", "d:/Users/your-name here", "/mnt/d/Users/your-name here"] {
			assert_eq!(local_dir(mount, profile, false).unwrap(), expected);
		}
		for local in [r"D:\Users\your-name here\AppData\Local", "/mnt/d/Users/your-name here/AppData/Local"] {
			assert_eq!(local_dir(mount, local, true).unwrap(), expected);
		}
		for bad in [
			"", "Users/me", "C:Users/me", "/Users/me", "C:/", "C:/Users/", "C:/Users/me/../you",
			r"C:/Users/me\you", r"\\host\share\Users\me", r"\\?\C:\Users\me", r"\\.\C:\Users\me", "//host/share",
			"/mnt/../Users/x", "/mnt/cc/Users/x", "/mnt/c//Users/x", "/mnt/c/Users/../", "/mnt/c/Users/x/extra",
		] {
			assert_eq!(local_dir(mount, bad, false), None, "{bad}");
			assert_eq!(local_dir(mount, &format!("{bad}/AppData/Local"), true), None, "{bad}");
		}
		for name in [".", "..", "x.", "x ", "NUL.txt", "COM1", "x:y", "x\ny"] {
			assert_eq!(local_dir(mount, &format!("/mnt/c/Users/{name}"), false), None, "{name}");
		}
	}

	fn fixture(name: &str) -> PathBuf {
		// The system's temporary directory can itself be a link, e.g. /var on macOS.
		let base = std::env::temp_dir();
		#[cfg(unix)]
		let base = base.canonicalize().unwrap();
		let dir = base.join(format!("r-object-wsl-{name}-{}", std::process::id()));
		fs::create_dir(&dir).unwrap();
		dir
	}

	fn version(mount: &Path, product: &str) -> PathBuf {
		let version = mount.join("c/Users/me/AppData/Local/Roblox/Versions").join(product);
		fs::create_dir_all(version.join("content/textures")).unwrap();
		fs::write(version.join("content/textures/test"), product).unwrap();
		fs::write(version.join(format!("Roblox{product}Beta.exe")), []).unwrap();
		version
	}

	#[test]
	fn discovers_only_the_supplied_profile_after_overrides() {
		let mount = fixture("selection");
		let player = version(&mount, "Player");
		let profile = Some(OsStr::new(r"C:\Users\me"));
		let local = Some(OsStr::new("/mnt/c/Users/me/AppData/Local"));
		assert!(installed(&mount, None, None).is_none());
		assert!(installed(&mount, Some(OsStr::new("relative")), profile).is_none());
		assert!(installed(&mount, Some(OsStr::new("/mnt/d/Users/me/AppData/Local")), profile).is_none());
		assert_eq!(installed(&mount, None, profile).unwrap().content, player.join("content"));
		assert_eq!(installed(&mount, Some(OsStr::new("")), profile).unwrap().content, player.join("content"));
		let studio = version(&mount, "Studio");
		let discover = || installed(&mount, local, None);
		let selected = detect_with(None, || None, discover).unwrap();
		assert_eq!(selected.find("textures/test").unwrap(), studio.join("content/textures/test"));
		let missing = mount.join("missing");
		let env = || Some(player.clone().into_os_string());
		assert_eq!(detect_with(None, env, discover).unwrap().content, player.join("content"));
		assert_eq!(detect_with(Some(&studio), env, discover).unwrap().content, studio.join("content"));
		assert!(detect_with(Some(&missing), env, discover).is_none());
		assert!(detect_with(None, || Some(missing.into_os_string()), discover).is_none());
		fs::rename(studio.join("content"), studio.join("incomplete")).unwrap();
		assert_eq!(discover().unwrap().content, player.join("content"));
		fs::remove_dir_all(mount).unwrap();
	}

	#[cfg(unix)]
	#[test]
	fn rejects_links_before_and_after_install_selection() {
		use std::os::unix::fs::symlink;
		let mount = fixture("links");
		let player = version(&mount, "Player");
		let discover = || installed(&mount, None, Some(OsStr::new("/mnt/c/Users/me")));
		let outside = mount.join("outside");
		fs::create_dir(&outside).unwrap();
		fs::write(outside.join("test"), []).unwrap();
		symlink(&outside, player.join("ExtraContent")).unwrap();
		symlink(&outside, player.join("content/sub")).unwrap();
		symlink(outside.join("test"), player.join("content/file")).unwrap();
		let install = discover().unwrap();
		assert!(install.find("test").is_none());
		assert!(install.find("sub/test").is_none());
		assert!(install.find("file").is_none());
		let moved = mount.join("moved");
		fs::rename(&player, &moved).unwrap();
		symlink(moved, player).unwrap();
		assert!(install.find("textures/test").is_none());
		assert!(discover().is_none());
		fs::remove_dir_all(mount).unwrap();
	}
}
