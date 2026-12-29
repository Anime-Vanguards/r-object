//! What a Roblox client draws at each graphics quality level, 1 to 21 (notes/render.md "Graphics quality
//! levels"): measured in a rendered Roblox client (0.747, desktop 1600 x 900, one level pinned a
//! session) with `fixtures/quality-levels.luau`, under `LightingStyle` Realistic or Soft and
//! `PrioritizeLightingQuality` true or false.
//!
//! A view asks for a level with `ViewRequest::quality` (`--quality`); without one it draws level 21 under the scene's
//! Lighting, as a client at 21 draws it, with nothing culled. [`Quality`] holds every switch the level moves. The renderer
//! follows the sun's shadow maps' reach and the voxel sun past it, local lights' per-pixel reach, the shading's
//! tiers (per pixel round the focus, high quality round the camera), the built-in glow, BloomEffect, ambient
//! occlusion, anti-aliasing, SunRays and DepthOfField, Glass refraction and the particles' Rate.
//!
//! [`drawn`] says which parts a level leaves out for being too far or too small: the one place with that rule, for
//! `--quality`, `--lod roblox:N` and `r-object cost` alike.

use glam::Vec3;
use serde::Serialize;

use crate::render::camera::Camera;

/// The highest level, what every picture draws without a level.
pub const TOP: u32 = 21;

/// Where the sun's shadow maps reach from the camera: full to `full`, fading linearly to nothing at `gone`
/// (studs, by a point's distance from the camera, not its depth); past it the light grid's voxel sun (within the chunks a
/// client keeps round Camera.Focus: shaders/shadow.wgsl `light_grid_sun`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SunReach {
	pub full: f32,
	pub gone: f32,
}

/// What a graphics quality level draws.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
	pub level: u32,
	/// Whether any part is lit per pixel, with the direct specular: those within `lit_radius` of the focus (from
	/// level 5; 7 under PrioritizeLightingQuality false). Below, every part takes the lowest shading.
	pub specular: bool,
	/// The sun's shadow maps (from level 8; 14 under PrioritizeLightingQuality false; never under LightingStyle Soft with
	/// it false), `None` below: the voxel sun everywhere.
	pub sun_shadows: Option<SunReach>,
	/// Local lights light surfaces per pixel, with their shadows, up to the first distance from the camera and through the light
	/// grid's voxels alone from the second, evenly between. Both 0: the voxels everywhere (below 12, 15 under
	/// PrioritizeLightingQuality false, every level under Soft). Infinite: as level 21 (r-object's own handover at 580-600 studs).
	pub light_reach: [f32; 2],
	/// The high-quality shading's radius from the camera (metals' and Foil's reflections, the sky's specular
	/// on SmoothPlastic, textures' detail), halfway through its blend of a quarter of it each way: 0 none,
	/// infinite everywhere. Past it, within `lit_radius` of the focus, the low-quality shading: per pixel with the
	/// direct specular, without the sky's specular, normal maps or metalness.
	pub shading_radius: f32,
	/// How far a part's cluster (`back_light_radius`) may be from the view's focus (Camera.Focus) and still be lit per
	/// pixel, with the direct specular (the low-quality shading, and the high-quality one within `shading_radius`): none
	/// at levels 1-4, 9.85 studs at 5, 34 at 6, 73 at 7 ... 581 at 14, 935 at 17, 1,200 from 19; under
	/// PrioritizeLightingQuality false none through 6, 2.1 at 7 ... 98 at 12; past it the lowest shading (lit by vertex:
	/// no specular per pixel, the sky's light the same from every side).
	pub lit_radius: f32,
	/// How far a part's cluster may be from the view's focus and still take the sun as the parts round the focus do,
	/// faces turned away from it unlit. Past it a face turned away from the sun takes 0.41 · |n·l| of the sun's light
	/// (through the light grid's voxel sun). A cluster is the parts whose middles share a 128 x 64 x 128-stud cell of the
	/// world, by the box round them all, and a part's box distance is its cluster's: 0 (every part) at levels 1-5, 5
	/// studs at 6, 19.5 at 7, 39 at 8, 66.5 at 9 ... 525.5 at 18, 599.5 from 19 (the shadow maps' reach from 9 to 17);
	/// under PrioritizeLightingQuality false 0 through 9, 3 at 10 ... 51 at 13, then about the maps' reach under false;
	/// under LightingStyle Soft with it false 0 at every level, where no level draws the maps.
	pub back_light_radius: f32,
	/// The glow round Neon and very bright pixels, a BloomEffect's or the built-in one: 0 none at levels 1-5, 1 at 6-11
	/// from a picture an eighth of the view's size (render/bloom.rs Bloom::low), 2 the whole chain from 12.
	pub glow: u8,
	/// Ambient occlusion (from 20).
	pub ambient_occlusion: bool,
	/// Anti-aliasing samples: 1 at levels 1-16, 2 at 17, 4 from 18.
	pub msaa: u32,
	/// Glass refracts what is behind it (from 16; plain blending below; mesh.wgsl `fs_glass`), and so do the water's ripples (`fs_water`).
	pub glass_refraction: bool,
	/// How far ahead of the camera, in studs, the terrain's water mirrors the opaque parts of the picture and not the sky alone (mesh.wgsl
	/// `water_scene`): 0 at levels 1 to 15 (recorded at 1, 5, 10 and 15), 250 at 17. The others are our own between what is recorded:
	/// 150 to 222 at 16, 306 to 400 at 21 (18 to 20 alike, as far as their pictures tell: 294 to 400).
	pub water_mirror: f32,
	/// SunRaysEffect and DepthOfFieldEffect (from 16).
	pub sun_rays_depth_of_field: bool,
	/// How many particles the Rates of the scene's emitters may keep alive together before each makes less ([`Quality::particle_share`]):
	/// 1,806 + 624 a level, a line through levels 1, 2 and 5 that foretold the share at 3 and 7 within 0.02 (recorded in a Roblox 0.751
	/// client, `a_level_makes_what_its_budget_of_particles_leaves_of_every_rate_as_recorded`). 6,550 alive are whole at 8, 10 and 21. No
	/// recording has more, so from 9 to 20 the line is only carried on, and 21 has no budget.
	pub particle_budget: f32,
}

