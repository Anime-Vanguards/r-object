//! What the cost loop charges for each kind of work, in milliseconds of an average phone's frame,
//! and where each price comes from. Every price says whether it was measured, fitted to measurements,
//! anchored to one, or estimated; the analysis prints them with its numbers.
//!
//! The frame model is the one the maintainers' phone measurements use: frame = CPU work + 0.874 x the
//! render thread's waits for the GPU, the waits taken as the measured 5.65 ms times a piece's share of
//! the GPU's time (25.3 ms in the reference place). CPU-side prices (draw calls, parts, triangles) are
//! fitted to phone measurements that added and removed those in a large place and timed the frame;
//! GPU-side work (pixels shaded, blended layers, lights, post effects) is weighed in viewports of work
//! and charged through the waits.

use serde::Serialize;

/// How a price was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
	/// Read off a measurement directly.
	Measured,
	/// A least-squares fit to several measurements.
	Fitted,
	/// A relative weight scaled so that a measured total comes out.
	Anchored,
	/// Not measured: a stated assumption.
	Estimated,
	/// Not calibrated for this device preset (reported as null; see `fidelity` and `unmodeled`).
	Uncalibrated,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Price {
	pub key: &'static str,
	/// Numeric unit price, or `None` (`null` in JSON) when `basis == Basis::Uncalibrated`.
	pub value: Option<f64>,
	pub unit: &'static str,
	pub basis: Basis,
	pub source: &'static str,
}

/// Phone frame ms per draw call. Fitted with [`PART_MS`] and [`KILO_TRIANGLE_MS`] to 12 phone
/// measurements of a large place (parts, Roblox's draw and triangle counters, the phone's frame ms);
/// residuals up to 1.6 ms, so read it as about 10-20 us.
pub const DRAW_MS: f64 = 0.0158;
/// Phone frame ms per part in the place, drawn or not (culling and the render queue walk every one:
/// 1,937 parts no view drew, taken out, read -1.95 ms on their own). Fitted with [`DRAW_MS`].
pub const PART_MS: f64 = 0.000264;
/// Phone frame ms per 1,000 triangles drawn. Fitted with [`DRAW_MS`]; triangles are mostly GPU work that
/// phones rarely wait for (quartering a place's meshes moved no CPU scope).
pub const KILO_TRIANGLE_MS: f64 = 0.00217;
/// Frame ms per phone GPU ms: 0.874 x 5.65 ms of waits / 25.3 ms of GPU ("GPU waits by share").
pub const GPU_TO_FRAME: f64 = 0.874 * 5.65 / 25.3;
/// Phone GPU ms per viewport-unit of work (one viewport of opaque Plastic shaded once). Anchored: the
/// reference place's 16 player views on the phone preset average 10.14 units a view, set to the 4.3 ms
/// of phone GPU the live game loses when a full-screen window hides that place's map (25.3 -> 21.0 ms).
pub const GPU_MS_PER_UNIT: f64 = 4.3 / 10.14;
/// What a frame costs a desktop PC's CPU to render, in ms ([`Desktop`]): Stats.RenderCPUFrameTime of client 0.751 on one desktop PC at quality 21, read
/// 2026-12-24 to -29 (notes/cost.md "Desktop prices"). One fit gives what is drawn and what changes their prices, on the counts made here: 222 half seconds
/// of twelve recordings of a game played again in that client, up to 24 times each, 77 views of five maps (26 to 5,268 parts), 38 of nothing in them and,
/// each session at a pace of its own, 347 readings of the recordings held still with one kind of thing after another put in and out. The prices miss a half
/// second by 3.1 % at the median (68 % of them by 5 % at most, 94 % by 10 %) and a map's view by 3.2 %; with a half second's recording left out of the fit
/// they miss it by 4.8 % (51 % and 81 %). Triangles read nothing but in shadow maps.
///
/// What motion adds on top ([`super::motion`]), in a timeline alone, from `mover_ms` on, is part of that fit, held to what 1 to 200 of a kind cost in that
/// client when they changed every frame, in turn with the same held still, and the lamps' prices to readings of lamps put in and out over a floor
/// (notes/cost.md "What motion costs").
///
/// What interface adds, from `screens` on: read in that client with hundreds of a kind put in and out of a view of nothing in turn, and with the
/// ScreenGuis of a game ([`SCREENS`], [`REMAKE`]; notes/cost.md "What interface costs").
pub const DESKTOP: Desktop = Desktop {
	frame_ms: 1.04,
	sunlit_ms: 0.101,
	draw_ms: 0.000_946,
	part_ms: 0.000_057_2,
	group_ms: 0.000_639,
	emitter_ms: 0.001_76,
	idle_emitter_ms: 0.000_296,
	away_emitter_ms: 0.000_662,
	tested_ms: 0.146,
	occluder_kilo_position_ms: 0.002_86,
	particle_ms: 0.000_166,
	beam_ms: 0.005_95,
	mover_ms: 0.002_32,
	carried_ms: 0.002,
	shadow_kilo_triangle_ms: 0.000_147,
	shadow_draw_ms: 0.001_57,
	sun_part_ms: 0.000_023_5,
	lamp_draw_ms: 0.000_52,
	lamp_group_ms: 0.001_82,
	lamp_part_ms: 0.000_004_04,
	lamp_near_ms: 0.000_002_76,
	lamp_waiting_ms: 0.005_33,
	emitters_changed_ms: 0.208,
	emitter_changed_ms: 0.021_9,
	picture_changed_ms: 0.005_08,
	mesh_changed_ms: 0.004_71,
	faded_ms: 0.009_33,
	mesh_faded_ms: 0.014_5,
	resized_ms: 0.002_86,
	mesh_resized_ms: 0.008_69,
	recoloured_ms: 0.003_04,
	look_changed_ms: 0.009_76,
	emitter_came_ms: 0.004_61,
	screens: SCREENS,
	gui_ms: 0.000_7,
	gui_triangle_ms: 0.000_09,
	remake: REMAKE,
	name_ms: 0.002_5,
	viewport_ms: 0.010_6,
	viewport_changed_ms: 0.023,
	viewport_part_ms: 0.003_17,
	gui_changed_ms: 0.004_7,
};

/// What the ScreenGuis of a view cost a desktop PC's CPU at rest, in ms: one fit of what client 0.751 reads for 19 grids of 1 to 2,000 of a kind, for 36
/// different screens of a game at 1920 x 1080 and 1280 x 720, whole and one ScreenGui at a time, and for 59 stacks of six or twelve copies of those
/// (notes/cost.md "What interface costs"). The stacks, known to 5 %, come out 4.5 % off at the median, 43 of them within 10 % and .2 % off in all; the
/// grids 4.9 %; one copy of a screen, of which two readings lie 12 to 24 us apart, 11 %.
pub const SCREENS: Screens = Screens {
	view_ms: 0.023,
	gui_ms: 0.001_6,
	draw_ms: 0.000_15,
	first_ms: 0.000_7,
	again_ms: 0.000_074,
	rounded_ms: 0.000_295,
	gradient_ms: 0.000_45,
	plain_ms: 0.000_064_5,
	picture_ms: 0.000_146,
	letters_ms: 0.000_092,
	own_ms: 0.000_058,
	shadow_ms: 0.001_5,
};

/// The prices of what ScreenGuis draw ([`SCREENS`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Screens {
	/// A view in which any draws.
	pub view_ms: f64,
	/// Each that draws, in a draw of its own or in another's.
	pub gui_ms: f64,
	/// A draw, in place of [`Desktop::draw_ms`], and more of one with a look that none before it has, of whatever ScreenGui: pictures look alike by their file,
	/// letters all do, rounded corners by their size and radius, and what joins no other draw (a UIStroke, a CanvasGroup, a ViewportFrame) all alike too.
	pub draw_ms: f64,
	pub first_ms: f64,
	/// A draw that looks like one of the two before it.
	pub again_ms: f64,
	/// More of a draw with rounded corners, and of an object with a UIGradient.
	pub rounded_ms: f64,
	pub gradient_ms: f64,
	/// A triangle of a plain background, of a picture or a scroll bar, of a letter, and of what joins no other draw.
	pub plain_ms: f64,
	pub picture_ms: f64,
	pub letters_ms: f64,
	pub own_ms: f64,
	/// A UIShadow with all of its triangles.
	pub shadow_ms: f64,
}

/// What a ScreenGui holds and shows, as far as it costs the client to make it again (`super::gui_content`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuiContent {
	/// Objects outside the view or cut off by a clip, left out of the counts below.
	pub outside: u32,
	/// Of those visits, pictures with an image, before any slicing.
	pub outside_pictures: u32,
	/// Plain frames in a group under a Frame in which no direct child changed.
	pub steady_frames: u32,
	pub objects: u32,
	/// Those with GuiObjects in them.
	pub holders: u32,
	/// Shown backgrounds, pictures and texts, and the texts' glyphs.
	pub backgrounds: u32,
	pub pictures: u32,
	pub texts: u32,
	pub glyphs: u32,
	/// The UIStrokes of texts and the glyphs those draw, then the UIStrokes of anything else.
	pub text_strokes: u32,
	pub stroke_glyphs: u32,
	pub strokes: u32,
	pub gradients: u32,
	pub corners: u32,
	pub shadows: u32,
	/// The quads of sliced pictures past the first of each.
	pub slices: u32,
	/// Its share of the different looks ([`Screens::first_ms`]) among the draws of all that are made again in that frame: each look is shared by those that have it.
	pub looks: f64,
}

/// What each of a ScreenGui's [`GuiContent`] costs the CPU as the client makes it again, in ms ([`REMAKE`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Remake {
	/// A frame in which any ScreenGui is made again.
	pub frame_ms: f64,
	/// The ScreenGui itself, whatever it holds and whether or not it starts a draw.
	pub screen_ms: f64,
	/// Each kind it shows of pictures, texts, strokes round a frame, gradients, corners and shadows.
	pub kind_ms: f64,
	/// Each different look among the draws of all the ScreenGuis made again in a frame, however many of them have it.
	pub look_ms: f64,
	pub outside_ms: f64,
	pub outside_picture_ms: f64,
	pub object_ms: f64,
	pub holder_ms: f64,
	pub background_ms: f64,
	pub picture_ms: f64,
	pub text_ms: f64,
	pub glyph_ms: f64,
	pub text_stroke_ms: f64,
	pub stroke_glyph_ms: f64,
	pub stroke_ms: f64,
	pub gradient_ms: f64,
	pub corner_ms: f64,
	pub shadow_ms: f64,
	pub slice_ms: f64,
	/// How much more things of many kinds take together than each kind in a grid of its own.
	pub mixed: f64,
}

impl Remake {
	/// One ScreenGui's, without [`Remake::frame_ms`].
	pub fn ms(&self, content: &GuiContent) -> f64 {
		let held = [
			(self.object_ms, content.objects),
			(self.holder_ms, content.holders),
			(self.background_ms, content.backgrounds),
			(self.picture_ms, content.pictures),
			(self.text_ms, content.texts),
			(self.glyph_ms, content.glyphs),
			(self.text_stroke_ms, content.text_strokes),
			(self.stroke_glyph_ms, content.stroke_glyphs),
			(self.stroke_ms, content.strokes),
			(self.gradient_ms, content.gradients),
			(self.corner_ms, content.corners),
			(self.shadow_ms, content.shadows),
			(self.slice_ms, content.slices),
		];
		let sum = held.iter().map(|&(ms, count)| ms * f64::from(count)).sum::<f64>();
		// A background alone doesn't make a second kind. Neither do a text's own stroke or a picture's slices.
		let shown = [content.pictures, content.texts, content.strokes, content.gradients, content.corners, content.shadows];
		let kinds = shown.into_iter().filter(|&count| count > 0).count();
		let extra = if kinds >= 2 {
			// Five holders deep the mix costs much the same again. Leave out plain fills and the cost of the
			// holders past one per leaf when reckoning how much more the mix takes.
			let leaves = content.objects.saturating_sub(content.holders);
			let nested = f64::from(content.holders.saturating_sub(leaves)) * (self.object_ms + self.holder_ms);
			let full = (self.mixed - 1.0) * (sum - nested - f64::from(content.backgrounds) * self.background_ms);
			// Each occurrence outside the most frequent kind can break a run on either side.
			let counts = shown.map(f64::from);
			let minority = counts.iter().sum::<f64>() - counts.into_iter().fold(0.0, f64::max);
			full.min(2.0 * minority * self.kind_ms)
		} else if kinds == 0 {
			// A group of plain frames left together keeps the full price of those frames.
			(self.mixed - 1.0) * f64::from(content.steady_frames) * (self.object_ms + self.background_ms)
		} else {
			0.0
		};
		self.screen_ms + kinds as f64 * self.kind_ms + content.looks * self.look_ms + sum + extra
			+ f64::from(content.outside) * self.outside_ms + f64::from(content.outside_pictures) * self.outside_picture_ms
	}
}

