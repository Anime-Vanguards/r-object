/// What lies at every pixel of a view, for the cost of drawing it ([`super::ViewRequest::layers`]).
#[derive(Clone, Debug, Default)]
pub struct Layers {
	pub width: u32,
	pub height: u32,
	/// Per pixel, row by row: the frontmost opaque part's index in `Scene::parts` + 1 (0: none, the sky).
	pub opaque: Vec<u32>,
	/// Per pixel: how near that surface is ([`super::camera::Camera::nearness`], `near / distance along the view`,
	/// 1 at the near plane; 0 where no opaque part is).
	pub depth: Vec<f32>,
	/// Per pixel: fragments of see-through parts and of decals in front of the opaque surface (or of
	/// the sky), each shaded and blended once.
	pub blended: Vec<u32>,
	/// Of `blended`, the fragments owned by solid cutout parts. Only needed with both kinds of draw.
	pub cut: Option<Vec<u32>>,
	/// Per part (index in `Scene::parts`): the fragments counted in `blended` that it and its decals
	/// shade.
	pub part_blended: Vec<u32>,
}
