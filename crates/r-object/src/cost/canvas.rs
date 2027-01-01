//! Which objects of a GUI in the world Roblox draws, by where they stand on its canvas: one wholly out of it, or of what an
//! ancestor of it clips to, is left out, whatever the GUI's own ClipsDescendants says, and one a pixel in draws whole (client
//! 0.751: a frame, an image and a text at nineteen places of a BillboardGui and of a SurfaceGui). An object goes by its place before
//! it is turned. An object whose place depends on unavailable measurements counts as in.
//! A ScreenGui's objects go by the whole view ([`Area::screen`]).

use std::collections::HashMap;

use rbx_dom_weak::Instance;
use rbx_dom_weak::types::{Ref, UDim, Variant};

use super::slices::Pictures;
use crate::scene::guis::{ScreenArea, top_bar_buttons_end, top_bar_inset};
use crate::scene::load::Document;
use crate::scene::props;

/// Where something lies along one axis, in GUI pixels: its start and its length; none where not worked out.
type Span = Option<(f32, f32)>;

/// How far in an object has to stand to draw, in GUI pixels: less than what rounding leaves of one that ends on the edge.
const IN: f32 = 0.01;

/// From how many pixels on the letters of a BillboardGui's text are large ones: they share no draw with smaller letters, and their
/// outline draws before them, apart (client 0.751: 22 fonts, each small at 33.96 and large at 34.02).
const LARGE: f32 = 34.0;
/// The same of a TextScaled text, by the size at which it fits its object (client 0.751: a box of 31 pixels, not one of 30).
const LARGE_FITTED: f32 = 30.0;
/// How much of its object a TextScaled text fills (client 0.751: 59.4 pixels of 60).
const FILLED: f32 = 0.99;
/// How many times its TextSize the Legacy font draws (client 0.751: large from 23 on).
const LEGACY: f32 = 1.5;
/// How wide a letter is taken to be, of its height, where a text is fitted to its object.
const LETTER: f32 = 0.5;

/// How far past its first letters, its top line, its last letters and its bottom line the box Roblox culls a text of a BillboardGui by
/// reaches: so many pixels, and so many times the size of its letters (client 0.751: "Echo Relay" at nine sizes from 8 to 90 pixels, one
/// letter and thirty, aligned to each side, at 20 and 70 degrees and at 34 and 100 studs, within three pixels).
const PAST: [(f32, f32); 4] = [(32.6, 1.9), (32.0, 1.45), (34.0, 1.5), (34.3, 2.0)];
/// How much farther each of those edges stands for every pixel a TextScaled text's letters are smaller than the 100 it grows to at most
/// (the same, of 16, 39, 60 and 89 pixels, within eight).
const PAST_SCALED: [f32; 4] = [0.72, 1.04, 0.88, 0.98];

/// Where something lies on a canvas, in GUI pixels: its left, its top, its right and its bottom.
pub(super) type Reach = [f32; 4];

/// The box round two.
pub(super) fn both(a: Option<Reach>, b: Option<Reach>) -> Option<Reach> {
	let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
	Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// `Enum.AutomaticSize`: X 1, Y 2, XY 3.
const AUTOMATIC: [u32; 2] = [1, 2];

/// Where an object of a GUI, or its canvas, stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Area<'a> {
	managed: bool,
	scroll: Option<Scroll>,
	spans: [Span; 2],
	/// Its lengths, known of an object of so many pixels where its place is not.
	lengths: [Option<f32>; 2],
	/// Along an axis on which an object is as long as what is in it (AutomaticSize): where its AnchorPoint stands, how much of the
	/// object lies before that, and the length its Size gives it at least.
	hung: [Option<(f32, f32, f32)>; 2],
	/// The UIScales over what is in it, together.
	scale: f32,
	/// What the canvas and the clipping objects above leave to draw on, along each axis: from and to.
	clip: [(f32, f32); 2],
	/// The sizes of the pictures its sliced images show.
	pictures: &'a Pictures,
	/// Whether it is in a BillboardGui, whose large letters draw apart.
	billboard: bool,
}

impl<'a> Area<'a> {
	/// A canvas of `size` GUI pixels. (One of no size draws what stands over its point.)
	pub(super) fn canvas(size: [f32; 2], pictures: &'a Pictures) -> Self {
		let size = size.map(|length| if length.is_finite() { length.max(0.0) } else { 0.0 });
		Self { managed: false, scroll: None, spans: size.map(|length| Some((0.0, length))), lengths: size.map(Some), hung: [None; 2], scale: 1.0, clip: size.map(|length| (0.0, length)), pictures, billboard: false }
	}

	/// A canvas of which nothing is known: everything draws.
	pub(super) fn unknown(pictures: &'a Pictures) -> Self {
		Self { managed: false, scroll: None, spans: [None; 2], lengths: [None; 2], hung: [None; 2], scale: 1.0, clip: [(f32::NEG_INFINITY, f32::INFINITY); 2], pictures, billboard: false }
	}

	/// How long an object that stands here is across and down, where it is known.
	pub(super) fn lengths(&self) -> [Option<f32>; 2] {
		self.lengths
	}

	/// The size of a rounded frame in screen pixels. Each edge lands on a pixel of its own.
	pub(super) fn pixel_size(&self) -> Option<[f32; 2]> {
		let [Some(x), Some(y)] = self.spans else { return None };
		Some([x, y].map(|(start, length)| (start + length).round() - start.round()))
	}

	/// The UIScales over it and its own, together.
	pub(super) fn scale(&self) -> f32 {
		self.scale
	}