/// What making a ScreenGui again costs a desktop PC's CPU: what each of a kind costs is from grids of 200 to 1,000 of it in client 0.751, in turn with the same at
/// rest; what the frame, each ScreenGui, each kind and look and their mix cost is one fit of 21 such grids, of 36 screens of a game, whole and one
/// ScreenGui at a time, and of 59 stacks of six or twelve copies of those (notes/cost.md "What interface costs"). The grids come out 2.8 % off at the
/// median, the stacks 5.4 %, 51 of them within 10 % and .6 % off in all, one copy of a screen 5.9 %.
pub const REMAKE: Remake = Remake { frame_ms: 0.025, screen_ms: 0.001_6, kind_ms: 0.002, look_ms: 0.001_2, outside_ms: 0.000_028, outside_picture_ms: 0.000_053, object_ms: 0.000_48, holder_ms: 0.000_31, background_ms: 0.000_05, picture_ms: 0.000_66, text_ms: 0.001_39, glyph_ms: 0.000_117, text_stroke_ms: 0.000_2, stroke_glyph_ms: 0.000_116, stroke_ms: 0.000_69, gradient_ms: 0.001_37, corner_ms: 0.000_47, shadow_ms: 0.000_73, slice_ms: 0.000_14, mixed: 1.26 };

/// A desktop PC's render CPU prices ([`DESKTOP`]).
#[derive(Clone, Copy, Debug)]
pub struct Desktop {
	/// Whatever is drawn.
	pub frame_ms: f64,
	/// More of a view under a sun or a moon that has shadows, drawn again or not.
	pub sunlit_ms: f64,
	/// A draw, whatever it draws.
	pub draw_ms: f64,
	/// A part in the place, drawn or not.
	pub part_ms: f64,
	/// The parts of one batch in one cell of the world ([`crate::lod::GROUP_CELL`]) that are in the view, however many, seen or hidden.
	pub group_ms: f64,
	/// An emitter in the view with particles, seen or hidden: occlusion takes its draw away, not the making of its particles.
	pub emitter_ms: f64,
	/// An emitter in the view without a particle at this moment, switched off or not.
	pub idle_emitter_ms: f64,
	/// An emitter that runs anywhere in the place without a particle in the view.
	pub away_emitter_ms: f64,
	/// Occlusion culling, by the root of the pixels it tests, in millions on a view 256 pixels wide, and for 1,000 vertex positions of the occluders it draws
	/// before that ([`super::OcclusionWork`]).
	pub tested_ms: f64,
	pub occluder_kilo_position_ms: f64,
	/// A particle of those with some.
	pub particle_ms: f64,
	/// A beam or a trail in the view, seen or hidden.
	pub beam_ms: f64,
	/// Each part that changed since the frame before, wherever it is, and each Decal or Texture on those.
	pub mover_ms: f64,
	pub carried_ms: f64,
	/// 1,000 triangles of shadow maps drawn again, whatever light's.
	pub shadow_kilo_triangle_ms: f64,
	/// A draw of a shadow map of the sun or moon that is drawn again, and each part of the groups that map holds, casting or not ([`super::motion::Skylit`]).
	pub shadow_draw_ms: f64,
	pub sun_part_ms: f64,
	/// A draw of a light's shadow map that is drawn again, one of the six of a PointLight; each group whose box that map meets, casting or not, and each part
	/// of those; each part that shows and each emitter near the light, met or not; and a light with a map due that waits for its turn
	/// ([`super::motion::Lit`]).
	pub lamp_draw_ms: f64,
	pub lamp_group_ms: f64,
	pub lamp_part_ms: f64,
	pub lamp_near_ms: f64,
	pub lamp_waiting_ms: f64,
	/// A frame in which any emitter changed, and each of them ([`super::motion::Change`]).
	pub emitters_changed_ms: f64,
	pub emitter_changed_ms: f64,
	pub picture_changed_ms: f64,
	pub mesh_changed_ms: f64,
	/// A part given another Transparency, on top of `mover_ms`.
	pub faded_ms: f64,
	/// A MeshPart given another Transparency.
	pub mesh_faded_ms: f64,
	/// A part and a MeshPart given another Size, and a part given another Color.
	pub resized_ms: f64,
	pub mesh_resized_ms: f64,
	pub recoloured_ms: f64,
	/// A SurfaceAppearance put in, taken out or changed for another.
	pub look_changed_ms: f64,
	/// An emitter that came into the world or left it.
	pub emitter_came_ms: f64,
	/// What the ScreenGuis draw.
	pub screens: Screens,
	/// A BillboardGui or SurfaceGui in the view.
	pub gui_ms: f64,
	/// A triangle of either, of a name or a health bar, but not one that softens the edge of what is turned.
	pub gui_triangle_ms: f64,
	/// A ScreenGui that draws with anything in it changed, made again whole ([`super::motion::guis_changed`]).
	pub remake: Remake,
	/// A Humanoid's name that draws, on top of its draw and triangles.
	pub name_ms: f64,
	/// A ViewportFrame a ScreenGui draws, whatever its world holds; one with anything of its world changed, and each part of that world.
	pub viewport_ms: f64,
	pub viewport_changed_ms: f64,
	pub viewport_part_ms: f64,
	/// A BillboardGui or SurfaceGui in the view with anything in it changed.
	pub gui_changed_ms: f64,
}

/// What a frame costs one named graphics card, in ms: [`Card`]. The first fit used 126 views of maps and ten recorded fights.
/// Separate window, solid and shading prices come from varying resolution and the kinds of surfaces in view at quality 21
/// and reading Stats.RenderGPUFrameTime of client 0.751 at full clock (notes/cost.md "Desktop GPU").
/// A card at a lower clock, as one that has little to do, reads several times more.
pub const DESKTOP_CARD: Card = Card {
	name: "one fast desktop card",
	frame_ms: 0.035,
	screen_ms: 0.090,
	interface_ms: 0.0043,
	interface_pixel_ms: 0.0045,
	letter_pixel_ms: 0.0025,
	gradient_pixel_ms: 0.0013,
	interface_draw_ms: 0.016,
	interface_triangle_ms: 2.25,
	opaque_ms: 0.0235,
	solid_pass_ms: 0.007,
	shading_pass_ms: 0.0035,
	// Studio 0.751.0.7511587, two full-clock sessions at 1280 by 720. Four paired
	// differences gave 6.648 us at the median, including the mask's twelve triangles.
	outline_pass_ms: 0.006_647_697_6,
	triangle_ms: 0.0252,
	vertex_ms: 0.116,
	copy_ms: 0.122,
	group_ms: 0.108,
	light_ms: 0.021,
	pane_light_ms: 0.007,
	lamp_ms: 0.00048,
	// Studio 0.751.0.7511587, 22 full-clock sessions. Joint least squares on 12 paired
	// contrasts varying light spacing, overlap, visibility and shadow coverage at fixed lamp count.
	cluster_cell_ms: 0.000_026_209_605_499_639_23,
	cluster_extra_ms: 0.000_029_809_374_752_594_053,
	// Four disjoint wall footprints, 1.57575 us for 107,092 samples with no map refresh.
	shadow_hit_ms: 0.001_575_75 * 1e6 / 107_092.0,
	shadow_excess_ms: 0.005_986_370_141_147_598,
	clear_ms: 0.029,
	neon_ms: 0.0091,
	glass_ms: 0.0058,
	cut_ms: 0.0291,
	cut_excess_ms: 0.278_152 / 22.544_384,
	particle_ms: 0.0095,
	quad_ms: 0.0246,
	pass_only_ms: 0.0175,
	ribbon_ms: 0.0095,
	field_ms: 0.056,
	near_field_ms: 0.056,
	field_half_ms: 0.075,
	near_field_half_ms: 0.063,
	near_field_quarter_ms: 0.041,
	field_full_pass_ms: 0.005,
	field_small_pass_ms: 0.017,
	blur_ms: 0.00395,
	blur_pass_ms: 0.00242,
	rays_ms: 0.0065,
	lamp_map_ms: 0.0043,
	lamp_copy_ms: 0.002,
	sun_map_ms: 0.0095,
	sun_blur_ms: 0.12,
	sun_copy_ms: 0.55,
	sun_remake_ms: 0.0,
	map_triangle_ms: 0.2,
	moving_ms: 0.104,
	grid_made_ms: 0.0525,
	grid_tracked_ms: 0.025,
	grid_stirred_ms: 0.025,
	grid_four_ms: 0.035,
	grid_eight_ms: 0.1125,
	loading_ms: 0.21,
};

/// A graphics card's prices ([`DESKTOP_CARD`]); pixels and fragments by the million, so that they hold at any resolution.
#[derive(Clone, Copy, Debug)]
pub struct Card {
	pub name: &'static str,
	/// Whatever is drawn.
	pub frame_ms: f64,
	/// A million pixels of the window, whatever is on them (the sky and the full-screen passes).
	pub screen_ms: f64,
	/// Showing ScreenGuis, once per view.
	pub interface_ms: f64,
	/// A million pixels of their layers, a lower price for the estimated area of letters, and extra for a gradient on either.
	pub interface_pixel_ms: f64,
	pub letter_pixel_ms: f64,
	pub gradient_pixel_ms: f64,
	/// A thousand ScreenGui draws and a million triangles, above the price shared by all triangles.
	pub interface_draw_ms: f64,
	pub interface_triangle_ms: f64,
	/// A million opaque pixels in front.
	pub opaque_ms: f64,
	/// One solid pass and one active shading class, whatever area they cover.
	pub solid_pass_ms: f64,
	pub shading_pass_ms: f64,
	/// One visible outline-only Highlight composite per view.
	pub outline_pass_ms: f64,
	/// A million triangles, a million vertices and a thousand copies drawn, however many draws they take.
	pub triangle_ms: f64,
	pub vertex_ms: f64,
	pub copy_ms: f64,
	/// A thousand groups in the view: the parts of one batch in one cell of the world, however many, seen or hidden.
	pub group_ms: f64,
	/// A million pixels lit by one local light, opaque or see-through, and a light whose reach is in the view.
	pub light_ms: f64,
	pub pane_light_ms: f64,
	pub lamp_ms: f64,
	/// An eight-stud cell with over eight lights and each entry beyond eight.
	pub cluster_cell_ms: f64,
	pub cluster_extra_ms: f64,
	/// A million opaque local shadow samples, including the first at each pixel.
	pub shadow_hit_ms: f64,
	/// A million shadowed light hits beyond the first per opaque pixel.
	pub shadow_excess_ms: f64,
	/// A million fragments of see-through parts and pictures, however transparent; of Neon and Glass; of leaves ([`super::attribute::CardWork::cut`]).
	pub clear_ms: f64,
	pub neon_ms: f64,
	pub glass_ms: f64,
	pub cut_ms: f64,
	/// A million cutout fragments beyond the shaded layers, counted before texture alpha.
	pub cut_excess_ms: f64,
	/// A million fragments of particles, a thousand particles, and a million fragments of beams and trails.
	pub particle_ms: f64,
	pub quad_ms: f64,
	pub pass_only_ms: f64,
	pub ribbon_ms: f64,
	/// A million window pixels blurred at the full size, half the width and height, or a quarter.
	pub field_ms: f64,
	pub near_field_ms: f64,
	pub field_half_ms: f64,
	pub near_field_half_ms: f64,
	pub near_field_quarter_ms: f64,
	/// The fixed part of each near or far pass, at full size and on a smaller level.
	pub field_full_pass_ms: f64,
	pub field_small_pass_ms: f64,
	/// A million window pixels under a BlurEffect and the fixed part of its one pass.
	pub blur_ms: f64,
	pub blur_pass_ms: f64,
	/// A million pixels of the window under a SunRaysEffect.
	pub rays_ms: f64,
	/// A shadow map of a light and one of the sun or moon drawn again, and a million triangles in any (a timeline's: [`super::motion`]).
	pub lamp_map_ms: f64,
	/// One of those that is drawn over a copy of what rests in it.
	pub lamp_copy_ms: f64,
	pub sun_map_ms: f64,
	/// A thousand tiles gone over in those, 64 a map: by the draws that blur them, by those that copy what rests, and what one whose copy is made again takes
	/// more.
	pub sun_blur_ms: f64,
	pub sun_copy_ms: f64,
	pub sun_remake_ms: f64,
	pub map_triangle_ms: f64,
	/// Motion with no known block, such as a change to a light alone.
	pub moving_ms: f64,
	/// A new block in the camera's light grid.
	pub grid_made_ms: f64,
	/// Once per build update with changing transform tracks and no visible block changes.
	pub grid_tracked_ms: f64,
	/// The whole pass when the changed groups reach one, four or eight blocks.
	pub grid_stirred_ms: f64,
	pub grid_four_ms: f64,
	pub grid_eight_ms: f64,
	/// A frame just after a map came into the world, including the grid work ([`super::loading`]).
	pub loading_ms: f64,
}

