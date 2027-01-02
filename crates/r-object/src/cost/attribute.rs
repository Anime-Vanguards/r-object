//! Who pays for what in each view: every draw call, triangle, pixel, blended layer, light evaluation
//! and shadow triangle charged to the instance that causes it, priced by preset
//! ([`super::prices`]), and rolled up the instance tree (place, folder, model, part) so an agent can
//! go from a whole map down to the part that costs.
//!
//! - Draw calls: a batch's draws shared among the copies it draws (a part drawn alone pays its own).
//! - Triangles: what each copy draws at its level of detail.
//! - Parts: every part in the place costs the render queue and culling each frame, drawn or not.
//! - Pixels: the opaque pixels a part is in front at, by how it shades; blended fragments of see-through
//!   parts, decals and effects each time they shade; light evaluations charged to the light.
//! - The card of a desktop: what see-through things draw twice under a far blur, vertices, copies, leaves, lights
//!   in the view and shadow maps drawn again ([`CardWork`]), each charged to what causes it.
//! - Shadows: where the quality draws sun shadows, the triangles each caster within their reach draws
//!   into the shadow maps (cached by Roblox and redrawn as the camera moves: a share is charged).
//! - Sky, clouds, atmosphere and post effects: charged to their instances in Lighting, Terrain or the current camera.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use rbx_dom_weak::types::Ref;
use serde::Serialize;

use super::ids::InstanceIds;
use super::motion::{Change, Motion};
use super::pixels::ViewPixels;
use super::prices::{self, Preset, Quality};
use super::timeline::{FUTURE, SHADOW_MAP};
use super::{Analysis, Kind, Pass, QuadKind, SHADOW, ScreenDraw, ViewCost};
use crate::render::camera::Camera;
use crate::scene::load::Document;
use crate::scene::{Geometry, Scene, props};

/// The share of the casters' shadow triangles charged each frame: Roblox caches its shadow maps and
/// redraws them as the camera moves (cost-probes sh1: a full redraw of 15 draws after a change, 3 a
/// frame while the camera moves). Estimated.
pub const SHADOW_REDRAW_SHARE: f64 = 0.25;

/// Full-screen features: viewport-units per frame (estimated, [`prices::weight`]'s scale).
pub fn feature_units(class: &str) -> Option<f64> {
	Some(match class {
		"Atmosphere" => 0.15,
		"Clouds" => 0.6,
		"BloomEffect" => 0.5,
		"DepthOfFieldEffect" => 0.8,
		"SunRaysEffect" => 0.4,
		"BlurEffect" => 0.6,
		"ColorCorrectionEffect" => 0.1,
		"ColorGradingEffect" => 0.1,
		_ => return None,
	})
}

/// Work and its price, for one instance in one view or summed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
	pub draws: f64,
	pub triangles: f64,
	/// Opaque pixels in front, at the preset's resolution.
	pub pixels: f64,
	/// Blended fragments (overdraw): see-through parts, decals, particles, beams, trails.
	pub blended: f64,
	/// Local light evaluations a light causes: the opaque pixels in its range (on a light).
	pub light_pixels: f64,
	/// The same evaluations as the surfaces see them: the lights over each of its pixels (on a part;
	/// charged to the lights, so the two never add up to more than one count).
	pub lit_pixels: f64,
	pub shadow_triangles: f64,
	/// Parts in the place.
	pub parts: f64,
	/// 1 for the view itself, on what no instance owns: a frame's cost before anything is drawn (`prices::Profile::frame_ms`).
	pub frames: f64,
	/// Batches of parts in the view, one for each cell of the world they stand in, shared among their parts; what occlusion hides counts too, as in the three below.
	pub groups: f64,
	/// Emitters in the view.
	pub emitters: f64,
	/// Emitters in the view without a particle at this moment; counted for a desktop alone.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub idle_emitters: f64,
	/// Emitters anywhere in the place that run and have no particle in the view; the same.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub away_emitters: f64,
	/// 1 for the view itself where the sun or the moon has shadows; the same.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub sunlit: f64,
	/// What occlusion culling does for the view, on the view itself ([`super::OcclusionWork`]): the pixels of what it tests, on a view 256 pixels wide, and
	/// the vertex positions of the occluders it draws first; counted for a desktop alone.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub tested_pixels: f64,
	#[serde(default, skip_serializing_if = "is_zero")]
	pub occluder_positions: f64,
	/// The window's pixels, on the view itself (`prices::Card::screen_ms`).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub screen_pixels: f64,
	/// Particles in the view.
	pub particles: f64,
	/// Beams and trails in the view.
	pub beams: f64,
	/// 1 for the view itself where a ScreenGui draws (`prices::Screens::view_ms`).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub screens: f64,
	/// BillboardGuis and SurfaceGuis in the view.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub guis: f64,
	/// The triangles of the ScreenGuis, BillboardGuis, SurfaceGuis, names and health bars but those that soften the edges of what is turned; `triangles` holds them all.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub gui_triangles: f64,
	/// ScreenGui counts for desktop and explicit phone screens. Only desktop has separate prices for them.
	#[serde(default, skip_serializing_if = "ScreenWork::is_empty")]
	pub screen_draws: ScreenWork,
	/// What a desktop's card draws it by, apart from `triangles`, `pixels`, `light_pixels` and `screen_pixels`; counted where the pixels are.
	#[serde(default, skip_serializing_if = "CardWork::is_empty")]
	pub card: CardWork,
	/// ViewportFrames that a ScreenGui draws.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub viewports: f64,
	/// Humanoids whose name draws.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub names: f64,
	/// Parts that changed since the frame before (a timeline priced for a desktop alone, as `shadow_draws`: [`add_motion`]).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub movers: f64,
	/// Decals and Textures on those parts.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub carried: f64,
	/// Draws of the shadow maps drawn again for them ([`add_motion`] prices them).
	#[serde(default, skip_serializing_if = "is_zero")]
	pub shadow_draws: f64,
	/// Changes since the frame before that cost more than a part that moves ([`Change`]): emitters, pictures, meshes, faded parts, GUIs.
	#[serde(default, skip_serializing_if = "is_zero")]
	pub changes: f64,
	/// Relative GPU shading/overdraw work in viewport-units (1.0 = one viewport of opaque Plastic).
	pub gpu_units: f64,
	pub cpu_ms: f64,
	/// GPU ms: a phone's, or on the desktop preset one card's ([`prices::DESKTOP_CARD`]); `None` (`null` in JSON) on that preset where no pixels were counted.
	pub gpu_ms: Option<f64>,
	/// Frame ms: CPU plus the GPU's share of the waits on phones, CPU ms alone on the desktop preset.
	pub ms: f64,
}

impl Default for Work {
	fn default() -> Self {
		Self {
			draws: 0.0,
			triangles: 0.0,
			pixels: 0.0,
			blended: 0.0,
			light_pixels: 0.0,
			lit_pixels: 0.0,
			shadow_triangles: 0.0,
			parts: 0.0,
			frames: 0.0,
			groups: 0.0,
			emitters: 0.0,
			idle_emitters: 0.0,
			away_emitters: 0.0,
			sunlit: 0.0,
			tested_pixels: 0.0,
			occluder_positions: 0.0,
			screen_pixels: 0.0,
			particles: 0.0,
			beams: 0.0,
			screens: 0.0,
			guis: 0.0,
			gui_triangles: 0.0,
			screen_draws: ScreenWork::default(),
			card: CardWork::default(),
			viewports: 0.0,
			names: 0.0,
			movers: 0.0,
			carried: 0.0,
			shadow_draws: 0.0,
			changes: 0.0,
			gpu_units: 0.0,
			cpu_ms: 0.0,
			gpu_ms: Some(0.0),
			ms: 0.0,
		}
	}
}

impl Work {
	pub fn empty_for(profile: &prices::Profile) -> Self {
		Self {
			gpu_ms: (profile.gpu_ms_per_unit.is_some() || profile.card.is_some()).then_some(0.0),
			..Self::default()
		}
	}

	pub fn add(&mut self, other: &Work) {
		self.draws += other.draws;
		self.triangles += other.triangles;
		self.pixels += other.pixels;
		self.blended += other.blended;
		self.light_pixels += other.light_pixels;
		self.lit_pixels += other.lit_pixels;
		self.shadow_triangles += other.shadow_triangles;
		self.parts += other.parts;
		self.frames += other.frames;
		self.groups += other.groups;
		self.emitters += other.emitters;
		self.idle_emitters += other.idle_emitters;
		self.away_emitters += other.away_emitters;
		self.sunlit += other.sunlit;
		self.tested_pixels += other.tested_pixels;
		self.occluder_positions += other.occluder_positions;
		self.screen_pixels += other.screen_pixels;
		self.particles += other.particles;
		self.beams += other.beams;
		self.screens += other.screens;
		self.guis += other.guis;
		self.gui_triangles += other.gui_triangles;
		self.screen_draws = self.screen_draws.with(&other.screen_draws, |a, b| a + b);
		self.card = self.card.with(&other.card, |a, b| a + b);
		self.viewports += other.viewports;
		self.names += other.names;
		self.movers += other.movers;
		self.carried += other.carried;
		self.shadow_draws += other.shadow_draws;
		self.changes += other.changes;
		self.gpu_units += other.gpu_units;
		self.cpu_ms += other.cpu_ms;
		self.gpu_ms = match (self.gpu_ms, other.gpu_ms) {
			(Some(a), Some(b)) => Some(a + b),
			_ => None,
		};
		self.ms += other.ms;
	}

	pub fn scaled(&self, by: f64) -> Work {
		Work {
			draws: self.draws * by,
			triangles: self.triangles * by,
			pixels: self.pixels * by,
			blended: self.blended * by,
			light_pixels: self.light_pixels * by,
			lit_pixels: self.lit_pixels * by,
			shadow_triangles: self.shadow_triangles * by,
			parts: self.parts * by,
			frames: self.frames * by,
			groups: self.groups * by,
			emitters: self.emitters * by,
			idle_emitters: self.idle_emitters * by,
			away_emitters: self.away_emitters * by,
			sunlit: self.sunlit * by,
			tested_pixels: self.tested_pixels * by,
			occluder_positions: self.occluder_positions * by,
			screen_pixels: self.screen_pixels * by,
			particles: self.particles * by,
			beams: self.beams * by,
			screens: self.screens * by,
			guis: self.guis * by,
			gui_triangles: self.gui_triangles * by,
			screen_draws: self.screen_draws.each(|count| count * by),
			card: self.card.each(|count| count * by),
			viewports: self.viewports * by,
			names: self.names * by,
			movers: self.movers * by,
			carried: self.carried * by,
			shadow_draws: self.shadow_draws * by,
			changes: self.changes * by,
			gpu_units: self.gpu_units * by,
			cpu_ms: self.cpu_ms * by,
			gpu_ms: self.gpu_ms.map(|v| v * by),
			ms: self.ms * by,
		}
	}

	pub fn minus(&self, other: &Work) -> Work {
		let mut out = *self;
		out.add(&other.scaled(-1.0));
		out
	}

	/// Rounded for output: counts to 0.01, ms and gpuUnits to 1e-4 (the same run gives the same digits).
	pub fn rounded(&self) -> Work {
		let r = |value: f64, step: f64| (value / step).round() * step;
		Work {
			draws: r(self.draws, 0.01),
			triangles: r(self.triangles, 0.01),
			pixels: r(self.pixels, 0.01),
			blended: r(self.blended, 0.01),
			light_pixels: r(self.light_pixels, 0.01),
			lit_pixels: r(self.lit_pixels, 0.01),
			shadow_triangles: r(self.shadow_triangles, 0.01),
			parts: r(self.parts, 0.01),
			frames: r(self.frames, 0.01),
			groups: r(self.groups, 0.01),
			emitters: r(self.emitters, 0.01),
			idle_emitters: r(self.idle_emitters, 0.01),
			away_emitters: r(self.away_emitters, 0.01),
			sunlit: r(self.sunlit, 0.01),
			tested_pixels: r(self.tested_pixels, 1.0),
			occluder_positions: r(self.occluder_positions, 1.0),
			screen_pixels: r(self.screen_pixels, 0.01),
			particles: r(self.particles, 0.01),
			beams: r(self.beams, 0.01),
			screens: r(self.screens, 0.01),
			guis: r(self.guis, 0.01),
			gui_triangles: r(self.gui_triangles, 0.01),
			screen_draws: self.screen_draws.each(|count| r(count, 0.01)),
			card: self.card.each(|count| r(count, 0.01)),
			viewports: r(self.viewports, 0.01),
			names: r(self.names, 0.01),
			movers: r(self.movers, 0.01),
			carried: r(self.carried, 0.01),
			shadow_draws: r(self.shadow_draws, 0.01),
			changes: r(self.changes, 0.01),
			gpu_units: r(self.gpu_units, 1e-4),
			cpu_ms: r(self.cpu_ms, 1e-4),
			gpu_ms: self.gpu_ms.map(|v| r(v, 1e-4)),
			ms: r(self.ms, 1e-4),
		}
	}

	/// Keep light coverage in the report even when a voxel grid replaces per-pixel lighting.
	fn priced_in_view(self, units: f64, profile: &prices::Profile, quality: &Quality) -> Work {
		if profile.card.is_none() || quality.per_pixel_lights {
			return self.priced(units, profile);
		}
		let card = CardWork { lit: 0.0, pane_lit: 0.0, cluster_overflow_cells: 0.0, cluster_overflow_excess: 0.0, shadow_hits: 0.0, shadow_excess_hits: 0.0, ..self.card };
		let billable = Work { light_pixels: 0.0, card, ..self };
		Work { light_pixels: self.light_pixels, card: self.card, ..billable.priced(units, profile) }
	}

	/// The prices applied for `profile`: CPU from the counts, GPU units recorded always, GPU ms and
	/// GPU wait share added only when the profile has GPU calibration (otherwise `gpu_ms` is `None`).
	fn priced(mut self, units: f64, profile: &prices::Profile) -> Work {
		self.gpu_units += units;
		// Phone screen draws still pay the generic draw price, even when reported in detail.
		let separately_priced = if profile.desktop { self.screen_draws } else { ScreenWork::default() };
		self.cpu_ms += (self.draws - separately_priced.draws) * profile.draw_ms
			+ separately_priced.ms(&profile.screens)
			+ self.triangles / 1000.0 * profile.kilo_triangle_ms
			+ self.parts * profile.part_ms
			+ self.frames * profile.frame_ms
			+ self.groups * profile.group_ms
			+ self.emitters * profile.emitter_ms
			+ self.idle_emitters * profile.idle_emitter_ms
			+ self.away_emitters * profile.away_emitter_ms
			+ (self.tested_pixels / 1e6).sqrt() * profile.tested_ms
			+ self.occluder_positions / 1000.0 * profile.occluder_kilo_position_ms
			+ self.sunlit * profile.sunlit_ms
			+ self.particles * profile.particle_ms
			+ self.beams * profile.beam_ms
			+ self.screens * profile.screens.view_ms
			+ self.guis * profile.gui_ms
			+ (self.gui_triangles - separately_priced.triangles) * profile.gui_triangle_ms
			+ self.viewports * profile.viewport_ms
			+ self.names * profile.name_ms
			+ self.movers * profile.mover_ms
			+ self.carried * profile.carried_ms
			+ self.shadow_triangles * SHADOW_REDRAW_SHARE / 1000.0 * profile.kilo_triangle_ms;
		if let (Some(gpu_ms_per_unit), Some(gpu_to_frame)) = (profile.gpu_ms_per_unit, profile.gpu_to_frame) {
			let gpu_ms = self.gpu_ms.unwrap_or(0.0) + self.gpu_units * gpu_ms_per_unit;
			self.gpu_ms = Some(gpu_ms);
			self.ms = self.cpu_ms + gpu_ms * gpu_to_frame;
		} else {
			self.gpu_ms = profile.card.map(|card| card.ms(&self));
			self.ms = self.cpu_ms;
		}
		self
	}
}

/// What the draws of ScreenGuis cost a desktop's CPU by ([`prices::Screens`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenWork {
	/// The ScreenGuis that draw, in a draw of their own or in another's.
	pub guis: f64,
	/// Of the draws, all of theirs, then those with a look that none before them has and those that look like one of the two before them.
	pub draws: f64,
	pub first: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub again: f64,
	/// Of `gui_triangles`, all of theirs.
	pub triangles: f64,
	/// Those with rounded corners.
	#[serde(skip_serializing_if = "is_zero")]
	pub rounded: f64,
	/// The objects with a UIGradient.
	#[serde(skip_serializing_if = "is_zero")]
	pub gradients: f64,
	/// Of the triangles, those of backgrounds, of pictures and scroll bars, of letters, and of what joins no other draw.
	#[serde(skip_serializing_if = "is_zero")]
	pub plain_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub picture_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub letter_triangles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub own_triangles: f64,
	/// UIShadows, whose triangles are in none of the kinds above.
	#[serde(skip_serializing_if = "is_zero")]
	pub shadows: f64,
}

impl ScreenWork {
	/// One draw's: `hard` triangles and `soft` ones.
	fn of(draw: ScreenDraw, hard: f64, soft: f64) -> Self {
		let one = |counts: bool| f64::from(u8::from(counts));
		let of = |kind: QuadKind| if draw.kind == kind { hard } else { 0.0 };
		Self {
			guis: 0.0,
			draws: 1.0,
			first: one(draw.first),
			again: one(draw.again),
			triangles: hard,
			rounded: one(draw.rounded),
			gradients: f64::from(draw.gradients),
			plain_triangles: of(QuadKind::Plain),
			picture_triangles: of(QuadKind::Picture),
			letter_triangles: of(QuadKind::Letters),
			own_triangles: of(QuadKind::Own),
			shadows: if draw.kind == QuadKind::Shadow { (hard + soft) / f64::from(2 * SHADOW.all) } else { 0.0 },
		}
	}

	/// Each count with the other's.
	fn with(&self, other: &ScreenWork, of: impl Fn(f64, f64) -> f64) -> ScreenWork {
		ScreenWork {
			guis: of(self.guis, other.guis),
			draws: of(self.draws, other.draws),
			first: of(self.first, other.first),
			again: of(self.again, other.again),
			triangles: of(self.triangles, other.triangles),
			rounded: of(self.rounded, other.rounded),
			gradients: of(self.gradients, other.gradients),
			plain_triangles: of(self.plain_triangles, other.plain_triangles),
			picture_triangles: of(self.picture_triangles, other.picture_triangles),
			letter_triangles: of(self.letter_triangles, other.letter_triangles),
			own_triangles: of(self.own_triangles, other.own_triangles),
			shadows: of(self.shadows, other.shadows),
		}
	}

	fn each(&self, of: impl Fn(f64) -> f64) -> ScreenWork {
		self.with(self, |count, _| of(count))
	}

	fn is_empty(&self) -> bool {
		*self == ScreenWork::default()
	}

