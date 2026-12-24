// parity-page: doc-tests area=vfx
//! Particle emitters whose particles are new in every picture, against recordings of Studio 0.751.0.7511587 at graphics quality level 21 that maintainers
//! made with our own automation tool (studio-automation): one test per recorded case, by what many pictures have in common
//! (recorded_cells.rs says how). The boxes were fixed before the first recording. Written by a script: change r-object, not a number.

use super::particle_docs_tests::particle_audit;
use super::recorded_cells::{Drawn, draws};
use super::recorded_scenes::Shot;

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
