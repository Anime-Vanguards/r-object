//! What the crate `draw` has of `render`, which itself is in `render`

use super::*;
use anyhow::Context;
use anyhow::Result;
use bytemuck::Pod;
use bytemuck::Zeroable;
use glam::{Affine3A, DMat4};
use glam::Mat4;
use glam::Vec3;
use glam::Vec4;
use parking_lot::Mutex;
use std::ops::Range;
use std::sync::Arc;
use crate::render::in_scene::SUN_SHADOWS;
use scene_scale::WHITE_RADIANCE;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
#[doc(hidden)]
pub struct InstanceData {
	#[doc(hidden)]
	pub model: [[f32; 4]; 4],
	#[doc(hidden)]
	pub normal_matrix: [[f32; 4]; 4],
	#[doc(hidden)]
	pub color: [f32; 4],
	#[doc(hidden)]
	pub params: [f32; 4],
	#[doc(hidden)]
	pub size: [f32; 4],
	#[doc(hidden)]
	pub flags: [u32; 4],
	#[doc(hidden)]
	pub tiling: [f32; 4],
	#[doc(hidden)]
	pub part_inverse: [[f32; 4]; 4],
	#[doc(hidden)]
	pub specular: [f32; 4],
	#[doc(hidden)]
	pub material: [f32; 4],
	#[doc(hidden)]
	pub texture: [f32; 4],
	#[doc(hidden)]
	pub tint: [f32; 4],
	#[doc(hidden)]
	pub lobe: [f32; 4],
	/// The box round the part's cluster (xyz, w unused; [`cluster_boxes`]), for faces turned from the sun
	#[doc(hidden)]
	pub cluster_low: [f32; 4],
	#[doc(hidden)]
	pub cluster_high: [f32; 4],
}

/// The point a part sorts by among what blends, before PART_SORT_BACK: its position, a SpecialMesh's moved with
/// its Offset (`fixtures/draw-order.luau` "msort" in a Roblox client: a half-transparent Brick SpecialMesh plate
/// drawn 5 studs nearer or further than its part by its Offset sorts 0.1 behind where it is drawn, a red square
/// 0.05 nearer than the plate drawn over it and 0.15 under it, one at the part's middle under or over it). A
/// MeshPart sorts by its position whatever its mesh (a quad 5 studs before the middle of its box, its pivot 10
/// studs off: "msort" mquad, masym, mpivot, mbox from either end). A FileMesh sorts by its mesh instead
/// ([`DrawItem::blend_point`]).
#[doc(hidden)]
pub fn sort_point(part: &Part) -> Vec3 {
	match &part.geometry {
		Geometry::Special { offset, .. } => part.cframe.transform_point3(*offset),
		_ => Vec3::from(part.cframe.translation),
	}
}

/// A MeshPart's InitialSize axis this thin or thinner is a flat mesh's: drawn flat, the mesh's own
/// depth not stretched to the part's Size (a Roblox client, mesh-flat-axis: a game's quad mesh, its
/// corners 1.3e-6 studs either side of its plane, on a part 100 studs deep draws flat with its decal as
/// on a thin plate, where stretching by Size / InitialSize tipped it 45 degrees and smeared the decal;
/// quads 2e-5 studs deep and more are stretched alike in both).
#[doc(hidden)]
pub const MESH_FLAT_EXTENT: f32 = 1e-5;
/// The exponent of the moments' warp, over the depth its map holds ([`SunCascade::span`]): e^(2 · 5.54) is just under the largest number a 16-bit
/// float holds. Read, with the four constants below, from the last bits of the client's 16-bit moments, which show as grain in the edges of its
/// shadows: poles over a floor from 14, 60, 150 and 330 studs up, one height for each map, at up to eight values of ShadowSoftness, a view with a
/// field of view of 70 that takes in the second map and the third, and close-ups of edges at fields of view of 40, 50 and 70 (studio-automation 3d-light/lane-sun-map-*,
/// lane-grain-*, Studio 0.751, quality 21). With this exponent, these depths and these middles the grain comes out of the calculation as recorded,
/// in every one of those pictures; 0.02 % off in the depth or 0.002 studs in its middle and it is gone.
#[doc(hidden)]
pub const SUN_WARP: f32 = 5.54;
/// The studs of depth a map holds towards the sun past what it holds the other way, halved: its depth is 0 this far towards the sun from the
/// middle of its sphere, 1 at the sphere's far side and -1 at its near side and 64 studs. What lies nearer the sun flattens onto that
/// (the client's "pancaking"), and what lies past the far side is drawn as nothing.
#[doc(hidden)]
pub const SUN_DEPTH_AHEAD: f32 = 32.0;
/// How wide the blur of a shadow's edge is at ShadowSoftness 0, and how much each unit adds (studs). The first map's sphere, which just holds the camera,
/// goes half of it back past the camera.
#[doc(hidden)]
pub const SUN_BLUR_WIDTH: (f32, f32) = (0.1, 3.42);

/// How far a map's blur goes ([`SunCascade::kernel`]): a blur [`SUN_BLUR_WIDTH`] wide has one step a texel, to the nearest whole one and at most this
/// many. One of n steps has the weights of row 2n of Pascal's triangle (n = 1 is 1 2 1), cut off past SUN_BLUR_REACH; under two steps it is SUN_BLUR_HARD.
/// Read from poles' shadows in the sun alone, one height of the camera for each of the four maps (studio-automation 3d-light/lane-sun-map-*,
/// Studio 0.751, quality 21), over texels of 0.104, 0.111, 0.26 and 0.557 studs: with every weight left free, 24 pictures at softnesses from 0 to 1 come
/// out as n = 2, 3, 4, 5, 6, 7, 8, 10, 14, 16, 17 and 24 to 0.3 % of the light, some of them the same in two or three maps, none between two rows, and n = 12 as
/// this said it would before it was recorded. In the last map ShadowSoftness 0.2 draws the same picture as 0, to the bit.
const SUN_BLUR_MOST: f32 = 24.0;
/// The weights of a blur of fewer than two steps, at a texel and beside it: 4/6 and 1/6, within 0.0005 (what [`add_outermost`]
/// makes of the row 1 2 1).
#[doc(hidden)]
pub const SUN_BLUR_HARD: [f32; 2] = [4.0, 1.0];
/// How far a blur of n steps reaches along a map's rows, in its sigmas √(n / 2): to the nearest whole texel and at most so many. Along the columns it
/// goes as far or, where that is odd, a texel less. The last bits of the client's moments (SUN_WARP) tell these reaches from their neighbours at n = 2, 3, 4,
/// 5, 7, 8, 10, 12, 16, 17 and 24.
const SUN_BLUR_REACH: f32 = 2.46;
const SUN_BLUR_TAPS: usize = 8;

/// The steps of the one blur read so far whose weights along the columns aren't all the nearest 32-bit numbers: the middle's is one last bit more and the outer
/// pair's one less, by the last bits of the shadows of studio-automation 3d-light/lane-sun-map-2-soft (of the 27 ways to move the three by a last bit at most, this
/// leaves the least between the pictures). Why is not known: no plain way of working the weights out in 32 bits gave it and the other blurs' as well.
const SUN_BLUR_SEVEN: f32 = 7.0;

/// The steps of a blur `texels` texels wide, the sun's or a local light's (SUN_BLUR_MOST).
#[doc(hidden)]
pub fn blur_steps(texels: f32) -> f32 {
	(texels + 0.5).floor().min(SUN_BLUR_MOST)
}

/// How many texels each way a blur of `steps` steps goes along its map's rows (SUN_BLUR_REACH; 1 for SUN_BLUR_HARD).
#[doc(hidden)]
pub fn blur_reach(steps: f32) -> u32 {
	if steps < 2.0 { 1 } else { ((SUN_BLUR_REACH * (0.5 * steps).sqrt()).round() as u32).min(SUN_BLUR_TAPS as u32) }
}

/// Where a blur's reach along a map's rows is odd, its outermost texel on each side comes in after the others: those, whose weights in a row of Pascal's triangle
/// add up to less than 1, are brought to 1 first, and it is added with its own weight in the row (then all of them are brought to 1 again, as the shader
/// does). So it weighs less than the row says: 2.94 % of a blur of 4 steps instead of 3.15 %, and 0.840 % of one of 8 instead of 0.858 %. Read from the last bits
/// of the client's shadows: with that weight left free the best one is this to 0.2 % of itself at 3, 8 and 17 steps (studio-automation 3d-light/lane-sun-map-1-s005, -1-s020,
/// -3-s060, -1-s050), to 0.4 % at 4 (-3-s030, -4-s060) and to 0.5 % at 7 and 16 (-2-soft, -2-s050), and the row's own where the reach is even (2, 5, 6, 10, 11, 12 and
/// 24 steps).
/// Along the columns such a texel isn't read at all. `weights` are the row's from the middle on, times any number.
#[doc(hidden)]
pub fn add_outermost(weights: &mut [f64], steps: f64, reach: usize) {
	// (the middle's share of row 2n: (2n)! / (n! n! 4^n))
	let middle: f64 = (1..=steps as u32).map(|step| 1.0 - 0.5 / f64::from(step)).product();
	let others = weights[0] + 2.0 * weights[1..reach].iter().sum::<f64>();
	weights[reach] *= middle * others / weights[0];
}

/// `R_OBJECT_TUNE_SUN_BLUR` replaces SUN_BLUR_WIDTH and SUN_BLUR_MOST in the blur, for fits: three numbers with commas between them.
fn tuned_sun_blur() -> [f32; 3] {
	static TUNED: std::sync::OnceLock<[f32; 3]> = std::sync::OnceLock::new();
	*TUNED.get_or_init(|| {
		let Ok(text) = std::env::var("R_OBJECT_TUNE_SUN_BLUR") else { return [SUN_BLUR_WIDTH.0, SUN_BLUR_WIDTH.1, SUN_BLUR_MOST] };
		let numbers: Vec<f32> = text.split(',').filter_map(|number| number.trim().parse().ok()).collect();
		numbers.try_into().unwrap_or_else(|_| panic!("R_OBJECT_TUNE_SUN_BLUR: studs at softness 0,studs more at 1,most steps"))
	})
}

