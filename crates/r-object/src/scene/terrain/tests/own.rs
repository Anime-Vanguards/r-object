//! How r-object itself keeps and draws a Terrain, where the docs state nothing: these are not cases of the parity page.

use super::*;
use crate::studio::mcp::base64_encode as base64;
use crate::render::materials::terrain_look;

/// Triangles are counter-clockwise seen from outside, the renderer's front (r-object-mesh), and their normals point out: a
/// block's faces away from its middle, a pool's water up into the air.
#[test]
fn surfaces_face_out() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::ZERO, IVec3::splat(2), full(ROCK));
	let block = triangles(terrain_parts(&drawn(&voxels, vec![]), "Terrain"));
	assert!(!block.is_empty());
	for ([a, b, c], normal) in &block {
		let facing = (*b - *a).cross(*c - *a);
		let out = (*a + *b + *c) / 3.0 - Vec3::splat(6.0);
		assert!(facing.dot(out) > 0.0 && normal.dot(out) > 0.0, "{a} {b} {c}: winding {facing}, normal {normal}");
	}
	let still = drawn(&pool(), vec![("WaterWaveSize", 0.0f32.into())]);
	let water = triangles(terrain_parts(&still, WATER_SUFFIX));
	let tops: Vec<_> = water.iter().filter(|([a, b, c], _)| [a, b, c].iter().all(|p| (p.y - 8.0).abs() < 1e-3)).collect();
	assert!(!tops.is_empty(), "no flat water top");
	for ([a, b, c], normal) in tops {
		assert!((*b - *a).cross(*c - *a).y > 0.0 && normal.y > 0.0, "{a} {b} {c}: normal {normal}");
	}
}

/// The voxel format round-trips: cells, liquid occupancy and slot entries.
#[test]
fn voxels_round_trip() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::new(-20, -1, 3), IVec3::new(5, 2, 40), Cell { slot: 7, solid: 200, liquid: 30 });
	voxels.slots.push(SlotEntry { slot: 30, base: 896, color: [1, 2, 3], cleared: false, variant: "Mossy".into() });
	voxels.slots.push(SlotEntry { slot: 31, base: 1280, color: [0, 0, 0], cleared: true, variant: String::new() });
	assert_eq!(Voxels::decode(&voxels.encode()).unwrap(), voxels);
	assert!(Voxels::decode(b"RTV1").is_err());
}

/// Solid terrain under water is drawn (seen through it), and the water's underside lies inside it.
#[test]
fn water_shows_the_floor() {
	let scene = drawn(&pool(), vec![]);
	let floor = solid(&scene);
	assert!(floor.iter().any(|(p, _)| p.x.abs() < 4.0 && p.z.abs() < 4.0 && (p.y - 2.0).abs() < 1.3), "the pool's floor at y 2, give or take the Rock's own bumps");
	let water = vertices(terrain_parts(&scene, WATER_SUFFIX));
	// the pool's water cells span x and z -24 to 28: inside its walls, water is drawn only at its top
	let inside = |stud: f32| (-20.0..24.0).contains(&stud);
	assert!(water.iter().all(|(p, _)| p.y > 4.0 - 1e-3 || p.y < 0.0 || !inside(p.x) || !inside(p.z)), "water drawn on the floor");
}

