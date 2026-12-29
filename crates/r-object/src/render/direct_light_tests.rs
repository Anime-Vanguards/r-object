//! The direct light: the sun on plates of known roughness, metalness and normal, read as radiance and held against the
//! microfacet model mesh.wgsl's `direct_light` is (GGX, Smith's masking in Schlick's form, Schlick's Fresnel), worked out
//! here on its own. Scenes that need no Roblox content.

use super::fixture_state::{FixtureState, cached_file, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, Vector3};

/// How far the camera stands from the plates, in studs.
const DISTANCE: f32 = 20.0;

/// The roughness map the Glass of these tests and of glass_tests has, of 255: Roblox's own is not there offline, and a missing map reads as 1.
pub(super) const GLASS_ROUGHNESS: u8 = 13;
/// Even maps for 2022 Metal, whose own are not there offline: white, flat as its normal map mostly is (127.1 and 127.4 on average), all
/// metal, at its average roughness.
const EVEN_METAL: [[u8; 3]; 4] = [[255; 3], [127, 127, 255], [255; 3], [45; 3]];
/// The brightest a surface is drawn, once exposed (common.wgsl's EXPOSED_CAP).
const EXPOSED_CAP: f32 = super::SCENE_CAP;

/// Puts an even roughness map of GLASS_ROUGHNESS and a normal map without relief in the place of Glass's own, in the asset cache under
/// `state`, before the Assets that read them are made: a material's roughness map is made from both.
pub(super) fn serve_glass_roughness(state: &std::path::Path) {
	let maps = materials::built_in_textures(1568, true).expect("Glass has maps").maps;
	for (id, level) in [(maps[1], [127, 127, 255]), (maps[3], [GLASS_ROUGHNESS; 3])] {
		serve_even_map(state, id.expect("Glass has a normal and a roughness map"), level);
	}
}

/// Puts an even map of this level in the place of a material's own 2022 roughness map.
pub(super) fn serve_even_roughness(state: &std::path::Path, material: u32, level: u8) {
	let maps = materials::built_in_textures(material, true).expect("a material with maps").maps;
	serve_even_map(state, maps[3].expect("a roughness map"), [level; 3]);
}

/// Puts even maps of these levels in the place of a material's own 2022 maps: colour, normal, metalness and roughness.
pub(super) fn serve_even_maps(state: &std::path::Path, material: u32, levels: [[u8; 3]; 4]) {
	let maps = materials::built_in_textures(material, true).expect("a material with maps").maps;
	for (id, level) in maps.iter().zip(levels) {
		serve_even_map(state, id.expect("each of the four maps"), level);
	}
}

/// Metal's roughness and metalness maps as the kit serves them, without and with the 2022 materials: each a level on its left half and one on its
/// right. Their averages are the roughnesses recorded of a Decal on Metal there, 0.397 and 0.168 (materials::decal_shine), to a level.
const METAL_MAPS: [[(u8, u8); 2]; 2] = [[(61, 141), (1, 255)], [(23, 63), (255, 255)]];

/// Puts [`METAL_MAPS`] in the place of Metal's own.
fn serve_metal(state: &std::path::Path) {
	for use_2022 in [false, true] {
		let [_, _, metalness, roughness] = materials::built_in_textures(1088, use_2022).expect("Metal has maps").maps;
		for (id, (left, right)) in [roughness, metalness].into_iter().zip(METAL_MAPS[use_2022 as usize]) {
			let row = [[left; 12], [right; 12]].concat();
			serve_map(state, id.expect("Metal has both maps"), &row.repeat(8));
		}
	}
}

/// One even map in the asset cache.
fn serve_even_map(state: &std::path::Path, id: &str, level: [u8; 3]) {
	serve_map(state, id, &level.repeat(64));
}

/// A map of 8 x 8 opaque texels (red, green, blue) in the asset cache.
fn serve_map(state: &std::path::Path, id: &str, texels: &[u8]) {
	let rgba: Vec<u8> = texels.chunks_exact(3).flat_map(|texel| [texel[0], texel[1], texel[2], 255]).collect();
	crate::output::write_png(&cached_file(state, &format!("rbxassetid://{id}"), "bin"), 8, 8, &rgba, false).unwrap();
}

