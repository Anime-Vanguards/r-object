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
/// What a frame costs a desktop PC's CPU to render, in ms ([`Desktop`]): Stats.RenderCPUFrameTime of client 0.751 on one desktop PC, its cores kept quiet, at
/// quality 21, 2026-12-25 (notes/cost.md "Desktop prices"). An emitter, its particles, a beam and a draw were each put in and out of a bare place in turn,
/// seen and behind a wall. What parts cost beyond that (`part_draw_ms`, `group_ms`, `part_ms`) is fitted with those four held, as what is shown adds to a
/// view of nothing: to 77 views of five maps (26 to 5,268 parts) and 264 half seconds of eight recordings of a game held still, on the counts made here,
/// every emitter as full as it gets. The prices miss a map's view by 5.1 % at the median, 45 % of them by 5 % at most and none by more than 16 %; fitted
/// without the view's map they miss it by 6.0 %. Triangles read nothing.
///
/// What motion adds on top ([`super::motion`]), in a timeline alone, from `mover_ms` on: read in that client from 1 to 200 of a kind changed every
/// frame, in turn with the same held still, but for those from `shadow_draw_ms` to `lamp_waiting_ms`, fitted to eight recordings of a game and to 22 readings
/// of lamps (notes/cost.md "What motion costs").
///
/// What interface adds, from `screens` on: read in that client with hundreds of a kind put in and out of a view of nothing in turn, and with the
/// ScreenGuis of a game ([`SCREENS`], [`REMAKE`]; notes/cost.md "What interface costs").
pub const DESKTOP: Desktop = Desktop { frame_ms: 1.39, draw_ms: 0.000_5, part_draw_ms: 0.003, part_ms: 0.000_066, group_ms: 0.000_95, emitter_ms: 0.0025, particle_ms: 0.000_184, beam_ms: 0.0027, mover_ms: 0.000_85, shadows_ms: 0.11, shadow_draw_ms: 0.001_7, lamp_map_ms: 0.002_2, lamp_part_ms: 0.000_028, lamp_waiting_ms: 0.007_7, emitters_changed_ms: 0.085, emitter_changed_ms: 0.014_7, picture_changed_ms: 0.008_1, mesh_changed_ms: 0.003_8, faded_ms: 0.005_8, screens: SCREENS, gui_ms: 0.001_2, gui_triangle_ms: 0.000_09, remake: REMAKE, name_ms: 0.003, viewport_ms: 0.010_6, viewport_changed_ms: 0.023, viewport_part_ms: 0.003_17, gui_changed_ms: 0.004_7 };

/// What the ScreenGuis of a view cost a desktop PC's CPU at rest, in ms: one fit of client 0.751's 19 grids of 1 to 2,000 of a kind and 35 different screens
/// of a game at 1920 x 1080 and 1280 x 720, whole and one ScreenGui at a time (notes/cost.md "What interface costs"). The grids come out 3.2 % off at the
/// median, the screens 8.2 %, 14 of them within 5 % and 21 within 10 %; two readings of one screen lie 12 to 24 us apart.
pub const SCREENS: Screens = Screens {
	view_ms: 0.03,
	again_ms: 0.000_076,
	rounded_ms: 0.000_226,
	gradient_ms: 0.000_33,
	plain_ms: 0.000_065,
	picture_ms: 0.000_133,
	letters_ms: 0.000_095,
	own_ms: 0.000_053,
	soft_ms: 0.000_008,
	shadow_ms: 0.001_45,
};

/// The prices of what ScreenGuis draw ([`SCREENS`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Screens {
	/// A view in which any draws.
	pub view_ms: f64,
	/// A draw that looks like one of the two before it, of whatever ScreenGui, in place of [`Desktop::draw_ms`]: pictures by their file, letters all alike,
	/// rounded corners by their size and radius, and what joins no other draw (a UIStroke, a CanvasGroup, a ViewportFrame) all alike too.
	pub again_ms: f64,
	/// More of a draw with rounded corners, and of an object with a UIGradient.
	pub rounded_ms: f64,
	pub gradient_ms: f64,
	/// A triangle of a plain background, of a picture or a scroll bar, of a letter, and of what joins no other draw.
	pub plain_ms: f64,
	pub picture_ms: f64,
	pub letters_ms: f64,
	pub own_ms: f64,
	/// One that softens an edge of what is turned.
	pub soft_ms: f64,
	/// A UIShadow with all of its triangles.
	pub shadow_ms: f64,
}

