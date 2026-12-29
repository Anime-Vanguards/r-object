//! What a Roblox client's scene target holds and what white shines with, apart from everything else: the material rules, which build alone
//! (tests/materials), and the scene's particles take them from here too.

/// The most light a Roblox client's scene target holds per channel, in tone-curve input units after the exposure. White at Brightness 1
/// is a quarter of it ([`WHITE_RADIANCE`]) and the target counts √light in steps up to its root (render::SCENE_STEP). The shaders have the
/// three once, in common.wgsl, and scene_scale_tests.rs holds the two places together. Recorded apart from each other (studio-automation):
/// what a bloom counts in is 1.9375 or a little more (bloom.rs) and white fog lies at half of the steps, 511.5 (tone_tests.rs).
///
/// The last digits come from 10,608 recorded levels of gray particles and beams (plight-scenes.luau: LightInfluence 0.25 to 1, EV -2 to +2),
/// worked out with the light of each place left open and with the card's own rounding of a finished colour, which goes up from about .53 of a
/// level and not from a half, in a client as here: 7.759 gives 93.2 % of them exactly, 7.75 89.0 %, 7.768 90.6 %. Rounded at a half 7.75 would
/// give 92.5 %, but of the quick board's 295 scenes nearest to their limit 221 match with such a rounding and 230 with the card's.
pub const SCENE_CAP: f32 = 7.759;

/// What white shines with at Brightness 1: a skybox's texel, FogColor, a particle, beam, trail and GUI without light, a ForceField, a
/// MaterialVariant's emission. Half of what the scene target holds in √light.
pub const WHITE_RADIANCE: f32 = SCENE_CAP / 4.0;
