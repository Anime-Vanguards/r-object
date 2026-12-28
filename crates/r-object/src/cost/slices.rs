//! How many quads a GUI's sliced image draws (ScaleType Slice): one for each of its nine parts that has a size (client 0.751: a
//! picture of 128 x 128 sliced and scaled ten ways, on objects of four shapes). SliceCenter leaves a margin on each side,
//! SliceScale and the UIScales over the object scale it, and margins together longer than the object shrink to it, all four by one
//! factor, which leaves the middle none.

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Variant;

use super::canvas::Area;
use super::memory;
use crate::scene::load::Document;
use crate::scene::props;

/// `Enum.ScaleType.Slice`
const SLICE: u32 = 1;
/// The shortest part that draws, in GUI pixels: longer than what rounding leaves of a middle of none.
const LEAST: f32 = 0.01;
/// A client takes SliceCenter in the pixels of the image scaled down to this many on its longer side.
const LONGEST: f32 = 1024.0;

/// The pixels across and down of the pictures of sliced images, by content id: none for one that cannot be read.
#[derive(Debug, Default)]
pub(crate) struct Pictures(HashMap<String, Option<[f32; 2]>>);

impl Pictures {
	/// Reads the sizes of the pictures the sliced images of `document` need and that are not here yet.
	pub(crate) fn add(&mut self, document: &Document, assets: &r_object_assets::Assets) {
		let sliced = document.dom.descendants().filter(|object| matches!(object.class.as_str(), "ImageLabel" | "ImageButton") && sliced(object) && rect_size(object).is_none());
		let wanted: HashSet<String> = sliced.filter_map(image).filter(|image| !self.0.contains_key(image)).collect();
		let read = |image: String| {
			let size = memory::picture_size(&image, assets);
			(image, size)
		};
		self.0.extend(wanted.into_par_iter().map(read).collect::<Vec<_>>());
	}

	fn size(&self, image: &str) -> Option<[f32; 2]> {
		let size = self.0.get(image).copied().flatten()?;
		let scale = (LONGEST / size[0].max(size[1])).min(1.0);
		Some(size.map(|length| length * scale))
	}
}

/// The picture a GUI object shows.
pub(super) fn image(object: &Instance) -> Option<String> {
	props::content(object, &["ImageContent", "Image"])
}

pub(super) fn sliced(object: &Instance) -> bool {
	props::enum_value(object, "ScaleType", 0) == SLICE
}

/// The piece of its picture an object shows, where it is not the whole.
fn rect_size(object: &Instance) -> Option<[f32; 2]> {
	Some(props::vec2(object, "ImageRectSize", [0.0; 2])).filter(|size| size.iter().all(|&length| length > 0.0))
}

/// The quads that show `image` on an object that stands in `area`. Where the length of the object is not known each part along it is
/// taken to have one, and where the picture's size is not, its far margins to be as long as its near ones, a pixel at least.
pub(super) fn quads(object: &Instance, image: &str, area: &Area) -> u32 {
	let scale = props::f32(object, "SliceScale", 1.0) * area.scale();
	if !sliced(object) || scale <= 0.0 {
		return 1;
	}
	let (from, to) = match props::get(object, "SliceCenter") {
		Some(Variant::Rect(center)) => ([center.min.x, center.min.y], [center.max.x, center.max.y]),
		_ => ([0.0; 2], [0.0; 2]),
	};
	let picture = rect_size(object).or_else(|| area.pictures().size(image));
	let lengths = area.lengths();
	let margins = [0, 1].map(|axis| {
		let near = from[axis].max(0.0);
		[near, picture.map_or(near.max(1.0), |size| (size[axis] - to[axis]).max(0.0))].map(|margin| margin * scale)
	});
	let fits = |axis: usize| lengths[axis].map_or(1.0, |length| (length / (margins[axis][0] + margins[axis][1]).max(LEAST)).min(1.0));
	let shrink = fits(0).min(fits(1));
	let parts = |axis: usize| {
		let [near, far] = margins[axis].map(|margin| margin * shrink);
		let middle = lengths[axis].map_or(f32::INFINITY, |length| length - near - far);
		[near, middle, far].into_iter().filter(|&length| length > LEAST).count() as u32
	};
	(parts(0) * parts(1)).max(1)
}

#[cfg(test)]
mod tests {
	use super::*;
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::{Enum, Rect, UDim, UDim2, Vector2};

	const PICTURE: &str = "rbxasset://textures/a.png";

	/// The triangles of an ImageLabel of so many pixels under a UIScale, sliced at `center`; the picture is of 128 x 128.
	fn triangles(size: [i32; 2], center: [f32; 4], ui_scale: f32, set: impl Fn(InstanceBuilder) -> InstanceBuilder) -> u32 {
		let label = InstanceBuilder::new("ImageLabel")
			.with_property("Size", UDim2::new(UDim::new(0.0, size[0]), UDim::new(0.0, size[1])))
			.with_property("ScaleType", Enum::from_u32(SLICE))
			.with_property("SliceCenter", Rect::new(Vector2::new(center[0], center[1]), Vector2::new(center[2], center[3])))
			.with_child(InstanceBuilder::new("UIScale").with_property("Scale", ui_scale));
		let document = Document::new(rbx_dom_weak::WeakDom::new(InstanceBuilder::new("SurfaceGui").with_child(set(label))));
		let pictures = Pictures(HashMap::from([(PICTURE.to_string(), Some([128.0; 2]))]));
		let label = document.dom.get_by_ref(document.dom.root().children()[0]).expect("the label");
		let place = Area::canvas([800.0, 800.0], &pictures).place(&document, &[label], &[label])[0];
		quads(label, PICTURE, &place) * 2
	}

