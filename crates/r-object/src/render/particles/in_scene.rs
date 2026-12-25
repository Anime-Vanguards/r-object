//! What the crate `scene` has of `render::particles`, which itself is in `effects`

use glam::Vec3;

/// Unlit particles emit Color² · Brightness at this radiance, like beams. Gray squares and beams at LightInfluence 0.25 and 0.5 in a
/// Roblox 0.751 client (studio-automation particle-light and particle-day, 13,210 levels, two takes, in the default fog) are best at
/// 1.9368 to 1.9372 ± 0.0002 with each particle's light rounded to the nearest step and at 1.9373 to 1.9381 with it going up from 0.55 of
/// one: 96 % of the levels exactly either way, 93.6 % at 1.935.
pub const PARTICLE_RADIANCE: f32 = crate::render::scene_scale::WHITE_RADIANCE;

/// The longest a particle lives, whatever its emitter's Lifetime (seconds): a Roblox client draws a particle
/// of a longer Lifetime as one of 20 s, its sequences over life, its OneShot sheet and its end alike, though
/// the property keeps its value (fixtures/particle-probes.luau "life20" in a 0.747 client on its exact frame
/// clock: sheets of Lifetime 20.5, 21, 25, 30 and 1000 show Lifetime 20's frame at 3 s, 19.5 its own;
/// Transparency 0 -> 1 over a Lifetime of 1000 half faded at 10 s, as over 20; Lifetimes 30 and 1000 drawn at
/// 19.8 s and gone at 20.2; a Lifetime read back as the file or a script set it, 1000 or 30-40).
#[doc(hidden)]
pub const LONGEST_LIFE: f32 = 20.0;

/// Seconds within which a particle's age counts as reaching its Lifetime ([`expired`]): f32 frame times
/// land a few microseconds either side of a whole frame, and a client's 0.0667 s Lifetime ends at 4 frames
/// (66.667 ms), as if it counted in coarser steps (whole milliseconds would do).
const AGE_EDGE: f32 = 1e-4;

/// Seconds within which a frozen particle's spawning-clock age still counts as within its Lifetime
/// ([`expired`]).
const LIFE_EDGE: f32 = 1e-5;

/// Whether a particle of this `lifetime` is gone, at its `age` in particle time and by the spawning clock (`lived`).
#[doc(hidden)]
pub fn expired(age: f32, lived: f32, lifetime: f32) -> bool {
	lifetime <= 0.0 || age >= lifetime - AGE_EDGE || lived > lifetime + LIFE_EDGE
}

/// The directions of `Enum.NormalId` as Studio's emitters send particles along them: the look vector (Front) turned
/// to the face in single precision, so all but Front lean by what the turn's sine or cosine leaves of zero. Only a
/// VelocityPerpendicular particle going straight up or down shows it ([`perpendicular_up`]).
#[doc(hidden)]
pub const NORMALS: [Vec3; 6] = [
	Vec3::new(1.0, 0.0, QUARTER_COS),
	Vec3::new(0.0, 1.0, QUARTER_COS),
	Vec3::new(-2.0 * QUARTER_COS, 0.0, 1.0),
	Vec3::new(-1.0, 0.0, QUARTER_COS),
	Vec3::new(0.0, -1.0, QUARTER_COS),
	Vec3::NEG_Z,
];
/// The size of cos(π/2) in single precision; sin(π) is twice that.
const QUARTER_COS: f32 = 4.371_139e-8;

/// Which way is up in the image of a VelocityPerpendicular particle moving along `velocity` (unit length): the world's
/// up less its share along the motion, however little of it is left. One going straight up or down so turns by the
/// rounding in its emitter's rotation and face ([`NORMALS`]): 931 cards leaving up and down off attachments and parts
/// turned by quarters, in exact numbers and as CFrame.Angles gives them, some with a negative Speed, LockedToPart, Drag
/// or falling back (the image turns round with the motion), lie in Studio 0.751 as this puts them, to a degree
/// (recorded_upright_cards_tests). None, and nothing drawn, where the squares of the motion's lean are too small for a
/// normal number: Studio draws a lean of 1e-18 and none of 1e-19.
#[inline]
#[doc(hidden)]
pub fn perpendicular_up(velocity: Vec3) -> Option<Vec3> {
	let squared = |lean: f32| if (lean * lean).is_normal() { lean * lean } else { 0.0 };
	let lean = squared(velocity.x) + squared(velocity.z);
	(lean > 0.0).then(|| Vec3::new(-velocity.x * velocity.y, lean, -velocity.z * velocity.y).normalize())
}

/// The direction of a face (`Enum.NormalId`) in the emitter's space.
#[doc(hidden)]
pub fn emission_normal(face: u32) -> Vec3 {
	NORMALS[face.min(5) as usize]
}