	/// All but the view's own share.
	fn ms(&self, prices: &prices::Screens) -> f64 {
		self.guis * prices.gui_ms
			+ (self.draws - self.again) * prices.draw_ms
			+ self.first * prices.first_ms
			+ self.again * prices.again_ms
			+ self.rounded * prices.rounded_ms
			+ self.gradients * prices.gradient_ms
			+ self.plain_triangles * prices.plain_ms
			+ self.picture_triangles * prices.picture_ms
			+ self.letter_triangles * prices.letters_ms
			+ self.own_triangles * prices.own_ms
			+ self.shadows * prices.shadow_ms
	}
}

/// What a desktop's card draws a view by ([`prices::Card`]). What a far blur has draw in both of its lists ([`super::FarBlur`]) counts twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardWork {
	/// Pixels covered by ScreenGui layers before those with the same texture join a draw. Letters are counted separately.
	#[serde(skip_serializing_if = "is_zero")]
	pub interface: f64,
	/// Pixels of ScreenGui glyphs, repeated for each outline.
	#[serde(skip_serializing_if = "is_zero")]
	pub letters: f64,
	/// Of both counts above, pixels of layers with a UIGradient.
	#[serde(skip_serializing_if = "is_zero")]
	pub interface_gradient: f64,
	/// The parts drawn, each copy by itself, and the vertices of what they draw.
	#[serde(skip_serializing_if = "is_zero")]
	pub copies: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub vertices: f64,
	/// Setup once for the solid pass and once for each active kind of shading, shared across the view.
	#[serde(skip_serializing_if = "is_zero")]
	pub solid_passes: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub shading_passes: f64,
	/// One composite for visible, depth-tested Highlight outlines without fill.
	#[serde(skip_serializing_if = "is_zero")]
	pub outline_passes: f64,
	/// Of `blended`, the fragments of see-through parts and of the pictures on any part, but those of see-through Neon and Glass.
	#[serde(skip_serializing_if = "is_zero")]
	pub clear: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub neon: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub glass: f64,
	/// Those of parts that the alpha of a SurfaceAppearance cuts out (a tree's leaves), no more than [`super::pixels::SHADED_LAYERS`] a pixel.
	#[serde(skip_serializing_if = "is_zero")]
	pub cut: f64,
	/// Cutout fragments in front of opaque depth before the per-pixel limit. Includes `cut`.
	#[serde(skip_serializing_if = "is_zero")]
	pub cut_raw: f64,
	/// Distinct pixels covered by cutouts, counted once across the view.
	#[serde(skip_serializing_if = "is_zero")]
	pub cut_pixels: f64,
	/// Of `cut_pixels`, those where the limit discarded layers.
	#[serde(skip_serializing_if = "is_zero")]
	pub cut_over_limit: f64,
	/// Particle fragments behind opaque depth, excluded from `particles`.
	#[serde(skip_serializing_if = "is_zero")]
	pub particles_hidden: f64,
	/// Beam and trail fragments behind opaque depth, excluded from `ribbons`.
	#[serde(skip_serializing_if = "is_zero")]
	pub ribbons_hidden: f64,
	/// Those of particles, and of beams and trails.
	#[serde(skip_serializing_if = "is_zero")]
	pub particles: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub ribbons: f64,
	/// The particles drawn, whatever their size.
	#[serde(skip_serializing_if = "is_zero")]
	pub quads: f64,
	/// Particles left in the shared pass when the emitter loses its own draw.
	#[serde(skip_serializing_if = "is_zero")]
	pub pass_only: f64,
	/// The lights over `clear`, as `light_pixels` has them over the opaque pixels.
	#[serde(skip_serializing_if = "is_zero")]
	pub lit: f64,
	/// Of `lit`, evaluations at the pane's own surface.
	#[serde(skip_serializing_if = "is_zero")]
	pub pane_lit: f64,
	/// The lights whose reach is in the view, whatever they light.
	#[serde(skip_serializing_if = "is_zero")]
	pub lamps: f64,
	/// Camera-space cells reached by more than eight lights.
	#[serde(skip_serializing_if = "is_zero")]
	pub cluster_overflow_cells: f64,
	/// Entries beyond eight across those cells.
	#[serde(skip_serializing_if = "is_zero")]
	pub cluster_overflow_excess: f64,
	/// All opaque hits from local lights with shadows enabled.
	#[serde(skip_serializing_if = "is_zero")]
	pub shadow_hits: f64,
	/// Shadow-casting light evaluations beyond the first per opaque pixel.
	#[serde(skip_serializing_if = "is_zero")]
	pub shadow_excess_hits: f64,
	/// The window's pixels under a DepthOfFieldEffect with a FarIntensity, under one with a NearIntensity (wherever its focus lies: client 0.751 takes as long
	/// for one that has nothing near to blur), and under a SunRaysEffect.
	#[serde(skip_serializing_if = "is_zero")]
	pub field: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub near_field: f64,
	/// Of `field` and `near_field`, window pixels where the blur uses a level half as wide and tall as the window.
	#[serde(skip_serializing_if = "is_zero")]
	pub field_half: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub near_field_half: f64,
	/// Of `near_field`, window pixels where the level is a quarter as wide and tall.
	#[serde(skip_serializing_if = "is_zero")]
	pub near_field_quarter: f64,
	/// Each direction of the blur starts a pass. Count those at the window's size and on a smaller level separately.
	#[serde(skip_serializing_if = "is_zero")]
	pub field_full_passes: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub field_small_passes: f64,
	/// Window pixels and passes of the winning BlurEffect, separate from depth of field.
	#[serde(skip_serializing_if = "is_zero")]
	pub blur: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub blur_passes: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub rays: f64,
	/// The shadow maps of lights and of the sun or moon drawn again (a timeline's: [`add_motion`]), and the triangles in them.
	#[serde(skip_serializing_if = "is_zero")]
	pub lamp_maps: f64,
	/// Those of the lights' that are drawn over a copy of what rests in them.
	#[serde(skip_serializing_if = "is_zero")]
	pub lamp_copies: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub sun_maps: f64,
	/// The tiles gone over in the sun's or moon's, 64 of them a map: by the draws that blur them, by those that copy what rests, and those whose copy is
	/// made again.
	#[serde(skip_serializing_if = "is_zero")]
	pub sun_blurred: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub sun_copied: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub sun_remade: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub map_triangles: f64,
	/// 1 in a timeline's frame in which anything in the view moves, a part with a Transparency of 1 too, or whose shadow falls into it, however much of it.
	#[serde(skip_serializing_if = "is_zero")]
	pub moving: f64,
	/// New blocks in the camera's grid of light and blocks reached by a group that changed.
	#[serde(skip_serializing_if = "is_zero")]
	pub grid_made: f64,
	#[serde(skip_serializing_if = "is_zero")]
	pub grid_stirred: f64,
	/// A build during recorded motion with no changed group assigned to a visible block.
	#[serde(skip_serializing_if = "is_zero")]
	pub grid_tracked: f64,
	/// 1 while a map coming into the world keeps the same pass busy.
	#[serde(skip_serializing_if = "is_zero")]
	pub loading: f64,
}

impl CardWork {
	fn depth_of_field(far: f32, near: f32, window: f64, height: u32) -> Self {
		use crate::render::post;
		let field = if far > 0.0 { window } else { 0.0 };
		let near_field = if near > 0.0 { window } else { 0.0 };
		// Price the steps seen in client 0.751's timings. They are sharper than the bounds measured from pictures in post.
		const HALF: f32 = 0.22;
		const QUARTER: f32 = 0.36;
		let far_small = far >= HALF;
		let near_small = near >= HALF;
		let quarter = near >= QUARTER && height > post::DOF_NEAR_SMALL_VIEW;
		let passes = |a: bool, b: bool| f64::from(a) + f64::from(b);
		CardWork {
			field,
			near_field,
			field_half: if far_small { field } else { 0.0 },
			near_field_half: if near_small && !quarter { near_field } else { 0.0 },
			near_field_quarter: if quarter { near_field } else { 0.0 },
			field_full_passes: passes(far > 0.0 && !far_small, near > 0.0 && !near_small),
			field_small_passes: passes(far_small, near_small),
			..Default::default()
		}
	}

	/// Each count with the other's.
	fn with(&self, other: &CardWork, of: impl Fn(f64, f64) -> f64) -> CardWork {
		CardWork {
			interface: of(self.interface, other.interface),
			letters: of(self.letters, other.letters),
			interface_gradient: of(self.interface_gradient, other.interface_gradient),
			copies: of(self.copies, other.copies),
			vertices: of(self.vertices, other.vertices),
			solid_passes: of(self.solid_passes, other.solid_passes),
			shading_passes: of(self.shading_passes, other.shading_passes),
			outline_passes: of(self.outline_passes, other.outline_passes),
			clear: of(self.clear, other.clear),
			neon: of(self.neon, other.neon),
			glass: of(self.glass, other.glass),
			cut: of(self.cut, other.cut),
			cut_raw: of(self.cut_raw, other.cut_raw),
			cut_pixels: of(self.cut_pixels, other.cut_pixels),
			cut_over_limit: of(self.cut_over_limit, other.cut_over_limit),
			particles_hidden: of(self.particles_hidden, other.particles_hidden),
			ribbons_hidden: of(self.ribbons_hidden, other.ribbons_hidden),
			particles: of(self.particles, other.particles),
			ribbons: of(self.ribbons, other.ribbons),
			quads: of(self.quads, other.quads),
			pass_only: of(self.pass_only, other.pass_only),
			lit: of(self.lit, other.lit),
			pane_lit: of(self.pane_lit, other.pane_lit),
			lamps: of(self.lamps, other.lamps),
			cluster_overflow_cells: of(self.cluster_overflow_cells, other.cluster_overflow_cells),
			cluster_overflow_excess: of(self.cluster_overflow_excess, other.cluster_overflow_excess),
			shadow_hits: of(self.shadow_hits, other.shadow_hits),
			shadow_excess_hits: of(self.shadow_excess_hits, other.shadow_excess_hits),
			field: of(self.field, other.field),
			near_field: of(self.near_field, other.near_field),
			field_half: of(self.field_half, other.field_half),
			near_field_half: of(self.near_field_half, other.near_field_half),
			near_field_quarter: of(self.near_field_quarter, other.near_field_quarter),
			field_full_passes: of(self.field_full_passes, other.field_full_passes),
			field_small_passes: of(self.field_small_passes, other.field_small_passes),
			blur: of(self.blur, other.blur),
			blur_passes: of(self.blur_passes, other.blur_passes),
			rays: of(self.rays, other.rays),
			lamp_maps: of(self.lamp_maps, other.lamp_maps),
			lamp_copies: of(self.lamp_copies, other.lamp_copies),
			sun_maps: of(self.sun_maps, other.sun_maps),
			sun_blurred: of(self.sun_blurred, other.sun_blurred),
			sun_copied: of(self.sun_copied, other.sun_copied),
			sun_remade: of(self.sun_remade, other.sun_remade),
			map_triangles: of(self.map_triangles, other.map_triangles),
			moving: of(self.moving, other.moving),
			grid_made: of(self.grid_made, other.grid_made),
			grid_stirred: of(self.grid_stirred, other.grid_stirred),
			grid_tracked: of(self.grid_tracked, other.grid_tracked),
			loading: of(self.loading, other.loading),
		}
	}

	fn each(&self, of: impl Fn(f64) -> f64) -> CardWork {
		self.with(self, |count, _| of(count))
	}

	fn is_empty(&self) -> bool {
		*self == CardWork::default()
	}
}

/// How often each see-through thing draws that a far blur sorts: twice between its two lists ([`super::FarBlur`]), once in one of them. None without one.
fn times_drawn(analysis: &Analysis, view: &ViewCost) -> HashMap<usize, f64> {
	let mut times = HashMap::new();
	if analysis.far_blur.is_some() {
		for &index in view.batches.iter().filter(|batch| batch.sorted).flat_map(|batch| &batch.items) {
			*times.entry(index).or_insert(0.0) += 1.0 / f64::from(analysis.items[index].queued.max(1));
		}
	}
	times
}

/// Vertices a triangle of a shape that is no mesh: a block's corners are three each, a ball's and a cylinder's shared.
const BLOCK_VERTICES: f64 = 2.0;
const ROUND_VERTICES: f64 = 1.4;

/// What [`CardWork`] is counted from.
struct CardCounts<'a> {
	scene: &'a Scene,
	analysis: &'a Analysis,
	owners: &'a Owners,
	view: &'a ViewCost,
	pixels: &'a ViewPixels,
	/// Preset pixels for one counted.
	scale: f64,
	/// The window, even if the pixels were counted at a smaller size.
	viewport: (u32, u32),
	/// As [`times_drawn`] has them.
	times: &'a HashMap<usize, f64>,
	quality: &'a Quality,
}

/// Adds [`CardWork`] to what each instance of a view does.
fn add_card_work(work: &mut HashMap<Ref, Work>, counts: &CardCounts) {
	let &CardCounts { scene, analysis, owners, view, pixels, scale, viewport, times, quality } = counts;
	let mut add = |owner: Ref, counts: CardWork| {
		let entry = work.entry(owner).or_default();
		entry.card = entry.card.with(&counts, |a, b| a + b);
	};
	let times = |index: usize| times.get(&index).copied().unwrap_or(1.0);
	let mut solid = pixels.part_pixels.values().any(|&count| count > 0);
	let mut outline = false;
	let mut lit = pixels.light_pixels.values().any(|&count| count > 0);
	let (mut clear, mut cutout, mut particles, mut ribbons) = (false, false, false, false);
	// (a see-through part and the pictures on it stand at one depth: they draw as often as each other)
	let mut part_times: HashMap<usize, f64> = HashMap::new();
	for &(index, _, triangles) in &view.drawn {
		let index = index as usize;
		let item = &analysis.items[index];
		let (owner, times, part) = (owners.item(analysis, index), times(index), item.part.and_then(|part| Some((part, scene.parts.get(part)?))));
		let triangles = triangles as f64 * times;
		match item.kind {
			Kind::Part => {
				// A strip of solid blocks can be thinner than a pixel of the sampled view.
				solid |= part.is_some_and(|(_, p)| matches!(p.geometry, Geometry::Block) && p.class != "MeshPart" && p.transparency == 0.0 && p.surface_appearance.is_none());
				let mesh = part.and_then(|(_, part)| analysis.meshes.of(&part.geometry)).map(|stats| f64::from(stats.vertices_a_triangle));
				let share = mesh.unwrap_or(if item.triangles[0] <= 12 { BLOCK_VERTICES } else { ROUND_VERTICES });
				// Recorded triangles include Glass's extra draw, but only one of ForceField's queue entries.
				let passes = f64::from(item.queued.max(1));
				add(owner, CardWork { copies: f64::from(item.draws) * times * passes, vertices: triangles * passes * share, ..Default::default() });
			}
			Kind::Highlight if triangles > 0.0 && analysis.outline_items.contains(&index) => {
				// A covered part can still submit a mask behind a wall.
				outline |= item.part.is_some_and(|part| pixels.part_pixels.get(&part).is_some_and(|&n| n > 0));
			}
			Kind::Emitter => add(owner, CardWork { quads: triangles / 2.0, ..Default::default() }),
			_ => {}
		}
		if let (Some((part, _)), Kind::Part | Kind::Decal | Kind::Texture) = (part, item.kind) {
			let most = part_times.entry(part).or_insert(1.0);
			*most = most.max(times);
		}
	}
	if outline {
		add(Ref::none(), CardWork { outline_passes: 1.0, ..Default::default() });
	}
	let mut parts: Vec<(&usize, &u64)> = pixels.part_blended.iter().collect();
	parts.sort();
	for (index, &count) in parts {
		let Some(part) = scene.parts.get(*index) else { continue };
		let as_drawn = scale * part_times.get(index).copied().unwrap_or(1.0);
		let fragments = count as f64 * as_drawn;
		let counts = if let Some(&cut) = pixels.part_cut.get(index) {
			CardWork { cut: cut * scale, cut_raw: count as f64 * scale, ..Default::default() }
		} else if part.transparency > 0.0 && part.material == super::pixels::NEON {
			CardWork { neon: fragments, ..Default::default() }
		} else if part.transparency > 0.0 && part.material == super::GLASS && part.surface_appearance.is_none() {
			CardWork { glass: fragments, ..Default::default() }
		} else {
			let lit = pixels.part_blended_light.get(index).copied().unwrap_or(0.0) * as_drawn;
			CardWork { clear: fragments, lit, pane_lit: pixels.pane_light * as_drawn, ..Default::default() }
		};
		cutout |= counts.cut > 0.0;
		clear |= counts.clear > 0.0;
		lit |= counts.lit > 0.0;
		add(owners.part(*index), counts);
	}
	let mut effects: Vec<(&usize, &u64)> = pixels.effect_blended.iter().collect();
	effects.sort();
	for (&index, &count) in effects {
		let fragments = count as f64 * scale * times(index);
		let counts = if analysis.items[index].kind == Kind::Emitter { CardWork { particles: fragments, ..Default::default() } } else { CardWork { ribbons: fragments, ..Default::default() } };
		particles |= counts.particles > 0.0;
		ribbons |= counts.ribbons > 0.0;
		add(owners.item(analysis, index), counts);
	}
	for (&index, &count) in &pixels.effect_hidden {
		let hidden = count as f64 * scale * times(index);
		let counts = if analysis.items[index].kind == Kind::Emitter { CardWork { particles_hidden: hidden, ..Default::default() } } else { CardWork { ribbons_hidden: hidden, ..Default::default() } };
		add(owners.item(analysis, index), counts);
	}
	let shading_passes = [clear, cutout, particles, ribbons, lit && quality.per_pixel_lights].into_iter().filter(|&seen| seen).count() as f64;
	if solid || shading_passes > 0.0 {
		add(Ref::none(), CardWork {
			solid_passes: f64::from(solid),
			shading_passes,
			cut_pixels: pixels.cut_pixels as f64 * scale,
			cut_over_limit: pixels.cut_over_limit as f64 * scale,
			cluster_overflow_cells: pixels.cluster_overflow_cells as f64,
			cluster_overflow_excess: pixels.cluster_overflow_excess as f64,
			shadow_excess_hits: pixels.shadow_excess_hits as f64 * scale,
			..Default::default()
		});
	}
	for &light in &pixels.lamps {
		add(owners.light(light), CardWork { lamps: 1.0, ..Default::default() });
	}
	use crate::render::post;
	let effects = &scene.environment.effects;
	let window = f64::from(pixels.width) * f64::from(pixels.height) * scale;
	if post::blur(effects, viewport, quality.level).is_some() {
		add(owners.blur, CardWork { blur: window, blur_passes: 1.0, ..Default::default() });
	}
	if crate::quality::Quality::new(quality.level, false, true).sun_rays_depth_of_field {
		if let Some([_, _, far, near]) = post::depth_of_field(effects).filter(|focus| focus[2] > 0.0 || focus[3] > 0.0) {
			add(owners.field, CardWork::depth_of_field(far, near, window, viewport.1));
		}
		if post::sun_rays(effects).is_some() {
			add(owners.rays, CardWork { rays: window, ..Default::default() });
		}
	}
}

