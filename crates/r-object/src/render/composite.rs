//! Character compositing (notes/render.md "Characters"): a Humanoid's body colours, Pants, Shirt and
//! ShirtGraphic drawn into the texture its body parts sample. R6 limbs ([`super::own_art`]'s boxes) read one texture laid out
//! as two copies of the classic clothing template side by side (create.roblox.com/docs/art/classic-clothing, its
//! Classic-Clothing-Templates.zip: 585 x 559 pixels, each face of the torso, an arm or a leg a rectangle of it): the torso and
//! arms on the left, the legs on the right, so each face of a limb reads the template's own pixels for it. An R15 limb group's
//! texture is its TextureID over its body colour, at the image's own size. Drawn on the CPU, once per distinct composite (the
//! texture cache keeps it).

use anyhow::{Context, Result, anyhow};

use super::Renderer;
use super::resources::{GpuTexture, TextureUse};
use crate::scene::character::{Composite, Layer, Layout};

/// A composited texture's URI: the [`Composite`] it is made of, serialised (the material key names
/// it like any texture and [`Renderer::load_texture`] builds it).
pub const KEY_PREFIX: &str = "r-object-composite:";

/// The texture URI standing for a composite.
pub fn key(composite: &Composite) -> String {
	format!("{KEY_PREFIX}{}", serde_json::to_string(composite).unwrap_or_default())
}

fn from_key(key: &str) -> Option<Composite> {
	serde_json::from_str(key.strip_prefix(KEY_PREFIX)?).ok()
}

/// Whether any clothing template layer in a composite URI names a local file.
pub(super) fn has_local_file(uri: &str) -> bool {
	let Some(composite) = from_key(uri) else {
		return false;
	};
	composite.layers().any(|layer| super::names_local_file(&layer.image))
}

/// Cache key for a composite URI: unchanged when all layers are remote assets, or with each local
/// template layer's file stamp folded in so a replaced local clothing image invalidates the cache.
/// Also returns how many local clothing layers required a full-file hash because their volume
/// provided no trusted OS change token.
pub(super) fn stamped_key_checked(uri: &str) -> (String, usize) {
	let Some(mut composite) = from_key(uri) else {
		return (uri.to_string(), 0);
	};
	let mut stamped = false;
	let mut untrusted = 0usize;
	for layer in composite.layers_mut() {
		if super::names_local_file(&layer.image) {
			let (keyed, is_untrusted) = super::content_key_checked(&layer.image);
			layer.image = keyed;
			untrusted += usize::from(is_untrusted);
			stamped = true;
		}
	}
	(if stamped { key(&composite) } else { uri.to_string() }, untrusted)
}

/// Computes the expected stamped composite key from a scene key's recorded local-file stamps.
/// Returns `None` if any local layer image is missing from `local_keys`.
pub(super) fn expected_stamped_key(uri: &str, local_keys: &std::collections::HashMap<String, String>) -> Option<String> {
	let mut composite = from_key(uri)?;
	let mut stamped = false;
	for layer in composite.layers_mut() {
		if super::names_local_file(&layer.image) {
			layer.image = local_keys.get(&layer.image)?.clone();
			stamped = true;
		}
	}
	Some(if stamped { key(&composite) } else { uri.to_string() })
}

/// Snapshots every local clothing template layer in a composite URI before reading, returning the
/// stamped composite key and `(layer_uri -> (path, FileSnapshot))`.
pub(super) fn snapshot_layers(uri: &str) -> (String, std::collections::HashMap<String, (std::path::PathBuf, r_object_assets::FileSnapshot)>) {
	let mut snapshots = std::collections::HashMap::new();
	let Some(mut composite) = from_key(uri) else {
		return (uri.to_string(), snapshots);
	};
	let mut stamped = false;
	for layer in composite.layers_mut() {
		if let Some((path, snap)) = super::local_snapshot_for(&layer.image) {
			let raw = layer.image.clone();
			layer.image = snap.stamp.stamp_uri(&raw);
			snapshots.insert(raw, (path, snap));
			stamped = true;
		} else if super::names_local_file(&layer.image) {
			layer.image = super::content_key(&layer.image);
			stamped = true;
		}
	}
	(if stamped { key(&composite) } else { uri.to_string() }, snapshots)
}