impl Card {
	/// New blocks and changes to what is already there share a pass. Crossing a face or an edge of a block costs little more
	/// than moving inside one. A group straddling a corner reaches eight blocks and takes most of the pass.
	pub(super) fn grid_ms(&self, card: &super::attribute::CardWork) -> f64 {
		let blocks = card.grid_stirred;
		let changed = if blocks <= 0.0 {
			card.moving * self.moving_ms
		} else if blocks <= 4.0 {
			self.grid_stirred_ms + (self.grid_four_ms - self.grid_stirred_ms) * ((blocks - 1.0).max(0.0) / 3.0)
		} else {
			self.grid_four_ms + (self.grid_eight_ms - self.grid_four_ms) * ((blocks.min(8.0) - 4.0) / 4.0)
		};
		// The recorded increment persists during loading. Only the build itself shares the loading floor.
		changed.max(card.grid_made * self.grid_made_ms).max(card.loading * self.loading_ms) + card.grid_tracked * self.grid_tracked_ms
	}

	/// The GPU ms of a view's or an instance's counts; `frames` is 1 on the view itself alone.
	pub fn ms(&self, work: &super::attribute::Work) -> f64 {
		let card = &work.card;
		let by_the_million = work.screen_pixels * self.screen_ms
			+ card.interface * self.interface_pixel_ms
			+ card.letters * self.letter_pixel_ms
			+ card.interface_gradient * self.gradient_pixel_ms
			+ work.screen_draws.triangles * self.interface_triangle_ms
			+ work.pixels * self.opaque_ms
			+ work.triangles * self.triangle_ms
			+ card.vertices * self.vertex_ms
			+ (work.light_pixels + card.lit - card.pane_lit) * self.light_ms
			+ card.pane_lit * self.pane_light_ms
			+ card.shadow_hits * self.shadow_hit_ms
			+ card.shadow_excess_hits * self.shadow_excess_ms
			+ card.clear * self.clear_ms
			+ card.neon * self.neon_ms
			+ card.glass * self.glass_ms
			+ card.cut * self.cut_ms
			+ (card.cut_raw - card.cut).max(0.0) * self.cut_excess_ms
			+ card.particles * self.particle_ms
			+ card.ribbons * self.ribbon_ms
			+ (card.field - card.field_half) * self.field_ms
			+ (card.near_field - card.near_field_half - card.near_field_quarter) * self.near_field_ms
			+ card.field_half * self.field_half_ms
			+ card.near_field_half * self.near_field_half_ms
			+ card.near_field_quarter * self.near_field_quarter_ms
			+ card.blur * self.blur_ms
			+ card.rays * self.rays_ms
			+ card.map_triangles * self.map_triangle_ms;
		by_the_million / 1e6
			+ card.solid_passes * self.solid_pass_ms
			+ card.shading_passes * self.shading_pass_ms
			+ card.outline_passes * self.outline_pass_ms
			+ card.field_full_passes * self.field_full_pass_ms
			+ card.field_small_passes * self.field_small_pass_ms
			+ card.blur_passes * self.blur_pass_ms
			+ work.screens * self.interface_ms
			+ work.screen_draws.draws * self.interface_draw_ms / 1e3
			+ (card.copies * self.copy_ms + work.groups * self.group_ms + card.quads * self.quad_ms + card.pass_only * self.pass_only_ms) / 1e3
			+ work.frames * self.frame_ms
			+ card.lamps * self.lamp_ms
			+ card.cluster_overflow_cells * self.cluster_cell_ms
			+ card.cluster_overflow_excess * self.cluster_extra_ms
			+ card.lamp_maps * self.lamp_map_ms
			+ card.lamp_copies * self.lamp_copy_ms
			+ card.sun_maps * self.sun_map_ms
			+ (card.sun_blurred * self.sun_blur_ms + card.sun_copied * self.sun_copy_ms + card.sun_remade * self.sun_remake_ms) / 1e3
			+ self.grid_ms(card)
	}
}

/// Pricing profile for one device preset: CPU prices in frame ms and optional GPU ms conversion.
/// Only the named `desktop` preset uses desktop pricing; `phone` and no-`--preset` (`custom`) runs
/// keep the calibrated phone frame pricing unless the caller asks for `--preset desktop`.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
	pub desktop: bool,
	pub draw_ms: f64,
	pub part_ms: f64,
	pub kilo_triangle_ms: f64,
	/// What a frame costs before anything is drawn, and more of a group of parts, an emitter with particles and one without, a particle and a beam in the view, and of the shadows drawn again:
	/// measured on the desktop alone ([`DESKTOP`]), 0 on phones, whose fitted prices hold them.
	pub frame_ms: f64,
	pub group_ms: f64,
	pub emitter_ms: f64,
	pub idle_emitter_ms: f64,
	pub away_emitter_ms: f64,
	pub tested_ms: f64,
	pub occluder_kilo_position_ms: f64,
	pub particle_ms: f64,
	pub beam_ms: f64,
	pub sunlit_ms: f64,
	/// What motion adds in a timeline ([`super::motion`]), the desktop's alone too.
	pub mover_ms: f64,
	pub carried_ms: f64,
	pub shadow_kilo_triangle_ms: f64,
	pub shadow_draw_ms: f64,
	pub sun_part_ms: f64,
	pub lamp_draw_ms: f64,
	pub lamp_group_ms: f64,
	pub lamp_part_ms: f64,
	pub lamp_near_ms: f64,
	pub lamp_waiting_ms: f64,
	pub emitters_changed_ms: f64,
	pub emitter_changed_ms: f64,
	pub picture_changed_ms: f64,
	pub mesh_changed_ms: f64,
	pub faded_ms: f64,
	/// A MeshPart given another Transparency.
	pub mesh_faded_ms: f64,
	/// A part and a MeshPart given another Size, and a part given another Color.
	pub resized_ms: f64,
	pub mesh_resized_ms: f64,
	pub recoloured_ms: f64,
	/// A SurfaceAppearance put in, taken out or changed for another.
	pub look_changed_ms: f64,
	/// An emitter that came into the world or left it.
	pub emitter_came_ms: f64,
	/// What interface adds at rest and as it changes, the desktop's alone too ([`DESKTOP`]); a phone's GUIs cost their draws and triangles.
	pub screens: Screens,
	pub gui_ms: f64,
	pub gui_triangle_ms: f64,
	pub remake: Remake,
	pub name_ms: f64,
	pub viewport_ms: f64,
	pub viewport_changed_ms: f64,
	pub viewport_part_ms: f64,
	pub gui_changed_ms: f64,
	pub gpu_ms_per_unit: Option<f64>,
	pub gpu_to_frame: Option<f64>,
	/// The desktop's graphics card ([`DESKTOP_CARD`]): its GPU ms stands beside the frame's ms, not in it. None where no pixels were counted.
	pub card: Option<Card>,
}

impl Profile {
	pub fn for_preset(preset: &Preset) -> Self {
		if preset.uses_desktop_pricing() {
			Self {
				desktop: true,
				draw_ms: DESKTOP.draw_ms,
				part_ms: DESKTOP.part_ms,
				kilo_triangle_ms: 0.0,
				frame_ms: DESKTOP.frame_ms,
				group_ms: DESKTOP.group_ms,
				emitter_ms: DESKTOP.emitter_ms,
				particle_ms: DESKTOP.particle_ms,
				idle_emitter_ms: DESKTOP.idle_emitter_ms,
				away_emitter_ms: DESKTOP.away_emitter_ms,
				tested_ms: DESKTOP.tested_ms,
				occluder_kilo_position_ms: DESKTOP.occluder_kilo_position_ms,
				sunlit_ms: DESKTOP.sunlit_ms,
				beam_ms: DESKTOP.beam_ms,
				mover_ms: DESKTOP.mover_ms,
				carried_ms: DESKTOP.carried_ms,
				shadow_kilo_triangle_ms: DESKTOP.shadow_kilo_triangle_ms,
				shadow_draw_ms: DESKTOP.shadow_draw_ms,
				sun_part_ms: DESKTOP.sun_part_ms,
				lamp_draw_ms: DESKTOP.lamp_draw_ms,
				lamp_group_ms: DESKTOP.lamp_group_ms,
				lamp_part_ms: DESKTOP.lamp_part_ms,
				lamp_near_ms: DESKTOP.lamp_near_ms,
				lamp_waiting_ms: DESKTOP.lamp_waiting_ms,
				emitters_changed_ms: DESKTOP.emitters_changed_ms,
				emitter_changed_ms: DESKTOP.emitter_changed_ms,
				picture_changed_ms: DESKTOP.picture_changed_ms,
				mesh_changed_ms: DESKTOP.mesh_changed_ms,
				faded_ms: DESKTOP.faded_ms,
				mesh_faded_ms: DESKTOP.mesh_faded_ms,
				resized_ms: DESKTOP.resized_ms,
				mesh_resized_ms: DESKTOP.mesh_resized_ms,
				recoloured_ms: DESKTOP.recoloured_ms,
				look_changed_ms: DESKTOP.look_changed_ms,
				emitter_came_ms: DESKTOP.emitter_came_ms,
				screens: DESKTOP.screens,
				gui_ms: DESKTOP.gui_ms,
				gui_triangle_ms: DESKTOP.gui_triangle_ms,
				remake: DESKTOP.remake,
				name_ms: DESKTOP.name_ms,
				viewport_ms: DESKTOP.viewport_ms,
				viewport_changed_ms: DESKTOP.viewport_changed_ms,
				viewport_part_ms: DESKTOP.viewport_part_ms,
				gui_changed_ms: DESKTOP.gui_changed_ms,
				gpu_ms_per_unit: None,
				gpu_to_frame: None,
				card: Some(DESKTOP_CARD),
			}
		} else {
			Self {
				desktop: false,
				draw_ms: DRAW_MS,
				part_ms: PART_MS,
				kilo_triangle_ms: KILO_TRIANGLE_MS,
				frame_ms: 0.0,
				group_ms: 0.0,
				emitter_ms: 0.0,
				particle_ms: 0.0,
				idle_emitter_ms: 0.0,
				away_emitter_ms: 0.0,
				tested_ms: 0.0,
				occluder_kilo_position_ms: 0.0,
				sunlit_ms: 0.0,
				beam_ms: 0.0,
				mover_ms: 0.0,
				carried_ms: 0.0,
				shadow_kilo_triangle_ms: 0.0,
				shadow_draw_ms: 0.0,
				sun_part_ms: 0.0,
				lamp_draw_ms: 0.0,
				lamp_group_ms: 0.0,
				lamp_part_ms: 0.0,
				lamp_near_ms: 0.0,
				lamp_waiting_ms: 0.0,
				emitters_changed_ms: 0.0,
				emitter_changed_ms: 0.0,
				picture_changed_ms: 0.0,
				mesh_changed_ms: 0.0,
				faded_ms: 0.0,
				mesh_faded_ms: 0.0,
				resized_ms: 0.0,
				mesh_resized_ms: 0.0,
				recoloured_ms: 0.0,
				look_changed_ms: 0.0,
				emitter_came_ms: 0.0,
				screens: Screens::default(),
				gui_ms: 0.0,
				gui_triangle_ms: 0.0,
				remake: Remake::default(),
				name_ms: 0.0,
				viewport_ms: 0.0,
				viewport_changed_ms: 0.0,
				viewport_part_ms: 0.0,
				gui_changed_ms: 0.0,
				gpu_ms_per_unit: Some(GPU_MS_PER_UNIT),
				gpu_to_frame: Some(GPU_TO_FRAME),
				card: None,
			}
		}
	}

