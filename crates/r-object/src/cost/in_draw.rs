//! What the crate `draw` has of `cost`, which itself is in `cost`

use super::*;
use crate::cost::meshes::MeshStats;
use glam::Vec3;

/// `Enum.AlphaMode.Transparency`
#[doc(hidden)]
pub const ALPHA_TRANSPARENCY: u32 = 1;

/// Whether the alpha of its SurfaceAppearance cuts holes in a solid part, which hides what is behind the rest of it.
#[doc(hidden)]
pub fn cut_out(part: &Part) -> bool {
	part.transparency <= 0.0 && part.surface_appearance.as_ref().is_some_and(|appearance| appearance.alpha_mode == ALPHA_TRANSPARENCY)
}

/// A part that hides what is behind it.
#[doc(hidden)]
pub struct Occluder {
	/// The scene part to leave out when testing a block in place of a mesh too detailed to occlude.
	#[doc(hidden)]
	pub part: Option<usize>,
	/// Scene index for this view's items and stable identity across a timeline (an ordinary block's).
	#[doc(hidden)]
	pub block: Option<(usize, rbx_dom_weak::types::Ref)>,
	#[doc(hidden)]
	pub bounds: (Vec3, Vec3),
	/// Its own box, to leave it out when the camera is inside (oc1: a camera inside a block
	/// sees everything behind its far side).
	#[doc(hidden)]
	pub cframe: glam::Affine3A,
	#[doc(hidden)]
	pub inv_cframe: glam::Affine3A,
	#[doc(hidden)]
	pub size: Vec3,
	#[doc(hidden)]
	pub shape: cull::Shape,
	/// A mesh's distinct vertex positions (None: a part's own shape, which has no mesh detail limit).
	#[doc(hidden)]
	pub positions: Option<u32>,
	/// And what it must be large enough on screen for ([`Occluder::cells_needed`]).
	#[doc(hidden)]
	pub detail: Option<meshes::Detail>,
	#[doc(hidden)]
	pub path: String,
	/// Its mesh's asset id, to tell apart meshes that share a path.
	#[doc(hidden)]
	pub mesh: Option<String>,
}

impl Occluder {
	/// Whether the eye stands in its own box (a mesh hides what is behind it all the same).
	#[doc(hidden)]
	pub fn encloses(&self, eye: Vec3) -> bool {
		self.positions.is_none() && self.inv_cframe.transform_point3(eye).abs().cmple(self.size * 0.5).all()
	}

	/// A block that passes the cell test can be narrower than two pixels on both axes
	/// when its centre lies between grid lines. Other shapes keep the screen-size test.
	#[doc(hidden)]
	pub fn clears_pixel_limit(&self, culler: &Culler) -> bool {
		(self.detail.is_none() && matches!(self.shape, cull::Shape::Block(_))) || culler.screen_extent(self.bounds).1 >= OCCLUDER_MIN_PIXELS
	}

	/// Whether `culler`'s view shows it large enough for its detail, with the cells of the occlusion buffer its own box takes there
	/// ([`cull::Culler::cells`]) and those it needs.
	#[doc(hidden)]
	pub fn large_enough(&self, culler: &Culler) -> Result<(), (f32, f32)> {
		// A long edge alone can admit thin walls covering only a few cells. Measure the box we
		// actually rasterize, including the smaller box inside a ball or cylinder.
		let cells = match (&self.shape, self.detail.as_ref()) {
			(_, Some(_)) => culler.cells(cull::box_corners(&self.cframe, self.size)),
			(cull::Shape::Block(corners), None) => culler.block_cells(*corners),
			_ => return Ok(()),
		};
		let needed = self.cells_needed(culler.eye);
		if cells >= needed { Ok(()) } else { Err((cells, needed)) }
	}

	/// The cells of the occlusion buffer it must take on screen before it hides anything from `eye`: a fixed area for a block,
	/// for a mesh [`OCCLUDER_CELLS_PER_FACE`] for each of its faces, and as many more as it leaves its box emptier
	/// ([`meshes::Detail::fill`]), each axis weighed by how far the camera looks along it.
	#[doc(hidden)]
	pub fn cells_needed(&self, eye: Vec3) -> f32 {
		let Some(detail) = &self.detail else {
			return if matches!(self.shape, cull::Shape::Block(_)) { BLOCK_MIN_CELLS } else { 0.0 };
		};
		let along = self.inv_cframe.transform_vector3(Vec3::from(self.cframe.translation) - eye).abs();
		let fill = along.dot(Vec3::from(detail.fill)) / along.dot(Vec3::ONE).max(f32::MIN_POSITIVE);
		OCCLUDER_CELLS_PER_FACE * detail.faces as f32 / fill.max(f32::MIN_POSITIVE)
	}
}

