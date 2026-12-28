//! What the crate `scene` has of `render::particles`, which itself is in `effects`

use glam::{DAffine3, DMat3, DVec3, Vec3};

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
#[doc(hidden)]
pub const AGE_EDGE: f32 = 1e-4;

/// Seconds within which a frozen particle's spawning-clock age still counts as within its Lifetime
/// ([`expired`]).
#[doc(hidden)]
pub const LIFE_EDGE: f32 = 1e-5;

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

/// Studio's particle step under Drag (seconds): a frame at 60 a second.
#[doc(hidden)]
pub const DRAG_STEP: f32 = 1.0 / 60.0;

/// What became of the particles emitted in one frame since, where their emitter's Acceleration, Drag or LockedToPart changed on
/// their way: the place and velocity now of each, from those it left with. One particle's differ from another's of that frame only
/// by these two, so the pieces between the changes ([`Flight::under`], [`Flight::carried`]) fold into one for all of them
/// ([`Flight::then`]). What the Acceleration gave them stays apart from what they left with: Drag lets them glide on by the one
/// smoothly and by the other in steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
	/// The place now for the place it left from
	place: DAffine3,
	/// The way gone for the velocity it left with
	way: DMat3,
	/// What that one is now
	velocity: DAffine3,
	/// The way gone for a velocity an Acceleration gave it before: Drag slows it as the other
	glide: DMat3,
	/// The velocity it has from the Acceleration
	gained: DVec3,
	/// It was emitted LockedToPart: it took over no velocity from its part
	pub locked: bool,
}

impl Flight {
	/// No time has gone by.
	pub const NONE: Self = Self { place: DAffine3::IDENTITY, way: DMat3::ZERO, velocity: DAffine3::IDENTITY, glide: DMat3::ZERO, gained: DVec3::ZERO, locked: false };

	/// `seconds` of particle time under the same Acceleration (in the world) and Drag, with the wind it pulls towards: what
	/// `render::particles::EmitterSim::motion` works out.
	pub fn under(acceleration: Vec3, drag: f32, wind: Vec3, seconds: f64) -> Self {
		let acceleration = acceleration.as_dvec3();
		let k = f64::from(drag * std::f32::consts::LN_2);
		if k.is_nan() || k.abs() < 1e-5 {
			return Self {
				place: DAffine3::from_translation(acceleration * (0.5 * seconds * seconds)),
				way: DMat3::from_diagonal(DVec3::splat(seconds)),
				glide: DMat3::from_diagonal(DVec3::splat(seconds)),
				gained: acceleration * seconds,
				..Self::NONE
			};
		}
		let step = k * f64::from(DRAG_STEP);
		let (wind, terminal) = (wind.as_dvec3(), acceleration / k);
		let decay = (-k * seconds).exp();
		let smooth = (1.0 - decay) / k;
		let way = smooth * step / (1.0 - (-step).exp());
		Self {
			place: DAffine3::from_translation(wind * (seconds - way) + terminal * (seconds - smooth)),
			way: DMat3::from_diagonal(DVec3::splat(way)),
			velocity: DAffine3 { matrix3: DMat3::from_diagonal(DVec3::splat(decay)), translation: wind * (1.0 - decay) },
			glide: DMat3::from_diagonal(DVec3::splat(smooth)),
			gained: terminal * (1.0 - decay),
			locked: false,
		}
	}

	/// The same with their part gone by `moved` meanwhile, which takes them along.
	pub fn carried(self, moved: DAffine3) -> Self {
		let turned = moved.matrix3;
		Self {
			place: moved * self.place,
			way: turned * self.way,
			velocity: DAffine3 { matrix3: turned * self.velocity.matrix3, translation: turned * self.velocity.translation },
			glide: turned * self.glide,
			gained: turned * self.gained,
			..self
		}
	}

	/// This piece and then the `next`.
	pub fn then(self, next: &Self) -> Self {
		Self {
			place: DAffine3 { matrix3: next.place.matrix3 * self.place.matrix3, translation: next.place.transform_point3(self.place.translation) + next.way * self.velocity.translation + next.glide * self.gained },
			way: next.place.matrix3 * self.way + next.way * self.velocity.matrix3,
			velocity: next.velocity * self.velocity,
			glide: next.place.matrix3 * self.glide + next.glide * self.velocity.matrix3,
			gained: next.velocity.matrix3 * self.gained + next.gained,
			..self
		}
	}

	/// Where a particle that left `place` at `velocity` is, and its velocity.
	pub fn of(&self, place: Vec3, velocity: Vec3) -> (Vec3, Vec3) {
		let (place, velocity) = (place.as_dvec3(), velocity.as_dvec3());
		((self.place.transform_point3(place) + self.way * velocity).as_vec3(), (self.velocity.transform_point3(velocity) + self.gained).as_vec3())
	}
}