/// A block one step west of the origin. Four rows of Grass, then Rock and a pool.
fn saved_place() -> Document {
	let mut grid = vec![1, 5];
	grid.extend([255, 0, 0].repeat(4));
	grid.extend([128 | 2, 127, 128 | 64 | 8, 170, 63, 128 | 1, 63]);
	grid.extend([128, 255].repeat(127));
	let xml = format!(r#"<roblox version="4"><Item class="Workspace"><Item class="Terrain"><Properties>
		<BinaryString name="SmoothGrid">{}</BinaryString><bool name="Decoration">true</bool>
		</Properties></Item></Item><Item class="MaterialService"><Properties>
		<bool name="Use2022Materials">true</bool></Properties></Item></roblox>"#, base64(&grid));
	crate::scene::load::read_bytes(xml.as_bytes()).unwrap()
}

/// Compare every part, including its mesh and materials, apart from the two files' instance IDs.
fn same_draw(scene: &Scene, expected: &Scene) {
	assert_eq!(scene.parts.len(), expected.parts.len());
	for (actual, wanted) in scene.parts.iter().zip(&expected.parts) {
		let mut part = Part::clone(actual);
		part.referent = wanted.referent;
		assert!(part == **wanted, "{}", part.path);
	}
}

#[test]
fn smooth_grid_draws_the_same_surfaces_water_and_grass_as_a_recording() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::new(-32, 0, 0), IVec3::new(-1, 0, 3), full(GRASS));
	fill(&mut voxels, IVec3::new(-32, 0, 4), IVec3::new(-1, 0, 5), Cell { slot: ROCK, solid: 170, liquid: 0 });
	fill(&mut voxels, IVec3::new(-32, 0, 6), IVec3::new(-1, 0, 7), full(WATER_SLOT));
	let mut recorded = drawn(&voxels, vec![("Decoration", true.into())]);
	let xml = saved_place();
	let mut bytes = Vec::new();
	rbx_binary::to_writer(&mut bytes, &xml.dom, xml.dom.root().children()).unwrap();
	let binary = crate::scene::load::read_bytes(&bytes).unwrap();
	for document in [&xml, &binary] {
		let mut scene = extract(document);
		assert!(scene.terrain.is_some(), "{:?}", scene.warnings);
		assert!(!scene.warnings.iter().any(|message| message.contains(SMOOTH_GRID)));
		for time in [0.0, 0.75] {
			advance(&mut scene, time);
			advance(&mut recorded, time);
			for suffix in ["Terrain", WATER_SUFFIX, GRASS_SUFFIX] {
				assert!(terrain_parts(&scene, suffix).next().is_some(), "{suffix}");
			}
			same_draw(&scene, &recorded);
		}
	}
}

#[test]
fn playback_replaces_and_clears_the_saved_grid() {
	let mut document = saved_place();
	let before = extract(&document);
	assert!(!before.parts.is_empty());
	for voxels in [meadow(ROCK), Voxels::default()] {
		let json = serde_json::json!({"time": 1.0, "actions": [{"at": 0.5, "target": "Workspace.Terrain", "set": {"RVoxels": base64(&voxels.encode())}}]});
		let playback: crate::scene::playback::Playback = serde_json::from_value(json).unwrap();
		let resolved = playback.resolve(&document).unwrap();
		let undo = resolved.apply_state(&mut document).unwrap();
		let mut scene = extract(&document);
		resolved.apply_history(&document, &mut scene);
		undo.restore(&mut document);
		same_draw(&scene, &drawn(&voxels, vec![("Decoration", true.into())]));
		same_draw(&extract(&document), &before);
	}
}

#[test]
fn smooth_grid_empty_is_quiet_and_broken_is_named_as_not_drawn() {
	let air = [vec![1, 5], vec![0; 12], [128, 255].repeat(128)].concat();
	for (bytes, broken) in [
		(None, false),
		(Some(vec![]), false),
		(Some(vec![1, 5]), false),
		(Some(air), false),
		(Some(vec![1, 6]), true),
		(Some(vec![1, 5, 0, 9]), true),
	] {
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let workspace = dom.insert(dom.root_ref(), InstanceBuilder::new("Workspace"));
		let mut terrain = InstanceBuilder::new("Terrain");
		if let Some(bytes) = bytes {
			terrain = terrain.with_property(SMOOTH_GRID, Variant::BinaryString(bytes.into()));
		}
		dom.insert(workspace, terrain);
		let scene = extract(&Document::new(dom));
		assert_eq!(scene.warnings.iter().any(|warning| warning.contains("SmoothGrid")), broken, "{:?}", scene.warnings);
		assert!(scene.terrain.is_none() && scene.parts.is_empty());
	}
}

