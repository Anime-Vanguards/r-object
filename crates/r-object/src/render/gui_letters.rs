//! The letters of a world GUI's text one by one, from what r-interface leaves beside a picture it drew through files: each
//! glyph's bitmap (`glyphs.json`, `glyphs.png`) and where every line puts its glyphs (`scene.json`).
//!
//! A client draws a letter in the world as a quad of its own: its bitmap and a clear texel round it, filtered at the pixel's
//! centre and blended over the letters before it. Read from one flat picture of the text instead, letters that touch or overlap
//! are mixed before the filter: with few texels to a letter, most of their edges are off (0.751 client, scene board world-text
//! ppu-5: 875 pixels more than 0.02 of the letters' opacity off as one picture, none as quads; font-Bangers 11 and 0,
//! font-PermanentMarker 12 and 0). Its strokes (a UIStroke's, a rich `<stroke>`'s) are quads of their bitmaps before all the
//! letters (uistroke-half-transparent 44 and 0), and a `<mark>`, an underline or a strikethrough is a solid quad of its rect,
//! whose edges are geometry (rich-mark 155 and 0, rich-underline-strike 8 and 0). A TextStroke is four more of each letter, a texel off
//! along both axes, before the letters.
//!
//! A billboard's letters of 34 device pixels and more come from a distance field (r-interface's render/text.rs `field_letter`), and
//! TextScaled ones that are smaller from the bitmap of a larger size: both are stretched over a rect of whole pixels. The view's
//! height is seldom a whole number of GUI pixels, so a billboard is stretched a little on it, and a client reads a letter once at each of
//! the view's own pixels, the change of its field too. As one picture they were read from the canvas's pixels and then again from
//! that picture (0.751 client, scene board world-text billboard-px-at-40: 1,993 pixels of its letters off, as quads 10). The same goes for
//! letters of more than 100 GUI pixels on a SurfaceGui, which are those of 100 stretched (fuzz-17: 2,333 pixels off, as quads 104).
//!
//! [`Page::sheet`] rebuilds r-interface's picture from the letters it read, and gives them only when that is the picture: text
//! with anything else to it (a gradient, a turned or cut label, a colour glyph) stays one image.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

/// One letter of a GUI's text: a rect of the GUI's image (its texels) and what of the sheet of letters lies over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct Letter {
	pub at: [i32; 2],
	pub size: [u32; 2],
	pub from: [i32; 2],
	pub texels: [u32; 2],
	/// How many texels past that rect its quad goes; below 0 it ends inside, where the letter is still clear.
	pub pad: i32,
	pub look: Look,
}

/// What a letter's texels are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Look {
	/// Its colour and opacity.
	Bitmap,
	/// The same of a rect, all in the one texel.
	Solid,
	/// The distance from its outline, in opacity (half on it). It has this colour and opacity, and as a stroke's the outline lies further
	/// out by this much of the field, in 65,536ths, and the letter's own share is left out.
	Field { color: [u8; 4], out: u16 },
}

impl Letter {
	/// A bitmap or a rect of one texel, neither stretched.
	#[doc(hidden)]
	pub fn plain(at: [i32; 2], size: [u32; 2], from: [i32; 2], solid: bool) -> Self {
		let (texels, pad, look) = if solid { ([1, 1], 0, Look::Solid) } else { (size, PAD as i32, Look::Bitmap) };
		Self { at, size, from, texels, pad, look }
	}
}

/// The letters of a GUI's text, in the order they are drawn, and the size of the image they lie in.
#[derive(Clone, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct Letters {
	pub image: [u32; 2],
	pub letters: Vec<Letter>,
}

/// A picture of every different letter apart (straight alpha), and where the letters of a GUI are in it.
pub struct Sheet {
	#[doc(hidden)]
	pub width: u32,
	#[doc(hidden)]
	pub height: u32,
	#[doc(hidden)]
	pub rgba: Vec<u8>,
	#[doc(hidden)]
	pub letters: Letters,
}

/// The clear texel round a letter's bitmap that its quad covers.
#[doc(hidden)]
const PAD: u32 = 1;
/// The clear texels round each letter of a sheet: the quad's own, and what a pixel reads whose centre lies past the quad.
const GUTTER: u32 = PAD + 2;
/// The sheet's least width: a row of letters of an ordinary size.
const SHEET_WIDTH: u32 = 512;
/// The one texel of a solid rect.
const WHOLE: &[u8] = &[255];
/// How far apart (of 255) the rebuilt picture and r-interface's may be: each rounds what it blends.
const SAME: i32 = 3;
/// How much further apart where a distance field is drawn as a stroke: r-interface cuts its width to 64ths of a pixel, and a client
/// doesn't ([`bitmap_width`]). A 64th is that much of a soft edge at its steepest.
const CUT: i32 = 5;
/// The largest letters a client keeps, GUI pixels (r-interface's glyphs.rs `GLYPH_RASTER_CAP`).
const LARGEST: f64 = 100.0;
/// The most a stroke reaches past its glyph, device pixels (r-interface's TEXT_STROKE_REACH).
const STROKE_REACH: f64 = 25.5;
/// The texels a distance field reaches past its glyph's ink, and how much it falls a texel (r-interface's glyphs.rs `FIELD_PAD`,
/// `glow_field`).
const FIELD_PAD: u32 = 26;
const FIELD_SLOPE: f64 = 5.1 / 255.0;
/// How far past its outline a field's quad goes (its soft edge is under two texels there at the smallest a client draws one), and how
/// many more texels the sheet keeps for what the pixels beside the quad read.
const FIELD_EDGE: u32 = 5;
const FIELD_SPARE: u32 = 3;

struct Glyph {
	/// Its bitmap in the page.
	from: [usize; 2],
	size: [usize; 2],
	/// From the pen to the bitmap's left edge, and from the baseline up to its top.
	left: i32,
	top: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
	Glyph(usize),
	/// A solid rect of this size.
	Solid([usize; 2]),
	/// A glyph and the clear texel round it, stretched over a rect of this size.
	Stretched(usize, [usize; 2]),
	/// A glyph's distance field stretched over a rect of this size, and how far out its outline is ([`Look::Field`]).
	Field(usize, [usize; 2], u16),
}

/// What of a letter the sheet holds: letters that show the same share it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Held {
	Bitmap(usize, [u8; 3], u8),
	Color([u8; 3], u8),
	/// A field without its outermost texels, so many on every side.
	Field(usize, usize),
}

/// Where a letter's top is.
#[derive(Clone, Copy)]
enum Row {
	/// So far over the baseline of the line of this number, which the picture says ([`Page::baseline`]).
	Over(usize, i32),
	/// In this row of all r-interface drew.
	At(i32),
}

