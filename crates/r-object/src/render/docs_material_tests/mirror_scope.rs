use super::*;

// Regression control for the custom-map fix. Keep the existing built-in mask
// even when the environment specular is off. This is not a Studio measurement.
// (2022 Metal, not CeramicTiles, which shows no Reflectance: materials::NO_REFLECTANCE.)
#[test]
fn the_custom_mirror_rule_leaves_builtin_metal_masks_alone() {
	let draw = |map, reflectance: f32| {
		let mut place = Place::new().serving("Use2022MaterialsXml", true);
		let part = place.block("Metal", "", Vec3::ZERO, Vec3::new(4.0, 4.0, 1.0), [255; 3], 0.0);
		place
			.dom
			.get_by_ref_mut(part)
			.unwrap()
			.properties
			.insert(rbx_dom_weak::ustr("Reflectance"), reflectance.into());
		// With the sun and sky lighting off, the mirror shows the black sky over the lit grey paint.
		listed(map).picture(&place.scene(flat_light), 0.0).middle()
	};
	let mirror = draw(Varied::Nothing, 1.0);
	let bare = draw(Varied::Metalness, 0.0);
	let masked = draw(Varied::Metalness, 1.0);
	assert!(
		bare[1] > mirror[1] + 30,
		"the black sky must be visible without the metal mask: {bare:?}, {mirror:?}"
	);
	assert_eq!(masked, bare, "the built-in white mask still blocks the mirror");
}