	/// Client 0.751, triangles of one sliced image alone on a SurfaceGui and on a screen.
	#[test]
	fn a_sliced_image_draws_its_parts_that_have_a_size() {
		let sizes = [[60, 60], [180, 180], [180, 40], [40, 180]];
		for (center, expected) in [
			([0.0, 0.0, 0.0, 0.0], [2, 8, 4, 4]),
			([20.0, 20.0, 40.0, 40.0], [8, 18, 12, 12]),
			([64.0, 64.0, 192.0, 192.0], [2, 8, 4, 4]),
			([0.0, 64.0, 0.0, 192.0], [4, 8, 4, 4]),
			([10.0, 10.0, 118.0, 118.0], [18, 18, 18, 18]),
			([64.0, 64.0, 64.0, 64.0], [8, 18, 12, 12]),
			([60.0, 60.0, 100.0, 100.0], [8, 18, 12, 12]),
			([30.0, 0.0, 98.0, 128.0], [4, 6, 6, 4]),
		] {
			assert_eq!(sizes.map(|size| triangles(size, center, 1.0, |label| label)), expected, "{center:?}");
		}
		let center = [20.0, 20.0, 40.0, 40.0];
		// the margins are 20 and 88 together
		assert_eq!([107, 108, 109].map(|side| triangles([side; 2], center, 1.0, |label| label)), [8, 8, 18]);
		let scaled = |scale: f32| triangles([150; 2], center, 1.0, move |label| label.with_property("SliceScale", scale));
		assert_eq!([0.0, 0.25, 1.5].map(scaled), [2, 18, 8]);
		// a UIScale scales the margins with the object
		assert_eq!([(160, 0.5), (100, 1.5)].map(|(side, scale)| triangles([side; 2], center, scale, |label| label)), [18, 8]);
		// a piece of 40 x 40 of the picture
		let piece = |side: i32, scale: f32| triangles([side; 2], [10.0, 10.0, 30.0, 30.0], 1.0, move |label| label.with_property("ImageRectSize", Vector2::new(40.0, 40.0)).with_property("SliceScale", scale));
		assert_eq!([piece(100, 1.0), piece(60, 4.0)], [18, 8]);
	}

	#[test]
	fn an_image_that_is_not_sliced_is_one_quad_and_one_of_unknown_size_has_all_its_parts() {
		let center = [20.0, 20.0, 40.0, 40.0];
		assert_eq!(triangles([180; 2], center, 1.0, |label| label.with_property("ScaleType", Enum::from_u32(0))), 2);
		assert_eq!(triangles([180; 2], center, 1.0, |label| label.with_property("AutomaticSize", Enum::from_u32(3))), 18);
	}

	/// Client 0.751: a picture that ends past 120 pixels each way, by the object's side, where the middle starts and SliceScale.
	#[test]
	fn a_sliced_image_of_unknown_size_ends_past_its_middle() {
		let unknown = |side: i32, from: (f32, f32), scale: f32| {
			let label = InstanceBuilder::new("ImageLabel").with_property("Size", UDim2::new(UDim::new(0.0, side), UDim::new(0.0, side))).with_property("ScaleType", Enum::from_u32(SLICE));
			let label = label.with_property("SliceScale", scale).with_property("SliceCenter", Rect::new(Vector2::new(from.0, from.1), Vector2::new(120.0, 120.0)));
			let document = Document::new(rbx_dom_weak::WeakDom::new(InstanceBuilder::new("ScreenGui").with_child(label)));
			let pictures = Pictures::default();
			let label = document.dom.get_by_ref(document.dom.root().children()[0]).expect("the label");
			quads(label, PICTURE, &Area::canvas([1000.0; 2], &pictures).place(&document, &[label], &[label])[0])
		};
		assert_eq!([600, 100, 20, 10].map(|side| unknown(side, (100.0, 100.0), 1.0)), [9, 4, 4, 4]);
		assert_eq!(unknown(60, (100.0, 100.0), 0.1), 9, "SliceScale");
		assert_eq!(unknown(600, (0.0, 100.0), 1.0), 6, "no margin at the left");
	}

	#[test]
	fn a_picture_past_1024_pixels_counts_as_scaled_down_to_them() {
		let pictures = Pictures(HashMap::from([("a".to_string(), Some([2048.0, 512.0])), ("b".to_string(), None)]));
		assert_eq!([pictures.size("a"), pictures.size("b"), pictures.size("c")], [Some([1024.0, 256.0]), None, None]);
	}
}