struct Placed {
	shape: Shape,
	x: i32,
	row: Row,
	color: [u8; 3],
	alpha: u8,
}

struct Line {
	/// The row nearest its top.
	top: i32,
	height: i32,
}

/// One label's text: what it is drawn of, in order.
struct Text {
	/// Which of the GUIs in the picture it is in.
	gui: usize,
	lines: Vec<Line>,
	placed: Vec<Placed>,
}

/// The letters of everything r-interface drew in one picture.
pub(super) struct Page {
	width: usize,
	coverage: Vec<u8>,
	/// A row of the widest solid rect.
	solid: Vec<u8>,
	glyphs: Vec<Glyph>,
	texts: Vec<Text>,
}

fn number(value: &Value) -> f64 {
	value.as_f64().unwrap_or(0.0)
}

fn whole(value: f64) -> f64 {
	(value + 0.5).floor()
}

/// A colour's channel or an opacity in 8 bits, as r-interface rounds it (its render/text.rs `byte`).
fn byte(value: f64) -> u8 {
	(value * 256.0).floor().clamp(0.0, 255.0) as u8
}

fn color(value: &Value) -> Option<[u8; 3]> {
	value.is_array().then(|| std::array::from_fn(|channel| byte(number(&value[channel]))))
}

/// How much of `value` shows, 0 to 1.
fn opacity(value: &Value) -> f64 {
	1.0 - number(&value["transparency"])
}

/// A stroke's width: whole tenths of a device pixel (r-interface's glyphs.rs `text_stroke_radius`).
fn stroke_width(stroke: &Value, scale: f64) -> f64 {
	let single = |value: f64| value as f32 as f64;
	let tenths = single(single(single(number(&stroke["thickness"])) * 10.0) * single(scale));
	(tenths.floor() / 10.0).min(STROKE_REACH)
}

/// The width of a stroke's bitmaps: 64ths of a pixel, FreeType's own. A distance field's stroke isn't cut to them: a UIStroke of 1.5 GUI
/// pixels at scale 1.5 round SourceSansBold of 60 px on a billboard is 2.2 px wide as a client draws it (69 of 14,616 pixels more than
/// 2 of 255 off, none more than 3; at 2.1875 px 322, up to 5).
fn bitmap_width(width: f64) -> f64 {
	(width * 64.0).floor() / 64.0
}

/// The device pixel an edge of a billboard's text lands on (r-interface's engine/text/layout.rs `snap_anchor`), at `scale` device pixels
/// a GUI pixel.
fn anchored(value: f64, scale: f64) -> f64 {
	whole(f64::from(((value / scale) as f32 + 0.001) * scale as f32))
}

/// The device pixel a scaled bitmap's corner lands on (r-interface's render/geometry.rs `snap_device`).
fn snapped(value: f64, scale: f64) -> f64 {
	(((value * 256.0 + scale * 4.0 / 15.0).floor() + 128.0) / 256.0).floor()
}

/// The size in pixels of a font at `ppem`, and its baseline below its line's top (r-interface's render/text.rs `font_size`, `ascent`).
fn metrics(font: &Value, ppem: f64) -> (f64, f64) {
	let (ascender, em) = (number(&font["ascender"]), font["unitsPerEm"].as_f64().unwrap_or(1.0));
	let span = ascender - number(&font["descender"]);
	let units = font["sizeUnits"].as_f64().unwrap_or(span);
	(whole(ppem * units / em) - 1.0, whole(ascender * ppem / em * units / (span + number(&font["lineGap"]))))
}

/// Every glyph's place in [`Page::glyphs`], by its font, size, number and stroke width, and its style.
type Index<'a> = HashMap<([u64; 4], &'a str), usize>;

impl Page {
	/// What r-interface left in `out`: None of a picture without a glyph, which has a scene and no atlas. An error when it left no
	/// scene, or something else than it writes: the text would be one flat image, and nobody would know. Its service writes them only
	/// when it is asked to (r_interface `direct::request`), and an r-interface in this process beside its rows.
	pub(super) fn read(out: &Path) -> Result<Option<Self>> {
		let json = |name: &str| -> Result<Value> { serde_json::from_slice(&std::fs::read(out.join(name)).with_context(|| name.to_string())?).with_context(|| name.to_string()) };
		let scene = json("scene.json")?;
		if !out.join("glyphs.json").exists() {
			return Ok(None);
		}
		let atlas = json("glyphs.json")?;
		let (width, height, rgba) = crate::output::decode_png(&out.join("glyphs.png")).context("glyphs.png")?;
		let coverage = rgba.chunks_exact(4).map(|texel| texel[3]).collect();
		Ok(Self::of(&scene, &atlas, [width, height], coverage))
	}

	fn of(scene: &Value, atlas: &Value, [width, height]: [u32; 2], coverage: Vec<u8>) -> Option<Self> {
		let mut glyphs = Vec::new();
		let mut index = Index::new();
		for glyph in atlas["glyphs"].as_array()? {
			let (key, side) = (&glyph["key"], |name: &str| glyph[name].as_u64().unwrap_or(0) as usize);
			let (from, size) = ([side("x"), side("y")], [side("w"), side("h")]);
			if from[0] + size[0] > width as usize || from[1] + size[1] > height as usize {
				continue;
			}
			index.insert(([key[0].as_u64()?, number(&key[1]).to_bits(), key[2].as_u64()?, number(&key[3]).to_bits()], key[4].as_str().unwrap_or("")), glyphs.len());
			glyphs.push(Glyph { from, size, left: number(&glyph["left"]) as i32, top: number(&glyph["top"]) as i32 });
		}
		let viewport = &scene["viewport"];
		let scale = viewport["glyphScale"].as_f64().or_else(|| viewport["scale"].as_f64()).unwrap_or(1.0);
		let labels = scene["nodes"].as_array()?.iter().filter(|node| node["visible"] != false && node["text"].is_object());
		let texts: Vec<Text> = labels.filter_map(|node| Text::of(node, &scene["fonts"], scale, &index, &glyphs)).collect();
		let widths = texts.iter().flat_map(|text| &text.placed).map(|placed| if let Shape::Solid(size) = placed.shape { size[0] } else { 0 });
		let widest = widths.max()?;
		Some(Self { width: width as usize, coverage, solid: vec![255; widest], glyphs, texts })
	}

	fn size(&self, shape: Shape) -> [usize; 2] {
		match shape {
			Shape::Glyph(glyph) => self.glyphs[glyph].size,
			Shape::Solid(size) | Shape::Stretched(_, size) | Shape::Field(_, size, _) => size,
		}
	}

