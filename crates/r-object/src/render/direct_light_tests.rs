//! The direct light: the sun on plates of known roughness, metalness and normal, read as radiance and held against the
//! microfacet model mesh.wgsl's `direct_light` is (GGX, Smith's masking in Schlick's form, Schlick's Fresnel), worked out
//! here on its own. Scenes that need no Roblox content.

use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, Vector3};

/// How far the camera stands from the plates, in studs.
const DISTANCE: f32 = 20.0;

/// The roughness map the Glass of these tests and of glass_tests has, of 255: Roblox's own is not there offline, and a missing map reads as 1.
const GLASS_ROUGHNESS: u8 = 13;
/// The brightest a surface is drawn, once exposed (common.wgsl's EXPOSED_CAP).
const EXPOSED_CAP: f32 = 7.84;

/// Puts an even roughness map of GLASS_ROUGHNESS in the place of Glass's own, in the asset cache under `state` (r_object_assets' layout: FNV-1a
/// 128 of the URI), before the Assets that read it are made.
pub(super) fn serve_glass_roughness(state: &std::path::Path) {
	let id = materials::built_in_textures(1568, true).and_then(|glass| glass.maps[3]).expect("Glass has a roughness map");
	let hash = format!("rbxassetid://{id}").bytes().fold(0x6c62272e07bb014262b821756295c58du128, |hash, byte| (hash ^ byte as u128).wrapping_mul(0x0000000001000000000000000000013b));
	let hex = format!("{hash:032x}");
	let folder = state.join("assets").join(&hex[..2]);
	std::fs::create_dir_all(&folder).unwrap();
	crate::output::write_png(&folder.join(format!("{hex}.bin")), 8, 8, &[GLASS_ROUGHNESS, GLASS_ROUGHNESS, GLASS_ROUGHNESS, 255].repeat(64), false).unwrap();
}

struct Kit {
	renderer: Renderer,
	state: std::path::PathBuf,
	quad: String,
	black: String,
}

/// A plate's look.
#[derive(Clone, Copy)]
struct Plate {
	/// the maps' levels; `None` for a part of `material`
	maps: Option<(u8, u8, u8)>,
	material: u32,
	color: u8,
	/// a black Decal over a part
	decal: bool,
	/// in a place with the 2022 materials
	use_2022: bool,
	/// a normal map of one direction, its x and y
	normal: Option<(u8, u8)>,
}

/// Where a plate stands: the camera this many degrees from the sun, the plate's normal `turn` degrees from the half
/// vector, about it by `about`.
#[derive(Clone, Copy, Debug)]
struct Place {
	view: f32,
	turn: f32,
	about: f32,
}

fn maps(color: u8, metalness: u8, roughness: u8) -> Plate {
	Plate { maps: Some((color, metalness, roughness)), material: 272, color: 255, decal: false, use_2022: true, normal: None }
}

fn part(material: u32, color: u8) -> Plate {
	Plate { maps: None, material, color, decal: false, use_2022: true, normal: None }
}

fn sun() -> Vec3 {
	environment::sun_direction(14.5, 0.0)
}

/// The directions to the camera, and of the plate's x, y and normal.
fn frame(place: Place) -> (Vec3, [Vec3; 3]) {
	let side = sun().cross(Vec3::Y).normalize();
	let (sin, cos) = place.view.to_radians().sin_cos();
	let view = (sun() * cos + side * sin).normalize();
	let half = (view + sun()).normalize();
	let across = half.cross(Vec3::new(0.3, 1.0, 0.2)).normalize();
	let axis = glam::Quat::from_axis_angle(half, place.about.to_radians()) * across;
	let normal = (glam::Quat::from_axis_angle(axis, place.turn.to_radians()) * half).normalize();
	let x = Vec3::Y.cross(normal).normalize();
	(view, [x, normal.cross(x), normal])
}

