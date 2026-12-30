// parity-page: doc-tests area=materials
//! Creator Docs 998990ac, https://create.roblox.com/docs/parts/materials#base-materials
//! and https://create.roblox.com/docs/reference/engine/classes/BasePart#MaterialVariant.
//! https://create.roblox.com/docs/reference/engine/classes/MaterialVariant#BaseMaterial gives the category.
//! Name and material must both match. A match takes precedence over the service override.
//! For the three exceptional saved bases, only the category readback is recorded:
//! studio-automation 3d-surface/audit-variant-bases/2026-12-20-130311-0c7f0c,
//! Studio 0.751.0.7511587. All six client reads gave Plastic for all three.
//! The recording did not verify the maps. The colours here are our own.

use super::*;
use crate::render::recorded_scenes::Shot;

/// The variants saved in one place, 289 studs off: a stud is 4 pixels and a tile of the variant one stud, so a point averages a whole tile wherever Studio starts the
/// texture. The points were fixed before the recordings.
static SAVED_VARIANTS: Shot = Shot::installed("doc-saved-variants", [0.0, 60.0, 291.0], [0.0, 60.0, 0.0], 70.0);

/// The saved variant must reach Plastic by either route. An explicit matching name
/// beats a different override. Give the same name to another base to catch a lookup
/// by name alone, and check a wrong-base override without that second variant.
#[track_caller]
fn loads_on_plastic(saved: &str) {
	let place = || Place::new().variant("Saved", saved, |b| map(b, "ColorMap", RED));
	let pair = || place().variant("Saved", "SmoothPlastic", |b| map(b, "ColorMap", BLUE));
	let scene = place().plate("Plastic", "Saved").scene(flat_light);
	let [variant] = scene.materials.variants.as_slice() else { panic!("expected one saved variant for {saved}") };
	assert_eq!(variant.base_material, material("Plastic"), "loaded category of {saved}");
	assert!(scene.materials.variant(material(saved), "Saved").is_none(), "{saved} still owns Saved");

	let red = painted(RED_PAINT);
	let blue = painted(BLUE_PAINT);
	let white = painted([255; 3]);
	assert!(red[0] > red[2] + 40 && blue[2] > blue[0] + 40 && white[1] > red[1].max(blue[1]) + 40, "controls {red:?} {blue:?} {white:?}");
	let sample = |place: Place, base: &str, name: &str| bench().picture(&place.plate(base, name).scene(flat_light), 0.0).middle();
	alike("named on Plastic", bench().picture(&scene, 0.0).middle(), red, 10);
	alike("wrong base", sample(place().serving("SmoothPlasticName", "Saved"), "SmoothPlastic", "Saved"), white, 2);
	alike("same name, other base", sample(pair(), "SmoothPlastic", "Saved"), blue, 10);
	alike("Plastic override", sample(pair().serving("PlasticName", "Saved"), "Plastic", ""), red, 10);
	let overridden = || pair().variant("Other", "Plastic", |b| map(b, "ColorMap", BLUE)).serving("PlasticName", "Other");
	alike("missing name takes override", sample(overridden(), "Plastic", "Missing"), blue, 10);
	alike("name beats override", sample(overridden(), "Plastic", "Saved"), red, 10);
}

/// Material.Neon (MaterialVariant.BaseMaterial). The named Neon part still glows in the dark in its own colour.
/// Recording: automation/3d-surface/doc-saved-variants/2026-12-24-182326-bbb47e and 2026-12-24-194305-0df128
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn a_saved_neon_variant_colours_plastic_and_leaves_neon_glowing() {
	SAVED_VARIANTS.shows(&[
		([790, 570], [192.6875, 212.0, 222.8125]),
		([890, 570], [192.6875, 212.0, 222.9375]),
		([800, 810], [26.0, 166.25, 255.0]),
		([880, 810], [26.0, 166.9375, 255.0]),
		([1080, 810], [26.0, 167.0, 255.0]),
		([1560, 570], [192.8125, 212.125, 222.8125]),
		([1320, 1050], [205.0, 222.0, 231.0]),
	]);
	loads_on_plastic("Neon");
	let dark = |base: &str, name: &str| {
		let mut place = Place::new().variant("Saved", "Neon", |b| map(b, "ColorMap", RED));
		place.block(base, name, Vec3::ZERO, Vec3::new(4.0, 4.0, 1.0), BLUE_PAINT, 0.0);
		bench().picture(&place.scene(|_| {}), 0.0).middle()
	};
	let glow = dark("Neon", "Saved");
	alike("plain Neon", glow, dark("Neon", ""), 2);
	assert!(glow[2] > 120 && glow[2] > glow[0] + 40, "blue glow: {glow:?}");
	assert_eq!(dark("Plastic", "Saved"), [0; 3]);
}