/// One cascade of a view's sun shadow.
#[doc(hidden)]
pub struct SunCascade {
	/// Its place in the view's order (the shader picks the first sphere holding a point)
	#[doc(hidden)]
	pub index: usize,
	#[doc(hidden)]
	pub center: Vec3,
	/// Its map covers the sphere of this radius round `center`; a point reads the map within `holds` of it (`sun_cascades`).
	#[doc(hidden)]
	pub radius: f32,
	#[doc(hidden)]
	pub holds: f32,
	#[doc(hidden)]
	pub texels: u32,
	/// The way to the sun the map is drawn along, and a point's depth in it counted ([`sun_from`])
	#[doc(hidden)]
	pub towards: Vec3,
	/// World → the depth pass's clip space (the sphere's square, extended towards the sun)
	#[doc(hidden)]
	pub view_proj: Mat4,
	/// World → the client's own map for a caster's corners (render::sun_casters), its depth 0 on the side of the sun; across a map of a size without a recording as `view_proj`
	#[doc(hidden)]
	pub casters: Mat4,
	/// World → where the shader reads the map ([`SunCascade::lookup`])
	#[doc(hidden)]
	pub lookup: Mat4,
	/// The depth pass's far plane and its eye's distance from the centre, towards the sun
	#[doc(hidden)]
	pub far: f32,
	#[doc(hidden)]
	pub reach: f32,
	/// The blur's weights along the rows and along the columns, and how many texels on a side the rows' reach ([`SunCascade::kernel`]).
	#[doc(hidden)]
	pub weights: [[f32; 16]; 2],
	#[doc(hidden)]
	pub taps: u32,
	/// Half the side of the square its map covers (studs)
	#[doc(hidden)]
	pub half: f32,
	/// The texels of the square a surface can read ([`SunCascade::read_texels`]): the first's column and row, the last's
	#[doc(hidden)]
	pub read: [[u32; 2]; 2],
}

/// The client's four sun shadow maps stand under each other in one texture of this many rows, and SUN_ROW_FIRST has each one's first row there and how many it has.
/// Read from where a shadow's edge goes from one level to the next (notes/render.md "Shadows"): the rows are read at places on a grid of 15/4096 of a row,
/// that is 7,680 rows read at places of 21 bits, and the grid's lines lie where this order puts them in all four maps, to 0.01 of a step.
#[doc(hidden)]
pub const SUN_ROWS: f64 = 7680.0;
#[doc(hidden)]
pub const SUN_ROW_FIRST: [(f64, f64); 4] = [(3840.0, 384.0), (3072.0, 768.0), (2048.0, 1024.0), (0.0, 2048.0)];
/// The client blurs each of its sun shadow maps along the columns in one texture of this many rows, the largest map's 2,048 and 32 more, and a card takes the places
/// it is read at down to 1 / 2^21 of it (shadow_blur.wgsl `sun_pair_part`). Read row by row from the shadows' edges in ten of our own recordings of the four maps
/// (studio-automation 3d-light/lane-sun-map-1-s005, -s020, -s050 and -s100, -2-s030, -s050 and -s100, -3-s080 and -soft1, -4-soft1): of all the heights from 300 to 8,192
/// rows it explains best where the pairs of the second map are read, and with the step, the way from row to row and the start all left free the step comes out within
/// 0.01 % of this one's 65/65536 of a row.
const SUN_BLUR_ROWS: f32 = 2080.0;
/// The row of that texture every map's first row falls on, as far as its places show it: 25, or any number of 65s from it, after which the places repeat (from 21 to
/// 29 in steps of four do nearly as well; the first row and the one after a border of 16 don't). 155, so that the rows of our wider maps come after 0 too.
const SUN_BLUR_FIRST_ROW: f32 = 155.0;
/// The first map's texel as a share of its square's side over its texels: under a millionth less than 1, which only tells far from the world's origin, where the
/// texels are counted from. Without it they lie 0.2 texels off at 50,000 studs and 0.4 at 100,000 (the recording render::sun_from names; each
/// distance on its own gives 4.4 to 5.6e-7).
const SUN_TEXEL: f64 = 1.0 - 4.6e-7;

/// [`SUN_TEXEL`] for map `index`. The others have none of it: of the 90 sides that [`SUN_DEPTH_PLACE`] was read from one goes another way than the client's so, 13 with
/// this share in every map and three with it in none.
#[doc(hidden)]
pub fn sun_texel(index: usize) -> f64 {
	if index == 0 { SUN_TEXEL } else { 1.0 }
}

/// Half the side of the client's own map `index`, whose sphere's radius is `radius` studs, as its depth pass has it: the first's is 20 less four last bits of a 32-bit number. Of the 36 read
/// corners at that radius (SUN_DEPTH_PLACE and the floor's under studio-automation 3d-light/lane-grain-a, -b, -c and -e) all go the client's way with 3.4 to 4.2e-7 less, and one
/// or more another way with any other share. The texels it is read at lie [`SUN_TEXEL`] apart, which is one last bit more: a card takes them from other numbers.
#[doc(hidden)]
pub fn sun_caster_side(index: usize, radius: f64) -> f32 {
	(if index == 0 { radius * (1.0 - 3.8e-7) } else { radius }) as f32
}

/// The column, and the row, of the client's texture that the lower left corner of each of its sun shadow maps lies at while the casters are drawn into it, the rows counted
/// up the map. A card rounds the place of a corner to 1/256 of a texel after it has added this to it in 32 bits (mesh.wgsl `sun_corner`), so the further out a map lies the
/// fewer places are left between two such steps, and a corner next to their middle goes to the even one. Read from which way 90 sides went that lie near such a middle: those of
/// recorded poles, and in the first map also of blocks on the scene board. Only the columns 364 to 388 and the rows 762 to 792 give the first map's 28 (studio-automation
/// 3d-light/lane-sun-map-1-s000, -s005, -s020 and -s050; board shapes/fuzz-17 and -23, neon/fuzz-14, shadows/fuzz-02, surfaces/studs-transparent-0.5): it is 384 wide, so
/// one map's width along and two up. The second map (lane-sun-map-2-hard, lane-cam-2-top40, -fov35 and -fov70) and the third (lane-sun-map-3-hard, lane-cam-3-fov20 and
/// -fov20-into) lie at 0, and the fourth is taken to be as those two. All 90 go the client's way so, with
/// the matrix it takes them through (render::sun_casters).
const SUN_DEPTH_PLACE: [[f32; 2]; 4] = [[384.0, 768.0], [0.0; 2], [0.0; 2], [0.0; 2]];

impl SunCascade {
	/// Its texel's side in studs.
	#[doc(hidden)]
	pub fn texel(&self) -> f32 {
		2.0 * self.half / self.texels as f32
	}

	/// How far apart its texels' lines lie, in studs and 64 bits: [`sun_texel`] of [`SunCascade::texel`].
	#[doc(hidden)]
	pub fn apart(&self) -> f64 {
		2.0 * f64::from(self.half) * sun_texel(self.index) / f64::from(self.texels)
	}

	/// The blur's weights as the client's 32-bit numbers, all of a pass's texels together 1, and how many texels on a side the rows' reach: first the rows' by the
	/// distance from the middle (texels), then the columns' as their samples are read (shadow_blur.wgsl `fs_sun_blur`): the middle's, that of each pair of texels
	/// from the nearest on, and from the ninth number on the second texel's share of its pair. `texel` in studs.
	///
	/// Each is the 32-bit number nearest to its weight, but for two at 7 steps ([`SUN_BLUR_SEVEN`]): the last bits of the client's shadows tell a weight one last bit
	/// off from it at 3 and 8 steps (studio-automation 3d-light/lane-sun-map-1-s005 and -1-s020), and fit it at 4, 5, 17 and 24 (-2-s010, -2-s015, -1-s050, -1-s100).
	#[doc(hidden)]
	pub fn kernel(texel: f32, softness: f32) -> ([[f32; 16]; 2], u32) {
		let [hard, soft, most] = tuned_sun_blur();
		let steps = blur_steps((hard + soft * softness.max(0.0)) / texel).min(most);
		let reach = blur_reach(steps) as usize;
		let row = |reach: usize| {
			let mut row = [0.0f64; SUN_BLUR_TAPS + 1];
			if steps < 2.0 {
				row[..2].copy_from_slice(&SUN_BLUR_HARD.map(f64::from));
				return row;
			}
			// (row 2n of Pascal's triangle from its middle on, each number from the one before it)
			let steps = f64::from(steps);
			row[0] = 1.0;
			for offset in 1..=reach {
				row[offset] = row[offset - 1] * (steps - offset as f64 + 1.0) / (steps + offset as f64);
			}
			row
		};
		let whole = |row: &[f64]| row[0] + 2.0 * row[1..].iter().sum::<f64>();
		let mut weights = [[0.0; 16]; 2];
		let mut along = row(reach);
		if steps >= 2.0 && reach % 2 == 1 {
			add_outermost(&mut along, f64::from(steps), reach);
		}
		for (weight, own) in weights[0].iter_mut().zip(along) {
			*weight = (own / whole(&along)) as f32;
		}
		let down = row(reach / 2 * 2);
		weights[1][0] = (down[0] / whole(&down)) as f32;
		for (pair, texels) in down[1..].chunks(2).enumerate().filter(|(_, texels)| texels[0] > 0.0) {
			weights[1][1 + pair] = ((texels[0] + texels[1]) / whole(&down)) as f32;
			weights[1][9 + pair] = (texels[1] / (texels[0] + texels[1])) as f32;
		}
		if steps == SUN_BLUR_SEVEN {
			weights[1][0] = weights[1][0].next_up();
			weights[1][2] = weights[1][2].next_down();
		}
		(weights, reach as u32)
	}

	/// How many studs along the sun a depth of 1 is in its map.
	#[doc(hidden)]
	pub fn span(&self) -> f32 {
		self.radius + SUN_DEPTH_AHEAD
	}