/// The model: what a plate reflects of the sun at Brightness 1, EnvironmentSpecularScale `scale`.
fn law(plate: Plate, place: Place, scale: f32) -> f32 {
	let (view, [x, y, normal]) = frame(place);
	let fade = 1.0 - DISTANCE / materials::SPECULAR_FADE[0];
	let (albedo, metalness, roughness) = match plate.maps {
		Some((color, metalness, roughness)) => (materials::TEXTURE_ALBEDO * color as f32 / 255.0, metalness as f32 / 255.0, roughness as f32 / 255.0),
		None if plate.decal => (0.0, 0.0, materials::decal_shine(plate.material, plate.use_2022).0),
		None if plate.material == 1568 => ((plate.color as f32 / 255.0).powi(2), 0.0, ((GLASS_ROUGHNESS as f32 / 255.0).powi(2) + materials::GLASS_SUN_WIDEN).sqrt()),
		// (a part with no textures: the sun's lobe widened at EnvironmentSpecularScale 0, not at 1, mesh.wgsl)
		None => ((plate.color as f32 / 255.0).powi(2), 0.0, (0.4f32 * 0.4 + materials::SUN_WIDEN * (1.0 - scale.clamp(0.0, 1.0))).sqrt()),
	};
	// (the maps are black or white alone: their decode does not matter)
	let slope = match (plate.maps, plate.normal) {
		(Some(_), Some((nx, ny))) => Vec2::new(nx as f32, ny as f32) / 127.0 - 1.0,
		_ => Vec2::ZERO,
	};
	let up = if plate.normal.is_some() { (1.0 - slope.length_squared()).sqrt() } else { 1.0 };
	let n = (x * slope.x + y * slope.y + normal * up).normalize();
	let half = (view + sun()).normalize();
	let (nl, nv, nh, vh) = (n.dot(sun()).max(0.0), n.dot(view), n.dot(half), view.dot(half));
	let m = metalness * scale * fade;
	let dielectric = if plate.decal { materials::decal_shine(plate.material, plate.use_2022).1 } else { 0.04 };
	let f0 = dielectric * (1.0 - m) + albedo * m;
	// (a part with no textures: the highlight's Fresnel term has a rise of its own, what the diffuse light loses does not)
	let whole = (1.0 - vh).powi(5);
	let rise = match plate.maps {
		// (Glass draws from textures: the whole rise)
		None if !plate.decal && plate.material != 1568 => {
			let (low, full) = (materials::SUN_RISE_SHARE * (1.0 - vh).powf(materials::SUN_RISE_POWER), whole / (1.0 + materials::SUN_RISE_BEND * whole));
			low + (full - low) * scale.clamp(0.0, 1.0)
		}
		_ => whole,
	};
	let (f, taken) = (f0 + (1.0 - f0) * rise, f0 + (1.0 - f0) * whole);
	// per π of the sun's radiance, as the diffuse term is
	let lobe_at = |roughness: f32| {
		let r = roughness.max(0.089);
		let (alpha, k) = (r * r, (r + 1.0).powi(2) / 8.0);
		let d = alpha * alpha / (nh * nh * (alpha * alpha - 1.0) + 1.0).powi(2);
		d * 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k))
	};
	// (a part with no textures: its peak as low as the lobe's at √(r² + SUN_PEAK_WIDEN · scale), its tails its own plus
	// SUN_PEAK_TAIL of what the wider lobe has beyond them)
	let lobe = match plate.maps {
		None if !plate.decal && plate.material != 1568 => {
			let (own, wide) = (lobe_at(roughness), lobe_at((roughness * roughness + materials::SUN_PEAK_WIDEN * scale.clamp(0.0, 1.0)).min(1.0).sqrt()));
			own.min(wide) + materials::SUN_PEAK_TAIL * (wide - own).max(0.0)
		}
		_ => lobe_at(roughness),
	};
	nl * (albedo * (1.0 - m) * (1.0 - scale * fade * taken) + lobe * f)
}