	/// How much of the field of `glyph` shows in the pixels of a rect of this size with its corner at `corner` of all r-interface drew, as
	/// r-interface has it: read at each pixel's centre, a smoothstep over 1.3 of its change across the block of 2 x 2 pixels.
	fn field(&self, glyph: usize, [across, down]: [usize; 2], out: u16, corner: [i32; 2]) -> Vec<u8> {
		let Glyph { from, size, .. } = self.glyphs[glyph];
		let first = corner.map(|side| side - side.rem_euclid(2));
		let [columns, rows] = [0, 1].map(|axis| (corner[axis] - first[axis]) as usize + [across, down][axis]).map(|side| side + side % 2);
		let place = |axis: usize, at: usize| {
			let to = [across, down][axis] as f64;
			let along = (f64::from(first[axis] - corner[axis]) + at as f64 + 0.5) / to * size[axis] as f64 - 0.5;
			let along = along.clamp(0.0, (size[axis] - 1) as f64);
			(along as usize, (along as usize + 1).min(size[axis] - 1), along.fract())
		};
		let texel = |x: usize, y: usize| f64::from(self.coverage[(from[1] + y) * self.width + from[0] + x]) / 255.0;
		let mut read = Vec::with_capacity(columns * rows);
		for row in 0..rows {
			let (above, below, down) = place(1, row);
			read.extend((0..columns).map(|column| {
				let (left, right, across) = place(0, column);
				(texel(left, above) * (1.0 - across) + texel(right, above) * across) * (1.0 - down) + (texel(left, below) * (1.0 - across) + texel(right, below) * across) * down
			}));
		}
		let skip = [corner[0] - first[0], corner[1] - first[1]].map(|side| side as usize);
		let mut shares = Vec::with_capacity(across * down);
		for row in skip[1]..skip[1] + down {
			for column in skip[0]..skip[0] + across {
				let at = |column: usize, row: usize| read[row * columns + column];
				let (left, top) = (column & !1, row & !1);
				let change = (at(left + 1, top) - at(left, top)).abs() + (at(left, top + 1) - at(left, top)).abs();
				let shown = |value: f64| {
					let t = if change > 0.0 { ((value - 0.5) / (1.3 * change) + 0.5).clamp(0.0, 1.0) } else { f64::from(value >= 0.5) };
					t * t * (3.0 - 2.0 * t)
				};
				let own = shown(at(column, row));
				let share = if out > 0 { shown(at(column, row) + f64::from(out) / 65536.0) - own } else { own };
				shares.push(whole(share * 255.0) as u8);
			}
		}
		shares
	}

	/// A glyph's bitmap and the clear texel round it over a rect of this size (r-interface's render/text.rs `coverage_at`).
	fn stretched(&self, glyph: usize, [across, down]: [usize; 2]) -> Vec<u8> {
		let Glyph { from, size: [w, h], .. } = self.glyphs[glyph];
		let texel = |x: i64, y: i64| {
			let inside = (1..=w as i64).contains(&x) && (1..=h as i64).contains(&y);
			if inside { f64::from(self.coverage[(from[1] + y as usize - 1) * self.width + from[0] + x as usize - 1]) } else { 0.0 }
		};
		let place = |at: usize, to: usize, texels: usize| {
			let along = (at as f64 + 0.5) * ((texels + 2) as f64 / to as f64) - 0.5;
			(along.floor() as i64, whole((along - along.floor()) * 256.0) / 256.0)
		};
		let mut shares = Vec::with_capacity(across * down);
		for row in 0..down {
			let (y, b) = place(row, down, h);
			shares.extend((0..across).map(|column| {
				let (x, a) = place(column, across, w);
				whole((texel(x, y) * (1.0 - a) + texel(x + 1, y) * a) * (1.0 - b) + (texel(x, y + 1) * (1.0 - a) + texel(x + 1, y + 1) * a) * b) as u8
			}));
		}
		shares
	}

	/// The rows of a bitmap or a rect that lie in a picture of `rows` rows with its top at `y`, each with the row it lies in.
	fn rows(&self, shape: Shape, y: i32, rows: i32) -> impl Iterator<Item = (i32, &[u8])> {
		let [across, down] = self.size(shape);
		let start = move |row: usize| match shape {
			Shape::Glyph(glyph) => (self.glyphs[glyph].from[1] + row) * self.width + self.glyphs[glyph].from[0],
			_ => 0,
		};
		let texels = if matches!(shape, Shape::Glyph(_)) { &self.coverage } else { &self.solid };
		(0..down).map(move |row| (y + row as i32, row)).filter(move |(at, _)| (0..rows).contains(at)).map(move |(at, row)| (at, &texels[start(row)..][..across]))
	}

	/// The letters in the picture `rgba` (straight alpha) that r-interface drew of its GUI `gui` with its corner at `corner`, if they
	/// are all of it.
	pub(super) fn sheet(&self, gui: usize, corner: [u32; 2], [width, height]: [u32; 2], rgba: &[u8]) -> Option<Sheet> {
		let corner = corner.map(|side| side as i32);
		let size = [width as i32, height as i32];
		let mut found: Vec<(&Placed, [i32; 2])> = Vec::new();
		for text in self.texts.iter().filter(|text| text.gui == gui) {
			let baselines: Vec<Option<i32>> = (0..text.lines.len()).map(|line| self.baseline(text, line, corner, size, rgba)).collect::<Option<_>>()?;
			found.extend(text.placed.iter().filter_map(|placed| {
				let row = match placed.row {
					Row::Over(line, rise) => baselines[line]? - rise,
					Row::At(row) => row - corner[1],
				};
				Some((placed, [placed.x - corner[0], row]))
			}));
		}
		(!found.is_empty() && self.rebuilds(&found, corner, size, rgba)).then(|| self.pack(&found, [width, height]))
	}

	/// The row of a line's baseline in a picture: of those where the picture shows everything the line is drawn of, the one where it
	/// shows the least else there and the least of the line lies past it. (Its font says it too, by rules that are r-interface's.)
	/// Some(None) for a line wholly past the picture; None when the picture shows the line nowhere.
	fn baseline(&self, text: &Text, line: usize, corner: [i32; 2], [columns, rows]: [i32; 2], rgba: &[u8]) -> Option<Option<i32>> {
		// what the picture shows less twice what is the line's own (what of the line it does not show counts as much as what it shows
		// besides, but for a sum that is the same for every row), and whether any of the line is in it
		let besides = |baseline: i32| -> Option<(i64, bool)> {
			let (mut besides, mut seen) = (0i64, false);
			for (placed, rise) in text.placed.iter().filter_map(|placed| if let Row::Over(own, rise) = placed.row { (own == line).then_some((placed, rise)) } else { None }) {
				for (at, coverage) in self.rows(placed.shape, baseline - rise, rows) {
					for (across, &coverage) in (placed.x - corner[0]..).zip(coverage).filter(|(across, _)| (0..columns).contains(across)) {
						let own = coverage as i32 * placed.alpha as i32 / 255;
						let shown = rgba[(at * columns + across) as usize * 4 + 3] as i32;
						if own > shown + SAME {
							return None;
						}
						besides += i64::from(shown - 2 * own);
						seen = true;
					}
				}
			}
			Some((besides, seen))
		};
		let Line { top, height } = text.lines[line];
		let first = top - corner[1] - height / 2;
		let shown = (first..=first + height * 5 / 2).filter_map(|baseline| besides(baseline).map(|(besides, seen)| (besides, seen.then_some(baseline))));
		shown.min_by_key(|(besides, _)| *besides).map(|(_, baseline)| baseline)
	}