	/// World → where a point reads map `index` (shadow.wgsl `sun_row`): x across the square, -1 to 1, as the depth pass has it; y the row, as the client's own place
	/// 0 to 1 down a texture of SUN_ROWS rows with its four maps under each other; z the row there that the first of our map's rows falls on, and w how many
	/// 1/4096ths of a row a step of 1 / 2^21 down the texture is, which a card takes a place down to. The client works that place out in 32 bits, and what
	/// the rounding of its sum leaves shows in a shadow's grain, so `view_proj` (64 bits) is rounded only here, one number for one of the client's.
	/// A map of another size has no recording: it is read as one alone in 8,192 rows, where those steps are the filter's own 256 a row, to the nearest.
	#[doc(hidden)]
	pub fn lookup(view_proj: &DMat4, index: usize, texels: u32) -> Mat4 {
		let row = |row: usize| view_proj.row(row);
		let side = f64::from(texels);
		let (rows, first, place) = match Self::client_rows(index, texels) {
			Some((first, above)) => (SUN_ROWS, first - above, first - above),
			None => (8192.0, 0.0, 1.0 / 512.0),
		};
		let down = row(1) * (-0.5 * side / rows) + glam::DVec4::W * ((place + 0.5 * side) / rows);
		DMat4::from_cols(row(0), down, glam::DVec4::W * first, glam::DVec4::W * (rows / 512.0)).transpose().as_mat4()
	}

	/// Where the first row of the client's map `index` lies in its texture of all four (SUN_ROW_FIRST), and how many rows our map of `texels` has above it.
	/// None for a map of another size than the client's highest quality draws with: it has no recording.
	fn client_rows(index: usize, texels: u32) -> Option<(f64, f64)> {
		let (&(first, client), _) = SUN_ROW_FIRST.get(index).zip(SUN_SHADOWS.texels.get(index)).filter(|&(_, &full)| full == texels)?;
		Some((first, (f64::from(texels) - client) * 0.5))
	}

	/// How many texels a side of the client's map `index` has, where ours has `texels`; None for a size without a recording.
	#[doc(hidden)]
	pub fn client_texels(index: usize, texels: u32) -> Option<f64> {
		Self::client_rows(index, texels).map(|(_, above)| f64::from(texels) - 2.0 * above)
	}

	/// Where the depth pass takes a caster's corners from (mesh.wgsl `sun_corner`): half our map's texels, then the column and the row of the client's texture that the
	/// map's middle lies at, the rows counted up the map (SUN_DEPTH_PLACE), and the client's texels as a share of ours. 1 for a map of a size without a recording: its
	/// corners stay where our own card rounds them.
	#[doc(hidden)]
	pub fn corners(&self) -> [f32; 4] {
		match Self::client_texels(self.index, self.texels) {
			Some(client) => {
				let [column, row] = SUN_DEPTH_PLACE[self.index].map(|first| first + 0.5 * client as f32);
				[0.5 * self.texels as f32, column, row, client as f32 / self.texels as f32]
			}
			None => [1.0; 4],
		}
	}

	/// What the depth pass takes a caster's corners through, and what turns the depth it gives them into the client's, 0 on the side of the sun to 1 (times the first
	/// number, plus the second). Where the card can leave a triangle whole past the map's near and far side (`unclipped`, pipelines::sun_depth_primitive) it is the
	/// client's already, and a caster nearer the sun flattens onto the near side. Elsewhere it would be cut away there, so the depths go from 1 at the eye 2,000 studs off to 0.
	#[doc(hidden)]
	pub fn drawn(&self, unclipped: bool) -> (Mat4, [f32; 2]) {
		if unclipped {
			return (self.casters, [1.0, 0.0]);
		}
		let whole = 0.5 * self.far / self.span();
		(Mat4::from_cols(self.casters.row(0), self.casters.row(1), self.view_proj.row(2), Vec4::W).transpose(), [-whole, 1.0])
	}

	/// How the blur along a map's columns reads its pairs of texels (shadow_blur.wgsl `sun_pair_part`): how many 1/65536ths of a row the places lie apart, and
	/// the row of the client's texture that our map's first row falls on. A map of a size without a recording: the filter's own 256 places a row, to the nearest.
	#[doc(hidden)]
	pub fn blur_rows(&self) -> [f32; 2] {
		match Self::client_rows(self.index, self.texels) {
			Some((_, above)) => [SUN_BLUR_ROWS * 65536.0 / 2097152.0, SUN_BLUR_FIRST_ROW - above as f32],
			None => [256.0, SUN_BLUR_FIRST_ROW + 1.0 / 512.0],
		}
	}

	/// The step (studs) by which the client places a map after the first, along each of its axes and along the sun: a quarter of its sphere's
	/// radius, which is 96, 128 and 256 texels of its second, third and fourth map. A map stays where it is while the camera moves by less.
	#[doc(hidden)]
	pub fn step(radius: f64) -> f64 {
		0.25 * radius
	}

	/// The texels of the square `view_proj` covers that a surface can read: those round every point the shader looks up in it
	/// (shadow.wgsl `shadow_factor`), which lie in all of `balls` (centre, radius): the cascade's sphere, and what is within the
	/// shadows' reach of the camera. A quarter of each side's texels lie outside the sphere in the first two maps and none in the others
	/// (SUN_SHADOWS' squares), where the reach takes some away.
	/// Rounded outwards to whole blocks of READ_STEP, so a camera's small move keeps them.
	#[doc(hidden)]
	pub fn read_texels(view_proj: &Mat4, half: f32, texels: u32, balls: &[(Vec3, f32)]) -> [[u32; 2]; 2] {
		const READ_STEP: u32 = 32;
		let (side, last) = (texels as f32, texels - 1);
		let (mut low, mut high) = ([0; 2], [last; 2]);
		for &(center, radius) in balls {
			let at = view_proj.project_point3(center);
			let across = radius / half * 0.5 * side;
			for (axis, middle) in [(at.x * 0.5 + 0.5) * side, (0.5 - at.y * 0.5) * side].into_iter().enumerate() {
				// (a lookup takes the two texels round it, and two more for the rounding)
				let texel = |at: f32| at.clamp(0.0, last as f32) as u32;
				low[axis] = low[axis].max(texel((middle - across - 4.0).floor()) / READ_STEP * READ_STEP);
				high[axis] = high[axis].min((texel((middle + across + 4.0).ceil()) / READ_STEP * READ_STEP + READ_STEP - 1).min(last));
			}
		}
		// (no point is in all of them: one texel)
		[low, [high[0].max(low[0]), high[1].max(low[1])]]
	}

	/// Whether the caster's doubled sphere reaches the cascade's square from the sun side, no further off than SUN_CASTER_REACH (cull_indirect.wgsl
	/// `sun_cascade_reaches` tells the same).
	#[doc(hidden)]
	pub fn reaches(&self, draw: &DrawItem, sun: Vec3) -> bool {
		let (center, radius) = draw.shadow_bound();
		let radius = radius * 2.0;
		let offset = center - self.center;
		let along = offset.dot(sun);
		(-(self.radius + radius)..=self.reach + radius).contains(&along) && (offset - sun * along).length() <= self.half * std::f32::consts::SQRT_2 + radius
	}
}

/// Where the sun's moment atlas holds a cascade: the texels of its square that its casters can reach through
/// the blur, `low` to `high` (columns and rows of the square, both in), from the atlas's column `column`
/// and its row 0. Nothing draws to the square's other texels, each of which would read as the nearest of
/// these (shadow.wgsl `sun_moments_at` reads that one): no caster is in the blur's taps of them, or of
/// their rows', so they would hold the blur of an empty depth map, as these texels' outermost do (they are
/// one texel further from the casters than the taps reach). An object in a cascade 400 studs wide took its
/// whole 1280 x 1280 texels (of 16 bytes then), blurred twice: with the other three 84 MB of atlas, 26 MB of rows
/// and 4.5 million texels blurred for the few thousand its shadow covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct SunPlace {
	pub column: u32,
	pub low: [u32; 2],
	pub high: [u32; 2],
}

impl SunPlace {
	/// The whole square of a cascade `texels` across.
	#[doc(hidden)]
	pub fn whole(texels: u32) -> Self {
		Self { column: 0, low: [0; 2], high: [texels - 1; 2] }
	}

	#[doc(hidden)]
	pub fn size(&self) -> [u32; 2] {
		[self.high[0] - self.low[0] + 1, self.high[1] - self.low[1] + 1]
	}

	/// The texels the blur draws for casters covering `covered` texels of a cascade's square (first and last, both
	/// in; none: no caster draws to it) with `taps` taps on each side: those within the taps and one more of them,
	/// the one texel of the first corner where nothing is drawn.
	#[doc(hidden)]
	pub fn of(covered: Option<([u32; 2], [u32; 2])>, taps: u32, texels: u32) -> Self {
		let Some((low, high)) = covered else {
			return Self { column: 0, low: [0; 2], high: [0; 2] };
		};
		let last = texels - 1;
		Self { column: 0, low: low.map(|texel| texel.saturating_sub(taps + 1)), high: high.map(|texel| (texel + taps + 1).min(last)) }
	}

	/// The part of it a surface can read (`read`, [`SunCascade::read_texels`]); the nearest texel of those where it holds none of them, which
	/// no caster's blur reaches either.
	#[doc(hidden)]
	pub fn within(self, [low, high]: [[u32; 2]; 2]) -> Self {
		let clamp = |texel: [u32; 2]| [texel[0].clamp(low[0], high[0]), texel[1].clamp(low[1], high[1])];
		Self { column: self.column, low: clamp(self.low), high: clamp(self.high) }
	}

	/// The rows the row target holds for it: its own and the blur's taps above and below them.
	#[doc(hidden)]
	pub fn rows(&self, taps: u32, texels: u32) -> (u32, u32) {
		(self.low[1].saturating_sub(taps), (self.high[1] + taps).min(texels - 1))
	}

	/// What of the depth pass its blur reads: the first column and row, how many of each.
	#[doc(hidden)]
	pub fn depth_rect(&self, taps: u32, texels: u32) -> [u32; 4] {
		let (first_column, last_column) = (self.low[0].saturating_sub(taps), (self.high[0] + taps).min(texels - 1));
		let (first_row, last_row) = self.rows(taps, texels);
		[first_column, first_row, last_column - first_column + 1, last_row - first_row + 1]
	}
}