/// A recording has no Workspace: its Terrain sits at the top of the scene, the wind on it.
#[test]
fn a_recordings_terrain_is_drawn() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	dom.insert(
		root,
		InstanceBuilder::new("Terrain")
			.with_name("Terrain")
			.with_property(VOXELS, Variant::BinaryString(meadow(GRASS).encode().into()))
			.with_property("Decoration", true)
			.with_property("GlobalWind", Vector3::new(30.0, 0.0, 0.0)),
	);
	let scene = extract(&Document::new(dom));
	assert!(!solid(&scene).is_empty() && !blades(&scene).is_empty());
	assert_eq!(scene.terrain.as_ref().unwrap().look.wind, Vec3::new(30.0, 0.0, 0.0));
}

#[test]
fn base64_reads_back() {
	for bytes in [&b""[..], b"R", b"RT", b"RTV", b"RTV1\x00\xff\x10"] {
		assert_eq!(unbase64(base64(bytes).as_bytes()).as_deref(), Some(bytes), "{bytes:?}");
	}
}

/// A recording's later changes to its Terrain (r-engine writes them as playback actions on the root Terrain, the voxels as base64)
/// are drawn from the moment they happen.
#[test]
fn a_playback_action_changes_the_terrain() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	dom.insert(root, InstanceBuilder::new("Terrain").with_name("Terrain").with_property(VOXELS, Variant::BinaryString(meadow(ROCK).encode().into())));
	let mut document = Document::new(dom);
	let wider = pool();
	let json = serde_json::json!({"time": 1.0, "actions": [{"at": 0.5, "target": "Terrain", "set": {"RVoxels": base64(&wider.encode()), "WaterTransparency": 0.9}}]});
	let playback: crate::scene::playback::Playback = serde_json::from_value(json).expect("a playback");
	let resolved = playback.resolve(&document).expect("resolved");
	let undo = resolved.apply_state(&mut document).expect("its state");
	let mut scene = extract(&document);
	resolved.apply_history(&document, &mut scene);
	undo.restore(&mut document);
	let water: Vec<&Part> = terrain_parts(&scene, WATER_SUFFIX).collect();
	assert!(!water.is_empty() && water.iter().all(|part| part.transparency == 0.9), "{:?}", scene.warnings);
}

/// A material's colour a script sets while a recording runs (r-engine writes the Terrain's MaterialColors as base64) tints the
/// material from then on; text that holds no colours is refused, and the message says what is taken.
#[test]
fn a_playback_action_changes_a_material_color() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::ZERO, IVec3::splat(1), full(ROCK));
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	dom.insert(
		root,
		InstanceBuilder::new("Terrain")
			.with_name("Terrain")
			.with_property(VOXELS, Variant::BinaryString(voxels.encode().into()))
			.with_property("MaterialColors", Variant::MaterialColors(MaterialColors::new())),
	);
	let mut document = Document::new(dom);
	let playback = |colors: &str| -> crate::scene::playback::Playback {
		serde_json::from_value(serde_json::json!({"time": 1.0, "actions": [{"at": 0.5, "target": "Terrain", "set": {"MaterialColors": colors}}]})).expect("a playback")
	};
	let mut colors = MaterialColors::new();
	colors.set_color(TerrainMaterials::Rock, Color3uint8::new(200, 20, 20));
	let tinted = playback(&base64(&colors.encode()));
	let resolved = tinted.resolve(&document).expect("resolved");
	let undo = resolved.apply_state(&mut document).expect("its state");
	let points = solid(&extract(&document));
	undo.restore(&mut document);
	assert!(!points.is_empty() && points.iter().all(|(_, color)| color[..3] == [200, 20, 20]), "{:?}", &points[..points.len().min(3)]);
	let refused = playback("AAAA").resolve(&document).and_then(|resolved| resolved.apply_state(&mut document).map(|_| ())).expect_err("no colours");
	assert!(format!("{refused:#}").contains("\"AAAA\" is not a MaterialColors (its bytes as base64)"), "{refused:#}");
}

