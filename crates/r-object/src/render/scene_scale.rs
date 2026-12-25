//! What a Roblox client's scene target holds and what white shines with, apart from everything else: the material rules, which build alone
//! (tests/materials), and the scene's particles take them from here too.

/// The most light a Roblox client's scene target holds per channel, in tone-curve input units after the exposure. White at Brightness 1
/// is a quarter of it ([`WHITE_RADIANCE`]) and the target counts √light in steps up to its root (render::SCENE_STEP). The shaders have the
/// three once, in common.wgsl, and scene_scale_tests.rs holds the two places together. Recorded apart from each other (studio-automation):
/// what a bloom counts in is 1.9375 (bloom.rs), white fog lies at half of the steps, 511.5 (tone_tests.rs), and by calculation 92 of 96
/// recorded levels of lit gray particles and 89 of 92 of unlit GUIs come out exactly; with a root of 2.784, 91 and 89, of 2.7821, 87 and 85.
pub const SCENE_CAP: f32 = 7.75;

/// What white shines with at Brightness 1: a skybox's texel, FogColor, a particle, beam, trail and GUI without light, a ForceField, a
/// MaterialVariant's emission. Half of what the scene target holds in √light.
pub const WHITE_RADIANCE: f32 = SCENE_CAP / 4.0;