/// The point a view's focus is at, which the client's per-pixel lighting follows (Camera.Focus; crate::quality::
/// Quality::lit_radius): what a look-at or orbit camera looks at, else the camera itself.
#[doc(hidden)]
pub fn view_focus(spec: &CameraSpec, camera: &camera::Camera, bounds: Option<(Vec3, Vec3)>) -> Vec3 {
	match spec {
		CameraSpec::LookAt { target, .. } => Vec3::from(*target),
		CameraSpec::Orbit { target: Some(target), .. } => Vec3::from(*target),
		CameraSpec::Orbit { target: None, .. } => bounds.map_or(camera.eye, |(low, high)| (low + high) * 0.5),
		CameraSpec::Instance(instance) => instance.focus.map_or(camera.stand(), Vec3::from),
		CameraSpec::CFrame { .. } | CameraSpec::Current => camera.stand(),
	}
}

/// Radiance of a skybox texel c: SKY_RADIANCE · c². A white texel is half of what a client's scene target holds in √light
/// (`SCENE_STEP`), so (2.785 / 2)².
/// The noon sky's own levels agree, without a picture of ours: a white of 1.937, 1.942 and 1.938 (red, green, blue) gives most of them exactly over
/// 28 exposures, and 1.9335 6 to 9 in 100 fewer (studio-automation ro-sky-1224/takeA, takeL; good to about 0.003). A plain white
/// sky shows levels 182 and 205 at exposures -1 and -0.5, as any white from 1.925 to 1.946 does.
#[doc(hidden)]
pub const SKY_RADIANCE: f32 = WHITE_RADIANCE;

/// [`InstanceData::normal_matrix`] of a part whose mesh `world` places: the inverse transpose of its 3x3. The fourth column is how far
/// `world` stretches a mesh that a character wears through a SpecialMesh, whose normals a client puts in eight bits a second time
/// ([`super::geometry::stored_normal`] is the first; mesh.wgsl `vertex_normal`), and 0 for everything else. Recorded on the scene board's hats, a
/// head's mesh about half as tall as it is wide (studio-automation sim-53d9d2c, scenes R6-hat, R15-hat and the two in red): with each normal
/// at the nearest 127th once more after the stretch the sun's highlight lies on them as in Roblox. Rounded down or towards 0 it lies further
/// off, and so it does on five other characters' turned hats rounded after they turn. The same two hats loose, at the same place on a part
/// of no character, are nearer without it (studio-automation alone1, R6-hat-red and R15-hat: pixels 2 or more off with it and without, worn
/// 108 and 154, 10 and 44, loose 139 and 99, 37 and 15), and so are the board's cylinders, balls and MeshParts. Open: a character's own Head
/// under the same mesh, where the pictures don't decide (106 and 103, 28 and 25), and its other body parts, which no recording covers; both
/// are drawn without it, as before.
#[doc(hidden)]
pub fn normal_matrix(part: &Part, world: &Affine3A) -> [[f32; 4]; 4] {
	let kept_in_bytes = part.in_character && part.body_part.is_none() && matches!(part.geometry, Geometry::Special { mesh_type: crate::scene::extract::mesh_type::FILE_MESH, .. });
	let axes = world.matrix3;
	let stretch = if kept_in_bytes { Vec3::new(axes.x_axis.length(), axes.y_axis.length(), axes.z_axis.length()) } else { Vec3::ZERO };
	let mut matrix = Mat4::from_mat3(glam::Mat3::from(axes).inverse().transpose());
	matrix.w_axis = stretch.extend(0.0);
	matrix.to_cols_array_2d()
}

/// The mesh of SpecialMesh MeshType Head (the classic rounded-cylinder head).
#[doc(hidden)]
pub const HEAD_MESH: &str = "rbxasset://avatar/heads/head.mesh";
/// Its scale on a part a stud across and a stud tall: the mesh is 1.198 across and 1.202 tall, the head drawn
/// 0.958 and 0.962 (a Roblox client, 0.747: ten sizes and Scales from the front and the side, 0.798-0.801
/// on both axes).
#[doc(hidden)]
pub const HEAD_SCALE: f32 = 0.8;

/// Whether a SpecialMesh Head whose box (Size times Scale) is `size` is drawn as a plain cylinder: taller than twice the diagonal of
/// the box's X and Z, Studio shows no head mesh but a cylinder as tall as the box and as wide as its smaller side, and none of the
/// part's Decals and Textures (recorded_tall_heads_tests: 1 x 1 studs rounded up to 2.8 tall and plain from 2.85, 1 x 0.5 between 2.2
/// and 2.5, 1 x 0.25 between 1.85 and 2.2, 1 x 2 between 4.4 and 5).
#[doc(hidden)]
pub fn plain_head(size: Vec3) -> bool {
	size.y > 2.0 * size.x.hypot(size.z)
}

/// Limit the travel to a quarter mesh unit per end so the two innermost rings
/// stay apart. Flatter heads keep the affine transform.
const MAX_HEAD_INSET: f32 = 0.25;

/// On a wide character head the two rounded ends move together without changing shape.
/// Studio Edit 0.751, avatars head-mesh-wide on both rigs: the eyes, mouth and outer
/// outline all move by the projection of half the height difference at each end.
#[doc(hidden)]
pub fn head_mesh(part: &Part, scale: Vec3) -> (std::borrow::Cow<'static, str>, Vec3) {
	let size = part.size * scale.abs();
	let width = size.x.min(size.z);
	let height = size.y;
	if part.is_head() && height < width && height > 0.0 {
		let inset = (1.0 - height / width) * 0.5 / HEAD_SCALE;
		if inset > 0.0 && inset <= MAX_HEAD_INSET {
			return (format!("{HEAD_MESH}#inset={inset}").into(), Vec3::splat(width * HEAD_SCALE));
		}
	}
	(HEAD_MESH.into(), Vec3::new(width, height, width) * HEAD_SCALE)
}

/// The thinnest a SpecialMesh draws along an axis, in studs: a Scale of 0 on an axis draws this thin (the scene board's six
/// *-zero-scale scenes in a 0.751 client: nothing of the mesh to see, no pixel more than 15 of 255 off; any tiny value does).
const THINNEST_MESH: f32 = 1e-6;

/// A SpecialMesh's drawn scale, each axis at least [`THINNEST_MESH`] thick (a negative one keeps its sign). A Scale of 0
/// on an axis flattens the mesh into a plate whose model matrix has no inverse, so its normal matrix (the inverse
/// transpose) came out NaN and r-object drew the plate as NaN light: white, blooming. A Roblox client draws the plate in the
/// part's colour, lit as a face turned along the flattened axis (the scene board's meshes/Brick-zero-scale,
/// Sphere-zero-scale and the Wedge, Head and Torso ones, client 0.747: Scale (1, 0, 1) draws an orange plate lit as an
/// upward face, 210/169/128 where r-object drew 255/255/255), which is the inverse transpose's limit as the scale goes to 0:
/// a face's normal turns to the flattened axis.
#[doc(hidden)]
pub fn thin_mesh_scale(scale: Vec3) -> Vec3 {
	let thin = |value: f32| if value.abs() >= THINNEST_MESH { value } else if value < 0.0 { -THINNEST_MESH } else { THINNEST_MESH };
	Vec3::new(thin(scale.x), thin(scale.y), thin(scale.z))
}

/// Where a mesh that was loaded for `part` lies in the part's space, `bounds` its own box: a MeshPart's, a union's, a FileMesh's or a
/// head's (`Renderer::part_mesh`, and what is made ready before there is a renderer: prewarm).
#[doc(hidden)]
pub fn loaded_mesh_local(part: &Part, (min, max): (Vec3, Vec3)) -> Affine3A {
	match &part.geometry {
		// the mesh's own origin at the part, scaled by Size / InitialSize; an absent InitialSize
		// counts as (1, 1, 1) (mesh-origin; notes/mesh.md "Placement in Studio"), and so does an
		// axis of a flat mesh no deeper than MESH_FLAT_EXTENT
		Geometry::MeshPart { initial_size, .. } => Affine3A::from_scale(part.size / Vec3::select(initial_size.cmpgt(Vec3::splat(MESH_FLAT_EXTENT)), *initial_size, Vec3::ONE)),
		Geometry::Union { mesh_data, initial_size, .. } => {
			let reference = if initial_size.min_element() > 1e-6 { *initial_size } else { (max - min).max(Vec3::splat(1e-6)) };
			// r-engine's REngineMesh lies in the part's own frame at its InitialSize (r_object_mesh's rengine.rs), not
			// centred on its bounds: centred, a union of a 4-stud cube and a 5-stud ball, whose frame is the cube's (its mesh
			// from -2 to 4 across), drew the ball a stud short of where Studio shows it (3d-surface/audit-unions/2026-12-18-180603-99eb75)
			let own_frame = mesh_data.as_ref().is_some_and(|data| data.starts_with(b"RENGMESH"));
			let center = if own_frame { Vec3::ZERO } else { (min + max) * 0.5 };
			Affine3A::from_scale(part.size / reference) * Affine3A::from_translation(-center)
		}
		Geometry::Special { mesh_type, scale, offset, .. } => {
			let scale = if *mesh_type == crate::scene::extract::mesh_type::HEAD { head_mesh(part, *scale).1 } else { *scale };
			Affine3A::from_translation(*offset) * Affine3A::from_scale(thin_mesh_scale(scale))
		}
		_ => Affine3A::IDENTITY,
	}
}

/// A Texture's tiles as the shader takes them, `(position + tiling.zw) / tiling.xy`: in studs, and on a classic head's mesh in its uv
/// (`mesh_uv`). A head's uv spans the head as it is drawn, [`HEAD_SCALE`] of its part's smaller horizontal extent and height times the
/// mesh's Scale. StudsPerTileU sizes the tiles along X and StudsPerTileV along Y where the Texture's Face spans that axis; along the
/// other axis (U of Right and Left, V of Top and Bottom) a tile is one stud. The offsets move the image by their share of a tile on
/// every face. Recorded with our own automation tool (studio-automation ro-issues-1223/heads, two takes in fresh sessions): 12
/// sizes and four Scales, nine tilings on each of the six faces, seen from the front, side, above and below; the head's extents fit
/// 0.80 and 0.79 studs on a 1-stud head, 1.60 and 0.785 at 4 x 1 x 2, 1.00 and 0.99 at Scale 1.25.
#[doc(hidden)]
pub fn decal_tiling(part: &Part, face: u32, tiles: &crate::scene::Tiling, mesh_uv: bool) -> [f32; 4] {
	let studs = [tiles.studs_per_tile_u, tiles.studs_per_tile_v];
	let offset = [tiles.offset_studs_u, tiles.offset_studs_v];
	if !mesh_uv {
		return [studs[0], studs[1], offset[0], offset[1]];
	}
	let scale = if let Geometry::Special { scale, .. } = &part.geometry { scale.abs() } else { Vec3::ONE };
	let size = part.size * scale * HEAD_SCALE;
	let extent = [size.x.min(size.z).max(1e-4), size.y.max(1e-4)];
	let one_stud = [matches!(face, 0 | 3), matches!(face, 1 | 4)];
	let period = std::array::from_fn::<f32, 2, _>(|axis| if one_stud[axis] { 1.0 } else { studs[axis] } / extent[axis]);
	[period[0], period[1], offset[0] / studs[0].max(1e-3) * period[0], offset[1] / studs[1].max(1e-3) * period[1]]
}