/// A default slot shows its own material (the renderer's built-in maps, those the Materials guide lists) in its MaterialColors
/// tint, each chunk's centre a whole number of studs from the world's. A configured slot takes the same mapping with its own base and
/// tint.
#[test]
fn default_slots_show_their_materials() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::ZERO, IVec3::splat(1), full(ROCK));
	fill(&mut voxels, IVec3::new(10, 0, 0), IVec3::new(11, 1, 1), full(40));
	voxels.slots.push(SlotEntry { slot: 40, base: 1280, color: [190, 90, 60], cleared: false, variant: String::new() });
	let scene = drawn(&voxels, vec![]);
	let parts: Vec<&Part> = terrain_parts(&scene, "Terrain").collect();
	let rock: Vec<&&Part> = parts.iter().filter(|part| part.material == 896).collect();
	assert!(!rock.is_empty() && rock.iter().all(|part| part.material_variant.is_empty()), "the rock is drawn as Rock");
	let custom: Vec<&&Part> = parts.iter().filter(|part| part.material == 1280).collect();
	let looks: std::collections::BTreeSet<&str> = custom.iter().map(|part| part.material_variant.as_str()).collect();
	assert_eq!(looks, std::collections::BTreeSet::from([0, 1, 2].map(|face| terrain_look(1280, face))), "the custom slot is drawn as Grass, its top, sides and bottom");
	assert_eq!(rock.len() + custom.len(), parts.len());
	for part in &parts {
		let centre = Vec3::from(part.cframe.translation);
		assert_eq!(centre.round(), centre);
	}
	assert!(solid(&scene).iter().all(|(p, color)| color[..3] == if p.x < 20.0 { [102, 108, 111] } else { [190, 90, 60] }));
}

/// A block of Pavement shows its material's own maps of the sides at the corners that face out (studio-automation
/// not-emulated/terrain-Pavement: moss in the joints of the walls), and its top's at those that face up by 0.4 or down by 0.6 and more
/// (fl-terrain/r4c, a ball of it from above and below). A triangle mixes its three corners, so those that hang over have both where they
/// meet the walls, and so has one that slopes up: a corner's way is that of the triangles around it, and one of the block's four upper ones,
/// where both triangles of either wall meet and one of its top, faces up by only 0.2. Concrete, for which the guide lists one set, has one
/// look all over, and a place without the 2022 materials shows none of these.
#[test]
fn walls_show_their_materials_side() {
	let block = |material: &str, use_2022: bool| {
		let slot = DEFAULT_MATERIALS.iter().position(|name| *name == material).unwrap() as u8 + 2;
		let mut voxels = Voxels::default();
		fill(&mut voxels, IVec3::new(4, 4, 4), IVec3::new(9, 4, 9), full(slot));
		let mut document = place(&voxels, vec![], Vec3::ZERO);
		let service = document.material_service.expect("a MaterialService");
		document.dom.get_by_ref_mut(service).unwrap().properties.insert(rbx_dom_weak::ustr("Use2022Materials"), Variant::Bool(use_2022));
		extract(&document)
	};
	let up = |scene: &Scene, look: &str| -> Vec<f32> { triangles(terrain_parts(scene, "Terrain").filter(|part| part.material_variant == look)).iter().map(|(_, normal)| normal.normalize().y).collect() };
	let (top, side) = (terrain_look(836, 0), terrain_look(836, 1));
	let pavement = block("Pavement", true);
	// (which of the vertices whose material a layer draws face out: mesh.wgsl TERRAIN_KIND, scene::terrain::surface `faced`)
	let outward = |look: &str| -> Vec<bool> {
		let mut out = Vec::new();
		for part in terrain_parts(&pavement, "Terrain").filter(|part| part.material_variant == look) {
			let Geometry::Collision { mesh, .. } = &part.geometry else { panic!("a terrain mesh") };
			let ways = mesh.corners.iter().map(|(_, codes)| codes[..3].iter().sum::<f32>() as u32 / 256);
			out.extend(ways.filter(|way| !matches!(way / 18, 1 | 2)).map(|way| matches!(way % 18, 0 | 2 | 3 | 5 | 14..=17)));
		}
		out
	};
	let (tops, sides) = (outward(top), outward(side));
	assert!(sides.len() > 40 && sides.iter().all(|out| *out) && tops.len() > 40 && !tops.contains(&true), "{} corners of the sides' maps, {} of the top's", sides.len(), tops.len());
	let walls = up(&pavement, side);
	assert!(walls.iter().any(|y| y.abs() < 0.1) && walls.iter().filter(|y| **y > 0.1).count() == 1 && walls.iter().all(|y| *y < 0.85), "the sides' maps: {walls:?}");
	let rest = up(&pavement, top);
	assert!(rest.iter().any(|y| *y > 0.99) && rest.iter().any(|y| *y > 0.5 && *y < 0.95) && rest.iter().any(|y| *y < -0.99), "the top's: {rest:?}");
	assert!(terrain_parts(&block("Concrete", true), "Terrain").all(|part| part.material_variant.is_empty()));
	assert!(terrain_parts(&block("Pavement", false), "Terrain").all(|part| part.material_variant != top && part.material_variant != side));
}