impl Kit {
	fn new(name: &str) -> Self {
		let state = std::env::temp_dir().join(format!("r-object-direct-light-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		serve_glass_roughness(&state);
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(&state) });
		let mut kit = Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state, quad: String::new(), black: String::new() };
		// a quad a stud wide facing +Z, u along +X and the image's up along +Y, its tangents the file's own
		let mut bytes = b"version 2.00\n".to_vec();
		bytes.extend_from_slice(&12u16.to_le_bytes());
		bytes.extend_from_slice(&[40, 12]);
		bytes.extend_from_slice(&4u32.to_le_bytes());
		bytes.extend_from_slice(&2u32.to_le_bytes());
		for (x, y) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
			for value in [x, y, 0.0, 0.0, 0.0, 1.0, x + 0.5, 0.5 - y] {
				bytes.extend_from_slice(&value.to_le_bytes());
			}
			bytes.extend_from_slice(&[254, 127, 127, 254]);
			bytes.extend_from_slice(&[255; 4]);
		}
		for index in [0u32, 1, 2, 0, 2, 3] {
			bytes.extend_from_slice(&index.to_le_bytes());
		}
		let path = kit.state.join("quad.mesh");
		std::fs::write(&path, bytes).unwrap();
		kit.quad = Self::uri(&path);
		kit.black = kit.image([0; 3]);
		kit
	}

	fn uri(path: &std::path::Path) -> String {
		format!("file:///{}", path.display().to_string().replace('\\', "/"))
	}

	fn image(&self, rgb: [u8; 3]) -> String {
		let path = self.state.join(format!("{}-{}-{}.png", rgb[0], rgb[1], rgb[2]));
		crate::output::write_png(&path, 8, 8, &[rgb[0], rgb[1], rgb[2], 255].repeat(64), false).unwrap();
		Self::uri(&path)
	}

	/// The middle of a plate's radiance under the sun at Brightness 1 and EnvironmentSpecularScale `scale`, the sky
	/// black, near `expected`.
	fn radiance(&self, plate: Plate, place: Place, scale: f32, expected: f32) -> f32 {
		let (view, [x, y, normal]) = frame(place);
		let centre = Vec3::new(0.0, 600.0, 0.0);
		let cframe = Affine3A::from_mat3_translation(glam::Mat3::from_cols(x, y, normal), centre);
		let mut model = ModelBuilder::new("Plate");
		if let Some((color, metalness, roughness)) = plate.maps {
			let size = Vec3::new(4.0, 4.0, 0.1);
			let part = model.part(&PartSpec { class: "MeshPart", name: "Plate".into(), cframe, size, color: [255; 3], material: 272, cast_shadow: false, ..Default::default() });
			model.set(part, "MeshId", ContentId::from(self.quad.as_str()));
			model.set(part, "InitialSize", Vector3::new(1.0, 1.0, 0.1));
			let gray = |level: u8| ContentId::from(self.image([level; 3]).as_str());
			let mut surface = InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", gray(color)).with_property("MetalnessMap", gray(metalness)).with_property("RoughnessMap", gray(roughness)).with_property("AlphaMode", Enum::from_u32(0));
			if let Some((nx, ny)) = plate.normal {
				let slope = Vec2::new(nx as f32, ny as f32) / 127.0 - 1.0;
				let blue = (((1.0 - slope.length_squared()).sqrt() + 1.0) * 127.0).round() as u8;
				surface = surface.with_property("NormalMap", ContentId::from(self.image([nx, ny, blue]).as_str()));
			}
			model.child(part, surface);
		} else {
			// its back face, NormalId Back, is the plate
			let at = Affine3A::from_mat3_translation(glam::Mat3::from_cols(x, y, normal), centre - normal * 0.05);
			let part = model.part(&PartSpec { name: "Plate".into(), cframe: at, size: Vec3::new(4.0, 4.0, 0.1), color: [plate.color; 3], material: plate.material, cast_shadow: false, ..Default::default() });
			if plate.decal {
				model.child(part, InstanceBuilder::new("Decal").with_property("Texture", ContentId::from(self.black.as_str())).with_property("Face", Enum::from_u32(2)));
			}
		}
		let mut scene = crate::scene::extract::extract(&model.into_document());
		scene.materials.use_2022 = plate.use_2022;
		let environment = &mut scene.environment;
		// (the renderer's own target is 10 bits of √: the dim ones under a brighter sun)
		let brightness = (0.4 / expected).clamp(1.0, 10.0);
		(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, brightness);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, scale);
		(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (14.5, 0.0, false);
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| self.black.clone()), celestial_bodies_shown: false, ..Default::default() });
		// the picture holds √(radiance · linear_scale): 0.7 of it at the radiance expected
		let linear_scale = 0.49 / (expected * brightness);
		let request = ViewRequest {
			width: 64,
			height: 64,
			camera: CameraSpec::LookAt { eye: (centre + view * DISTANCE).into(), target: centre.into(), fov: 2.0 },
			background: Background::Color([0.0; 3]),
			bloom: false,
			linear_scale: Some(linear_scale),
			..Default::default()
		};
		let (images, stats) = self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		assert!(stats.missing.iter().all(|reason| reason.contains("rbxasset")), "missing {:?}", stats.missing);
		let mut sum = 0.0;
		for row in 30..34usize {
			for column in 30..34usize {
				sum += (images[0].rgba[(row * 64 + column) * 4] as f32 / 255.0).powi(2);
			}
		}
		sum / 16.0 / linear_scale / brightness
	}

	/// Holds a plate's radiance to the law, within `tolerance` of it and the target's step in the dark.
	fn check(&self, what: &str, plate: Plate, place: Place, scale: f32, tolerance: f32) {
		let expected = law(plate, place, scale);
		let drawn = self.radiance(plate, place, scale, expected);
		assert!((drawn - expected).abs() < expected * tolerance + 5e-5, "{what} at {place:?}, EnvironmentSpecularScale {scale}: {drawn}, {expected} expected");
	}
}