/// A compositing mesh: positions in target pixels (y up), uv in its source image.
struct Sheet {
	positions: Vec<[f32; 2]>,
	uvs: Vec<[f32; 2]>,
	triangles: Vec<[u32; 3]>,
}

impl Sheet {
	/// A rectangle (x0, y0, x1, y1, y up) showing the whole source upright.
	fn quad([x0, y0, x1, y1]: [f32; 4]) -> Sheet {
		Sheet { positions: vec![[x0, y1], [x1, y1], [x1, y0], [x0, y0]], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], triangles: vec![[0, 1, 2], [0, 2, 3]] }
	}

	/// A rectangle of the target (x, y, width, height from its top-left, in pixels of a target `units_high` tall) showing the
	/// rectangle `[u0, v0, u1, v1]` of the source upright.
	fn region([x, y, w, h]: [f32; 4], [u0, v0, u1, v1]: [f32; 4], units_high: f32) -> Sheet {
		let (top, bottom) = (units_high - y, units_high - y - h);
		Sheet { positions: vec![[x, top], [x + w, top], [x + w, bottom], [x, bottom]], uvs: vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]], triangles: vec![[0, 1, 2], [0, 2, 3]] }
	}
}

/// An RGBA image in stored (gamma) values 0..1, straight alpha.
pub struct Canvas {
	pub width: u32,
	pub height: u32,
	pub pixels: Vec<[f32; 4]>,
}

impl Canvas {
	fn new(width: u32, height: u32) -> Canvas {
		Canvas { width, height, pixels: vec![[0.0; 4]; (width * height) as usize] }
	}