fn is_zero(value: &f64) -> bool {
	*value == 0.0
}

/// What drawing shadow maps again costs, all of them `drawn`, those of the lights as `lit` and of the sky's light as `sun` has it.
fn shadows_ms(drawn: super::Count, lit: &super::motion::Lit, sun: &super::motion::Skylit, profile: &prices::Profile) -> f64 {
	drawn.triangles as f64 / 1000.0 * profile.shadow_kilo_triangle_ms
		+ (drawn.draws as f64 - lit.draws) * profile.shadow_draw_ms
		+ sun.parts as f64 * profile.sun_part_ms
		+ lit.draws * profile.lamp_draw_ms
		+ lit.groups * profile.lamp_group_ms
		+ lit.parts * profile.lamp_part_ms
		+ lit.near * profile.lamp_near_ms
		+ lit.waiting * profile.lamp_waiting_ms
}

/// Adds to a view's work what its frame changed since the one before ([`super::motion`]): each part, emitter, picture, mesh and GUI that changed its own
/// share, the shadow maps drawn again and what any motion costs the view itself. How many of the parts that moved lie in the view, and
/// whether the view has motion ([`CardWork::moving`]).
pub(crate) fn add_motion(view: &mut ViewWork, motion: &Motion, profile: &prices::Profile) -> (u64, bool) {
	let one = Work { movers: 1.0, ..Work::empty_for(profile) }.priced(0.0, profile);
	let in_view = motion.clear_moves + motion.moved.iter().filter(|part| view.by_instance.get(part).is_some_and(|work| work.triangles > 0.0)).count() as u64;
	for &part in &motion.moved {
		view.by_instance.entry(part).or_insert_with(|| Work::empty_for(profile)).add(&one);
	}
	for &(part, pictures) in &motion.carried {
		let on_it = Work { carried: pictures.into(), ..Work::empty_for(profile) }.priced(0.0, profile);
		view.by_instance.entry(part).or_insert_with(|| Work::empty_for(profile)).add(&on_it);
		view.total.add(&on_it);
	}
	// (a mesh or a transparency that changes, a light, or a part beside the view whose shadow falls into it costs the card what one that moves in it does;
	// a picture, a colour or an emitter nothing)
	let moving = in_view > 0
		|| motion.lit.maps > 0.0
		|| motion.skylit.maps > 0
		|| motion.changes.iter().any(|(_, change)| matches!(change, Change::Mesh | Change::Fade | Change::MeshFade | Change::EmptyMeshHide | Change::Size | Change::MeshSize));
	let maps = CardWork {
		lamp_maps: motion.lit.maps,
		lamp_copies: motion.lit.copies,
		sun_maps: motion.skylit.maps as f64,
		sun_blurred: motion.skylit.blurred as f64,
		sun_copied: motion.skylit.copied as f64,
		sun_remade: motion.skylit.remade as f64,
		map_triangles: motion.shadows.triangles as f64,
		moving: f64::from(u8::from(moving)),
		grid_made: motion.grid.made.into(),
		grid_stirred: motion.grid.stirred.into(),
		grid_tracked: f64::from(motion.tracked && motion.grid.made > 0 && motion.grid.stirred == 0),
		..Default::default()
	};
	let card = if profile.card.is_some() { maps } else { CardWork::default() };
	let mut shared = Work { shadow_draws: motion.shadows.draws as f64, card, ..Work::empty_for(profile) }.priced(0.0, profile);
	let mut once = shadows_ms(motion.shadows, &motion.lit, &motion.skylit, profile);
	if motion.changes.iter().any(|&(_, change)| matches!(change, Change::Emitter | Change::Came)) {
		once += profile.emitters_changed_ms;
	}
	if motion.changes.iter().any(|(gui, change)| *change == Change::Screen && motion.screens.contains_key(gui)) {
		once += profile.remake.frame_ms;
	}
	shared.cpu_ms += once;
	shared.ms += once;
	// (a GUI that draws nothing in this view costs nothing as it changes)
	let shown = |gui: Ref| view.by_instance.get(&gui).is_some_and(|work| work.draws > 0.0);
	let mut changed: Vec<(Ref, f64)> = Vec::with_capacity(motion.changes.len() + motion.viewports.len());
	for &(owner, change) in &motion.changes {
		let ms = match change {
			Change::Emitter => profile.emitter_changed_ms,
			Change::Picture => profile.picture_changed_ms,
			Change::Mesh => profile.mesh_changed_ms,
			Change::Fade | Change::EmptyMeshHide => profile.faded_ms,
			Change::MeshFade => profile.mesh_faded_ms,
			Change::Size => profile.resized_ms,
			Change::MeshSize => profile.mesh_resized_ms,
			Change::Color => profile.recoloured_ms,
			Change::Look => profile.look_changed_ms,
			Change::Came => profile.emitter_came_ms,
			// (one with no draw of its own can have joined another's; one that shows nothing is not among them)
			Change::Screen => {
				let Some(content) = motion.screens.get(&owner) else { continue };
				profile.remake.ms(content)
			}
			Change::Gui if !shown(owner) => continue,
			Change::Gui => profile.gui_changed_ms,
		};
		changed.push((owner, ms));
	}
	changed.extend(motion.viewports.iter().filter(|&&(gui, _)| shown(gui)).map(|&(gui, parts)| (gui, profile.viewport_changed_ms + f64::from(parts) * profile.viewport_part_ms)));
	for (owner, ms) in changed {
		let work = Work { changes: 1.0, cpu_ms: ms, ms, ..Work::empty_for(profile) };
		view.by_instance.entry(owner).or_insert_with(|| Work::empty_for(profile)).add(&work);
		view.total.add(&work);
	}
	view.by_instance.entry(Ref::none()).or_insert_with(|| Work::empty_for(profile)).add(&shared);
	view.total.add(&one.scaled(motion.moved.len() as f64));
	view.total.add(&shared);
	(in_view, moving)
}

/// The document in file order. The first instance at a repeated path owns that path.
fn file_order(document: &Document) -> Vec<Ref> {
	let dom = &document.dom;
	let mut stack = vec![dom.root_ref()];
	let mut order = Vec::new();
	while let Some(referent) = stack.pop() {
		let Some(instance) = dom.get_by_ref(referent) else { continue };
		if referent != dom.root_ref() {
			order.push(referent);
		}
		stack.extend(instance.children().iter().rev().copied());
	}
	order
}

/// Scene paths have no occurrence numbers. Keep all the lights at each path in file order, even those off at this moment.
struct ScenePaths {
	first: Arc<HashMap<String, Ref>>,
	lights: Vec<(Ref, String)>,
}

impl ScenePaths {
	fn new(document: &Document, order: &[Ref]) -> Self {
		let mut first = HashMap::new();
		let mut lights = Vec::new();
		for &referent in order {
			let path = document.path_of(referent);
			if document.dom.get_by_ref(referent).is_some_and(|instance| matches!(instance.class.as_str(), "PointLight" | "SpotLight" | "SurfaceLight")) {
				lights.push((referent, path.clone()));
			}
			first.entry(path).or_insert(referent);
		}
		Self { first: Arc::new(first), lights }
	}
}

/// The last frame's scene paths and numbered instance ids. Check the tree as it stands after playback.
/// Siblings can trade places without changing parents, and a child can change parents without changing walk order.
pub(super) struct FramePaths {
	order: Vec<Ref>,
	paths: ScenePaths,
	ids: InstanceIds,
}

impl FramePaths {
	fn matches(&self, document: &Document, order: &[Ref]) -> bool {
		let dom = &document.dom;
		self.order.as_slice() == order && order.iter().all(|&referent| {
			let Some(node) = dom.get_by_ref(referent) else { return false };
			let Some((parent, class, name)) = self.ids.info(referent) else { return false };
			let holder = if node.parent() == dom.root_ref() { Ref::none() } else { node.parent() };
			*parent == holder
				&& class.as_str() == node.class.as_str()
				&& name == &node.name
				&& self.ids.uid(referent) == dom.get_unique_id(referent).map(|id| id.to_string()).as_deref()
		})
	}
}

/// Which instance each thing that costs belongs to.
pub struct Owners {
	/// Per scene part: its instance.
	parts: Vec<Ref>,
	/// Instances by the path the scene names them by (the first of a repeated path, in file order).
	by_path: Arc<HashMap<String, Ref>>,
	/// Per light in the scene: its instance.
	lights: Vec<Ref>,
	/// Per analysis item of an emitter, beam, trail or GUI: its instance.
	effects: HashMap<usize, Ref>,
	/// Full-screen features in Lighting, the current camera and Terrain: instance and class.
	pub features: Vec<(Ref, String)>,
	/// The one BlurEffect drawn over the view, including the current camera's.
	blur: Ref,
	/// The first enabled DepthOfFieldEffect, if it draws.
	field: Ref,
	/// The strongest contributor sets the spread of the combined sun rays pass.
	rays: Ref,
	/// The Lighting's Sky instance, if any.
	pub sky: Option<Ref>,
}

impl Owners {
	/// `lent`: the scene draws another file's Lighting (`--lighting-from`), not the document's.
	pub fn new(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool) -> Self {
		Self::with_paths(document, scene, analysis, lent, &ScenePaths::new(document, &file_order(document)))
	}