/// Each variant brings its own face details. An earlier variant cannot supply a missing face,
/// even if both have the same name and base material.
#[test]
fn replacing_a_variant_replaces_its_terrain_details() {
	use rbx_dom_weak::types::Enum;

	let variant = |base| InstanceBuilder::new("MaterialVariant").with_name("Stone").with_property("BaseMaterial", Enum::from_u32(base));
	let detail = |face, tile: f32| InstanceBuilder::new("TerrainDetail").with_property("Face", Enum::from_u32(face)).with_property("StudsPerTile", tile);
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::splat(2), IVec3::splat(5), full(40));
	voxels.slots.push(SlotEntry { slot: 40, base: 896, color: [90, 110, 150], cleared: false, variant: "Stone".into() });
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	dom.insert(root, InstanceBuilder::new("Terrain").with_name("Terrain").with_property(VOXELS, Variant::BinaryString(voxels.encode().into())));
	let service = dom.insert(root, InstanceBuilder::new("MaterialService"));
	dom.insert(service, variant(896).with_child(detail(0, 2.0)).with_child(detail(1, 3.0)));
	dom.insert(service, variant(1296).with_child(detail(1, 7.0)));
	dom.insert(service, variant(896).with_child(detail(0, 5.0)).with_child(detail(0, 6.0)));
	let document = Document::new(dom);
	let scene = extract(&document);
	let top = detail_name("Stone", 0);
	let side = detail_name("Stone", 1);
	for materials in [&scene.materials, &crate::scene::extract::materials(&document)] {
		assert_eq!(materials.variant(896, &top).unwrap().studs_per_tile, 5.0);
		assert!(materials.variant(896, &side).is_none());
		assert_eq!(materials.variant(1296, &side).unwrap().studs_per_tile, 7.0);
	}
	let shown: std::collections::BTreeSet<_> = terrain_parts(&scene, "Terrain").map(|part| part.material_variant.as_str()).collect();
	assert_eq!(shown, std::collections::BTreeSet::from([top.as_str(), "Stone"]));
}