/// Keep the same source, cache key and geometry in cold and prewarmed draws.
#[doc(hidden)]
pub enum MeshVariant {
	Original,
	Lod(usize),
	HeadInset(f32),
}

impl MeshVariant {
	#[doc(hidden)]
	pub fn source(uri: &str) -> Result<(&str, Self)> {
		if let Some((source, level)) = uri.rsplit_once("#lod=") {
			return Ok((source, Self::Lod(level.parse().with_context(|| format!("{uri}: #lod= takes a level number"))?)));
		}
		if let Some(value) = uri.strip_prefix(HEAD_MESH).and_then(|suffix| suffix.strip_prefix("#inset="))
			&& let Ok(inset) = value.parse::<f32>()
			&& inset > 0.0
			&& inset <= MAX_HEAD_INSET
		{
			return Ok((HEAD_MESH, Self::HeadInset(inset)));
		}
		Ok((uri, Self::Original))
	}

	#[doc(hidden)]
	pub fn geometry(self, mut mesh: r_object_mesh::Mesh) -> geometry::CpuMesh {
		match self {
			Self::Lod(level) if level > 0 && !mesh.lods.is_empty() => {
				mesh.lods = vec![mesh.lods[level.min(mesh.lods.len() - 1)].clone()];
			}
			Self::HeadInset(inset) => {
				for [_, y, _] in &mut mesh.positions {
					*y = y.signum() * (y.abs() - inset).max(0.0);
				}
			}
			_ => {}
		}
		geometry::from_mesh(&mesh)
	}
}
#[doc(hidden)]
pub const TEX_MATERIAL: u32 = 16;
#[doc(hidden)]
pub const TEX_DECAL: u32 = 1024;
#[doc(hidden)]
pub const TEX_DECAL_TILED: u32 = 2048;

#[doc(hidden)]
pub const TEX_DECAL_MESH_UV: u32 = 32768;
#[doc(hidden)]
pub const TEX_DECAL_FACE_ONLY: u32 = 4194304;
/// Studio's wang index: per cell of a Wang-tiled material (pre-2022), the atlas cell to show.
#[doc(hidden)]
pub const WANG_INDEX: &str = "rbxasset://textures/wangIndex.dds";
/// The key of a union's mesh in the cache: one for every SmoothingAngle it is drawn at.
#[doc(hidden)]
pub fn smoothed_key(key: String, smoothing: f32) -> String {
	if smoothing > 0.0 { format!("{key}#smooth={smoothing}") } else { key }
}
/// Smooths a union's normals at its SmoothingAngle, and says so when some of it could only be smoothed roughly.
#[doc(hidden)]
pub fn smooth_union(mesh: &mut r_object_mesh::Mesh, smoothing: f32, key: &str) {
	let rough = mesh.smooth(smoothing);
	if rough > 0 {
		eprintln!("r-object: {key}: more surfaces meet at {rough} of its points than are smoothed exactly, so its SmoothingAngle is approximate there");
	}
}

// For projection box B, the shader takes normals through B^-1 B^-T (up to positive
// per-axis input scales). Skew mixes axes and can turn a zero component towards a face.
// Bound each cross term of B^T B relative to both diagonals, leaving room for f32
// error below decal_left_out's 1e-3 cutoff. Reflections also keep perpendicular axes.
#[doc(hidden)]
pub fn decal_box_preserves_normal_signs(projection_box: &Affine3A) -> bool {
	let m = projection_box.matrix3;
	let (x, y, z) = (m.x_axis, m.y_axis, m.z_axis);
	let lengths = Vec3::new(x.length_squared(), y.length_squared(), z.length_squared());
	lengths.is_finite()
		&& lengths.min_element() > 0.0
		// Keep the 30:1 limit in world space too, allowing for rounding a rotation.
		&& lengths.max_element() <= 30.0 * 30.0 * (1.0 + 16.0 * f32::EPSILON) * lengths.min_element()
		&& x.dot(y).abs() <= 1e-4 * lengths.x.min(lengths.y)
		&& y.dot(z).abs() <= 1e-4 * lengths.y.min(lengths.z)
		&& z.dot(x).abs() <= 1e-4 * lengths.z.min(lengths.x)
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
#[doc(hidden)]
pub struct MaterialKey {
	#[doc(hidden)]
	pub color: Option<String>,
	#[doc(hidden)]
	pub normal: Option<String>,
	#[doc(hidden)]
	pub metalness: Option<String>,
	#[doc(hidden)]
	pub roughness: Option<String>,
	#[doc(hidden)]
	pub emissive: Option<String>,
	/// Sampled clamped at the image's edges (a Decal's: Studio's does not repeat, decal-shapes),
	/// else repeating
	#[doc(hidden)]
	pub clamped: bool,
}

impl MaterialKey {
	/// Its textures, each with the use it loads for.
	#[doc(hidden)]
	pub fn textures(&self) -> impl Iterator<Item = (&str, TextureUse)> {
		[(&self.color, TextureUse::Color), (&self.normal, TextureUse::Normal), (&self.metalness, TextureUse::Scalar), (&self.roughness, TextureUse::Scalar), (&self.emissive, TextureUse::Color)]
			.into_iter()
			.filter_map(|(uri, usage)| uri.as_deref().map(|uri| (uri, usage)))
	}

	/// The key its binding is kept by: each local file's URI with its file's stamp ([`content_key`]),
	/// so an image rewritten under its path is another material's.
	#[doc(hidden)]
	pub fn stamped(&self) -> std::borrow::Cow<'_, MaterialKey> {
		if !self.textures().any(|(uri, _)| names_local_file(uri)) {
			return std::borrow::Cow::Borrowed(self);
		}
		let stamp = |uri: &Option<String>| uri.as_deref().map(content_key);
		std::borrow::Cow::Owned(MaterialKey { color: stamp(&self.color), normal: stamp(&self.normal), metalness: stamp(&self.metalness), roughness: stamp(&self.roughness), emissive: stamp(&self.emissive), clamped: self.clamped })
	}
}

/// A part's textures and how they apply.
#[doc(hidden)]
pub struct PartMaterial {
	#[doc(hidden)]
	pub streaming: bool,
	#[doc(hidden)]
	pub key: MaterialKey,
	#[doc(hidden)]
	pub flags: u32,
	#[doc(hidden)]
	pub params: MaterialParams,
	/// Material textures: studs per tile; their emission (linear) at full mask.
	#[doc(hidden)]
	pub studs_per_tile: f32,
	#[doc(hidden)]
	pub emissive: Vec3,
	/// Material textures: an offset in tiles (the random per-part shift of some materials).
	#[doc(hidden)]
	pub offset: [f32; 2],
	/// The Organic pattern: its noise's offset (noise uv) and frequency (noise uv per tile).
	#[doc(hidden)]
	pub noise_offset: [f32; 2],
	#[doc(hidden)]
	pub noise_frequency: f32,
	/// How strongly the material normal map tilts the surface (built-in packs; 1 as stored), and its
	/// falloff: (the view depth from which it holds, the power of depth / that depth it follows nearer).
	#[doc(hidden)]
	pub normal_strength: f32,
	#[doc(hidden)]
	pub normal_falloff: (f32, f32),
	/// The part colour's level (render::materials::color_level: 2022 DiamondPlate's, drawn without its colour map); 1
	/// elsewhere.
	#[doc(hidden)]
	pub albedo: f32,
	/// What the material makes of the part's colour as stored, c: the first + the second c (render::materials::own_color)
	#[doc(hidden)]
	pub own_color: [f32; 2],
	/// Material textures: the colour map's far tiling (far tiles per tile, 0: none; negative: the normal map's) and 1 / the
	/// view depth where it has taken over (render::materials::FarTiling).
	#[doc(hidden)]
	pub far: [f32; 2],
	/// A pre-2022 material's detail normal map (render::materials::DetailNormal)
	#[doc(hidden)]
	pub detail: Option<materials::DetailNormal>,
	/// Provenance of any local TexturePack files read while resolving this material (empty when no
	/// local pack was read).
	#[doc(hidden)]
	pub pack_proofs: Vec<(String, resources::StampProof)>,
	/// The part shows a MaterialVariant, its own or its base material's override, in place of the built-in material: a
	/// Plastic one draws no surface types then, its studs neither (Studio's edit view,
	/// 3d-surface/audit-material-variants/2026-12-19-182044-061865: three Plastic blocks of a variant and one under
	/// SetBaseMaterialOverride, each with TopSurface Studs, all smooth).
	#[doc(hidden)]
	pub varied: bool,
}

/// Distinct vertex position count in LOD0, matching `crate::cost::meshes::stats_of` (`OCCLUDER_POSITIONS` early-out).
#[doc(hidden)]
pub fn lod0_distinct_positions(cpu: &geometry::CpuMesh) -> u32 {
	let range = cpu.lods.first().cloned().unwrap_or(0..cpu.indices.len() as u32);
	let slice = &cpu.indices[range.start as usize..range.end.min(cpu.indices.len() as u32) as usize];
	let mut seen: std::collections::HashSet<[u32; 3], foldhash::fast::RandomState> = std::collections::HashSet::default();
	for &idx in slice {
		let p = cpu.vertices.get(idx as usize).map_or([0.0; 3], |v| v.position);
		seen.insert([p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]);
		if seen.len() > crate::cost::meshes::OCCLUDER_POSITIONS as usize {
			return u32::MAX;
		}
	}
	seen.len() as u32
}

