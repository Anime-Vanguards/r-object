//! Writing renders: PNG encoding (fast settings) and paths.

use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};

/// Encodes RGBA8 pixels as a PNG. `fast`: fdeflate's ultra-fast DEFLATE, each row filtered the way
/// that packs best (adaptive), a few ms per image; otherwise zlib's default level, 8-20 times slower
/// and smaller again. Measured 2026-10-06 (MB, fast / not): 30 calibration runs' studio.png 6.1 /
/// 2.5 and r-object.png 4.4 / 2.5, 25 capture-cache files (1644 x 1116) 29.0 / 21.8. The adaptive
/// filter alone took the fast ones down from 7.9, 7.0 and 33.1 MB (`Up` before) at about 1 ms more
/// per image.
pub fn encode_png(width: u32, height: u32, rgba: &[u8], fast: bool) -> Result<Vec<u8>> {
	let mut bytes = Vec::with_capacity(rgba.len() / 2);
	{
		let mut encoder = png::Encoder::new(&mut bytes, width, height);
		encoder.set_color(png::ColorType::Rgba);
		encoder.set_depth(png::BitDepth::Eight);
		if fast {
			encoder.set_deflate_compression(png::DeflateCompression::FdeflateUltraFast);
			encoder.set_filter(png::Filter::Adaptive);
		} else {
			encoder.set_compression(png::Compression::Balanced);
			encoder.set_filter(png::Filter::Adaptive);
		}
		let mut writer = encoder.write_header().context("PNG header")?;
		writer.write_image_data(rgba).context("PNG data")?;
	}
	Ok(bytes)
}

pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8], fast: bool) -> Result<()> {
	let bytes = encode_png(width, height, rgba, fast)?;
	write_atomic(path, &bytes)
}

/// Writes 8-bit indices into `palette` (RGB triples) as an indexed PNG: an image of at most 256
/// colours in a byte a pixel instead of four, the same pixels decoded. fdeflate packs these smaller
/// than zlib's default level does, and faster. Measured 2026-11-02 on a 32-view `r-object diff` (1280 x
/// 720): RGBA at zlib's default 16.9 MB, 72 % of the diff's 4.1 s; indexed at zlib's default
/// 10.6 MB and 2.1 s in all; indexed with fdeflate 9.8 MB and 0.8 s in all.
pub fn write_png_indexed(path: &Path, width: u32, height: u32, indices: &[u8], palette: &[u8]) -> Result<()> {
	let mut bytes = Vec::with_capacity(indices.len() / 4);
	{
		let mut encoder = png::Encoder::new(&mut bytes, width, height);
		encoder.set_color(png::ColorType::Indexed);
		encoder.set_depth(png::BitDepth::Eight);
		encoder.set_palette(palette);
		encoder.set_deflate_compression(png::DeflateCompression::FdeflateUltraFast);
		encoder.set_filter(png::Filter::Adaptive);
		let mut writer = encoder.write_header().context("PNG header")?;
		writer.write_image_data(indices).context("PNG data")?;
	}
	write_atomic(path, &bytes)
}

/// Writes through a temporary file and a rename, so readers never see a partial file. A file is
/// never written into: one that already holds `bytes` is kept (its time set as a write would), so
/// other names of it (hard links: `r-object clean`'s, kept renders) go on sharing it, and a changed one is
/// replaced, which leaves those names on the old content.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
	if unchanged(path, bytes) {
		return Ok(());
	}
	if let Some(parent) = path.parent() {
		std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
	}
	let temporary = temporary_of(path);
	let written = (|| -> Result<()> {
		use std::io::Write;
		let file = std::fs::File::create(&temporary).with_context(|| format!("creating {}", temporary.display()))?;
		let mut writer = BufWriter::new(file);
		writer.write_all(bytes)?;
		writer.flush()?;
		Ok(())
	})();
	if let Err(error) = written {
		let _ = std::fs::remove_file(&temporary);
		return Err(error);
	}
	if let Err(error) = std::fs::rename(&temporary, path) {
		let _ = std::fs::remove_file(&temporary);
		return Err(error).with_context(|| format!("writing {}", path.display()));
	}
	Ok(())
}