/// A mesh occludes only while its box takes at least this many cells of the occlusion buffer on screen for each of its faces
/// ([`meshes::Detail`], [`Occluder::cells_needed`]): staff's "if a part is too detailed and too small, we don't even consider
/// it" (client 0.751: the size from which 159 meshes hid a block behind them, and ten of them from six sides
/// each: notes/occlusion.md "Occluders").
const OCCLUDER_CELLS_PER_FACE: f32 = 4.1;
// Client 0.751: a box spanning 5 by 4 cells does not hide a target, but 7 by 3 does.
// The boundary repeats at 400, 8,000 and 24,000 studs.
const BLOCK_MIN_CELLS: f32 = 21.0;
/// Non-block occluders smaller than this many pixels of a 256-pixel-wide view on their longer side are not
/// rasterized.
#[doc(hidden)]
pub const OCCLUDER_MIN_PIXELS: f32 = 2.0;

/// A cheap mesh's triangles placed in the world as a part draws them (its box scaled to the Size).
/// What Roblox's occlusion culling rasterizes of an opaque part (notes/occlusion.md "Occluders"): a block's,
/// wedge's or corner wedge's box, a ball's or cylinder's box inside it (oc1: both hid a wall's worth), a mesh
/// cheap enough its own triangles (and its distinct vertex positions and [`meshes::Detail`]); else why a solid never
/// occludes (a missed occluder), or nothing to say.
#[doc(hidden)]
#[allow(clippy::type_complexity)]
pub fn occluder_shape(part: &Part, meshes: &Meshes) -> Result<(cull::Shape, Option<(u32, meshes::Detail)>), Option<String>> {
	match &part.geometry {
		// (one that names no mesh draws a block, which hides nothing: notes/cost.md "Parts")
		Geometry::Block if part.class == "MeshPart" => Err(None),
		Geometry::Block | Geometry::Wedge | Geometry::CornerWedge => Ok((cull::Shape::block(&part.cframe, part.size), None)),
		Geometry::Ball => {
			let side = part.size.min_element() / 3f32.sqrt();
			Ok((cull::Shape::block(&part.cframe, Vec3::splat(side)), None))
		}
		Geometry::Cylinder => {
			let side = part.size.y.min(part.size.z) / 2f32.sqrt();
			Ok((cull::Shape::block(&part.cframe, Vec3::new(part.size.x, side, side)), None))
		}
		Geometry::MeshPart { .. } => match meshes.of(&part.geometry) {
			Some(stats) => mesh_occluder(stats, part).map(|shape| (shape, stats.detail.map(|detail| (stats.positions, detail)))).ok_or_else(|| Some(format!("a mesh of {} vertex positions (over 2,048)", stats.positions))),
			None => Err(None),
		},
		Geometry::Union { .. } => Err(Some("a union (unions never occlude)".to_string())),
		Geometry::Truss { .. } => Err(Some("a truss".to_string())),
		// a Brick SpecialMesh hides as a block of its own size does (`fixtures/draw-order.luau` "cull": in a Roblox
		// client a 10 x 10 one 30 studs off dropped a beam and a square standing behind it, head-on and from aside,
		// as a block did); other kinds never occlude (staff: cylinder ones)
		Geometry::Special { mesh_type: mesh_type::BRICK | mesh_type::BLOCK_MESH, scale, offset, .. } => Ok((cull::Shape::block(&(part.cframe * glam::Affine3A::from_translation(*offset)), part.size * scale.abs()), None)),
		Geometry::Special { .. } => Err(Some("a SpecialMesh".to_string())),
		_ => Err(None),
	}
}