impl Drop for Kit {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.state);
	}
}

const PLACES: [Place; 6] = [
	Place { view: 10.0, turn: 0.0, about: 0.0 },
	Place { view: 50.0, turn: 14.0, about: 40.0 },
	Place { view: 90.0, turn: 5.0, about: 150.0 },
	Place { view: 90.0, turn: 30.0, about: 250.0 },
	Place { view: 130.0, turn: 10.0, about: 200.0 },
	Place { view: 20.0, turn: 45.0, about: 100.0 },
];

/// A SurfaceAppearance's plates of four roughnesses, dielectrics and metals, at and round the sun's mirror direction and
/// up to 130 degrees of view.
#[test]
fn the_sun_s_light_is_the_microfacet_model() {
	let kit = Kit::new("law");
	for place in PLACES {
		for roughness in [77u8, 128, 190, 255] {
			kit.check("a black dielectric", maps(0, 0, roughness), place, 0.0, 0.03);
		}
		kit.check("a white dielectric", maps(255, 0, 128), place, 0.0, 0.015);
		kit.check("a white dielectric", maps(255, 0, 190), place, 1.0, 0.015);
		kit.check("a white metal", maps(255, 255, 128), place, 1.0, 0.03);
		kit.check("a white metal, half fading in", maps(255, 255, 190), place, 0.5, 0.02);
	}
}

/// Parts without textures shine at their material's roughness, widened (materials::SUN_WIDEN) at
/// EnvironmentSpecularScale 0; a Decal at its own roughness whatever its part's.
#[test]
fn parts_and_decals_shine_at_their_roughness() {
	let kit = Kit::new("parts");
	for place in PLACES {
		kit.check("black SmoothPlastic", part(272, 0), place, 0.0, 0.02);
		kit.check("white SmoothPlastic", part(272, 255), place, 0.0, 0.01);
		kit.check("white SmoothPlastic at EnvironmentSpecularScale 1", part(272, 255), place, 1.0, 0.03);
		if place.turn < 40.0 {
			kit.check("a black Decal", Plate { decal: true, ..part(272, 255) }, place, 0.0, 0.03);
			// (its part's material and the place's material set give it another roughness and reflectance)
			for use_2022 in [false, true] {
				kit.check("a black Decal over Metal", Plate { decal: true, use_2022, ..part(1088, 255) }, place, 0.0, 0.03);
			}
		}
	}
}

/// The sun's highlight on Glass is wider than Glass's roughness makes it (materials::GLASS_SUN_WIDEN): at its middle, on its
/// shoulder and in its tail a black plate reflects what the law gives at √(r² + 0.02), at either EnvironmentSpecularScale, up to the
/// brightest a surface is drawn (its middle is past that). Before, it was drawn at 0.089, the least roughness a highlight takes: a
/// third as bright 1.5 degrees off its middle and an eighth 14 degrees off.
#[test]
fn the_sun_s_highlight_on_glass_is_wider_than_its_roughness() {
	assert!(include_str!("../../shaders/common.wgsl").contains(&format!("const EXPOSED_CAP: f32 = {EXPOSED_CAP:?};")), "common.wgsl's EXPOSED_CAP differs from the test's");
	let kit = Kit::new("glass");
	for turn in [0.0, 1.5, 3.0, 6.0, 14.0] {
		for scale in [0.0, 1.0] {
			let place = Place { view: 50.0, turn, about: 40.0 };
			let expected = law(part(1568, 0), place, scale).min(EXPOSED_CAP);
			let drawn = kit.radiance(part(1568, 0), place, scale, expected);
			assert!((drawn - expected).abs() < expected * 0.05 + 5e-5, "black Glass at {place:?}, EnvironmentSpecularScale {scale}: {drawn}, {expected} expected");
		}
	}
}