/// What a ScreenGui holds and shows, as far as it costs the client to make it again (`super::gui_content`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuiContent {
	/// Objects outside the view or cut off by a clip, left out of the counts below.
	pub outside: u32,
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
	/// How many different looks its draws have ([`Screens::again_ms`]).
	pub looks: u32,
}

/// What each of a ScreenGui's [`GuiContent`] costs the CPU as the client makes it again, in ms ([`REMAKE`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Remake {
	/// A frame in which any ScreenGui is made again.
	pub frame_ms: f64,
	/// The ScreenGui itself, whatever it holds and whether or not it starts a draw.
	pub screen_ms: f64,
	/// Each kind it shows of pictures, texts, strokes round a frame, gradients, corners and shadows; and each look its draws have.
	pub kind_ms: f64,
	pub look_ms: f64,
	pub outside_ms: f64,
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
			(self.mixed - 1.0) * (sum - nested - f64::from(content.backgrounds) * self.background_ms)
		} else if kinds == 0 {
			// A group of plain frames left together keeps the full price of those frames.
			(self.mixed - 1.0) * f64::from(content.steady_frames) * (self.object_ms + self.background_ms)
		} else {
			0.0
		};
		self.screen_ms + kinds as f64 * self.kind_ms + f64::from(content.looks) * self.look_ms + sum + extra + f64::from(content.outside) * self.outside_ms
	}
}

/// What making a ScreenGui again costs a desktop PC's CPU: what each of a kind costs is from grids of 200 to 1,000 of it in client 0.751, in turn with the same at
/// rest; what the frame, each ScreenGui, each kind and look in it and their mix cost is one fit of 21 such grids and 36 screens of a game, whole
/// and one ScreenGui at a time (notes/cost.md "What interface costs"). The grids come out 2.4 % off at the median, the screens 4.9 %, 18 of them within
/// 5 % and 27 within 10 %.
pub const REMAKE: Remake = Remake { frame_ms: 0.02, screen_ms: 0.001_4, kind_ms: 0.006, look_ms: 0.000_65, outside_ms: 0.000_01, object_ms: 0.000_48, holder_ms: 0.000_31, background_ms: 0.000_05, picture_ms: 0.000_66, text_ms: 0.001_39, glyph_ms: 0.000_117, text_stroke_ms: 0.000_2, stroke_glyph_ms: 0.000_116, stroke_ms: 0.000_69, gradient_ms: 0.001_37, corner_ms: 0.000_47, shadow_ms: 0.000_73, slice_ms: 0.000_14, mixed: 1.26 };