/// A part's occluder for a picture (render: effects ZOffset brings in front of what hides them): what
/// [`occluder_shape`] gives of an opaque part (Transparency 0, no SurfaceAppearance cutting holes, not
/// ForceField, nor a character's body part or a skinned mesh, which cull with their clusters, nor an adornment's piece).
#[doc(hidden)]
pub fn part_occluder(part: &Part, meshes: &Meshes) -> Option<Occluder> {
	let cutout = part.surface_appearance.as_ref().is_some_and(|appearance| appearance.alpha_mode == ALPHA_TRANSPARENCY);
	if part.transparency > 0.0 || cutout || part.material == FORCEFIELD || part.blends_opaque || part.skeleton.is_some() || part.body_part.is_some() || crate::scene::adornments::is_piece(part) {
		return None;
	}
	let (shape, detail) = occluder_shape(part, meshes).ok()?;
	let (positions, detail) = detail.unzip();
	Some(Occluder { part: None, block: None, bounds: world_box(&part.cframe, part.size), cframe: part.cframe, inv_cframe: part.cframe.inverse(), size: part.size, shape, positions, detail, path: part.path.clone(), mesh: None })
}

/// [`occluding`] for testing `boxes` alone ([`Culler::visible`]), each occluder with the box its triangles lie in: only the
/// pixels the boxes read are written ([`Culler::tests_only`]), and an occluder that cannot change what a test finds there
/// ([`Culler::may_hide_bounded`]) is not rasterized. Each of them is visible or hidden as after [`occluding`]: [`Culler::visible`]
/// reads the depths of its own pixels alone, each the nearest written there in whatever order, and asks only which side
/// of its limit each lies (the occluders' owners differ). The occluders hiding something, and those rasterized.
#[doc(hidden)]
pub fn occluding_for(occluders: &[&(Occluder, (Vec3, Vec3))], camera: &Camera, aspect: f32, boxes: &[(Vec3, Vec3)]) -> (Culler, usize) {
	let mut culler = Culler::new(camera, aspect);
	let tests = culler.tests_only(boxes.iter().copied());
	if tests.is_empty() {
		return (culler, 0);
	}
	let envelope = Culler::tests_envelope(&tests);
	let mut ranked: Vec<(f32, &Occluder)> = Vec::new();
	for &&(ref occluder, shape_bounds) in occluders {
		let local = occluder.inv_cframe.transform_point3(camera.stand()).abs();
		if local.cmple(occluder.size * 0.5).all() || !culler.in_frustum(occluder.bounds) {
			continue;
		}
		if !culler.may_hide_bounded(shape_bounds, &tests, envelope) {
			continue;
		}
		if occluder.large_enough(&culler).is_err() || !occluder.clears_pixel_limit(&culler) {
			continue;
		}
		let center = Vec3::from(occluder.cframe.translation);
		let to = center - camera.eye;
		let distance = to.length().max(1.0);
		let direction = to / distance;
		let half = occluder.size * 0.5;
		let axes = [Vec3::from(occluder.cframe.matrix3.x_axis), Vec3::from(occluder.cframe.matrix3.y_axis), Vec3::from(occluder.cframe.matrix3.z_axis)];
		let area = half.y * half.z * direction.dot(axes[0]).abs() + half.x * half.z * direction.dot(axes[1]).abs() + half.x * half.y * direction.dot(axes[2]).abs();
		ranked.push((area / (distance * distance), occluder));
	}
	ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
	let rasterized: Vec<(&cull::Shape, u16)> = ranked
		.into_iter()
		.enumerate()
		.map(|(rank, (_, occluder))| (&occluder.shape, rank.min(u16::MAX as usize - 1) as u16))
		.collect();
	let count = rasterized.len();
	culler.occlude_all(rasterized);
	(culler, count)
}

/// The box an occluder's triangles lie in (an empty one when it has none: min above max).
#[doc(hidden)]
pub fn triangles_box(occluder: &Occluder) -> (Vec3, Vec3) {
	occluder.shape.bounds()
}

fn mesh_occluder(stats: &MeshStats, part: &Part) -> Option<cull::Shape> {
	let hull = stats.occluder.clone()?;
	let (low, high) = stats.bounds;
	let extent = (high - low).max(Vec3::splat(1e-4));
	let middle = (low + high) * 0.5;
	let scale = part.size / extent;
	Some(cull::Shape::Mesh { hull, cframe: part.cframe, middle, scale })
}