/// A material's bind group with the textures it binds. Draws hold it and so the textures, which the
/// texture cache keeps while they are held (`Cache::shrink_to`): a part prepared after a scene's
/// textures passed the cache's budget finds its material and textures rather than loading second
/// copies (a map under a 32 MB texture cache held 3.3 GB of GPU memory so). The material map
/// only points at it, so nothing outlives the draws that use it (kept for good, materials held
/// dropped textures past the cache's budget: a sweep of 180 batches of effects in one process
/// reached 6.8 GB).
///
/// Its maps may hold only their coarser levels (render::residency): each view reads what it needs of
/// them first and takes its bind group then ([`Renderer::material_group`]), made again when they hold
/// more than when it was made.
#[doc(hidden)]
pub struct MaterialBinding {
	/// Colour, normal, metalness, roughness, emissive (`None`: none, or one that did not load)
	#[doc(hidden)]
	pub maps: [Option<Arc<GpuTexture>>; 5],
	#[doc(hidden)]
	pub clamped: bool,
	/// The maps' full sizes and residency slots (mesh.wgsl MaterialInfo)
	#[doc(hidden)]
	pub info: wgpu::Buffer,
	/// The sampler and `info`, for the residency feedback
	#[doc(hidden)]
	pub feedback: wgpu::BindGroup,
	/// The bind group last made, and the levels each map held then
	#[doc(hidden)]
	pub group: Mutex<Option<([u32; 5], wgpu::BindGroup)>>,
}

/// Whether a part without a texture of its own shows its Material's maps: all do but one drawn by a SpecialMesh of MeshType FileMesh
/// or Head, or of one that draws nothing. The other MeshTypes, a BlockMesh and a CylinderMesh (turned its own way:
/// geometry::cylinder_mesh) show them tiled in studs over the shape as drawn, whatever Scale and Size make it that large
/// (render::recorded_mesh_material_tests).
#[doc(hidden)]
pub fn shows_material(part: &Part) -> bool {
	use crate::scene::extract::mesh_type::{FILE_MESH, HEAD, draws_nothing};

	!matches!(part.geometry, Geometry::Special { mesh_type: FILE_MESH | HEAD, .. }) && !draws_nothing(&part.geometry)
}

/// A part's draw: which mesh and index range, its instance slot and material bind group.
#[derive(Clone)]
#[doc(hidden)]
pub struct DrawItem {
	#[doc(hidden)]
	pub mesh: Arc<GpuMesh>,
	#[doc(hidden)]
	pub indices: Range<u32>,
	/// A decal's: the runs of `indices` it can draw on, drawn instead of them all
	/// ([`decal_runs`]; `None`: all of them)
	#[doc(hidden)]
	pub runs: Option<Arc<[Range<u32>]>>,
	#[doc(hidden)]
	pub instance: u32,
	#[doc(hidden)]
	pub material: Arc<MaterialBinding>,
	#[doc(hidden)]
	pub transparent: bool,
	#[doc(hidden)]
	pub double_sided: bool,
	#[doc(hidden)]
	pub casts_shadow: bool,
	/// Shadows local lights with Shadows (as the sun: `scene::casts_shadow`)
	#[doc(hidden)]
	pub casts_light_shadow: bool,
	/// Its shadows (the sun's and local lights') only where its colour map's alpha times its opacity is
	/// over the cut (a SurfaceAppearance in AlphaMode Transparency: `fs_shadow_cutout`)
	#[doc(hidden)]
	pub shadow_cutout: bool,
	/// Its part's place ([`sort_point`]): the world cell it draws in (`prepared::draw_order`) and, unless `file_mesh`, its depth
	/// among what blends
	#[doc(hidden)]
	pub center: Vec3,
	/// A SpecialMesh's of type FileMesh or a Decal's on one: blends by where its mesh is ([`DrawItem::blend_point`])
	#[doc(hidden)]
	pub file_mesh: bool,
	/// A sphere round what it draws, in world space (which sun cascades it can shadow)
	#[doc(hidden)]
	pub bound: (Vec3, f32),
	/// The posed mesh vertices in world space, for clip-volume culling.
	#[doc(hidden)]
	pub drawn_bounds: culling::Bounds,
	/// The vertex shader expands this tube to a pixel width that can exceed its posed bounds.
	#[doc(hidden)]
	pub line_handle: bool,
	/// A SelectionSphere's outline (`Key::BallOutline`)
	#[doc(hidden)]
	pub ball_outline: bool,
	/// A ball in world space none of its triangles enters (its mesh's [`GpuMesh::hollow`] placed:
	/// [`culling::hollow_in`]; radius 0: none): a local light whose shadow faces all lie inside it draws none of it
	/// (kept_shadows)
	#[doc(hidden)]
	pub hollow: (Vec3, f32),
	/// A Decal / Texture over its part (drawn after the opaque parts, in `decal_order`)
	#[doc(hidden)]
	pub decal: bool,
	/// ForceField: reads the opaque scene's depth (its contact glow)
	#[doc(hidden)]
	pub forcefield: bool,
	/// A transparent part that also writes depth where it is opaque (`fs_cutout_depth`)
	#[doc(hidden)]
	pub write_depth: bool,
	/// A cut-out by its SurfaceAppearance: its colour map's alpha cuts its Highlight and what it hides of others'
	/// ([`highlights::Cutouts`]). Not one by its MaterialVariant's AlphaMode: a Highlight covers that part whole
	#[doc(hidden)]
	pub cuts_highlight: bool,
	/// Glass with Transparency: tints what is behind it (`fs_glass_multiply`, then `fs_glass_add`); see-through water too
	#[doc(hidden)]
	pub glass: bool,
	/// The terrain's water, drawn by entries of its own (`Key::Water` where `glass`, else `Key::WaterOpaque`)
	#[doc(hidden)]
	pub water: bool,
	/// Water at a WaterTransparency of 0 that is `transparent` and `glass` for its mirror alone: it reads the opaque scene, which the pass
	/// after it has. A view at a level that mirrors nothing draws it with the opaque parts (levels::for_view)
	#[doc(hidden)]
	pub water_mirrors: bool,
	/// Water with WaterReflectance > 0 (opaque or transparent) that can mirror opaque parts
	#[doc(hidden)]
	pub water_reflects: bool,
	/// See-through Glass under a SurfaceAppearance: blends as Plastic does, but before the Glass and
	/// everything else that blends, and writes no depth, so what is behind it draws over it too
	#[doc(hidden)]
	pub with_glass: bool,
	/// An adornment's piece: it and the see-through parts at its distance draw the larger first (`submit_views`)
	#[doc(hidden)]
	pub by_size: bool,
	/// A character's part or a Decal on one (`drawn_last`): see-through, it draws after everything else that blends
	#[doc(hidden)]
	pub drawn_last: bool,
	/// (part index, ZIndex, decal index): decals of one part in ZIndex order, and of see-through parts at one distance too
	#[doc(hidden)]
	pub decal_order: (u32, i32, u32),
	/// An invisible part a Highlight covers, drawn only into the Highlights' mask, or a shadow-only
	/// part, drawn only into the shadow maps
	#[doc(hidden)]
	pub highlight_only: bool,
	/// Drawn over the world without a depth test, in this order.
	#[doc(hidden)]
	pub on_top: Option<i32>,
	/// Drawn over the finished picture instead of with the world (`Pipelines::finished`).
	#[doc(hidden)]
	pub finished: bool,
	/// Drawn into the ambient occlusion's depth and normals when opaque (not a joint's pin and disc:
	/// [`Renderer::push_joints`])
	#[doc(hidden)]
	pub occludes: bool,
	/// Eligible for the lean mobile opaque pipeline (`fs_opaque_simple`).
	#[doc(hidden)]
	pub simple_opaque: bool,
}

impl DrawItem {
	/// The point it sorts by among what blends, before PART_SORT_BACK, and takes its far blur by. A FileMesh's is the middle of the
	/// box round its mesh, as its Scale and Offset draw it, however far its part is, where opaque ones in one plane still go by
	/// `center` (recorded_mesh_sort_tests.rs).
	#[doc(hidden)]
	#[inline]
	pub fn blend_point(&self) -> Vec3 {
		if self.file_mesh { self.drawn_bounds.center_extent().0 } else { self.center }
	}

	/// The same draw: the same mesh, material and decal runs, and every other field the same bits
	/// (prepared::Layout::difference).
	#[doc(hidden)]
	pub fn same(&self, other: &DrawItem) -> bool {
		let runs = match (&self.runs, &other.runs) {
			(None, None) => true,
			(Some(a), Some(b)) => a[..] == b[..],
			_ => false,
		};
		Arc::ptr_eq(&self.mesh, &other.mesh)
			&& Arc::ptr_eq(&self.material, &other.material)
			&& runs
			&& self.indices == other.indices
			&& self.instance == other.instance
			&& (self.transparent, self.double_sided, self.casts_shadow, self.casts_light_shadow, self.shadow_cutout, self.decal, self.forcefield, self.write_depth, self.glass, self.highlight_only, self.occludes, self.simple_opaque)
				== (other.transparent, other.double_sided, other.casts_shadow, other.casts_light_shadow, other.shadow_cutout, other.decal, other.forcefield, other.write_depth, other.glass, other.highlight_only, other.occludes, other.simple_opaque)
			&& self.cuts_highlight == other.cuts_highlight
			&& self.with_glass == other.with_glass
			&& self.by_size == other.by_size
			&& self.drawn_last == other.drawn_last
			&& self.water == other.water
			&& self.water_mirrors == other.water_mirrors
			&& self.water_reflects == other.water_reflects
			&& self.on_top == other.on_top
			&& self.finished == other.finished
			&& self.center.to_array().map(f32::to_bits) == other.center.to_array().map(f32::to_bits)
			&& self.file_mesh == other.file_mesh
			&& self.bound.0.to_array().map(f32::to_bits) == other.bound.0.to_array().map(f32::to_bits)
			&& self.bound.1.to_bits() == other.bound.1.to_bits()
			&& self.drawn_bounds == other.drawn_bounds
			&& self.line_handle == other.line_handle
			&& self.ball_outline == other.ball_outline
			&& self.hollow.0.to_array().map(f32::to_bits) == other.hollow.0.to_array().map(f32::to_bits)
			&& self.hollow.1.to_bits() == other.hollow.1.to_bits()
			&& self.decal_order == other.decal_order
	}

