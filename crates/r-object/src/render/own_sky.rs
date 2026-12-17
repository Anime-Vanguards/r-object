//! The default sky, made here and never read from a Roblox install: the six images a Sky's sides default to, its sun's and its
//! moon's. The documentation names the files (reference/engine/classes/Sky: SkyboxBk "Defaults to
//! rbxasset://textures/sky/sky512_bk.tex", SunTextureId "Defaults to rbxasset://sky/sun.jpg" and so on) and says nothing of what
//! they show, so that is r-object's own choice: a clear day's sky, blue overhead and pale at the horizon over a gray ground, a
//! white sun in its glow and a gray moon. The same on every machine.

use glam::Vec3;
use r_object_image::Image;

use super::environment;

/// The sides in the order of a [`crate::scene::environment::Sky`]'s `skybox`, each by its name in its file's (`sky512_<name>.tex`).
const SIDES: [&str; 6] = ["bk", "dn", "ft", "lf", "rt", "up"];

/// The sky's radiance straight up, at the horizon and straight down: the gradient r-object has always drawn where it had no sky
/// image ([`environment::gradient`]).
pub(super) const ZENITH: Vec3 = Vec3::new(0.22, 0.42, 0.85);
pub(super) const HORIZON: Vec3 = Vec3::new(0.62, 0.74, 0.92);
pub(super) const GROUND: Vec3 = Vec3::new(0.35, 0.33, 0.3);

/// Texels a side of a side's image: the gradient has no detail finer than them.
const SIDE: u32 = 256;
/// Texels a side of the sun's and the moon's images.
const BODY: u32 = 128;

/// The sun or the moon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Body {
	Sun,
	Moon,
}

/// The path of an `rbxasset://` name, in small letters.
fn path(uri: &str) -> Option<String> {
	match r_object_assets::ContentId::parse(uri.trim()).ok()? {
		r_object_assets::ContentId::StudioAsset(path) => Some(path.to_ascii_lowercase()),
		_ => None,
	}
}

/// The image of the side of the default sky that `uri` names, when it names one.
pub(super) fn side(uri: &str) -> Option<Image> {
	let path = path(uri)?;
	let name = path.strip_prefix("textures/sky/sky512_")?.strip_suffix(".tex")?;
	SIDES.iter().position(|side| *side == name).map(side_image)
}

/// Which of the default sky's bodies `uri` names, when it names one.
pub(super) fn body(uri: &str) -> Option<Body> {
	match path(uri)?.as_str() {
		"sky/sun.jpg" => Some(Body::Sun),
		"sky/moon.jpg" => Some(Body::Moon),
		_ => None,
	}
}