	pub(super) fn pictures(&self) -> &'a Pictures {
		self.pictures
	}

	/// The same canvas as a BillboardGui's.
	pub(super) fn of_billboard(self) -> Self {
		Self { billboard: true, ..self }
	}

	/// Where the object that stands here lies, turned by `turned` degrees; along an axis its place is not known on, all of what clips it.
	pub(super) fn reach(&self, turned: f32) -> Reach {
		let [(left, right), (top, bottom)] = [0, 1].map(|axis| self.spans[axis].map_or(self.clip[axis], |(start, length)| (start, start + length)));
		let (sin, cos) = turned.to_radians().sin_cos();
		if sin == 0.0 || self.spans.contains(&None) {
			return [left, top, right, bottom];
		}
		let (middle, half) = ([(left + right) * 0.5, (top + bottom) * 0.5], [(right - left) * 0.5, (bottom - top) * 0.5]);
		let half = [half[0] * cos.abs() + half[1] * sin.abs(), half[0] * sin.abs() + half[1] * cos.abs()];
		[middle[0] - half[0], middle[1] - half[1], middle[0] + half[0], middle[1] + half[1]]
	}

	/// How many screen pixels a quad covers. For a turned object use the fraction of its bounding box inside the clip.
	/// A layout may give the object's size without saying exactly where it stands.
	pub(super) fn covered(&self, reach: Reach) -> f64 {
		let [Some(width), Some(height)] = self.lengths else { return 0.0 };
		let area = width.max(0.0) * height.max(0.0);
		let pixels = area * self.fraction(reach);
		if pixels.is_finite() { f64::from(pixels) } else { 0.0 }
	}

	fn fraction(&self, reach: Reach) -> f32 {
		[0, 1].map(|axis| {
			let (from, to) = self.clip[axis];
			let (a, b) = (reach[axis], reach[axis + 2]);
			if b <= a || from >= to {
				0.0
			} else if !a.is_finite() || !b.is_finite() {
				1.0
			} else {
				((b.min(to) - a.max(from)) / (b - a)).clamp(0.0, 1.0)
			}
		}).into_iter().product()
	}

	/// The pixels of a typical glyph quad, before counting the glyphs and their outlines.
	pub(super) fn letter_pixels(&self, document: &Document, object: &Instance, reach: Reach) -> f64 {
		let size = if props::bool(object, "TextScaled", false) {
			fitted_text(object, self.lengths).unwrap_or_default()
		} else {
			self.text_size(document, object)
		};
		let pixels = LETTER * size * size * self.fraction(reach);
		if pixels.is_finite() { f64::from(pixels) } else { 0.0 }
	}

	/// The box Roblox culls the text of an object that stands here by, in a BillboardGui ([`PAST`]).
	pub(super) fn text_reach(&self, document: &Document, object: &Instance) -> Reach {
		let whole = self.reach(0.0);
		let scaled = props::bool(object, "TextScaled", false);
		let Some(size) = (if scaled { fitted_text(object, self.lengths) } else { Some(self.text_size(document, object)) }) else { return whole };
		let room = if scaled || props::bool(object, "TextWrapped", false) { (whole[2] - whole[0]).max(size) } else { f32::INFINITY };
		let across = (room / (size * LETTER)).max(1.0);
		let (mut longest, mut lines) = (0.0f32, 0.0);
		for line in plain_text(object).split('\n') {
			let letters = line.chars().count() as f32;
			longest = longest.max(letters.min(across));
			lines += (letters / across).ceil().max(1.0);
		}
		// how much of the room left over stands before it (Enum.TextXAlignment: Left 0, Right 1, Center 2; TextYAlignment: Top 0, Center 1, Bottom 2)
		let before = [
			[0.0, 1.0, 0.5][props::enum_value(object, "TextXAlignment", 2).min(2) as usize],
			[0.0, 0.5, 1.0][props::enum_value(object, "TextYAlignment", 1).min(2) as usize],
		];
		let extent = [longest * size * LETTER, lines * size];
		// (one that is as large as its letters lies about its AnchorPoint; of one a layout places nothing is known)
		let start = [0, 1].map(|axis| {
			let (from, length) = self.spans[axis].or_else(|| {
				let (at, share, least) = self.hung[axis]?;
				let length = extent[axis].max(least);
				Some((at - length * share, length))
			})?;
			Some(from + (length - extent[axis]) * before[axis])
		});
		let [Some(start_x), Some(start_y)] = start else { return whole };
		let start = [start_x, start_y];
		let smaller = if scaled { (100.0 - size).max(0.0) } else { 0.0 };
		let [left, top, right, bottom] = [0, 1, 2, 3].map(|edge| PAST[edge].0 + PAST[edge].1 * size + PAST_SCALED[edge] * smaller);
		[start[0] - left, start[1] - top, start[0] + extent[0] + right, start[1] + extent[1] + bottom]
	}

	/// Whether the letters of a text object that stands here are [`LARGE`]. They count by the whole pixels of its TextSize, held by a
	/// UITextSizeConstraint, times the UIScales over it; a TextScaled text's by the size at which it fits, which no constraint holds
	/// (client 0.751). In a SurfaceGui and on a screen none are, from 4 pixels to 100.
	pub(super) fn large_text(&self, document: &Document, object: &Instance) -> bool {
		if !self.billboard {
			return false;
		}
		if props::bool(object, "TextScaled", false) {
			return fitted_text(object, self.lengths).is_some_and(|size| size >= LARGE_FITTED);
		}
		// glyph_fit: a single explicit size covering the whole word selects its glyph page.
		// Mixed runs need separate pages. Leave those, scaled fonts and constraints alone.
		if props::bool(object, "RichText", false)
			&& self.scale == 1.0
			&& matches!(props::get(object, "FontFace"), Some(Variant::Font(font)) if !font.family.ends_with("/LegacyArial.json"))
			&& child(document, object, "UITextSizeConstraint").is_none()
			&& let Some(text) = props::string(object, "Text")
			&& let Some(rest) = text.strip_prefix(r#"<font size=""#)
			&& let Some((digits, body)) = rest.split_once(r#"">"#)
			&& let Some(word) = body.strip_suffix("</font>")
			&& !word.is_empty() && !word.contains('<')
			&& digits.bytes().all(|b| b.is_ascii_digit())
			&& let Ok(size @ 1..=100) = digits.parse::<u8>()
		{
			return f32::from(size) >= LARGE;
		}
		self.text_size(document, object) >= LARGE
	}

	/// The pixels a text object's letters stand tall by its TextSize, as [`Area::large_text`] says.
	fn text_size(&self, document: &Document, object: &Instance) -> f32 {
		let legacy = !matches!(props::get(object, "FontFace"), Some(Variant::Font(font)) if !font.family.ends_with("/LegacyArial.json"));
		let mut size = props::f32(object, "TextSize", 14.0);
		if let Some(limits) = child(document, object, "UITextSizeConstraint") {
			size = size.min(props::i32(limits, "MaxTextSize", 100) as f32).max(props::i32(limits, "MinTextSize", 1) as f32);
		}
		size.floor() * self.scale * if legacy { LEGACY } else { 1.0 }
	}

	/// The canvas of a ScreenGui in a view of `size` GUI pixels. What lies out of the canvas still draws, out of the view nothing (client
	/// 0.751: a frame, a text and a stroke at the right edge).
	pub(super) fn screen(size: [f32; 2], area: ScreenArea, pictures: &'a Pictures) -> Self {
		let bar = top_bar_inset(true);
		let (left, top, bottom) = match area {
			ScreenArea::Whole => (0.0, 0.0, size[1]),
			ScreenArea::BelowTopBar => (0.0, bar, size[1]),
			ScreenArea::TopBar => (top_bar_buttons_end(true), 0.0, bar),
		};
		let spans = [(left, size[0]), (top, bottom)].map(|(from, to)| (from, (to - from).max(0.0)));
		Self { managed: false, scroll: None, spans: spans.map(Some), lengths: spans.map(|(_, length)| Some(length)), hung: [None; 2], scale: 1.0, clip: size.map(|length| (0.0, length)), pictures, billboard: false }
	}

	/// Whether Roblox draws an object that stands here.
	pub(super) fn drawn(&self) -> bool {
		self.spans.iter().zip(self.clip).all(|(span, (from, to))| {
			from < to && span.is_none_or(|(start, length)| start < to - IN && start + length > from + IN)
		})
	}

	/// The area its children are placed in, from its own: narrowed by what it clips to unless it is `turned` (Roblox clips to no
	/// turned object), scrolled and padded.
	pub(super) fn within(&self, document: &Document, object: &Instance, turned: bool) -> Self {
		let mut area = *self;
		let scrolls = object.class == "ScrollingFrame";
		let clips = !turned && (object.class == "CanvasGroup" || props::bool(object, "ClipsDescendants", scrolls));
		let padding = child(document, object, "UIPadding");
		for (axis, sides) in [["PaddingLeft", "PaddingRight"], ["PaddingTop", "PaddingBottom"]].into_iter().enumerate() {
			let Some((mut start, mut length)) = area.spans[axis] else { continue };
			if let Some(scroll) = self.scroll {
				if axis == 0 && props::enum_value(object, "VerticalScrollBarPosition", 0) == 1 {
					start += scroll.reserved[axis];
				}
				length = (length - scroll.reserved[axis]).max(0.0);
			}
			if clips {
				area.clip[axis] = (area.clip[axis].0.max(start), area.clip[axis].1.min(start + length));
			}
			if scrolls {
				let canvas = props::udim2(object, "CanvasSize").unwrap_or([0.0, 0.0, 2.0, 0.0]);
				start -= props::vec2(object, "CanvasPosition", [0.0; 2])[axis];
				if let Some(scroll) = self.scroll {
					let Some(canvas) = scroll.canvas[axis] else {
						area.spans[axis] = None;
						area.lengths[axis] = None;
						continue;
					};
					length = length.max(canvas);
				} else {
					length = length.max(canvas[axis * 2] * length + canvas[axis * 2 + 1] * area.scale);
				}
			}
			if let Some(padding) = padding {
				let [before, after] = sides.map(|side| pixels(udim(padding, side), length, area.scale));
				(start, length) = (start + before, (length - before - after).max(0.0));
			}
			area.spans[axis] = Some((start, length));
			area.lengths[axis] = Some(length);
		}
		area
	}

	/// Where each GuiObject stands. Measurement never scrolls or clips its contents.
	#[cfg(test)]
	pub(super) fn place<'d>(&self, document: &'d Document, siblings: &[&Instance], objects: &[&'d Instance]) -> Vec<Self> {
		self.place_with(document, siblings, objects, &mut Measurements::default())
	}

	pub(super) fn place_with<'d>(&self, document: &'d Document, siblings: &[&Instance], objects: &[&'d Instance], sizes: &mut Measurements) -> Vec<Self> {
		let mut pass = Pass { document, sizes, pending: Vec::new() };
		loop {
			let (mut placed, _) = pass.arrange(self, siblings, objects, false);
			if !pass.pending.is_empty() {
				pass.measure(self.pictures);
				continue;
			}
			for (place, object) in placed.iter_mut().zip(objects) {
				if object.class == "ScrollingFrame" && props::enum_value(object, "AutomaticCanvasSize", 0) != 0 {
					place.scroll = Some(pass.scroll(self, object, place));
				}
			}
			if pass.pending.is_empty() {
				return placed;
			}
			pass.measure(self.pictures);
		}
	}

	pub(super) fn rotation(&self, object: &Instance) -> f32 {
		if self.managed { 0.0 } else { props::f32(object, "Rotation", 0.0) }
	}

	pub(super) fn bars(&self) -> Option<u32> {
		self.scroll.map(|scroll| scroll.bars)
	}
}

type Lengths = [Option<f32>; 2];

#[derive(Clone, Copy, Debug)]
struct Scroll {
	canvas: Lengths,
	reserved: [f32; 2],
	bars: u32,
}

/// Intrinsic content depends on the available room (including a flexed width), never on the absolute origin.
/// Each traversal uses its own table. An unknown axis also serves as a break in a parent/child size cycle.
#[derive(Default)]
pub(super) struct Measurements(HashMap<(Ref, [Option<u32>; 2]), Lengths>);

#[derive(Clone, Copy)]
struct Request<'a> {
	object: &'a Instance,
	room: Lengths,
	scale: f32,
}