	/// Its triangles for `instance` on a pass whose pipeline, buffers and groups are set: a decal's
	/// runs, else its whole range.
	#[doc(hidden)]
	pub fn draw_indexed(&self, pass: &mut wgpu::RenderPass<'_>) {
		match &self.runs {
			Some(runs) => {
				for run in runs.iter() {
					pass.draw_indexed(run.clone(), 0, self.instance..self.instance + 1);
				}
			}
			None => pass.draw_indexed(self.indices.clone(), 0, self.instance..self.instance + 1),
		}
	}

	/// Bones can move a caster entirely outside the bind pose, even with its sphere doubled.
	#[doc(hidden)]
	pub fn shadow_bound(&self) -> (Vec3, f32) {
		if self.mesh.bind.is_some() { self.drawn_bounds.sphere() } else { self.bound }
	}

	#[doc(hidden)]
	pub fn shadows_light(&self, origin: Vec3, reach: f32) -> bool {
		if !self.casts_light_shadow {
			return false;
		}
		let (center, radius) = self.shadow_bound();
		center.distance(origin) <= reach + radius * 2.0
	}

	#[doc(hidden)]
	#[inline]
	pub fn in_frustum(&self, frustum: &culling::Frustum) -> bool {
		// a part a view's levels of detail leave out (render::levels) draws nothing anywhere
		if self.indices.is_empty() && self.mesh.lods.first().is_some_and(|indices| !indices.is_empty()) {
			return false;
		}
		frustum.intersects(self.drawn_bounds) || !self.bounded()
	}

	/// View-selected lower levels can reach beyond the finest level (render::levels).
	/// A manually forced lower level has no such adjustment.
	#[doc(hidden)]
	#[inline]
	pub fn bounded(&self) -> bool {
		if self.line_handle {
			return false;
		}
		self.mesh.lods.first() == Some(&self.indices)
			|| (self.mesh.bind.is_none()
				&& self.mesh.lods.contains(&self.indices)
				&& (self.mesh.lod_bounds.is_none() || self.indices != draw_lod(&self.mesh)))
	}
}

/// Which kinds of pipelines a view's passes draw a set of parts with, by side (single-sided, double-sided),
/// as the passes choose their draws: the opaque parts, those the occlusion draws, the parts drawn by
/// coverage, those that write depth where their texels are opaque, Glass, the parts that blend and those of
/// them that write their depth first; decals by whether they are on a posed skinned mesh.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub struct DrawFamilies {
	#[doc(hidden)]
	pub opaque: [bool; 2],
	/// of the opaque parts, those `fs_opaque_simple` can draw ([`is_simple_opaque`]), and the rest
	#[doc(hidden)]
	pub simple_opaque: [bool; 2],
	#[doc(hidden)]
	pub full_opaque: [bool; 2],
	/// of the opaque parts, the water
	#[doc(hidden)]
	pub water_opaque: [bool; 2],
	#[doc(hidden)]
	pub occluding: [bool; 2],
	#[doc(hidden)]
	pub covered: [bool; 2],
	#[doc(hidden)]
	pub cutouts: [bool; 2],
	#[doc(hidden)]
	pub glass: [bool; 2],
	/// see-through water, not among `glass`
	#[doc(hidden)]
	pub water: [bool; 2],
	#[doc(hidden)]
	pub blended: [bool; 2],
	#[doc(hidden)]
	pub blended_depth: [bool; 2],
	#[doc(hidden)]
	pub decals: [bool; 2],
}

impl DrawFamilies {
	/// Those of `draws` in a view that draws by coverage (2 or 4 samples) or not.
	#[doc(hidden)]
	pub fn of<'a>(draws: impl Iterator<Item = &'a DrawItem>, coverage: bool) -> Self {
		let mut families = Self::default();
		for draw in draws {
			let side = draw.double_sided as usize;
			families.cutouts[side] |= draw.write_depth;
			families.covered[side] |= coverage && draw.write_depth && !draw.highlight_only;
			if draw.decal {
				families.decals[draw.mesh.bind.is_some() as usize] |= !draw.transparent;
			} else if !draw.transparent {
				families.opaque[side] = true;
				families.simple_opaque[side] |= draw.simple_opaque;
				families.full_opaque[side] |= !draw.simple_opaque && !draw.water;
				families.water_opaque[side] |= draw.water;
				families.occluding[side] |= draw.occludes;
			} else if (!draw.highlight_only || draw.glass) && !(coverage && draw.write_depth) {
				families.glass[side] |= draw.glass && !draw.water;
				families.water[side] |= draw.glass && draw.water;
				families.blended[side] |= !draw.glass;
				families.blended_depth[side] |= !draw.glass && draw.write_depth;
			}
		}
		families
	}

	/// The main pass's pipelines for them, and the opaque parts' depth's when the view draws it (`scene_depth`);
	/// `lean_opaque`: the opaque parts it can draw with `fs_opaque_simple` do ([`LeanView`]).
	#[doc(hidden)]
	pub fn keys(&self, samples: u32, scene_depth: bool, lean_opaque: bool, keys: &mut Vec<Key>) {
		// (`flag`: the double-sided parts', or the decals' on posed skinned meshes)
		for (index, flag) in [false, true].into_iter().enumerate() {
			let depth_cutout = if samples > 1 { Key::SceneDepthCoverage(flag) } else { Key::SceneDepthCutout(flag) };
			let (simple, full) = if lean_opaque { (self.simple_opaque[index], self.full_opaque[index]) } else { (false, self.simple_opaque[index] || self.full_opaque[index]) };
			let of_side = [
				(full, Key::Opaque(samples, flag)),
				(simple, Key::OpaqueSimple(samples, flag)),
				(self.covered[index], Key::Coverage(samples, flag)),
				(self.water_opaque[index], Key::WaterOpaque(samples, false)),
				(flag && self.water_opaque[index], Key::WaterOpaqueBack(samples)),
				(self.glass[index], Key::Glass(samples, flag)),
				(self.water[index], Key::Water(samples, false)),
				(flag && self.water[index], Key::WaterBack(samples)),
				(self.blended[index], Key::Transparent(samples, flag)),
				(self.blended_depth[index], Key::CutoutDepth(samples, flag)),
				(self.decals[index], Key::Decal(samples, flag)),
				(scene_depth && self.opaque[index], Key::SceneDepth(flag)),
				(scene_depth && self.cutouts[index], depth_cutout),
			];
			keys.extend(of_side.into_iter().filter(|(drawn, _)| *drawn).map(|(_, key)| key));
		}
	}
}

/// What [`Renderer::make_pipelines_apart`] makes: the slowest first, as they are what a first frame waits for.
#[doc(hidden)]
pub fn keys_apart(scene: Option<&crate::scene::Scene>, samples: u32) -> Vec<Key> {
	let Some(scene) = scene else {
		return vec![
			Key::Opaque(samples, false),
			Key::Sky(samples),
			Key::Resolve,
			Key::SunDepth,
			Key::SunDepthFront,
			Key::SunMoments,
			Key::SunMomentsArray,
			Key::SunBlur,
			Key::SceneDepth(false),
			if samples > 1 { Key::AoPrepassSamples(false) } else { Key::AoPrepass(false) },
			Key::AoResolve,
			Key::AoHalf,
			Key::Ao,
			Key::AoBlur,
			Key::AoUp,
			Key::BloomExtract,
			Key::BloomDown,
			Key::BloomUp,
		];
	};
	let mut keys = Vec::new();
	for part in scene.parts.iter().filter(|part| !part.shadow_only) {
		let side = part.double_sided;
		if part.transparency >= 1.0 {
			// (its decals show all the same)
		} else if part.transparency > 0.0 {
			keys.push(if part.material == materials::GLASS { Key::Glass(samples, side) } else { Key::Transparent(samples, side) });
		} else if side {
			keys.extend([Key::Opaque(samples, true), Key::SceneDepth(true), if samples > 1 { Key::AoPrepassSamples(true) } else { Key::AoPrepass(true) }]);
		}
		if !part.decals.is_empty() {
			keys.push(Key::Decal(samples, part.skeleton.is_some()));
		}
	}
	keys
}

/// A thread pool for parallel work inside cache loaders (see [`Renderer::environment`]).
#[doc(hidden)]
pub fn inner_pool() -> &'static rayon::ThreadPool {
	INNER_POOL.get_or_init(|| {
		let pool = rayon::ThreadPoolBuilder::new().num_threads(crate::worker_threads()).thread_name(|index| format!("r-object-inner-{index}"));
		// (a browser build's one thread is the pool: crate::render::in_draw::inner_pool)
		let pool = if cfg!(target_arch = "wasm32") { pool.num_threads(1).use_current_thread() } else { pool };
		pool.build().expect("inner thread pool")
	})
}

/// Studio's light grid (render::lightgrid); `R_OBJECT_NO_LIGHT_GRID` leaves it open everywhere
/// (decomposing renders).
#[doc(hidden)]
pub fn light_grid_enabled() -> bool {
	static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*ENABLED.get_or_init(|| std::env::var("R_OBJECT_NO_LIGHT_GRID").is_err())
}

/// How far a PointLight's six shadow faces see from their middle to a side: the tangent of 46.5°.
///
/// Measured with our own automation tool (studio-automation, Studio 0.751; 3d-light/lane-point-shadow-texels-020 and -035: 29 lamps before a
/// wall, the shadows of 580 boards): its map is 128, 256 or 384 texels a side ([`light_shadow_side`]) of one depth each, and the light's place
/// counts rounded to whole texels along the face's two axes, a texel as wide as it is 1 stud from the light ([`light_shadow_matrices_at`]).
/// So all but 2 of the 105 rows of edges in the first fall on the right texel; with the texels 0.03 % wider or narrower a third of them do not. A
/// SpotLight's one face of up to 120° sees exactly its Angle, with the same texels and rounding (lane-spot-shadow-texels-160, Angles 30, 60,
/// 90 and 120), and so does a SurfaceLight's from its point behind the face ([`shadow_width`]).
#[doc(hidden)]
pub const POINT_SHADOW_ACROSS: f32 = 1.053_780_1;
/// From this distance surfaces start taking the lights' voxels (common.wgsl LOCAL_LIGHT_FAR_START)
#[doc(hidden)]
pub const LOCAL_LIGHT_FAR_START: f32 = 580.0;