	pub fn to_rgba8(&self) -> Vec<u8> {
		self.pixels.iter().flat_map(|pixel| pixel.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
	}
}

/// A source image for a layer, RGBA8.
struct Source {
	width: u32,
	height: u32,
	pixels: Vec<u8>,
}

impl Source {
	/// Bilinear, clamped to the edges, at uv (0..1, v down).
	fn sample(&self, u: f32, v: f32) -> [f32; 4] {
		let x = (u * self.width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
		let y = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
		let (x0, y0) = (x.floor() as u32, y.floor() as u32);
		let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
		let (fx, fy) = (x - x0 as f32, y - y0 as f32);
		let texel = |x: u32, y: u32| -> [f32; 4] {
			let index = ((y * self.width + x) * 4) as usize;
			[0, 1, 2, 3].map(|channel| self.pixels[index + channel] as f32 / 255.0)
		};
		let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
		[0, 1, 2, 3].map(|channel| {
			let top = a[channel] + (b[channel] - a[channel]) * fx;
			let bottom = c[channel] + (d[channel] - c[channel]) * fx;
			top + (bottom - top) * fy
		})
	}
}

enum Fill<'a> {
	Solid([f32; 3]),
	Image(&'a Source, [f32; 3]),
}

/// Draws a sheet into the canvas (positions scaled by `scale`), blending its fill over what is there.
/// Pixel centres inside a triangle are covered, edges by the top-left rule (shared edges once).
fn draw(canvas: &mut Canvas, sheet: &Sheet, units_high: f32, scale: f32, fill: &Fill) {
	let (width, height) = (canvas.width as i32, canvas.height as i32);
	for triangle in &sheet.triangles {
		let corner = |index: u32| {
			let [x, y] = sheet.positions[index as usize];
			// y up in the sheet, rows down in the canvas
			(x * scale, (units_high - y) * scale)
		};
		let (mut a, mut b, c) = (corner(triangle[0]), corner(triangle[1]), corner(triangle[2]));
		let (mut uv_a, mut uv_b, uv_c) = (sheet.uvs[triangle[0] as usize], sheet.uvs[triangle[1] as usize], sheet.uvs[triangle[2] as usize]);
		let mut area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
		if area.abs() < 1e-9 {
			continue;
		}
		if area < 0.0 {
			std::mem::swap(&mut a, &mut b);
			std::mem::swap(&mut uv_a, &mut uv_b);
			area = -area;
		}
		let x0 = (a.0.min(b.0).min(c.0).floor() as i32).max(0);
		let x1 = (a.0.max(b.0).max(c.0).ceil() as i32).min(width - 1);
		let y0 = (a.1.min(b.1).min(c.1).floor() as i32).max(0);
		let y1 = (a.1.max(b.1).max(c.1).ceil() as i32).min(height - 1);
		// the edge function of p against the edge p0 -> p1 (positive inside, the corners ordered so the
		// area is positive), and which edges own the pixel centres lying on them: of an edge shared by
		// two triangles (run in opposite directions) exactly one counts
		let edge = |p0: (f32, f32), p1: (f32, f32), p: (f32, f32)| (p1.0 - p0.0) * (p.1 - p0.1) - (p1.1 - p0.1) * (p.0 - p0.0);
		let top_left = |p0: (f32, f32), p1: (f32, f32)| (p0.1 == p1.1 && p1.0 < p0.0) || p1.1 < p0.1;
		let edges = [(b, c, top_left(b, c)), (c, a, top_left(c, a)), (a, b, top_left(a, b))];
		for y in y0..=y1 {
			for x in x0..=x1 {
				let p = (x as f32 + 0.5, y as f32 + 0.5);
				let weights = edges.map(|(p0, p1, top_left)| {
					let w = edge(p0, p1, p);
					if w > 0.0 || (w == 0.0 && top_left) { Some(w) } else { None }
				});
				let [Some(wa), Some(wb), Some(wc)] = weights else {
					continue;
				};
				let (wa, wb, wc) = (wa / area, wb / area, wc / area);
				let source = match fill {
					Fill::Solid(color) => [color[0], color[1], color[2], 1.0],
					Fill::Image(image, tint) => {
						let u = uv_a[0] * wa + uv_b[0] * wb + uv_c[0] * wc;
						let v = uv_a[1] * wa + uv_b[1] * wb + uv_c[1] * wc;
						let texel = image.sample(u, v);
						[texel[0] * tint[0], texel[1] * tint[1], texel[2] * tint[2], texel[3]]
					}
				};
				let pixel = &mut canvas.pixels[(y * width + x) as usize];
				let alpha = source[3];
				for channel in 0..3 {
					pixel[channel] = source[channel] * alpha + pixel[channel] * (1.0 - alpha);
				}
				pixel[3] = alpha + pixel[3] * (1.0 - alpha);
			}
		}
	}
}

/// The classic clothing template's size in pixels (create.roblox.com/docs/art/classic-clothing, Classic-Clothing-Templates.zip:
/// Template-Shirts-R15.png and Template-Pants-R15.png).
const TEMPLATE: (f32, f32) = (585.0, 559.0);

/// A box's faces in the template, (x, y, width, height) from its top-left, in the order Front, Back, Right, Left, Up, Down, as
/// the docs' template draws them: each side seen from outside with its top up, Up seen from above with the front at its bottom,
/// Down from below with the front at its top. The torso's ("TORSO": UP, R, FRONT, L, BACK, DOWN).
const TORSO: [[f32; 4]; 6] = [[231.0, 74.0, 128.0, 128.0], [427.0, 74.0, 128.0, 128.0], [165.0, 74.0, 64.0, 128.0], [361.0, 74.0, 64.0, 128.0], [231.0, 8.0, 128.0, 64.0], [231.0, 204.0, 128.0, 64.0]];
/// The right arm's (a shirt's) or right leg's (a pants'): "RIGHT ARM" / "RIGHT LEG", L B R F in a row, U above F and D under it.
const RIGHT_LIMB: [[f32; 4]; 6] = [[217.0, 355.0, 64.0, 128.0], [85.0, 355.0, 64.0, 128.0], [151.0, 355.0, 64.0, 128.0], [19.0, 355.0, 64.0, 128.0], [217.0, 289.0, 64.0, 64.0], [217.0, 485.0, 64.0, 64.0]];
/// The left arm's or left leg's: "LEFT ARM" / "LEFT LEG", F L B R in a row, U above F and D under it.
const LEFT_LIMB: [[f32; 4]; 6] = [[308.0, 355.0, 64.0, 128.0], [440.0, 355.0, 64.0, 128.0], [506.0, 355.0, 64.0, 128.0], [374.0, 355.0, 64.0, 128.0], [308.0, 289.0, 64.0, 64.0], [308.0, 485.0, 64.0, 64.0]];

/// The R6 composite's size in pixels: two templates side by side, the torso and the arms (a shirt's) on the left, the legs (a
/// pants') on the right.
pub(crate) const R6_SIZE: (f32, f32) = (TEMPLATE.0 * 2.0, TEMPLATE.1);

/// An R6 limb's faces in the template (limbs in the order the torso, left arm, right arm, left leg, right leg), and how far
/// right of the composite's left edge its copy of the template lies.
fn r6_template(limb: usize) -> ([[f32; 4]; 6], f32) {
	match limb {
		0 => (TORSO, 0.0),
		1 => (LEFT_LIMB, 0.0),
		2 => (RIGHT_LIMB, 0.0),
		3 => (LEFT_LIMB, TEMPLATE.0),
		_ => (RIGHT_LIMB, TEMPLATE.0),
	}
}

/// Where each face of an R6 limb lies in the composite: (x, y, width, height) from its top-left, in pixels, in the order Front,
/// Back, Right (+X), Left, Up, Down.
pub(crate) fn r6_faces(limb: usize) -> [[f32; 4]; 6] {
	let (faces, offset) = r6_template(limb);
	faces.map(|[x, y, w, h]| [x + offset, y, w, h])
}

/// The sheets that draw `limb`'s faces from the same faces of a template.
fn r6_limb_sheets(limb: usize) -> impl Iterator<Item = Sheet> {
	let (faces, offset) = r6_template(limb);
	faces.into_iter().map(move |[x, y, w, h]| Sheet::region([x + offset, y, w, h], [x / TEMPLATE.0, y / TEMPLATE.1, (x + w) / TEMPLATE.0, (y + h) / TEMPLATE.1], R6_SIZE.1))
}

fn load_source_checked(
	assets: &r_object_assets::Assets,
	uri: &str,
	snapshots: &std::collections::HashMap<String, (std::path::PathBuf, r_object_assets::FileSnapshot)>,
) -> std::result::Result<(Source, bool), super::resources::LoadError> {
	use super::resources::LoadError;
	let (fetched, verified) = match snapshots.get(uri) {
		Some((path, snap)) => {
			super::run_test_read_hook(path);
			match assets.fetch_local_with_snapshot(uri, path, *snap) {
				Ok(pair) => pair,
				Err(error) => {
					let err = anyhow!("{error}");
					return Err(if snap.still_unchanged(path) { LoadError::Cached(err) } else { LoadError::Uncached(err) });
				}
			}
		}
		None => (assets.fetch(uri).map_err(|error| LoadError::Cached(anyhow!("{error}")))?, !super::names_local_file(uri)),
	};
	let image = match r_object_image::decode(&fetched.bytes) {
		Ok(image) => image,
		Err(error) => {
			let err = anyhow!("{uri}: {error}");
			return Err(if verified { LoadError::Cached(err) } else { LoadError::Uncached(err) });
		}
	};
	let image = r_object_image::to_rgba8(&image);
	let pixels = match image.levels.into_iter().next() {
		Some(pixels) => pixels,
		None => return Err(if verified { LoadError::Cached(anyhow!("image without pixels")) } else { LoadError::Uncached(anyhow!("image without pixels")) }),
	};
	Ok((Source { width: image.width, height: image.height, pixels }, verified))
}

/// The composited texture's pixels (before mips), also returning whether all local template layers
/// matched their snapshots (`true` when no local layers exist or all verified).
fn canvas_checked(
	assets: &r_object_assets::Assets,
	composite: &Composite,
	snapshots: &std::collections::HashMap<String, (std::path::PathBuf, r_object_assets::FileSnapshot)>,
) -> std::result::Result<(Canvas, bool), super::resources::LoadError> {
	use super::resources::LoadError;
	let mut all_verified = true;
	let mut load = |layer: &Layer| -> std::result::Result<Source, LoadError> {
		let (source, verified) = load_source_checked(assets, &layer.image, snapshots)?;
		all_verified &= verified;
		Ok(source)
	};
	if composite.layout != Layout::R6 {
		// an R15 limb group: its TextureID over its body colour, at the image's own size
		let Some(overlay) = &composite.overlay else {
			return Err(LoadError::Cached(anyhow!("an R15 composite without a TextureID")));
		};
		let source = load(overlay)?;
		let (wide, high) = (source.width as f32, source.height as f32);
		let mut canvas = Canvas::new(source.width, source.height);
		let color = composite.colors.first().copied().unwrap_or([1.0; 3]);
		draw(&mut canvas, &Sheet::quad([0.0, 0.0, wide, high]), high, 1.0, &Fill::Solid(color));
		draw(&mut canvas, &Sheet::quad([0.0, 0.0, wide, high]), high, 1.0, &Fill::Image(&source, overlay.tint));
		return Ok((canvas, all_verified));
	}
	let (units_wide, units_high) = R6_SIZE;
	let mut canvas = Canvas::new(units_wide as u32, units_high as u32);
	for (limb, color) in composite.colors.iter().enumerate().take(5) {
		for sheet in r6_limb_sheets(limb) {
			draw(&mut canvas, &sheet, units_high, 1.0, &Fill::Solid(*color));
		}
	}
	// pants on the torso and the legs, the shirt over them on the torso and the arms, then the T-shirt on the torso's front ("a
	// square image" that will "display on the front torso of a blocky character": the docs' classic clothing page)
	for (layer, limbs) in [(&composite.pants, [0, 3, 4]), (&composite.shirt, [0, 1, 2])] {
		let Some(layer) = layer else {
			continue;
		};
		let source = load(layer)?;
		for limb in limbs {
			for sheet in r6_limb_sheets(limb) {
				draw(&mut canvas, &sheet, units_high, 1.0, &Fill::Image(&source, layer.tint));
			}
		}
	}
	if let Some(layer) = &composite.graphic {
		let source = load(layer)?;
		draw(&mut canvas, &Sheet::region(r6_faces(0)[0], [0.0, 0.0, 1.0, 1.0], units_high), units_high, 1.0, &Fill::Image(&source, layer.tint));
	}
	Ok((canvas, all_verified))
}

/// The composited texture's pixels (before mips).
#[allow(dead_code)]
pub fn canvas(assets: &r_object_assets::Assets, composite: &Composite) -> Result<Canvas> {
	let empty = std::collections::HashMap::new();
	match canvas_checked(assets, composite, &empty) {
		Ok((canvas, _)) => Ok(canvas),
		Err(super::resources::LoadError::Cached(e) | super::resources::LoadError::Uncached(e)) => Err(e),
	}
}

impl Renderer {
	/// Whether a composited texture is available (built now if needed); a failure (a template that
	/// does not load) is reported in `missing` for the part.
	pub(super) fn composite_loads(&self, key: &str, path: &str, missing: &mut Vec<String>, stand_ins: Option<&super::ClipStandIns>) -> bool {
		match self.load_texture_in(key, TextureUse::Color, stand_ins) {
			Ok(_) => true,
			Err(error) => {
				missing.push(format!("{path}: clothing: {error:#}"));
				false
			}
		}
	}