impl Request<'_> {
	fn key(self) -> (Ref, [Option<u32>; 2]) {
		(self.object.referent(), self.room.map(|length| length.map(f32::to_bits)))
	}
}

struct Pass<'a, 'm> {
	document: &'a Document,
	sizes: &'m mut Measurements,
	pending: Vec<Request<'a>>,
}

fn dimension(value: &[f32; 4], axis: usize, room: Option<f32>, scale: f32) -> Option<f32> {
	let share = value[2 * axis];
	Some((if share == 0.0 { 0.0 } else { share * room? }) + value[2 * axis + 1] * scale)
}

fn own_scale(document: &Document, object: &Instance) -> f32 {
	child(document, object, "UIScale").map_or(1.0, |s| props::f32(s, "Scale", 1.0))
}

fn limits(document: &Document, object: &Instance, scale: f32) -> [[f32; 2]; 2] {
	let constraint = child(document, object, "UISizeConstraint");
	[("MinSize", 0.0), ("MaxSize", f32::INFINITY)].map(|(name, default)| {
		constraint.map_or([default; 2], |c| props::vec2(c, name, [default; 2]).map(|length| length * scale))
	})
}

impl<'a> Pass<'a, '_> {
	fn content(&mut self, object: &'a Instance, room: Lengths, scale: f32) -> Lengths {
		let request = Request { object, room, scale };
		if let Some(&size) = self.sizes.0.get(&request.key()) {
			return size;
		}
		self.pending.push(request);
		[None; 2]
	}

	/// Postorder without recursion. Revisit a holder only after its missing children's sizes are known.
	fn measure(&mut self, pictures: &Pictures) {
		while let Some(&request) = self.pending.last() {
			let Request { object, room, scale } = request;
			let depth = self.pending.len();
			let children: Vec<_> = object.children().iter().filter_map(|&id| self.document.dom.get_by_ref(id)).collect();
			let objects: Vec<_> = children.iter().copied().filter(|o| props::is_a(o, "GuiObject") && props::bool(o, "Visible", true)).collect();
			let padding = child(self.document, object, "UIPadding");
			let pad = [["PaddingLeft", "PaddingRight"], ["PaddingTop", "PaddingBottom"]].map(|sides| {
				sides.map(|name| padding.map_or(UDim::new(0.0, 0), |p| udim(p, name)))
			});
			let edge = [0, 1].map(|i| {
				let [a, b] = pad[i];
				let share = a.scale + b.scale;
				Some((if share == 0.0 { 0.0 } else { share * room[i]? }) + (a.offset as f32 + b.offset as f32) * scale)
			});
			let lengths = [0, 1].map(|i| Some((room[i]? - edge[i]?).max(0.0)));
			let area = Area { lengths, spans: lengths.map(|v| v.map(|l| (0.0, l))), scale, ..Area::unknown(pictures) };
			let (_, extent) = self.arrange(&area, &children, &objects, true);
			if self.pending.len() == depth {
				self.sizes.0.insert(request.key(), [0, 1].map(|i| Some(edge[i]? + extent[i]?)));
				self.pending.pop();
			}
		}
	}

	fn scroll(&mut self, parent: &Area, object: &'a Instance, place: &Area) -> Scroll {
		let auto = props::enum_value(object, "AutomaticCanvasSize", 0);
		let direction = props::enum_value(object, "ScrollingDirection", 4);
		let set = props::udim2(object, "CanvasSize").unwrap_or([0.0, 0.0, 2.0, 0.0]);
		let floor = [0, 1].map(|i| dimension(&set, i, parent.lengths[i], place.scale));
		let room = [0, 1].map(|i| Some(place.lengths[i]?.max(floor[i]?)));
		let content = self.content(object, room, place.scale);
		let canvas = [0, 1].map(|i| if auto & AUTOMATIC[i] != 0 { Some(floor[i]?.max(content[i]?)) } else { floor[i] });
		let thickness = props::i32(object, "ScrollBarThickness", 12).max(0);
		let width = thickness.saturating_add(props::i32(object, "BorderSizePixel", 1).max(0)) as f32 * place.scale;
		let enabled = [0, 1].map(|i| direction == 4 || direction == AUTOMATIC[i]);
		let always = ["HorizontalScrollBarInset", "VerticalScrollBarInset"].map(|name| props::enum_value(object, name, 0) == 2);
		let mut bars = [false; 2];
		let mut reserved = [0.0; 2];
		// The first bar can leave too little room for the other axis.
		for _ in 0..2 {
			for i in 0..2 {
				bars[i] = enabled[i] && canvas[i].zip(place.lengths[i]).is_some_and(|(c, w)| c > w + IN || (reserved[i] > 0.0 && c >= w - reserved[i] - IN));
				if bars[i] || (enabled[i] && always[i]) {
					reserved[1 - i] = width;
				}
			}
		}
		Scroll { canvas, reserved, bars: bars.into_iter().filter(|&b| b).count() as u32 }
	}

	fn arrange<'p>(&mut self, parent: &Area<'p>, siblings: &[&Instance], objects: &[&'a Instance], measuring: bool) -> (Vec<Area<'p>>, Lengths) {
		let layout = siblings.iter().copied().find(|o| matches!(o.class.as_str(), "UIGridLayout" | "UIListLayout" | "UITableLayout" | "UIPageLayout"));
		let depth = self.pending.len();
		let sized = layout.is_some_and(|l| l.class != "UIListLayout");
		let mut placed: Vec<_> = objects.iter().map(|object| self.object(parent, object, sized, None)).collect();
		if self.pending.len() != depth {
			return (placed, [None; 2]);
		}
		let Some(layout) = layout else {
			let mut extent = [Some(0.0f32); 2];
			if measuring {
				for (object, area) in objects.iter().zip(&placed) {
					let position = props::udim2(object, "Position").unwrap_or_default();
					let anchor = props::vec2(object, "AnchorPoint", [0.0; 2]);
					extent = [0, 1].map(|i| Some(extent[i]?.max(dimension(&position, i, parent.lengths[i], parent.scale)? + area.lengths[i]? * (1.0 - anchor[i]))));
				}
			}
			return (placed, extent);
		};
		let mut shown: Vec<_> = (0..objects.len()).filter(|&i| props::bool(objects[i], "Visible", true)).collect();
		if props::enum_value(layout, "SortOrder", 0) == 0 {
			shown.sort_by(|&a, &b| objects[a].name.cmp(&objects[b].name));
		} else {
			shown.sort_by_key(|&i| props::i32(objects[i], "LayoutOrder", 0));
		}
		for &i in &shown {
			placed[i].managed = true;
			placed[i].spans = [None; 2];
			placed[i].hung = [None; 2];
		}
		let flow = Flow { parent, layout, objects, shown, placed: &mut placed };
		let extent = match layout.class.as_str() {
			"UIGridLayout" => flow.grid(self.document),
			"UIListLayout" => flow.list(self),
			_ => [None; 2],
		};
		(placed, extent)
	}

	fn object<'p>(&mut self, parent: &Area<'p>, object: &'a Instance, sized: bool, assigned: Option<(usize, f32)>) -> Area<'p> {
		let own = own_scale(self.document, object);
		let scale = parent.scale * own;
		let mut area = Area { scale, managed: false, scroll: None, spans: [None; 2], lengths: [None; 2], hung: [None; 2], ..*parent };
		if sized {
			return area;
		}
		let [size, position] = ["Size", "Position"].map(|name| props::udim2(object, name).unwrap_or_default());
		let anchor = props::vec2(object, "AnchorPoint", [0.0; 2]);
		let mut auto = props::enum_value(object, "AutomaticSize", 0);
		let room = parent.lengths;
		let base = [0, 1].map(|i| dimension(&size, i, room[i], parent.scale).map(|v| v * own));
		let [least, most] = limits(self.document, object, scale);
		let mut lengths = [0, 1].map(|i| base[i].map(|v| v.min(most[i]).max(least[i])));
		if let Some((axis, length)) = assigned {
			lengths[axis] = Some(length);
			auto &= !AUTOMATIC[axis];
		}
		if auto != 0 {
			let axes = AUTOMATIC.map(|bit| auto & bit != 0);
			let basis = [0, 1].map(|i| if axes[i] { None } else { lengths[i] });
			let content = if matches!(object.class.as_str(), "TextLabel" | "TextButton" | "TextBox") {
				[None; 2]
			} else {
				self.content(object, basis, scale)
			};
			lengths = [0, 1].map(|i| if axes[i] { Some(lengths[i]?.max(content[i]?).min(most[i]).max(least[i])) } else { lengths[i] });
		}
		if let Some(ratio) = child(self.document, object, "UIAspectRatioConstraint") {
			let within = if props::enum_value(ratio, "AspectType", 0) == 0 { lengths } else { room };
			let ratio = props::f32(ratio, "AspectRatio", 1.0).max(1e-6);
			lengths = match within {
				[Some(wide), Some(high)] => [Some(wide.min(high * ratio)), Some(high.min(wide / ratio))],
				_ => [None; 2],
			};
		}
		area.lengths = lengths;
		for i in 0..2 {
			if let Some((start, room)) = parent.spans[i] {
				let at = start + position[i * 2] * room + position[i * 2 + 1] * parent.scale;
				area.spans[i] = lengths[i].map(|length| (at - anchor[i] * length, length));
				if lengths[i].is_none() {
					area.hung[i] = Some((at, anchor[i], base[i].unwrap_or_default()));
				}
			}
		}
		area
	}
}