/// The sun's shadow maps under PrioritizeLightingQuality true (the `coverage` station: rails 6 studs up
/// running away from the camera, three cameras looking 10, 45 and 0 degrees down putting each strip's end
/// at the same distance): full to, gone by (studs) at levels 8-18; 587.5 with no fade from 19, as 21
/// (render::SUN_SHADOWS). "Gone by" follows 2.5 L² - 15.5 L + 3 within 6 studs; level 8's is that formula
/// (no strip is that near: a column 10 studs off casts its shadow at 8 and none at 7), 18's full-to
/// unmeasured (its strip's last 15 studs taken as the fade, the levels below fading over 12-17; 9's over 7).
const SUN_REACH: [(f32, f32); 11] = [
	(26.0, 40.0),
	(59.0, 66.0),
	(86.0, 98.0),
	(122.0, 135.0),
	(163.0, 177.0),
	(208.0, 224.0),
	(260.0, 276.0),
	(316.0, 331.0),
	(376.0, 391.0),
	(439.0, 456.0),
	(520.0, 535.0),
];

/// Under PrioritizeLightingQuality false the maps start at 14: gone by 84, 136, 208, ~308 and ~440 studs at
/// 14-18 (the fade not measured: 14 studs taken, as true's), 587.5 from 19.
const SUN_REACH_UNPRIORITIZED: [f32; 5] = [84.0, 136.0, 208.0, 308.0, 440.0];

/// Level 21's reach (render::SUN_SHADOWS: the client's shadow stops 587.5 studs from the camera).
const SUN_REACH_TOP: f32 = crate::render::SUN_SHADOWS.reach;