	/// The same prices for a run that counted pixels or did not: without them a card's ms would miss most of its work.
	pub fn counted(self, pixels: bool) -> Self {
		Self { card: self.card.filter(|_| pixels), ..self }
	}
}

/// Relative GPU weights per viewport of pixels (estimated: the shading each does per pixel, no phone
/// measurement yet). An opaque Plastic pixel is 1.
pub mod weight {
	/// Opaque surfaces by how they shade: plain materials, textured (2022 materials, a TextureID, a
	/// SurfaceAppearance's maps), Neon (no lighting, glows), Glass.
	pub const PLAIN: f64 = 1.0;
	pub const TEXTURED: f64 = 1.4;
	pub const NEON: f64 = 0.8;
	pub const GLASS: f64 = 1.2;
	/// The sky where no surface covers it.
	pub const SKY: f64 = 0.3;
	/// A blended layer (see-through part, decal, particle, beam): shaded and blended every time, no
	/// early depth rejection, read-modify-write of the target.
	pub const BLENDED: f64 = 1.6;
	/// A blended layer of a SurfaceAppearance with alpha (its maps sampled where it is clear too).
	pub const BLENDED_TEXTURED: f64 = 2.0;
	pub const PARTICLE: f64 = 1.3;
	/// Each local light whose range holds the pixel, where the quality lights per pixel
	/// ([`super::Quality::per_pixel_lights`]: 16 and up).
	pub const LIGHT: f64 = 0.25;
	/// Sampling the sun's shadow maps where shadows draw ([`super::Quality::sun_shadows`]: 12 and up).
	pub const SUN_SHADOW: f64 = 0.2;
}

/// What a graphics quality level draws, as far as the cost loop models it. Measured in the capture
/// Studio under Future at edit quality 1-21 (2026-11-16, Studio 0.742; notes/cost.md "Quality"): a
/// column casting a sun shadow, a PointLight with Shadows behind a blocker, a Neon bar, captured at each
/// level.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
	pub level: u32,
	/// Quality scale requested: `"edit"` (Studio 1–21) or `"client"` (player 1–10 slider).
	pub scale: &'static str,
	/// Player slider bar (1–10) when `scale == "client"`.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub client_level: Option<u32>,
	/// How `client_level` was mapped to `level` (explicitly unmeasured).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub mapping_basis: Option<&'static str>,
	/// How far from the camera parts are still drawn at `level`, in studs (`crate::quality::view_distance`).
	pub view_distance: f32,
	/// Sun shadows: none at 1-8, a short reach at 10 (not to a caster 59 studs from the camera), soft
	/// from 12, full from 16. Counted from 12.
	pub sun_shadows: bool,
	/// Local lights shaded per pixel, with their own shadows: from 16; below, the voxel light grid
	/// (soft, no shadow behind a blocker), which costs the GPU nothing per pixel.
	pub per_pixel_lights: bool,
	/// The built-in bloom round Neon and bright pixels: faint from 6, full from 12; none below 6.
	pub bloom: bool,
	/// Particles an emitter makes a second at most (estimated: Roblox's 400, 100 on phones).
	pub max_rate: f32,
}

impl Quality {
	pub fn of_scale(level: u32, client_level: Option<u32>, phone: bool) -> Self {
		let level = level.clamp(1, 21);
		let client_level = client_level.map(|bar| bar.clamp(1, 10));
		let view_distance = crate::quality::view_distance(level);
		Self {
			level,
			scale: if client_level.is_some() { "client" } else { "edit" },
			client_level,
			mapping_basis: client_level.map(|_| "unmeasured: the ten bars spread evenly over levels 1-21"),
			view_distance,
			sun_shadows: level >= 12,
			per_pixel_lights: level >= 16,
			bloom: level >= 6,
			max_rate: if phone { 100.0 } else { 400.0 },
		}
	}
}

/// An explicit phone screen. The view supplies its physical dimensions, and the render level
/// is independent of the saved slider setting (0 means automatic).
#[derive(Clone, Copy, Debug, serde::Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileScreen {
	pub dpi_scale: f32,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub saved_quality: Option<u32>,
}

/// A device and graphics quality to cost for.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
	pub name: String,
	/// The view's size in device pixels.
	pub width: u32,
	pub height: u32,
	/// Pixels are counted on a raster this many times smaller each way, then scaled up.
	pub analysis_scale: u32,
	pub quality: u32,
	pub phone: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub mobile: Option<MobileScreen>,
}

impl Preset {
	/// Device pixels per GUI point, independent of the sampling resolution.
	const PHONE_SCALE: u32 = 3;
	pub(super) const PHONE_QUALITY: u32 = 2;

	/// `phone`: 844 x 390 points at 3x (2532 x 1170, an iPhone of the 13-15 class), graphics quality 2
	/// (most phones run below 4: no sun shadows, voxel lights, no bloom). `desktop`: 1920 x 1080 at
	/// quality 21 (Studio's highest, where r-object's rules were measured).
	pub fn named(name: &str) -> Option<Self> {
		match name {
			"phone" => Some(Self { name: name.into(), width: 2532, height: 1170, analysis_scale: Self::PHONE_SCALE, quality: Self::PHONE_QUALITY, phone: true, mobile: None }),
			"desktop" => Some(Self { name: name.into(), width: 1920, height: 1080, analysis_scale: 2, quality: 21, phone: false, mobile: None }),
			_ => None,
		}
	}

	/// The desktop window can be resized. A phone preset has its own screen.
	pub fn for_view(name: &str, width: u32, height: u32) -> Option<Self> {
		let mut preset = Self::named(name)?;
		if !preset.phone {
			(preset.width, preset.height) = (width, height);
		}
		Some(preset)
	}

	/// No preset named: the run's own size and quality (400 particles/s rate cap, priced as phone
	/// frame ms unless `--preset desktop` is explicitly requested).
	pub fn custom(width: u32, height: u32, quality: u32) -> Self {
		let scale = if width * height > 1_500_000 { 2 } else { 1 };
		Self { name: "custom".into(), width, height, analysis_scale: scale, quality, phone: false, mobile: None }
	}

	/// Whether this preset explicitly requested desktop pricing (`--preset desktop`).
	pub fn uses_desktop_pricing(&self) -> bool {
		self.name == "desktop"
	}

	/// Logical screen bounds, independent of the raster used to count pixels.
	pub fn gui_size(&self) -> [f32; 2] {
		let scale = self.mobile.map_or(if self.phone { Self::PHONE_SCALE as f32 } else { 1.0 }, |screen| screen.dpi_scale);
		[self.width, self.height].map(|length| length as f32 / scale)
	}

	/// Keep the same logical height in a sampled image. Other presets keep the renderer's default.
	pub fn gui_scale_at(&self, height: u32) -> Option<f32> {
		self.mobile.map(|screen| screen.dpi_scale * height as f32 / self.height as f32)
	}

	pub fn analysis_size(&self) -> (u32, u32) {
		((self.width / self.analysis_scale).max(16), (self.height / self.analysis_scale).max(16))
	}
}

/// The prices as the analysis reports them.
pub fn table() -> Vec<Price> {
	let (fit, waits, anchor) = ("12 phone measurements of a large place (frame ms)", "phone measurements: 0.874 x 5.65 ms of GPU waits / 25.3 ms of GPU", "a reference place's 16 views on the phone preset = 4.3 ms, its GPU time with and without its map");
	vec![
		Price { key: "draw", value: Some(DRAW_MS), unit: "phone frame ms per draw call", basis: Basis::Fitted, source: fit },
		Price { key: "part", value: Some(PART_MS), unit: "phone frame ms per part in the place", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "kiloTriangle", value: Some(KILO_TRIANGLE_MS), unit: "phone frame ms per 1,000 triangles drawn", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "gpuToFrame", value: Some(GPU_TO_FRAME), unit: "phone frame ms per phone GPU ms", basis: Basis::Measured, source: waits },
		Price { key: "gpuUnit", value: Some(GPU_MS_PER_UNIT), unit: "phone GPU ms per viewport of opaque Plastic", basis: Basis::Anchored, source: anchor },
		Price { key: "weights", value: Some(1.0), unit: "relative per-pixel weights (textured 1.4, neon 0.8, glass 1.2, sky 0.3, blended 1.6, alpha SurfaceAppearance 2.0, particle 1.3, light 0.25, sun shadow 0.2)", basis: Basis::Estimated, source: "relative shading work, not measured on a phone" },
		Price { key: "shadowRedraw", value: Some(super::attribute::SHADOW_REDRAW_SHARE), unit: "share of the casters' shadow triangles charged a frame", basis: Basis::Estimated, source: "Roblox caches shadow maps and redraws them as the camera moves" },
	]
}