/// Two adjacent slots with the same base retain separate tints, even after one loses its variant or is cleared.
#[test]
fn adjacent_slots_keep_their_own_tints() {
	let mut voxels = Voxels::default();
	voxels.set(IVec3::splat(1), full(40));
	voxels.set(IVec3::splat(1) + IVec3::X, full(41));
	voxels.slots.push(SlotEntry { slot: 40, base: 896, color: [255, 0, 0], cleared: false, variant: String::new() });
	voxels.slots.push(SlotEntry { slot: 41, base: 896, color: [0, 0, 255], cleared: false, variant: "Removed".into() });
	for cleared in [false, true] {
		voxels.slots[1].cleared = cleared;
		let scene = drawn(&voxels, vec![]);
		let parts: Vec<_> = terrain_parts(&scene, "Terrain").collect();
		// (the vertices they share are the first slot's or the missing one's, and the other is drawn over them)
		assert_eq!(parts.len(), 3);
		let right = if cleared { (SMOOTH_PLASTIC, INVALID) } else { (896, [0, 0, 255]) };
		for (material, [r, g, b]) in [(896, [255, 0, 0]), right] {
			assert!(parts.iter().any(|part| {
				let Geometry::Collision { mesh, .. } = &part.geometry else { return false };
				part.material == material && part.material_variant.is_empty() && !mesh.indices.is_empty() && vertices([*part].into_iter()).iter().all(|(_, color)| *color == [r, g, b, 255])
			}), "material {material}, tint {r} {g} {b}, cleared {cleared}");
		}
	}
}

/// A single grass cell at a chunk corner, surrounded by equally full sand cells. Its four vertices are shared with sand.
#[test]
fn grass_grows_on_its_own_face_at_a_material_boundary() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::new(15, 0, 15), IVec3::new(17, 0, 17), full(SAND));
	voxels.set(IVec3::new(16, 0, 16), full(40));
	voxels.slots.push(SlotEntry { slot: 40, base: 1280, color: [0, 255, 0], cleared: false, variant: String::new() });
	let grass = blades(&drawn(&voxels, vec![("Decoration", Variant::Bool(true))]));
	// Two flat triangles, each eight square studs. Dropping either one loses half the blades.
	let [_, _, per_stud2] = grown(0.7);
	assert!((grass.len() as f32 / 3.0 - 16.0 * per_stud2).abs() < 2.0, "{} blades", grass.len() / 3);
	for blade in grass.chunks_exact(3) {
		let foot = (blade[0].0 + blade[1].0) * 0.5;
		assert!((64.0..=68.0).contains(&foot.x) && (64.0..=68.0).contains(&foot.z), "{foot}");
		assert!(blade.iter().all(|(_, [r, g, b, _])| *r == 0 && *g > 0 && *b == 0));
	}
}

/// All four corners have a more occupied Grass neighbour. The two triangles still belong to Rock.
#[test]
fn grass_stays_off_a_rock_cell_among_full_grass_cells() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::new(-17, 0, -17), IVec3::new(-15, 0, -15), full(GRASS));
	voxels.set(IVec3::new(-16, 0, -16), Cell { solid: 192, ..full(ROCK) });
	let grass = blades(&drawn(&voxels, vec![("Decoration", Variant::Bool(true))]));
	assert!(!grass.is_empty());
	for blade in grass.chunks_exact(3) {
		let foot = (blade[0].0 + blade[1].0) * 0.5;
		assert!(foot.x <= -64.0 || foot.x >= -60.0 || foot.z <= -64.0 || foot.z >= -60.0, "{foot}");
	}
}

/// Ground of three materials: one that lies over a second on some triangles and over a third on others is two parts, and the renderer keeps
/// a mesh by its key, so no two parts share one.
#[test]
fn a_chunks_parts_have_meshes_of_their_own() {
	let mut voxels = Voxels::default();
	for x in 1..13 {
		for z in 1..13 {
			voxels.set(IVec3::new(x, 0, z), full([GRASS, SAND, ROCK][(hash_of((x, z)) % 3) as usize]));
		}
	}
	let scene = drawn(&voxels, vec![]);
	let over: Vec<(u32, u64)> = terrain_parts(&scene, "Terrain")
		.filter_map(|part| match &part.geometry {
			Geometry::Collision { mesh, key, .. } if mesh.over => Some((part.material, *key)),
			_ => None,
		})
		.collect();
	assert!(over.iter().enumerate().any(|(index, (material, _))| over[..index].iter().any(|(other, _)| other == material)), "a material second here and third there: {over:?}");
	let keys: std::collections::BTreeSet<u64> = over.iter().map(|(_, key)| *key).collect();
	assert_eq!(keys.len(), over.len(), "{over:?}");
}