	/// The composited texture for a [`key`], with mips and local-layer stamp verification.
	pub(super) fn composite_texture_verified(
		&self,
		key: &str,
		stamped_key: &str,
		snapshots: &std::collections::HashMap<String, (std::path::PathBuf, r_object_assets::FileSnapshot)>,
	) -> std::result::Result<super::resources::LoadOutcome<GpuTexture>, super::resources::LoadError> {
		use super::resources::{LoadError, LoadOutcome, StampProof};
		let composite = from_key(key).context("malformed composite key").map_err(LoadError::Cached)?;
		let has_local = has_local_file(key);
		let (canvas, verified) = canvas_checked(&self.assets, &composite, snapshots)?;
		let mut image = r_object_image::Image::from_rgba8(canvas.width, canvas.height, canvas.to_rgba8());
		r_object_image::generate_mips_srgb(&mut image);
		let mut texture = GpuTexture::upload(&self.gpu, "composite", &image, TextureUse::Color).map_err(|err| if verified { LoadError::Cached(err) } else { LoadError::Uncached(err) })?;
		texture.proof = if !has_local {
			StampProof::Remote
		} else if verified {
			StampProof::Proven(stamped_key.to_string())
		} else {
			StampProof::Moved
		};
		Ok(LoadOutcome { value: texture, keep: !has_local || verified, offline_fallback: false })
	}
}

#[cfg(test)]
mod tests {
	use super::{Canvas, Fill, R6_SIZE, Sheet, Source, TEMPLATE, draw, r6_faces, r6_limb_sheets};