/// How far from the camera a level still draws a part, in studs: [`drawn`]'s first limit.
pub fn view_distance(level: u32) -> f32 {
	match level {
		0 | 1 => 500.0,
		2 => 800.0,
		3 => 1200.0,
		4..=12 => 1600.0,
		13 => 2200.0,
		14 => 3000.0,
		15 => 4000.0,
		16 => 6000.0,
		17 => 10000.0,
		_ => 100_000.0,
	}
}

/// Whether graphics quality `level` draws a part whose box in world axes has this middle and size
/// ([`crate::lod::world_size`]). The box is the one round what the part draws: a SpecialMesh's is its mesh's. Left out is a
/// part
///
/// - too far: the box's nearest point is farther than the level's [`view_distance`], in a straight line, at any field of
///   view;
/// - too small: the box's diagonal takes fewer than (24 - level) / 3 pixels in a view 1,080 pixels tall (whatever the
///   view's own height), seen as deep along the look as the box's middle is, so not in a straight line.
///
/// A Roblox client (0.751) at every level (notes/render.md "Too far and too small"): ladders of parts, of which
/// `Stats.SceneTriangleCount` says how many are drawn, put each limit within 0.15 % of this.
pub fn drawn(level: u32, camera: &Camera, middle: Vec3, size: Vec3) -> bool {
	let half = size * 0.5;
	if crate::lod::box_distance(camera.eye, middle - half, middle + half) > view_distance(level) {
		return false;
	}
	// half of what the view shows, top to bottom, as deep as the middle: 540 pixels (none for a middle behind the camera)
	let tall = camera.depth(middle) * (camera.fov.to_radians() * 0.5).tan();
	let least = (24 - level.clamp(1, TOP)) as f32 / 3.0;
	tall <= 0.0 || size.length() * 540.0 >= tall * least
}

/// Where local lights stop lighting per pixel alone and where their voxels light alone, under PrioritizeLightingQuality true
/// from level 12 to 18; r-object's 580-600 from 19 (595 studs off, 19 and 20 draw what 21 does).
///
/// 12 to 14, and 15 to 17 under false, are read off a floor of posts round one PointLight, seen from 56, 32 and 12 studs beside
/// it (simulator recordings, Roblox Studio 0.751, two takes): the voxels' share of a lit point goes by its distance from the camera,
/// in a line that the three views' 128 half-stud steps follow within 0.002 (rms). Its ends come out at 1.84 and 18.04, 21.00 and 38.01, 51.00
/// and 69.01, 9.98 and 29.03, 40.00 and 59.01, whichever the view, and at 17 under false, where the light without voxels is read at the same points
/// from 44 studs nearer, at 89.98 and 110.01. The scene board's quality/local-light-q13 between its pictures at
/// 10 and 16 gives the same two as 13 here. (At 12 some of the posts within 14 studs of the camera take more of the voxels than the
/// line; the floor beside them doesn't. Not drawn.)
///
/// The others are read off the same floor from 110, 180, 280 and 415 studs, against 21 (all per pixel there) and 11 (all voxels) from the same
/// place: 100.01 and 118.99, 171.01 and 189.99, 269.02 and 288.96, 404.02 and 423.97, and under false 167.01 and 187.00 at 18 and 279.99 and
/// 300.01 at 19, 20 and 21 alike, each a line within 0.0012 (rms); 17 under false gives 90.01 and 109.99 again. An older recording
/// (`lightline`: 22 shadowed lights 20 studs apart along a rail) had its shadow end inside each: ~104, 175, 275 and 410 studs, 170 and 284 under false.
const LIGHT_REACH: [[f32; 2]; 7] = [[2.0, 18.0], [21.0, 38.0], [51.0, 69.0], [100.0, 119.0], [171.0, 190.0], [269.0, 289.0], [404.0, 424.0]];
/// Under false, from 15 to 18 and from 19 up
const LIGHT_REACH_UNPRIORITIZED: [[f32; 2]; 5] = [[10.0, 29.0], [40.0, 59.0], [90.0, 110.0], [167.0, 187.0], [280.0, 300.0]];