struct Flow<'a, 'b, 'p> {
	parent: &'b Area<'p>,
	layout: &'b Instance,
	objects: &'b [&'a Instance],
	shown: Vec<usize>,
	placed: &'b mut [Area<'p>],
}

fn alignment(layout: &Instance, axis: usize) -> f32 {
	match props::enum_value(layout, ["HorizontalAlignment", "VerticalAlignment"][axis], 1) {
		0 => 0.5,
		1 => 0.0,
		_ => 1.0,
	}
}

/// Leading space and extra space between neighbours (SpaceAround, SpaceBetween, SpaceEvenly).
fn spacing(mode: u32, count: usize, spare: f32, before: f32) -> (f32, f32) {
	let n = count as f32;
	if spare > 0.0 && count > 0 {
		match mode {
			2 => return (spare / n * 0.5, spare / n),
			3 if count > 1 => return (0.0, spare / (n - 1.0)),
			4 => return (spare / (n + 1.0), spare / (n + 1.0)),
			_ => {}
		}
	}
	(spare * before, 0.0)
}

impl<'a> Flow<'a, '_, '_> {
	fn grid(self, document: &Document) -> Lengths {
		if self.shown.is_empty() {
			return [Some(0.0); 2];
		}
		let along = props::enum_value(self.layout, "FillDirection", 0).min(1) as usize;
		let room = self.parent.lengths;
		let size = |name, default| {
			let value = props::udim2(self.layout, name).unwrap_or([0.0, default, 0.0, default]);
			[0, 1].map(|i| dimension(&value, i, room[i], self.parent.scale))
		};
		let cell = size("CellSize", 100.0);
		let gap = size("CellPadding", 5.0);
		let stride = [0, 1].map(|i| Some(cell[i]? + gap[i]?));
		let cap = props::i32(self.layout, "FillDirectionMaxCells", 0).max(0) as usize;
		let n = self.shown.len();
		let mut per = room[along].zip(stride[along]).zip(gap[along]).map_or(n, |((room, step), gap)| {
			(((room + gap) / step.max(1e-9) + 1e-5).floor() as usize).clamp(1, n)
		});
		if cap > 0 {
			per = per.min(cap);
		}
		let count = [0, 1].map(|i| if i == along { per } else { n.div_ceil(per) });
		let extent = [0, 1].map(|i| Some(count[i] as f32 * stride[i]? - gap[i]?));
		let corner = props::enum_value(self.layout, "StartCorner", 0);
		for (order, &index) in self.shown.iter().enumerate() {
			let area = &mut self.placed[index];
			let [least, most] = limits(document, self.objects[index], area.scale);
			let own = own_scale(document, self.objects[index]);
			area.lengths = [0, 1].map(|i| Some((cell[i]? * own).min(most[i]).max(least[i])));
			area.spans = [0, 1].map(|i| {
				let (start, width) = self.parent.spans[i]?;
				let pos = if i == along { order % per } else { order / per };
				let pos = if corner & (1 << i) != 0 { count[i] - 1 - pos } else { pos };
				let length = area.lengths[i]?;
				Some((start + (width - extent[i]?) * alignment(self.layout, i) + pos as f32 * stride[i]? + (cell[i]? - length) * 0.5, length))
			});
		}
		extent
	}