	/// Each face of an R6 limb takes the template's own pixels for it, unmoved, the legs' in the right-hand copy: a template
	/// whose every pixel names where it lies lands in the composite with each face's pixel at the face's place there.
	#[test]
	fn r6_faces_take_the_templates_own_pixels() {
		let (width, height) = (TEMPLATE.0 as u32, TEMPLATE.1 as u32);
		let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| [(x % 256) as u8, (y % 256) as u8, ((x / 256) * 16 + y / 256) as u8, 255])).collect();
		let source = Source { width, height, pixels };
		for limb in 0..5 {
			let mut canvas = Canvas::new(R6_SIZE.0 as u32, R6_SIZE.1 as u32);
			for sheet in r6_limb_sheets(limb) {
				draw(&mut canvas, &sheet, R6_SIZE.1, 1.0, &Fill::Image(&source, [1.0; 3]));
			}
			let offset = if limb >= 3 { width } else { 0 };
			for [x, y, w, h] in r6_faces(limb) {
				let (x, y) = (x as u32 + (w as u32) / 2, y as u32 + (h as u32) / 2);
				let pixel = canvas.pixels[(y * canvas.width + x) as usize].map(|value| (value * 255.0).round() as u32);
				let (sx, sy) = (x - offset, y);
				assert_eq!(pixel, [sx % 256, sy % 256, (sx / 256) * 16 + sy / 256, 255], "limb {limb} at {x}, {y}");
			}
		}
	}