	/// Whether `letters` one over the other are the picture `rgba`, every texel of it.
	fn rebuilds(&self, letters: &[(&Placed, [i32; 2])], corner: [i32; 2], [columns, rows]: [i32; 2], rgba: &[u8]) -> bool {
		let same = if letters.iter().any(|(placed, _)| matches!(placed.shape, Shape::Field(_, _, 1..))) { SAME + CUT } else { SAME };
		// (premultiplied)
		let mut built = vec![[0u8; 4]; (columns * rows) as usize];
		for (placed, [x, y]) in letters {
			let drawn = match placed.shape {
				Shape::Field(glyph, size, out) => self.field(glyph, size, out, [x + corner[0], y + corner[1]]),
				Shape::Stretched(glyph, size) => self.stretched(glyph, size),
				_ => Vec::new(),
			};
			let stretched = (*y..).zip(drawn.chunks_exact(self.size(placed.shape)[0].max(1))).filter(|(at, _)| (0..rows).contains(at));
			let plain = drawn.is_empty().then(|| self.rows(placed.shape, *y, rows)).into_iter().flatten();
			for (at, coverage) in stretched.chain(plain) {
				for (across, &coverage) in (*x..).zip(coverage).filter(|(across, _)| (0..columns).contains(across)) {
					let own = coverage as u32 * placed.alpha as u32;
					let texel = &mut built[(at * columns + across) as usize];
					for (channel, value) in texel.iter_mut().enumerate() {
						let color = placed.color.get(channel).map_or(255, |&color| color as u32);
						*value = ((color * own + *value as u32 * (255 * 255 - own) + 32_512) / (255 * 255)) as u8;
					}
				}
			}
		}
		built.iter().zip(rgba.chunks_exact(4)).all(|(built, shown)| {
			let alpha = shown[3] as i32;
			(built[3] as i32 - alpha).abs() <= same && (0..3).all(|channel| (built[channel] as i32 - (shown[channel] as i32 * alpha + 127) / 255).abs() <= same)
		})
	}

	/// What of a letter the sheet holds.
	fn held(placed: &Placed) -> Held {
		match placed.shape {
			Shape::Glyph(glyph) | Shape::Stretched(glyph, _) => Held::Bitmap(glyph, placed.color, placed.alpha),
			// (a rect of a colour is one texel of it, whatever its size)
			Shape::Solid(_) => Held::Color(placed.color, placed.alpha),
			Shape::Field(glyph, _, out) => {
				let reach = (f64::from(out) / 65536.0 / FIELD_SLOPE).ceil() as u32;
				Held::Field(glyph, FIELD_PAD.saturating_sub(FIELD_EDGE + reach + FIELD_SPARE) as usize)
			}
		}
	}

	/// Every different letter once in a picture of its own, in rows.
	fn pack(&self, found: &[(&Placed, [i32; 2])], image: [u32; 2]) -> Sheet {
		let side = |held: Held| match held {
			Held::Bitmap(glyph, ..) => self.glyphs[glyph].size.map(|side| side as u32),
			Held::Color(..) => [1, 1],
			Held::Field(glyph, less) => self.glyphs[glyph].size.map(|side| side.saturating_sub(2 * less) as u32),
		};
		// (round its quad lie a field's own outer texels, if the sheet leaves any of them out)
		let gutter = |held: Held| if matches!(held, Held::Field(_, 1..)) { 0 } else { GUTTER };
		let room = |held: Held| side(held).map(|side| side + 2 * gutter(held));
		let width = found.iter().map(|(placed, _)| room(Self::held(placed))[0]).max().unwrap_or(0).max(SHEET_WIDTH);
		let mut kept: HashMap<Held, [u32; 2]> = HashMap::new();
		let (mut next, mut tallest) = ([0u32; 2], 0u32);
		let mut letters = Vec::with_capacity(found.len());
		let mut different = Vec::new();
		for &(placed, at) in found {
			let held = Self::held(placed);
			let [w, h] = room(held);
			let from = *kept.entry(held).or_insert_with(|| {
				if next[0] + w > width {
					next = [0, next[1] + tallest];
					tallest = 0;
				}
				let from = next.map(|side| side + gutter(held));
				next[0] += w;
				tallest = tallest.max(h);
				different.push((held, from));
				from
			});
			let (from, size) = (from.map(|side| side as i32), self.size(placed.shape).map(|side| side as u32));
			let whole = |glyph: usize| self.glyphs[glyph].size.map(|side| side as u32);
			let (from, texels, pad, look) = match (placed.shape, held) {
				(Shape::Stretched(glyph, _), _) => (from.map(|side| side - 1), whole(glyph).map(|side| side + 2), 0, Look::Bitmap),
				(Shape::Field(glyph, _, out), Held::Field(_, less)) => {
					let [r, g, b] = placed.color;
					(from.map(|side| side - less as i32), whole(glyph), if less > 0 { -((less as u32 + FIELD_SPARE) as i32) } else { 0 }, Look::Field { color: [r, g, b, placed.alpha], out })
				}
				(Shape::Solid(_), _) => (from, [1, 1], 0, Look::Solid),
				_ => (from, size, PAD as i32, Look::Bitmap),
			};
			letters.push(Letter { at, size, from, texels, pad, look });
		}
		let height = next[1] + tallest;
		let mut rgba = vec![0u8; (width * height * 4) as usize];
		for (held, [x, y]) in different {
			let [across, down] = side(held).map(|side| side as usize);
			for row in 0..down {
				let texels = |glyph: usize, less: usize| {
					let from = self.glyphs[glyph].from;
					&self.coverage[(from[1] + less + row) * self.width + from[0] + less..][..across]
				};
				let (coverage, color, alpha) = match held {
					Held::Bitmap(glyph, color, alpha) => (texels(glyph, 0), color, alpha),
					Held::Color(color, alpha) => (WHOLE, color, alpha),
					Held::Field(glyph, less) => (texels(glyph, less), [255; 3], 255),
				};
				let start = ((y as usize + row) * width as usize + x as usize) * 4;
				for (texel, &coverage) in rgba[start..].chunks_exact_mut(4).zip(coverage) {
					texel[..3].copy_from_slice(&color);
					texel[3] = ((coverage as u32 * alpha as u32 + 127) / 255) as u8;
				}
			}
		}
		Sheet { width, height, rgba, letters: Letters { image, letters } }
	}
}