	/// Only paths carry over. The scene, its effects, enabled lights and their settings all belong to this frame.
	pub(super) fn for_frame<'a>(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool, last: &'a mut Option<FramePaths>) -> (Self, &'a InstanceIds) {
		let order = file_order(document);
		if last.as_ref().is_some_and(|frame| !frame.matches(document, &order)) {
			*last = None;
		}
		let frame = last.get_or_insert_with(|| FramePaths { paths: ScenePaths::new(document, &order), order, ids: InstanceIds::new(document) });
		(Self::with_paths(document, scene, analysis, lent, &frame.paths), &frame.ids)
	}

	fn with_paths(document: &Document, scene: &Scene, analysis: &Analysis, lent: bool, paths: &ScenePaths) -> Self {
		let dom = &document.dom;
		let by_path = Arc::clone(&paths.first);
		// the enabled lights at each path (the scene reads enabled lights only: scene::extract::read_light)
		let mut lights_by_path: HashMap<&str, Vec<Ref>> = HashMap::new();
		for (referent, path) in &paths.lights {
			if dom.get_by_ref(*referent).is_some_and(|instance| props::bool(instance, "Enabled", true)) {
				lights_by_path.entry(path.as_str()).or_default().push(*referent);
			}
		}
		// an instance by a scene path: a legacy effect's (`Torch.Fire#flame`) is its instance's
		let by_scene_path = |path: &str| by_path.get(path.split('#').next().unwrap_or(path)).copied();
		let live = |referent: Ref| (!referent.is_none() && dom.get_by_ref(referent).is_some()).then_some(referent);
		// effects: the scene keeps each one's instance (a legacy effect's by its path)
		let mut effects = HashMap::new();
		for (&index, emitter) in &analysis.emitters {
			if let Some(referent) = emitter.emitter.referent.and_then(live).or_else(|| by_scene_path(&emitter.emitter.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, beam) in &analysis.beams {
			if let Some(referent) = live(beam.referent).or_else(|| by_scene_path(&beam.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, trail) in &analysis.trails {
			if let Some(referent) = live(trail.referent).or_else(|| by_scene_path(&trail.path)) {
				effects.insert(index, referent);
			}
		}
		for (&index, item) in &analysis.gui_items {
			if let Some(referent) = live(item.gui) {
				effects.insert(index, referent);
			}
		}
		// lights keep no instance: among the enabled ones at the light's path, the one with its
		// Brightness, Range and Shadows, else the next not yet taken
		let mut lights = vec![Ref::none(); scene.lights.len()];
		let mut taken: std::collections::HashSet<Ref> = std::collections::HashSet::new();
		for (index, light) in scene.lights.iter().enumerate() {
			let Some(candidates) = lights_by_path.get(light.path.as_str()) else { continue };
			let same = |referent: &&Ref| {
				dom.get_by_ref(**referent).is_some_and(|instance| {
					(props::f32(instance, "Brightness", 1.0) - light.brightness).abs() < 1e-4 && (props::f32(instance, "Range", 8.0) - light.range).abs() < 1e-4 && props::bool(instance, "Shadows", false) == light.shadows
				})
			};
			let pick = candidates.iter().filter(|referent| !taken.contains(*referent)).find(same).or_else(|| candidates.iter().find(|referent| !taken.contains(*referent))).or(candidates.first());
			if let Some(&referent) = pick {
				taken.insert(referent);
				lights[index] = referent;
			}
		}
		let parts = scene.parts.iter().map(|part| part.referent.or_else(|| by_path.get(&part.path).copied()).unwrap_or_else(Ref::none)).collect();
		let mut features = Vec::new();
		let mut sky = None;
		let enabled = |instance: &rbx_dom_weak::Instance| props::bool(instance, "Enabled", true);
		if lent {
			// another file's Lighting draws: its effects as the scene holds them, owned by no instance here
			use crate::scene::environment::PostEffect;
			for effect in &scene.environment.effects {
				let class = match effect {
					PostEffect::Bloom { .. } => "BloomEffect",
					PostEffect::ColorCorrection { .. } => "ColorCorrectionEffect",
					PostEffect::ColorGrading { .. } => "ColorGradingEffect",
					PostEffect::SunRays { .. } => "SunRaysEffect",
					PostEffect::DepthOfField { .. } => "DepthOfFieldEffect",
					PostEffect::Blur { .. } => "BlurEffect",
				};
				features.push((Ref::none(), class.to_string()));
			}
			if scene.environment.atmosphere.is_some() {
				features.push((Ref::none(), "Atmosphere".to_string()));
			}
			if scene.environment.clouds.is_some() {
				features.push((Ref::none(), "Clouds".to_string()));
			}
			return Self { parts, by_path, lights, effects, features, blur: Ref::none(), field: Ref::none(), rays: Ref::none(), sky };
		}
		if let Some(lighting) = document.lighting.and_then(|referent| dom.get_by_ref(referent)) {
			for &child in lighting.children() {
				let Some(instance) = dom.get_by_ref(child) else { continue };
				if instance.class == "Sky" && sky.is_none() {
					sky = Some(child);
				}
				if feature_units(&instance.class).is_some() && enabled(instance) {
					features.push((child, instance.class.to_string()));
				}
			}
		}
		let lighting_count = features.len();
		// extract::environment applies the current camera only to an existing Lighting.
		if document.lighting.is_some() && !scene.environment.effects.is_empty()
			&& let Some(camera) = document.current_camera().and_then(|camera| dom.get_by_ref(camera))
		{
			for &child in camera.children() {
				let Some(instance) = dom.get_by_ref(child) else { continue };
				if feature_units(&instance.class).is_some() && instance.class != "ColorGradingEffect" && props::is_a(instance, "PostEffect") && enabled(instance) {
					features.push((child, instance.class.to_string()));
				}
			}
		}
		let (blur, field, rays) = Self::post_owners(scene, &mut features, lighting_count);
		if scene.environment.clouds.is_some()
			&& let Some(clouds) = document.clouds()
		{
			features.push((clouds, "Clouds".into()));
		}
		features.sort_by_key(|(referent, _)| document.path_of(*referent));
		Self { parts, by_path, lights, effects, features, blur, field, rays, sky }
	}

	fn post_owners(scene: &Scene, features: &mut Vec<(Ref, String)>, lighting_count: usize) -> (Ref, Ref, Ref) {
		use crate::render::post;
		use crate::scene::environment::PostEffect;
		// Match each class in extraction order before sorting by path.
		let effects = &scene.environment.effects;
		let mut sizes = effects.iter().filter_map(|effect| match effect { PostEffect::Blur { size } => Some(*size), _ => None });
		let mut winner = Ref::none();
		let mut largest = 0.0;
		for (owner, class) in features.iter() {
			if class == "BlurEffect" && let Some(size) = sizes.next() && size > largest {
				largest = size;
				winner = *owner;
			}
		}
		// Select pass owners for both parents, keeping per-instance units for Lighting-only classes.
		let camera_has = |class: &str| features[lighting_count..].iter().any(|(_, own)| own == class);
		let camera_field = camera_has("DepthOfFieldEffect");
		let blur = camera_has("BlurEffect");
		let camera_rays = camera_has("SunRaysEffect");
		let bloom = camera_has("BloomEffect");
		let mut focus = post::depth_of_field(effects);
		let mut bloom_intensities = effects.iter().filter_map(|effect| match effect { PostEffect::Bloom { intensity, .. } => Some(*intensity), _ => None });
		let mut ray_intensities = effects.iter().filter_map(|effect| match effect { PostEffect::SunRays { intensity, .. } => Some(*intensity), _ => None });
		let mut strongest = 0.0;
		let mut field = Ref::none();
		let mut spread = Ref::none();
		features.retain(|(owner, class)| match class.as_str() {
			"DepthOfFieldEffect" => {
				// A zero-strength first effect still masks all later ones.
				let active = focus.take().is_some_and(|[_, _, far, near]| far > 0.0 || near > 0.0);
				if active {
					field = *owner;
				}
				!camera_field || active
			}
			"BlurEffect" if blur => *owner == winner,
			"BloomEffect" if bloom => bloom_intensities.next().is_some_and(|intensity| intensity > 0.0),
			"SunRaysEffect" => {
				// Intensities add, but the strongest contributor sets the one pass's spread.
				let intensity = ray_intensities.next().unwrap_or_default();
				if intensity > strongest {
					strongest = intensity;
					spread = *owner;
				}
				!camera_rays || intensity > 0.0
			}
			_ => true,
		});
		(winner, field, spread)
	}

	/// The instance of an analysis item (a part's, or an effect's by its place among same-named ones).
	pub fn item(&self, analysis: &Analysis, index: usize) -> Ref {
		let item = &analysis.items[index];
		if let Some(part) = item.part
			&& matches!(item.kind, Kind::Part | Kind::Decal | Kind::Texture | Kind::Highlight)
		{
			return self.parts.get(part).copied().unwrap_or_else(Ref::none);
		}
		if let Some(referent) = self.effects.get(&index) {
			return *referent;
		}
		// a legacy effect's path names its instance before the `#`
		self.by_path.get(item.path.split('#').next().unwrap_or(&item.path)).copied().unwrap_or_else(Ref::none)
	}

	pub fn part(&self, index: usize) -> Ref {
		self.parts.get(index).copied().unwrap_or_else(Ref::none)
	}

	pub fn light(&self, index: usize) -> Ref {
		self.lights.get(index).copied().unwrap_or_else(Ref::none)
	}
}

/// One view's work by instance (Ref::none(): what no instance owns, the shared passes).
#[derive(Clone, Debug, Default)]
pub struct ViewWork {
	pub name: String,
	pub by_instance: HashMap<Ref, Work>,
	pub total: Work,
}

/// What a quality draws of the sun's shadows, given the place's Lighting.
pub fn sun_shadows(scene: &Scene, quality: &Quality) -> bool {
	quality.sun_shadows && scene.environment.global_shadows
}

/// A view's work by instance.
#[allow(clippy::too_many_arguments)]
pub fn view(scene: &Scene, analysis: &Analysis, owners: &Owners, ids: &InstanceIds, view: &ViewCost, camera: &Camera, pixels: Option<&ViewPixels>, preset: &Preset, quality: &Quality) -> ViewWork {
	let mut work: HashMap<Ref, Work> = HashMap::new();
	let mut units: HashMap<Ref, f64> = HashMap::new();
	let profile = prices::Profile::for_preset(preset).counted(pixels.is_some());
	let times = times_drawn(analysis, view);
	// draw calls: each batch's shared among the copies it lists (a queued item lists once per pass)
	for batch in &view.batches {
		if batch.items.is_empty() {
			continue;
		}
		let share = batch.draws as f64 / batch.items.len() as f64;
		for &index in &batch.items {
			work.entry(owners.item(analysis, index)).or_default().draws += share;
		}
	}
	for &(index, _, triangles) in &view.drawn {
		let entry = work.entry(owners.item(analysis, index as usize)).or_default();
		// The recorded triangles include Glass's extra draw. ForceField has two queue entries in each blur list.
		let passes = analysis.items[index as usize].queued.max(1);
		entry.triangles += triangles as f64 * f64::from(passes) * times.get(&(index as usize)).copied().unwrap_or(1.0);
		// (two triangles a particle, which the CPU makes once however often it draws)
		if analysis.items[index as usize].kind == Kind::Emitter {
			entry.particles += triangles as f64 / 2.0;
		}
		if let Some(gui) = analysis.gui_items.get(&(index as usize)) {
			let hard = triangles.saturating_sub(gui.soft.into()) as f64;
			entry.gui_triangles += hard;
			entry.viewports += f64::from(gui.viewports);
			if (profile.desktop || preset.mobile.is_some()) && let Some(draw) = gui.screen {
				if profile.desktop {
					if draw.kind == QuadKind::Letters {
						entry.card.letters += draw.pixels;
					} else {
						entry.card.interface += draw.pixels;
					}
					entry.card.interface_gradient += draw.gradient_pixels;
				}
				entry.screen_draws = entry.screen_draws.with(&ScreenWork::of(draw, hard, gui.soft.into()), |a, b| a + b);
			}
		}
		if let Some(&(_, bar)) = analysis.name_tags.get(&(index as usize)) {
			entry.gui_triangles += triangles as f64;
			entry.names += f64::from(u8::from(!bar));
		}
	}
	// a wall takes an emitter's or a beam's draw away, not what making it costs
	for &(index, particles) in &view.hidden_particles {
		work.entry(owners.item(analysis, index)).or_default().particles += particles as f64;
	}
	let in_view = || view.drawn.iter().map(|&(index, _, _)| index as usize).chain(view.hidden.iter().map(|&index| index as usize));
	// the copies of a batch in one cell are one group, whose cost they share; what draws alone is one by itself
	let group_of = |index: usize| {
		let item = &analysis.items[index];
		matches!(item.kind, Kind::Part | Kind::Decal | Kind::Texture).then(|| (item.label.ok_or(index), crate::lod::group_cell(item.center)))
	};
	let mut groups: HashMap<_, usize> = HashMap::new();
	for group in in_view().filter_map(group_of) {
		*groups.entry(group).or_default() += 1;
	}
	// (a GUI once, however many draws it takes)
	let mut guis = std::collections::HashSet::new();
	for index in in_view() {
		let entry = work.entry(owners.item(analysis, index)).or_default();
		match analysis.items[index].kind {
			Kind::Billboard | Kind::Surface => entry.guis += f64::from(u8::from(analysis.gui_items.get(&index).is_some_and(|item| guis.insert(item.gui)))),
			Kind::Emitter => entry.emitters += 1.0,
			Kind::Beam | Kind::Trail => entry.beams += 1.0,
			_ => entry.groups += group_of(index).map_or(0.0, |group| 1.0 / groups[&group] as f64),
		}
	}
	if preset.uses_desktop_pricing() {
		for &index in &view.idle_emitters {
			let (_, emitter) = analysis.idle_emitters[index as usize];
			work.entry(emitter.unwrap_or_else(Ref::none)).or_default().idle_emitters += 1.0;
		}
		let shown: std::collections::HashSet<Ref> = in_view().filter_map(|index| analysis.emitters.get(&index)?.emitter.referent).collect();
		for away in scene.particles.iter().filter(|emitter| emitter.enabled).filter_map(|emitter| emitter.referent).filter(|id| !shown.contains(id)) {
			work.entry(away).or_default().away_emitters += 1.0;
		}
	}
	if profile.desktop || preset.mobile.is_some() {
		for &gui in analysis.screen_areas.keys() {
			work.entry(gui).or_default().screen_draws.guis += 1.0;
		}
	}
	let whole = work.entry(Ref::none()).or_default();
	whole.frames = 1.0;
	whole.screens = f64::from(u8::from(view.drawn.iter().any(|&(index, _, _)| analysis.items[index as usize].kind == Kind::ScreenGui)));
	if preset.uses_desktop_pricing() {
		whole.screen_pixels = preset.width as f64 * preset.height as f64;
		let casts = sun_shadows(scene, quality) && scene.environment.brightness > 0.0 && matches!(analysis.technology, SHADOW_MAP | FUTURE);
		whole.sunlit = f64::from(u8::from(casts));
		whole.tested_pixels = view.occlusion.tested_pixels;
		whole.occluder_positions = view.occlusion.occluder_positions as f64;
	}
	for (pass, count) in super::shared_passes(&view.passes) {
		let owner = if pass == Pass::Sky { owners.sky.unwrap_or_else(Ref::none) } else { Ref::none() };
		let entry = work.entry(owner).or_default();
		entry.draws += count.draws as f64;
		entry.triangles += count.triangles as f64;
		if pass == Pass::Particles && preset.uses_desktop_pricing() {
			// The emitter's own quads already pay for both passes.
			entry.card.pass_only = (count.triangles / 2).saturating_sub(view.visible.particles) as f64;
		}
	}
	// every part in the place, each frame
	for index in 0..scene.parts.len() {
		work.entry(owners.part(index)).or_default().parts += 1.0;
	}
	// sun shadows: casters within the reach the renderer gives the level (render::sun_reach), at full detail (Studio draws a mesh's
	// shadow at full detail)
	let render_quality = crate::quality::Quality::for_environment(quality.level, &scene.environment);
	let reach = render_quality.sun_shadows.filter(|_| scene.environment.sun_shadow_maps);
	if let Some(reach) = reach.filter(|_| sun_shadows(scene, quality)) {
		for item in analysis.items.iter().filter(|item| item.kind == Kind::Part && !item.transparent) {
			let Some(part) = item.part.and_then(|index| scene.parts.get(index).map(|part| (index, part))) else { continue };
			if !part.1.cast_shadow || crate::lod::box_distance(camera.stand(), item.bounds.0, item.bounds.1) > reach.gone {
				continue;
			}
			work.entry(owners.part(part.0)).or_default().shadow_triangles += item.triangles[0] as f64;
		}
	}
	if let Some(pixels) = pixels {
		let scale = (preset.width as f64 * preset.height as f64) / (pixels.width as f64 * pixels.height as f64).max(1.0);
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_pixels.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			let owner = owners.part(part);
			work.entry(owner).or_default().pixels += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.part_units.get(&part).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_blended.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			let owner = owners.part(part);
			work.entry(owner).or_default().blended += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.part_blended_units.get(&part).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.part_light_pixels.iter().collect();
		sorted.sort();
		for (&part, &count) in sorted {
			work.entry(owners.part(part)).or_default().lit_pixels += count as f64 * scale;
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.effect_blended.iter().collect();
		sorted.sort();
		for (&item, &count) in sorted {
			let owner = owners.item(analysis, item);
			work.entry(owner).or_default().blended += count as f64 * scale;
			*units.entry(owner).or_default() += pixels.effect_units.get(&item).copied().unwrap_or(0.0);
		}
		let mut sorted: Vec<(&usize, &u64)> = pixels.light_pixels.iter().collect();
		sorted.sort();
		for (&light, &count) in sorted {
			let owner = owners.light(light);
			let entry = work.entry(owner).or_default();
			let hits = count as f64 * scale;
			entry.light_pixels += hits;
			if profile.card.is_some() && scene.environment.global_shadows && scene.lights[light].shadows {
				entry.card.shadow_hits += hits;
			}
			*units.entry(owner).or_default() += pixels.light_units.get(&light).copied().unwrap_or(0.0);
		}
		*units.entry(owners.sky.unwrap_or_else(Ref::none)).or_default() += pixels.sky_units;
		if profile.card.is_some() {
			add_card_work(&mut work, &CardCounts { scene, analysis, owners, view, pixels, scale, viewport: (preset.width, preset.height), times: &times, quality });
		}
	}
	for (owner, class) in &owners.features {
		match class.as_str() {
			"BloomEffect" if !quality.bloom => continue,
			"DepthOfFieldEffect" | "SunRaysEffect" if !render_quality.sun_rays_depth_of_field => continue,
			_ => {}
		}
		*units.entry(*owner).or_default() += feature_units(class).unwrap_or(0.0);
	}
	let mut by_instance = HashMap::new();
	let mut total = Work::empty_for(&profile);
	let key_of = |referent: &Ref| ids.id(*referent).unwrap_or(SHARED);
	let mut keys: Vec<Ref> = work.keys().chain(units.keys()).copied().collect();
	keys.sort_by_key(key_of);
	keys.dedup();
	// summed in a fixed order (by id), so the same run gives the same digits
	for key in keys {
		let priced = work.get(&key).copied().unwrap_or_default().priced_in_view(units.get(&key).copied().unwrap_or(0.0), &profile, quality);
		if by_instance.insert(key, priced).is_none() {
			total.add(&priced);
		}
	}
	ViewWork { name: view.name.clone(), by_instance, total }
}

/// One instance's line in the tree.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
	pub id: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub uid: Option<String>,
	pub class: String,
	pub name: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub parent: Option<String>,
	/// Its own work and all of its descendants', averaged over the views.
	pub mean: Work,
	/// The view where it costs most, and its work there.
	pub worst_view: String,
	pub worst: Work,
	/// Views in which it draws or shades anything.
	pub views: u32,
	/// Instances under it (itself included) that cost anything.
	pub leaves: u32,
}

/// The tree's id for what no instance owns.
pub const SHARED: &str = "(shared passes)";

/// Every instance that costs anything in some view, and each of its ancestors, with its subtree's work
/// averaged over the views and at its worst view; sorted by mean ms, ties by id.
pub fn tree(ids: &InstanceIds, views: &[ViewWork]) -> Vec<Node> {
	// per id: work per view (the subtree's), leaves
	let mut sums: BTreeMap<String, (Vec<Work>, Ref, u32)> = BTreeMap::new();
	let count = views.len();
	for (view_index, view) in views.iter().enumerate() {
		let mut leaves: Vec<(&Ref, &Work)> = view.by_instance.iter().collect();
		leaves.sort_by_key(|(referent, _)| ids.id(**referent).unwrap_or(SHARED).to_string());
		for (&referent, work) in leaves {
			// the instance and every ancestor
			let mut current = referent;
			loop {
				let id = if current.is_none() { SHARED.to_string() } else { ids.id(current).map(str::to_string).unwrap_or_else(|| SHARED.to_string()) };
				let entry = sums.entry(id).or_insert_with(|| (vec![Work::default(); count], current, 0));
				entry.0[view_index].add(work);
				let parent = ids.info(current).map(|info| info.0).unwrap_or_else(Ref::none);
				if current.is_none() || parent.is_none() {
					break;
				}
				current = parent;
			}
		}
	}
	// leaves: instances that cost anything themselves, counted up their ancestors
	let mut own: BTreeMap<String, Ref> = BTreeMap::new();
	for view in views {
		for (&referent, work) in &view.by_instance {
			if work.ms > 0.0 || work.gpu_units > 0.0 || work.draws > 0.0 || work.pixels > 0.0 {
				own.insert(if referent.is_none() { SHARED.to_string() } else { ids.id(referent).unwrap_or(SHARED).to_string() }, referent);
			}
		}
	}
	for &referent in own.values() {
		let mut current = referent;
		loop {
			let id = if current.is_none() { SHARED.to_string() } else { ids.id(current).unwrap_or(SHARED).to_string() };
			if let Some(entry) = sums.get_mut(&id) {
				entry.2 += 1;
			}
			let parent = ids.info(current).map(|info| info.0).unwrap_or_else(Ref::none);
			if current.is_none() || parent.is_none() {
				break;
			}
			current = parent;
		}
	}
	let uncalibrated_gpu = views.iter().any(|view| view.total.gpu_ms.is_none());
	// (a desktop's ms holds no GPU work: what ties on it goes by gpuUnits)
	let by_units = uncalibrated_gpu || views.iter().any(|view| view.total.screen_pixels > 0.0);
	let mut nodes: Vec<Node> = sums
		.into_iter()
		.map(|(id, (per_view, referent, leaves))| {
			let mut mean = Work::default();
			for work in &per_view {
				mean.add(work);
			}
			let mut mean = mean.scaled(1.0 / count.max(1) as f64);
			let (worst_index, mut worst) = per_view.iter().enumerate().fold((0, Work::default()), |best, (index, work)| {
				if work.ms > best.1.ms || (by_units && work.ms == best.1.ms && work.gpu_units > best.1.gpu_units) {
					(index, *work)
				} else {
					best
				}
			});
			if uncalibrated_gpu {
				mean.gpu_ms = None;
				worst.gpu_ms = None;
			}
			let in_view = per_view.iter().filter(|work| work.draws > 0.0 || work.pixels > 0.0 || work.blended > 0.0).count() as u32;
			let info = ids.info(referent);
			Node {
				uid: ids.uid(referent).map(str::to_string),
				class: info.map(|info| info.1.clone()).unwrap_or_default(),
				name: info.map(|info| info.2.clone()).unwrap_or_else(|| id.clone()),
				parent: info.and_then(|info| (!info.0.is_none()).then(|| ids.id(info.0).map(str::to_string)).flatten()),
				id,
				mean: mean.rounded(),
				worst_view: views.get(worst_index).map(|view| view.name.clone()).unwrap_or_default(),
				worst: worst.rounded(),
				views: in_view,
				leaves,
			}
		})
		.collect();
	nodes.sort_by(|a, b| {
		let ord = b.mean.ms.total_cmp(&a.mean.ms);
		if by_units {
			ord.then_with(|| b.mean.gpu_units.total_cmp(&a.mean.gpu_units)).then_with(|| a.id.cmp(&b.id))
		} else {
			ord.then_with(|| a.id.cmp(&b.id))
		}
	});
	nodes
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::build::{ModelBuilder, PartSpec};
	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;

	#[test]
	fn frame_paths_follow_parents_sibling_order_and_live_lights() {
		let mut model = ModelBuilder::new("Map");
		let holder = model.part(&PartSpec { name: "A.B".into(), ..Default::default() });
		let light = |class, on: bool| InstanceBuilder::new(class).with_name("Lamp").with_property("Enabled", on);
		let a = model.child(holder, light("PointLight", true));
		let b = model.child(holder, light("SpotLight", false));
		let root = model.model;
		let mut document = model.into_document();
		let playback: crate::scene::Playback = serde_json::from_value(serde_json::json!({
			"actions": [
				{"at": 1, "target": "Map", "class": "PointLight", "set": {"Enabled": false}},
				{"at": 1, "target": "Map", "class": "SpotLight", "set": {"Enabled": true}},
				{"at": 2, "target": "Map", "class": "SpotLight", "parent": "Map"},
				{"at": 3, "target": "Map", "class": "SpotLight", "parent": ""}
			]
		})).unwrap();
		let mut last = None;
		let mut frame = |document: &mut Document, time| {
			let undo = playback.resolve_at(document, time).unwrap().apply_state(document).unwrap();
			let scene = crate::scene::extract::extract(document);
			let meshes = crate::cost::meshes::Meshes { stats: HashMap::new(), missing: Vec::new(), absent: Default::default() };
			let analysis = Analysis::new_with_meshes(&scene, document, crate::cost::undrawn(&scene, document), meshes, &Default::default(), &Default::default(), &HashMap::new(), None, &mut Default::default());
			let (owners, ids) = Owners::for_frame(document, &scene, &analysis, true, &mut last);
			let cold = Owners::new(document, &scene, &analysis, true);
			let fresh = InstanceIds::new(document);
			assert_eq!(owners.by_path, cold.by_path);
			assert_eq!(owners.lights, cold.lights);
			assert_eq!(ids.all().count(), fresh.all().count());
			for (referent, id) in fresh.all() {
				assert_eq!(ids.id(referent), Some(id));
				assert_eq!(ids.info(referent), fresh.info(referent));
				assert_eq!(ids.uid(referent), fresh.uid(referent));
			}
			let id = ids.id(b).map(str::to_string);
			undo.restore(document);
			(owners, id)
		};
		let path = r#"Map["A.B"].Lamp"#;
		let (first, id) = frame(&mut document, 0.0);
		assert_eq!(first.by_path[path], a);
		assert_eq!(id.as_deref(), Some(r#"Map["A.B"].Lamp[2]"#));
		let (switched, _) = frame(&mut document, 1.0);
		assert!(Arc::ptr_eq(&first.by_path, &switched.by_path));
		assert_eq!((first.light(0), switched.light(0)), (a, b));
		// Moving the last child up one level leaves the same walk order.
		assert_eq!(frame(&mut document, 2.0).1.as_deref(), Some("Map.Lamp"));
		assert_eq!(frame(&mut document, 3.0).1, None);
		let (again, _) = frame(&mut document, 0.0);
		assert_eq!(again.light(0), a);
		// Same parents, opposite occurrence numbers and first owner.
		document.dom.transfer_within(a, root);
		document.dom.transfer_within(a, holder);
		let (reversed, id) = frame(&mut document, 0.0);
		assert_eq!(reversed.by_path[path], b);
		assert_eq!(id.as_deref(), Some(r#"Map["A.B"].Lamp[1]"#));
		document.dom.get_by_ref_mut(holder).unwrap().name = "Renamed".into();
		assert_eq!(frame(&mut document, 0.0).1.as_deref(), Some("Map.Renamed.Lamp[1]"));
	}

	#[test]
	fn tree_order_uses_id_tiebreak_when_calibrated_and_gpu_units_when_uncalibrated() {
		let mut model = ModelBuilder::new("Map");
		let alpha = model.part(&PartSpec { name: "Alpha".into(), ..Default::default() });
		let beta = model.part(&PartSpec { name: "Beta".into(), ..Default::default() });
		let gamma = model.part(&PartSpec { name: "Gamma".into(), ..Default::default() });
		let document = model.into_document();
		let ids = InstanceIds::new(&document);

		let make_work = |ms: f64, gpu_units: f64, gpu_ms: Option<f64>| Work {
			draws: 1.0,
			gpu_units,
			cpu_ms: ms,
			gpu_ms,
			ms,
			..Default::default()
		};

		// Calibrated run (phone / default): Alpha and Beta tie on rounded ms (0.0302) while Beta
		// has higher gpu_units; calibrated tree preserves id order (Alpha before Beta).
		let mut cal_by = HashMap::new();
		cal_by.insert(alpha, make_work(0.03021, 0.10, Some(0.01)));
		cal_by.insert(beta, make_work(0.03024, 0.80, Some(0.01)));
		cal_by.insert(gamma, make_work(0.03022, 0.80, Some(0.01)));
		let cal_view = ViewWork { name: "v1".into(), total: make_work(0.0907, 1.70, Some(0.03)), by_instance: cal_by };
		let cal_tree = tree(&ids, &[cal_view]);
		let cal_ids: Vec<&str> = cal_tree.iter().map(|n| n.id.as_str()).collect();
		assert_eq!(cal_ids, vec!["Map", "Map.Alpha", "Map.Beta", "Map.Gamma"]);

		// Uncalibrated GPU run (--preset desktop, gpu_ms = None): ties on ms break by gpu_units
		// descending so pure GPU work rises above lower-GPU items, then id ascending.
		let mut desk_by = HashMap::new();
		desk_by.insert(alpha, make_work(0.03021, 0.10, None));
		desk_by.insert(beta, make_work(0.03024, 0.80, None));
		desk_by.insert(gamma, make_work(0.03022, 0.80, None));
		let desk_view = ViewWork { name: "v1".into(), total: make_work(0.0907, 1.70, None), by_instance: desk_by };
		let desk_tree = tree(&ids, &[desk_view]);
		let desk_ids: Vec<&str> = desk_tree.iter().map(|n| n.id.as_str()).collect();
		assert_eq!(desk_ids, vec!["Map", "Map.Beta", "Map.Gamma", "Map.Alpha"]);
	}

	fn attributed_counts(workspace: InstanceBuilder, lighting: InstanceBuilder, pixels: Option<&ViewPixels>) -> ViewWork {
		let dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel").with_child(workspace).with_child(lighting));
		let document = Document::new(dom);
		let scene = crate::scene::extract::extract(&document);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
		let options = super::super::CostOptions { attribute: true, quality: Some(21), technology: Some(2), ..Default::default() };
		let analysis = Analysis::new(&scene, &document, &assets, &options);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 1920, 1080);
		let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
		let owners = Owners::new(&document, &scene, &analysis, false);
		let ids = InstanceIds::new(&document);
		let (preset, quality) = (Preset::named("desktop").unwrap(), Quality::of_scale(21, None, false));
		let work = view(&scene, &analysis, &owners, &ids, &cost, &camera, pixels, &preset, &quality);
		if pixels.is_some() {
			assert_eq!(work.total.cpu_ms, view(&scene, &analysis, &owners, &ids, &cost, &camera, None, &preset, &quality).total.cpu_ms);
		}
		assert_eq!((work.total.draws, work.total.triangles), (cost.total.draws as f64, cost.total.triangles as f64));
		assert_eq!(cost.breakdown.values().map(|counts| counts.0).sum::<u64>(), cost.total.draws);
		work
	}

	#[test]
	fn attributed_counts_include_the_transparent_cloud_draw() {
		let terrain = InstanceBuilder::new("Terrain").with_child(InstanceBuilder::new("Clouds"));
		let clear = InstanceBuilder::new("Part").with_property("Transparency", 0.5f32).with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::NEG_Z * 20.0)));
		let work = attributed_counts(InstanceBuilder::new("Workspace").with_child(terrain).with_child(clear), InstanceBuilder::new("Lighting").with_child(InstanceBuilder::new("Atmosphere")), None);
		assert_eq!((work.total.draws, work.total.triangles), (7.0, 18.0));
	}

	#[test]
	fn attributed_counts_include_both_forcefield_passes_in_each_list() {
		use super::super::{FORCEFIELD, GLASS};
		let counts = [(GLASS, 1.0), (FORCEFIELD, 1.0), (FORCEFIELD, 2.0)].map(|(material, lists)| {
			let part = InstanceBuilder::new("Part")
				.with_property("Material", rbx_dom_weak::types::Enum::from_u32(material))
				.with_property("Transparency", if material == GLASS { 0.5f32 } else { 0.0 })
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::NEG_Z * 60.0)));
			let owner = part.referent();
			let mut lighting = InstanceBuilder::new("Lighting");
			if lists == 2.0 {
				lighting = lighting.with_child(InstanceBuilder::new("DepthOfFieldEffect").with_property("FocusDistance", 20.0f32).with_property("InFocusRadius", 10.0f32).with_property("FarIntensity", 0.2f32));
			}
			let pixels = ViewPixels { width: 1920, height: 1080, part_blended: HashMap::from([(0, 40)]), ..Default::default() };
			let work = attributed_counts(InstanceBuilder::new("Workspace").with_child(part), lighting, Some(&pixels));
			let field = work.by_instance[&owner];
			assert_eq!((field.draws, field.triangles), (2.0 * lists, 24.0 * lists));
			assert_eq!((field.blended, field.card.clear + field.card.glass), (40.0, 40.0 * lists));
			(field.card.copies, field.card.vertices)
		});
		assert_eq!(counts, [(2.0, 48.0), (2.0, 48.0), (4.0, 96.0)]);
	}

	#[test]
	fn opaque_shadow_samples_belong_to_the_light() {
		let mut pixels = ViewPixels { width: 960, height: 540, ..Default::default() };
		pixels.light_pixels.insert(0, 100);
		pixels.light_units.insert(0, 0.0);
		let sample = |global: bool, shadows: bool| {
			let light = InstanceBuilder::new("PointLight").with_property("Shadows", shadows);
			let part = InstanceBuilder::new("Part").with_child(light);
			let lighting = InstanceBuilder::new("Lighting").with_property("GlobalShadows", global);
			attributed_counts(InstanceBuilder::new("Workspace").with_child(part), lighting, Some(&pixels))
		};
		let off = sample(true, false).total.gpu_ms.unwrap();
		assert_eq!(sample(false, true).total.gpu_ms.unwrap(), off);
		let on = sample(true, true);
		assert_eq!(on.total.card.shadow_hits, 400.0);
		assert!(on.by_instance.iter().any(|(id, work)| *id != Ref::none() && work.card.shadow_hits == 400.0));
		let extra = on.total.gpu_ms.unwrap() - off;
		assert!((extra - 400.0 * 0.001_575_75 / 107_092.0).abs() < 1e-12);
	}

	#[test]
	fn only_shadow_hits_scale_with_the_pixel_sample() {
		let mut pixels = ViewPixels { width: 960, height: 540, ..Default::default() };
		pixels.part_pixels.insert(0, 100);
		pixels.cluster_overflow_cells = 3;
		pixels.cluster_overflow_excess = 7;
		pixels.shadow_excess_hits = 20;
		let part = InstanceBuilder::new("Part").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::NEG_Z * 20.0)));
		let work = attributed_counts(InstanceBuilder::new("Workspace").with_child(part), InstanceBuilder::new("Lighting"), Some(&pixels));
		let shared = work.by_instance[&Ref::none()].card;
		assert_eq!((shared.cluster_overflow_cells, shared.cluster_overflow_excess, shared.shadow_excess_hits), (3.0, 7.0, 80.0));
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let card = CardWork { cluster_overflow_cells: 3.0, cluster_overflow_excess: 7.0, shadow_hits: 120.0, shadow_excess_hits: 80.0, ..Default::default() };
		let raw = Work { card, ..Default::default() };
		let low = raw.priced_in_view(0.0, &profile, &Quality::of_scale(15, None, false));
		assert_eq!((low.gpu_ms, low.card), (Some(0.0), card));
		assert!(raw.priced_in_view(0.0, &profile, &Quality::of_scale(16, None, false)).gpu_ms.unwrap() > 0.0);
	}

	#[test]
	fn desktop_local_light_work_starts_at_quality_sixteen() {
		use crate::render::Layers;
		let charges = [false, true].map(|pane| {
			let mut model = ModelBuilder::new("Map");
			let part = model.part(&PartSpec { transparency: if pane { 0.5 } else { 0.0 }, ..Default::default() });
			model.child(part, InstanceBuilder::new("PointLight").with_property("Range", 30.0f32));
			let document = model.into_document();
			let scene = crate::scene::extract::extract(&document);
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
			let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 0.0, 10.0], target: [0.0; 3], fov: 60.0 }.place(None, 1280, 720);
			let preset = Preset::for_view("desktop", 1280, 720).unwrap();
			let layers = Layers {
				width: 1, height: 1, opaque: vec![u32::from(!pane)], depth: vec![if pane { 0.0 } else { camera.near / 10.0 }],
				blended: vec![u32::from(pane)], cut: None, part_blended: vec![u32::from(pane)],
			};
			[15, 16].map(|level| {
				let quality = Quality::of_scale(level, None, false);
				let options = super::super::CostOptions { attribute: true, quality: Some(level), ..Default::default() };
				let analysis = Analysis::new(&scene, &document, &assets, &options);
				let owners = Owners::new(&document, &scene, &analysis, false);
				let cost = analysis.view("test", &camera, 1280.0 / 720.0, &options);
				let mut pixels = super::super::pixels::view(&scene, &analysis, &[], &camera, &layers, &quality, false, true);
				let count = |pixels: &ViewPixels| view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, Some(pixels), &preset, &quality).total;
				let work = count(&pixels);
				assert_eq!(work.card.lamps, 1.0);
				if pane {
					assert_eq!((pixels.part_blended_light[&0], pixels.pane_light), (1.0, 1.0));
					assert_eq!((work.card.lit, work.card.pane_lit), (921600.0, 921600.0));
				} else {
					assert_eq!((work.light_pixels, work.lit_pixels), (921600.0, 921600.0));
					assert_eq!(pixels.lights, [1]);
				}
				// Same lamp and surface, out of reach. Only the evaluations and their shared setup differ.
				pixels.light_pixels.clear();
				pixels.part_light_pixels.clear();
				pixels.part_blended_light.clear();
				pixels.pane_light = 0.0;
				let unlit = count(&pixels);
				assert_eq!(work.cpu_ms, unlit.cpu_ms);
				let extra = work.gpu_ms.unwrap() - unlit.gpu_ms.unwrap();
				(work.card.shading_passes - unlit.card.shading_passes, extra * 1000.0)
			})
		});
		for ([low, high], evaluations_us) in charges.into_iter().zip([19.3536, 6.4512]) {
			assert_eq!(low, (0.0, 0.0));
			assert_eq!(high.0, 1.0);
			assert!((high.1 - evaluations_us - 3.5).abs() < 1e-9);
		}
	}

	/// Of a Terrain's Clouds the enabled ones are charged, whichever comes first and whatever they are named: those the scene draws.
	#[test]
	fn the_clouds_that_draw_are_charged() {
		for (first, second) in [("Clouds", "Clouds"), ("A", "B"), ("B", "A")] {
			for drawn in [0, 1] {
				let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
				let root = dom.root_ref();
				dom.insert(root, InstanceBuilder::new("Lighting"));
				let workspace = dom.insert(root, InstanceBuilder::new("Workspace"));
				let terrain = dom.insert(workspace, InstanceBuilder::new("Terrain"));
				let clouds = [first, second].map(|name| dom.insert(terrain, InstanceBuilder::new("Clouds").with_name(name)));
				dom.get_by_ref_mut(clouds[1 - drawn]).unwrap().properties.insert("Enabled".into(), false.into());
				let document = Document::new(dom);
				let scene = crate::scene::extract::extract(&document);
				let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
				let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
				let owners = Owners::new(&document, &scene, &analysis, false);
				assert_eq!(owners.features, [(clouds[drawn], "Clouds".to_string())], "{first}, {second}: {drawn}");
			}
		}
	}

	/// A caster is charged as far off as the level's shadow maps reach and no further: 587.5 studs at 21, 84 at 14.
	#[test]
	fn casters_are_charged_as_far_as_the_levels_shadows_reach() {
		let mut model = ModelBuilder::new("Map");
		for z in [50.0, 450.0, 620.0] {
			model.part(&PartSpec { name: format!("At{z}"), cframe: glam::Affine3A::from_translation(glam::Vec3::new(0.0, 0.0, -z)), size: glam::Vec3::splat(4.0), ..Default::default() });
		}
		let document = model.into_document();
		let mut scene = crate::scene::extract::extract(&document);
		let ids = InstanceIds::new(&document);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
		let analysis = Analysis::new(&scene, &document, &assets, &Default::default());
		let owners = Owners::new(&document, &scene, &analysis, false);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 60.0 }.place(None, 320, 180);
		let options = crate::cost::CostOptions::default();
		let cost = analysis.view("front", &camera, 320.0 / 180.0, &options);
		let mut charged = |level: u32, maps: bool| -> Vec<bool> {
			scene.environment.sun_shadow_maps = maps;
			let work = view(&scene, &analysis, &owners, &ids, &cost, &camera, None, &Preset::custom(320, 180, level), &Quality::of_scale(level, None, false));
			["At50", "At450", "At620"].map(|name| work.by_instance.get(&ids.resolve(&format!("Map.{name}")).unwrap()).is_some_and(|work| work.shadow_triangles > 0.0)).to_vec()
		};
		assert_eq!(charged(21, true), [true, true, false]);
		assert_eq!(charged(14, true), [true, false, false]);
		assert_eq!(charged(21, false), [false; 3]);
	}

	/// Views of five maps, 26 to 5,268 parts: their counts here and the render CPU ms measured in client 0.751 (notes/cost.md "Desktop prices"); among them
	/// those the prices miss by the most of their maps (map D's second south by 12 %, map B's east by 11 %).
	#[test]
	fn desktop_prices_land_on_the_measured_views() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (name, [draws, parts, groups, emitters, idle_emitters, away_emitters, particles, beams, tested_pixels, occluder_positions], measured) in [
			("map A, south", [28.0, 745.0, 10.0, 8.0, 0.0, 132.0, 410.0, 12.0, 882608.0, 3268.0], 1.75),
			("map A, north", [58.0, 745.0, 91.0, 72.0, 0.0, 68.0, 3149.0, 87.0, 1423364.0, 19810.0], 2.64),
			("map B, west", [33.0, 26.0, 10.0, 14.0, 0.0, 10.0, 2190.0, 13.0, 572386.0, 104.0], 1.92),
			("map B, east", [9.0, 26.0, 4.0, 4.0, 0.0, 20.0, 10.0, 2.0, 348020.0, 24.0], 1.27),
			("map C, second west", [21.0, 488.0, 12.0, 8.0, 3.0, 148.0, 834.0, 7.0, 972114.0, 8296.0], 1.53),
			("map C, west", [126.0, 488.0, 78.0, 61.0, 3.0, 95.0, 3433.0, 43.0, 1403390.0, 6698.0], 2.57),
			("map D, south", [71.0, 1943.0, 35.0, 8.0, 0.0, 32.0, 1378.0, 16.0, 2370231.0, 15554.0], 1.93),
			("map D, second south", [16.0, 1943.0, 13.0, 2.0, 0.0, 38.0, 5.0, 2.0, 2061685.0, 14227.0], 1.45),
			("map E, east", [149.0, 5268.0, 306.0, 38.0, 11.0, 193.0, 859.0, 17.0, 2353987.0, 31008.0], 2.48),
			("map E, west", [197.0, 5268.0, 1153.0, 194.0, 58.0, 37.0, 6392.0, 109.0, 2815657.0, 36084.0], 4.64),
		] {
			let work = Work { frames: 1.0, sunlit: 1.0, draws, parts, groups, emitters, idle_emitters, away_emitters, particles, beams, tested_pixels, occluder_positions, ..Work::empty_for(&profile) };
			let ms = work.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.10, "{name}: {ms:.2} ms, measured {measured}");
		}
	}

	/// What ScreenGuis add to a view at rest: by their number, their draws, those of them with a look that none before them has and those that look like one of
	/// the two before them, the triangles of their backgrounds, pictures and letters and of what draws alone, the objects with a UIGradient and the draws with
	/// rounded corners.
	fn screens_ms([guis, draws, first, again, plain, picture, letter, own, gradients, rounded]: [f64; 10]) -> f64 {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let triangles = plain + picture + letter + own;
		let screen_draws = ScreenWork { guis, draws, first, again, triangles, rounded, gradients, plain_triangles: plain, picture_triangles: picture, letter_triangles: letter, own_triangles: own, shadows: 0.0 };
		Work { screens: 1.0, draws, triangles, gui_triangles: triangles, screen_draws, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms
	}

	/// Grids of one kind against a view of nothing in client 0.751, each the mean of up to nine readings (notes/cost.md "What interface costs"): a thousand
	/// draws cost little where each looks like the last or the one before it.
	#[test]
	fn grids_at_rest_cost_by_the_looks_of_their_draws() {
		for (name, counts, measured) in [
			("2,000 frames", [1.0, 1.0, 1.0, 0.0, 4000.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.285f64),
			("500 frames", [1.0, 1.0, 1.0, 0.0, 1000.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.1),
			("1,000 of one picture", [1.0, 1.0, 1.0, 0.0, 0.0, 2000.0, 0.0, 0.0, 0.0, 0.0], 0.28),
			("1,000 of two pictures in turn", [1.0, 1000.0, 2.0, 998.0, 0.0, 2000.0, 0.0, 0.0, 0.0, 0.0], 0.38),
			("300 of one picture", [1.0, 1.0, 1.0, 0.0, 0.0, 600.0, 0.0, 0.0, 0.0, 0.0], 0.114),
			("300 of two pictures in turn", [1.0, 300.0, 2.0, 298.0, 0.0, 600.0, 0.0, 0.0, 0.0, 0.0], 0.136),
			("400 texts of 26 letters", [1.0, 5.0, 1.0, 4.0, 0.0, 0.0, 20800.0, 0.0, 0.0, 0.0], 1.997),
			("400 texts of 5 letters", [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 4000.0, 0.0, 0.0, 0.0], 0.375),
			("77 texts of 26 letters", [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 4004.0, 0.0, 0.0, 0.0], 0.407),
			("800 texts of a letter", [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1600.0, 0.0, 0.0, 0.0], 0.172),
			("a text of 2,000 letters", [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 3932.0, 0.0, 0.0, 0.0], 0.428),
			("200 texts of 26 letters, outlined", [1.0, 11.0, 1.0, 10.0, 0.0, 0.0, 52000.0, 0.0, 0.0, 0.0], 4.94),
			("200 texts of 26 letters with a UIStroke", [1.0, 5.0, 1.0, 4.0, 0.0, 0.0, 20800.0, 0.0, 0.0, 0.0], 2.141),
			("500 frames, 400 with corners", [1.0, 400.0, 1.0, 399.0, 1000.0, 0.0, 0.0, 0.0, 0.0, 400.0], 0.214),
			("500 frames with a UIStroke", [1.0, 1000.0, 2.0, 998.0, 1000.0, 0.0, 0.0, 4000.0, 0.0, 0.0], 0.376),
			("500 frames with a UIGradient", [1.0, 500.0, 1.0, 499.0, 1000.0, 0.0, 0.0, 0.0, 500.0, 0.0], 0.296),
			("500 frames that clip one each", [1.0, 1000.0, 1.0, 999.0, 2000.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.229),
		] {
			let ms = screens_ms(counts);
			// (two readings of one grid lie up to 24 us apart, those of large ones 6 %)
			assert!((ms - measured).abs() < f64::max(0.06, 0.1 * measured), "{name}: {ms:.3} ms, measured {measured}");
		}
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (shadows, draws, measured) in [(50.0, 1.0, 0.1f64), (200.0, 2.0, 0.33)] {
			let screen_draws = ScreenWork { guis: 1.0, draws, first: 1.0, triangles: 16.0 * shadows, shadows, ..Default::default() };
			let ms = Work { screens: 1.0, draws, triangles: 108.0 * shadows, gui_triangles: 16.0 * shadows, screen_draws, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.05, "{shadows} UIShadows: {ms:.3} ms, measured {measured}");
		}
	}

	/// Six copies each of the screens of seven moments of a game, rebuilt and put in and out of a view of nothing in client 0.751, at 1920 x 1080 and six
	/// of them at 1280 x 720 (ten rounds, known to 5 %; two readings of one copy lie 12 to 24 us apart).
	#[test]
	fn a_games_screens_at_rest_land_on_what_they_add() {
		let (mut priced, mut read) = (0.0, 0.0);
		for (name, counts, measured) in [
			("ultimate 1", [24.0, 793.0, 21.0, 348.0, 432.0, 900.0, 3180.0, 1728.0, 312.0, 132.0], 0.951f64),
			("fight 2", [30.0, 1183.0, 58.0, 252.0, 408.0, 1680.0, 3924.0, 3072.0, 318.0, 162.0], 1.163),
			("fight 3", [24.0, 950.0, 30.0, 235.0, 324.0, 1392.0, 1128.0, 2496.0, 288.0, 138.0], 0.866),
			("ultimate 2", [30.0, 1045.0, 57.0, 234.0, 372.0, 1440.0, 3036.0, 2976.0, 270.0, 144.0], 1.058),
			("ultimate 3", [30.0, 1495.0, 73.0, 438.0, 408.0, 7008.0, 3036.0, 5280.0, 288.0, 162.0], 2.256),
			("ultimate 4", [30.0, 1246.0, 68.0, 363.0, 384.0, 3588.0, 3060.0, 4704.0, 276.0, 150.0], 1.511),
			("ultimate 5", [30.0, 1247.0, 68.0, 364.0, 384.0, 5076.0, 3060.0, 4704.0, 276.0, 150.0], 1.754),
			("ultimate 1, small", [24.0, 97.0, 9.0, 41.0, 60.0, 156.0, 1452.0, 192.0, 18.0, 12.0], 0.253),
			("fight 2, small", [30.0, 373.0, 34.0, 42.0, 144.0, 528.0, 2736.0, 1056.0, 66.0, 42.0], 0.58),
			("fight 3, small", [24.0, 157.0, 11.0, 18.0, 120.0, 144.0, 0.0, 864.0, 48.0, 36.0], 0.182),
			("ultimate 2, small", [30.0, 397.0, 35.0, 54.0, 156.0, 540.0, 1968.0, 1248.0, 78.0, 48.0], 0.543),
			("ultimate 3, small", [30.0, 571.0, 41.0, 102.0, 156.0, 1440.0, 1968.0, 1248.0, 78.0, 48.0], 0.679),
			("ultimate 4, small", [30.0, 398.0, 35.0, 55.0, 156.0, 540.0, 1968.0, 1248.0, 78.0, 48.0], 0.565),
		] {
			let ms = screens_ms(counts);
			assert!((ms / measured - 1.0).abs() < 0.12, "{name}: {ms:.3} ms, measured {measured}");
			(priced, read) = (priced + ms, read + measured);
		}
		assert!((priced / read - 1.0).abs() < 0.01, "{priced:.3} ms in all, measured {read:.3}");
	}

	#[test]
	fn a_grid_build_counts_advancing_tracks_once_without_a_visible_change() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let card = prices::DESKTOP_CARD;
		for (tracked, made, stirred, extra) in [(true, 4, 0, 1.0), (false, 4, 0, 0.0), (true, 4, 1, 0.0), (true, 0, 0, 0.0)] {
			let grid = super::super::motion::grid::LightGrid { made, stirred };
			let mut view = ViewWork { name: String::new(), by_instance: HashMap::new(), total: Work::empty_for(&profile) };
			add_motion(&mut view, &Motion { tracked, grid, ..Default::default() }, &profile);
			assert_eq!(view.total.card.grid_tracked, extra);
			let expected = f64::from(made) * card.grid_made_ms + extra * 0.025;
			assert!((view.total.gpu_ms.unwrap() - expected).abs() < 1e-10);
			assert_eq!(view.by_instance[&Ref::none()].gpu_ms, view.total.gpu_ms);
			assert_eq!(view.total.cpu_ms, 0.0);
		}
	}

	/// What a frame costs more in which one ScreenGui with that content is made again.
	fn again_ms(content: prices::GuiContent) -> f64 {
		let remake = prices::DESKTOP.remake;
		remake.frame_ms + remake.ms(&content)
	}

	/// Grids of one kind, in client 0.751 (the mean of the sessions that had each). Count the clear holder and the frame moving beside it too.
	#[test]
	fn grids_of_one_kind_cost_their_own_price() {
		for (name, objects, pictures, texts, glyphs, strokes, gradients, measured) in [
			("two pictures in turn", 400, 400, 0, 0, 0, 0, 0.485f64),
			("labels of 1", 400, 0, 400, 400, 0, 0, 0.814),
			("labels of 10", 400, 0, 400, 4000, 0, 0, 1.236),
			("strokes", 400, 0, 0, 0, 400, 0, 0.529),
			("gradients", 400, 0, 0, 0, 0, 400, 0.814),
		] {
			let looks = f64::from(1 + pictures.min(2) + (texts + strokes).min(1));
			let ms = again_ms(prices::GuiContent { objects: objects + 2, holders: 1, pictures, texts, glyphs, strokes, gradients, backgrounds: 1 + objects - pictures - texts, looks, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < 0.05, "{name}: {ms:.3} ms, measured {measured}");
		}
		// a screen of one frame, and 2,000 frames out of the view beside it, each by itself or under one parent
		for (outside, measured) in [(0, 0.023f64), (2000, 0.035), (2000, 0.044)] {
			let ms = again_ms(prices::GuiContent { objects: 1, backgrounds: 1, outside, looks: 1.0, ..Default::default() });
			// (each frame out of the view costs a game's stacked screens .028 us, these read less)
			assert!((ms - measured).abs() < 0.055, "{outside} outside: {ms:.3} ms, measured {measured}");
		}
	}

	/// A list of 500 frames with one more moving beside it and the same list with its first frame sized. Then a larger
	/// group of frames left at rest and one moving beside them (client 0.751).
	#[test]
	fn plain_frames_held_together_keep_their_price() {
		for (objects, steady_frames, measured, limit) in [(502, 500, 0.352f64, 0.05), (501, 0, 0.253, 0.17), (1002, 1000, 0.609, 0.15), (2002, 2000, 1.404, 0.05)] {
			let ms = again_ms(prices::GuiContent { objects, steady_frames, holders: 1, backgrounds: objects - 1, looks: 1.0, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < limit, "{objects}: {ms:.3} ms, measured {measured}");
		}
	}

	/// 600 objects of six kinds in turn, in blocks and in turn five holders deep (client 0.751, four sessions for each
	/// in turn, one for the blocks). And 400 sliced pictures with six pieces each, five sessions.
	#[test]
	fn the_mix_costs_more_even_in_blocks_but_little_more_for_its_holders() {
		for (depth, measured, limit) in [(0, 1.224f64, 0.05), (0, 1.258, 0.05), (5, 3.740, 0.1)] {
			let ms = again_ms(prices::GuiContent { objects: 602 + 600 * depth, holders: 1 + 600 * depth, backgrounds: 301, gradients: 100, strokes: 100, pictures: 100, texts: 100, glyphs: 1000, text_strokes: 100, stroke_glyphs: 1000, looks: 4.0, ..Default::default() });
			assert!((ms / measured - 1.0).abs() < limit, "{depth} deep: {ms:.3} ms, measured {measured}");
		}
		let slices = again_ms(prices::GuiContent { objects: 402, holders: 1, backgrounds: 1, pictures: 400, slices: 2000, looks: 2.0, ..Default::default() });
		assert!((slices / 0.743 - 1.0).abs() < 0.04, "{slices:.3} ms");
	}

	/// 100 ScreenGuis of eleven frames, all one draw, one frame moving in each (client 0.751).
	#[test]
	fn sharing_the_draw_still_costs_each_screen_its_contents() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let guis = [(); 100].map(|()| Ref::new());
		let work = Work { draws: 1.0, ..Work::empty_for(&profile) };
		let mut view = ViewWork { name: "shared".into(), by_instance: HashMap::from([(guis[0], work)]), total: work };
		let content = prices::GuiContent { objects: 11, backgrounds: 11, looks: 0.01, ..Default::default() };
		// (and one that shows nothing)
		let nothing = Ref::new();
		let changes = guis.iter().chain([&nothing]).map(|&gui| (gui, Change::Screen)).collect();
		let screens = guis.iter().map(|&gui| (gui, content)).collect();
		add_motion(&mut view, &Motion { changes, screens, ..Default::default() }, &profile);
		assert!(!view.by_instance.contains_key(&nothing));
		assert!((view.total.ms / 0.824 - 1.0).abs() < 0.08, "{:.3} ms", view.total.ms);
		assert_eq!(view.total.changes, 100.0);
		assert_eq!(view.total.draws, 1.0);
	}

	/// Six copies each of the screens of seven moments of a game with one small frame moved in each of their ScreenGuis every frame, in client 0.751 at
	/// 1920 x 1080 and six of them at 1280 x 720: what that adds to the same at rest (ten rounds, known to 4 %). Beside what was read the different looks
	/// among all of their draws, and of each ScreenGui what it holds in the order of [`prices::GuiContent`] from objects to corners, then what lies
	/// outside the view and how many of those objects are pictures.
	#[test]
	fn a_games_screens_cost_what_they_hold_as_they_change() {
		type Held = [u32; 13];
		const COPIES: usize = 6;
		let pictures = |count: u32| -> Held { [count + 1, 0, 1, count, 0, 0, 0, 0, 0, 0, 0, 0, 0] };
		let one: Held = [2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
		let two: Held = [4, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
		let labels: Held = [62, 14, 1, 24, 18, 82, 18, 82, 0, 0, 0, 0, 0];
		let more: Held = [222, 85, 1, 104, 18, 82, 18, 82, 0, 0, 0, 0, 0];
		let longer: Held = [62, 14, 1, 24, 18, 114, 18, 114, 0, 0, 0, 0, 0];
		let huds: [(&str, f64, f64, Vec<Held>); 13] = [
			("ultimate 1", 3.158, 21.0, vec![pictures(6), [197, 83, 32, 48, 16, 121, 17, 122, 22, 52, 34, 3, 0], [59, 19, 2, 27, 9, 11, 9, 11, 2, 3, 4, 0, 0], [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]),
			("fight 2", 4.574, 58.0, vec![pictures(9), longer, [374, 158, 37, 104, 16, 51, 15, 48, 40, 62, 64, 0, 0], two, one]),
			("fight 3", 3.623, 30.0, vec![pictures(9), [345, 145, 30, 102, 15, 36, 13, 30, 37, 56, 58, 0, 0], [13, 7, 1, 2, 2, 14, 2, 14, 0, 1, 0, 0, 0], one]),
			("ultimate 2", 4.003, 57.0, vec![pictures(7), labels, [346, 155, 35, 87, 13, 46, 12, 43, 39, 53, 62, 0, 0], two, one]),
			("ultimate 3", 9.427, 73.0, vec![pictures(7), more, [841, 206, 38, 528, 13, 46, 12, 43, 66, 56, 71, 0, 0], two, one]),
			("ultimate 4", 6.231, 68.0, vec![pictures(7), labels, [568, 196, 36, 266, 14, 47, 13, 44, 57, 54, 67, 0, 0], two, one]),
			("ultimate 5", 7.537, 68.0, vec![pictures(7), labels, [692, 196, 36, 390, 14, 47, 13, 44, 57, 54, 67, 0, 0], two, one]),
			("ultimate 1, small", 0.751, 9.0, vec![pictures(6), [22, 16, 1, 0, 1, 58, 2, 59, 1, 0, 1, 178, 24], [31, 12, 2, 13, 2, 2, 2, 2, 2, 3, 4, 28, 14], [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]),
			("fight 2, small", 2.271, 34.0, vec![pictures(9), longer, [126, 79, 15, 20, 0, 0, 0, 0, 12, 14, 19, 248, 84], two, one]),
			("fight 3, small", 1.118, 11.0, vec![pictures(9), [104, 68, 13, 12, 0, 0, 0, 0, 10, 12, 17, 241, 90], [4, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 9, 2], one]),
			("ultimate 3, small", 3.611, 41.0, vec![pictures(7), more, [141, 88, 17, 22, 0, 0, 0, 0, 14, 16, 22, 700, 506], two, one]),
			("ultimate 4, small", 2.202, 35.0, vec![pictures(7), labels, [140, 88, 17, 21, 0, 0, 0, 0, 14, 16, 22, 428, 245], two, one]),
			("ultimate 5, small", 2.281, 35.0, vec![pictures(7), labels, [140, 88, 17, 21, 0, 0, 0, 0, 14, 16, 22, 552, 369], two, one]),
		];
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let (mut priced, mut read) = (0.0, 0.0);
		for (name, measured, looks, held) in huds {
			let looks = looks / (COPIES * held.len()) as f64;
			let screens: HashMap<Ref, prices::GuiContent> = std::iter::repeat_n(held, COPIES)
				.flatten()
				.map(|[objects, holders, backgrounds, pictures, texts, glyphs, text_strokes, stroke_glyphs, strokes, gradients, corners, outside, outside_pictures]| {
					(Ref::new(), prices::GuiContent { objects, holders, backgrounds, pictures, texts, glyphs, text_strokes, stroke_glyphs, strokes, gradients, corners, outside, outside_pictures, looks, ..Default::default() })
				})
				.collect();
			let mut view = ViewWork { name: name.into(), by_instance: HashMap::new(), total: Work::empty_for(&profile) };
			add_motion(&mut view, &Motion { changes: screens.keys().map(|&gui| (gui, Change::Screen)).collect(), screens, ..Default::default() }, &profile);
			assert!((view.total.ms / measured - 1.0).abs() < 0.1, "{name}: {:.3} ms, measured {measured}", view.total.ms);
			(priced, read) = (priced + view.total.ms, read + measured);
		}
		assert!((priced / read - 1.0).abs() < 0.02, "{priced:.3} ms in all, measured {read:.3}");
	}

	/// Twenty ViewportFrames at rest, of a block or of fifty each, add .23 to .28 ms in client 0.751 (four readings, two sessions).
	#[test]
	fn viewport_frames_at_rest_cost_more_than_their_quad() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		let ms = screens_ms([1.0, 20.0, 1.0, 19.0, 0.0, 0.0, 0.0, 40.0, 0.0, 0.0]) + 20.0 * profile.viewport_ms;
		assert!((ms / 0.247 - 1.0).abs() < 0.05, "{ms:.3} ms");
	}

	/// Rigs with a name of eleven glyphs, in client 0.751 (the mean of three sessions, those of 10 and 80 from the third): what the names add to the
	/// same rigs without, and with a health bar each. From 1 to 80 they cost by their number alone.
	#[test]
	fn names_cost_their_glyphs_and_a_little_more() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (rigs, bars, measured) in [(10.0, 0.0, 0.137), (20.0, 0.0, 0.3), (40.0, 0.0, 0.526), (40.0, 40.0, 0.618), (80.0, 0.0, 1.044)] {
			let triangles = rigs * 110.0 + bars * 16.0;
			let ms = Work { draws: rigs + bars, triangles, gui_triangles: triangles, names: rigs, ..Work::empty_for(&profile) }.priced(0.0, &profile).ms;
			assert!((ms / measured - 1.0).abs() < 0.12, "{rigs} names, {bars} bars: {ms:.3} ms, measured {measured}");
		}
	}

	/// ViewportFrames with a block of each moved, in client 0.751 (five sessions' mean, the first arm's four): what each adds, by how many and their blocks.
	#[test]
	fn a_viewport_frames_world_costs_by_its_parts() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (frames, parts, measured) in [(20, 1, 0.514), (20, 50, 3.41), (1, 1000, 3.42)] {
			let gui = Ref::new();
			let work = Work { draws: frames as f64, ..Work::empty_for(&profile) };
			let mut view = ViewWork { name: "viewports".into(), by_instance: HashMap::from([(gui, work)]), total: work };
			add_motion(&mut view, &Motion { viewports: vec![(gui, parts); frames], ..Default::default() }, &profile);
			let ms = view.total.ms - work.ms;
			assert!((ms / measured - 1.0).abs() < 0.08, "{frames} of {parts} blocks: {ms:.3} ms, measured {measured}");
		}
	}

	/// The lights' shadow maps drawn again, in client 0.751 (moments of three recordings held, one part moving over a floor, or by cells with few
	/// parts and with many; each with the lights' shadows less without), as they are counted here: by the draws, the groups that the maps meet, the parts of
	/// those, what stands near the lights and the lights that are due and wait.
	#[test]
	fn a_lights_maps_cost_by_the_groups_they_meet_and_the_lights_that_wait() {
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap());
		for (name, draws, groups, parts, near, waiting, measured) in [
			("53 lamps, eight a frame", 304, 474.0, 32_704.0, 99_558.0, 14.0, 1.39f64),
			("the same, only what moves casts", 96, 474.0, 32_704.0, 99_558.0, 14.0, 1.30),
			("the same, one part moves", 301, 474.0, 32_704.0, 99_558.0, 14.0, 1.37),
			("the same place, 66 lights due", 346, 553.0, 39_294.0, 111_879.0, 14.0, 2.28),
			("three lamps, by two readings", 214, 136.0, 13_451.0, 30_126.0, 0.0, 0.56),
			("twelve lamps over a floor", 565, 54.0, 3_120.0, 4_267.0, 4.0, 0.32),
			("three lamps over a floor", 250, 27.0, 1_620.0, 2_400.0, 0.0, 0.15),
			("eight lamps, four parts to a map", 104, 48.0, 192.0, 768.0, 0.0, 0.185),
			("the same, 254 parts to a map", 104, 48.0, 12_192.0, 48_768.0, 0.0, 0.362),
			("the same, all of them casting", 144, 48.0, 12_192.0, 48_768.0, 0.0, 0.44),
			("forty lamps, eight a frame", 104, 48.0, 384.0, 1_536.0, 32.0, 0.345),
		] {
			let mut view = ViewWork { name: "lamps".into(), by_instance: HashMap::new(), total: Work::empty_for(&profile) };
			let lit = crate::cost::motion::Lit { draws: draws as f64, groups, parts, near, waiting, ..Default::default() };
			add_motion(&mut view, &Motion { shadows: crate::cost::Count { draws, triangles: 0 }, lit, ..Default::default() }, &profile);
			let ms = view.total.ms;
			assert!((ms - measured).abs() < (0.25 * measured).max(0.13), "{name}: {ms:.3} ms, measured {measured}");
		}
	}

	#[test]
	fn the_price_of_blur_alone_follows_the_level_and_window_size() {
		// Client 0.751. Median increase on switching each blur on, against the same view at zero intensity.
		for (far, near, low, high) in [
			(0.1, 0.0, 0.057, 0.122),
			(0.35, 0.0, 0.085, 0.172),
			(0.0, 0.1, 0.058, 0.121),
			(0.0, 0.3, 0.078, 0.150),
			(0.0, 0.75, 0.055, 0.102),
			(0.35, 0.245, 0.160, 0.317),
			(0.3, 0.21, 0.142, 0.294),
			(0.22, 0.75, 0.145, 0.278),
		] {
			for (width, height, read) in [(1280, 720, low), (1920, 1080, high)] {
				let card = CardWork::depth_of_field(far, near, f64::from(width * height), height);
				let ms = prices::DESKTOP_CARD.ms(&Work { card, ..Default::default() });
				assert!((ms - read).abs() <= 0.05 * read, "{far}, {near} at {height} read {read}, got {ms}");
			}
		}
	}

	#[test]
	fn blur_levels_follow_the_window_even_when_both_blurs_run() {
		let wide = 1280.0 * 720.0;
		let small = 960.0 * 540.0;
		assert_eq!(CardWork::depth_of_field(0.0, 0.0, wide, 720), CardWork::default());
		let far = CardWork::depth_of_field(0.35, 0.0, wide, 720);
		assert_eq!(far, CardWork { field: wide, field_half: wide, field_small_passes: 1.0, ..Default::default() });
		let near = CardWork::depth_of_field(0.0, 0.245, wide, 720);
		assert_eq!(near, CardWork { near_field: wide, near_field_half: wide, field_small_passes: 1.0, ..Default::default() });
		assert_eq!(CardWork::depth_of_field(0.35, 0.245, wide, 720), far.with(&near, |a, b| a + b));
		assert_eq!(CardWork::depth_of_field(0.219, 0.219, wide, 720).field_full_passes, 2.0);
		assert_eq!(CardWork::depth_of_field(0.22, 0.22, wide, 720), far.with(&near, |a, b| a + b));
		assert_eq!(CardWork::depth_of_field(0.0, 0.351, wide, 720), near);
		let full_and_small = CardWork { field_full_passes: 1.0, field_small_passes: 1.0, ..Default::default() };
		assert_eq!(CardWork::depth_of_field(0.1, 0.75, wide, 720), CardWork { field: wide, near_field: wide, near_field_quarter: wide, ..full_and_small });
		assert_eq!(CardWork::depth_of_field(0.1, 0.75, small, 540), CardWork { field: small, near_field: small, near_field_half: small, ..full_and_small });
	}

	/// Under a far blur the card draws twice what stands between its two lists: a see-through part, its fragments and the lights over them. Leaves count by
	/// the layers shaded, and what the maps of moving things take is the frame's.
	#[test]
	fn a_card_draws_twice_what_a_far_blur_has_in_both_lists() {
		let block = |side: f32, ahead: f32, transparency: f32, material: u32| {
			InstanceBuilder::new("Part")
				.with_property("Size", rbx_dom_weak::types::Vector3::new(2.0, 2.0, 2.0))
				.with_property("Transparency", transparency)
				.with_property("Material", rbx_dom_weak::types::Enum::from_u32(material))
				.with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::new(side, 0.0, -ahead))))
		};
		// in focus to 30 studs: the first in one list, the next two in both, the last solid
		let parts = [block(-4.0, 20.0, 0.5, 256), block(0.0, 60.0, 0.5, 256), block(8.0, 60.0, 0.5, super::super::pixels::NEON), block(4.0, 20.0, 0.0, 256)];
		let at: Vec<Ref> = parts.iter().map(InstanceBuilder::referent).collect();
		let field = InstanceBuilder::new("DepthOfFieldEffect").with_property("FocusDistance", 20.0f32).with_property("InFocusRadius", 10.0f32).with_property("FarIntensity", 0.2f32).with_property("NearIntensity", 0.1f32);
		let blur = field.referent();
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		dom.insert(root, InstanceBuilder::new("Workspace").with_children(parts));
		dom.insert(root, InstanceBuilder::new("Lighting").with_child(field));
		let document = Document::new(dom);
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-card-work-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let options = super::super::CostOptions { attribute: true, quality: Some(21), ..Default::default() };
		let analysis = Analysis::new(&scene, &document, &assets, &options);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 1920, 1080);
		let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
		let owners = Owners::new(&document, &scene, &analysis, false);
		let (preset, quality) = (Preset::named("desktop").unwrap(), Quality::of_scale(21, None, false));
		// (a quarter of the window's pixels counted)
		let pixels = ViewPixels {
			width: 960,
			height: 540,
			part_blended: HashMap::from([(0, 100), (1, 40), (2, 30), (3, 9)]),
			part_blended_light: HashMap::from([(0, 50.0), (1, 20.0)]),
			part_cut: HashMap::from([(3, 5.0)]),
			cut_pixels: 3,
			..Default::default()
		};
		let mut work = view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, Some(&pixels), &preset, &quality);
		let _ = std::fs::remove_dir_all(&state);
		let of = |part: usize| work.by_instance[&at[part]];
		assert_eq!([0, 1, 2, 3].map(|part| of(part).triangles), [12.0, 24.0, 24.0, 12.0]);
		let drawn = |copies: f64| CardWork { copies, vertices: copies * 24.0, ..Default::default() };
		assert_eq!(of(0).card, CardWork { clear: 400.0, lit: 200.0, ..drawn(1.0) });
		assert_eq!(of(1).card, CardWork { clear: 320.0, lit: 160.0, ..drawn(2.0) });
		assert_eq!(of(2).card, CardWork { neon: 240.0, ..drawn(2.0) });
		assert_eq!(of(3).card, CardWork { cut: 20.0, cut_raw: 36.0, ..drawn(1.0) });
		let field = CardWork { field: 1920.0 * 1080.0, near_field: 1920.0 * 1080.0, field_full_passes: 2.0, ..Default::default() };
		assert_eq!(work.by_instance[&blur].card, field);
		let parts = CardWork { solid_passes: 1.0, shading_passes: 3.0, clear: 720.0, lit: 360.0, neon: 240.0, cut: 20.0, cut_raw: 36.0, cut_pixels: 12.0, ..drawn(6.0) };
		assert_eq!(work.total.card, parts.with(&field, |a, b| a + b));
		// Two clear parts and a second blur list still share one clear setup.
		let shared = &work.by_instance[&Ref::none()].card;
		assert_eq!((shared.solid_passes, shared.shading_passes), (1.0, 3.0));
		for owner in &at {
			let card = &work.by_instance[owner].card;
			assert_eq!((card.solid_passes, card.shading_passes), (0.0, 0.0));
		}
		let (profile, before) = (prices::Profile::for_preset(&preset), work.total.gpu_ms.unwrap());
		let motion = Motion {
			shadows: crate::cost::Count { draws: 30, triangles: 100_000 },
			lit: crate::cost::motion::Lit { maps: 10.0, ..Default::default() },
			skylit: crate::cost::motion::Skylit { maps: 4, blurred: 500, copied: 200, remade: 64, ..Default::default() },
			..Default::default()
		};
		add_motion(&mut work, &motion, &profile);
		let card = prices::DESKTOP_CARD;
		let maps = card.moving_ms + 10.0 * card.lamp_map_ms + 4.0 * card.sun_map_ms + 0.5 * card.sun_blur_ms + 0.2 * card.sun_copy_ms + 0.064 * card.sun_remake_ms + 0.1 * card.map_triangle_ms;
		assert!((work.total.gpu_ms.unwrap() - before - maps).abs() < 1e-9);
		// one thing that moves in the view, or many, or a mesh that changes: one step; a picture or an emitter: none
		let changed = |change: Change| Motion { changes: vec![(at[0], change)], ..Default::default() };
		let moved = |parts: &[usize]| Motion { moved: parts.iter().map(|&part| at[part]).collect(), ..Default::default() };
		let out = |clear_moves: u64| Motion { moved: vec![Ref::new()], clear_moves, ..Default::default() };
		for (motion, steps) in [(out(0), 0.0), (moved(&[0]), 1.0), (moved(&[0, 1, 2]), 1.0), (changed(Change::Mesh), 1.0), (changed(Change::Fade), 1.0), (changed(Change::Picture), 0.0), (changed(Change::Emitter), 0.0), (out(1), 1.0)] {
			let before = (work.total.card.moving, work.total.gpu_ms.unwrap());
			add_motion(&mut work, &motion, &profile);
			assert_eq!(work.total.card.moving - before.0, steps, "{motion:?}");
			assert!((work.total.gpu_ms.unwrap() - before.1 - steps * card.moving_ms).abs() < 1e-9, "{motion:?}");
		}
		for (change, price) in [(Change::MeshFade, profile.mesh_faded_ms), (Change::EmptyMeshHide, profile.faded_ms)] {
			let before = (work.total.cpu_ms, work.total.card.moving);
			add_motion(&mut work, &changed(change), &profile);
			assert!((work.total.cpu_ms - before.0 - price).abs() < 1e-9);
			assert_eq!(work.total.card.moving - before.1, 1.0);
		}
		// what a part that moves carries is charged to it, picture by picture
		let (before, motion) = (work.total.cpu_ms, Motion { moved: vec![at[0]], carried: vec![(at[0], 3)], ..Default::default() });
		let had = work.by_instance[&at[0]].carried;
		add_motion(&mut work, &motion, &profile);
		assert!((work.total.cpu_ms - before - profile.mover_ms - 3.0 * profile.carried_ms).abs() < 1e-9);
		assert_eq!(work.by_instance[&at[0]].carried - had, 3.0);
	}

	fn post_work(lighting: Vec<InstanceBuilder>, current: Vec<InstanceBuilder>, level: u32) -> ViewWork {
		post_work_with_lighting(lighting, current, level, false)
	}

	fn post_work_with_lighting(lighting: Vec<InstanceBuilder>, current: Vec<InstanceBuilder>, level: u32, lent: bool) -> ViewWork {
		let options = super::super::CostOptions { attribute: true, preset: Some("desktop".into()), quality: Some(level), ..Default::default() };
		post_work_for_screen(lighting, current, lent, options, (1920, 1080))
	}

	fn post_work_for_screen(lighting: Vec<InstanceBuilder>, current: Vec<InstanceBuilder>, lent: bool, options: super::super::CostOptions, size: (u32, u32)) -> ViewWork {
		let preset = super::super::agent::preset_of(&options, size).unwrap();
		let quality = Quality::of_scale(options.quality(), options.client_quality, preset.phone);
		let (width, height) = preset.analysis_size();
		let camera = InstanceBuilder::new("Camera").with_children(current);
		let workspace = InstanceBuilder::new("Workspace").with_property("CurrentCamera", camera.referent())
			.with_child(InstanceBuilder::new("Camera").with_name("Other").with_child(InstanceBuilder::new("DepthOfFieldEffect")))
			.with_child(camera);
		let dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel").with_child(workspace).with_child(InstanceBuilder::new("Lighting").with_children(lighting)));
		let document = Document::new(dom);
		let scene = crate::scene::extract::extract(&document);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
		let analysis = Analysis::new(&scene, &document, &assets, &options);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, size.0, size.1);
		let cost = analysis.view("post", &camera, size.0 as f32 / size.1 as f32, &options);
		let owners = Owners::new(&document, &scene, &analysis, lent);
		let counts = ViewPixels { width, height, ..Default::default() };
		view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, Some(&counts), &preset, &quality)
	}

	#[test]
	fn mobile_q5_omits_field_and_rays_from_the_phone_estimate() {
		let measure = |lighting| {
			let options = super::super::CostOptions {
				attribute: true, preset: Some("phone".into()), quality: Some(5),
				mobile: Some(prices::MobileScreen { dpi_scale: 1.25, saved_quality: Some(3) }),
				..Default::default()
			};
			post_work_for_screen(lighting, vec![], false, options, (960, 540)).total
		};
		let blank = measure(vec![]);
		let effects = measure(vec![
			InstanceBuilder::new("DepthOfFieldEffect").with_property("FarIntensity", 0.45f32),
			InstanceBuilder::new("SunRaysEffect").with_property("Intensity", 0.45f32),
		]);
		assert_eq!((effects.gpu_units, effects.gpu_ms, effects.ms), (blank.gpu_units, blank.gpu_ms, blank.ms));
	}

	#[test]
	fn post_units_follow_the_field_and_rays_switch() {
		for (class, property, units) in [("DepthOfFieldEffect", "FarIntensity", 0.8), ("SunRaysEffect", "Intensity", 0.4)] {
			for level in 1..=21 {
				let effect = || InstanceBuilder::new(class).with_property(property, 0.45f32);
				let expected = if level < 16 { 0.0 } else { units };
				for work in [
					post_work(vec![effect()], vec![], level),
					post_work(vec![], vec![effect()], level),
					post_work_with_lighting(vec![effect()], vec![], level, true),
				] {
					assert_eq!(work.total.gpu_units, expected, "{class} at {level}");
				}
			}
		}
	}

	#[test]
	fn post_work_camera_effects_match_lighting_by_instance() {
		for (class, property, value, units) in [
			("DepthOfFieldEffect", "FarIntensity", 0.45f32, 0.8f64),
			("BloomEffect", "Intensity", 0.5, 0.5),
			("ColorCorrectionEffect", "Contrast", 0.2, 0.1),
			("SunRaysEffect", "Intensity", 0.3, 0.4),
			("BlurEffect", "Size", 8.0, 0.6),
		] {
			let effect = || InstanceBuilder::new(class).with_property(property, value);
			let (light, lens) = (effect(), effect());
			let (a, b) = (light.referent(), lens.referent());
			let original = post_work(vec![light], vec![], 21);
			let moved = post_work(vec![], vec![lens], 21);
			assert_eq!(original.by_instance[&a].gpu_units.to_bits(), units.to_bits(), "{class}");
			assert_eq!(moved.by_instance.get(&b), Some(&original.by_instance[&a]), "{class}");
			assert_eq!(moved.total, original.total, "{class}");
			assert_eq!(moved.by_instance.get(&Ref::none()), original.by_instance.get(&Ref::none()), "{class}");
		}
	}

	#[test]
	fn post_work_lighting_only_keeps_per_instance_estimates() {
		let light = vec![
			InstanceBuilder::new("ColorGradingEffect"),
			InstanceBuilder::new("BlurEffect").with_property("Size", 2.0f32),
			InstanceBuilder::new("BlurEffect").with_property("Size", 8.0f32),
		];
		let ids: Vec<_> = light.iter().map(InstanceBuilder::referent).collect();
		let work = post_work(light, vec![], 21);
		let profile = prices::Profile::for_preset(&Preset::named("desktop").unwrap()).counted(true);
		let blur = CardWork { blur: 1920.0 * 1080.0, blur_passes: 1.0, ..Default::default() };
		assert_eq!(work.by_instance[&ids[0]], Work::default().priced(0.1, &profile));
		assert_eq!(work.by_instance[&ids[1]], Work::default().priced(0.6, &profile));
		assert_eq!(work.by_instance[&ids[2]], Work { card: blur, ..Default::default() }.priced(0.6, &profile));
	}

	#[test]
	fn post_work_lighting_field_uses_child_order() {
		let field = |far: f32, near: f32| InstanceBuilder::new("DepthOfFieldEffect").with_property("FarIntensity", far).with_property("NearIntensity", near);
		for (far, near, later) in [(0.45, 0.0, 0.0), (0.0, 0.45, 0.0), (0.0, 0.0, 0.45)] {
			let single = post_work(vec![field(far, near)], vec![], 21);
			let first = field(far, near).with_name("Z");
			let second = field(later, 0.0).with_name("A");
			let (z, a) = (first.referent(), second.referent());
			let work = post_work(vec![first, second], vec![], 21);
			assert_eq!(work.by_instance[&z].card, CardWork::depth_of_field(far, near, 1920.0 * 1080.0, 1080));
			assert_eq!(work.by_instance[&a].card, CardWork::default());
			assert_eq!(work.by_instance[&z].gpu_units, 0.8);
			assert_eq!(work.by_instance[&a].gpu_units, 0.8);
			assert_eq!(work.total.card, single.total.card);
			assert_eq!(work.total.gpu_ms, single.total.gpu_ms);
		}
	}

	#[test]
	fn post_work_summed_rays_bill_the_spread_owner_once() {
		let rays = |intensity: f32| InstanceBuilder::new("SunRaysEffect").with_property("Intensity", intensity);
		for (first, second, camera) in [(0.4, 0.1, false), (0.4, 0.4, false), (0.4, 0.0, false), (0.1, 0.4, false), (0.4, 0.4, true)] {
			let z = rays(first).with_name("Z");
			let a = rays(second).with_name("A");
			let (z_id, a_id) = (z.referent(), a.referent());
			let work = if camera { post_work(vec![z], vec![a], 21) } else { post_work(vec![z, a], vec![], 21) };
			let owner = if first >= second { z_id } else { a_id };
			assert_eq!(work.total.card.rays, 1920.0 * 1080.0);
			assert_eq!(work.by_instance[&owner].card.rays, work.total.card.rays);
			assert_eq!(work.by_instance[&z_id].gpu_units, 0.4);
			assert_eq!(work.by_instance[&a_id].gpu_units, 0.4);
		}
	}

	#[test]
	fn post_work_lent_field_and_rays_stay_shared() {
		let field = InstanceBuilder::new("DepthOfFieldEffect").with_property("FarIntensity", 0.45f32).with_property("NearIntensity", 0.0f32);
		let rays = || InstanceBuilder::new("SunRaysEffect").with_property("Intensity", 0.3f32);
		let work = post_work_with_lighting(vec![field, rays()], vec![rays()], 21, true);
		let shared = &work.by_instance[&Ref::none()];
		assert_eq!(shared.card.field, 1920.0 * 1080.0);
		assert_eq!(shared.card.rays, 1920.0 * 1080.0);
		assert_eq!(shared.gpu_units, 1.6);
		assert_eq!(shared.card, work.total.card);
		assert_eq!(shared.gpu_units, work.total.gpu_units);
	}

	#[test]
	fn post_work_first_enabled_field_wins_before_path_sorting() {
		let field = |far: f32| InstanceBuilder::new("DepthOfFieldEffect").with_property("FarIntensity", far).with_property("NearIntensity", 0.0f32);
		for (enabled, far) in [(true, 0.2), (false, 0.2), (true, 0.0)] {
			let light = field(far).with_property("Enabled", enabled);
			let first = field(0.45).with_name("Z");
			let owner = if enabled { light.referent() } else { first.referent() };
			let work = post_work(vec![light], vec![first, field(0.7).with_name("A")], 21);
			if far == 0.0 {
				assert_eq!(work.total.gpu_units, 0.0);
				assert_eq!(work.total.card.field, 0.0);
			} else {
				assert_eq!(work.total.gpu_units, 0.8);
				assert_eq!(work.by_instance[&owner].card.field, 1920.0 * 1080.0);
				assert_eq!(work.by_instance[&owner].gpu_units, 0.8);
			}
		}
	}

	#[test]
	fn post_work_combined_effects_and_winning_passes() {
		let rays = |intensity: f32| InstanceBuilder::new("SunRaysEffect").with_property("Intensity", intensity);
		let light = vec![rays(0.1), InstanceBuilder::new("BloomEffect"), InstanceBuilder::new("ColorCorrectionEffect"), InstanceBuilder::new("BlurEffect").with_property("Size", 2.0f32)];
		let lens = vec![rays(0.4), InstanceBuilder::new("BloomEffect"), InstanceBuilder::new("ColorCorrectionEffect"), InstanceBuilder::new("BlurEffect")];
		let (a, b) = (light.iter().map(InstanceBuilder::referent).collect::<Vec<_>>(), lens.iter().map(InstanceBuilder::referent).collect::<Vec<_>>());
		let work = post_work(light, lens, 21);
		for (i, units) in [0.4, 0.5, 0.1].into_iter().enumerate() {
			assert_eq!(work.by_instance[&a[i]].gpu_units, units);
			assert_eq!(work.by_instance[&b[i]].gpu_units, units);
		}
		assert_eq!(work.total.card.rays, 1920.0 * 1080.0);
		assert_eq!(work.by_instance[&b[0]].card.rays, work.total.card.rays);
		assert!(!work.by_instance.contains_key(&a[3]));
		assert_eq!(work.by_instance[&b[3]].gpu_units, 0.6);
		assert_eq!(work.by_instance[&b[3]].card.blur_passes, 1.0);
	}

	#[test]
	fn post_work_inactive_and_lighting_only_classes_stay_off_camera() {
		let lens = vec![
			InstanceBuilder::new("ColorGradingEffect"), InstanceBuilder::new("Atmosphere"), InstanceBuilder::new("Clouds"),
			InstanceBuilder::new("ColorCorrectionEffect").with_property("Enabled", false),
			InstanceBuilder::new("DepthOfFieldEffect").with_property("FarIntensity", 0.0f32).with_property("NearIntensity", 0.0f32),
			InstanceBuilder::new("BloomEffect").with_property("Intensity", 0.0f32),
			InstanceBuilder::new("SunRaysEffect").with_property("Intensity", 0.0f32),
			InstanceBuilder::new("BlurEffect").with_property("Size", 0.0f32),
		];
		let baseline = post_work(vec![], vec![], 21);
		assert_eq!(post_work(vec![], lens, 21).by_instance, baseline.by_instance);
		assert_eq!(post_work(vec![], vec![InstanceBuilder::new("BloomEffect")], 5).total.gpu_units, 0.0);
	}

	#[test]
	fn only_the_strongest_enabled_blur_pays_for_one_full_window() {
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(std::env::temp_dir().join("r-object-cost-attribute-test")) });
		let preset = Preset::named("desktop").unwrap();
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0; 3], target: [0.0, 0.0, -1.0], fov: 70.0 }.place(None, 1920, 1080);
		let pixels = ViewPixels { width: 960, height: 540, ..Default::default() };
		let active = CardWork { blur: 1920.0 * 1080.0, blur_passes: 1.0, ..Default::default() };
		for (light, lens, level, lent) in [(1.0, 12.0, 21, false), (12.0, 1.0, 1, false), (0.0, 0.0, 21, false), (1.0, 0.0, 21, true)] {
			let effect = |size: f32| InstanceBuilder::new("BlurEffect").with_property("Size", size);
			let (a, b) = (effect(light), effect(lens));
			let owner = if lent { Ref::none() } else if lens > light { b.referent() } else { a.referent() };
			let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
			let root = dom.root_ref();
			dom.insert(root, InstanceBuilder::new("Lighting").with_child(effect(50.0).with_property("Enabled", false)).with_child(a));
			dom.insert(root, InstanceBuilder::new("Workspace").with_child(InstanceBuilder::new("Camera").with_child(b)));
			let document = Document::new(dom);
			let scene = crate::scene::extract::extract(&document);
			let options = super::super::CostOptions { attribute: true, quality: Some(level), ..Default::default() };
			let analysis = Analysis::new(&scene, &document, &assets, &options);
			let cost = analysis.view("blur", &camera, 1920.0 / 1080.0, &options);
			let owners = Owners::new(&document, &scene, &analysis, lent);
			let ids = InstanceIds::new(&document);
			let quality = Quality::of_scale(level, None, false);
			let measure = |pixels| view(&scene, &analysis, &owners, &ids, &cost, &camera, pixels, &preset, &quality);
			let work = measure(Some(&pixels));
			if light == 0.0 && lens == 0.0 {
				assert_eq!(work.total.card.blur_passes, 0.0);
				assert_eq!(work.total.card.blur, 0.0);
			} else {
				assert_eq!(work.by_instance[&owner].card.blur, active.blur);
				assert_eq!(work.total.card.blur, active.blur);
				assert_eq!(work.total.card.blur_passes, 1.0);
				let mut without = work.total;
				without.card.blur = 0.0;
				without.card.blur_passes = 0.0;
				let extra = work.total.gpu_ms.unwrap() - prices::DESKTOP_CARD.ms(&without);
				assert!((extra - 0.01061072).abs() < 1e-9, "{extra}");
			}
			let uncounted = measure(None);
			assert!(uncounted.total.gpu_ms.is_none());
			assert_eq!(uncounted.total.card.blur_passes, 0.0);
		}
	}

	/// What a view charges its interface: each GUI its own triangles, two of one name too, a turned image's soft edges left out, a BillboardGui once.
	#[test]
	fn guis_are_charged_their_own_triangles() {
		use rbx_dom_weak::types::{ContentId, UDim, UDim2};

		let size = |scale: f32, offset: i32| UDim2::new(UDim::new(scale, offset), UDim::new(scale, offset));
		let frame = |size: UDim2| InstanceBuilder::new("Frame").with_property("BorderSizePixel", 0i32).with_property("Size", size);
		let image = |size: UDim2| InstanceBuilder::new("ImageLabel").with_property("BackgroundTransparency", 1.0f32).with_property("Image", ContentId::from("rbxasset://textures/a.png")).with_property("Size", size);
		let mut model = ModelBuilder::new("World");
		let player_gui = model.child(model.model, InstanceBuilder::new("PlayerGui"));
		let turned = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_child(image(size(0.0, 60)).with_property("Rotation", 30.0f32)));
		let plain = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_property("DisplayOrder", 2i32).with_child(frame(size(0.0, 60))));
		let repeated = model.child(player_gui, InstanceBuilder::new("ScreenGui").with_property("DisplayOrder", 5i32).with_children([
			image(size(0.0, 60)), frame(size(0.0, 60)), image(size(0.0, 60)),
		]));
		let part = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
		let billboard = model.child(part, InstanceBuilder::new("BillboardGui").with_property("Size", size(4.0, 0)));
		model.child(billboard, frame(size(1.0, 0)));
		model.child(billboard, image(size(1.0, 0)));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-gui-work-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let options = super::super::CostOptions { attribute: true, ..Default::default() };
		let analysis = Analysis::new(&scene, &document, &assets, &options);
		let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 5.0, 30.0], target: [0.0, 0.0, 0.0], fov: 70.0 }.place(None, 1920, 1080);
		let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
		let owners = Owners::new(&document, &scene, &analysis, false);
		let work = view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, None, &Preset::named("desktop").unwrap(), &Quality::of_scale(21, None, false));
		let _ = std::fs::remove_dir_all(&state);
		let of = |gui: Ref| (work.by_instance[&gui].triangles, work.by_instance[&gui].gui_triangles, work.by_instance[&gui].guis);
		assert_eq!((of(turned), of(plain), of(billboard)), ((10.0, 2.0, 0.0), (2.0, 2.0, 0.0), (4.0, 4.0, 1.0)));
		assert_eq!((work.total.screens, work.total.guis, work.total.gui_triangles), (1.0, 1.0, 14.0));
		// (five draws: the picture, a frame, the picture, a frame, the picture)
		assert_eq!(work.total.screen_draws, ScreenWork { guis: 3.0, draws: 5.0, first: 2.0, again: 3.0, triangles: 10.0, plain_triangles: 4.0, picture_triangles: 6.0, ..Default::default() });
		assert_eq!(work.by_instance[&turned].screen_draws, ScreenWork { guis: 1.0, draws: 1.0, first: 1.0, triangles: 2.0, picture_triangles: 2.0, ..Default::default() });
		assert_eq!(work.by_instance[&repeated].screen_draws, ScreenWork { guis: 1.0, draws: 3.0, again: 3.0, triangles: 6.0, plain_triangles: 2.0, picture_triangles: 4.0, ..Default::default() });
		assert!(work.by_instance[&billboard].screen_draws.is_empty());
		assert_eq!(work.by_instance[&billboard].card.interface, 0.0);
		assert_eq!(work.by_instance[&plain].card.interface, 3_600.0);
		assert_eq!(work.by_instance[&repeated].card.interface, 10_800.0);
		assert_eq!(work.total.card.interface, work.by_instance[&turned].card.interface + 14_400.0);

		// Detailed screen counts must leave the generic phone draws and triangles fully priced.
		let mut phone = Preset::named("phone").unwrap();
		let measure = |preset: &Preset| view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, None, preset, &Quality::of_scale(5, None, true));
		let legacy = measure(&phone);
		phone.mobile = Some(prices::MobileScreen { dpi_scale: 1.25, saved_quality: Some(3) });
		let mobile = measure(&phone);
		assert!(legacy.total.screen_draws.is_empty());
		assert_eq!(mobile.total.screen_draws, work.total.screen_draws);
		assert_eq!(mobile.total.card.interface, 0.0);
		assert_eq!(mobile.total.cpu_ms.to_bits(), legacy.total.cpu_ms.to_bits());
	}

	/// A wall takes the draws of what stands behind it, not the CPU time of its emitters, beams and groups of parts; and the copies of one batch are a
	/// group in each cell of the world they stand in.
	#[test]
	fn a_wall_leaves_emitters_beams_and_groups_their_cost() {
		let total = |wall: bool| {
			let mut model = ModelBuilder::new("Map");
			let holder = model.part(&PartSpec { transparency: 1.0, ..Default::default() });
			let emitter = InstanceBuilder::new("ParticleEmitter")
				.with_property("Rate", 100.0f32)
				.with_property("Lifetime", rbx_dom_weak::types::NumberRange::new(2.0, 2.0))
				.with_property("Speed", rbx_dom_weak::types::NumberRange::new(0.0, 0.0));
			model.child(holder, emitter);
			let end = |x: f32| InstanceBuilder::new("Attachment").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::new(x, 0.0, 0.0))));
			let a = model.child(holder, end(-3.0));
			let b = model.child(holder, end(3.0));
			model.child(holder, InstanceBuilder::new("Beam").with_property("Attachment0", a).with_property("Attachment1", b).with_property("Segments", 10i32));
			// ten blocks alike on either side of the border between two cells, at x 0
			let mut blocks = Vec::new();
			for step in 0..10 {
				for side in [-1.0, 1.0] {
					let at = Vec3::new(side * (3.0 * step as f32 + 2.0), 5.0, -10.0);
					blocks.push(model.part(&PartSpec { cframe: Affine3A::from_translation(at), size: Vec3::splat(2.0), ..Default::default() }));
				}
			}
			if wall {
				model.part(&PartSpec { cframe: Affine3A::from_translation(Vec3::new(0.0, 30.0, 45.0)), size: Vec3::new(400.0, 200.0, 4.0), ..Default::default() });
			}
			let document = model.into_document();
			let scene = crate::scene::extract::extract(&document);
			let state = std::env::temp_dir().join(format!("r-object-wall-test-{}-{wall}", std::process::id()));
			let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
			let options = super::super::CostOptions { attribute: true, ..Default::default() };
			let analysis = Analysis::new(&scene, &document, &assets, &options);
			let camera = crate::render::camera::CameraSpec::LookAt { eye: [0.0, 60.0, 80.0], target: [0.0, 0.0, 0.0], fov: 70.0 }.place(None, 1920, 1080);
			let cost = analysis.view("test", &camera, 1920.0 / 1080.0, &options);
			let owners = Owners::new(&document, &scene, &analysis, false);
			let work = view(&scene, &analysis, &owners, &InstanceIds::new(&document), &cost, &camera, None, &Preset::named("desktop").unwrap(), &Quality::of_scale(21, None, false));
			let _ = std::fs::remove_dir_all(&state);
			assert!(blocks.iter().all(|block| (work.by_instance[block].groups - 0.1).abs() < 1e-9), "each block a tenth of its group");
			work.total
		};
		let (open, walled) = (total(false), total(true));
		assert_eq!((open.emitters, open.particles, open.beams, open.groups.round()), (1.0, 200.0, 1.0, 2.0));
		// (and the wall's own group)
		assert_eq!((walled.emitters, walled.particles, walled.beams, walled.groups.round()), (1.0, 200.0, 1.0, 3.0));
		assert_eq!((open.card.pass_only, walled.card.pass_only), (0.0, 200.0));
		assert!(walled.draws < open.draws, "{} {}", walled.draws, open.draws);
	}

	#[test]
	fn a_visible_occluded_outline_adds_one_shared_pass() {
		let count = |enabled: bool, mode: u32, fill: f32, outline: f32, visible: bool, parts: usize| {
			let mut workspace = InstanceBuilder::new("Workspace");
			let mut pixels = ViewPixels { width: 1280, height: 720, ..Default::default() };
			for i in 0..parts {
				let mark = InstanceBuilder::new("Highlight")
					.with_property("Enabled", enabled)
					.with_property("DepthMode", rbx_dom_weak::types::Enum::from_u32(mode))
					.with_property("FillTransparency", fill)
					.with_property("OutlineTransparency", outline);
				let at = Vec3::new(i as f32 * 5.0, 0.0, -20.0);
				let part = InstanceBuilder::new("Part").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(at)));
				workspace = workspace.with_child(part.with_child(mark));
				if visible {
					pixels.part_pixels.insert(i, 1);
				}
			}
			attributed_counts(workspace, InstanceBuilder::new("Lighting"), Some(&pixels)).total
		};
		let off = count(false, 1, 1.0, 0.0, true, 1);
		let on = count(true, 1, 1.0, 0.0, true, 1);
		assert_eq!((off.card.outline_passes, on.card.outline_passes), (0.0, 1.0));
		assert_eq!((on.draws - off.draws, on.triangles - off.triangles), (1.0, 12.0));
		assert!(((on.gpu_ms.unwrap() - off.gpu_ms.unwrap()) * 1e3 - 6.648).abs() < 1e-9);
		assert_eq!(count(true, 1, 1.0, 0.0, true, 2).card.outline_passes, 1.0);
		assert_eq!(count(true, 1, 1.0, 0.0, false, 1).card.outline_passes, 0.0);
		assert_eq!(count(true, 1, 0.5, 0.0, true, 1).card.outline_passes, 0.0);
		assert_eq!(count(true, 1, 1.0, 1.0, true, 1).card.outline_passes, 0.0);
		assert_eq!(count(true, 0, 1.0, 0.0, true, 1).card.outline_passes, 0.0);
	}

	#[test]
	fn a_highlight_redraw_belongs_to_the_part_it_covers() {
		let mut model = ModelBuilder::new("Map");
		let spec = PartSpec { name: "Twin".into(), ..Default::default() };
		let first = model.part(&spec);
		let second = model.part(&spec);
		model.child(second, InstanceBuilder::new("Highlight"));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let meshes = crate::cost::meshes::Meshes { stats: HashMap::new(), missing: Vec::new(), absent: Default::default() };
		let analysis = Analysis::new_with_meshes(&scene, &document, crate::cost::undrawn(&scene, &document), meshes, &Default::default(), &Default::default(), &HashMap::new(), None, &mut Default::default());
		let owners = Owners::new(&document, &scene, &analysis, false);
		let index = analysis.items.iter().position(|item| item.kind == Kind::Highlight).unwrap();
		assert_eq!(owners.by_path[&analysis.items[index].path], first);
		assert_eq!(owners.item(&analysis, index), second);
	}

	/// Two emitters named Dust on one part, the first at Rate 0 (fired by script, no item), and two
	/// lights named Lamp, the first disabled (no scene light): what draws is charged to the second of
	/// each, not to the first of the name.
	#[test]
	fn same_named_effects_and_lights_are_charged_to_the_ones_that_draw() {
		let mut model = ModelBuilder::new("Map");
		let torch = model.part(&PartSpec { name: "Torch".into(), ..Default::default() });
		let silent = model.child(torch, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("Rate", 0.0f32));
		let dust = model.child(torch, InstanceBuilder::new("ParticleEmitter").with_name("Dust").with_property("Rate", 50.0f32));
		let off = model.child(torch, InstanceBuilder::new("PointLight").with_name("Lamp").with_property("Enabled", false).with_property("Brightness", 3.0f32));
		let lamp = model.child(torch, InstanceBuilder::new("PointLight").with_name("Lamp").with_property("Brightness", 5.0f32));
		// a legacy Fire: its emitters' scene paths are `Map.Torch.Fire#...`
		let brazier = model.part(&PartSpec { name: "Brazier".into(), ..Default::default() });
		let fire = model.child(brazier, InstanceBuilder::new("Fire"));
		let document = model.into_document();
		let scene = crate::scene::extract::extract(&document);
		let state = std::env::temp_dir().join(format!("r-object-owners-test-{}", std::process::id()));
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let analysis = Analysis::new(&scene, &document, &assets, &super::super::CostOptions::default());
		let owners = Owners::new(&document, &scene, &analysis, false);
		let emitters: Vec<(String, Ref)> = analysis.items.iter().enumerate().filter(|(_, item)| item.kind == Kind::Emitter).map(|(index, item)| (item.path.clone(), owners.item(&analysis, index))).collect();
		let torch_emitters: Vec<Ref> = emitters.iter().filter(|(path, _)| path.contains("Torch")).map(|(_, referent)| *referent).collect();
		assert!(!torch_emitters.is_empty(), "the Rate 50 emitter draws");
		assert!(torch_emitters.iter().all(|referent| *referent == dust && *referent != silent));
		let fire_emitters: Vec<&(String, Ref)> = emitters.iter().filter(|(path, _)| path.contains("Brazier")).collect();
		assert!(!fire_emitters.is_empty() && fire_emitters.iter().all(|(_, referent)| *referent == fire), "the Fire's emitters are the Fire's: {fire_emitters:?}");
		assert_eq!(scene.lights.len(), 1, "the disabled light is not read");
		assert!(owners.light(0) == lamp && owners.light(0) != off);
		let _ = std::fs::remove_dir_all(&state);
	}
}