/// Material.Glass (MaterialVariant.BaseMaterial). A named pane still hides a translucent part and shows a solid one.
/// Recording: automation/3d-surface/doc-saved-variants/2026-12-24-182326-bbb47e and 2026-12-24-194305-0df128
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn a_saved_glass_variant_colours_plastic_and_leaves_glass_see_through() {
	SAVED_VARIANTS.shows(&[
		([1030, 570], [192.875, 212.0625, 222.9375]),
		([1130, 570], [192.8125, 212.0625, 222.9375]),
		([1320, 745], [136.75, 185.0, 194.25]),
		([1320, 840], [177.0, 36.0, 34.3125]),
		([1560, 745], [136.75, 185.0, 196.0]),
		([1560, 840], [177.0, 36.0, 34.5625]),
		([1560, 570], [192.8125, 212.125, 222.8125]),
		([1320, 1050], [205.0, 222.0, 231.0]),
	]);
	loads_on_plastic("Glass");
	let shown = |base: &str, name: &str, behind: Option<f32>| {
		// Use a colour image from the same offline bench as the pane's built-in maps.
		let mut place = Place::new().serving("Use2022MaterialsXml", true).variant("Saved", "Glass", |b| map(b, "ColorMap", MAPS_2022[0].1[0]));
		place.block(base, name, Vec3::ZERO, Vec3::new(4.0, 4.0, 0.2), [255; 3], 0.5);
		if let Some(transparency) = behind {
			place.block("SmoothPlastic", "", Vec3::new(0.0, 0.0, 3.0), Vec3::new(3.0, 3.0, 0.2), [255, 0, 0], transparency);
		}
		listed(Varied::Nothing).picture(&place.scene(flat_light), 0.0).middle()
	};
	let empty = shown("Glass", "Saved", None);
	alike("translucent behind", shown("Glass", "Saved", Some(0.5)), empty, 1);
	let solid = shown("Glass", "Saved", Some(0.0));
	alike("plain Glass", solid, shown("Glass", "", Some(0.0)), 2);
	assert!(solid[0] > empty[0] + 15, "opaque red behind: {solid:?}, empty: {empty:?}");
	assert!(shown("SmoothPlastic", "Saved", Some(0.5))[0] > shown("SmoothPlastic", "Saved", None)[0] + 15);
}

/// Material.ForceField (MaterialVariant.BaseMaterial). A named grey slab still brightens at grazing angles.
/// Recording: automation/3d-surface/doc-saved-variants/2026-12-24-182326-bbb47e and 2026-12-24-194305-0df128
/// (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn a_saved_forcefield_variant_colours_plastic_and_leaves_the_rim_visible() {
	SAVED_VARIANTS.shows(&[
		([1270, 570], [192.8125, 212.125, 222.875]),
		([1370, 570], [192.875, 212.125, 222.8125]),
		([1800, 810], [155.0, 193.3125, 203.0]),
		([1800, 870], [156.0, 195.0, 204.0]),
		([2040, 810], [151.0, 191.0, 202.25]),
		([2040, 870], [156.0, 195.0, 204.0]),
		([1560, 570], [192.8125, 212.125, 222.8125]),
		([1320, 1050], [205.0, 222.0, 231.0]),
	]);
	loads_on_plastic("ForceField");
	let slab = |name: &str, angle: f32| {
		let mut place = Place::new().variant("Saved", "ForceField", |b| map(b, "ColorMap", RED));
		let part = place.block("ForceField", name, Vec3::ZERO, Vec3::new(8.0, 8.0, 0.05), [128; 3], 0.0);
		let frame = cframe(glam::Affine3A::from_rotation_y(angle.to_radians()));
		place.dom.get_by_ref_mut(part).unwrap().properties.insert(rbx_dom_weak::ustr("CFrame"), frame.into());
		bench().picture(&place.scene(|_| {}), 0.0).middle()
	};
	let face = slab("Saved", 0.0);
	let rim = slab("Saved", 80.0);
	alike("plain face", face, slab("", 0.0), 2);
	alike("plain rim", rim, slab("", 80.0), 2);
	assert!(rim[1] > face[1] + 40, "rim {rim:?}, face {face:?}");
}