/// A size of a font a billboard's text is drawn from (r-interface's glyphs.rs `billboard_field`, `billboard_raster`), or a SurfaceGui's
/// letters of more than 100 GUI pixels (`raster_ppem`).
struct Drawn {
	/// The size its glyphs are kept at, and the device pixels a texel of them covers.
	ppem: f64,
	texel: f64,
	/// How much of a stroke's width is drawn.
	shrink: f64,
	/// From a distance field, not the bitmap.
	field: bool,
}

impl Drawn {
	/// What a SurfaceGui's glyph at `ppem` is drawn from if it is larger than a client keeps letters: the one of [`LARGEST`] GUI pixels,
	/// stretched. Rich TextScaled text isn't held to that size (scene board world-text fuzz-11 has 180, fuzz-17 112).
	fn capped(font: &Value, ppem: f64, scale: f64) -> Option<Self> {
		let em = font["unitsPerEm"].as_f64().unwrap_or(1.0);
		let units = font["sizeUnits"].as_f64().unwrap_or(number(&font["ascender"]) - number(&font["descender"]));
		let (size, kept) = ((ppem * units / em).round() - 1.0, (LARGEST * scale).round());
		(size > kept && kept > 0.0).then(|| Self { ppem: ((kept + 1.0) * em / units * 1e5).round() / 1e5, texel: size / kept, shrink: 1.0, field: false })
	}

	/// What a glyph at `ppem` is drawn from; None for one drawn as it is. `by` is the factor its text is scaled by (1: it isn't).
	fn of(font: &Value, ppem: f64, by: f64, scale: f64) -> Option<Self> {
		let em = font["unitsPerEm"].as_f64().unwrap_or(1.0);
		let units = font["sizeUnits"].as_f64().unwrap_or(number(&font["ascender"]) - number(&font["descender"]));
		let size = ((ppem / by * units / em).round() - 1.0) * by;
		let drawn = if by == 1.0 { size } else { ((size / scale / 6.0).ceil() * 6.0 * scale).floor() };
		let ppem_of = |size: f64| (size + 1.0) * em / units;
		if size <= 0.0 {
			None
		} else if drawn >= 34.0 {
			let master = if drawn < 56.0 { 34.0 } else { 56.0 };
			Some(Self { ppem: ppem_of(master), texel: size / master, shrink: size / drawn, field: true })
		} else {
			(by != 1.0).then(|| Self { ppem: ppem_of(drawn), texel: size / drawn, shrink: 1.0, field: false })
		}
	}
}