	/// Grow or shrink one line before measuring its thickness. A wrapping child can change height here.
	fn flex_line(&mut self, pass: &mut Pass<'a, '_>, line: std::ops::Range<usize>, along: usize, fill: bool, spare: f32) {
		let items = &self.shown[line];
		let mut shares = Vec::new();
		// UIFlexMode: None 0, Grow 1, Shrink 2, Fill 3, Custom 4. Shrink is weighted by the original length.
		for &i in items {
			let item = child(pass.document, self.objects[i], "UIFlexItem");
			let mode = item.map_or(if fill { 3 } else { 0 }, |f| props::enum_value(f, "FlexMode", 0));
			let weight = match mode {
				1 if spare > 0.0 => 1.0,
				2 if spare < 0.0 => 1.0,
				3 => 1.0,
				4 => item.map_or(0.0, |f| props::f32(f, if spare > 0.0 { "GrowRatio" } else { "ShrinkRatio" }, 0.0)),
				_ => 0.0,
			};
			if weight > 0.0 {
				let base = self.placed[i].lengths[along].unwrap();
				let [min, max] = limits(pass.document, self.objects[i], self.placed[i].scale);
				shares.push(Share { i, base, weight: if spare > 0.0 { weight } else { weight * base }, limit: if spare > 0.0 { max[along] } else { min[along].max(0.0) } });
			}
		}
		distribute(&mut shares, spare, self.placed, along);
		for share in shares {
			let i = share.i;
			let object = self.objects[i];
			let assigned = self.placed[i].lengths[along].unwrap();
			let across = 1 - along;
			if assigned != share.base && props::enum_value(object, "AutomaticSize", 0) & AUTOMATIC[across] != 0 {
				let measured = pass.object(self.parent, object, false, Some((along, assigned)));
				self.placed[i].lengths[across] = measured.lengths[across];
			}
		}
	}

	fn list(mut self, pass: &mut Pass<'a, '_>) -> Lengths {
		let along = props::enum_value(self.layout, "FillDirection", 1).min(1) as usize;
		let across = 1 - along;
		let room = self.parent.lengths;
		let wrap = props::bool(self.layout, "Wraps", false);
		let flex = ["HorizontalFlex", "VerticalFlex"].map(|name| props::enum_value(self.layout, name, 0));
		let padding = udim(self.layout, "Padding");
		let gaps = room.map(|length| pixels(padding, length.unwrap_or_default(), self.parent.scale));
		let gap = gaps[along];
		if wrap && self.shown.iter().any(|&i| self.placed[i].lengths[along].is_none()) {
			return [None; 2];
		}
		let mut lines = Vec::new();
		let mut first = 0;
		let mut used = Some(0.0);
		for (order, &i) in self.shown.iter().enumerate() {
			let length = self.placed[i].lengths[along];
			if wrap && order > first && used.zip(length).zip(room[along]).is_some_and(|((sum, length), room)| sum + gap + length > room + IN) {
				lines.push(first..order);
				first = order;
				used = Some(0.0);
			}
			used = used.zip(length).map(|(sum, l)| sum + l + if order == first { 0.0 } else { gap });
		}
		if self.shown.is_empty() {
			return [Some(0.0); 2];
		}
		lines.push(first..self.shown.len());
		let mut longest = Some(0.0f32);
		let mut heights = Vec::new();
		let line_alignment = props::enum_value(self.layout, "ItemLineAlignment", 0);
		for line in &lines {
			let total = |flow: &Self| {
				let items = &flow.shown[line.clone()];
				items.iter().map(|&i| flow.placed[i].lengths[along]).sum::<Option<f32>>().map(|v| v + gap * (items.len() - 1) as f32)
			};
			let mut whole = total(&self);
			if let Some((room, length)) = room[along].zip(whole) {
				let spare = room - length;
				if spare != 0.0 {
					self.flex_line(pass, line.clone(), along, flex[along] == 1, spare);
					whole = total(&self);
				}
			}
			let items = &self.shown[line.clone()];
			longest = longest.zip(whole).map(|(a, b)| a.max(b));
			if let Some(((start, width), total)) = self.parent.spans[along].zip(whole) {
				let (lead, extra) = spacing(flex[along], items.len(), width - total, alignment(self.layout, along));
				let mut at = start + lead;
				for &i in items {
					let length = self.placed[i].lengths[along].unwrap();
					self.placed[i].spans[along] = Some((at, length));
					at += length + gap + extra;
				}
			}
			heights.push(items.iter().try_fold(0.0f32, |h, &i| Some(h.max(self.placed[i].lengths[across]?))));
		}
		let height = heights.iter().copied().sum::<Option<f32>>().map(|h| h + gaps[across] * (lines.len() - 1) as f32);
		let mut extent = [None; 2];
		extent[along] = longest;
		extent[across] = height;
		let Some((start, room)) = self.parent.spans[across] else { return extent };
		let before = alignment(self.layout, across);
		let spare = room - height.unwrap_or(room);
		let (lead, extra) = spacing(flex[across], lines.len(), spare, before);
		let stretch = if flex[across] == 1 { spare / lines.len() as f32 } else { 0.0 };
		let mut at = if wrap { start + lead } else { start };
		for (line, height) in lines.into_iter().zip(heights) {
			let height = if wrap {
				let Some(h) = height else { break };
				h + stretch
			} else {
				room
			};
			for &i in &self.shown[line] {
				let area = &mut self.placed[i];
				let own = child(pass.document, self.objects[i], "UIFlexItem").map_or(0, |f| props::enum_value(f, "ItemLineAlignment", 0));
				let mode = if own != 0 { own } else { line_alignment };
				let align = match mode { 1 => 0.0, 2 => 0.5, 3 => 1.0, _ => before };
				if mode == 4 || (mode == 0 && flex[across] == 1) {
					let [min, max] = limits(pass.document, self.objects[i], area.scale);
					area.lengths[across] = Some(height.min(max[across]).max(min[across]));
				}
				area.spans[across] = area.lengths[across].map(|length| (at + (height - length) * align, length));
			}
			at += height + gaps[across] + extra;
		}
		extent
	}
}

struct Share {
	i: usize,
	base: f32,
	weight: f32,
	limit: f32,
}

/// Freeze only the items that hit a limit. The others divide what's left in the original proportions.
fn distribute(shares: &mut [Share], spare: f32, placed: &mut [Area], axis: usize) {
	let mut remaining = spare;
	loop {
		let weight = shares.iter().map(|s| s.weight).sum::<f32>();
		if weight <= 0.0 {
			break;
		}
		let unit = remaining / weight;
		let mut stopped = false;
		for share in shares.iter_mut().filter(|s| s.weight > 0.0) {
			let target = share.base + unit * share.weight;
			let length = if spare > 0.0 { target.min(share.limit) } else { target.max(share.limit) };
			placed[share.i].lengths[axis] = Some(length);
			if length != target {
				remaining -= length - share.base;
				share.weight = 0.0;
				stopped = true;
			}
		}
		if !stopped {
			break;
		}
	}
}

/// The pixels at which a TextScaled text fits an object of these `lengths`, at most 100: the lines its words make are together no
/// taller than [`FILLED`] of the object and none is wider, each letter [`LETTER`] of its height. None where the object's height is not
/// known.
fn fitted_text(object: &Instance, lengths: [Option<f32>; 2]) -> Option<f32> {
	let height = lengths[1]? * FILLED;
	let width = lengths[0].unwrap_or(f32::INFINITY) * FILLED;
	let text = plain_text(object);
	let fits = |size: f32| {
		let across = width / (size * LETTER);
		let mut lines = 0;
		for line in text.split('\n') {
			lines += 1;
			let mut filled = 0.0;
			for word in line.split_whitespace() {
				let long = word.chars().count() as f32;
				if long > across {
					return false;
				}
				filled += long + if filled > 0.0 { 1.0 } else { 0.0 };
				if filled > across {
					lines += 1;
					filled = long;
				}
			}
		}
		lines as f32 * size <= height
	};
	(1..=100).rev().map(|size| size as f32).find(|&size| fits(size))
}

