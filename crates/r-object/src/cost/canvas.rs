//! Which objects of a GUI in the world Roblox draws, by where they stand on its canvas: one wholly out of it, or of what an
//! ancestor of it clips to, is left out, whatever the GUI's own ClipsDescendants says, and one a pixel in draws whole (client
//! 0.751: a frame, an image and a text at nineteen places of a BillboardGui and of a SurfaceGui). An object goes by its place before
//! it is turned. Only what the objects' own properties and the simplest layouts say is worked out here: an object whose place
//! something else decides counts as in. A ScreenGui's objects go by the whole view ([`Area::screen`]).

use rbx_dom_weak::Instance;
use rbx_dom_weak::types::{UDim, Variant};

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
		Self { spans: size.map(|length| Some((0.0, length))), lengths: size.map(Some), hung: [None; 2], scale: 1.0, clip: size.map(|length| (0.0, length)), pictures, billboard: false }
	}

	/// A canvas of which nothing is known: everything draws.
	pub(super) fn unknown(pictures: &'a Pictures) -> Self {
		Self { spans: [None; 2], lengths: [None; 2], hung: [None; 2], scale: 1.0, clip: [(f32::NEG_INFINITY, f32::INFINITY); 2], pictures, billboard: false }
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
		Self { spans: spans.map(Some), lengths: spans.map(|(_, length)| Some(length)), hung: [None; 2], scale: 1.0, clip: size.map(|length| (0.0, length)), pictures, billboard: false }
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
			if clips {
				area.clip[axis] = (area.clip[axis].0.max(start), area.clip[axis].1.min(start + length));
			}
			if scrolls {
				let canvas = props::udim2(object, "CanvasSize").unwrap_or([0.0, 0.0, 2.0, 0.0]);
				start -= props::vec2(object, "CanvasPosition", [0.0; 2])[axis];
				length = length.max(canvas[axis * 2] * length + canvas[axis * 2 + 1] * area.scale);
			}
			if let Some(padding) = padding {
				let [before, after] = sides.map(|side| pixels(udim(padding, side), length, area.scale));
				(start, length) = (start + before, (length - before - after).max(0.0));
			}
			area.spans[axis] = Some((start, length));
		}
		area
	}

	/// Where each of `objects`, the GuiObjects of one parent, stands in this area of it, by the layout beside them if there is one.
	pub(super) fn place(&self, document: &Document, siblings: &[&Instance], objects: &[&Instance]) -> Vec<Self> {
		let layout = |class: &str| siblings.iter().copied().find(|sibling| sibling.class.as_str() == class);
		if ["UIGridLayout", "UITableLayout", "UIPageLayout"].into_iter().any(|class| layout(class).is_some()) {
			return objects.iter().map(|_| Self { spans: [None; 2], lengths: [None; 2], hung: [None; 2], ..*self }).collect();
		}
		let mut placed: Vec<Self> = objects.iter().map(|object| self.object(document, object)).collect();
		if let Some(list) = layout("UIListLayout") {
			self.list(document, list, objects, &mut placed);
		}
		placed
	}

	/// Where an object stands by its own Size, Position and AnchorPoint, and by the UIScale and the constraints in it.
	fn object(&self, document: &Document, object: &Instance) -> Self {
		let own = child(document, object, "UIScale").map_or(1.0, |scale| props::f32(scale, "Scale", 1.0));
		let [size, position] = ["Size", "Position"].map(|name| props::udim2(object, name).unwrap_or_default());
		let anchor = props::vec2(object, "AnchorPoint", [0.0; 2]);
		let automatic = props::enum_value(object, "AutomaticSize", 0);
		let room = self.spans.map(|span| span.map(|(_, length)| length));
		let mut lengths = [0, 1].map(|axis| {
			let share = if size[axis * 2] == 0.0 { 0.0 } else { size[axis * 2] * room[axis]? };
			let length = (share + size[axis * 2 + 1] * self.scale) * own;
			(automatic & AUTOMATIC[axis] == 0).then_some(length)
		});
		if let Some(limits) = child(document, object, "UISizeConstraint") {
			let [least, most] = [("MinSize", 0.0), ("MaxSize", f32::INFINITY)].map(|(name, fallback)| props::vec2(limits, name, [fallback; 2]).map(|limit| limit * self.scale * own));
			lengths = [0, 1].map(|axis| lengths[axis].map(|length: f32| length.min(most[axis]).max(least[axis])));
		}
		if let Some(ratio) = child(document, object, "UIAspectRatioConstraint") {
			// Enum.AspectType: FitWithinMaxSize 0, ScaleWithParentSize 1
			let within = if props::enum_value(ratio, "AspectType", 0) == 0 { lengths } else { room };
			let ratio = props::f32(ratio, "AspectRatio", 1.0).max(1e-6);
			lengths = match within {
				[Some(wide), Some(high)] => [Some(wide.min(high * ratio)), Some(high.min(wide / ratio))],
				_ => [None; 2],
			};
		}
		let spans = [0, 1].map(|axis| {
			let ((start, room), length) = (self.spans[axis]?, lengths[axis]?);
			Some((start + position[axis * 2] * room + position[axis * 2 + 1] * self.scale - anchor[axis] * length, length))
		});
		let hung = [0, 1].map(|axis| {
			let (start, room) = self.spans[axis].filter(|_| lengths[axis].is_none())?;
			Some((start + position[axis * 2] * room + position[axis * 2 + 1] * self.scale, anchor[axis], (size[axis * 2] * room + size[axis * 2 + 1] * self.scale) * own))
		});
		Self { spans, lengths, hung, scale: self.scale * own, ..*self }
	}

	/// Moves the objects of a UIListLayout to their places in its row or column.
	fn list(&self, document: &Document, list: &Instance, objects: &[&Instance], placed: &mut [Self]) {
		// Enum.FillDirection: Horizontal 0, Vertical 1
		let along = (props::enum_value(list, "FillDirection", 1) as usize).min(1);
		let across = 1 - along;
		let mut shown: Vec<usize> = (0..objects.len()).filter(|&index| props::bool(objects[index], "Visible", true)).collect();
		// Enum.SortOrder: Name 0, LayoutOrder 2
		match props::enum_value(list, "SortOrder", 0) {
			0 => shown.sort_by(|&a, &b| objects[a].name.cmp(&objects[b].name)),
			_ => shown.sort_by_key(|&index| props::i32(objects[index], "LayoutOrder", 0)),
		}
		let stretched = props::bool(list, "Wraps", false)
			|| ["HorizontalFlex", "VerticalFlex"].into_iter().any(|name| props::enum_value(list, name, 0) != 0)
			|| shown.iter().any(|&index| child(document, objects[index], "UIFlexItem").is_some());
		// how much of the room left over stands before them (Center 0, Left or Top 1, Right or Bottom 2)
		let before = ["HorizontalAlignment", "VerticalAlignment"].map(|name| match props::enum_value(list, name, 1) {
			0 => 0.5,
			1 => 0.0,
			_ => 1.0,
		});
		let lengths: Option<Vec<f32>> = shown.iter().map(|&index| placed[index].spans[along].map(|(_, length)| length)).collect();
		let row: Option<Vec<(f32, f32)>> = self.spans[along].zip(lengths).filter(|_| !stretched).map(|((start, room), lengths)| {
			let gap = pixels(udim(list, "Padding"), room, self.scale);
			let whole = lengths.iter().sum::<f32>() + gap * lengths.len().saturating_sub(1) as f32;
			let mut at = start + (room - whole) * before[along];
			let place = |length: f32| {
				let start = at;
				at += length + gap;
				(start, length)
			};
			lengths.into_iter().map(place).collect()
		});
		for (order, &index) in shown.iter().enumerate() {
			if stretched {
				placed[index].lengths = [None; 2];
			}
			placed[index].hung = [None; 2];
			let spans = &mut placed[index].spans;
			spans[along] = row.as_ref().map(|row| row[order]);
			spans[across] = self.spans[across].zip(spans[across]).filter(|_| !stretched).map(|((start, room), (_, length))| (start + (room - length) * before[across], length));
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
}
