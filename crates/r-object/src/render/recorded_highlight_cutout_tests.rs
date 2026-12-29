// parity-page: measured-rules group="Highlights on cut-out parts"
//! Where a Highlight shows on a part whose SurfaceAppearance is in AlphaMode Transparency, and what such a part hides of another's,
//! against an unmodified Studio, recorded through its documented scripting API and screen captures (studio-public-api
//! highlight-cutout: cards.luau, edges.luau, columns.luau and vertex-alpha.luau, two takes each in Edit mode from separate sessions and
//! one on a play test's client; cards-far.luau, one on the client; Studio 0.751.0.7511605), graphics quality level 21. The cards with an
//! EditableImage: studio-automation fixtures/cut-out-highlights.luau, two takes on a client of 0.751, the second one mirrored.

use super::fixture_state::{FixtureState, file_uri};
use super::*;
use crate::scene::build::{ModelBuilder, PartSpec};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Color3, Content, ContentId, Enum, Ref, Vector3};

const NEON: u32 = 288;
const SMOOTH_PLASTIC: u32 = 272;
const ALWAYS_ON_TOP: u32 = 0;
const OCCLUDED: u32 = 1;
/// SurfaceAppearance.AlphaMode
const OVERLAY: u32 = 0;
const TRANSPARENCY: u32 = 1;
const TINT_MASK: u32 = 2;
/// The colour map's alpha, a column of the card each
const ALPHAS: [u8; 8] = [0, 40, 64, 65, 95, 96, 97, 255];

struct Stage {
	renderer: Renderer,
	/// The card's mesh, and one whose vertices' alpha is 0
	mesh: String,
	clear_mesh: String,
	/// The columns of ALPHAS
	map: String,
	state: FixtureState,
}

impl Stage {
	const SIZE: (u32, u32) = (480, 480);

	fn new(name: &str) -> Self {
		let state = FixtureState::new(name);
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let [mesh, clear_mesh] = [("card.mesh", 255), ("clear.mesh", 0)].map(|(name, alpha)| {
			std::fs::write(state.path().join(name), super::vertex_colour_tests::quad_mesh([255, 255, 255, alpha])).unwrap();
			file_uri(&state.path().join(name))
		});
		let mut stage = Self { renderer: Renderer::new(crate::render::test_gpu(), assets).expect("a renderer"), mesh, clear_mesh, map: String::new(), state };
		stage.map = stage.picture("map.png", 64, |x| ALPHAS[x / 8]);
		stage
	}

	/// A square picture of one colour, its alpha by column.
	fn picture(&self, name: &str, size: usize, alpha: impl Fn(usize) -> u8) -> String {
		let rgba: Vec<u8> = (0..size * size).flat_map(|i| [230, 200, 160, alpha(i % size)]).collect();
		let path = self.state.path().join(name);
		crate::output::write_png(&path, size as u32, size as u32, &rgba, false).unwrap();
		file_uri(&path)
	}