impl Text {
	/// What a label's text is drawn of, in r-interface's order (its render/text.rs `quads_memo`): the marks, the strokes round every
	/// letter, those of rich `<stroke>`s, the TextStroke, the letters, then the lines under and through them. What this leaves out, the
	/// picture says ([`Page::sheet`]).
	fn of(node: &Value, fonts: &Value, scale: f64, index: &Index, glyphs: &[Glyph]) -> Option<Self> {
		// (RObjectGui<number>, r_interface.rs `atlas_dom`)
		let gui: usize = node["path"].as_str()?.split('.').find_map(|name| name.strip_prefix("RObjectGui")?.parse().ok())?;
		let text = &node["text"];
		let quarters = text["subpixel"].as_f64() == Some(4.0);
		// (a billboard's text, and what it is scaled by)
		let by = text["field"].as_f64().filter(|by| *by > 0.0);
		let around: Vec<&Value> = node["strokes"].as_array().into_iter().flatten().filter(|stroke| stroke["mode"] == "Contextual").collect();
		let own = color(&text["color"]).unwrap_or([255; 3]);
		let paint = |run: &Value| (color(&run["color"]).unwrap_or(own), byte(opacity(run) * opacity(text)));
		let mut lines = Vec::new();
		let mut strokes: Vec<Vec<Placed>> = around.iter().map(|_| Vec::new()).collect();
		let mut copies: [Vec<Placed>; 4] = Default::default();
		let (mut marks, mut tagged, mut letters, mut over) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
		let run_of = |glyph: &Value| glyph[4].as_u64().map_or(usize::MAX, |run| run as usize);
		for (at, line) in text["lines"].as_array()?.iter().enumerate() {
			let pen = line["px"].as_f64().unwrap_or_else(|| whole(number(&line["x"])));
			lines.push(Line { top: whole(number(&line["top"])) as i32, height: number(&line["height"]).ceil() as i32 });
			let entries = line["glyphs"].as_array()?;
			let kept_as = |glyph: &Value| {
				let (font, ppem) = (&fonts[glyph[0].as_u64().unwrap_or(0) as usize], number(&glyph[3]));
				by.map_or_else(|| Drawn::capped(font, ppem, scale), |by| Drawn::of(font, ppem, by, scale))
			};
			// a billboard's says where its baseline is, and so does one with stretched letters: that of its largest glyph
			let baseline = by.or_else(|| entries.iter().any(|glyph| kept_as(glyph).is_some()).then_some(1.0)).and_then(|by| {
				let sizes = entries.iter().map(|glyph| metrics(&fonts[glyph[0].as_u64().unwrap_or(0) as usize], number(&glyph[3]) / by));
				let ascent = sizes.reduce(|most, next| if next.0 > most.0 { next } else { most })?.1 * by;
				let top = number(&line["top"]);
				Some(if by == 1.0 { anchored(top, scale) } else { top } + line["ascent"].as_f64().unwrap_or(ascent))
			});
			for (nth, glyph) in entries.iter().enumerate() {
				let run = &text["runs"][run_of(glyph)];
				let (font, id) = (glyph[0].as_u64()?, glyph[1].as_u64()?);
				let drawn = kept_as(glyph);
				let kept = |ppem: f64, width: f64, style: &str| {
					let found = index.get(&([font, ppem.to_bits(), id, width.to_bits()], style)).copied();
					found.filter(|&found| !glyphs[found].size.contains(&0))
				};
				// (a space has no bitmap; one missing for another reason leaves the picture not rebuilt)
				let place = |out: &mut Vec<Placed>, width: f64, join: &str, (color, alpha): ([u8; 3], u8), [right, down]: [i32; 2]| {
					if alpha == 0 {
						return;
					}
					let styled = |quarter: &str| if join.is_empty() || quarter.is_empty() { format!("{join}{quarter}") } else { format!("{join}+{quarter}") };
					if let (Some(drawn), Some(baseline)) = (&drawn, baseline) {
						let found = if drawn.field { kept(drawn.ppem, 0.0, "f") } else { kept(drawn.ppem, bitmap_width(width), &styled(if quarters { "q0" } else { "" })) };
						let Some(found) = found else {
							return;
						};
						// its rect: a field's own, a bitmap's with the clear texel round it
						let Glyph { size, left, top, .. } = glyphs[found];
						let clear = if drawn.field { 0.0 } else { f64::from(PAD) };
						let exact = line["pens"][nth].as_f64().filter(|_| drawn.field);
						let (x, y) = (pen + exact.unwrap_or(number(&glyph[2])) + f64::from(right), baseline + f64::from(down));
						let edge = |value: f64| if drawn.field { anchored(value, scale) } else { snapped(value, scale) };
						let first = [edge(x + (f64::from(left) - clear) * drawn.texel), edge(y - (f64::from(top) + clear) * drawn.texel)];
						let last = [edge(x + (f64::from(left) + size[0] as f64 + clear) * drawn.texel), edge(y + (size[1] as f64 - f64::from(top) + clear) * drawn.texel)];
						if last[0] <= first[0] || last[1] <= first[1] {
							return;
						}
						let rect = [last[0] - first[0], last[1] - first[1]].map(|side| side as usize);
						let further = width * drawn.shrink / drawn.texel * FIELD_SLOPE;
						let shape = if drawn.field { Shape::Field(found, rect, (further * 65536.0).round().min(65535.0) as u16) } else { Shape::Stretched(found, rect) };
						out.push(Placed { shape, x: first[0] as i32, row: Row::At(first[1] as i32), color, alpha });
						return;
					}
					// (a TextStroke's copies to either side may round another way than their letter)
					let copies = line["copies"].as_array().filter(|_| right != 0).and_then(|copies| copies.iter().find(|copy| copy[0].as_u64() == Some(nth as u64)));
					let x = number(copies.map_or(&glyph[2], |copy| &copy[if right < 0 { 1 } else { 2 }]));
					// (quarter-pixel text: the whole pixel under the pen, its bitmap drawn at the quarter)
					let (x, quarter) = if quarters { ((x + 0.125).floor(), ["q0", "q1", "q2", "q3"][(((x - x.floor()) * 4.0 + 0.5).floor() as usize) & 3]) } else { (whole(x), "") };
					if let Some(found) = kept(number(&glyph[3]), bitmap_width(width), &styled(quarter)) {
						let Glyph { left, top, .. } = glyphs[found];
						let row = baseline.map_or(Row::Over(at, top - down), |baseline| Row::At(baseline as i32 - top + down));
						out.push(Placed { shape: Shape::Glyph(found), x: (pen + x) as i32 + left + right, row, color, alpha });
					}
				};
				let stroke = |out: &mut Vec<Placed>, stroke: &Value| {
					let join = match stroke["joins"].as_str().unwrap_or("").to_ascii_lowercase().as_str() {
						"miter" => "miter",
						"bevel" => "bevel",
						_ => "",
					};
					let width = stroke_width(stroke, scale);
					if width > 0.0 {
						place(out, width, join, (color(&stroke["color"]).unwrap_or([0; 3]), byte(opacity(stroke))), [0, 0]);
					}
				};
				if run["stroke"].is_object() {
					stroke(&mut tagged, &run["stroke"]);
				} else {
					strokes.iter_mut().zip(&around).for_each(|(out, around)| stroke(out, around));
				}
				if text["stroke"].is_object() {
					let paint = (color(&text["stroke"]["color"]).unwrap_or([0; 3]), byte(opacity(&text["stroke"]) * opacity(text)));
					copies.iter_mut().zip([[-1, -1], [1, -1], [-1, 1], [1, 1]]).for_each(|(out, off)| place(out, 0.0, "", paint, off));
				}
				place(&mut letters, 0.0, "", paint(run), [0, 0]);
			}
			for segment in line["runs"].as_array().into_iter().flatten() {
				let (number_of, left, right) = (segment[0].as_u64()? as usize, number(&segment[1]), number(&segment[2]));
				let run = &text["runs"][number_of];
				let Some(glyph) = entries.iter().find(|&glyph| run_of(glyph) == number_of).or(entries.first()) else {
					continue;
				};
				let (size, ascent) = metrics(&fonts[glyph[0].as_u64()? as usize], number(&glyph[3]));
				let thickness = (size / scale / 20.0 - 1e-9).ceil() * scale;
				// (`down` from the line's top)
				let solid = |down: f64, height: f64, (color, alpha): ([u8; 3], u8)| {
					let shape = Shape::Solid([(right - left).max(0.0) as usize, height as usize]);
					let row = baseline.map_or(Row::Over(at, (ascent - down) as i32), |baseline| Row::At((baseline - ascent + down) as i32));
					(right > left && alpha > 0).then_some(Placed { shape, x: (pen + left) as i32, row, color, alpha })
				};
				if run["mark"].is_object() {
					marks.extend(solid(0.0, size, (color(&run["mark"]["color"]).unwrap_or([0; 3]), byte(opacity(&run["mark"])))));
				}
				if run["underline"] == true {
					let height = thickness.floor().max(1.0);
					over.extend(solid(size - height, height, paint(run)));
				}
				if run["strike"] == true {
					over.extend(solid((size / 2.0).ceil() + 1.0, thickness.ceil().max(1.0), paint(run)));
				}
			}
		}
		let placed: Vec<Placed> = marks.into_iter().chain(strokes.into_iter().flatten()).chain(tagged).chain(copies.into_iter().flatten()).chain(letters).chain(over).collect();
		(!placed.is_empty()).then_some(Self { gui, lines, placed })
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;

	/// Two letters of 3 x 4 texels whose edge columns are half covered in a line of `runs`, the first of 6 px and at the pen, `second`
	/// after it; `segments` says where in the line each run is.
	fn page(runs: Value, second: Value, segments: Value) -> Page {
		let bitmap = [128, 255, 128].repeat(4);
		let glyph = |width: f64, style: &str| json!({ "key": [0, 6.0, 7, width, style], "x": 0, "y": 0, "w": 3, "h": 4, "left": 1, "top": 4 });
		let text = json!({ "color": [1, 1, 1], "transparency": 0, "subpixel": 4, "runs": runs, "lines": [{ "px": 10, "top": 20.5, "height": 8, "runs": segments, "glyphs": [[0, 7, 0, 6.0], second] }] });
		let fonts = json!([{ "ascender": 750, "descender": -250, "unitsPerEm": 1000 }]);
		let nodes = json!([{ "path": "CoreGui.RObjectGui2.Cell" }, { "path": "CoreGui.RObjectGui2.Cell.Canvas.Label", "text": text }]);
		Page::of(&json!({ "nodes": nodes, "fonts": fonts, "viewport": { "scale": 1 } }), &json!({ "glyphs": [glyph(0.0, "q0"), glyph(2.0, "miter+q0")] }), [3, 4], bitmap).unwrap()
	}

	/// r-interface's picture of `letters` (their columns), its corner at (8, 16) of what it drew: 12 x 12, the letters' tops in row 7.
	fn picture(letters: &[(i32, [u8; 3])]) -> Vec<u8> {
		let mut premultiplied = vec![[0.0f64; 4]; 144];
		for (x, color) in letters {
			for row in 7..11 {
				for (column, coverage) in [128.0, 255.0, 128.0].into_iter().enumerate() {
					let texel = &mut premultiplied[row * 12 + *x as usize + column];
					for (channel, value) in texel.iter_mut().enumerate() {
						let own = color.get(channel).map_or(1.0, |&color| color as f64 / 255.0);
						*value = own * coverage / 255.0 + *value * (1.0 - coverage / 255.0);
					}
				}
			}
		}
		let straight = |texel: &[f64; 4]| -> [u8; 4] { std::array::from_fn(|channel| (if channel < 3 { texel[channel] / texel[3].max(1e-9) } else { texel[3] } * 255.0).round() as u8) };
		premultiplied.iter().flat_map(straight).collect()
	}

	/// The texel of a sheet `across` from a letter's corner.
	fn texel(sheet: &Sheet, letter: &Letter, across: u32) -> [u8; 4] {
		let [x, y] = letter.from.map(|side| side as u32);
		sheet.rgba[((y * sheet.width + x + across) * 4) as usize..][..4].try_into().unwrap()
	}

	const WHITE: [u8; 3] = [255; 3];

	/// Letters that overlap in the picture come apart, each at its place in it, the same letter once in the sheet with clear texels
	/// round it.
	#[test]
	fn letters_come_apart_where_they_overlap() {
		let page = page(json!([]), json!([0, 7, 2, 6.0]), json!([]));
		let sheet = page.sheet(2, [8, 16], [12, 12], &picture(&[(3, WHITE), (5, WHITE)])).unwrap();
		let letter = |x| Letter::plain([x, 7], [3, 4], [GUTTER as i32; 2], false);
		assert_eq!(sheet.letters, Letters { image: [12, 12], letters: vec![letter(3), letter(5)] });
		assert_eq!((sheet.width, sheet.height), (SHEET_WIDTH, 4 + 2 * GUTTER));
		let alpha = |x: u32, y: u32| sheet.rgba[((y * sheet.width + x) * 4 + 3) as usize];
		assert_eq!([2, 3, 4, 5, 6].map(|x| alpha(x, 4)), [0, 128, 255, 128, 0]);
		assert_eq!([2, 3, 6, 7].map(|y| alpha(4, y)), [0, 255, 255, 0]);
	}

	/// A run's colour is its letters' own: the same letter in another colour is another in the sheet.
	#[test]
	fn a_runs_letters_have_its_colour() {
		let page = page(json!([{ "color": [1, 0, 0] }]), json!([0, 7, 2, 6.0, 0]), json!([]));
		let sheet = page.sheet(2, [8, 16], [12, 12], &picture(&[(3, WHITE), (5, [255, 0, 0])])).unwrap();
		let colors: Vec<_> = sheet.letters.letters.iter().map(|letter| texel(&sheet, letter, 1)).collect();
		assert_eq!(colors, [[255; 4], [255, 0, 0, 255]]);
	}

	/// A rich stroke is letters of its own under all the others.
	#[test]
	fn a_stroke_is_under_every_letter() {
		let page = page(json!([{ "stroke": { "color": [0, 0, 1], "joins": "miter", "thickness": 2, "transparency": 0 } }]), json!([0, 7, 2, 6.0, 0]), json!([]));
		let sheet = page.sheet(2, [8, 16], [12, 12], &picture(&[(5, [0, 0, 255]), (3, WHITE), (5, WHITE)])).unwrap();
		let drawn: Vec<_> = sheet.letters.letters.iter().map(|letter| (letter.at[0], texel(&sheet, letter, 1))).collect();
		assert_eq!(drawn, [(5, [0, 0, 255, 255]), (3, [255; 4]), (5, [255; 4])]);
	}

	/// A mark is a solid rect under the letters: a texel of its colour in the sheet, its rect in the image. Its run's font is 7 px high
	/// with its baseline 6 px below its top (8 px to the em, three quarters of it over the baseline).
	#[test]
	fn a_mark_is_a_rect_under_the_letters() {
		// (the font has no bitmap of the run's own letter)
		let page = page(json!([{ "mark": { "color": [1, 1, 0], "transparency": 0 } }]), json!([0, 7, 2, 8.0, 0]), json!([[0, 1, 4]]));
		let letter = picture(&[(3, WHITE)]);
		let marked: Vec<u8> = letter.chunks_exact(4).enumerate().flat_map(|(at, texel)| if (5..12).contains(&(at / 12)) && (3..6).contains(&(at % 12)) { [255, 255, texel[3], 255] } else { [texel[0], texel[1], texel[2], texel[3]] }).collect();
		let sheet = page.sheet(2, [8, 16], [12, 12], &marked).unwrap();
		assert_eq!(sheet.letters.letters[0], Letter::plain([3, 5], [3, 7], [GUTTER as i32; 2], true));
		assert_eq!((sheet.letters.letters.len(), texel(&sheet, &sheet.letters.letters[0], 0)), (2, [255, 255, 0, 255]));
	}

	/// A billboard's letter of 40 px from its distance field with a UIStroke of 2 GUI pixels round it: the stroke is the same field with its
	/// outline further out. The field is a stem's, 9 texels wide, as high as its quad; the picture's columns are what the same rule
	/// gives in a program of its own, which drew a line of SourceSans as r-interface does (none of its pixels more than 1.5 off).
	#[test]
	fn a_billboards_letters_are_distance_fields_over_whole_pixels() {
		let [w, h] = [9 + 2 * FIELD_PAD, 20 + 2 * FIELD_PAD];
		let across = |x: u32| (128.0 + 5.1 * (x as f64 + 0.5 - f64::from(FIELD_PAD)).min(f64::from(w - FIELD_PAD) - x as f64 - 0.5)).clamp(0.0, 255.0) as u8;
		let field: Vec<u8> = (0..h).flat_map(|_| (0..w).map(across)).collect();
		let atlas = json!({ "glyphs": [{ "key": [0, 35.0, 7, 0.0, "f"], "x": 0, "y": 0, "w": w, "h": h, "left": 3 - 26, "top": 20 + 26 }] });
		let text = json!({ "field": 1, "color": [1, 1, 1], "transparency": 0, "subpixel": 4, "lines": [{ "px": 8, "top": 20, "height": 41, "pens": [10.3], "glyphs": [[0, 7, 10.25, 41.0]] }] });
		let stroke = json!([{ "mode": "Contextual", "color": [0, 0, 0], "thickness": 2, "transparency": 0, "joins": "Round" }]);
		let nodes = json!([{ "path": "CoreGui.RObjectGui2.Cell.Canvas.Label", "text": text, "strokes": stroke }]);
		let fonts = json!([{ "ascender": 750, "descender": -250, "unitsPerEm": 1000 }]);
		let page = Page::of(&json!({ "nodes": nodes, "fonts": fonts, "viewport": { "scale": 1.5 } }), &atlas, [w, h], field).unwrap();
		let mut row = [[0u8; 4]; 40];
		for (column, alpha) in [(10, 93), (11, 255), (12, 255), (13, 181), (24, 181), (25, 255), (26, 255), (27, 93)] {
			row[column] = [0, 0, 0, alpha];
		}
		row[14..24].fill([255; 4]);
		// (the letter's 74 of white over the stroke's 181)
		(row[13], row[24]) = ([93, 93, 93, 202], [93, 93, 93, 202]);
		let sheet = page.sheet(2, [8, 16], [40, 24], &row.repeat(24).concat()).unwrap();
		let letter = |from: [i32; 2], pad: i32, color: [u8; 4], out: u16| Letter { at: [-17, -19], size: [72, 85], from, texels: [w, h], pad, look: Look::Field { color, out } };
		assert_eq!(sheet.letters, Letters { image: [40, 24], letters: vec![letter([-15, -15], -18, [0, 0, 0, 255], 3342), letter([31 - 18, -18], -21, [255; 4], 0)] });
		// the field's texels as they are, those of the letter's own without the outer 18
		assert_eq!((sheet.width, sheet.height), (SHEET_WIDTH, h - 2 * 15));
		let texels = |x: u32| sheet.rgba[(31 - 18 + x) as usize * 4..][..4].to_vec();
		assert_eq!([18, 25, 26, 30].map(texels), [18, 25, 26, 30].map(|x| vec![255, 255, 255, across(x)]));
	}

	/// A picture with no scene beside it is an error: its text could only be one flat image, and nobody would know. A scene without
	/// a glyph has nothing to place.
	#[test]
	fn a_text_without_its_letters_is_an_error() {
		let out = std::env::temp_dir().join(format!("r-object-gui-letters-{}", std::process::id()));
		std::fs::create_dir_all(&out).unwrap();
		let read = |files: &[(&str, &str)]| {
			for (name, text) in files {
				std::fs::write(out.join(name), text).unwrap();
			}
			Page::read(&out).map(|page| page.is_some()).map_err(|error| format!("{error:#}"))
		};
		assert!(read(&[]).unwrap_err().contains("scene.json"));
		assert_eq!(read(&[("scene.json", "{}")]), Ok(false));
		assert!(read(&[("glyphs.json", "{}")]).unwrap_err().contains("glyphs.png"));
		std::fs::remove_dir_all(&out).unwrap();
	}

	/// Text of 112 GUI pixels on a SurfaceGui: its letters are those of 100, stretched over whole pixels. The "i" of the scene board's
	/// world-text fuzz-17 (Font.Arcade, view scale 1.5; its bitmap filled here) goes from 427 to 499 and from 220 to 304 on the canvas in
	/// a Roblox client, its pen 276.47 px after its line's start at 140.
	#[test]
	fn a_letter_over_100_px_is_the_one_of_100_stretched_as_recorded() {
		let font = json!({ "ascender": 859, "descender": -190, "unitsPerEm": 1024 });
		let atlas = json!({ "glyphs": [{ "key": [0, 147.40133, 76, 0.0, "q0"], "x": 0, "y": 0, "w": 63, "h": 73, "left": 10, "top": 76 }] });
		let text = json!({ "color": [1, 1, 1], "transparency": 0, "subpixel": 4, "lines": [{ "px": 140, "top": 168, "height": 168, "glyphs": [[0, 76, 276.46875, 164.97235]] }] });
		let nodes = json!([{ "path": "CoreGui.RObjectGui2.Cell.Canvas.Label", "text": text }]);
		let page = Page::of(&json!({ "nodes": nodes, "fonts": [font.clone()], "viewport": { "scale": 1.5 } }), &atlas, [63, 73], vec![255; 63 * 73]).unwrap();
		// r-interface's picture with its corner at (400, 200): 72 x 84 px of 65 x 75 texels, the outermost ones clear
		let soft = |at: usize, count: usize, second: f64| match at.min(count - 1 - at) {
			0 => 0.0,
			1 => second,
			_ => 1.0,
		};
		let mut shown = vec![0u8; 128 * 128 * 4];
		for row in 0..84 {
			for column in 0..72 {
				let alpha = (255.0 * soft(column, 72, 219.0 / 256.0) * soft(row, 84, 215.0 / 256.0)).round() as u8;
				let texel = ((20 + row) * 128 + 27 + column) * 4;
				shown[texel..texel + 4].copy_from_slice(&[255, 255, 255, alpha]);
			}
		}
		let sheet = page.sheet(2, [400, 200], [128, 128], &shown).unwrap();
		let letter = Letter { at: [27, 20], size: [72, 84], from: [GUTTER as i32 - 1; 2], texels: [65, 75], pad: 0, look: Look::Bitmap };
		assert_eq!(sheet.letters, Letters { image: [128, 128], letters: vec![letter] });
		// (100 GUI pixels, 150 on the view: as it is)
		assert!(Drawn::capped(&font, 151.0 * 1024.0 / 1049.0, 1.5).is_none());
	}

	/// A picture that holds anything else than the letters stays one image, and so does another GUI's.
	#[test]
	fn text_with_anything_else_to_it_stays_one_image() {
		let page = page(json!([]), json!([0, 7, 2, 6.0]), json!([]));
		let letters = picture(&[(3, WHITE), (5, WHITE)]);
		let mut underlined = letters.clone();
		underlined[(11 * 12 + 4) * 4..][..4].fill(255);
		assert!(page.sheet(2, [8, 16], [12, 12], &underlined).is_none());
		assert!(page.sheet(2, [8, 16], [12, 12], &picture(&[(3, [0, 0, 255]), (5, [0, 0, 255])])).is_none());
		assert!(page.sheet(1, [8, 16], [12, 12], &letters).is_none());
		assert!(page.sheet(2, [80, 16], [12, 12], &[0; 144 * 4]).is_none());
	}
}