/// parts/materials: "including various categories of metal, rock, and organic materials."
/// Two examples of each in the same picture. All six have different colour maps in the guide's Current Base
/// table. Only the two metals of these six have metalness maps. Reverse the layout with the lighting unchanged.
#[test]
fn metals_rocks_and_organic_materials_draw_their_own_maps() {
	let mut names = ["Metal", "CorrodedMetal", "Rock", "Granite", "Wood", "Grass"];
	let samples = [(11, 15), (24, 15), (37, 15), (11, 33), (24, 33), (37, 33)];
	let swatch = |name: &str| {
		let index = MAPS_2022.iter().position(|(base, _)| *base == name).unwrap();
		let [r, g, b, _] = stand_in_color(index);
		([r, g, b], painted([r, g, b]))
	};
	let mut colors = names.map(swatch);
	for (i, (_, a)) in colors.iter().enumerate() {
		for (_, b) in &colors[..i] {
			assert!(a.iter().zip(b).any(|(x, y)| (x - y).abs() > 20), "control colours overlap: {a:?}, {b:?}");
		}
	}
	for _ in 0..2 {
		let panel = |light: fn(&mut Environment)| {
			let mut place = Place::new().serving("Use2022MaterialsXml", true);
			for (i, name) in names.iter().enumerate() {
				let at = Vec3::new((1.0 - (i % 3) as f32) * 1.45, if i < 3 { 1.0 } else { -1.0 }, 0.0);
				place.block(name, "", at, Vec3::new(1.3, 1.8, 0.5), [255; 3], 0.0);
			}
			let mut scene = place.scene(light);
			// (the blocks shade each other where they nearly touch, over most of so small a picture, and the plate they are held against stands alone)
			scene.environment.ambient_occlusion_intensity = 0.0;
			scene
		};
		let sky = panel(white_sky);
		let dull = listed(Varied::Nothing).picture(&sky, 0.0);
		let color = listed(Varied::Color).picture(&panel(flat_light), 0.0);
		let metal = listed(Varied::Metalness).picture(&sky, 0.0);
		for ((name, point), (rgb, expected)) in names.into_iter().zip(samples).zip(colors) {
			let shown = color.at(point);
			alike(name, shown, expected, 10);
			// A channel swap shared by the paint and map paths must still fail.
			for (a, b) in [(0, 1), (1, 2), (2, 0)] {
				if rgb[a] != rgb[b] {
					assert_eq!(shown[a].cmp(&shown[b]), rgb[a].cmp(&rgb[b]), "{name}: {shown:?} from {rgb:?}");
				}
			}
			let (before, after) = (dull.at(point), metal.at(point));
			if matches!(name, "Metal" | "CorrodedMetal") {
				assert!(after[1] > before[1] + 20, "{name}: {before:?} to {after:?}");
			} else {
				alike(name, after, before, 2);
			}
		}
		names.reverse();
		colors.reverse();
	}
}

/// MaterialVariant.CustomPhysicalProperties: two variants alike but for it, one light and slippery and one heavy and
/// rough, look the same. Recording: automation/3d-surface/doc-saved-variants/2026-12-24-182326-bbb47e and
/// 2026-12-24-194305-0df128 (studio-automation), the first read. Needs Roblox's default sky from an install.
#[test]
fn custom_physical_properties_leave_a_variants_look_alone() {
	SAVED_VARIANTS.shows(&[
		([790, 1050], [192.5, 212.0, 222.9375]),
		([840, 1050], [192.5625, 212.0, 223.0]),
		([890, 1050], [192.6875, 212.0, 223.0]),
		([1030, 1050], [192.5625, 212.0, 222.9375]),
		([1080, 1050], [192.6875, 212.0625, 222.9375]),
		([1130, 1050], [192.75, 212.0625, 222.875]),
	]);
}