/// A side's image (`side` an index of [`SIDES`]), its top row the highest: every texel the gradient at the height of the way
/// to it from the middle of a cube two across.
pub(super) fn side_image(side: usize) -> Image {
	let mut texels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
	for row in 0..SIDE {
		for column in 0..SIDE {
			let across = (column as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
			let down = (row as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
			let far = (1.0 + across * across + down * down).sqrt();
			let height = match SIDES[side] {
				"up" => 1.0 / far,
				"dn" => -1.0 / far,
				_ => -down / far,
			};
			// a texel c is drawn as the radiance SKY_RADIANCE c²
			let shown = environment::gradient(height, ZENITH, HORIZON, GROUND) / super::SKY_RADIANCE;
			texels.extend([shown.x, shown.y, shown.z].map(|channel| (channel.sqrt() * 255.0).round() as u8));
			texels.push(255);
		}
	}
	Image::from_rgba8(SIDE, SIDE, texels)
}

/// A body's image. The sky pass adds it to the sky as light (sky.wgsl `body`), so it is black where the body shows nothing.
/// The sun: white a quarter of the way out from the middle, its glow falling to nothing at the image's edge. The moon: a gray disc
/// four fifths of the way out, darker towards its rim.
pub(super) fn body_image(body: Body) -> Image {
	let mut texels = Vec::with_capacity((BODY * BODY * 4) as usize);
	for row in 0..BODY {
		for column in 0..BODY {
			let across = (column as f32 + 0.5) / BODY as f32 * 2.0 - 1.0;
			let down = (row as f32 + 0.5) / BODY as f32 * 2.0 - 1.0;
			let out = (across * across + down * down).sqrt();
			// 1 inside a disc of `radius`, 0 a texel and a half outside it
			let disc = |radius: f32| ((radius - out) * BODY as f32 / 3.0 + 1.0).clamp(0.0, 1.0);
			let color = match body {
				Body::Sun => {
					let glow = ((1.0 - out) / 0.75).clamp(0.0, 1.0);
					Vec3::new(1.0, 0.96, 0.84) * disc(0.25).max(0.5 * glow * glow)
				}
				Body::Moon => Vec3::new(0.82, 0.84, 0.88) * disc(0.8) * (1.0 - 0.3 * (out / 0.8).min(1.0).powi(2)),
			};
			texels.extend(color.to_array().map(|channel| (channel * 255.0).round() as u8));
			texels.push(255);
		}
	}
	Image::from_rgba8(BODY, BODY, texels)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn texel(image: &Image, column: u32, row: u32) -> [u8; 3] {
		let at = ((row * image.width + column) * 4) as usize;
		[image.levels[0][at], image.levels[0][at + 1], image.levels[0][at + 2]]
	}

	#[test]
	fn the_default_sky_s_names_are_r_object_s_own_images() {
		for (index, name) in SIDES.into_iter().enumerate() {
			let image = side(&format!("rbxasset://textures/sky/sky512_{name}.tex")).unwrap_or_else(|| panic!("{name}"));
			assert_eq!(image.levels[0], side_image(index).levels[0], "{name}");
		}
		assert_eq!(side("RBXASSET://Textures\\Sky\\SKY512_UP.tex").map(|image| image.levels), Some(side_image(5).levels), "however it is spelt");
		assert_eq!((body("rbxasset://sky/sun.jpg"), body(" rbxasset://sky/moon.jpg ")), (Some(Body::Sun), Some(Body::Moon)));
		for other in ["rbxasset://textures/sky/sky512_xx.tex", "rbxasset://textures/sky/other.tex", "rbxassetid://7", "sky512_bk.tex", ""] {
			assert!(side(other).is_none() && body(other).is_none(), "{other:?}");
		}
		assert!(side("rbxasset://sky/sun.jpg").is_none() && body("rbxasset://textures/sky/sky512_bk.tex").is_none());
	}

	/// Blue overhead, paler down to the horizon, gray under it, and the sides meet: a side's top row is what the top's edge
	/// shows, its bottom row the bottom's.
	#[test]
	fn the_sky_is_blue_above_a_pale_horizon_and_gray_below() {
		let [back, down, front, left, right, up] = [0, 1, 2, 3, 4, 5].map(side_image);
		let (zenith, ground) = (texel(&up, SIDE / 2, SIDE / 2), texel(&down, SIDE / 2, SIDE / 2));
		assert_eq!(zenith, [86, 119, 169], "straight up");
		assert_eq!(ground, [108, 105, 100], "straight down");
		for side in [&back, &front, &left, &right] {
			assert_eq!(side.levels[0], back.levels[0], "the four sides show the same");
			let (high, above, below, low) = (texel(side, SIDE / 2, 0), texel(side, SIDE / 2, SIDE / 2 - 1), texel(side, SIDE / 2, SIDE / 2), texel(side, SIDE / 2, SIDE - 1));
			assert!(high[2] > high[0] + 50 && above[2] > above[0] && above[0] > high[0] + 30, "bluer the higher: {high:?}, {above:?}");
			assert!(low[2].abs_diff(low[0]) <= 2 && below[2] > below[0] + 20, "gray at the bottom, still pale just under the horizon: {below:?}, {low:?}");
			let close = |a: [u8; 3], b: [u8; 3]| (0..3).all(|channel| a[channel].abs_diff(b[channel]) <= 1);
			assert!(close(high, texel(&up, SIDE / 2, 0)) && close(low, texel(&down, SIDE / 2, 0)), "{high:?} {:?}, {low:?} {:?}", texel(&up, SIDE / 2, 0), texel(&down, SIDE / 2, 0));
		}
	}

	#[test]
	fn the_sun_glows_out_to_its_edge_and_the_moon_is_a_disc() {
		let (sun, moon) = (body_image(Body::Sun), body_image(Body::Moon));
		let middle = BODY / 2;
		assert_eq!(texel(&sun, middle, middle), [255, 245, 214]);
		let glow = [20, 30, 40, 50, 60].map(|out| texel(&sun, middle + out, middle)[0]);
		assert!(glow.windows(2).all(|pair| pair[1] < pair[0]) && glow[0] < 130 && glow[4] > 0, "fainter the farther out: {glow:?}");
		assert_eq!((texel(&sun, 0, middle), texel(&sun, 0, 0)), ([0; 3], [0; 3]), "nothing at the edge");
		assert_eq!(texel(&moon, middle, middle), [209, 214, 224]);
		let rim = texel(&moon, middle + 48, middle);
		assert!((131..170).contains(&rim[0]), "darker towards its rim: {rim:?}");
		assert_eq!((texel(&moon, middle + 55, middle), texel(&moon, 0, 0)), ([0; 3], [0; 3]), "nothing past it");
	}
}