/// The prices for a specific device preset. Phone and no-`--preset` (`custom`) runs use the
/// calibrated phone fit and GPU wait anchor; `--preset desktop` uses CPU prices fitted to one desktop PC's
/// client ([`DESKTOP`]) and GPU prices fitted to its card ([`DESKTOP_CARD`]); how much of the GPU's time a desktop frame waits for is not known (`gpuToFrame`: `value: null`).
pub fn table_for(preset: &Preset) -> Vec<Price> {
	if !preset.uses_desktop_pricing() {
		return table();
	}
	let profile = Profile::for_preset(preset);
	let cpu_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on one desktop PC (quality 21) over 222 half seconds of twelve recordings of a game played again in it, 3.1 % off at the median, 4.8 % with the recording left out of the fit, and over 77 views of five maps, 3.2 % off; other PCs are faster or slower";
	let motion_source = "the same fit, held to what 1 to 200 of a kind cost in that client when they changed every frame, in turn with the same held still";
	let shadow_source = "the same fit, with those recordings held still while lamps' shadows were switched and with lamps put in and out over a floor";
	let gui_source = "Stats.RenderCPUFrameTime in client 0.751 on that PC with hundreds of them put in and out of a view of nothing in turn";
	let hud_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over 19 grids of 1 to 2,000 of a kind and 59 stacks of six or twelve copies of a game's screens: 4.9 % and 4.5 % off at the median";
	let remake_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over grids of 200 to 1,000 of a kind, one frame beside them moved every frame";
	let whole_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over 21 such grids and 59 stacks of six or twelve copies of a game's screens: 2.8 % and 5.4 % off at the median";
	let gpu_sampling = "Studio 0.751.0.7511587 at full clock, two paired shadow toggle sessions at 1280 by 720 with disjoint receivers";
	let gpu_overlap = "Studio 0.751.0.7511587 at full clock, 12 paired light overlap and shadow contrasts across 22 sessions";
	let gpu_source = "Stats.RenderGPUFrameTime in client 0.751 on one fast desktop card at full clock, quality 21, with so many of its kind put in and out of a view of nothing; other cards are faster or slower";
	let gpu_views = "the same counter over 80 views of five maps, each kind of thing hidden in turn";
	let gpu_surfaces = "Stats.RenderGPUFrameTime in client 0.751 at quality 21, empty views, solid walls and single and mixed layers at multiple window sizes";
	let gpu_interface = "Stats.RenderGPUFrameTime in client 0.751 above the empty view, with ScreenGui layers and stacks of game screens at two window sizes";
	vec![
		Price { key: "frame", value: Some(profile.frame_ms), unit: "desktop CPU render ms a frame, whatever is drawn", basis: Basis::Fitted, source: cpu_source },
		Price { key: "sunlit", value: Some(profile.sunlit_ms), unit: "desktop CPU render ms more of a view under a sun or a moon that has shadows, drawn again or not", basis: Basis::Fitted, source: cpu_source },
		Price { key: "draw", value: Some(profile.draw_ms), unit: "desktop CPU render ms per draw call", basis: Basis::Fitted, source: cpu_source },
		Price { key: "part", value: Some(profile.part_ms), unit: "desktop CPU render ms per part in the place", basis: Basis::Fitted, source: cpu_source },
		Price { key: "group", value: Some(profile.group_ms), unit: "desktop CPU render ms per batch of parts in a 128 x 64 x 128 cell of the view, seen or hidden", basis: Basis::Fitted, source: cpu_source },
		Price { key: "emitter", value: Some(profile.emitter_ms), unit: "desktop CPU render ms per emitter with particles in the view, seen or hidden", basis: Basis::Fitted, source: cpu_source },
		Price { key: "idleEmitter", value: Some(profile.idle_emitter_ms), unit: "desktop CPU render ms per emitter in the view without a particle, switched off or not", basis: Basis::Fitted, source: cpu_source },
		Price { key: "awayEmitter", value: Some(profile.away_emitter_ms), unit: "desktop CPU render ms per emitter that runs anywhere in the place without a particle in the view", basis: Basis::Fitted, source: cpu_source },
		Price { key: "testedPixels", value: Some(profile.tested_ms), unit: "desktop CPU render ms times the root of the pixels occlusion culling tests, in millions on a view 256 pixels wide", basis: Basis::Fitted, source: cpu_source },
		Price { key: "occluderKiloPosition", value: Some(profile.occluder_kilo_position_ms), unit: "desktop CPU render ms per 1,000 vertex positions of the occluders drawn first", basis: Basis::Fitted, source: cpu_source },
		Price { key: "particle", value: Some(profile.particle_ms), unit: "desktop CPU render ms per particle in the view, seen or hidden", basis: Basis::Fitted, source: cpu_source },
		Price { key: "beam", value: Some(profile.beam_ms), unit: "desktop CPU render ms per beam or trail in the view, seen or hidden", basis: Basis::Fitted, source: cpu_source },
		Price { key: "kiloTriangle", value: Some(profile.kilo_triangle_ms), unit: "desktop CPU render ms per 1,000 triangles drawn", basis: Basis::Fitted, source: "the same views: none to be read" },
		Price { key: "mover", value: Some(profile.mover_ms), unit: "desktop CPU render ms per part that changed since the frame before (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "carried", value: Some(profile.carried_ms), unit: "desktop CPU render ms per Decal or Texture on such a part (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "shadowKiloTriangle", value: Some(profile.shadow_kilo_triangle_ms), unit: "desktop CPU render ms per 1,000 triangles of shadow maps drawn again (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "shadowDraw", value: Some(profile.shadow_draw_ms), unit: "desktop CPU render ms per draw of a shadow map of the sun or moon drawn again (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "sunPart", value: Some(profile.sun_part_ms), unit: "desktop CPU render ms per part, with CastShadow or without, of the 128 x 64 x 128 cells and Humanoids' models that each of those maps holds (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampDraw", value: Some(profile.lamp_draw_ms), unit: "desktop CPU render ms per draw of those maps (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampGroup", value: Some(profile.lamp_group_ms), unit: "desktop CPU render ms per 128 x 64 x 128 cell or Humanoid's model with parts whose box each of those maps meets (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampPart", value: Some(profile.lamp_part_ms), unit: "desktop CPU render ms per part in those, with CastShadow or without (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampNear", value: Some(profile.lamp_near_ms), unit: "desktop CPU render ms per part that shows and per emitter, running or not, in the cells and models within 128 studs of the light, for each of its maps drawn again (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampWaiting", value: Some(profile.lamp_waiting_ms), unit: "desktop CPU render ms per light with a shadow map to draw again beyond the eight that a frame draws (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "emittersChanged", value: Some(profile.emitters_changed_ms), unit: "desktop CPU render ms more of a timeline's frame in which any emitter changed", basis: Basis::Fitted, source: motion_source },
		Price { key: "emitterChanged", value: Some(profile.emitter_changed_ms), unit: "desktop CPU render ms per emitter given a property, on a part resized or on an Attachment moved in its part (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "pictureChanged", value: Some(profile.picture_changed_ms), unit: "desktop CPU render ms per Decal or Texture given another picture, colour or transparency (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "meshChanged", value: Some(profile.mesh_changed_ms), unit: "desktop CPU render ms per SpecialMesh scaled or changed (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "faded", value: Some(profile.faded_ms), unit: "desktop CPU render ms more per part given another Transparency, including an empty MeshPart hidden or restored (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "meshFaded", value: Some(profile.mesh_faded_ms), unit: "desktop CPU render ms more per other MeshPart given another Transparency (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "resized", value: Some(profile.resized_ms), unit: "desktop CPU render ms more per part given another Size (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "meshResized", value: Some(profile.mesh_resized_ms), unit: "desktop CPU render ms more per MeshPart given another Size (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "recoloured", value: Some(profile.recoloured_ms), unit: "desktop CPU render ms more per part given another Color (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "lookChanged", value: Some(profile.look_changed_ms), unit: "desktop CPU render ms more per SurfaceAppearance put in or taken out (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "emitterCame", value: Some(profile.emitter_came_ms), unit: "desktop CPU render ms more per emitter that comes into the world or leaves it (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "screens", value: Some(profile.screens.view_ms), unit: "desktop CPU render ms more of a frame in which any ScreenGui draws", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenGui", value: Some(profile.screens.gui_ms), unit: "desktop CPU render ms per ScreenGui that draws", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenDraw", value: Some(profile.screens.draw_ms), unit: "desktop CPU render ms per draw of a ScreenGui, instead of draw", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenDrawFirst", value: Some(profile.screens.first_ms), unit: "desktop CPU render ms more per draw of a ScreenGui with a look that none before it in the frame has", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenDrawAgain", value: Some(profile.screens.again_ms), unit: "desktop CPU render ms per draw of a ScreenGui that looks like one of the two before it, instead of screenDraw", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenRounded", value: Some(profile.screens.rounded_ms), unit: "desktop CPU render ms more per draw of a ScreenGui with rounded corners", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenGradient", value: Some(profile.screens.gradient_ms), unit: "desktop CPU render ms more per object of a ScreenGui with a UIGradient", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenPlainTriangle", value: Some(profile.screens.plain_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's backgrounds", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenPictureTriangle", value: Some(profile.screens.picture_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's pictures and scroll bars", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenLetterTriangle", value: Some(profile.screens.letters_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's letters (two a glyph)", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenOwnTriangle", value: Some(profile.screens.own_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's UIStrokes, CanvasGroups, ViewportFrames and sliced pictures with rounded corners", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenShadow", value: Some(profile.screens.shadow_ms), unit: "desktop CPU render ms per UIShadow of a ScreenGui, with all of its triangles", basis: Basis::Measured, source: gui_source },
		Price { key: "gui", value: Some(profile.gui_ms), unit: "desktop CPU render ms per BillboardGui or SurfaceGui in the view", basis: Basis::Measured, source: gui_source },
		Price { key: "guiTriangle", value: Some(profile.gui_triangle_ms), unit: "desktop CPU render ms per triangle of a BillboardGui, SurfaceGui, name or health bar (two a glyph, ten a name's; the soft edges of turned objects left out)", basis: Basis::Measured, source: gui_source },
		Price { key: "remakeFrame", value: Some(profile.remake.frame_ms), unit: "desktop CPU render ms more of a timeline's frame in which anything in any ScreenGui changed", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeScreen", value: Some(profile.remake.screen_ms), unit: "desktop CPU render ms per ScreenGui with anything in it changed (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeKind", value: Some(profile.remake.kind_ms), unit: "desktop CPU render ms per kind of picture, text, frame stroke, gradient, corner or shadow that a ScreenGui with anything in it changed shows (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeLook", value: Some(profile.remake.look_ms), unit: "desktop CPU render ms per different look among the draws of the ScreenGuis with anything in them changed, however many have it (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeOutside", value: Some(profile.remake.outside_ms), unit: "desktop CPU render ms per GuiObject outside the view or clipped away in a changed ScreenGui (timelines)", basis: Basis::Fitted, source: "2,000 frames out of the view, each by itself or under one parent, against as many of another ScreenGui" },
		Price { key: "remakeObject", value: Some(profile.remake.object_ms), unit: "desktop CPU render ms per shown GuiObject of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeHolder", value: Some(profile.remake.holder_ms), unit: "desktop CPU render ms per shown GuiObject that holds others, more, of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeBackground", value: Some(profile.remake.background_ms), unit: "desktop CPU render ms per shown background of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeOutsidePicture", value: Some(profile.remake.outside_picture_ms), unit: "desktop CPU render ms more per picture outside the view or clipped away in a changed ScreenGui (timelines)", basis: Basis::Fitted, source: "three repeats of 59 stacks in client 0.751, with each family of screens left out in turn" },
		Price { key: "remakePicture", value: Some(profile.remake.picture_ms), unit: "desktop CPU render ms per shown picture of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeText", value: Some(profile.remake.text_ms), unit: "desktop CPU render ms per shown text of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeGlyph", value: Some(profile.remake.glyph_ms), unit: "desktop CPU render ms per glyph of those of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeTextStroke", value: Some(profile.remake.text_stroke_ms), unit: "desktop CPU render ms per UIStroke of a text of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeStrokeGlyph", value: Some(profile.remake.stroke_glyph_ms), unit: "desktop CPU render ms per glyph of those of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeStroke", value: Some(profile.remake.stroke_ms), unit: "desktop CPU render ms per UIStroke of anything else of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeGradient", value: Some(profile.remake.gradient_ms), unit: "desktop CPU render ms per UIGradient of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeCorner", value: Some(profile.remake.corner_ms), unit: "desktop CPU render ms per UICorner of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeShadow", value: Some(profile.remake.shadow_ms), unit: "desktop CPU render ms per UIShadow of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeSlice", value: Some(profile.remake.slice_ms), unit: "desktop CPU render ms per quad of a sliced picture past its first of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeMixed", value: Some(profile.remake.mixed), unit: "times mixed content excluding backgrounds and excess holders, with the extra capped at two kind charges per occurrence outside the most common kind, or times unchanged plain frames in groups", basis: Basis::Fitted, source: "600 things of six kinds in turn, flat and five deep, and one stroke per 1,024 objects on six screens in client 0.751" },
		Price { key: "name", value: Some(profile.name_ms), unit: "desktop CPU render ms per Humanoid whose name draws, on top of its draw and triangles", basis: Basis::Measured, source: gui_source },
		Price { key: "viewport", value: Some(profile.viewport_ms), unit: "desktop CPU render ms per ViewportFrame a ScreenGui draws, whatever its world holds", basis: Basis::Measured, source: gui_source },
		Price { key: "viewportChanged", value: Some(profile.viewport_changed_ms), unit: "desktop CPU render ms per ViewportFrame with anything of its world changed (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "viewportPart", value: Some(profile.viewport_part_ms), unit: "desktop CPU render ms per part of that world, moved or not", basis: Basis::Fitted, source: motion_source },
		Price { key: "guiChanged", value: Some(profile.gui_changed_ms), unit: "desktop CPU render ms per BillboardGui or SurfaceGui in the view with anything in it changed (timelines)", basis: Basis::Fitted, source: motion_source },
		Price { key: "gpuToFrame", value: None, unit: "uncalibrated on desktop (gpuMs is given beside ms, not in it)", basis: Basis::Uncalibrated, source: "how much of the GPU's time a desktop frame waits for is not measured" },
		Price { key: "gpuFrame", value: Some(DESKTOP_CARD.frame_ms), unit: "GPU ms a frame, whatever is drawn", basis: Basis::Fitted, source: gpu_surfaces },
		Price { key: "gpuScreen", value: Some(DESKTOP_CARD.screen_ms), unit: "GPU ms per million pixels of the window", basis: Basis::Fitted, source: gpu_surfaces },
		Price { key: "gpuInterface", value: Some(DESKTOP_CARD.interface_ms), unit: "GPU ms per view with ScreenGuis drawn", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuInterfacePixel", value: Some(DESKTOP_CARD.interface_pixel_ms), unit: "GPU ms per million pixels of ScreenGui layers other than text", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuLetterPixel", value: Some(DESKTOP_CARD.letter_pixel_ms), unit: "GPU ms per million pixels of ScreenGui glyphs", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuGradientPixel", value: Some(DESKTOP_CARD.gradient_pixel_ms), unit: "extra GPU ms per million pixels of ScreenGui layers with UIGradient", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuInterfaceDraw", value: Some(DESKTOP_CARD.interface_draw_ms), unit: "GPU ms per thousand ScreenGui draws", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuInterfaceTriangle", value: Some(DESKTOP_CARD.interface_triangle_ms), unit: "extra GPU ms per million ScreenGui triangles", basis: Basis::Fitted, source: gpu_interface },
		Price { key: "gpuOpaque", value: Some(DESKTOP_CARD.opaque_ms), unit: "GPU ms per million opaque pixels", basis: Basis::Fitted, source: gpu_surfaces },
		Price { key: "gpuSolidPass", value: Some(DESKTOP_CARD.solid_pass_ms), unit: "GPU ms per solid pass", basis: Basis::Fitted, source: gpu_surfaces },
		Price { key: "gpuShadingPass", value: Some(DESKTOP_CARD.shading_pass_ms), unit: "GPU ms per visible class of shading", basis: Basis::Fitted, source: gpu_surfaces },
		Price { key: "gpuOutlinePass", value: Some(DESKTOP_CARD.outline_pass_ms), unit: "GPU ms per visible outline-only Highlight pass", basis: Basis::Fitted, source: "Studio 0.751.0.7511587, one occluded outline with transparent fill in two paired sessions, excluding mask triangles" },
		Price { key: "gpuTriangle", value: Some(DESKTOP_CARD.triangle_ms), unit: "GPU ms per million triangles drawn", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuVertex", value: Some(DESKTOP_CARD.vertex_ms), unit: "GPU ms per million vertices of the parts drawn", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuCopy", value: Some(DESKTOP_CARD.copy_ms), unit: "GPU ms per thousand parts drawn, sharing a draw or not", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuLight", value: Some(DESKTOP_CARD.light_ms), unit: "GPU ms per million pixels a local light holds at opaque depth", basis: Basis::Fitted, source: gpu_views },
		Price { key: "gpuPaneLight", value: Some(DESKTOP_CARD.pane_light_ms), unit: "GPU ms per million lit fragments on the face of one clear pane", basis: Basis::Fitted, source: "Stats.RenderGPUFrameTime in client 0.751 at quality 21, adding up to eight point lights to a plain see-through block against the sky at two window sizes" },
		Price { key: "gpuGroup", value: Some(DESKTOP_CARD.group_ms), unit: "GPU ms per thousand groups in the view, the parts of one batch in one cell of the world, seen or hidden", basis: Basis::Fitted, source: gpu_views },
		Price { key: "gpuLamp", value: Some(DESKTOP_CARD.lamp_ms), unit: "GPU ms per local light whose reach is in the view", basis: Basis::Fitted, source: gpu_views },
		Price { key: "gpuClusterCell", value: Some(DESKTOP_CARD.cluster_cell_ms), unit: "GPU ms per eight-stud cell with more than eight lights", basis: Basis::Fitted, source: gpu_overlap },
		Price { key: "gpuClusterExtra", value: Some(DESKTOP_CARD.cluster_extra_ms), unit: "GPU ms per light beyond eight in a cell", basis: Basis::Fitted, source: gpu_overlap },
		Price { key: "gpuShadowHit", value: Some(DESKTOP_CARD.shadow_hit_ms), unit: "GPU ms per million opaque local shadow samples", basis: Basis::Fitted, source: gpu_sampling },
		Price { key: "gpuShadowExcess", value: Some(DESKTOP_CARD.shadow_excess_ms), unit: "GPU ms per million shadowed light hits beyond one per opaque pixel", basis: Basis::Fitted, source: gpu_overlap },
		Price { key: "gpuClear", value: Some(DESKTOP_CARD.clear_ms), unit: "GPU ms per million fragments of see-through parts and of pictures on parts", basis: Basis::Measured, source: gpu_surfaces },
		Price { key: "gpuNeon", value: Some(DESKTOP_CARD.neon_ms), unit: "GPU ms per million fragments of see-through Neon", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuGlass", value: Some(DESKTOP_CARD.glass_ms), unit: "GPU ms per million fragments of see-through Glass", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuCut", value: Some(DESKTOP_CARD.cut_ms), unit: "GPU ms per million fragments of parts that a SurfaceAppearance's alpha cuts out, no more than ten a pixel", basis: Basis::Fitted, source: "the same counter over 16 views of a map with 270 trees" },
		Price { key: "gpuCutExcess", value: Some(DESKTOP_CARD.cut_excess_ms), unit: "GPU ms per million cutout fragments beyond ten per pixel", basis: Basis::Measured, source: "client 0.751 at full clock, 10 to 96 aligned 512 by 512 layers across two sparse and two dense mask sessions plus 10 to 32 check" },
		Price { key: "gpuParticle", value: Some(DESKTOP_CARD.particle_ms), unit: "GPU ms per million fragments of particles", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuQuad", value: Some(DESKTOP_CARD.quad_ms), unit: "GPU ms per thousand particles drawn, whatever their size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuPassOnly", value: Some(DESKTOP_CARD.pass_only_ms), unit: "GPU ms per thousand particles in the shared pass alone", basis: Basis::Measured, source: "Stats.RenderGPUFrameTime in client 0.751 at quality 21, 4096 particles behind a wall at 720p and 1080p" },
		Price { key: "gpuRibbon", value: Some(DESKTOP_CARD.ribbon_ms), unit: "GPU ms per million fragments of beams and trails", basis: Basis::Measured, source: gpu_surfaces },
		Price { key: "gpuField", value: Some(DESKTOP_CARD.field_ms), unit: "GPU ms per million window pixels of far blur at full size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuNearField", value: Some(DESKTOP_CARD.near_field_ms), unit: "GPU ms per million window pixels of near blur at full size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuFieldHalf", value: Some(DESKTOP_CARD.field_half_ms), unit: "GPU ms per million window pixels of far blur at half size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuNearFieldHalf", value: Some(DESKTOP_CARD.near_field_half_ms), unit: "GPU ms per million window pixels of near blur at half size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuNearFieldQuarter", value: Some(DESKTOP_CARD.near_field_quarter_ms), unit: "GPU ms per million window pixels of near blur at quarter size", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuFieldFullPass", value: Some(DESKTOP_CARD.field_full_pass_ms), unit: "GPU ms per near or far blur at full size, before pixels", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuFieldSmallPass", value: Some(DESKTOP_CARD.field_small_pass_ms), unit: "GPU ms per near or far blur below full size, before pixels", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuRays", value: Some(DESKTOP_CARD.rays_ms), unit: "GPU ms per million pixels of the window under a SunRaysEffect", basis: Basis::Measured, source: gpu_source },
		Price { key: "gpuBlur", value: Some(DESKTOP_CARD.blur_ms), unit: "GPU ms per million pixels of the window under a BlurEffect", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuBlurPass", value: Some(DESKTOP_CARD.blur_pass_ms), unit: "GPU ms per view with a BlurEffect, before pixels", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuLampMap", value: Some(DESKTOP_CARD.lamp_map_ms), unit: "GPU ms per shadow map of a local light drawn again (timelines)", basis: Basis::Fitted, source: "the same counter with one thing moved near a map's lights" },
		Price { key: "gpuLampCopy", value: Some(DESKTOP_CARD.lamp_copy_ms), unit: "GPU ms more per shadow map of a local light drawn over a copy of what rests in it (timelines)", basis: Basis::Fitted, source: "the same" },
		Price { key: "gpuSunMap", value: Some(DESKTOP_CARD.sun_map_ms), unit: "GPU ms per shadow map of the sun or moon drawn again (timelines)", basis: Basis::Fitted, source: "the same" },
		Price { key: "gpuSunBlur", value: Some(DESKTOP_CARD.sun_blur_ms), unit: "GPU ms per thousand tiles of the sun's or moon's shadow maps, 64 a map, for each draw that blurs them (timelines)", basis: Basis::Fitted, source: "the same counter over fights" },
		Price { key: "gpuSunCopy", value: Some(DESKTOP_CARD.sun_copy_ms), unit: "GPU ms per thousand tiles of the sun's or moon's shadow maps, 64 a map, copied from what rests (timelines)", basis: Basis::Fitted, source: "the same counter over fights" },
		Price { key: "gpuSunRemake", value: Some(DESKTOP_CARD.sun_remake_ms), unit: "GPU ms per thousand tiles of the sun's or moon's shadow maps, 64 a map, more where that copy is made again (timelines)", basis: Basis::Fitted, source: "the same counter over fights" },
		Price { key: "gpuMapTriangle", value: Some(DESKTOP_CARD.map_triangle_ms), unit: "GPU ms per million triangles in those (timelines)", basis: Basis::Fitted, source: "the same" },
		Price { key: "gpuMoving", value: Some(DESKTOP_CARD.moving_ms), unit: "GPU ms for motion with no known light grid block (timelines)", basis: Basis::Measured, source: "the same counter over two maps and two moments of a game, with one to seventy things moved" },
		Price { key: "gpuGridMade", value: Some(DESKTOP_CARD.grid_made_ms), unit: "GPU ms per new light grid block, up to four a frame (timelines)", basis: Basis::Measured, source: "the same counter after camera moves of up to 4096 studs" },
		Price { key: "gpuGridTracked", value: Some(DESKTOP_CARD.grid_tracked_ms), unit: "GPU ms per light grid build update with advancing recorded motion tracks and no visible block changes", basis: Basis::Fitted, source: "median residual in recorded fights on client 0.751, with each recording group left out in turn" },
		Price { key: "gpuGridStirred", value: Some(DESKTOP_CARD.grid_stirred_ms), unit: "GPU ms for one changed light grid block, interpolated to gpuGridFour (timelines)", basis: Basis::Measured, source: "the same counter with one part moving within one block" },
		Price { key: "gpuGridFour", value: Some(DESKTOP_CARD.grid_four_ms), unit: "GPU ms for four changed light grid blocks, interpolated to gpuGridEight (timelines)", basis: Basis::Fitted, source: "the same counter in held views and recorded attacks" },
		Price { key: "gpuGridEight", value: Some(DESKTOP_CARD.grid_eight_ms), unit: "GPU ms for eight or more changed light grid blocks (timelines)", basis: Basis::Fitted, source: "the same counter in held views and with up to 64 parts moving" },
		Price { key: "gpuLoading", value: Some(DESKTOP_CARD.loading_ms), unit: "GPU ms a frame in the first 0.8 s after a map comes into the world, including light grid work (timelines)", basis: Basis::Fitted, source: "the same counter over fights" },
		Price { key: "weights", value: Some(1.0), unit: "relative per-pixel weights in gpuUnits (textured 1.4, neon 0.8, glass 1.2, sky 0.3, blended 1.6, alpha SurfaceAppearance 2.0, particle 1.3, light 0.25, sun shadow 0.2)", basis: Basis::Estimated, source: "relative shading work, not measured per shader" },
		Price { key: "shadowRedraw", value: Some(super::attribute::SHADOW_REDRAW_SHARE), unit: "share of the casters' shadow triangles charged a frame", basis: Basis::Estimated, source: "Roblox caches shadow maps and redraws them as the camera moves" },
	]
}

/// The desktop summary for a map or recording. GPU time stands beside the CPU estimate.
pub const DESKTOP_FIDELITY: &str = concat!(
	"fidelity: desktop CPU ms estimates render time on one PC. In the original fit to 77 views and twelve recordings, ",
	"median errors were 3.2 % per view and 3.1 % per half second, or 4.1 % and 4.8 % leaving that map or recording out. ",
	"Desktop GPU ms is separate from ms. At full clock on one fast desktop card, median GPU error was 7.7 % per frame and 6.3 % per pooled half second across ten recorded scenes."
);

/// Calibration fidelity flags emitted in `analysis.json`.
pub fn fidelity(preset: &Preset, pixels: bool) -> serde_json::Value {
	let desktop = preset.uses_desktop_pricing();
	let mut map = serde_json::Map::new();
	map.insert("preset".into(), serde_json::json!(preset.name));
	map.insert("phone".into(), serde_json::json!(preset.phone));
	map.insert("pricing".into(), serde_json::json!(if desktop { "desktop" } else { "phone" }));
	map.insert("status".into(), serde_json::json!(if desktop || !pixels { "partial" } else { "calibrated" }));
	map.insert("cpuCalibrated".into(), serde_json::json!(true));
	map.insert("gpuCalibrated".into(), serde_json::json!(pixels));
	map.insert("pixelsCounted".into(), serde_json::json!(pixels));
	map.insert("cpuBasis".into(), serde_json::json!("fitted"));
	map.insert("gpuBasis".into(), serde_json::json!(if !pixels { "uncalibrated" } else if desktop { "fitted" } else { "anchored" }));
	map.insert("msIncludesGpu".into(), serde_json::json!(!desktop && pixels));
	map.insert("memoryBasis".into(), serde_json::json!("upper-bound-estimate"));
	map.insert("memoryCalibrated".into(), serde_json::json!(false));
	if desktop {
		map.insert(
			"cpuFit".into(),
			serde_json::json!({
				"reason": "Desktop CPU ms is the render CPU time of one desktop PC's client (Stats.RenderCPUFrameTime), from probes and a fit to 77 views of five maps and twelve recordings of a game, played and held still: 3.2 % off a view at the median, 4.1 % on a map left out of the fit, 3.1 % off half a second of a recording and 4.8 % where it is left out; screen GUIs are in it, their prices fitted to 19 grids and 59 stacks of a game's screens. It is that PC's, not every player's, and leaves scripts and physics out.",
				"settleWith": "The same views on other players' desktops.",
			}),
		);
		if pixels {
			map.insert(
				"gpuFit".into(),
				serde_json::json!({
					"card": DESKTOP_CARD.name,
					"meanMissPercent": 4.7,
					"reason": "GPU ms estimates Stats.RenderGPUFrameTime on one fast card at full clock. meanMissPercent describes the original fit to 78 views of five maps at 1280 x 720. Mean error was 5.3 % on a map left out and 6.9 % on 48 views at 1920 x 1080. With the current prices, 8,341 of 23,700 recorded frames and 139 of 335 pooled half seconds were within 5 %. A card with little to do clocks down and can take several times as long. The frame's ms counts CPU time alone.",
					"settleWith": "The same views on other players' graphics cards.",
				}),
			);
		} else {
			map.insert(
				"gpuRefusal".into(),
				serde_json::json!({
					"reason": "No pixels were counted (--no-pixels), and most of a GPU's time is theirs: gpuMs is null.",
					"settleWith": "The same run without --no-pixels.",
				}),
			);
		}
	} else if !pixels {
		map.insert("gpuRefusal".into(), serde_json::json!({
			"reason": "Pixel counts are missing or incomplete. The phone frame estimate omits the corresponding GPU work and waits.",
			"settleWith": "Count pixels for every view or frame without --no-pixels.",
		}));
	}
	serde_json::Value::Object(map)
}

/// Rendering costs explicitly not modeled or uncalibrated for this preset/quality.
pub fn unmodeled(preset: &Preset, quality: &Quality) -> Vec<serde_json::Value> {
	let mut items = vec![
		serde_json::json!({
			"kind": "lightGridCpu",
			"scope": "cpu",
			"reason": "Voxel light-grid CPU updates for local lights are unmeasured; lights that reach no pixel are listed with 0 ms saving.",
			"settleWith": "Measured light-grid CPU scope deltas while toggling local lights in a reference place.",
		}),
		serde_json::json!({
			"kind": "terrainAndGrass",
			"scope": "draws,gpu",
			"reason": "Terrain uses the generated solid, water and grass meshes. Their triangles and generic part costs are estimates of Roblox terrain work.",
			"settleWith": "Measure terrain batching, levels of detail, shading and grass coverage against matching Studio views.",
		}),
		serde_json::json!({
			"kind": "textureStreaming",
			"scope": "gpu,memory",
			"reason": "Runtime texture streaming bandwidth and VRAM pressure are not converted into frame ms; memory totals count every mip level of every referenced texture whether drawn or streamed (memory.client estimates what a desktop client loads, and a desktop timeline's loading what it loads again).",
			"settleWith": "Device memory-pressure and streaming-budget benchmarks.",
		}),
		serde_json::json!({
			"kind": "memoryUpperBound",
			"scope": "memory",
			"reason": "Memory totals are an upper-bound estimate over referenced authored mesh and texture assets (deduplicated by canonical asset id/URI), not measured client VRAM residency. Omitted: built-in material texture packs, plain primitive part geometry, Terrain voxels/Grass, UI/fonts, default Sky textures, per-instance posed skinning buffers and bone matrices, render targets, and driver padding.",
			"settleWith": "Live Roblox client or Studio memory-profiler capture on the same place and view set.",
		}),
		serde_json::json!({
			"kind": "mobileTextures",
			"scope": "memory",
			"reason": if preset.mobile.is_some() {
				"Full mip chains at upload dimensions use ETC2 (8 bytes per 4x4 block, 16 with alpha), RGBA8 for eligible uncompressed images and twice RGBA8 for GUI images. The GUI rule comes from desktop. Phone residency is unknown."
			} else {
				"Mobile texture bytes assume ETC2 at the uploaded image's size: 8 bytes per 4x4 block for an image without alpha, 16 with it. Which format a phone's client keeps an image in is not known here."
			},
			"settleWith": "Memory figures of a phone's client for the same place.",
		}),
	];
	if preset.uses_desktop_pricing() {
		items.push(serde_json::json!({
			"kind": "desktopGpuToFrame",
			"scope": "gpu",
			"reason": "How much of the GPU's time a desktop frame waits for is not measured: gpuMs (one card's) stands beside ms and is not in it. Not priced by itself: what a material costs beside another.",
			"settleWith": "Desktop frame times with the GPU as the limit, on several cards.",
		}));
	}
	if !quality.per_pixel_lights {
		items.push(serde_json::json!({
			"kind": "perPixelLightsDisabled",
			"scope": "gpu",
			"reason": "At graphics quality below 16, local lights use the voxel grid rather than per-pixel shading.",
			"settleWith": "Measure at quality 16+ for per-pixel local light shading cost.",
		}));
	}
	if let Some(bar) = quality.client_level {
		items.push(serde_json::json!({
			"kind": "clientQualityMapping",
			"scope": "culling,shadows",
			"reason": format!(
				"Client bar {bar} -> engine quality {} is the slider spread evenly over the levels (not measured), and sunShadows still uses Studio's edit switch (level >= 12) even though client sweeps have recorded shadow GPU time at bars 3-5 (engine 6-10).",
				quality.level
			),
			"settleWith": "Measure client slider bars 1-10 directly in the Roblox client for both distance culling and sun-shadow switches.",
		}));
	}
	if preset.mobile.is_some() {
		items.push(serde_json::json!({
			"kind": "mobileScreen",
			"scope": "cpu,gpu",
			"reason": "Phone prices use the original screen and quality 2 GPU anchor. ScreenGui draws and triangles pay generic rates. UI changes and rebuilds are not measured or priced separately.",
			"settleWith": "Measure the same views, including unchanged and rebuilt screens, on a phone at this size and render level.",
		}));
	}
	if preset.name == "phone" && quality.level == 2 {
		items.push(serde_json::json!({
			"kind": "phoneViewDistance",
			"scope": "culling",
			"reason": "The phone GPU price (gpuUnit) was set while quality 2 left out parts past 300 studs. It now draws them to 800 studs, as a Roblox client does, so GPU ms reads higher than the price was set to wherever much stands between the two.",
			"settleWith": "Set the phone GPU price again from the reference place's views at this view distance.",
		}));
	}
	items
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_cut_and_a_map_arriving_share_the_pass_with_moving_parts() {
		use crate::cost::attribute::CardWork;
		let card = DESKTOP_CARD;
		let mut work = CardWork::default();
		assert_eq!(card.grid_ms(&work), 0.0);
		work.moving = 1.0;
		assert_eq!(card.grid_ms(&work), card.moving_ms);
		work.grid_stirred = 1.0;
		assert_eq!(card.grid_ms(&work), card.grid_stirred_ms);
		work.grid_stirred = 4.0;
		assert_eq!(card.grid_ms(&work), card.grid_four_ms);
		work.grid_stirred = 6.0;
		assert!((card.grid_ms(&work) - (card.grid_four_ms + card.grid_eight_ms) / 2.0).abs() < 1e-12);
		work.grid_stirred = 256.0;
		assert_eq!(card.grid_ms(&work), card.grid_eight_ms);
		work.grid_made = 4.0;
		assert_eq!(card.grid_ms(&work), 4.0 * card.grid_made_ms);
		work.loading = 1.0;
		assert_eq!(card.grid_ms(&work), card.loading_ms);
		work.grid_made = 0.0;
		assert_eq!(card.grid_ms(&work), card.loading_ms);
	}

	#[test]
	fn sparse_decorations_only_break_neighboring_runs() {
		for pictures in [512, 1024, 4096] {
			let plain = GuiContent { objects: pictures, pictures, ..Default::default() };
			let once = GuiContent { strokes: 1, ..plain };
			let twice = GuiContent { strokes: 2, ..plain };
			let mixed = REMAKE.ms(&once) - REMAKE.ms(&plain);
			assert!((mixed - REMAKE.stroke_ms - 3.0 * REMAKE.kind_ms).abs() < 1e-12);
			assert!((REMAKE.ms(&twice) - REMAKE.ms(&once) - REMAKE.stroke_ms - 2.0 * REMAKE.kind_ms).abs() < 1e-12);
			let corner = GuiContent { corners: 1, ..plain };
			assert!((REMAKE.ms(&corner) - REMAKE.ms(&once) - REMAKE.corner_ms + REMAKE.stroke_ms).abs() < 1e-12);
		}
	}

	#[test]
	fn a_stroke_on_every_picture_keeps_the_full_mix() {
		let content = GuiContent { objects: 600, pictures: 600, strokes: 600, ..Default::default() };
		let sum = 600.0 * (REMAKE.object_ms + REMAKE.picture_ms + REMAKE.stroke_ms);
		let expected = REMAKE.screen_ms + 2.0 * REMAKE.kind_ms + REMAKE.mixed * sum;
		assert!((REMAKE.ms(&content) - expected).abs() < 1e-12);
	}

	#[test]
	fn mobile_launch_requires_counted_layers_for_calibration() {
		for preset in [Preset::named("phone").unwrap(), Preset::custom(960, 540, 5)] {
			let full = fidelity(&preset, true);
			assert_eq!(full["status"], "calibrated");
			assert_eq!(full["gpuBasis"], "anchored");
			assert_eq!(full["gpuCalibrated"], true);
			assert_eq!(full["msIncludesGpu"], true);
			let missing = fidelity(&preset, false);
			assert_eq!(missing["status"], "partial");
			assert_eq!(missing["gpuBasis"], "uncalibrated");
			assert_eq!(missing["gpuCalibrated"], false);
			assert_eq!(missing["msIncludesGpu"], false);
			assert_eq!(missing["pixelsCounted"], false);
			assert_eq!(missing["cpuCalibrated"], true);
			assert!(missing["gpuRefusal"]["reason"].is_string());
		}
	}

	#[test]
	fn desktop_preset_uses_its_own_cpu_prices_and_card_while_custom_keeps_phone() {
		let phone = Preset::named("phone").unwrap();
		let custom = Preset::custom(1920, 1080, 21);
		let desktop = Preset::named("desktop").unwrap();
		let p_prof = Profile::for_preset(&phone);
		let c_prof = Profile::for_preset(&custom);
		let d_prof = Profile::for_preset(&desktop);
		assert!(!p_prof.desktop && p_prof.gpu_ms_per_unit.is_some() && p_prof.gpu_to_frame.is_some());
		assert!(!c_prof.desktop && c_prof.draw_ms == p_prof.draw_ms && c_prof.gpu_ms_per_unit == p_prof.gpu_ms_per_unit);
		assert!(d_prof.desktop && d_prof.gpu_ms_per_unit.is_none() && d_prof.gpu_to_frame.is_none());
		assert_eq!((d_prof.frame_ms, d_prof.draw_ms, d_prof.beam_ms, d_prof.kilo_triangle_ms), (DESKTOP.frame_ms, DESKTOP.draw_ms, DESKTOP.beam_ms, 0.0));
		assert_eq!((p_prof.frame_ms, p_prof.group_ms, p_prof.emitter_ms, p_prof.particle_ms, p_prof.beam_ms), (0.0, 0.0, 0.0, 0.0, 0.0));
		let d_table = table_for(&desktop);
		assert!(d_table.iter().all(|p| !p.unit.to_ascii_lowercase().contains("phone")));
		assert!(p_prof.card.is_none() && c_prof.card.is_none() && d_prof.card.is_some() && d_prof.counted(true).card.is_some() && d_prof.counted(false).card.is_none());
		let clear = d_table.iter().find(|p| p.key == "gpuClear").unwrap();
		assert_eq!((clear.basis, clear.value), (Basis::Measured, Some(DESKTOP_CARD.clear_ms)));
		assert_eq!(d_table.iter().find(|p| p.key == "gpuToFrame").unwrap().value, None);
		let p_fid = fidelity(&phone, true);
		let c_fid = fidelity(&custom, true);
		let d_fid = fidelity(&desktop, true);
		assert_eq!((p_fid["cpuCalibrated"].as_bool(), p_fid["gpuCalibrated"].as_bool()), (Some(true), Some(true)));
		assert_eq!((c_fid["pricing"].as_str(), c_fid["gpuCalibrated"].as_bool()), (Some("phone"), Some(true)));
		assert_eq!((d_fid["cpuCalibrated"].as_bool(), d_fid["cpuBasis"].as_str(), d_fid["gpuCalibrated"].as_bool()), (Some(true), Some("fitted"), Some(true)));
		assert!(d_fid["gpuFit"]["card"].is_string() && d_fid["gpuRefusal"].is_null() && d_fid["msIncludesGpu"] == false);
		let unseen = fidelity(&desktop, false);
		assert!(unseen["gpuRefusal"]["settleWith"].is_string() && unseen["gpuFit"].is_null() && unseen["gpuCalibrated"] == false);
		let d_unm = unmodeled(&desktop, &Quality::of_scale(21, None, false));
		assert!(d_unm.iter().any(|item| item["kind"] == "desktopGpuToFrame"));
		assert!(!unmodeled(&custom, &Quality::of_scale(21, None, false)).iter().any(|item| item["kind"] == "desktopGpuToFrame"));
	}

	#[test]
	fn screen_layers_cost_the_card_even_when_their_quads_share_a_draw() {
		use crate::cost::attribute::{CardWork, ScreenWork, Work};
		let card = DESKTOP_CARD;
		assert_eq!(card.ms(&Work::default()), 0.0);
		// 2,000 faint full-screen frames keep the card busy for the measurements. The client read 4.15 us per layer.
		let mut work = Work {
			screens: 1.0,
			triangles: 4_000.0,
			screen_draws: ScreenWork { draws: 1.0, triangles: 4_000.0, ..Default::default() },
			card: CardWork { interface: 2_000.0 * 1280.0 * 720.0, ..Default::default() },
			..Default::default()
		};
		let batched = card.ms(&work);
		assert!((batched / 8.3 - 1.0).abs() < 0.05);
		work.screen_draws.draws = 16.0;
		assert!((card.ms(&work) - batched - 15.0 * card.interface_draw_ms / 1e3).abs() < 1e-12);
	}

	#[test]
	fn light_overlap_adds_to_the_existing_setup() {
		use crate::cost::attribute::{CardWork, Work};
		let us = |card| DESKTOP_CARD.ms(&Work { card, ..Default::default() }) * 1e3;
		let setup = CardWork { lamps: 32.0, ..Default::default() };
		assert!((us(setup) - 15.36).abs() < 1e-10);
		let full = CardWork { cluster_overflow_cells: 27.0, cluster_overflow_excess: 648.0, ..setup };
		assert!((us(full) - us(setup) - 19.664).abs() < 0.4);
		let sampled = CardWork { shadow_hits: 107_092.0, ..setup };
		assert!((us(sampled) - us(setup) - 1.57575).abs() < 1e-10);
		let shadow = CardWork { shadow_excess_hits: 325_312.0, ..setup };
		assert!((us(shadow) - us(setup) - 2.048).abs() < 0.11);
	}

	#[test]
	fn cutouts_beyond_ten_layers_still_cost_time() {
		use crate::cost::attribute::{CardWork, Work};
		let area = 512.0 * 512.0;
		let ms = |layers: f64, raw: f64| {
			let card = CardWork { cut: layers.min(10.0) * area, cut_raw: raw * area, ..Default::default() };
			DESKTOP_CARD.ms(&Work { card, ..Default::default() })
		};
		assert_eq!(ms(0.0, 0.0), 0.0);
		let ten = ms(10.0, 10.0);
		assert!((ten - 2.621_44 * DESKTOP_CARD.cut_ms).abs() < 1e-12);
		assert_eq!(ms(10.0, 0.0), ten);
		// Median of four paired differences on the same mesh at full clock in client 0.751.
		assert!((ms(96.0, 96.0) - ten - 0.278_152).abs() < 1e-12);
		assert!((ms(32.0, 32.0) - ten - 0.278_152 * 22.0 / 86.0).abs() < 1e-12);
	}

	#[test]
	fn particles_behind_a_wall_still_cost_the_card_time() {
		use crate::cost::attribute::{CardWork, Work};
		let work = Work { card: CardWork { pass_only: 4096.0, ..Default::default() }, ..Default::default() };
		let added = DESKTOP_CARD.ms(&work);
		// Added ms over the wall alone, two sizes at 720p and at 1080p.
		for read in [0.0725, 0.07455, 0.0709, 0.06995] {
			assert!((added - read).abs() <= 0.05 * read, "{added} ms for {read}");
		}
	}

	#[test]
	fn gradients_cost_by_the_area_they_cover() {
		use crate::cost::attribute::{CardWork, ScreenWork, Work};
		let pixels = 16.0 * 1920.0 * 1080.0;
		let mut work = Work {
			screens: 1.0,
			triangles: 32.0,
			screen_draws: ScreenWork { draws: 16.0, triangles: 32.0, ..Default::default() },
			card: CardWork { interface: pixels, interface_gradient: pixels, ..Default::default() },
			..Default::default()
		};
		// 16 full-window layers over the same empty view, with and without gradients, client 0.751 at a high clock.
		let ms = DESKTOP_CARD.ms(&work);
		assert!((ms / 0.19725 - 1.0).abs() < 0.05);
		work.card.interface_gradient = 0.0;
		work.screen_draws.draws = 1.0;
		assert!((DESKTOP_CARD.ms(&work) / 0.1513 - 1.0).abs() < 0.05);
	}

	#[test]
	fn a_card_prices_views_as_the_client_read_them() {
		let mut near = 0;
		// client 0.751, 1280 x 720, that card at full clock, the camera ten seconds and more in its place: millions of opaque pixels, triangles and
		// vertices, thousands of copies and groups, millions of lit pixels, lights in the view, millions of fragments of see-through parts, of leaves and
		// particles, thousands of particles, millions of fragments of ribbons; ms read
		// (notes/cost.md "Desktop GPU")
		for (name, [pixels, triangles, vertices, copies, groups, lit, lamps, clear, cut, particles, quads, ribbons], read) in [
			("a church, first, north", [0.612, 0.0050, 0.0003, 0.0070, 0.0050, 0.422, 16.0, 0.0, 0.0, 14.55, 1.177, 0.575], 0.328),
			("a church, second, east", [0.685, 0.0024, 0.0001, 0.0060, 0.0050, 1.481, 22.0, 0.0, 0.0, 11.605, 0.553, 0.225], 0.322),
			("a church, third, south", [0.922, 0.0019, 0.0001, 0.0030, 0.0030, 0.723, 9.0, 0.0, 0.0, 8.013, 0.409, 0.0], 0.231),
			("a church, fourth, west", [0.506, 0.0037, 0.0001, 0.0050, 0.0050, 0.0717, 14.0, 0.0, 0.0, 25.09, 0.561, 0.364], 0.403),
			("a town, first, north", [0.623, 0.0130, 0.0115, 0.0360, 0.0280, 0.214, 18.0, 0.0, 0.0, 6.187, 0.944, 0.446], 0.268),
			("a town, second, east", [0.922, 0.0520, 0.0777, 0.169, 0.0540, 3.39, 42.0, 0.432, 0.0, 9.935, 1.096, 0.298], 0.438),
			("a town, third, south", [0.922, 0.0069, 0.0072, 0.0200, 0.0100, 0.524, 9.0, 0.0, 0.0, 6.342, 0.41, 0.0], 0.220),
			("a town, fourth, west", [0.506, 0.0053, 0.0020, 0.0090, 0.0340, 0.0701, 16.0, 0.0, 0.0, 22.681, 0.569, 0.365], 0.426),
			("a wood, first, north", [0.456, 0.326, 0.628, 0.613, 0.133, 0.0, 0.0, 0.574, 4.678, 15.848, 6.776, 0.0849], 0.792),
			("a wood, second, east", [0.73, 0.176, 0.328, 0.266, 0.0730, 0.0, 0.0, 0.144, 2.321, 23.718, 5.478, 0.521], 0.670),
			("a wood, third, south", [0.835, 0.221, 0.456, 0.426, 0.0720, 0.0, 0.0, 0.855, 2.602, 21.965, 1.441, 0.543], 0.620),
			("a wood, fourth, west", [0.311, 0.172, 0.368, 0.234, 0.0160, 0.0, 0.0, 0.352, 4.629, 0.221, 2.369, 0.0], 0.447),
			("a city, first, north", [0.915, 0.271, 0.351, 0.181, 0.502, 0.14, 17.0, 0.0065, 0.0693, 3.524, 3.949, 0.0068], 0.397),
			("a city, second, east", [0.718, 0.63, 0.944, 0.508, 0.45, 0.0185, 8.0, 0.0000, 0.452, 12.835, 1.414, 0.541], 0.579),
			("a city, third, south", [0.921, 0.169, 0.228, 0.128, 0.3, 0.0333, 10.0, 0.0, 0.0255, 1.69, 1.383, 0.0011], 0.302),
			("a city, fourth, west", [0.915, 0.465, 0.657, 0.471, 1.153, 0.907, 41.0, 0.0000, 0.107, 1.862, 5.092, 0.0230], 0.529),
			("a hall, second, west", [0.922, 0.287, 0.476, 0.18, 0.0770, 1.07, 84.0, 0.0503, 0.309, 14.297, 3.532, 0.82], 0.531),
			("a hall, second, east", [0.922, 0.0618, 0.105, 0.0270, 0.0160, 0.0, 8.0, 0.0, 0.186, 4.129, 0.217, 0.0], 0.212),
			("a hall, third, south", [0.922, 0.171, 0.289, 0.0580, 0.0500, 0.0, 23.0, 0.0, 0.0, 2.759, 1.496, 0.0973], 0.280),
			("a hall, fourth, north", [0.922, 0.302, 0.506, 0.135, 0.0900, 0.0, 73.0, 0.0, 0.0, 3.453, 3.009, 0.0], 0.413),
		] {
			let million = |count: f64| count * 1e6;
			let card = crate::cost::attribute::CardWork {
				copies: copies * 1e3,
				vertices: million(vertices),
				solid_passes: f64::from(pixels > 0.0),
				shading_passes: [clear, cut, particles, ribbons, lit].into_iter().filter(|&count| count > 0.0).count() as f64,
				lamps,
				clear: million(clear),
				cut: million(cut),
				cut_raw: million(cut),
				particles: million(particles),
				quads: quads * 1e3,
				ribbons: million(ribbons),
				..Default::default()
			};
			let work = crate::cost::attribute::Work { frames: 1.0, screen_pixels: 1280.0 * 720.0, pixels: million(pixels), triangles: million(triangles), groups: groups * 1e3, light_pixels: million(lit), card, ..Default::default() };
			let ms = DESKTOP_CARD.ms(&work);
			let off = (ms / read - 1.0_f64).abs();
			assert!(off < 0.2, "{name}: {ms:.3} ms for {read}");
			near += usize::from(off <= 0.05);
		}
		assert!(near >= 10, "{near} of 20 views within 5 %");
	}

	#[test]
	fn the_wall_and_window_each_pay_for_setup_and_area() {
		use crate::cost::attribute::{CardWork, Work};
		// Client 0.751 at quality 21, the median of three rounds at 1088 by 612.
		let empty = Work { frames: 1.0, screen_pixels: 1088.0 * 612.0, ..Default::default() };
		let base = DESKTOP_CARD.ms(&empty);
		assert!((base / 0.096 - 1.0).abs() < 0.05);
		let card = CardWork { solid_passes: 1.0, copies: 1.0, vertices: 24.0, ..Default::default() };
		let wall = Work { pixels: empty.screen_pixels, triangles: 12.0, groups: 1.0, card, ..empty };
		let added = DESKTOP_CARD.ms(&wall) - base;
		assert!((added / 0.0223 - 1.0).abs() < 0.05);
	}
}