/// A desktop PC's render CPU prices ([`DESKTOP`]).
#[derive(Clone, Copy, Debug)]
pub struct Desktop {
	/// Whatever is drawn.
	pub frame_ms: f64,
	/// A draw, whatever it draws.
	pub draw_ms: f64,
	/// More of a draw of parts, their Decals or Textures in the world. (Those of a place differ in mesh, material and look; parts alike but for one
	/// property, each drawn alone, cost `draw_ms`.)
	pub part_draw_ms: f64,
	/// A part in the place, drawn or not.
	pub part_ms: f64,
	/// The parts of one batch in one cell of the world ([`crate::lod::GROUP_CELL`]) that are in the view, however many, seen or hidden.
	pub group_ms: f64,
	/// An emitter in the view with particles, seen or hidden: occlusion takes its draw away, not the making of its particles.
	pub emitter_ms: f64,
	/// A particle of those.
	pub particle_ms: f64,
	/// A beam or a trail in the view, seen or hidden.
	pub beam_ms: f64,
	/// A part that changed since the frame before.
	pub mover_ms: f64,
	/// A frame in which any shadow map is drawn again, and each draw of the sun's or moon's.
	pub shadows_ms: f64,
	pub shadow_draw_ms: f64,
	/// A light's shadow map drawn again, one of the six of a PointLight; each part of the groups whose box it meets, casting or not; and a light with a map due
	/// that waits for its turn ([`super::motion::Lit`]).
	pub lamp_map_ms: f64,
	pub lamp_part_ms: f64,
	pub lamp_waiting_ms: f64,
	/// A frame in which any emitter changed, and each of them ([`super::motion::Change`]).
	pub emitters_changed_ms: f64,
	pub emitter_changed_ms: f64,
	pub picture_changed_ms: f64,
	pub mesh_changed_ms: f64,
	/// A part given another Transparency, on top of `mover_ms`.
	pub faded_ms: f64,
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

/// What a frame costs one named graphics card, in ms: [`Card`], fitted together to Stats.RenderGPUFrameTime of client 0.751 over 59 views of five maps
/// and 12 moments of four recorded ultimates at 1280 x 720 and quality 21, the card held at its full clock (notes/cost.md "Desktop GPU").
/// Two passes of the client differ by 6.4 %; the fit misses a map view by 7.4 % and a recorded moment by 11.7 % on average, 7.8 % and 12.9 %
/// where the map or the recording was left out of it. A card at a lower clock, as one that has little to do, reads several times more.
pub const DESKTOP_CARD: Card = Card { name: "one fast desktop card", frame_ms: 0.0682, screen_ms: 0.0712, opaque_ms: 0.0228, blended_ms: 0.00421, light_ms: 0.00766, draw_ms: 0.00138, shadow_triangle_ms: 0.622 };

/// A graphics card's prices ([`DESKTOP_CARD`]); pixels by the million, so that they hold at any resolution.
#[derive(Clone, Copy, Debug)]
pub struct Card {
	pub name: &'static str,
	/// Whatever is drawn.
	pub frame_ms: f64,
	/// A million pixels of the window, whatever is on them (the sky and the full-screen passes).
	pub screen_ms: f64,
	/// A million opaque pixels in front.
	pub opaque_ms: f64,
	/// A million blended fragments: see-through parts, decals, particles, beams and trails alike, however transparent.
	pub blended_ms: f64,
	/// A million pixels lit by one local light.
	pub light_ms: f64,
	/// A draw call.
	pub draw_ms: f64,
	/// A million triangles of shadow maps drawn again (a timeline's: [`super::motion`]).
	pub shadow_triangle_ms: f64,
}

impl Card {
	/// The GPU ms of a view's or an instance's counts; `frames` is 1 on the view itself alone.
	pub fn ms(&self, work: &super::attribute::Work) -> f64 {
		work.frames * self.frame_ms
			+ work.screen_pixels / 1e6 * self.screen_ms
			+ work.pixels / 1e6 * self.opaque_ms
			+ work.blended / 1e6 * self.blended_ms
			+ work.light_pixels / 1e6 * self.light_ms
			+ work.draws * self.draw_ms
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
	/// What a frame costs before anything is drawn, more of a draw of parts, and more of a group of parts, an emitter, a particle and a beam in the view:
	/// measured on the desktop alone ([`DESKTOP`]), 0 on phones, whose fitted prices hold them.
	pub frame_ms: f64,
	pub part_draw_ms: f64,
	pub group_ms: f64,
	pub emitter_ms: f64,
	pub particle_ms: f64,
	pub beam_ms: f64,
	/// What motion adds in a timeline ([`super::motion`]), the desktop's alone too.
	pub mover_ms: f64,
	pub shadows_ms: f64,
	pub shadow_draw_ms: f64,
	pub lamp_map_ms: f64,
	pub lamp_part_ms: f64,
	pub lamp_waiting_ms: f64,
	pub emitters_changed_ms: f64,
	pub emitter_changed_ms: f64,
	pub picture_changed_ms: f64,
	pub mesh_changed_ms: f64,
	pub faded_ms: f64,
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
				part_draw_ms: DESKTOP.part_draw_ms,
				group_ms: DESKTOP.group_ms,
				emitter_ms: DESKTOP.emitter_ms,
				particle_ms: DESKTOP.particle_ms,
				beam_ms: DESKTOP.beam_ms,
				mover_ms: DESKTOP.mover_ms,
				shadows_ms: DESKTOP.shadows_ms,
				shadow_draw_ms: DESKTOP.shadow_draw_ms,
				lamp_map_ms: DESKTOP.lamp_map_ms,
				lamp_part_ms: DESKTOP.lamp_part_ms,
				lamp_waiting_ms: DESKTOP.lamp_waiting_ms,
				emitters_changed_ms: DESKTOP.emitters_changed_ms,
				emitter_changed_ms: DESKTOP.emitter_changed_ms,
				picture_changed_ms: DESKTOP.picture_changed_ms,
				mesh_changed_ms: DESKTOP.mesh_changed_ms,
				faded_ms: DESKTOP.faded_ms,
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
				part_draw_ms: 0.0,
				group_ms: 0.0,
				emitter_ms: 0.0,
				particle_ms: 0.0,
				beam_ms: 0.0,
				mover_ms: 0.0,
				shadows_ms: 0.0,
				shadow_draw_ms: 0.0,
				lamp_map_ms: 0.0,
				lamp_part_ms: 0.0,
				lamp_waiting_ms: 0.0,
				emitters_changed_ms: 0.0,
				emitter_changed_ms: 0.0,
				picture_changed_ms: 0.0,
				mesh_changed_ms: 0.0,
				faded_ms: 0.0,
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
}

impl Preset {
	/// Device pixels per GUI point, independent of the sampling resolution.
	const PHONE_SCALE: u32 = 3;

