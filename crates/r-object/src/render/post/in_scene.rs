use crate::scene::environment::PostEffect;

/// BlurEffect: the picture boxed down to a quarter of the view each way (whole texels, a leftover pixel dropped), blurred there by
/// a Gaussian and read back bilinearly. Its sigma is Size pixels in a view of 3840 x 2160 pixels and goes with the square root of the view's
/// area. The Gaussian has 6, 10 or 14 texels to either side, the fewest that hold two sigmas, and 14 where none does ([`BLUR_REACHES`]:
/// Size 56 in a view of 2880 x 1620 has a sigma of 10.5 and ends at 14). At a graphics quality level under
/// [`BLUR_OWN_REACH_FROM_LEVEL`] it ends no further out than [`BLUR_LOW_REACH_SIZE`]'s, so a large Size blurs less there. Colours are
/// blurred as the scene target has them (√x). Under Size 12 the blurred picture is mixed with the sharp one, as light, by a share of Size / 12, and under
/// Size 8 its width stands still.
///
/// Read off a straight edge between two greys turned by 4 degrees, at 21 Sizes from 2 to 56 in Studio 0.752.400.7521760 (blur-slant-*, 2026-12-22, a
/// view of 1063 x 1189), from the distances at which the picture passes each of its levels: such a kernel gives the edge's course within 0.001 of its
/// height from Size 16 up and 0.0024 at Size 12 (root mean square). The sigmas read there, in texels, are 1.16 at Size 12, 2.34 at 24, 3.12 at 32, 4.68 at 48 and 5.46 at 56 (the rule: 1.17, 2.34,
/// 3.12, 4.68, 5.47); the reach goes from 6 to 10 texels between Sizes 30 and 31 and from 10 to 14 between 51 and 52, where two sigmas pass 6 and 10.
/// The square root of the area is what fits that view and the one of 2880 x 1620 recorded before it (0.751.0.7511587, blur-sizes/*, 2026-12-20: 0.75 pixels
/// a Size, and nothing past 60 pixels up to Size 56, which is 14 texels and the level's own spread); neither the height nor the width alone does.
///
/// The graphics quality levels: six tiles before a wall in flat light in Studio 0.751.0.7511593 on a Mac (studio-public-api
/// effects-by-quality), at Sizes 12 to 56 in views of 1580 x 1186, 1608 x 1238, 2108 x 1186 and 2234 x 1238. Levels 6 to 11 draw one
/// picture and 12 to 17 another. From 12 the blur is the one above, except that every reach is a texel longer on that Mac, at a display
/// scale of 2, and steps up where two sigmas pass 6.6 to 6.9 and 11.0 to 11.3 texels: not followed, as the recording of 2880 x 1620 has
/// 14 texels at Size 56 and not 15. Under 12 the reach is the Size's own or that of Size 24, whichever is shorter: at Size 56 it is
/// the shortest in the first three views and the middle one in the last, where Size 20 keeps the shortest.
const BLUR_WHOLE_VIEW: f32 = 3840.0 * 2160.0;
/// The view's pixels a texel of the blurred level is wide.
const BLUR_LEVEL: u32 = 4;
const BLUR_REACHES: [f32; 3] = [6.0, 10.0, 14.0];
/// The first graphics quality level at which a blur's reach goes by its own Size however large, and the largest Size it goes by below (a new
/// BlurEffect's).
const BLUR_OWN_REACH_FROM_LEVEL: u32 = 12;
const BLUR_LOW_REACH_SIZE: f32 = 24.0;
const BLUR_NARROWEST_SIZE: f32 = 8.0;
const BLUR_WHOLE_SIZE: f32 = 12.0;
/// The largest Size recorded. What a larger one draws is not measured yet.
const BLUR_LARGEST_SIZE: f32 = 56.0;

/// The tallest view the near layer draws on no coarser a level than 2 pixels a texel: 540 has that one, 541 the one of 4, a view 300 wide
/// and 1163 tall as well.
pub const DOF_NEAR_SMALL_VIEW: u32 = 540;
/// The scene's SunRaysEffects as one: (Intensity, Spread), None without any.
pub fn sun_rays(effects: &[PostEffect]) -> Option<(f32, f32)> {
	let mut intensity = 0.0f32;
	let mut strongest = (0.0f32, 1.0f32);
	for effect in effects {
		if let PostEffect::SunRays { intensity: own, spread } = effect {
			intensity += own.max(0.0);
			if *own > strongest.0 {
				strongest = (*own, *spread);
			}
		}
	}
	// (a file can hold any float: a Spread that is no number counts as 0, where every pixel would come out as none)
	let spread = if strongest.1.is_nan() { 0.0 } else { strongest.1.clamp(0.0, 1.0) };
	(intensity > 0.0).then_some((intensity, spread))
}
/// What a BlurEffect does to a view ([`BLUR_WHOLE_VIEW`]): a Gaussian of `sigma` texels with `reach` texels to either side on a level of `level`
/// texels, mixed with the sharp image by `share`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blur {
	pub sigma: f32,
	pub reach: f32,
	pub share: f32,
	pub level: (u32, u32),
}

/// The scene's BlurEffect for a view of `width` x `height` pixels at graphics quality level `quality`, None without one. Of
/// several the one with the greatest Size takes priority (docs, classes/BlurEffect).
pub fn blur(effects: &[PostEffect], (width, height): (u32, u32), quality: u32) -> Option<Blur> {
	let size = effects.iter().filter_map(|effect| if let PostEffect::Blur { size } = effect { Some(*size) } else { None }).reduce(f32::max)?;
	let size = size.clamp(0.0, BLUR_LARGEST_SIZE);
	(size > 0.0).then(|| {
		let sigma = |size: f32| size.max(BLUR_NARROWEST_SIZE) * (width as f32 * height as f32 / BLUR_WHOLE_VIEW).sqrt() / BLUR_LEVEL as f32;
		let held = 2.0 * sigma(if quality < BLUR_OWN_REACH_FROM_LEVEL { size.min(BLUR_LOW_REACH_SIZE) } else { size });
		Blur {
			sigma: sigma(size),
			reach: BLUR_REACHES.into_iter().find(|reach| *reach >= held).unwrap_or(BLUR_REACHES[2]),
			share: (size / BLUR_WHOLE_SIZE).min(1.0),
			level: ((width / BLUR_LEVEL).max(1), (height / BLUR_LEVEL).max(1)),
		}
	})
}
/// The scene's DepthOfFieldEffect (the first one). A scene can hold any float: a NaN counts as 0, and a band past
/// [`DOF_FOCUS_MAX`] ends there, so that the shaders only ever get numbers they can add.
pub fn depth_of_field(effects: &[PostEffect]) -> Option<[f32; 4]> {
	effects.iter().find_map(|effect| match effect {
		PostEffect::DepthOfField { far_intensity, focus_distance, in_focus_radius, near_intensity } => {
			let within = |value: f32, low: f32, high: f32| if value.is_nan() { 0.0 } else { value.clamp(low, high) };
			Some([within(*focus_distance, -DOF_FOCUS_MAX, DOF_FOCUS_MAX), within(*in_focus_radius, 0.0, DOF_FOCUS_MAX), within(*far_intensity, 0.0, 1.0), within(*near_intensity, 0.0, 1.0)])
		}
		_ => None,
	})
}

/// The farthest a [`depth_of_field`]'s band is told apart, studs: past all that is drawn.
const DOF_FOCUS_MAX: f32 = 1e8;