/// A normal map leans a surface by its texel, 127 of 255 being none of it, and a SurfaceAppearance without one leaves it
/// as it is.
#[test]
fn normal_maps_lean_as_documented() {
	let kit = Kit::new("normals");
	let place = |turn: f32, about: f32| Place { view: 40.0, turn, about };
	for about in [0.0, 90.0, 180.0, 270.0] {
		// (33 of 255 is an α of 0.043: half a lobe's width off, where its slope is steepest)
		kit.check("no normal map", maps(0, 0, 33), place(1.5, about), 0.0, 0.05);
		let leaning = Plate { normal: Some((150, 120)), ..maps(0, 0, 150) };
		kit.check("a normal map", leaning, place(18.0, about), 0.0, 0.05);
	}
}

/// What a SmoothPlastic plate reflects of a light in the sun's direction (`sun()`), per unit of the diffuse light a white
/// plate takes there: the lobe times the Fresnel term of the law (`law`), at a roughness of √(0.4² + `widen`), the
/// Fresnel term taking `rise` of Schlick's rise toward white.
fn lamp_law(place: Place, widen: f32, rise: f32) -> f32 {
	let (view, [_, _, n]) = frame(place);
	let half = (view + sun()).normalize();
	let (nl, nv, nh, vh) = (n.dot(sun()).max(0.0), n.dot(view), n.dot(half), view.dot(half));
	let f = 0.04 + 0.96 * rise * (1.0 - vh).powi(5);
	let r = (0.4f32 * 0.4 + widen).sqrt();
	let (alpha, k) = (r * r, (r + 1.0).powi(2) / 8.0);
	let d = alpha * alpha / (nh * nh * (alpha * alpha - 1.0) + 1.0).powi(2);
	d * 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k)) * f
}

impl Kit {
	/// The middle of a SmoothPlastic plate of `color` lit by a `class` light 6 studs out in the sun's direction alone (a
	/// SurfaceLight from a face 3 studs across turned to it; no sun, sky or ambient): the picture's mean of √(radiance ·
	/// `linear_scale`) squared, and whether any of it clipped.
	fn lamp_reading(&self, class: &str, color: u8, place: Place, linear_scale: f32) -> (f32, bool) {
		let (view, [x, y, normal]) = frame(place);
		let centre = Vec3::new(0.0, 600.0, 0.0);
		let mut model = ModelBuilder::new("Plate");
		// its back face, NormalId Back, is the plate
		let at = Affine3A::from_mat3_translation(glam::Mat3::from_cols(x, y, normal), centre - normal * 0.05);
		model.part(&PartSpec { name: "Plate".into(), cframe: at, size: Vec3::new(4.0, 4.0, 0.1), color: [color; 3], material: 272, cast_shadow: false, ..Default::default() });
		// (its Front, where a SurfaceLight shines from unless its Face says otherwise, looks at the plate)
		let aside = sun().any_orthonormal_vector();
		let facing = glam::Mat3::from_cols(aside, sun().cross(aside), sun());
		let size = if class == "SurfaceLight" { Vec3::new(3.0, 3.0, 0.2) } else { Vec3::splat(0.2) };
		let lamp = model.part(&PartSpec { name: "Lamp".into(), cframe: Affine3A::from_mat3_translation(facing, centre + sun() * 6.0), size, transparency: 1.0, cast_shadow: false, ..Default::default() });
		model.child(lamp, InstanceBuilder::new(class).with_property("Range", 60.0f32).with_property("Brightness", 1.0f32));
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, 0.0);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, 0.0);
		(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (0.0, 0.0, false);
		environment.sky = Some(crate::scene::environment::Sky { skybox: std::array::from_fn(|_| self.black.clone()), celestial_bodies_shown: false, ..Default::default() });
		let request = ViewRequest {
			width: 64,
			height: 64,
			camera: CameraSpec::LookAt { eye: (centre + view * DISTANCE).into(), target: centre.into(), fov: 2.0 },
			background: Background::Color([0.0; 3]),
			bloom: false,
			linear_scale: Some(linear_scale),
			..Default::default()
		};
		let (images, _) = self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap();
		let mut sum = 0.0;
		for row in 30..34usize {
			for column in 30..34usize {
				let level = images[0].rgba[(row * 64 + column) * 4];
				if level >= 250 {
					return (1.0, true);
				}
				sum += (level as f32 / 255.0).powi(2);
			}
		}
		(sum / 16.0, false)
	}

	/// `lamp_reading`'s radiance at an exposure that puts the picture's middle between 0.05 and 0.96 of white.
	fn lamp_radiance(&self, class: &str, color: u8, place: Place) -> f32 {
		let mut linear_scale = 1.0;
		for _ in 0..16 {
			match self.lamp_reading(class, color, place, linear_scale) {
				(_, true) => linear_scale *= 0.25,
				(mean, false) if mean < 0.05 => linear_scale *= 4.0,
				(mean, false) => return mean / linear_scale,
			}
		}
		panic!("no exposure reads the plate of {color} at {place:?}");
	}
}

