// parity-page: doc-tests area=vfx
//! Particle emitters whose particles are new in every picture, against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers
//! made with our own automation tool (studio-automation): one test per recorded case, by what many pictures have in common
//! (recorded_cells.rs says how). The boxes were fixed before the first recording. Written by a script: change r-object, not a number.

use super::particle_docs_tests::particle_audit;
use super::recorded_cells::{Drawn, draws};
use super::recorded_scenes::{Picture, Shot, Verdict};

const fn particles_shot(draw: u64) -> Shot {
	Shot::installed("audit-particles", [0.0, 44.386, 52.898], [0.0, 0.0, 0.0], 50.0).with_playback(|| particle_audit(false)).with_draw(draw)
}

static PARTICLES: Drawn = Drawn::new(draws!(particles_shot), &["ParticleEmitterShape.Box, ShapeStyle Volume", "ParticleEmitterShape.Box, ShapeStyle Surface", "ParticleEmitterShape.Sphere, ShapeStyle Volume", "ParticleEmitterShape.Sphere, ShapeStyle Surface", "ParticleEmitterShape.Cylinder, ShapeStyle Volume", "ParticleEmitterShape.Cylinder, ShapeStyle Surface", "ParticleEmitterShape.Disc, ShapeStyle Volume", "ParticleEmitterShape.Disc, ShapeStyle Surface", "ParticleEmitter.Squash 1", "ParticleEmitter.Brightness 5"]);

/// Decides "ParticleEmitterShape.Box, ShapeStyle Volume". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_box_shapestyle_volume() {
	PARTICLES.shows_cell("ParticleEmitterShape.Box, ShapeStyle Volume");
}

/// Decides "ParticleEmitterShape.Box, ShapeStyle Surface". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 2 of 3 differ: its largest z is 1.3 times what chance allows (band 6 1.63, Roblox 0.86, grain at 4 6.27, Roblox 5.91, grain at 2 4.54, Roblox 4.30); its mean z of what the numbers don't share is 1.1 times what chance allows (band 6 1.63, Roblox 0.86, grain at 4 6.27, Roblox 5.91, grain at 2 4.54, Roblox 4.30)"]
fn particleemittershape_box_shapestyle_surface() {
	PARTICLES.shows_cell("ParticleEmitterShape.Box, ShapeStyle Surface");
}

/// Decides "ParticleEmitterShape.Sphere, ShapeStyle Volume". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_sphere_shapestyle_volume() {
	PARTICLES.shows_cell("ParticleEmitterShape.Sphere, ShapeStyle Volume");
}

/// Decides "ParticleEmitterShape.Sphere, ShapeStyle Surface". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_sphere_shapestyle_surface() {
	PARTICLES.shows_cell("ParticleEmitterShape.Sphere, ShapeStyle Surface");
}

/// Decides "ParticleEmitterShape.Cylinder, ShapeStyle Volume". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_cylinder_shapestyle_volume() {
	PARTICLES.shows_cell("ParticleEmitterShape.Cylinder, ShapeStyle Volume");
}

/// Decides "ParticleEmitterShape.Cylinder, ShapeStyle Surface". The averages of r-object's 16 pictures of it against those
/// of Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_cylinder_shapestyle_surface() {
	PARTICLES.shows_cell("ParticleEmitterShape.Cylinder, ShapeStyle Surface");
}

/// Decides "ParticleEmitterShape.Disc, ShapeStyle Volume". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn particleemittershape_disc_shapestyle_volume() {
	PARTICLES.shows_cell("ParticleEmitterShape.Disc, ShapeStyle Volume");
}

/// Decides "ParticleEmitterShape.Disc, ShapeStyle Surface". The averages of r-object's 16 pictures of it against those of
/// Roblox's, over a box of 160 x 144 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 3 differ: its largest z is 1.1 times what chance allows (band 6 2.49, Roblox 1.41, band 4 26.16, Roblox 27.86, grain at 2 4.73, Roblox 4.55)"]
fn particleemittershape_disc_shapestyle_surface() {
	PARTICLES.shows_cell("ParticleEmitterShape.Disc, ShapeStyle Surface");
}