/// The high-quality shading's radius under PrioritizeLightingQuality true (`hqline`: Metal and Foil strips
/// 800 studs long): 55 studs at 7 to 756 at 17, past the strip from 18.
const SHADING_RADIUS: [f32; 11] = [55.0, 94.0, 142.0, 191.0, 246.0, 310.0, 382.0, 449.0, 547.0, 657.0, 756.0];
/// Under false, from 12: ~73, 126, 186 at 12-14, 15 not measured (between 14's and 16's), 367, 525, 755 at 16-18.
const SHADING_RADIUS_UNPRIORITIZED: [f32; 7] = [73.0, 126.0, 186.0, 276.0, 367.0, 525.0, 755.0];

/// The per-pixel lighting's radius around the focus by level, by the distance of a part's cluster's box (the box round
/// the parts whose middles share its 128 x 64 x 128-stud cell, as `back_light_radius`'s): halfway between the farthest
/// cluster lit per pixel and the nearest lit by vertex. P23c (the `kinds` station's plates, tops and the cylinder's
/// glare, Camera.Focus moved along the view and behind it; the clusters' boxes separate every case, the parts' own
/// misplace 2-34 of 75-340): 9.85 studs at 5 (9.7 / 10.0), 34 at 6 (32.6 / 35.2), 73 at 7 (71.9 / 73.9), 175 at 9
/// (173.6 / 176.6), 935 at 17 (933.3 / 936.4), 1,200 at 19, 20 and 21 (1,198.5 / 1,201.2); P23b's from the `shading`
/// station by the parts' boxes at the others (122 at 8, 257, 307, 382, 482, 581, 676 and 775 at 10-16, 1,075 at 18; 12
/// and 16 within P23c's 336 / 424 and 736 / 823). About 11.5 (level - 4)^1.7 through 18, levelling off by 19.
const LIT_RADIUS: [f32; 17] = [9.85, 34.0, 73.0, 122.0, 175.0, 257.0, 307.0, 382.0, 482.0, 581.0, 676.0, 775.0, 935.0, 1075.0, 1200.0, 1200.0, 1200.0];
/// Under PrioritizeLightingQuality false, from 7 (P23c, the same sweeps under false): 2.1 at 7 (2.0 / 2.2), 5.3 at 8
/// (4.6 / 6.1), 14.8 at 9 (14.4 / 15.1), 30 at 10 (28.9 / 31.4), 57 at 11 (56.5 / 57.1), 98 at 12 (96.8 / 100), 155 at
/// 13 (153.8 / 156.6), 240 at 14 (236.5 / 243.8), 350 at 15 (346.5 / 353), 490 at 16 (486.5 / 492.8), 680 at 17 (676.4 / 683.3), 910 at 18
/// (906.5 / 912.6), 1,200 at 19 and 21 (1,196.4 / 1,203.2; 20 taken as them); none below 7. Not two levels after true's,
/// as P23b took it from one floor 13 studs from the focus (by vertex at 6 and 7, per pixel at 12).
const LIT_RADIUS_UNPRIORITIZED: [f32; 15] = [2.1, 5.3, 14.8, 30.0, 57.0, 98.0, 155.0, 240.0, 350.0, 490.0, 680.0, 910.0, 1200.0, 1200.0, 1200.0];