/// A PointLight's highlight is wider than the material's own lobe (materials::LOCAL_LIGHT_WIDEN): a black
/// SmoothPlastic plate in its mirror direction reflects what the law gives at √(0.4² + 0.055), per unit of the light a
/// white plate takes, and not the sharper peak of 0.4 itself.
#[test]
fn a_point_light_s_highlight_is_wider_than_the_sun_s() {
	let kit = Kit::new("lamp");
	for place in [Place { view: 50.0, turn: 0.0, about: 0.0 }, Place { view: 90.0, turn: 0.0, about: 0.0 }, Place { view: 50.0, turn: 14.0, about: 40.0 }, Place { view: 90.0, turn: 30.0, about: 250.0 }] {
		let black = kit.lamp_radiance("PointLight", 0, place);
		let white = kit.lamp_radiance("PointLight", 255, place);
		let drawn = black / (white - black);
		let expected = lamp_law(place, materials::LOCAL_LIGHT_WIDEN, materials::LOCAL_LIGHT_FRESNEL);
		let sun_s = lamp_law(place, 0.0, 1.0);
		assert!((drawn - expected).abs() < expected * 0.04, "at {place:?}: {drawn}, {expected} expected (the unwidened lobe: {sun_s})");
	}
	let place = Place { view: 50.0, turn: 0.0, about: 0.0 };
	assert!(lamp_law(place, 0.0, 1.0) > 1.5 * lamp_law(place, materials::LOCAL_LIGHT_WIDEN, materials::LOCAL_LIGHT_FRESNEL));
}

/// A PointLight's Fresnel term rises less toward white at a low angle than the sun's (materials::LOCAL_LIGHT_FRESNEL):
/// with the camera far from the light's mirror direction, where v·h is low and the rise is most of the term, a black
/// SmoothPlastic plate reflects what the law gives at 0.8 of the rise, a fifth less than at all of it.
#[test]
fn a_point_light_s_fresnel_term_rises_less_than_the_sun_s() {
	let kit = Kit::new("lamp-fresnel");
	for place in [Place { view: 140.0, turn: 0.0, about: 0.0 }, Place { view: 150.0, turn: 4.0, about: 90.0 }] {
		let black = kit.lamp_radiance("PointLight", 0, place);
		let white = kit.lamp_radiance("PointLight", 255, place);
		let drawn = black / (white - black);
		let expected = lamp_law(place, materials::LOCAL_LIGHT_WIDEN, materials::LOCAL_LIGHT_FRESNEL);
		let full_rise = lamp_law(place, materials::LOCAL_LIGHT_WIDEN, 1.0);
		assert!(full_rise > expected * 1.12, "at {place:?} the rise is too small a share to tell: {full_rise} against {expected}");
		assert!((drawn - expected).abs() < expected * 0.04, "at {place:?}: {drawn}, {expected} expected (the full rise: {full_rise})");
	}
}