/// Two full cells of two default materials side by side: the vertices they share take the lower slot of the two (Grass), so Sand gives
/// way to it over its own cell from x 0 to 4, and is nowhere on the Grass cell (4 to 8).
#[test]
fn materials_meet_where_their_cells_do() {
	let mut voxels = Voxels::default();
	fill(&mut voxels, IVec3::ZERO, IVec3::ZERO, full(SAND));
	fill(&mut voxels, IVec3::X, IVec3::X, full(GRASS));
	let scene = drawn(&voxels, vec![]);
	let tops = |material: u32| -> Vec<f32> {
		triangles(terrain_parts(&scene, "Terrain").filter(|part| part.material == material))
			.iter()
			.filter(|(_, normal)| normal.normalize().y > 0.9)
			.map(|([a, b, c], _)| (a.x + b.x + c.x) / 3.0)
			.collect()
	};
	let (sand, grass) = (tops(1296), tops(1280));
	assert!(!sand.is_empty() && sand.iter().all(|x| *x < 4.0), "Sand's top: {sand:?}");
	assert!(grass.iter().any(|x| *x < 4.0) && grass.iter().any(|x| *x > 4.0), "Grass's top: {grass:?}");
}

/// A recording has no Workspace: r-engine writes the run's Terrain at its root, with the wind on it. A playback gives such a
/// document an empty Workspace.Terrain to hold its Clouds (load::Document::give_lighting); the run's Terrain is still the one drawn,
/// in the wind its recorder wrote.
#[test]
fn a_recordings_terrain_is_drawn_under_a_playback() {
	let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
	let root = dom.root_ref();
	let terrain = InstanceBuilder::new("Terrain")
		.with_name("Terrain")
		.with_property(VOXELS, Variant::BinaryString(meadow(GRASS).encode().into()))
		.with_property("Decoration", true)
		.with_property("GlobalWind", Vector3::new(30.0, 0.0, 0.0));
	dom.insert(root, terrain);
	let mut document = Document::new(dom);
	document.give_lighting(None);
	let scene = extract(&document);
	assert!(!solid(&scene).is_empty(), "the run's terrain is drawn: {:?}", scene.warnings);
	assert_eq!(scene.terrain.as_ref().unwrap().look.wind, Vec3::new(30.0, 0.0, 0.0));
}