/// The radius round the focus past which a part's cluster takes the sun on faces turned from it (the `chunk` station:
/// 4-stud white balls in 128 x 64 x 128-stud cells under the sun alone, Camera.Focus moved along a line out of a
/// cluster's box; between the last focus distance from the box with the balls' far sides black and the first with them
/// lit): none at 1-5 (lit with the focus in the box), 5 studs at 6 (4 / 6), 19.5 at 7 (19 / 20), 39 at 8 (38 / 40), 66.5
/// at 9 (66 / 67), 99 at 10 (98 / 100), 135 at 11 (134 / 136), 177 at 12 (176 / 178), 224 at 13 (223 / 225), 277 at 14
/// (276 / 278), 332 at 15 (331 / 333), 391.5 at 16 (390 / 393), 457 at 17 (456 / 458), 525.5 at 18 (524 / 527), 599.5 at
/// 19-21 (597 / 600 at 19 and 20, 599 / 602 at 21): from 9 to 17 the shadow maps' "gone by" ([`SUN_REACH`]) within 1.5
/// studs, though the maps reach from the camera by point and this from the focus by cluster. LightingStyle Soft the same
/// (38 / 40 at 8, 66 / 68 at 9, 276 / 278 at 14, 599 / 602 at 21).
const BACK_LIGHT_RADIUS: [f32; 16] = [5.0, 19.5, 39.0, 66.5, 99.0, 135.0, 177.0, 224.0, 277.0, 332.0, 391.5, 457.0, 525.5, 599.5, 599.5, 599.5];
/// Under PrioritizeLightingQuality false: none through 9 (7: lit with the focus in the box; 8 and 9 not measured), 3 at
/// 10 (0 / 6), 13 at 11 (12 / 14), 27 at 12 (26 / 28), 51 at 13 (48 / 54), 86 at 14 (84 / 88), 137 at 15 (136 / 138),
/// 207.5 at 16 (205 / 210), 308.5 at 17 (307 / 310), 437.5 at 18 (435 / 440), 599.5 at 21 (599 / 602; 19 and 20 taken
/// as 21): from 14 the maps' reach under false ([`SUN_REACH_UNPRIORITIZED`]) within 2 studs.
const BACK_LIGHT_RADIUS_UNPRIORITIZED: [f32; 12] = [3.0, 13.0, 27.0, 51.0, 86.0, 137.0, 207.5, 308.5, 437.5, 599.5, 599.5, 599.5];

fn back_light_radius(level: u32, prioritize: bool) -> f32 {
	match (prioritize, level) {
		(true, 0..=5) | (false, 0..=9) => 0.0,
		(true, _) => BACK_LIGHT_RADIUS[(level.min(TOP) - 6) as usize],
		(false, _) => BACK_LIGHT_RADIUS_UNPRIORITIZED[(level.min(TOP) - 10) as usize],
	}
}

fn lit_radius(level: u32, prioritize: bool) -> f32 {
	match (prioritize, level) {
		(true, 0..=4) | (false, 0..=6) => 0.0,
		(true, _) => LIT_RADIUS[(level.min(TOP) - 5) as usize],
		(false, _) => LIT_RADIUS_UNPRIORITIZED[(level.min(TOP) - 7) as usize],
	}
}

