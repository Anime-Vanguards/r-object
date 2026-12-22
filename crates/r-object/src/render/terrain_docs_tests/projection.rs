use super::*;

/// Extending the same slot elsewhere changes its mesh bounds. Its stripes stay put on the unchanged cells.
#[test]
fn extending_terrain_keeps_the_texture_in_place() {
	let studio = Studio::without_an_install("terrain-extend");
	let map = halves(&studio, "stripes.dds", [0, 0, 0, 255], [255; 4]);
	let stripes = |width| {
		let mut voxels = block(SLOT, IVec3::new(width, 6, 6));
		voxels.slots.push(SlotEntry {
			slot: SLOT,
			base: ROCK,
			color: [255; 3],
			cleared: false,
			variant: "Stripes".into(),
		});
		let material = variant("Stripes", ROCK)
			.with_property("ColorMap", map.clone())
			.with_property("StudsPerTile", 8.0f32)
			.with_property("MaterialPattern", Enum::from_u32(0));
		let scene = place(&voxels, &[], &[], vec![material], daylight);
		let pixels = top(&studio, &scene, 8.0);
		// Half a tile apart, each halfway across a stripe.
		[SIDE / 4, SIDE * 3 / 4].map(|x| hue(pixels[SIDE * (SIDE / 2) + x]))
	};
	let before = stripes(6);
	assert!(before.contains(&"white") && before.contains(&"black"), "{before:?}");
	assert_eq!(stripes(8), before);
}