/// Where a shadowed light's maps are drawn from: its origin (a SurfaceLight's apex behind its face),
/// how far they reach, and for a SpotLight or SurfaceLight of Angle up to 120 the one face aimed down its direction:
/// (direction, the tangent of half its angle; 0 for six faces) and its near plane; `face`: how far
/// along that direction a SurfaceLight's face lies from the origin (0 for other lights), behind which
/// nothing casts its shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct ShadowLight {
	#[doc(hidden)]
	pub origin: Vec3,
	#[doc(hidden)]
	pub reach: f32,
	#[doc(hidden)]
	pub aim: Vec4,
	#[doc(hidden)]
	pub near: f32,
	#[doc(hidden)]
	pub face: f32,
	/// What its moments' depth goes over: its Range (LightData extra.y), a SurfaceLight's from its origin
	#[doc(hidden)]
	pub range: f32,
	/// The texels a side of its own map ([`light_shadow_side`])
	#[doc(hidden)]
	pub side: u32,
	/// How wide the blur of its shadows is, in the tangent of its faces ([`shadow_width`])
	#[doc(hidden)]
	pub blur: f32,
	/// How far its maps see from their middle to a side, in the tangent of its faces ([`lay_out_light_shadows`])
	#[doc(hidden)]
	pub across: f32,
}

impl ShadowLight {
	/// The width of its texels, in the tangent of its faces
	#[doc(hidden)]
	pub fn texel(&self) -> f32 {
		2.0 * if self.aim.w > 0.0 { self.aim.w } else { POINT_SHADOW_ACROSS } / self.side as f32
	}

	/// The steps of its blur ([`blur_steps`])
	#[doc(hidden)]
	pub fn steps(&self) -> f32 {
		blur_steps(self.blur / self.texel())
	}

	/// How far each way that blur reaches, in its texels (shadow_blur.wgsl and point_shadow_moments.wgsl `point_shadow_reach`)
	#[doc(hidden)]
	pub fn reach_texels(&self) -> u32 {
		blur_reach(self.steps())
	}

	/// The faces its maps have: one aimed, or six about it
	#[doc(hidden)]
	pub fn faces(&self) -> u32 {
		if self.aim.w > 0.0 { 1 } else { 6 }
	}

	/// The plane behind which nothing casts its shadow, from its origin (xyz its normal, w how far along it: what is behind
	/// has dot(p, xyz) < w), for a SurfaceLight drawn with six faces; its aimed face's near plane lies on the face
	/// instead. All 0 where there is none.
	#[doc(hidden)]
	pub fn clip_plane(&self) -> Vec4 {
		if self.face > 0.0 && self.aim.w <= 0.0 { Vec4::from((self.aim.truncate(), self.face)) } else { Vec4::ZERO }
	}
}

/// The opacity of a part whose Transparency counts below 0 and past 1 (a ForceField, Glass a Highlight keeps): 1 less it, and none
/// where that is no finite number. A ForceField of Transparency -infinity shows nothing in Studio's Edit and casts its whole
/// shadow (an unmodified Studio 0.751, two passes), where infinity times the ForceField's share drew it solid.
#[doc(hidden)]
pub fn unclamped_opacity(transparency: f32) -> f32 {
	let opacity = 1.0 - transparency;
	if opacity.is_finite() { opacity } else { 0.0 }
}

/// The maps of a texture pack, as material texture URIs.
#[doc(hidden)]
pub fn pack_maps(pack: &TexturePack) -> [Option<String>; 5] {
	[pack.color.clone(), pack.normal.clone(), pack.metalness.clone(), pack.roughness.clone(), pack.emissive.clone()]
}

/// A content URI as the renderer's caches know it: a local file's URI with its length and modified
/// time appended, so a file rewritten under the same path is loaded again (the render service lives on
/// between jobs; r-object-assets re-reads such a file by the same stamp). Other URIs as they are.
/// Whether `uri` names a local file ([`content_key`] stamps its key with the file's).
#[doc(hidden)]
pub fn names_local_file(uri: &str) -> bool {
	if uri.starts_with(composite::KEY_PREFIX) {
		return composite::has_local_file(uri);
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return false;
	}
	matches!(r_object_assets::ContentId::parse(path), Ok(r_object_assets::ContentId::File(_)))
}

/// If `uri` (stripped of any `#fragment`) names a local file, takes its [`r_object_assets::FileSnapshot`].
#[doc(hidden)]
pub fn local_snapshot_for(uri: &str) -> Option<(std::path::PathBuf, r_object_assets::FileSnapshot)> {
	if uri.starts_with(composite::KEY_PREFIX) {
		return None;
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return None;
	}
	match r_object_assets::ContentId::parse(path) {
		Ok(r_object_assets::ContentId::File(file)) => r_object_assets::FileStamp::snapshot(&file).ok().map(|snap| (file, snap)),
		_ => None,
	}
}

#[doc(hidden)]
pub fn content_key(uri: &str) -> String {
	content_key_checked(uri).0
}

/// Like [`content_key`], also returning `true` when the file had to be hashed in full because its
/// volume provided no trusted OS change token.
#[doc(hidden)]
pub fn content_key_checked(uri: &str) -> (String, bool) {
	if uri.starts_with(composite::KEY_PREFIX) {
		let (keyed, untrusted) = composite::stamped_key_checked(uri);
		return (keyed, untrusted > 0);
	}
	let path = uri.split_once('#').map_or(uri, |(path, _)| path);
	// a URI with a scheme other than file: (rbxassetid://, a composite's key) names no
	// local file, and parsing a key no scheme matches looks for one on disk: 36,500 file probes in the
	// first frame of a 5,000-part map, 220 in every frame after it
	if let Some((scheme, _)) = path.split_once(':')
		&& scheme.len() > 1
		&& !scheme.contains(['/', '\\'])
		&& !scheme.eq_ignore_ascii_case("file")
	{
		return (uri.to_string(), false);
	}
	match r_object_assets::ContentId::parse(path) {
		Ok(r_object_assets::ContentId::File(file)) => match r_object_assets::FileStamp::of(&file) {
			Some(stamp) => (stamp.stamp_uri(uri), stamp.is_untrusted_hash()),
			None => (uri.to_string(), false),
		},
		_ => (uri.to_string(), false),
	}
}

/// The triangles a decal on `face` of a part can draw on ([`resources::DecalFaces`]), where its
/// mesh says and the part's transform keeps that exact: `None` (every triangle) for a decal
/// projected from a posed skinned mesh's bind pose, wrapped by the mesh's uv, or drawn at another
/// level (`R_OBJECT_TUNE_LOD`); for one through the part's box only where the mesh's transform `local`
/// is a positive scale and the projection box keeps normal signs, with aspect at most 30:1.
#[doc(hidden)]
pub fn decal_runs<'a>(mesh: &'a GpuMesh, local: &Affine3A, projection_box: &Affine3A, instance: &InstanceData) -> Option<&'a Arc<[Range<u32>]>> {
	let faces = mesh.decal_faces.as_ref()?;
	if mesh.bind.is_some() || mesh.lods.first() != Some(&draw_lod(mesh)) {
		return None;
	}
	let [_, flags, face, _] = instance.flags;
	if flags & TEX_DECAL_FACE_ONLY != 0 {
		return Some(&faces.code[face as usize]);
	}
	if flags & TEX_DECAL_MESH_UV != 0 {
		return None;
	}
	let m = local.matrix3;
	let diagonal = Vec3::new(m.x_axis.x, m.y_axis.y, m.z_axis.z);
	let off = [m.x_axis.y, m.x_axis.z, m.y_axis.x, m.y_axis.z, m.z_axis.x, m.z_axis.y];
	let scaled = off.iter().all(|&value| value == 0.0) && diagonal.min_element() > 0.0;
	let box_size = Vec3::from_slice(&instance.size);
	(scaled && box_size.min_element() > 0.0 && box_size.max_element() <= 30.0 * box_size.min_element() && decal_box_preserves_normal_signs(projection_box))
		.then_some(&faces.normal[face as usize])
}

/// The index range a mesh draws: LOD0, or `R_OBJECT_TUNE_LOD=<level>` while measuring Studio's LODs.
#[doc(hidden)]
pub fn draw_lod(mesh: &GpuMesh) -> Range<u32> {
	static TUNE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
	let level = TUNE.get_or_init(|| std::env::var("R_OBJECT_TUNE_LOD").ok().and_then(|value| value.parse::<usize>().ok())).unwrap_or(0);
	mesh.lods.get(level.min(mesh.lods.len().saturating_sub(1))).cloned().unwrap_or(0..0)
}

#[doc(hidden)]
pub fn transformed_bounds(transform: &Affine3A, (min, max): (Vec3, Vec3)) -> (Vec3, Vec3) {
	let mut low = Vec3::splat(f32::INFINITY);
	let mut high = Vec3::splat(f32::NEG_INFINITY);
	for index in 0..8 {
		let corner = Vec3::new(
			if index & 1 == 0 { min.x } else { max.x },
			if index & 2 == 0 { min.y } else { max.y },
			if index & 4 == 0 { min.z } else { max.z },
		);
		let point = transform.transform_point3(corner);
		low = low.min(point);
		high = high.max(point);
	}
	(low, high)
}

/// f32 → IEEE half (round to nearest, no denormal handling needed for colour data).
#[doc(hidden)]
pub fn half(value: f32) -> u16 {
	let bits = value.to_bits();
	let sign = ((bits >> 16) & 0x8000) as u16;
	let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
	let mantissa = bits & 0x7f_ffff;
	if exponent <= 0 {
		return sign;
	}
	if exponent >= 31 {
		return sign | 0x7c00;
	}
	// (added: a mantissa that rounds up to the next power of two carries into the exponent)
	let rounded = ((exponent as u32) << 10) + ((mantissa + 0x1000) >> 13);
	sign | rounded.min(0x7bff) as u16
}