/// A SurfaceLight's highlight peaks as a wider lobe's and falls as the material's own (materials::SURFACE_LIGHT_WIDEN), and its
/// face's size, which raises the light the plate takes, is not in the masking: a black SmoothPlastic plate reflects what the
/// law gives at the angles alone, per unit of the light a white plate takes, at the highlight's peak and off it.
#[test]
fn a_surface_light_s_highlight_peaks_lower_and_its_size_is_not_in_the_masking() {
	let kit = Kit::new("surface-lamp");
	for place in [Place { view: 50.0, turn: 0.0, about: 0.0 }, Place { view: 90.0, turn: 0.0, about: 0.0 }, Place { view: 50.0, turn: 20.0, about: 40.0 }, Place { view: 90.0, turn: 30.0, about: 250.0 }] {
		let black = kit.lamp_radiance("SurfaceLight", 0, place);
		let white = kit.lamp_radiance("SurfaceLight", 255, place);
		let drawn = black / (white - black);
		let wide = lamp_law(place, materials::SURFACE_LIGHT_WIDEN, materials::LOCAL_LIGHT_FRESNEL);
		// (the wider lobe's masking, the lower of the two distributions)
		let (view, [_, _, normal]) = frame(place);
		let nh = normal.dot((view + sun()).normalize());
		let distribution = |widen: f32| {
			let alpha = 0.4f32 * 0.4 + widen;
			(alpha / (nh * nh * (alpha * alpha - 1.0) + 1.0)).powi(2)
		};
		let expected = wide * (distribution(0.0) / distribution(materials::SURFACE_LIGHT_WIDEN)).min(1.0);
		assert!((drawn - expected).abs() < expected * 0.04, "at {place:?}: {drawn}, {expected} expected (the wider lobe throughout: {wide})");
	}
}

/// mesh.wgsl's LOCAL_LIGHT_WIDEN and LOCAL_LIGHT_FRESNEL are materials'.
#[test]
fn the_shader_widens_local_lights_by_the_documented_amount() {
	let source = include_str!("../../shaders/mesh.wgsl");
	assert!(source.contains(&format!("const LOCAL_LIGHT_WIDEN: f32 = {:?};", materials::LOCAL_LIGHT_WIDEN)), "mesh.wgsl's LOCAL_LIGHT_WIDEN differs from materials::LOCAL_LIGHT_WIDEN");
	assert!(source.contains(&format!("const SURFACE_LIGHT_WIDEN: f32 = {:?};", materials::SURFACE_LIGHT_WIDEN)), "mesh.wgsl's SURFACE_LIGHT_WIDEN differs from materials::SURFACE_LIGHT_WIDEN");
	assert!(source.contains(&format!("const LOCAL_LIGHT_FRESNEL: f32 = {:?};", materials::LOCAL_LIGHT_FRESNEL)), "mesh.wgsl's LOCAL_LIGHT_FRESNEL differs from materials::LOCAL_LIGHT_FRESNEL");
	assert!(source.contains(&format!("const SUN_RISE_BEND: f32 = {:?};", materials::SUN_RISE_BEND)), "mesh.wgsl's SUN_RISE_BEND differs from materials::SUN_RISE_BEND");
	for (name, value) in [("SUN_WIDEN", materials::SUN_WIDEN), ("SUN_RISE_SHARE", materials::SUN_RISE_SHARE), ("SUN_RISE_POWER", materials::SUN_RISE_POWER)] {
		assert!(source.contains(&format!("const {name}: f32 = {value:?};")), "mesh.wgsl's {name} differs from materials::{name}");
	}
	assert!(source.contains(&format!("const SUN_PEAK_WIDEN: f32 = {:?};", materials::SUN_PEAK_WIDEN)), "mesh.wgsl's SUN_PEAK_WIDEN differs from materials::SUN_PEAK_WIDEN");
	assert!(source.contains(&format!("const SUN_PEAK_TAIL: f32 = {:?};", materials::SUN_PEAK_TAIL)), "mesh.wgsl's SUN_PEAK_TAIL differs from materials::SUN_PEAK_TAIL");
	assert!(source.contains(&format!("const GLASS_SUN_WIDEN: f32 = {:?};", materials::GLASS_SUN_WIDEN)), "mesh.wgsl's GLASS_SUN_WIDEN differs from materials::GLASS_SUN_WIDEN");
}