	/// `phone`: 844 x 390 points at 3x (2532 x 1170, an iPhone of the 13-15 class), graphics quality 2
	/// (most phones run below 4: no sun shadows, voxel lights, no bloom). `desktop`: 1920 x 1080 at
	/// quality 21 (Studio's highest, where r-object's rules were measured).
	pub fn named(name: &str) -> Option<Self> {
		match name {
			"phone" => Some(Self { name: name.into(), width: 2532, height: 1170, analysis_scale: Self::PHONE_SCALE, quality: 2, phone: true }),
			"desktop" => Some(Self { name: name.into(), width: 1920, height: 1080, analysis_scale: 2, quality: 21, phone: false }),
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
		Self { name: "custom".into(), width, height, analysis_scale: scale, quality, phone: false }
	}

	/// Whether this preset explicitly requested desktop pricing (`--preset desktop`).
	pub fn uses_desktop_pricing(&self) -> bool {
		self.name == "desktop"
	}

	/// The view's size in GUI pixels: a phone's hold three of its own each way, as its pixels are counted.
	pub fn gui_size(&self) -> [f32; 2] {
		let scale = if self.phone { Self::PHONE_SCALE } else { 1 };
		[self.width, self.height].map(|length| length as f32 / scale as f32)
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
	let cpu_source = "fitted to Stats.RenderCPUFrameTime over 77 views of five maps and eight recordings of a game held still in client 0.751 on one desktop PC (quality 21): 5.1 % off a view at the median, 6.0 % on a map left out of the fit; other PCs are faster or slower";
	let probe_source = "Stats.RenderCPUFrameTime with hundreds of them put in and out of a bare place in turn, seen and behind a wall";
	let motion_source = "Stats.RenderCPUFrameTime in client 0.751 on that PC, 1 to 200 of a kind changed every frame in turn with the same held still";
	let shadow_source = "fitted to Stats.RenderCPUFrameTime over eight recordings of a game played again in that client, each half second beside the same picture held still, and over 22 readings of lamps; the other prices given";
	let gui_source = "Stats.RenderCPUFrameTime in client 0.751 on that PC with hundreds of them put in and out of a view of nothing in turn";
	let hud_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over 19 grids of 1 to 2,000 of a kind and 35 screens of a game: the grids 3.2 % off at the median, the screens 8.2 %";
	let remake_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over grids of 200 to 1,000 of a kind, one frame beside them moved every frame";
	let whole_source = "fitted to Stats.RenderCPUFrameTime in client 0.751 on that PC over 21 such grids and 36 screens of a game: the grids 2.4 % off at the median, the screens 4.9 %";
	let gpu_source = "fitted to Stats.RenderGPUFrameTime in client 0.751 on one fast desktop card at full clock, quality 21: 8.1 % off a view on average; other cards are faster or slower";
	vec![
		Price { key: "frame", value: Some(profile.frame_ms), unit: "desktop CPU render ms a frame, whatever is drawn", basis: Basis::Fitted, source: cpu_source },
		Price { key: "draw", value: Some(profile.draw_ms), unit: "desktop CPU render ms per draw call", basis: Basis::Measured, source: probe_source },
		Price { key: "partDraw", value: Some(profile.part_draw_ms), unit: "desktop CPU render ms more per draw call of parts, their Decals or Textures", basis: Basis::Fitted, source: cpu_source },
		Price { key: "part", value: Some(profile.part_ms), unit: "desktop CPU render ms per part in the place", basis: Basis::Fitted, source: cpu_source },
		Price { key: "group", value: Some(profile.group_ms), unit: "desktop CPU render ms per batch of parts in a 128 x 64 x 128 cell of the view, seen or hidden", basis: Basis::Fitted, source: cpu_source },
		Price { key: "emitter", value: Some(profile.emitter_ms), unit: "desktop CPU render ms per emitter with particles in the view, seen or hidden", basis: Basis::Measured, source: probe_source },
		Price { key: "particle", value: Some(profile.particle_ms), unit: "desktop CPU render ms per particle in the view, seen or hidden", basis: Basis::Measured, source: probe_source },
		Price { key: "beam", value: Some(profile.beam_ms), unit: "desktop CPU render ms per beam or trail in the view, seen or hidden", basis: Basis::Measured, source: probe_source },
		Price { key: "kiloTriangle", value: Some(profile.kilo_triangle_ms), unit: "desktop CPU render ms per 1,000 triangles drawn", basis: Basis::Fitted, source: "the same views: none to be read" },
		Price { key: "mover", value: Some(profile.mover_ms), unit: "desktop CPU render ms per part that changed since the frame before (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "shadows", value: Some(profile.shadows_ms), unit: "desktop CPU render ms more of a timeline's frame in which any shadow map is drawn again", basis: Basis::Measured, source: motion_source },
		Price { key: "shadowDraw", value: Some(profile.shadow_draw_ms), unit: "desktop CPU render ms per draw of a shadow map of the sun or moon drawn again (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampMap", value: Some(profile.lamp_map_ms), unit: "desktop CPU render ms per shadow map of a light drawn again, up to six for a PointLight (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampPart", value: Some(profile.lamp_part_ms), unit: "desktop CPU render ms per part, with CastShadow or without, of the 128 x 64 x 128 cells and Humanoids' models whose box each of those maps meets (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "lampWaiting", value: Some(profile.lamp_waiting_ms), unit: "desktop CPU render ms per light with a shadow map to draw again beyond the eight that a frame draws (timelines)", basis: Basis::Fitted, source: shadow_source },
		Price { key: "emittersChanged", value: Some(profile.emitters_changed_ms), unit: "desktop CPU render ms more of a timeline's frame in which any emitter changed", basis: Basis::Measured, source: motion_source },
		Price { key: "emitterChanged", value: Some(profile.emitter_changed_ms), unit: "desktop CPU render ms per emitter given a property, on a part resized or on an Attachment moved in its part (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "pictureChanged", value: Some(profile.picture_changed_ms), unit: "desktop CPU render ms per Decal or Texture given another picture, colour or transparency (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "meshChanged", value: Some(profile.mesh_changed_ms), unit: "desktop CPU render ms per SpecialMesh scaled or changed (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "faded", value: Some(profile.faded_ms), unit: "desktop CPU render ms more per part given another Transparency (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "screens", value: Some(profile.screens.view_ms), unit: "desktop CPU render ms more of a frame in which any ScreenGui draws", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenDrawAgain", value: Some(profile.screens.again_ms), unit: "desktop CPU render ms per draw of a ScreenGui that looks like one of the two before it, instead of draw", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenRounded", value: Some(profile.screens.rounded_ms), unit: "desktop CPU render ms more per draw of a ScreenGui with rounded corners", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenGradient", value: Some(profile.screens.gradient_ms), unit: "desktop CPU render ms more per object of a ScreenGui with a UIGradient", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenPlainTriangle", value: Some(profile.screens.plain_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's backgrounds", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenPictureTriangle", value: Some(profile.screens.picture_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's pictures and scroll bars", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenLetterTriangle", value: Some(profile.screens.letters_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's letters (two a glyph)", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenOwnTriangle", value: Some(profile.screens.own_ms), unit: "desktop CPU render ms per triangle of a ScreenGui's UIStrokes, CanvasGroups, ViewportFrames and sliced pictures with rounded corners", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenSoftTriangle", value: Some(profile.screens.soft_ms), unit: "desktop CPU render ms per triangle that softens an edge of what a ScreenGui draws turned", basis: Basis::Fitted, source: hud_source },
		Price { key: "screenShadow", value: Some(profile.screens.shadow_ms), unit: "desktop CPU render ms per UIShadow of a ScreenGui, with all of its triangles", basis: Basis::Measured, source: gui_source },
		Price { key: "gui", value: Some(profile.gui_ms), unit: "desktop CPU render ms per BillboardGui or SurfaceGui in the view", basis: Basis::Measured, source: gui_source },
		Price { key: "guiTriangle", value: Some(profile.gui_triangle_ms), unit: "desktop CPU render ms per triangle of a BillboardGui, SurfaceGui, name or health bar (two a glyph, ten a name's; the soft edges of turned objects left out)", basis: Basis::Measured, source: gui_source },
		Price { key: "remakeFrame", value: Some(profile.remake.frame_ms), unit: "desktop CPU render ms more of a timeline's frame in which anything in any ScreenGui changed", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeScreen", value: Some(profile.remake.screen_ms), unit: "desktop CPU render ms per ScreenGui with anything in it changed (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeKind", value: Some(profile.remake.kind_ms), unit: "desktop CPU render ms per kind of picture, text, frame stroke, gradient, corner or shadow that a ScreenGui with anything in it changed shows (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeLook", value: Some(profile.remake.look_ms), unit: "desktop CPU render ms per different look of the draws of a ScreenGui with anything in it changed (timelines)", basis: Basis::Fitted, source: whole_source },
		Price { key: "remakeOutside", value: Some(profile.remake.outside_ms), unit: "desktop CPU render ms per GuiObject outside the view or clipped away in a changed ScreenGui (timelines)", basis: Basis::Fitted, source: "2,000 frames out of the view, each by itself or under one parent, against as many of another ScreenGui" },
		Price { key: "remakeObject", value: Some(profile.remake.object_ms), unit: "desktop CPU render ms per shown GuiObject of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeHolder", value: Some(profile.remake.holder_ms), unit: "desktop CPU render ms per shown GuiObject that holds others, more, of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
		Price { key: "remakeBackground", value: Some(profile.remake.background_ms), unit: "desktop CPU render ms per shown background of each ScreenGui with anything in it changed (timelines), before remakeMixed", basis: Basis::Fitted, source: remake_source },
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
		Price { key: "remakeMixed", value: Some(profile.remake.mixed), unit: "times the sum for two or more kinds of picture, text, frame stroke, gradient, corner or shadow together, leaving out backgrounds and holders past one per leaf, or on groups of unchanged plain frames", basis: Basis::Fitted, source: "600 things of six kinds in turn, flat and five deep, against each kind in a grid of its own" },
		Price { key: "name", value: Some(profile.name_ms), unit: "desktop CPU render ms per Humanoid whose name draws, on top of its draw and triangles", basis: Basis::Measured, source: gui_source },
		Price { key: "viewport", value: Some(profile.viewport_ms), unit: "desktop CPU render ms per ViewportFrame a ScreenGui draws, whatever its world holds", basis: Basis::Measured, source: gui_source },
		Price { key: "viewportChanged", value: Some(profile.viewport_changed_ms), unit: "desktop CPU render ms per ViewportFrame with anything of its world changed (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "viewportPart", value: Some(profile.viewport_part_ms), unit: "desktop CPU render ms per part of that world, moved or not", basis: Basis::Measured, source: motion_source },
		Price { key: "guiChanged", value: Some(profile.gui_changed_ms), unit: "desktop CPU render ms per BillboardGui or SurfaceGui in the view with anything in it changed (timelines)", basis: Basis::Measured, source: motion_source },
		Price { key: "gpuToFrame", value: None, unit: "uncalibrated on desktop (gpuMs is given beside ms, not in it)", basis: Basis::Uncalibrated, source: "how much of the GPU's time a desktop frame waits for is not measured" },
		Price { key: "gpuFrame", value: Some(DESKTOP_CARD.frame_ms), unit: "GPU ms a frame, whatever is drawn", basis: Basis::Fitted, source: gpu_source },
		Price { key: "gpuScreen", value: Some(DESKTOP_CARD.screen_ms), unit: "GPU ms per million pixels of the window", basis: Basis::Fitted, source: "the same views at two window sizes" },
		Price { key: "gpuOpaque", value: Some(DESKTOP_CARD.opaque_ms), unit: "GPU ms per million opaque pixels", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "gpuBlended", value: Some(DESKTOP_CARD.blended_ms), unit: "GPU ms per million blended fragments (see-through parts, decals, particles, beams, trails)", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "gpuLight", value: Some(DESKTOP_CARD.light_ms), unit: "GPU ms per million pixels a local light holds", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "gpuDraw", value: Some(DESKTOP_CARD.draw_ms), unit: "GPU ms per draw call", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "gpuShadowTriangle", value: Some(DESKTOP_CARD.shadow_triangle_ms), unit: "GPU ms per million triangles of shadow maps drawn again (timelines)", basis: Basis::Fitted, source: "the same fit" },
		Price { key: "weights", value: Some(1.0), unit: "relative per-pixel weights in gpuUnits (textured 1.4, neon 0.8, glass 1.2, sky 0.3, blended 1.6, alpha SurfaceAppearance 2.0, particle 1.3, light 0.25, sun shadow 0.2)", basis: Basis::Estimated, source: "relative shading work, not measured per shader" },
		Price { key: "shadowRedraw", value: Some(super::attribute::SHADOW_REDRAW_SHARE), unit: "share of the casters' shadow triangles charged a frame", basis: Basis::Estimated, source: "Roblox caches shadow maps and redraws them as the camera moves" },
	]
}

/// Calibration fidelity flags emitted in `analysis.json`.
pub fn fidelity(preset: &Preset, pixels: bool) -> serde_json::Value {
	let desktop = preset.uses_desktop_pricing();
	let mut map = serde_json::Map::new();
	map.insert("preset".into(), serde_json::json!(preset.name));
	map.insert("phone".into(), serde_json::json!(preset.phone));
	map.insert("pricing".into(), serde_json::json!(if desktop { "desktop" } else { "phone" }));
	map.insert("status".into(), serde_json::json!(if desktop { "partial" } else { "calibrated" }));
	map.insert("cpuCalibrated".into(), serde_json::json!(true));
	map.insert("gpuCalibrated".into(), serde_json::json!(!desktop || pixels));
	map.insert("pixelsCounted".into(), serde_json::json!(pixels));
	map.insert("cpuBasis".into(), serde_json::json!("fitted"));
	map.insert("gpuBasis".into(), serde_json::json!(if !desktop { "anchored" } else if pixels { "fitted" } else { "uncalibrated" }));
	map.insert("msIncludesGpu".into(), serde_json::json!(!desktop));
	map.insert("memoryBasis".into(), serde_json::json!("upper-bound-estimate"));
	map.insert("memoryCalibrated".into(), serde_json::json!(false));
	if desktop {
		map.insert(
			"cpuFit".into(),
			serde_json::json!({
				"reason": "Desktop CPU ms is the render CPU time of one desktop PC's client (Stats.RenderCPUFrameTime), from probes and a fit to 77 views of five maps and eight recordings of a game held still: 5.1 % off a view at the median, 6.0 % on a map left out of the fit, every emitter as full as it gets; screen GUIs are in it, their prices fitted to seven HUDs. It is that PC's, not every player's, and leaves scripts and physics out.",
				"settleWith": "The same views on other players' desktops.",
			}),
		);
		if pixels {
			map.insert(
				"gpuFit".into(),
				serde_json::json!({
					"card": DESKTOP_CARD.name,
					"meanMissPercent": 8.1,
					"reason": "Desktop GPU ms is the GPU time of one card at its full clock (Stats.RenderGPUFrameTime), fitted to 59 views of five maps (7.4 % off on average, 7.8 % on a map left out of the fit) and 12 moments of four recorded ultimates (11.7 % and 12.9 %); two passes of the client differ by 6.4 %. It is that card's, not every player's, a card with little to do clocks down and reads several times more, and ms does not include it.",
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
			"reason": "Roblox Terrain voxels and Terrain Grass are not drawn or counted.",
			"settleWith": "Terrain voxel/grass draw and pixel support in the renderer.",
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
			"reason": "Mobile texture bytes assume ETC2 at the uploaded image's size: 8 bytes per 4x4 block for an image without alpha, 16 with it. Which format a phone's client keeps an image in is not known here.",
			"settleWith": "Memory figures of a phone's client for the same place.",
		}),
	];
	if preset.uses_desktop_pricing() {
		items.push(serde_json::json!({
			"kind": "desktopGpuToFrame",
			"scope": "gpu",
			"reason": "How much of the GPU's time a desktop frame waits for is not measured: gpuMs (one card's) stands beside ms and is not in it. Not priced by themselves: DepthOfField (0.06 to 0.14 ms at 1280 x 720 on that card), triangles, and what a material costs beside another.",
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
		assert_eq!((p_prof.frame_ms, p_prof.part_draw_ms, p_prof.group_ms, p_prof.emitter_ms, p_prof.particle_ms, p_prof.beam_ms), (0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
		let d_table = table_for(&desktop);
		assert!(d_table.iter().all(|p| !p.unit.to_ascii_lowercase().contains("phone")));
		assert!(p_prof.card.is_none() && c_prof.card.is_none() && d_prof.card.is_some() && d_prof.counted(true).card.is_some() && d_prof.counted(false).card.is_none());
		let blended = d_table.iter().find(|p| p.key == "gpuBlended").unwrap();
		assert_eq!((blended.basis, blended.value), (Basis::Fitted, Some(DESKTOP_CARD.blended_ms)));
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
	fn a_card_prices_views_as_the_client_read_them() {
		// client 0.751, 1280 x 720, that card at full clock: viewports of opaque pixels, blended layers and lights, draws, millions of
		// shadow triangles drawn again; ms read (notes/cost.md "Desktop GPU")
		let view = 1280.0 * 720.0;
		for (name, [opaque, blended, light, draws, shadow], read) in [
			("map A, east", [0.48, 1.28, 0.01, 16.00, 0.00], 0.17),
			("map B, north", [0.66, 16.22, 0.46, 25.00, 0.00], 0.24),
			("map E, north", [0.99, 4.07, 0.15, 126.00, 0.00], 0.30),
			("map C, north", [1.00, 12.98, 0.31, 133.00, 0.00], 0.40),
			("map D, north", [0.50, 50.13, 0.00, 158.00, 0.00], 0.49),
			("a recording at 24.17 s", [1.00, 8.13, 3.20, 76.00, 0.23], 0.42),
			("a second at 31.88 s", [0.90, 37.14, 2.33, 132.00, 1.52], 1.30),
			("a third at 21.81 s", [1.00, 9.98, 0.32, 21.00, 0.00], 0.27),
			("a fourth at 15.59 s", [1.00, 0.00, 0.00, 26.00, 0.06], 0.24),
		] {
			let work = crate::cost::attribute::Work { frames: 1.0, screen_pixels: view, pixels: opaque * view, blended: blended * view, light_pixels: light * view, draws, ..Default::default() };
			let ms = DESKTOP_CARD.ms(&work) + shadow * DESKTOP_CARD.shadow_triangle_ms;
			assert!((ms / read - 1.0).abs() < 0.18, "{name}: {ms:.3} ms for {read}");
		}
	}
}