/// The temporary file a write of `path` goes through: beside it (a rename there replaces `path` in one
/// step), named by this process and by which of its writes this is, so that two writes of one path under
/// way at once (two devices' pipeline caches, two jobs' summaries of one folder) each have their own and
/// neither renames the other's half-written file into place. Its extension begins with `tmp`
/// ([`crate::clean`] knows a leftover one by that).
#[doc(hidden)]
pub fn temporary_of(path: &Path) -> PathBuf {
	static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
	path.with_extension(format!("tmp{}-{}", std::process::id(), WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

/// [`write_atomic`] of `value` as JSON (pretty or compact), written as it serializes rather than
/// built in memory first: a cost grid's cost.json is 140 MB of text, and its string growing to it
/// took 570 MB of commit. A file that already holds the same bytes is kept as `write_atomic` keeps it.
pub fn write_json_atomic(path: &Path, value: &impl serde::Serialize, pretty: bool) -> Result<()> {
	write_atomic_with(path, |writer| {
		if pretty {
			serde_json::to_writer_pretty(writer, value)?;
		} else {
			serde_json::to_writer(writer, value)?;
		}
		Ok(())
	})
}

/// [`write_json_atomic`]'s way with whatever `write` writes: through a temporary file and a rename,
/// an unchanged file kept (its time set as a write would).
pub fn write_atomic_with(path: &Path, write: impl FnOnce(&mut BufWriter<std::fs::File>) -> Result<()>) -> Result<()> {
	use std::io::Write;
	if let Some(parent) = path.parent() {
		std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
	}
	let temporary = temporary_of(path);
	let written = (|| -> Result<()> {
		let file = std::fs::File::create(&temporary).with_context(|| format!("creating {}", temporary.display()))?;
		let mut writer = BufWriter::with_capacity(1 << 20, file);
		write(&mut writer)?;
		writer.flush()?;
		Ok(())
	})();
	if let Err(error) = written {
		let _ = std::fs::remove_file(&temporary);
		return Err(error);
	}
	if same_files(&temporary, path) && std::fs::File::options().write(true).open(path).and_then(|file| file.set_modified(SystemTime::now())).is_ok() {
		let _ = std::fs::remove_file(&temporary);
		return Ok(());
	}
	if let Err(error) = std::fs::rename(&temporary, path) {
		let _ = std::fs::remove_file(&temporary);
		return Err(error).with_context(|| format!("writing {}", path.display()));
	}
	Ok(())
}

/// Whether two files hold the same bytes, read a chunk at a time.
fn same_files(a: &Path, b: &Path) -> bool {
	let (Ok(meta_a), Ok(meta_b)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
	if !meta_b.is_file() || meta_a.len() != meta_b.len() {
		return false;
	}
	let (Ok(file_a), Ok(file_b)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
	same_bytes(file_a, file_b)
}

/// Whether `a` and `b` read the same bytes to their ends, a chunk at a time (no when a read fails).
pub(crate) fn same_bytes(a: impl std::io::Read, b: impl std::io::Read) -> bool {
	use std::io::Read;
	let (mut reader_a, mut reader_b) = (std::io::BufReader::with_capacity(1 << 20, a), std::io::BufReader::with_capacity(1 << 20, b));
	let (mut chunk_a, mut chunk_b) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
	loop {
		let Ok(read) = reader_a.read(&mut chunk_a) else { return false };
		if read == 0 {
			return matches!(reader_b.read(&mut chunk_b), Ok(0));
		}
		if reader_b.read_exact(&mut chunk_b[..read]).is_err() || chunk_a[..read] != chunk_b[..read] {
			return false;
		}
	}
}

/// Prints `value` as JSON (pretty or compact) and a newline to stdout, as it serializes: a cost grid's
/// is 77 MB of text, through stdout's line buffer a write every kilobyte.
pub fn print_json(value: &impl serde::Serialize, pretty: bool) -> Result<()> {
	use std::io::Write;
	let stdout = std::io::stdout();
	let mut writer = BufWriter::with_capacity(1 << 20, stdout.lock());
	if pretty {
		serde_json::to_writer_pretty(&mut writer, value)?;
	} else {
		serde_json::to_writer(&mut writer, value)?;
	}
	writer.write_all(b"\n")?;
	writer.flush()?;
	Ok(())
}

/// Whether the file at `path` holds exactly `bytes`; if so its modification time becomes now (tools
/// find fresh results by their times).
pub fn unchanged(path: &Path, bytes: &[u8]) -> bool {
	let same = std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == bytes.len() as u64) && std::fs::read(path).is_ok_and(|old| old == bytes);
	same && std::fs::File::options().write(true).open(path).and_then(|file| file.set_modified(SystemTime::now())).is_ok()
}

pub fn decode_png(path: &Path) -> Result<(u32, u32, Vec<u8>)> {
	let file = std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
	let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
	decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
	let mut reader = decoder.read_info().context("PNG header")?;
	let mut buffer = vec![0; reader.output_buffer_size().context("PNG size")?];
	let info = reader.next_frame(&mut buffer).context("PNG data")?;
	buffer.truncate(info.buffer_size());
	let rgba = match info.color_type {
		png::ColorType::Rgba => buffer,
		png::ColorType::Rgb => buffer.chunks_exact(3).flat_map(|px| [px[0], px[1], px[2], 255]).collect(),
		png::ColorType::GrayscaleAlpha => buffer.chunks_exact(2).flat_map(|px| [px[0], px[0], px[0], px[1]]).collect(),
		png::ColorType::Grayscale => buffer.iter().flat_map(|&v| [v, v, v, 255]).collect(),
		png::ColorType::Indexed => anyhow::bail!("indexed PNG after expansion"),
	};
	Ok((info.width, info.height, rgba))
}

/// A path without Windows' verbatim prefix (`\\?\C:\...`, what canonicalize returns), `..`
/// resolved; a verbatim UNC path (`\\?\UNC\...`) stays as it is.
pub fn plain_path(path: &Path) -> PathBuf {
	let text = path.to_string_lossy();
	let path = match text.strip_prefix(r"\\?\") {
		Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
		_ => path.to_path_buf(),
	};
	std::path::absolute(&path).unwrap_or(path)
}

/// Makes `directory` this process's working directory in its plain form (else as given). A
/// verbatim one (`\\?\C:\...`, as the default state dir is) is inherited by every process this
/// one starts, and turns their rooted paths without a drive into network names: ffmpeg's gnutls
/// opens `/etc/gnutls/config` before main, which became `\\etc\gnutls\config`, a lookup of a host
/// named `etc` that failed after 2.7 s whenever Windows had forgotten the last failure (a few
/// minutes), on the first clip after a pause.
pub fn work_from(directory: &Path) -> std::io::Result<()> {
	let plain = plain_path(directory);
	std::env::set_current_dir(&plain).or_else(|_| std::env::set_current_dir(directory))
}

mod paths;
pub use paths::*;

#[cfg(test)]
mod tests {
	use super::*;

	/// Two writes of one path under way at once go through temporary files of their own: the file is
	/// always one write's whole bytes, and no temporary stays behind. (Both named `<stem>.tmp<pid>`
	/// before: one write's rename took the other's half-written file, or failed for want of its own.)
	#[test]
	fn writes_of_one_path_at_once_have_a_temporary_each() {
		let folder = std::env::temp_dir().join(format!("r-object-write-atomic-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&folder);
		std::fs::create_dir_all(&folder).unwrap();
		let file = folder.join("cache.bin");
		assert_ne!(temporary_of(&file), temporary_of(&file), "a temporary of its own for each write");
		assert!(temporary_of(&file).extension().is_some_and(|extension| extension.to_string_lossy().starts_with("tmp")));
		let contents: Vec<Vec<u8>> = (0..8u8).map(|writer| vec![writer; 1 << 18]).collect();
		std::thread::scope(|scope| {
			for content in &contents {
				let file = &file;
				scope.spawn(move || {
					for _ in 0..20 {
						// a rename over a file another write replaces at that moment may be refused (Windows):
						// it then fails as a whole, its temporary removed
						let _ = write_atomic(file, content);
						let _ = write_atomic_with(file, |writer| Ok(std::io::Write::write_all(writer, content)?));
					}
				});
			}
		});
		let written = std::fs::read(&file).unwrap();
		assert!(contents.contains(&written), "the file holds one write's whole bytes");
		let left: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name()).filter(|name| name != "cache.bin").collect();
		assert!(left.is_empty(), "temporaries left behind: {left:?}");
		let _ = std::fs::remove_dir_all(&folder);
	}

	#[cfg(windows)]
	#[test]
	fn plain_paths_drop_the_verbatim_prefix_but_not_unc() {
		assert_eq!(plain_path(Path::new(r"\\?\C:\a\b")), PathBuf::from(r"C:\a\b"));
		assert_eq!(plain_path(Path::new(r"C:\a\..\b")), PathBuf::from(r"C:\b"));
		assert_eq!(plain_path(Path::new(r"\\?\UNC\host\share\a")), PathBuf::from(r"\\?\UNC\host\share\a"));
	}
}