impl Quality {
	/// What `level` (1-21; 0 taken as 1, above 21 as 21) draws under a LightingStyle (`soft`) and
	/// PrioritizeLightingQuality (`prioritize`).
	pub fn new(level: u32, soft: bool, prioritize: bool) -> Self {
		let level = level.clamp(1, TOP);
		// LightingStyle Soft with PrioritizeLightingQuality false draws no sun shadow maps at any level (R30, the `coverage`
		// station in a client at 14, 17, 19, 20 and 21, two sessions at 14, 17 and 21: none of the rails' strips, the voxel
		// sun alone; Soft with it true draws them as Realistic, the same pictures to 0.01 of 255 at 14 and 17)
		let sun_shadows = if soft && !prioritize {
			None
		} else if prioritize {
			match level {
				0..=7 => None,
				8..=18 => {
					let (full, gone) = SUN_REACH[(level - 8) as usize];
					Some(SunReach { full, gone })
				}
				_ => Some(SunReach { full: SUN_REACH_TOP, gone: SUN_REACH_TOP }),
			}
		} else {
			match level {
				0..=13 => None,
				14..=18 => {
					let gone = SUN_REACH_UNPRIORITIZED[(level - 14) as usize];
					Some(SunReach { full: gone - 14.0, gone })
				}
				_ => Some(SunReach { full: SUN_REACH_TOP, gone: SUN_REACH_TOP }),
			}
		};
		let light_reach = match (soft, prioritize, level) {
			(true, ..) | (false, true, 0..=11) | (false, false, 0..=14) => [0.0; 2],
			(false, true, 12..=18) => LIGHT_REACH[(level - 12) as usize],
			(false, true, _) => [f32::INFINITY; 2],
			(false, false, 15..=18) => LIGHT_REACH_UNPRIORITIZED[(level - 15) as usize],
			(false, false, _) => LIGHT_REACH_UNPRIORITIZED[4],
		};
		let shading_radius = match (prioritize, level) {
			(true, 0..=6) | (false, 0..=11) => 0.0,
			(true, 7..=17) => SHADING_RADIUS[(level - 7) as usize],
			(false, 12..=18) => SHADING_RADIUS_UNPRIORITIZED[(level - 12) as usize],
			_ => f32::INFINITY,
		};
		Self {
			level,
			specular: level >= if prioritize { 5 } else { 7 },
			sun_shadows,
			light_reach,
			shading_radius,
			lit_radius: lit_radius(level, prioritize),
			// under Soft with PrioritizeLightingQuality false every face turned from the sun takes its back light, round the focus
			// too (R-DEFAULT-LIGHTING, a client at 21 in three sessions: the `chunk` balls' far sides 128-130 of 255 where
			// Realistic with false and Soft with true leave them at 1; `kinds`' shapes alike)
			back_light_radius: if soft && !prioritize { 0.0 } else { back_light_radius(level, prioritize) },
			glow: match level {
				0..=5 => 0,
				6..=11 => 1,
				_ => 2,
			},
			ambient_occlusion: level >= 20,
			msaa: match level {
				0..=16 => 1,
				17 => 2,
				_ => 4,
			},
			glass_refraction: level >= 16,
			water_mirror: match level {
				0..=15 => 0.0,
				16 => 200.0,
				17 => 250.0,
				_ => 350.0,
			},
			sun_rays_depth_of_field: level >= 16,
			particle_budget: if level < TOP { 1_806.0 + 624.0 * level as f32 } else { f32::INFINITY },
		}
	}

	/// Level 21 under Realistic and PrioritizeLightingQuality true. A view without a level draws level 21 under its
	/// scene's Lighting ([`Quality::for_environment`]), which is this one under those.
	pub fn top() -> Self {
		Self::new(TOP, false, true)
	}

	/// What every emitter makes of its Rate where the scene's together keep `alive` particles and the level has this `budget` for them:
	/// all of it up to the budget, and past it budget / alive, slow and fast emitters alike.
	pub fn particle_share(budget: f32, alive: f32) -> f32 {
		if alive > budget { budget / alive } else { 1.0 }
	}