struct Kit {
	renderer: Renderer,
	state: FixtureState,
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
	/// a black image as the TextureID of a mesh of `material`
	own: bool,
	/// `material` shows a MaterialVariant with the pre-2022 Metal's roughness and metalness maps
	variant: bool,
	/// in a place with the 2022 materials
	use_2022: bool,
	/// a normal map of one direction, its x and y
	normal: Option<(u8, u8)>,
	/// that normal map is an EditableImage's, its z 255
	editable: bool,
	/// how many degrees the mesh's own normals lean from its face toward the sun, away from the camera, as a smoothed mesh's do
	leans: f32,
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
	Plate { maps: Some((color, metalness, roughness)), material: 272, color: 255, decal: false, own: false, variant: false, use_2022: true, normal: None, editable: false, leans: 0.0 }
}

fn part(material: u32, color: u8) -> Plate {
	Plate { maps: None, material, color, decal: false, own: false, variant: false, use_2022: true, normal: None, editable: false, leans: 0.0 }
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

/// A direction this many degrees further from the camera and nearer to the sun, or past it.
fn toward_sun(view: Vec3, direction: Vec3, degrees: f32) -> Vec3 {
	glam::Quat::from_axis_angle(view.cross(sun()).normalize(), degrees.to_radians()) * direction
}

/// The lobe every light's highlight has on a surface of a roughness (materials::HIGHLIGHT_LEAST), `mean` the mean of n·l and n·v.
fn highlight(roughness: f32, nh: f32, mean: f32) -> f32 {
	let alpha = (materials::HIGHLIGHT_LEAST + (1.0 - materials::HIGHLIGHT_LEAST) * roughness).powi(2);
	let d = alpha * alpha / (nh * nh * (alpha * alpha - 1.0) + 1.0).powi(2);
	let strength = materials::HIGHLIGHT_STRENGTH * (1.0 + materials::HIGHLIGHT_ROUGH * alpha * alpha);
	strength * d * 0.25 / (materials::HIGHLIGHT_MASK + (1.0 - materials::HIGHLIGHT_MASK) * mean)
}

/// The model: what a plate reflects of the sun at Brightness 1, EnvironmentSpecularScale `scale`.
fn law(plate: Plate, place: Place, scale: f32) -> f32 {
	let (view, [x, y, normal]) = frame(place);
	let fade = 1.0 - DISTANCE / materials::SPECULAR_FADE[0];
	// what it scatters light with, and what a metal of it mirrors with: a colour map's loss is the first's alone (mesh.wgsl
	// `mirrored_colour`)
	let ((albedo, mirrored), metalness, roughness) = match plate.maps {
		Some((color, metalness, roughness)) => {
			let color = color as f32 / 255.0;
			((materials::TEXTURE_ALBEDO * color, color), metalness as f32 / 255.0, roughness as f32 / 255.0)
		}
		None if plate.decal || plate.own => {
			let (roughness, metalness): (f32, f32) = match plate.material {
				_ if plate.variant => METAL_MAPS[0].map(|(left, right)| (left as f32 + right as f32) / 510.0).into(),
				1088 => METAL_MAPS[plate.use_2022 as usize].map(|(left, right)| (left as f32 + right as f32) / 510.0).into(),
				material => materials::decal_shine(material, plate.use_2022, |_| None),
			};
			((0.0, 0.0), metalness, roughness)
		}
		None => {
			let color = (plate.color as f32 / 255.0).powi(2);
			match plate.material {
				1568 => ((color, color), 0.0, GLASS_ROUGHNESS as f32 / 255.0),
				// (a material's packed colour map: shaders/common.wgsl MATERIAL_ALBEDO_SCALE)
				1088 => ((0.9735 * color, color), 1.0, EVEN_METAL[3][0] as f32 / 255.0),
				_ => ((color, color), 0.0, 0.4),
			}
		}
	};
	// (the maps are black or white alone: their decode does not matter)
	let slope = plate.normal.map_or(Vec2::ZERO, |(nx, ny)| Vec2::new(nx as f32, ny as f32) / 127.5 - 1.0);
	// (an EditableImage's blue, 255 here, is its normal's z as it is)
	let up = if plate.normal.is_some() && !plate.editable { (1.0 - slope.length_squared()).sqrt() } else { 1.0 };
	// (a plate with maps of its own wears a SurfaceAppearance)
	let slope = if plate.maps.is_some() { slope * super::materials::SURFACE_APPEARANCE_RELIEF } else { slope };
	let n = toward_sun(view, (x * slope.x + y * slope.y + normal * up).normalize(), plate.leans);
	let half = (view + sun()).normalize();
	let (nl, nv, nh, vh) = (n.dot(sun()).max(0.0), n.dot(view), n.dot(half), view.dot(half));
	let m = metalness * scale * fade;
	let f0 = 0.04 * (1.0 - m) + mirrored * m;
	let f = f0 + (1.0 - f0) * (1.0 - vh).powi(5);
	// per π of the sun's radiance, as the diffuse term is
	nl * (albedo * (1.0 - m) * (1.0 - scale * fade * f) + highlight(roughness, nh, (nl + nv) / 2.0) * f)
}

impl Kit {
	fn new(name: &str) -> Self {
		Self::with_metal(name, serve_metal)
	}

	/// A kit whose Metal has the maps `serve_metal_maps` puts in the asset cache.
	fn with_metal(name: &str, serve_metal_maps: fn(&std::path::Path)) -> Self {
		let state = FixtureState::new(name);
		serve_glass_roughness(state.path());
		serve_metal_maps(state.path());
		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let mut kit = Self { renderer: Renderer::new(gpu, assets).expect("a renderer"), state, quad: String::new(), black: String::new() };
		kit.quad = kit.quad_mesh("quad", 1.0, Vec3::Z);
		kit.black = kit.image([0; 3]);
		kit
	}

	/// A quad `side` studs wide facing +Z, u along +X and the image's up along +Y, its tangents the file's own and `normal` at every vertex.
	fn quad_mesh(&self, name: &str, side: f32, normal: Vec3) -> String {
		let mut bytes = b"version 2.00\n".to_vec();
		bytes.extend_from_slice(&12u16.to_le_bytes());
		bytes.extend_from_slice(&[40, 12]);
		bytes.extend_from_slice(&4u32.to_le_bytes());
		bytes.extend_from_slice(&2u32.to_le_bytes());
		for (x, y) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
			for value in [x * side, y * side, 0.0, normal.x, normal.y, normal.z, x + 0.5, 0.5 - y] {
				bytes.extend_from_slice(&value.to_le_bytes());
			}
			bytes.extend_from_slice(&[254, 127, 127, 254]);
			bytes.extend_from_slice(&[255; 4]);
		}
		for index in [0u32, 1, 2, 0, 2, 3] {
			bytes.extend_from_slice(&index.to_le_bytes());
		}
		let path = self.state.path().join(format!("{name}.mesh"));
		std::fs::write(&path, bytes).unwrap();
		file_uri(&path)
	}

	fn image(&self, rgb: [u8; 3]) -> String {
		self.image_in("", rgb)
	}

	/// The same image in a folder of the kit's.
	fn image_in(&self, folder: &str, rgb: [u8; 3]) -> String {
		let folder = self.state.path().join(folder);
		std::fs::create_dir_all(&folder).unwrap();
		let path = folder.join(format!("{}-{}-{}.png", rgb[0], rgb[1], rgb[2]));
		crate::output::write_png(&path, 8, 8, &[rgb[0], rgb[1], rgb[2], 255].repeat(64), false).unwrap();
		file_uri(&path)
	}

	/// `scene` seen from `view` of `centre` with no ambient and a black sky, at a Brightness and ClockTime, an EnvironmentSpecularScale
	/// and a `linear_scale`.
	fn close_up(&self, mut scene: Scene, (brightness, clock_time): (f32, f32), specular_scale: f32, centre: Vec3, view: Vec3, linear_scale: f32) -> (Vec<ViewImage>, RenderStats) {
		let environment = &mut scene.environment;
		(environment.ambient, environment.outdoor_ambient, environment.brightness) = (Vec3::ZERO, Vec3::ZERO, brightness);
		(environment.environment_diffuse_scale, environment.environment_specular_scale) = (0.0, specular_scale);
		(environment.clock_time, environment.geographic_latitude, environment.global_shadows) = (clock_time, 0.0, false);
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
		self.renderer.render(&scene, std::slice::from_ref(&request)).unwrap()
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
			// (a leaning mesh in its own size: stretched, its normals would turn)
			let (mesh, side) = if plate.leans == 0.0 {
				(self.quad.clone(), 1.0)
			} else {
				let lean = toward_sun(view, normal, plate.leans);
				(self.quad_mesh(&format!("quad-{place:?}-{}", plate.leans).replace([':', ' ', '{', '}', ','], ""), 4.0, Vec3::new(lean.dot(x), lean.dot(y), lean.dot(normal))), 4.0)
			};
			model.set(part, "MeshId", ContentId::from(mesh.as_str()));
			model.set(part, "InitialSize", Vector3::new(side, side, 0.1));
			let gray = |level: u8| ContentId::from(self.image([level; 3]).as_str());
			let mut surface = InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", gray(color)).with_property("MetalnessMap", gray(metalness)).with_property("RoughnessMap", gray(roughness)).with_property("AlphaMode", Enum::from_u32(0));
			if let Some((nx, ny)) = plate.normal {
				let slope = Vec2::new(nx as f32, ny as f32) / 127.5 - 1.0;
				let blue = (((1.0 - slope.length_squared()).sqrt() + 1.0) * 127.5).round() as u8;
				let map = if plate.editable { self.image_in("editable-images", [nx, ny, 255]) } else { self.image([nx, ny, blue]) };
				surface = surface.with_property("NormalMap", ContentId::from(map.as_str()));
			}
			model.child(part, surface);
		} else if plate.own {
			let size = Vec3::new(4.0, 4.0, 0.1);
			let part = model.part(&PartSpec { class: "MeshPart", name: "Plate".into(), cframe, size, color: [plate.color; 3], material: plate.material, cast_shadow: false, ..Default::default() });
			model.set(part, "MeshId", ContentId::from(self.quad.as_str()));
			model.set(part, "InitialSize", Vector3::new(1.0, 1.0, 0.1));
			model.set(part, "TextureID", ContentId::from(self.black.as_str()));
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
		if plate.variant {
			let [_, _, metalness_map, roughness_map] = materials::built_in_textures(1088, false).expect("Metal has maps").maps.map(|map| map.map(|id| format!("rbxassetid://{id}")));
			scene.materials.overrides.push((plate.material, "Variant".into()));
			scene.materials.variants.push(crate::scene::MaterialVariant {
				name: "Variant".into(),
				base_material: plate.material,
				color_map: None,
				normal_map: None,
				metalness_map,
				roughness_map,
				emissive_mask: None,
				texture_pack: None,
				studs_per_tile: 10.0,
				pattern: 0,
				alpha_mode: 3,
				emissive_strength: 0.0,
				emissive_tint: Vec3::ONE,
			});
		}
		// (the renderer's own target is 10 bits of √ and ends at EXPOSED_CAP: the dim ones under a brighter sun, those asked for past it under a dimmer one)
		let brightness = (0.4 / expected).clamp(if expected > EXPOSED_CAP { 0.0 } else { 1.0 }, 10.0);
		// the picture holds √(radiance · linear_scale): 0.7 of it at the radiance expected
		let linear_scale = 0.49 / (expected * brightness);
		let (images, stats) = self.close_up(scene, (brightness, 14.5), scale, centre, view, linear_scale);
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

/// Parts without textures shine by the law of every light's highlight (materials::HIGHLIGHT_LEAST), whatever EnvironmentSpecularScale is;
/// a Decal at the averages of its part's maps (materials::decal_shine), a mesh's own texture too, and an image over a MaterialVariant at the averages
/// of the variant's.
#[test]
fn parts_and_decals_shine_at_their_roughness() {
	let kit = Kit::new("parts");
	for place in PLACES {
		kit.check("black SmoothPlastic", part(272, 0), place, 0.0, 0.02);
		kit.check("white SmoothPlastic", part(272, 255), place, 0.0, 0.01);
		kit.check("white SmoothPlastic at EnvironmentSpecularScale 1", part(272, 255), place, 1.0, 0.03);
		if place.turn < 40.0 {
			kit.check("a black Decal", Plate { decal: true, ..part(272, 255) }, place, 0.0, 0.03);
			kit.check("a black mesh texture", Plate { own: true, ..part(272, 255) }, place, 0.0, 0.03);
			// (Granite and Plastic alike: the base material counts for nothing)
			for material in [256, 832] {
				kit.check("a black Decal over a variant", Plate { decal: true, variant: true, ..part(material, 255) }, place, 1.0, 0.03);
			}
			// (its part's material and the place's material set give it another roughness, and Metal its metalness, whole at
			// EnvironmentSpecularScale 1: what is left of a black one's highlight is Schlick's rise)
			for use_2022 in [false, true] {
				for scale in [0.0, 1.0] {
					kit.check("a black Decal over Metal", Plate { decal: true, use_2022, ..part(1088, 255) }, place, scale, 0.03);
					kit.check("a black mesh texture over Metal", Plate { own: true, use_2022, ..part(1088, 255) }, place, scale, 0.03);
				}
			}
		}
	}
}

/// The sun's highlight on Glass is wider than Glass's roughness makes it, by the law of every highlight (materials::HIGHLIGHT_LEAST): at its
/// middle, on its shoulder and in its tail a black plate reflects what the law gives, at either EnvironmentSpecularScale, up to the
/// brightest a surface is drawn (its middle is past that).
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

/// A SurfaceAppearance's normal map leans a surface by its texel, and one without a normal map leaves it as it is.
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

/// Where a smoothed mesh's normal has turned from the eye, n·v under 0, its highlight goes on by the same law: 1.4 times what a masking
/// that holds n·v at 0 gives it 20 degrees past, 1.8 times 30 degrees past.
#[test]
fn a_smoothed_mesh_shines_past_the_eye_by_the_same_law() {
	let kit = Kit::new("past-the-eye");
	// (the face 40 degrees from the eye and from the sun: the normals at 80, 100, 110 and 120 from the eye)
	let place = Place { view: 80.0, turn: 0.0, about: 0.0 };
	for leans in [40.0, 60.0, 70.0, 80.0] {
		for roughness in [150u8, 190, 255] {
			kit.check(&format!("a black mesh, its normals leaning {leans} degrees"), Plate { leans, ..maps(0, 0, roughness) }, place, 0.0, 0.03);
		}
	}
}

/// The sunlit edge of an R6 arm: the arm's corner is one flat quad 0.065 studs deep whose normal turns from the front to the side, a third
/// of it past n·v 0. In the picture's outermost whole column of it, over the arm's upper 20 rows, a client has 9.9 thousandths more light
/// (red, linear) than r-object drew with n·v held at 0 under a black and white shirt, and 9.0 under a red one, in both takes; the column
/// inside it is the same. The law gives 7.7 and 0.3. What is left is bluer than the sun's light, 2 in red and 5 in blue.
/// Source: studio-automation sim-53d9d2c, scene board avatars/R6-shirt-photo and R6-shirt-tint-red (Brightness 2, ClockTime 14.5,
/// latitude 38, 640 x 360)
#[test]
fn a_limb_s_rounded_edge_shines_where_its_normal_has_turned_from_the_eye() {
	const RECORDED: [f32; 2] = [0.0099, 0.0090];
	let (eye, target, sun) = (Vec3::new(0.0, 3.2, -4.2), Vec3::new(0.0, 3.0, 0.0), environment::sun_direction(14.5, 38.0));
	let forward = (target - eye).normalize();
	let right = forward.cross(Vec3::Y).normalize();
	let focal = 180.0 / 20f32.to_radians().tan();
	let column = |point: Vec3| 320.0 + focal * (point - eye).dot(right) / (point - eye).dot(forward);
	// the quad from the arm's front to its side, at the height of row 70, the middle of rows 60 to 80
	let point = |along: f32| Vec3::new(-1.935 - 0.065 * along, 3.845, -0.5 + 0.065 * along);
	let mut more = [0.0f32; 2];
	const STEPS: usize = 4000;
	for step in 0..STEPS {
		let along = (step as f32 + 0.5) / STEPS as f32;
		let normal = Vec3::new(-along, 0.0, along - 1.0).normalize();
		let view = (eye - point(along)).normalize();
		let half = (view + sun).normalize();
		let (nl, nv, nh, vh) = (normal.dot(sun).max(0.0), normal.dot(view), normal.dot(half).max(0.0), view.dot(half));
		// Plastic's roughness, 0.6
		let lit = |mean: f32| 2.0 * nl * highlight(0.6, nh, mean) * (0.04 + 0.96 * (1.0 - vh).powi(5));
		let wide = (column(point(1.0)) - column(point(0.0))) / STEPS as f32;
		let at = column(point(along)) as usize;
		if (583..585).contains(&at) {
			more[at - 583] += (lit(nh * vh) - lit((nl + nv.max(0.0)) / 2.0)) * wide;
		}
	}
	assert!(more[0] < 0.001, "the column inside the edge gains {}", more[0]);
	for recorded in RECORDED {
		assert!((0.7..1.0).contains(&(more[1] / recorded)), "the edge gains {}, a client's has {recorded}", more[1]);
	}
}

/// The own normal maps of 2022 Metal, CeramicTiles and ClayRoofTiles run from -1 at 0 to 1 at 255, so their flat byte 127 leans a surface by
/// 1/255, 3.9 thousandths, against u and against up. A client showed it on plates under the sun alone, turned by 0, 90, 180 and 270 degrees
/// about the highlight's peak: what turns with a plate is its normal's lean, what doesn't is its strength. 15 plates of 2022 Metal lean by
/// -2.4 along u and -0.8 along up; their map's mean gives -2.8 and -0.9 so, and 1.1 and 3.0 with 127 as no slope. SmoothPlastic leans by 0.0.
/// Over the turns the plates' light leaves r-object's by 1.6 % on Metal, 1.3 % on CeramicTiles and 0.4 % on ClayRoofTiles, by 10.8, 4.8 and
/// 0.7 % with 127 as no slope. Wood's leave it by 1.7 and 1.3 %, so Wood keeps 127. The rest of the newest materials are read the same way:
/// recorded_sun_tests.rs `black_blocks_show_the_suns_highlight_as_recorded` holds Cardboard, RoofShingles, Leather and Rubber to a client's.
/// Source: studio-automation fleet-1224-ambient/plates-20261225T121106 (Studio 0.751.0.7511587)
#[test]
fn a_built_in_normal_map_s_flat_byte_leans_by_half_a_step() {
	let kit = Kit::with_metal("pack-normals", |state| serve_even_maps(state, 1088, EVEN_METAL));
	for about in [0.0, 90.0, 180.0, 270.0] {
		// (3 degrees off, on the lobe's steepest slope, where 1/255 is a sixth of the light)
		let metal = Plate { normal: Some((EVEN_METAL[1][0], EVEN_METAL[1][1])), ..part(1088, 255) };
		kit.check("2022 Metal", metal, Place { view: 40.0, turn: 3.0, about }, 1.0, 0.04);
	}
}

/// A SurfaceAppearance's normal map runs from -1 at 0 to 1 at 255, uploaded or an EditableImage, so its flat byte 127 leans a mesh by 1/255
/// against u and against up. Roblox's page for SurfaceAppearance.NormalMap has 127 as exactly 0 and a uniform (127, 127, 255) as flat; the
/// recordings don't. Measured, in two takes each: one uploaded map with relief (2022 Metal's own) and EditableImages of (127, 127, 255) and
/// (125, 129, 255) on SurfaceAppearances, and the same uploaded map in a MaterialVariant, which leans by 0.4 and 2.1 thousandths where the
/// map's mean gives 1.1 and 3.0 with 127 as no slope: a variant keeps 127 (docs_material_tests `a_variants_normal_map_of_127_is_flat`).
/// Read as the plates above; the same mesh without a normal map leans by 0.0.
/// Source: studio-automation fleet-1224-ambient/uploaded-20261227T004525 and fleet-1224-ambient/appearance-20261227T095000 (Studio
/// 0.751.0.7511587)
#[test]
fn a_surface_appearance_s_flat_byte_leans_by_half_a_step() {
	// a map's mean x and y, and how a client's meshes with it lean along u and along up, in thousandths
	const RECORDED: [([f32; 2], [f32; 2]); 3] = [([127.139, 127.383], [-3.4, -1.6]), ([127.0, 127.0], [-3.8, -3.8]), ([125.0, 129.0], [-19.1, 11.5])];
	for (bytes, leans) in RECORDED {
		let off = |flat: f32| bytes.iter().zip(leans).map(|(byte, lean)| ((byte / flat - 1.0) * 1000.0 - lean).abs()).fold(0.0, f32::max);
		assert!(off(127.5) < 0.8 && off(127.0) > 3.0, "a map of {bytes:?} leans by {leans:?}: {} off with 127.5 as no slope, {} with 127", off(127.5), off(127.0));
	}
	let kit = Kit::new("appearance-normals");
	for about in [0.0, 90.0, 180.0, 270.0] {
		// (the recorded meshes' roughness, 45 of 255, 3 degrees off, where 1/255 is a fifth of the light)
		let place = Place { view: 40.0, turn: 3.0, about };
		for (what, normal, editable) in [("an uploaded flat map", (127, 127), false), ("a flat EditableImage", (127, 127), true), ("an EditableImage of (125, 129)", (125, 129), true)] {
			kit.check(what, Plate { normal: Some(normal), editable, ..maps(0, 0, 45) }, place, 0.0, 0.05);
		}
	}
}

/// A client draws the relief of a SurfaceAppearance's normal map a little flatter than the map has it: ten level squares under the sun with
/// EditableImages of (127, 127, 255) and (125, 129, 255), each turned four ways, lean by 0.9635 +- 0.0009 of the map's slopes. An uploaded map with
/// relief, 2022 Slate's on three squares turned four ways, fits best at 0.967. Why it isn't 1 is unknown, and a MaterialVariant's map wasn't
/// measured this closely, so it keeps 1.
/// Source: studio-automation uploaded-20261227T004525, appearance-20261227T095000 and appearance2-20261227T124133 (Studio 0.751.0.7511587),
/// two takes each
#[test]
fn a_surface_appearance_s_relief_is_a_little_flatter_than_its_map_s() {
	// a client's lean over r-object's with the map's own slopes, on ten plates 37 to 45 studs off: five of (127, 127), five of (125, 129)
	const RECORDED: [f32; 10] = [0.9617, 0.9662, 0.9634, 0.9657, 0.9635, 0.9651, 0.9590, 0.9592, 0.9646, 0.9652];
	let relief = super::materials::SURFACE_APPEARANCE_RELIEF;
	assert!((RECORDED.iter().sum::<f32>() / 10.0 - relief).abs() < 0.001 && RECORDED.iter().all(|share| (share - relief).abs() < 0.005), "{relief}");
	let kit = Kit::new("appearance-relief");
	for about in [0.0, 90.0, 180.0, 270.0] {
		let place = Place { view: 40.0, turn: 3.0, about };
		kit.check("a steeper EditableImage", Plate { normal: Some((120, 135)), editable: true, ..maps(0, 0, 45) }, place, 0.0, 0.05);
	}
}

/// What a SmoothPlastic plate reflects of a local light in the sun's direction (`sun()`), per unit of the diffuse light a
/// white plate takes there (materials::HIGHLIGHT_LEAST): the lobe times the Fresnel term, by the
/// angles alone, whatever a SurfaceLight's size adds to the light.
fn lamp_law(place: Place) -> f32 {
	let (view, [_, _, n]) = frame(place);
	let half = (view + sun()).normalize();
	let (nl, nv, nh, vh) = (n.dot(sun()).max(0.0), n.dot(view), n.dot(half), view.dot(half));
	let f = 0.04 + 0.96 * (1.0 - vh).powi(5);
	highlight(0.4, nh, (nl + nv) / 2.0) * f
}

impl Kit {
	/// The middle of a SmoothPlastic plate of `color` lit by a `class` light 6 studs out in the sun's direction alone (a
	/// SurfaceLight from a face 3 studs across turned to it; no sun, sky or ambient) at an EnvironmentSpecularScale: the picture's mean of √(radiance ·
	/// `linear_scale`) squared, and whether any of it clipped.
	fn lamp_reading(&self, class: &str, color: u8, place: Place, specular_scale: f32, linear_scale: f32) -> (f32, bool) {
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
		let scene = crate::scene::extract::extract(&model.into_document());
		let (images, _) = self.close_up(scene, (0.0, 0.0), specular_scale, centre, view, linear_scale);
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
	fn lamp_radiance(&self, class: &str, color: u8, place: Place, specular_scale: f32) -> f32 {
		let mut linear_scale = 1.0;
		for _ in 0..16 {
			match self.lamp_reading(class, color, place, specular_scale, linear_scale) {
				(_, true) => linear_scale *= 0.25,
				(mean, false) if mean < 0.05 => linear_scale *= 4.0,
				(mean, false) => return mean / linear_scale,
			}
		}
		panic!("no exposure reads the plate of {color} at {place:?}");
	}
}

/// Local lights of every kind shine by one law (materials::HIGHLIGHT_LEAST): a black SmoothPlastic plate reflects what it gives, per
/// unit of the light a white plate takes, at the highlight's peak, off it, and where the half vector leans so far from the view that
/// Schlick's rise is most of the Fresnel term.
#[test]
fn every_local_light_s_highlight_follows_one_law() {
	let kit = Kit::new("lamp");
	let places = [Place { view: 50.0, turn: 0.0, about: 0.0 }, Place { view: 90.0, turn: 0.0, about: 0.0 }, Place { view: 50.0, turn: 14.0, about: 40.0 }, Place { view: 90.0, turn: 30.0, about: 250.0 }, Place { view: 140.0, turn: 0.0, about: 0.0 }, Place { view: 150.0, turn: 4.0, about: 90.0 }];
	for class in ["PointLight", "SurfaceLight"] {
		for place in places {
			let black = kit.lamp_radiance(class, 0, place, 0.0);
			let white = kit.lamp_radiance(class, 255, place, 0.0);
			let drawn = black / (white - black);
			let expected = lamp_law(place);
			assert!((drawn - expected).abs() < expected * 0.04, "{class} at {place:?}: {drawn}, {expected} expected");
		}
	}
}

/// A local light's diffuse light loses the whole Fresnel term at EnvironmentSpecularScale 1, as the sun's does (`law`): a tenth to a
/// quarter of it where the light comes from across the view. Beside a large SurfaceLight the scene board's floors were up to 4 of
/// 255 too bright while it lost 0.6 of Schlick's rise (lighting-style/night-Future-*).
#[test]
fn a_local_light_s_diffuse_light_loses_the_whole_fresnel_term() {
	let kit = Kit::new("loss");
	let fade = 1.0 - DISTANCE / materials::SPECULAR_FADE[0];
	for class in ["PointLight", "SurfaceLight"] {
		for (place, least) in [(Place { view: 50.0, turn: 0.0, about: 0.0 }, 0.0), (Place { view: 130.0, turn: 10.0, about: 200.0 }, 0.09), (Place { view: 150.0, turn: 4.0, about: 90.0 }, 0.2)] {
			// (what a black plate shows is no diffuse light: its highlight, and at scale 1 the sky's reflection)
			let diffuse = |scale: f32| kit.lamp_radiance(class, 255, place, scale) - kit.lamp_radiance(class, 0, place, scale);
			let lost = 1.0 - diffuse(1.0) / diffuse(0.0);
			let (view, _) = frame(place);
			let expected = fade * (0.04 + 0.96 * (1.0 - view.dot((view + sun()).normalize())).powi(5));
			assert!(expected > least && (lost - expected).abs() < 0.012, "{class} at {place:?}: {lost} lost, {expected} expected");
		}
	}
}

/// The highlight's strength by roughness is a client's: the sunlight on the tops of 24 black blocks of materials whose colour maps let none
/// of their own colour through, over what the lobe gives at strength 1 (worked out from each material's own maps, packed as Roblox packs
/// them), beside the mean of r'⁴ there. The rough ones, r'⁴ over 0.3, say it best: Grass 1.726 at 0.569 and Plaster 2.071 at 0.856, where
/// 1.128 (1 + 0.82 r'⁴) was 1.654 and 1.920. Cardboard's, RoofShingles', Leather's, Plaster's and Rubber's own normal maps are flat between
/// bytes 127 and 128 (materials::normal_flat_between_bytes).
/// Source: studio-automation sim-84ee404, mat-black and mat-levels-b of 2026-12-24 (Brightness 10, no sky, no ambient light)
#[test]
fn the_highlight_s_strength_by_roughness_is_the_recorded_one() {
	// Ice, Metal, Marble, DiamondPlate, Leather, Concrete, Wood, Snow, Slate, Sand, a flat MaterialVariant with Rubber's roughness map, Rubber,
	// Pebble, the same map under Fabric's normal map, Granite, WoodPlanks, Cardboard, Salt
	let smooth = [(0.026, 1.072), (0.029, 1.130), (0.083, 1.213), (0.093, 1.176), (0.096, 1.205), (0.102, 1.219), (0.112, 1.227), (0.125, 1.233), (0.132, 1.307), (0.138, 1.289), (0.146, 1.263), (0.149, 1.285), (0.177, 1.268), (0.207, 1.350), (0.216, 1.332), (0.231, 1.352), (0.241, 1.377), (0.250, 1.398)];
	// the map under Brick's normal map, RoofShingles, the map under Asphalt's and Carpet's, Grass, Plaster
	let rough = [(0.315, 1.476), (0.454, 1.633), (0.501, 1.669), (0.522, 1.691), (0.569, 1.726), (0.856, 2.071)];
	let off = |(fourth, recorded): (f32, f32)| recorded / (materials::HIGHLIGHT_STRENGTH * (1.0 + materials::HIGHLIGHT_ROUGH * fourth)) - 1.0;
	for block in rough {
		assert!(off(block).abs() < 0.015, "r'^4 {}: a client's is {:.3} times the law's", block.0, 1.0 + off(block));
	}
	let rms = (smooth.map(|block| off(block).powi(2)).iter().sum::<f32>() / smooth.len() as f32).sqrt();
	assert!(rms < 0.03, "the smoother blocks are {rms:.3} off");
}

/// mesh.wgsl's constants of the highlight are materials'.
#[test]
fn the_shader_s_highlight_is_the_documented_one() {
	let source = include_str!("../../shaders/mesh.wgsl");
	for (name, value) in [("HIGHLIGHT_LEAST", materials::HIGHLIGHT_LEAST), ("HIGHLIGHT_MASK", materials::HIGHLIGHT_MASK), ("HIGHLIGHT_STRENGTH", materials::HIGHLIGHT_STRENGTH), ("HIGHLIGHT_ROUGH", materials::HIGHLIGHT_ROUGH)] {
		assert!(source.contains(&format!("const {name}: f32 = {value:?};")), "mesh.wgsl's {name} differs from materials::{name}");
	}
}