	/// A card 8 studs wide and 3 high under a SurfaceAppearance with the map.
	fn card(&self, model: &mut ModelBuilder, at: Vec3, alpha_mode: u32, material: u32, transparency: f32) -> Ref {
		self.card_of(model, at, transparency, material, &self.mesh, InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", ContentId::from(self.map.as_str())).with_property("AlphaMode", Enum::from_u32(alpha_mode)))
	}

	fn card_of(&self, model: &mut ModelBuilder, at: Vec3, transparency: f32, material: u32, mesh: &str, appearance: InstanceBuilder) -> Ref {
		let part = model.part(&PartSpec { class: "MeshPart", name: "Card".into(), cframe: Affine3A::from_translation(at), size: Vec3::new(8.0, 3.0, 0.05), material, transparency, cast_shadow: false, ..Default::default() });
		model.set(part, "MeshContent", Content::from_uri(mesh));
		model.set(part, "InitialSize", Vector3::new(4.0, 4.0, 0.05));
		model.child(part, appearance);
		part
	}

	/// Which of the points show the Highlights' opaque red fill.
	fn red(&self, model: ModelBuilder, scale: f32, points: &[Vec3]) -> Vec<bool> {
		self.colors(model, scale, points).into_iter().map(|color| color == [255, 0, 0]).collect()
	}

	/// The colours at the points, before black.
	fn colors(&self, model: ModelBuilder, scale: f32, points: &[Vec3]) -> Vec<[u8; 3]> {
		let scene = crate::scene::extract::extract(&model.into_document());
		let (width, height) = Self::SIZE;
		let camera = CameraSpec::LookAt { eye: [0.0, 0.0, -60.0 / scale], target: [0.0; 3], fov: 20.0 };
		let project = camera.place(None, width, height).view_projection(width as f32 / height as f32);
		let view = ViewRequest { width, height, camera, background: Background::Color([0.0; 3]), bloom: false, ..Default::default() };
		let (images, _) = self.renderer.render(&scene, &[view]).unwrap();
		points
			.iter()
			.map(|point| {
				let clip = project * point.extend(1.0);
				let (x, y) = (((clip.x / clip.w * 0.5 + 0.5) * width as f32) as usize, ((0.5 - clip.y / clip.w * 0.5) * height as f32) as usize);
				images[0].rgba[(y * width as usize + x) * 4..][..3].try_into().unwrap()
			})
			.collect()
	}
}

/// An opaque red fill without an outline.
fn highlight(depth_mode: u32) -> InstanceBuilder {
	InstanceBuilder::new("Highlight")
		.with_property("DepthMode", Enum::from_u32(depth_mode))
		.with_property("FillColor", Color3::new(1.0, 0.0, 0.0))
		.with_property("FillTransparency", 0.0f32)
		.with_property("OutlineTransparency", 1.0f32)
}

/// The middle of each of the map's columns on a card at `at`.
fn columns(at: Vec3) -> impl Iterator<Item = Vec3> {
	(0..ALPHAS.len()).map(move |i| at + Vec3::new(i as f32 - 3.5, 0.0, 0.0))
}

/// A Highlight covers a cut-out where its colour map's alpha is over 64 of 255, Occluded and AlwaysOnTop alike, in Neon and at
/// Transparency 0.01 too, and a character's at 0. A character's at 0.005, see-through Glass and the other AlphaModes take it whole.
#[test]
fn a_highlight_covers_a_cut_out_where_its_picture_is() {
	let stage = Stage::new("highlight-cutout");
	let rows = [
		("Occluded", TRANSPARENCY, SMOOTH_PLASTIC, 0.0, OCCLUDED, false, true),
		("AlwaysOnTop", TRANSPARENCY, SMOOTH_PLASTIC, 0.0, ALWAYS_ON_TOP, false, true),
		("Neon", TRANSPARENCY, NEON, 0.0, OCCLUDED, false, true),
		("Transparency 0.01", TRANSPARENCY, SMOOTH_PLASTIC, 0.01, OCCLUDED, false, true),
		("a character's", TRANSPARENCY, SMOOTH_PLASTIC, 0.0, OCCLUDED, true, true),
		("a character's at 0.005", TRANSPARENCY, SMOOTH_PLASTIC, 0.005, OCCLUDED, true, false),
		("Glass at 0.5", TRANSPARENCY, materials::GLASS, 0.5, OCCLUDED, false, false),
		("Overlay", OVERLAY, SMOOTH_PLASTIC, 0.0, OCCLUDED, false, false),
		("TintMask", TINT_MASK, SMOOTH_PLASTIC, 0.0, ALWAYS_ON_TOP, false, false),
	];
	// as the camera stands, and with every card a third of that size on the screen
	for scale in [1.0, 1.0 / 3.0] {
		for (character, rows) in [false, true].map(|character| (character, rows.iter().filter(move |row| row.5 == character))) {
			let mut model = ModelBuilder::new("Cards");
			let mut points = Vec::new();
			if character {
				let root = model.model;
				model.child(root, InstanceBuilder::new("Humanoid"));
			}
			let rows: Vec<_> = rows.collect();
			for (r, &&(_, alpha_mode, material, transparency, depth_mode, ..)) in rows.iter().enumerate() {
				let at = Vec3::new(if r % 2 == 0 { -4.6 } else { 4.6 }, 8.0 - (r / 2) as f32 * 4.0, 0.0);
				let part = stage.card(&mut model, at, alpha_mode, material, transparency);
				model.child(part, highlight(depth_mode));
				points.extend(columns(at));
			}
			let red = stage.red(model, scale, &points);
			for (row, red) in rows.iter().zip(red.chunks(ALPHAS.len())) {
				let expected: Vec<bool> = ALPHAS.iter().map(|&alpha| alpha > 64 || !row.6).collect();
				assert_eq!(red, expected, "{}, scale {scale}: at alpha {ALPHAS:?}", row.0);
			}
		}
	}
}

/// A cut-out without a Highlight hides an Occluded one behind it where its colour map's alpha is 96 of 255 and more, at
/// Transparency 0.01 and in Neon too; one at Transparency 0.1 hides none of it, and an AlwaysOnTop one shows over all of them.
/// (Each card reaches past the box behind it, so that a card that didn't draw shows.)
#[test]
fn a_cut_out_hides_an_occluded_highlight_where_it_covers_half_a_pixel() {
	let stage = Stage::new("highlight-behind-cutout");
	let rows = [
		("Occluded", SMOOTH_PLASTIC, 0.0, OCCLUDED, true),
		("AlwaysOnTop", SMOOTH_PLASTIC, 0.0, ALWAYS_ON_TOP, false),
		("behind Neon", NEON, 0.0, OCCLUDED, true),
		("behind Transparency 0.01", SMOOTH_PLASTIC, 0.01, OCCLUDED, true),
		("behind Transparency 0.1", SMOOTH_PLASTIC, 0.1, OCCLUDED, false),
	];
	let mut model = ModelBuilder::new("Cards");
	let mut points = Vec::new();
	for (r, &(_, material, transparency, depth_mode, _)) in rows.iter().enumerate() {
		let at = Vec3::new(if r % 2 == 0 { -4.6 } else { 4.6 }, 5.0 - (r / 2) as f32 * 4.0, 0.0);
		stage.card(&mut model, at, TRANSPARENCY, material, transparency);
		let behind = model.part(&PartSpec { name: "Behind".into(), cframe: Affine3A::from_translation(at + Vec3::Z), size: Vec3::new(9.0, 2.4, 0.5), color: [120, 170, 220], cast_shadow: false, ..Default::default() });
		model.child(behind, highlight(depth_mode));
		points.extend(columns(at));
		points.push(at + Vec3::new(3.5, 1.35, 0.0));
	}
	let colors = stage.colors(model, 1.0, &points);
	for (row, colors) in rows.iter().zip(colors.chunks(ALPHAS.len() + 1)) {
		let (rim, columns) = colors.split_last().unwrap();
		assert!(rim[0] > 60 && rim[1] > 60, "{}: the card draws beside the box, {rim:?}", row.0);
		let expected: Vec<bool> = ALPHAS.iter().map(|&alpha| alpha < 96 || !row.4).collect();
		assert_eq!(columns.iter().map(|&color| color == [255, 0, 0]).collect::<Vec<_>>(), expected, "{}: at alpha {ALPHAS:?}", row.0);
	}
}

/// The map's alpha alone cuts a cut-out's Highlight: the mesh's vertex alpha doesn't, nor what it hides of another's, and up to 0.01
/// the part's Transparency isn't multiplied in. Under a ResampleMode of Pixelated the Highlight follows the alpha blended between the
/// texels, and what the card hides the squares it shows.
#[test]
fn a_cut_outs_highlight_reads_the_map_s_alpha_alone() {
	let stage = Stage::new("highlight-cutout-alpha");
	let appearance = |map: &str, pixelated: bool| InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", ContentId::from(map)).with_property("AlphaMode", Enum::from_u32(TRANSPARENCY)).with_property("ResampleMode", Enum::from_u32(u32::from(pixelated)));
	// two halves, blended from 3/8 to 5/8 of the way across
	let halves = |name: &str, left: u8, right: u8| stage.picture(name, 4, |x| if x < 2 { left } else { right });
	let (edge, near) = (halves("edge.png", 0, 255), halves("near.png", 64, 65));
	let mut model = ModelBuilder::new("Cards");
	let (mut points, mut expected) = (Vec::new(), Vec::new());
	// each: the mesh, the map, whether it is Pixelated, the Transparency; then where on the card, and whether its Highlight and one
	// behind it show there
	let across = |u: f32| Vec3::new(8.0 * u - 4.0, 0.0, 0.0);
	let all: Vec<_> = columns(Vec3::ZERO).zip(ALPHAS).map(|(at, alpha)| (at, alpha > 64, alpha < 96)).collect();
	for (place, (name, mesh, map, pixelated, transparency, seen)) in [
		("vertex alpha 0", &stage.clear_mesh, &stage.map, false, 0.0, all.clone()),
		("vertex alpha 0 at Transparency 0.01", &stage.clear_mesh, &stage.map, false, 0.01, all),
		("alpha 64.1 and 64.5", &stage.mesh, &near, false, 0.0, vec![(across(0.4), false, true), (across(0.5), true, true)]),
		("alpha 64.1 and 64.5 at Transparency 0.01", &stage.mesh, &near, false, 0.01, vec![(across(0.4), false, true), (across(0.5), true, true)]),
		("a blended edge", &stage.mesh, &edge, false, 0.0, vec![(across(0.41), false, true), (across(0.48), true, false), (across(0.55), true, false)]),
		("a Pixelated edge", &stage.mesh, &edge, true, 0.0, vec![(across(0.41), false, true), (across(0.48), true, true), (across(0.55), true, false)]),
	]
	.into_iter()
	.enumerate()
	{
		for behind in [false, true] {
			let at = Vec3::new(if behind { 4.6 } else { -4.6 }, 9.0 - place as f32 * 3.4, 0.0);
			let card = stage.card_of(&mut model, at, transparency, SMOOTH_PLASTIC, mesh, appearance(map, pixelated));
			let on = if behind { model.part(&PartSpec { name: "Behind".into(), cframe: Affine3A::from_translation(at + Vec3::Z), size: Vec3::new(8.0, 2.4, 0.5), cast_shadow: false, ..Default::default() }) } else { card };
			model.child(on, highlight(OCCLUDED));
			for &(point, own, other) in &seen {
				points.push(at + point);
				expected.push((name, behind, point.x, if behind { other } else { own }));
			}
		}
	}
	let red = stage.red(model, 1.0, &points);
	let shown: Vec<_> = expected.iter().zip(red).map(|(&(name, behind, x, _), red)| (name, behind, x, red)).collect();
	assert_eq!(shown, expected, "the card, whether the Highlight is on a box behind it, studs from its middle, and whether it shows");
}

/// Under a ResampleMode of Pixelated an EditableImage's alpha does nothing in AlphaMode Transparency: Roblox draws the card in one colour
/// at every alpha of the recording (0 and 255 in turn, and the eight below), its Highlight covers all of it in either DepthMode, and it
/// hides all of an Occluded one behind it. Under Default the same picture is cut: its Highlight shows at 65, 80, 95, 96, 128 and 255, and
/// the one behind it at 40, 64, 65, 80 and 95.
#[test]
fn a_pixelated_editable_image_has_no_holes() {
	const RECORDED: [u8; 8] = [40, 64, 65, 80, 95, 96, 128, 255];
	let stage = Stage::new("highlight-cutout-editable");
	std::fs::create_dir_all(stage.state.path().join("editable-images")).unwrap();
	let recorded = stage.picture("editable-images/recorded.png", 8, |x| RECORDED[x]);
	let in_turn = stage.picture("editable-images/in-turn.png", 8, |x| if x % 2 == 0 { 0 } else { 255 });
	let whole = stage.picture("editable-images/whole.png", 8, |_| 255);
	let card = |model: &mut ModelBuilder, at: Vec3, map: &str, pixelated: bool| {
		let resample = Enum::from_u32(u32::from(pixelated));
		let appearance = InstanceBuilder::new("SurfaceAppearance").with_property("ColorMap", ContentId::from(map)).with_property("AlphaMode", Enum::from_u32(TRANSPARENCY)).with_property("ResampleMode", resample);
		stage.card_of(model, at, 0.0, SMOOTH_PLASTIC, &stage.mesh, appearance)
	};

	let mut model = ModelBuilder::new("Plain");
	let places = [Vec3::new(0.0, 4.0, 0.0), Vec3::ZERO, Vec3::new(0.0, -4.0, 0.0)];
	for (at, map) in places.into_iter().zip([&whole, &recorded, &in_turn]) {
		card(&mut model, at, map, true);
	}
	let points: Vec<_> = places.into_iter().flat_map(columns).collect();
	let colors = stage.colors(model, 1.0, &points);
	assert!(colors[0][0] > 60, "the card draws, {:?}", colors[0]);
	// (to a level of 255: the three cards stand at three heights in the light)
	assert!(colors.iter().all(|color| (0..3).all(|channel| color[channel].abs_diff(colors[0][channel]) <= 1)), "one colour at every alpha: {colors:?}");

	for (name, map, pixelated, own, behind) in [
		("Pixelated", &recorded, true, [true; 8], [false; 8]),
		("Pixelated, 0 and 255 in turn", &in_turn, true, [true; 8], [false; 8]),
		("Default", &recorded, false, RECORDED.map(|alpha| alpha > 64), RECORDED.map(|alpha| alpha < 96)),
	] {
		let points: Vec<_> = columns(Vec3::ZERO).collect();
		for depth_mode in [OCCLUDED, ALWAYS_ON_TOP] {
			let mut model = ModelBuilder::new("Own");
			let part = card(&mut model, Vec3::ZERO, map, pixelated);
			model.child(part, highlight(depth_mode));
			assert_eq!(stage.red(model, 1.0, &points), own, "{name}: its own Highlight, DepthMode {depth_mode}");
		}
		let mut model = ModelBuilder::new("Behind");
		card(&mut model, Vec3::ZERO, map, pixelated);
		let back = model.part(&PartSpec { name: "Behind".into(), cframe: Affine3A::from_translation(Vec3::Z), size: Vec3::new(8.0, 2.4, 0.5), cast_shadow: false, ..Default::default() });
		model.child(back, highlight(OCCLUDED));
		assert_eq!(stage.red(model, 1.0, &points), behind, "{name}: a Highlight behind it");
	}
}

/// A MaterialVariant's AlphaMode doesn't cut a Highlight: a Part under one with holes takes it whole, as in Studio
/// (one with a third party's picture, so not among the scripts above).
#[test]
fn a_highlight_covers_a_part_under_a_material_variant_whole() {
	let stage = Stage::new("highlight-variant");
	for depth_mode in [OCCLUDED, ALWAYS_ON_TOP] {
		let mut model = ModelBuilder::new("Variant");
		let root = model.dom.root_ref();
		let variant = InstanceBuilder::new("MaterialVariant").with_name("Holes").with_property("BaseMaterial", Enum::from_u32(SMOOTH_PLASTIC)).with_property("ColorMap", ContentId::from(stage.map.as_str())).with_property("AlphaMode", Enum::from_u32(TRANSPARENCY)).with_property("StudsPerTile", 8.0f32);
		model.child(root, InstanceBuilder::new("MaterialService").with_name("MaterialService").with_child(variant));
		let part = model.part(&PartSpec { name: "Wall".into(), size: Vec3::new(8.0, 3.0, 1.0), material: SMOOTH_PLASTIC, cast_shadow: false, ..Default::default() });
		model.set(part, "MaterialVariant", "Holes");
		model.child(part, highlight(depth_mode));
		let points: Vec<_> = columns(Vec3::ZERO).collect();
		assert_eq!(stage.red(model, 1.0, &points), [true; ALPHAS.len()], "DepthMode {depth_mode}");
	}
}