	/// What a scene's Lighting (its LightingStyle and PrioritizeLightingQuality) draws at `level`.
	pub fn for_environment(level: u32, environment: &crate::scene::Environment) -> Self {
		Self::new(level, environment.lighting_style == crate::scene::environment::LIGHTING_STYLE_SOFT, environment.prioritize_lighting_quality)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn each_level_holds_its_switches() {
		let top = Quality::top();
		assert_eq!(top.sun_shadows, Some(SunReach { full: 587.5, gone: 587.5 }));
		assert_eq!((top.light_reach, top.shading_radius), ([f32::INFINITY; 2], f32::INFINITY));
		assert!(top.specular && top.ambient_occlusion && top.glass_refraction && top.sun_rays_depth_of_field);
		assert_eq!((top.glow, top.msaa, top.particle_budget), (2, 4, f32::INFINITY));
		// the shadow maps: none below 8, gone by 66 at 9 (full to 59), 587.5 from 19
		assert_eq!(Quality::new(7, false, true).sun_shadows, None);
		assert_eq!(Quality::new(9, false, true).sun_shadows, Some(SunReach { full: 59.0, gone: 66.0 }));
		for level in 9..=18 {
			let gone = Quality::new(level, false, true).sun_shadows.unwrap().gone;
			let fit = 2.5 * (level * level) as f32 - 15.5 * level as f32 + 3.0;
			assert!((gone - fit).abs() <= 6.0, "level {level}: {gone} against the fit's {fit}");
		}
		assert_eq!(Quality::new(19, false, true).sun_shadows.unwrap().gone, 587.5);
		assert_eq!(Quality::new(13, false, false).sun_shadows, None);
		assert_eq!(Quality::new(14, false, false).sun_shadows.unwrap().gone, 84.0);
		// none at any level under Soft with PrioritizeLightingQuality false; under Soft with it true as under Realistic
		for level in [8, 14, 17, 19, 21] {
			assert_eq!(Quality::new(level, true, false).sun_shadows, None, "level {level}");
			assert_eq!(Quality::new(level, true, true).sun_shadows, Quality::new(level, false, true).sun_shadows, "level {level}");
		}
		// specular from 5 (7 under false); local lights per pixel from 12 (15 under false; never under Soft), as recorded
		assert!(!Quality::new(4, false, true).specular && Quality::new(5, false, true).specular);
		assert!(!Quality::new(6, false, false).specular && Quality::new(7, false, false).specular);
		assert_eq!([11, 12, 13, 14].map(|level| Quality::new(level, false, true).light_reach), [[0.0, 0.0], [2.0, 18.0], [21.0, 38.0], [51.0, 69.0]]);
		assert_eq!([14, 15, 16, 17].map(|level| Quality::new(level, false, false).light_reach), [[0.0, 0.0], [10.0, 29.0], [40.0, 59.0], [90.0, 110.0]]);
		assert_eq!([15, 16, 17, 18].map(|level| Quality::new(level, false, true).light_reach), [[100.0, 119.0], [171.0, 190.0], [269.0, 289.0], [404.0, 424.0]]);
		assert_eq!([18, 19, 21].map(|level| Quality::new(level, false, false).light_reach), [[167.0, 187.0], [280.0, 300.0], [280.0, 300.0]]);
		assert_eq!(Quality::new(21, true, true).light_reach, [0.0; 2]);
		for (soft, prioritize) in [(false, true), (false, false)] {
			let reaches: Vec<[f32; 2]> = (1..=21).map(|level| Quality::new(level, soft, prioritize).light_reach).collect();
			assert!(reaches.windows(2).all(|pair| pair[0][0] <= pair[1][0] && pair[0][1] <= pair[1][1]), "a higher level reaches no less far: {reaches:?}");
		}
		assert_eq!(Quality::new(6, false, true).shading_radius, 0.0);
		assert_eq!(Quality::new(7, false, true).shading_radius, 55.0);
		assert_eq!(Quality::new(18, false, true).shading_radius, f32::INFINITY);
		assert_eq!(Quality::new(11, false, false).shading_radius, 0.0);
		assert_eq!(Quality::new(18, false, false).shading_radius, 755.0);
		assert_eq!([4, 5, 6, 14, 15, 17, 19, 21].map(|level| Quality::new(level, false, true).lit_radius), [0.0, 9.85, 34.0, 581.0, 676.0, 935.0, 1200.0, 1200.0]);
		assert_eq!([6, 7, 8, 12, 13].map(|level| Quality::new(level, false, false).lit_radius), [0.0, 2.1, 5.3, 98.0, 155.0]);
		for level in 1..=21 {
			for prioritize in [true, false] {
				let quality = Quality::new(level, false, prioritize);
				assert_eq!(quality.specular, quality.lit_radius > 0.0, "level {level}: specular where any part is lit per pixel");
			}
		}
		for (level, radius) in [(5, 9.85), (6, 34.0), (7, 73.0), (8, 122.0), (9, 175.0), (10, 257.0), (11, 307.0), (12, 382.0), (13, 482.0), (14, 581.0), (15, 676.0), (16, 775.0), (17, 935.0), (18, 1075.0)] {
			assert_eq!(Quality::new(level, false, true).lit_radius, radius);
		}
		assert_eq!([1, 5, 6, 7, 18, 19, 21].map(|level| Quality::new(level, false, true).back_light_radius), [0.0, 0.0, 5.0, 19.5, 525.5, 599.5, 599.5]);
		assert_eq!([9, 10, 13, 14, 21].map(|level| Quality::new(level, false, false).back_light_radius), [0.0, 3.0, 51.0, 86.0, 599.5]);
		for level in 1..=21 {
			assert_eq!(Quality::new(level, true, true).back_light_radius, Quality::new(level, false, true).back_light_radius);
			if (9..=17).contains(&level) {
				let gone = Quality::new(level, false, true).sun_shadows.unwrap().gone;
				let radius = Quality::new(level, false, true).back_light_radius;
				assert!((radius - gone).abs() <= 1.5, "level {level}: {radius} against the maps' {gone}");
			}
			if level > 1 {
				for prioritize in [true, false] {
					assert!(Quality::new(level, false, prioritize).back_light_radius >= Quality::new(level - 1, false, prioritize).back_light_radius);
				}
			}
			// under Soft with it false every part, at every level
			assert_eq!(Quality::new(level, true, false).back_light_radius, 0.0, "level {level}");
		}
		assert_eq!([5, 6, 11, 12].map(|level| Quality::new(level, false, true).glow), [0, 1, 1, 2]);
		assert!(!Quality::new(19, false, true).ambient_occlusion && Quality::new(20, false, true).ambient_occlusion);
		assert_eq!([16, 17, 18].map(|level| Quality::new(level, false, true).msaa), [1, 2, 4]);
		assert!(!Quality::new(15, false, true).glass_refraction && Quality::new(16, false, true).sun_rays_depth_of_field);
		// out of range: 0 as 1, above 21 as 21
		assert_eq!(Quality::new(0, false, true), Quality::new(1, false, true));
		assert_eq!(Quality::new(30, false, true), top);
	}

	/// What a Roblox 0.751 client made of every emitter's Rate at a graphics quality level, in two takes: white squares that stand still, counted
	/// from above against Rate x Lifetime or level 21's (studio-automation fl-review-ro-share). The thirteen emitters of 6,550 alive have Rates
	/// of 10 to 400 at Lifetimes of 0.5, 5 and 20 and all the same share, from 60 studs (levels 2, 3, 7, 8) and from 120 (1 and 5). Neither the
	/// Rate, nor how many emitters there are, nor how many particles are born counts: one emitter of 300 a second for 5 s, 52 of 5 for 5 s and
	/// four of 335 for 1.25 s are whole at level 1, one of 330 for 20 s is not. An `Emit` burst is whole beside all of them. An older client (0.747,
	/// fixtures/quality-levels.luau) showed 0.10, 0.24 and 0.48 of a Rate of 300 at levels 1, 5 and 10; this one makes all of such a Rate.
	#[test]
	fn a_level_makes_what_its_budget_of_particles_leaves_of_every_rate_as_recorded() {
		let recorded: [(u32, f32, [f32; 2]); 14] = [
			(1, 6550.0, [0.364, 0.377]),
			(2, 6550.0, [0.466, 0.460]),
			(3, 6550.0, [0.561, 0.547]),
			(5, 6550.0, [0.754, 0.745]),
			(7, 6550.0, [0.927, 0.945]),
			(8, 6550.0, [1.024, 1.038]),
			(1, 6600.0, [0.374, 0.367]),
			(5, 6600.0, [0.746, 0.737]),
			(1, 1500.0, [1.017, 0.999]),
			(5, 1500.0, [1.017, 1.000]),
			(1, 1300.0, [0.981, 0.999]),
			(5, 1300.0, [1.047, 1.026]),
			(1, 1675.0, [1.012, 0.991]),
			(5, 1675.0, [1.013, 0.996]),
		];
		for (level, alive, takes) in recorded {
			let share = Quality::particle_share(Quality::new(level, false, true).particle_budget, alive);
			let client = (takes[0] + takes[1]) / 2.0;
			assert!((share - client).abs() < 0.04, "level {level}, {alive} alive: {share}, the client {client}");
		}
		assert_eq!(Quality::particle_share(Quality::top().particle_budget, 100_000.0), 1.0);
	}
}