/// Decides "ParticleEmitter.Squash 1". The averages of r-object's 16 pictures of it against those of Roblox's, over a box of
/// 160 x 180 pixels round it (recorded_cells.rs). Recordings: automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e
/// (12 pictures) and automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky
/// from an install.
#[test]
fn particleemitter_squash_1() {
	PARTICLES.shows_cell("ParticleEmitter.Squash 1");
}

/// Decides "ParticleEmitter.Brightness 5". The averages of r-object's 16 pictures of it against those of Roblox's, over a
/// box of 224 x 216 pixels round it (recorded_cells.rs). Recordings:
/// automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
#[ignore = "known failing: 1 of 3 differ: its largest z is 1.2 times what chance allows (grain at 1 pixel 1.73, Roblox 1.93, grain at 2 3.39, Roblox 3.50, grain at 4 6.72, Roblox 6.86)"]
fn particleemitter_brightness_5() {
	PARTICLES.shows_cell("ParticleEmitter.Brightness 5");
}

// The sentence below was written by hand.

/// How much more a picture changes from one pixel to the next across than up, over a box of 160 x 180 pixels: 1 for round shapes, more
/// for upright streaks.
fn leaning(picture: &Picture, [x, y]: [usize; 2]) -> f64 {
	let bright: Vec<Vec<f64>> = (y - 90..y + 90).map(|row| (x - 80..x + 80).map(|column| picture.at(column, row)[..3].iter().map(|&level| level as f64).sum::<f64>() / 3.0).collect()).collect();
	let across: f64 = bright.iter().flat_map(|row| row.windows(2)).map(|pair| (pair[1] - pair[0]).abs()).sum();
	let up: f64 = bright.windows(2).flat_map(|rows| rows[0].iter().zip(&rows[1])).map(|(above, below)| (below - above).abs()).sum();
	(across / (180.0 * 159.0)) / (up / (179.0 * 160.0))
}

/// Particle emitters guide: "Stretching a particle makes its texture much less recognizable, so even the default sparkle texture can pass
/// as a falling raindrop." Three emitters of the scene with the default sparkle texture, one of Squash 1, two of 0: over Roblox's 24
/// pictures the stretched sparkles change 2.531 times as much from pixel to pixel across as up (0.272 from picture to picture), upright
/// streaks, and the others 1.051 and 1.032 times (0.046 and 0.048), round. The average over r-object's 16 may lie 4.35 times as far from
/// that as chance alone puts it (recorded_cells.rs's limit for the largest z, with nothing added for what sessions differ by).
/// Recordings: automation/3d-draw/audit-particles/2026-12-24-064509-e64b6e (12 pictures) and
/// automation/3d-draw/audit-particles/2026-12-24-080611-83c32e (12 pictures). Needs Roblox's default sky from an install.
#[test]
fn stretched_sparkles_pass_as_raindrops() {
	const RECORDED: [(&str, [usize; 2], f64, f64); 3] = [("Squash 1", [1440, 835], 2.531, 0.272), ("LightInfluence 0", [1714, 835], 1.051, 0.046), ("LightInfluence 1", [1989, 835], 1.032, 0.048)];
	PARTICLES.judged(|pictures| {
		let mut verdict = Verdict { worst: 0.0, misses: Vec::new(), of: RECORDED.len() };
		for (name, centre, average, deviation) in RECORDED {
			let ours = pictures.iter().map(|picture| leaning(picture, centre)).sum::<f64>() / pictures.len() as f64;
			let off = (ours - average).abs();
			verdict.worst = verdict.worst.max(off as f32);
			if off > 4.35 * deviation * (1.0 / pictures.len() as f64 + 1.0 / 24.0).sqrt() {
				verdict.misses.push(format!("{name}: {ours:.3} times as much across as up, Roblox {average:.3}"));
			}
		}
		verdict
	});
}