/// A text object's Text, without RichText's tags.
fn plain_text(object: &Instance) -> String {
	let mut text = props::string(object, "Text").unwrap_or_default();
	if props::bool(object, "RichText", false) {
		let mut tag = false;
		text.retain(|letter| {
			tag = letter == '<' || (tag && letter != '>');
			!tag && letter != '>'
		});
	}
	text
}

/// The first child of `object` of a class.
fn child<'a>(document: &'a Document, object: &Instance, class: &str) -> Option<&'a Instance> {
	object.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).find(|child| child.class.as_str() == class)
}

fn udim(instance: &Instance, name: &str) -> UDim {
	match props::get(instance, name) {
		Some(Variant::UDim(value)) => *value,
		_ => UDim::new(0.0, 0),
	}
}

/// What a UDim comes to in `room` pixels under a UIScale.
fn pixels(length: UDim, room: f32, scale: f32) -> f32 {
	length.scale * room + length.offset as f32 * scale
}

#[cfg(test)]
mod tests {
	use super::*;
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Enum, UDim2, Vector2};

	fn offset(x: i32, y: i32) -> UDim2 {
		UDim2::new(UDim::new(0.0, x), UDim::new(0.0, y))
	}

	fn frame(name: &str, at: (i32, i32), size: (i32, i32)) -> InstanceBuilder {
		InstanceBuilder::new("Frame").with_name(name).with_property("Position", offset(at.0, at.1)).with_property("Size", offset(size.0, size.1))
	}

	#[test]
	fn only_the_part_on_screen_costs_pixels() {
		let pictures = Pictures::default();
		let mut place = Area::canvas([80.0, 40.0], &pictures);
		let reach = place.reach(0.0);
		assert_eq!(place.covered(reach), 3_200.0);
		place.clip = [(20.0, 60.0), (12.0, 32.0)];
		assert_eq!(place.covered(reach), 800.0);
		place.clip[0] = (120.0, 140.0);
		assert_eq!(place.covered(reach), 0.0);
		assert_eq!(Area::unknown(&pictures).covered(reach), 0.0);
	}

	/// The names of the objects of a 200 x 50 canvas that draw, in the tree's order.
	fn drawn(objects: Vec<InstanceBuilder>) -> Vec<String> {
		fn walk(document: &Document, parent: &Instance, area: &Area, drawn: &mut Vec<String>) {
			let children: Vec<&Instance> = parent.children().iter().filter_map(|&child| document.dom.get_by_ref(child)).collect();
			let objects: Vec<&Instance> = children.iter().copied().filter(|child| props::is_a(child, "GuiObject")).collect();
			for (object, place) in objects.iter().zip(area.place(document, &children, &objects)) {
				if place.drawn() {
					drawn.push(object.name.clone());
				}
				walk(document, object, &place.within(document, object, props::f32(object, "Rotation", 0.0) != 0.0), drawn);
			}
		}
		let document = Document::new(rbx_dom_weak::WeakDom::new(InstanceBuilder::new("BillboardGui").with_children(objects)));
		let mut names = Vec::new();
		walk(&document, document.dom.root(), &Area::canvas([200.0, 50.0], &Pictures::default()), &mut names);
		names
	}

	/// The places of a 40 x 20 frame at which client 0.751 drew it, on a BillboardGui and on a SurfaceGui, with their ClipsDescendants
	/// on and off.
	#[test]
	fn what_stands_out_of_its_canvas_does_not_draw() {
		for ((x, y), shows) in [
			((80, 15), true),
			((-39, 15), true),
			((-40, 15), false),
			((-100, 15), false),
			((80, -19), true),
			((80, -20), false),
			((199, 15), true),
			((200, 15), false),
			((80, 49), true),
			((80, 50), false),
			((-300, -300), false),
		] {
			assert_eq!(drawn(vec![frame("a", (x, y), (40, 20))]).len() == 1, shows, "at {x}, {y}");
		}
		// turned, it goes by where it stood: a bar above the canvas stays out though its end comes in
		assert!(drawn(vec![frame("a", (50, -20), (100, 10)).with_property("Rotation", 90.0f32)]).is_empty());
	}

	/// A ScreenGui below the top bar: what is over its canvas draws, what is out of the view does not.
	#[test]
	fn a_screens_objects_draw_to_the_edge_of_the_view() {
		let document = Document::new(rbx_dom_weak::WeakDom::new(InstanceBuilder::new("ScreenGui").with_children([
			frame("over the canvas", (0, -58), (40, 20)),
			frame("over the view", (0, -78), (40, 20)),
			frame("at the bottom", (0, 661), (40, 20)),
			frame("under the view", (0, 662), (40, 20)),
			frame("beside it", (1280, 0), (40, 20)),
		])));
		let objects: Vec<&Instance> = document.dom.root().children().iter().filter_map(|&child| document.dom.get_by_ref(child)).collect();
		let pictures = Pictures::default();
		let places = Area::screen([1280.0, 720.0], ScreenArea::BelowTopBar, &pictures).place(&document, &objects, &objects);
		assert_eq!(places.iter().map(Area::drawn).collect::<Vec<_>>(), [true, false, true, false, false]);
	}

	/// In a frame out of the canvas and in one that clips (client 0.751).
	#[test]
	fn an_object_goes_by_its_own_place_and_by_what_clips_it() {
		let holder = |at, clips, inner| frame("holder", at, (60, 30)).with_property("ClipsDescendants", clips).with_child(frame("a", inner, (40, 20)));
		let shows = |at, clips, inner| drawn(vec![holder(at, clips, inner)]).contains(&"a".to_string());
		assert!(shows((0, -40), false, (0, 30)), "in the canvas from a holder out of it");
		assert!(!shows((0, -40), true, (0, 30)), "the holder clips it");
		assert!(shows((100, 10), false, (-50, 0)));
		assert!(!shows((100, 10), true, (-50, 0)));
		// The child spans the edge of both the holder and the canvas, but their intersection is empty.
		assert!(!shows((0, -30), true, (0, 20)));
		assert!(!shows((0, -35), true, (0, 25)));
		assert!(shows((0, -29), true, (0, 19)));
	}

	/// A row of icons over an enemy's bar, as games lay it out: a scaled bar, a scrolling row above it aligned to the right.
	#[test]
	fn scales_lists_and_padding_place_objects() {
		let icons = || {
			InstanceBuilder::new("ScrollingFrame")
				.with_name("icons")
				.with_property("Position", UDim2::new(UDim::new(0.0, -4), UDim::new(0.0, -5)))
				.with_property("Size", UDim2::new(UDim::new(1.0, 8), UDim::new(1.0, 14)))
				.with_property("CanvasSize", offset(0, 0))
				.with_children([
					InstanceBuilder::new("UIPadding").with_property("PaddingTop", UDim::new(0.0, 5)).with_property("PaddingRight", UDim::new(0.0, 4)),
					InstanceBuilder::new("UIListLayout").with_property("FillDirection", Enum::from_u32(0)).with_property("HorizontalAlignment", Enum::from_u32(2)),
					InstanceBuilder::new("Frame").with_name("icon").with_property("Size", offset(30, 25)).with_child(
						InstanceBuilder::new("Frame").with_name("count").with_property("AnchorPoint", Vector2::new(0.0, 1.0)).with_property("AutomaticSize", Enum::from_u32(1)).with_property("Position", UDim2::new(UDim::new(0.5, 0), UDim::new(1.0, 7))).with_property("Size", offset(0, 12)),
					),
				])
		};
		let bars = |row: i32| {
			let row = frame("row", (224, row), (184, 25)).with_property("AnchorPoint", Vector2::new(1.0, 1.0)).with_child(icons());
			frame("bars", (0, 0), (248, 26)).with_children([InstanceBuilder::new("UIScale").with_property("Scale", 0.8f32), row])
		};
		// 7 above the bar the row's frame reaches in, not its icon nor the count that ends on the canvas's edge
		assert_eq!(drawn(vec![bars(-7)]), ["bars", "icons"]);
		assert_eq!(drawn(vec![bars(0)]), ["bars", "icons", "count"]);
		assert_eq!(drawn(vec![bars(10)]), ["bars", "row", "icons", "icon", "count"]);
	}

	fn box_at(x: i32, y: i32, w: i32, h: i32) -> InstanceBuilder {
		frame("box", (x, y), (w, h)).with_property("BorderSizePixel", 0i32)
	}

	fn clear(w: i32, h: i32) -> InstanceBuilder {
		box_at(0, 0, w, h).with_property("BackgroundTransparency", 1.0f32)
	}

	fn row() -> InstanceBuilder {
		InstanceBuilder::new("UIListLayout").with_property("FillDirection", Enum::from_u32(0)).with_property("SortOrder", Enum::from_u32(2))
	}

	fn flex(mode: u32) -> InstanceBuilder {
		InstanceBuilder::new("UIFlexItem").with_property("FlexMode", Enum::from_u32(mode))
	}

	fn scroll(w: i32, h: i32, automatic: u32, thickness: i32) -> InstanceBuilder {
		InstanceBuilder::new("ScrollingFrame").with_property("Size", offset(w, h)).with_property("CanvasSize", offset(0, 0))
			.with_property("BackgroundTransparency", 1.0f32).with_property("BorderSizePixel", 0i32)
			.with_property("AutomaticCanvasSize", Enum::from_u32(automatic)).with_property("ScrollBarThickness", thickness)
	}

	/// Both the placed opaque boxes (in tree order) and the actual screen runs, including any scroll bars.
	fn check_screen(panel: InstanceBuilder, boxes: &[(Reach, bool)], counts: (usize, u32, f64)) {
		use super::super::{gui_children, ordered_quads, texture_runs};

		let document = Document::new(rbx_dom_weak::WeakDom::new(InstanceBuilder::new("ScreenGui").with_child(panel)));
		let pictures = Pictures::default();
		let screen = Area::screen([1280.0, 720.0], ScreenArea::Whole, &pictures);
		let mut stack = vec![(document.dom.root(), screen)];
		let mut found = Vec::new();
		while let Some((parent, area)) = stack.pop() {
			let (children, places) = gui_children(&document, parent, true, &area, &mut Measurements::default());
			for (object, place) in children.into_iter().filter(|o| props::is_a(o, "GuiObject")).zip(places) {
				if !props::bool(object, "Visible", true) { continue }
				if props::f32(object, "BackgroundTransparency", 0.0) < 1.0 {
					found.push((place.reach(0.0), place.drawn()));
				}
				stack.push((object, place.within(&document, object, false)));
			}
		}
		assert_eq!(found, boxes);
		let quads = ordered_quads(&document, document.dom.root_ref(), true, 0.0, &screen);
		let runs = texture_runs(true, quads.into_iter().map(|quad| (0, quad)));
		assert_eq!((runs.len(), runs.iter().map(|r| r.2.all * 2).sum::<u32>(), runs.iter().map(|r| r.2.pixels).sum::<f64>()), counts);
	}

	#[test]
	fn automatic_height_preserves_the_bottom_anchor_at_the_clip() {
		for edge in 0..=1 {
			let inner = clear(40, 16).with_property("Position", offset(0, 4));
			let item = box_at(0, 44, 40, 4).with_property("AutomaticSize", Enum::from_u32(2)).with_property("AnchorPoint", Vector2::new(0.0, 1.0)).with_child(inner);
			let panel = clear(56, 24 + edge).with_property("ClipsDescendants", true).with_child(item);
			// Studio 0.751 measured this box in both cases. At one pixel the manual box drew 1/2,
			// the automatic one 0/0. Keep geometric clipping until the submission rule is known.
			check_screen(panel, &[([0., 24., 40., 44.], edge == 1)], if edge == 0 { (0, 0, 0.) } else { (1, 2, 40.) });
		}
	}

	fn two_rows(grid: bool) {
		for edge in 0..=1 {
			let layout = if grid {
				InstanceBuilder::new("UIGridLayout").with_property("CellSize", offset(16, 20)).with_property("CellPadding", offset(4, 4))
			} else {
				row().with_property("Wraps", true).with_property("Padding", UDim::new(0.0, 4))
			};
			let cells = (0..6).map(|_| if grid { box_at(0, 0, 3, 3) } else { box_at(0, 0, 16, 20) });
			let panel = clear(56, 24 + edge).with_property("ClipsDescendants", true).with_child(clear(56, 48).with_child(layout).with_children(cells));
			let boxes: Vec<_> = (0..6).map(|i| {
				let (x, y) = ((i % 3 * 20) as f32, (i / 3 * 24) as f32);
				([x, y, x + 16., y + 20.], i < 3 || edge == 1)
			}).collect();
			check_screen(panel, &boxes, if edge == 0 { (1, 6, 960.) } else { (1, 12, 1008.) });
		}
	}

	#[test]
	fn grid_cells_cross_the_clip_together() {
		two_rows(true);
	}

	#[test]
	fn wrapped_rows_cross_the_clip_together() {
		two_rows(false);
	}

	#[test]
	fn fill_stops_one_gap_before_the_fixed_item() {
		for edge in 0..=1 {
			let host = clear(100, 20).with_children([row().with_property("Padding", UDim::new(0.0, 4)), box_at(0, 0, 0, 20).with_child(flex(3)), box_at(0, 0, 20, 20)]);
			let panel = clear(80 + edge, 20).with_property("ClipsDescendants", true).with_child(host);
			check_screen(panel, &[([0., 0., 76., 20.], true), ([80., 0., 100., 20.], edge == 1)], if edge == 0 { (1, 2, 1520.) } else { (1, 4, 1540.) });
		}
	}

	fn canvas_edges(x: bool, thickness: i32) {
		for overflow in [false, true] {
			let mut host = if x { scroll(60, 100, 1, thickness) } else { scroll(100, 60, 2, thickness) }
				.with_property("ScrollingDirection", Enum::from_u32(if x { 1 } else { 2 }));
			host = host.with_child(if x { box_at(0, 0, 60, 32) } else { box_at(0, 0, 32, 60) });
			let mut boxes = vec![(if x { [0., 0., 60., 32.] } else { [0., 0., 32., 60.] }, true)];
			if overflow {
				host = host.with_child(if x { box_at(60, 0, 40, 32) } else { box_at(0, 60, 32, 40) });
				boxes.push((if x { [60., 0., 100., 32.] } else { [0., 60., 32., 100.] }, false));
			}
			check_screen(clear(160, 160).with_child(host), &boxes, if overflow && thickness > 0 { (4, 8, 1920.) } else { (1, 2, 1920.) });
		}
	}

	#[test]
	fn an_offset_canvas_outgrows_a_scaled_window() {
		let size = UDim2::new(UDim::new(0.5, 0), UDim::new(0.5, 0));
		for (height, draws) in [(59, 0), (60, 0), (61, 3)] {
			let host = scroll(0, 0, 0, 8).with_property("Size", size).with_property("CanvasSize", offset(0, height))
				.with_property("ScrollingDirection", Enum::from_u32(2));
			check_screen(clear(200, 120).with_child(host), &[], (draws, 2 * draws as u32, 0.0));
		}
	}

	#[test]
	fn automatic_canvas_down() {
		canvas_edges(false, 8);
	}

	#[test]
	fn automatic_canvas_across() {
		canvas_edges(true, 8);
	}

	#[test]
	fn automatic_canvas_without_a_bar() {
		canvas_edges(false, 0);
	}

	#[test]
	fn grid_column_order_corner_and_hidden_cells() {
		// Two cells and one gap take 22 pixels. The bottom corner reverses rows within that centered block.
		for (height, top) in [(36, 7.0), (40, 9.0)] {
			let grid = InstanceBuilder::new("UIGridLayout").with_property("CellSize", offset(10, 10)).with_property("CellPadding", offset(2, 2))
				.with_property("FillDirection", Enum::from_u32(1)).with_property("FillDirectionMaxCells", 2i32).with_property("StartCorner", Enum::from_u32(3))
				.with_property("SortOrder", Enum::from_u32(2)).with_property("HorizontalAlignment", Enum::from_u32(2)).with_property("VerticalAlignment", Enum::from_u32(0));
			let host = clear(40, height).with_child(grid).with_children((0..4).map(|i| box_at(0, 0, 3, 3).with_property("LayoutOrder", 4i32 - i).with_property("Visible", i != 1)));
			check_screen(host, &[([18., top + 12., 28., top + 22.], true), ([30., top, 40., top + 10.], true), ([30., top + 12., 40., top + 22.], true)], (1, 6, 300.));
		}
	}

	#[test]
	fn constrained_fill_and_shrink_redistribute_the_remainder() {
		for (width, mode, bound) in [(0, 3, "MaxSize"), (80, 2, "MinSize")] {
			let limit = if mode == 3 { 30. } else { 70. };
			let first = box_at(0, 0, width, 10).with_child(flex(mode).with_property("ItemLineAlignment", Enum::from_u32(3)))
				.with_child(InstanceBuilder::new("UISizeConstraint").with_property(bound, Vector2::new(limit, 10.)));
			let host = clear(100, 20).with_children([row(), first, box_at(0, 0, width, 20).with_child(flex(mode))]);
			check_screen(host, &[([0., 10., limit, 20.], true), ([limit, 0., 100., 20.], true)], (1, 4, 2000. - f64::from(limit) * 10.));
		}
	}

	#[test]
	fn nested_automatic_sizes_include_scaled_padding_and_minima() {
		let pad = InstanceBuilder::new("UIPadding").with_property("PaddingLeft", UDim::new(0., 2)).with_property("PaddingBottom", UDim::new(0., 3));
		let inner = clear(0, 0).with_property("AutomaticSize", Enum::from_u32(3)).with_child(clear(10, 12).with_property("Position", offset(4, 5)));
		let outer = box_at(0, 0, 20, 0).with_property("AutomaticSize", Enum::from_u32(3)).with_children([pad, inner, InstanceBuilder::new("UIScale").with_property("Scale", 2f32)]);
		check_screen(outer, &[([0., 0., 40., 40.], true)], (1, 2, 1600.));
	}

	#[test]
	fn coupled_bars_reserve_room_even_when_clear_and_scroll_once() {
		let host = scroll(100, 60, 3, 8).with_property("ScrollBarImageTransparency", 1f32).with_property("CanvasPosition", Vector2::new(0., 1.))
			.with_children([clear(95, 61), box_at(0, 52, 4, 10), box_at(92, 0, 4, 10)]);
		check_screen(host, &[([0., 51., 4., 61.], true), ([92., -1., 96., 9.], false)], (1, 2, 4.));
	}

	#[test]
	fn automatic_canvas_padding_and_explicit_floor_survive_empty_clips() {
		let host = || scroll(100, 60, 2, 8).with_property("ScrollingDirection", Enum::from_u32(2)).with_child(clear(20, 60));
		check_screen(host().with_child(InstanceBuilder::new("UIPadding").with_property("PaddingBottom", UDim::new(0., 1))), &[], (3, 6, 0.));
		check_screen(host().with_property("CanvasSize", offset(0, 80)), &[], (3, 6, 0.));
		check_screen(clear(20, 0).with_property("ClipsDescendants", true).with_child(host().with_child(box_at(0, 0, 20, 90))), &[([0., 0., 20., 90.], false)], (0, 0, 0.));
	}

	#[test]
	fn an_unknown_height_does_not_erase_a_measured_width() {
		let text = InstanceBuilder::new("TextLabel").with_property("Text", "wrap me").with_property("TextWrapped", true)
			.with_property("Size", offset(40, 4)).with_property("AutomaticSize", Enum::from_u32(2));
		let cycle = clear(40, 0).with_property("Size", UDim2::new(UDim::new(0., 40), UDim::new(1., 0)));
		for inner in [text, cycle] {
			let host = clear(0, 0).with_property("AutomaticSize", Enum::from_u32(3)).with_child(inner);
			let document = Document::new(rbx_dom_weak::WeakDom::new(host));
			let pictures = Pictures::default();
			let area = Area::canvas([100., 100.], &pictures);
			assert_eq!(area.place(&document, &[], &[document.dom.root()])[0].lengths(), [Some(40.), None]);
		}
	}

	#[test]
	fn fill_remeasures_a_wrapping_child_in_its_final_width() {
		let item = box_at(0, 0, 0, 0).with_property("AutomaticSize", Enum::from_u32(2)).with_children([
			flex(3), row().with_property("Wraps", true), clear(20, 10), clear(20, 10), clear(20, 10),
		]);
		check_screen(clear(60, 40).with_children([row(), item, clear(20, 10)]), &[([0., 0., 40., 20.], true)], (1, 2, 800.));
	}

	#[test]
	fn layout_owns_rotation_and_order_independently_of_paint() {
		let first = box_at(0, 0, 20, 10).with_property("Rotation", 90f32).with_property("ZIndex", 2i32);
		let host = clear(10, 10).with_property("ClipsDescendants", true).with_children([row(), first, box_at(0, 0, 8, 8)]);
		check_screen(host, &[([0., 0., 20., 10.], true), ([20., 0., 28., 8.], false)], (1, 2, 100.));
	}

	#[test]
	fn custom_weights_and_cross_fill_use_the_final_line() {
		let item = |weight: f32| box_at(0, 0, 10, 0).with_child(flex(4).with_property("GrowRatio", weight));
		let host = clear(100, 20).with_children([row().with_property("VerticalFlex", Enum::from_u32(1)), item(1.0f32), item(3.0f32)]);
		check_screen(host, &[([0., 0., 30., 20.], true), ([30., 0., 100., 20.], true)], (1, 4, 2000.));
	}

	#[test]
	fn a_left_bar_moves_the_window_even_when_scrolling_is_disabled() {
		let host = scroll(100, 60, 2, 8).with_property("ScrollingDirection", Enum::from_u32(2))
			.with_property("VerticalScrollBarPosition", Enum::from_u32(1)).with_property("ScrollingEnabled", false)
			.with_children([clear(20, 61), box_at(0, 0, 5, 5)]);
		check_screen(host, &[([8., 0., 13., 5.], true)], (1, 2, 25.));
	}

	#[test]
	fn an_automatic_grid_uses_padding_and_ignores_hidden_cells() {
		let grid = InstanceBuilder::new("UIGridLayout").with_property("CellSize", offset(16, 20)).with_property("CellPadding", offset(4, 4));
		let pad = InstanceBuilder::new("UIPadding").with_property("PaddingLeft", UDim::new(0., 4)).with_property("PaddingTop", UDim::new(0., 1));
		let host = box_at(0, 0, 60, 2).with_property("AutomaticSize", Enum::from_u32(2))
			.with_children([pad, grid]).with_children((0..7).map(|i| clear(0, 0).with_property("Visible", i != 3)));
		check_screen(host, &[([0., 0., 60., 45.], true)], (1, 2, 2700.));
	}
}