/// Without the 2022 materials a default slot, one a place set again and a custom slot show the older pictures, in the slot's colour
/// ([`super::old_materials`]); a MaterialVariant's slot keeps its own.
#[test]
fn a_place_without_the_2022_materials_shows_its_older_terrain_materials() {
	use rbx_dom_weak::types::Enum;

	let mut voxels = Voxels::default();
	for (x, slot) in [(0, 2), (10, 6), (20, 40), (30, 41)] {
		fill(&mut voxels, IVec3::new(x, 0, 0), IVec3::new(x + 1, 1, 1), full(slot));
	}
	let entry = |slot, base, variant: &str| SlotEntry { slot, base, color: [255, 0, 0], cleared: false, variant: variant.into() };
	voxels.slots = vec![entry(6, 1296, ""), entry(40, 1280, ""), entry(41, 1280, "Lawn")];
	let shown = |use_2022: bool| {
		let mut document = place(&voxels, vec![], Vec3::ZERO);
		let service = document.material_service.expect("a MaterialService");
		document.dom.get_by_ref_mut(service).unwrap().properties.insert(rbx_dom_weak::ustr("Use2022Materials"), Variant::Bool(use_2022));
		document.dom.insert(service, InstanceBuilder::new("MaterialVariant").with_name("Lawn").with_property("BaseMaterial", Enum::from_u32(1280)));
		let scene = extract(&document);
		// (each fill is in parts of its own: by where it starts at)
		[0.0, 40.0, 80.0, 120.0].map(|x| {
			let mut maps: Vec<(Option<String>, f32)> = Vec::new();
			let mut color = Vec3::ZERO;
			for part in terrain_parts(&scene, "Terrain").filter(|part| (x - 4.0..x + 12.0).contains(&vertices([*part].into_iter())[0].0.x)) {
				let variant = scene.materials.variant(part.material, &part.material_variant);
				maps.push((variant.and_then(|variant| variant.color_map.clone()), variant.map_or(0.0, |variant| variant.studs_per_tile)));
				color = part.color;
			}
			// (a fill in several chunks has parts in each)
			maps.sort_by(|a, b| a.partial_cmp(b).unwrap());
			maps.dedup();
			(maps, color)
		})
	};
	let id = |id: u64, studs: f32| (Some(format!("rbxassetid://{id}")), studs);
	let grass = vec![id(7547307376, 16.84), id(7547621556, 21.05), id(7551927733, 9.3)];
	let [plain, sand, red, lawn] = shown(false);
	assert_eq!(plain, (grass.clone(), Vec3::new(106.0, 127.0, 63.0) / 255.0));
	// (its bottom is as its top)
	assert_eq!(sand, (vec![id(7546658461, 16.84), id(7547635114, 16.84)], Vec3::X));
	assert_eq!(red, (grass, Vec3::X));
	let modern = shown(true);
	let colors = [Vec3::new(106.0, 127.0, 63.0) / 255.0, Vec3::X, Vec3::X, Vec3::X];
	assert!(modern.iter().zip(colors).all(|((maps, color), wanted)| maps.iter().all(|(map, _)| map.is_none()) && *color == wanted), "{modern:?}");
	assert_eq!(lawn, modern[3], "a variant's slot");
}

/// The older pictures change where Studio changes them: the top one is where the surface points up by more than 0.4, the bottom one
/// where it points down by more than 0.6 (measured on balls of four materials, studio-public-api old-terrain). Each vertex shows its own.
#[test]
fn an_older_terrain_material_changes_its_picture_by_the_slope() {
	let mut voxels = Voxels::default();
	for x in -10..10 {
		for y in -10..10 {
			for z in -10..10 {
				let away = (IVec3::new(x, y, z).as_vec3() + 0.5).length();
				let solid = ((8.5 - away).clamp(0.0, 1.0) * 255.0) as u8;
				if solid > 0 {
					voxels.set(IVec3::new(x, y, z), Cell { slot: 2, solid, liquid: 0 });
				}
			}
		}
	}
	let mut document = place(&voxels, vec![], Vec3::ZERO);
	let service = document.material_service.expect("a MaterialService");
	document.dom.get_by_ref_mut(service).unwrap().properties.insert(rbx_dom_weak::ustr("Use2022Materials"), Variant::Bool(false));
	let scene = extract(&document);
	let (mut seen, mut bytes) = ([0; 3], std::collections::BTreeSet::new());
	for part in terrain_parts(&scene, "Terrain") {
		let studs = scene.materials.variant(part.material, &part.material_variant).expect("a picture").studs_per_tile;
		let face = [16.84, 21.05, 9.3].iter().position(|other| *other == studs).unwrap();
		let Geometry::Collision { mesh, .. } = &part.geometry else { panic!("a terrain mesh") };
		for (normal, (_, codes)) in mesh.normals.iter().zip(&mesh.corners) {
			// (a vertex of another picture's, or of this one's own: mesh.wgsl TERRAIN_KIND)
			let code = codes[..3].iter().sum::<f32>() as u32;
			if matches!(code / (256 * 18), 1 | 2) {
				continue;
			}
			bytes.insert(code % 256);
			let up = Vec3::from(*normal).normalize().y;
			assert!([up > 0.399, (-0.601..=0.401).contains(&up), up < -0.599][face], "a vertex that points up by {up} shows picture {face}");
			seen[face] += 1;
		}
	}
	assert!(seen.iter().all(|&count| count > 50), "{seen:?}");
	assert!(bytes.len() > 100, "each vertex has a byte of its own, which moves its picture: {bytes:?}");
}