	/// A quad of two triangles over a 6 x 4 canvas, y up, uv over the whole source.
	fn quad() -> Sheet {
		Sheet { positions: vec![[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]], uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], triangles: vec![[0, 1, 2], [0, 2, 3]] }
	}

	#[test]
	fn covers_each_pixel_once() {
		// a half-transparent layer: a pixel drawn twice (the shared diagonal) would reach alpha 0.75
		let source = Source { width: 1, height: 1, pixels: vec![255, 0, 0, 128] };
		let mut canvas = Canvas::new(6, 4);
		draw(&mut canvas, &quad(), 4.0, 1.0, &Fill::Image(&source, [1.0; 3]));
		for pixel in &canvas.pixels {
			assert!((pixel[3] - 128.0 / 255.0).abs() < 1e-5, "{pixel:?}");
		}
	}

	#[test]
	fn image_orientation() {
		// the source's top row lands at the canvas's top (positions y up, uv v down)
		let source = Source { width: 1, height: 2, pixels: vec![255, 0, 0, 255, 0, 0, 255, 255] };
		let mut canvas = Canvas::new(6, 4);
		draw(&mut canvas, &quad(), 4.0, 1.0, &Fill::Image(&source, [1.0; 3]));
		assert!(canvas.pixels[0][0] > 0.99 && canvas.pixels[0][2] < 0.01);
		assert!(canvas.pixels[23][2] > 0.99 && canvas.pixels[23][0] < 0.01);
		// a solid fill at twice the scale
		let mut canvas = Canvas::new(12, 8);
		draw(&mut canvas, &quad(), 4.0, 2.0, &Fill::Solid([0.0, 1.0, 0.0]));
		assert!(canvas.pixels.iter().all(|pixel| pixel[1] == 1.0 && pixel[3] == 1.0));
	}
}
