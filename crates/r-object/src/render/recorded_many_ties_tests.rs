// parity-page: measured-rules group="See-through parts at one place, many in view"
//! Which of two see-through parts on one centre a Roblox client draws over the other when many see-through things are in view, against
//! recordings of our own automation tool (at identity 2 and graphics quality level 21): `recorded_many_ties.txt`, 19 scenes
//! of 32 to 65 things from two or three cameras, in two sessions each that agree in every pair. Of each pair the smaller part is red and
//! the other blue; the odd pairs have the blue one made last, the even ones the red.

use std::fmt::Debug;
use std::str::FromStr;
use std::sync::Arc;

use glam::{Affine3A, Mat3, Vec3};
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{ContentId, Enum, NumberRange};

use super::blend_order::{Listed, Listing, Thing};
use super::camera::CameraSpec;
use super::culling::Frustum;
use super::docs_parts_tests::view;
use super::documented_tests::{Studio, daylight, lit};
use super::fixture_state::{FixtureState, file_uri};
use super::materials::{GLASS, SMOOTH_PLASTIC};
use super::vfx_docs_tests::constant;
use super::{ViewImage, ViewRequest};
use crate::lod::{box_distance, world_box};
use crate::scene::build::{ModelBuilder, PartSpec};

/// The size the recordings were taken at.
const SIZE: (u32, u32) = (644, 404);

struct Scene {
	name: &'static str,
	things: Vec<Recorded>,
	pictures: Vec<Picture>,
}

/// One thing of a scene, as `recorded_many_ties.txt` lists it.
struct Recorded {
	pair: usize,
	place: Vec3,
	size: Vec3,
	turn: f32,
	kind: &'static str,
}

/// A recorded picture: the pairs whose part made first lies on top, and those it can't tell.
struct Picture {
	eye: Vec3,
	target: Vec3,
	turned: Vec<usize>,
	untold: Vec<usize>,
}

impl Recorded {
	fn frame(&self) -> Affine3A {
		let (sin, cos) = f64::from(self.turn).to_radians().sin_cos();
		let (sin, cos) = (sin as f32, cos as f32);
		Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::new(cos, 0.0, -sin), Vec3::Y, Vec3::new(sin, 0.0, cos)), self.place)
	}
}

impl Picture {
	fn camera(&self) -> CameraSpec {
		CameraSpec::LookAt { eye: self.eye.to_array(), target: self.target.to_array(), fov: 50.0 }
	}
}

fn list<T: FromStr<Err: Debug>>(text: &str) -> Vec<T> {
	text.split_whitespace().map(|word| word.parse().unwrap()).collect()
}

fn recorded() -> Vec<Scene> {
	let mut scenes: Vec<Scene> = Vec::new();
	for line in include_str!("recorded_many_ties.txt").lines().filter(|line| !line.starts_with('#')) {
		if let Some(name) = line.strip_prefix("scene ") {
			scenes.push(Scene { name, things: Vec::new(), pictures: Vec::new() });
			continue;
		}
		let scene = scenes.last_mut().expect("a scene's name goes first");
		if let Some((camera, pairs)) = line.strip_prefix("view ").and_then(|line| line.split_once(':')) {
			let camera: Vec<f32> = list(camera);
			let (turned, untold) = pairs.split_once('/').unwrap_or((pairs, ""));
			scene.pictures.push(Picture { eye: Vec3::from_slice(&camera), target: Vec3::from_slice(&camera[3..]), turned: list(turned), untold: list(untold) });
		} else {
			let (numbers, kind) = line.rsplit_once(' ').unwrap();
			let numbers: Vec<f32> = list(numbers);
			scene.things.push(Recorded { pair: numbers[0] as usize, place: Vec3::from_slice(&numbers[1..]), size: Vec3::from_slice(&numbers[4..]), turn: numbers[7], kind });
		}
	}
	scenes
}

/// The scene's list and, of what it holds, how many draws there could be: each thing's own number times two, and after it its Decal's.
fn listed(scene: &Scene) -> (Listed, usize) {
	let draws = scene.things.iter().enumerate().filter(|(_, thing)| thing.kind != "e").flat_map(|(part, thing)| {
		let frame = thing.frame();
		let (low, high) = world_box(&frame, thing.size);
		let front = frame.transform_point3(Vec3::NEG_Z * thing.size * 0.5);
		[(false, "s", (low + high) * 0.5), (true, "sd", front)].map(|(decal, kinds, middle)| {
			let listing = if thing.kind.starts_with(kinds) || (decal && thing.kind == "d") { Listing::In } else { Listing::Beside };
			let part = part as u32;
			(thing.place, [low, high], Thing { draw: part * 2 + u32::from(decal), part, decal, middle, listing })
		})
	});
	(Listed::of(draws), scene.things.len() * 2)
}

/// Each of the 46 recorded pictures: the pairs that turn round are the ones `Listed` and its sort turn,
/// checked through BOTH `Listed::of` + `places` AND the renderer's `Listed::new_for` + `reorder_tied`.
#[test]
fn the_list_of_see_through_things_turns_the_recorded_pairs_round_and_no_others() {
	let gpu = super::gpu::Gpu::new().expect("gpu for recorded_many_ties reorder_tied check");
	let dummy_mesh = Arc::new(super::resources::GpuMesh::upload(&gpu, "many-ties-rec", &super::geometry::block()));
	let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("many-ties-empty"), entries: &[] });
	let feedback = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("many-ties-empty"), layout: &layout, entries: &[] });
	let info = gpu.device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("many-ties-mat"),
		size: 64,
		usage: wgpu::BufferUsages::UNIFORM,
		mapped_at_creation: false,
	});
	let dummy_mat = Arc::new(r_object_draw::render::in_draw::MaterialBinding {
		maps: Default::default(),
		clamped: false,
		info,
		feedback,
		group: parking_lot::Mutex::new(None),
	});
	let storage = gpu.device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("many-ties-storage"),
		size: 64,
		usage: wgpu::BufferUsages::STORAGE,
		mapped_at_creation: false,
	});

	let (mut pictures, mut turned_pairs) = (0, 0);
	for scene in recorded() {
		let (listed, draws) = listed(&scene);

		// Also construct `crate::scene::Scene` + `PreparedGeometry` matching the renderer and send every
		// recorded picture through `Listed::new_for` + `reorder_tied`.
		let mut r_scene = crate::scene::Scene::default();
		let mut r_draws = Vec::new();
		let mut r_draw_parts = Vec::new();
		let mut part_main_draw: Vec<Option<usize>> = Vec::with_capacity(scene.things.len());
		for thing in &scene.things {
			if thing.kind == "e" {
				part_main_draw.push(None);
				continue;
			}
			let p_idx = r_scene.parts.len() as u32;
			let has_decal = matches!(thing.kind, "d" | "sd" | "od");
			let decals = if has_decal {
				vec![crate::scene::Decal {
					face: 5,
					texture: String::new(),
					color: Vec3::ONE,
					transparency: 0.0,
					z_index: 0,
					tiling: None,
					uv_offset: [0.0; 2],
					uv_scale: [1.0; 2],
					surface: Default::default(),
				}]
			} else {
				Vec::new()
			};
			let is_glass = thing.kind == "g";
			let part_trans = matches!(thing.kind, "s" | "sd");
			r_scene.parts.push(Arc::new(crate::scene::Part {
				path: String::new(),
				class: "Part".into(),
				cframe: thing.frame(),
				size: thing.size,
				geometry: crate::scene::Geometry::Block,
				color: Vec3::ONE,
				material: if is_glass { GLASS } else { SMOOTH_PLASTIC },
				own_material: None,
				material_variant: String::new(),
				transparency: match thing.kind {
					"o" | "od" => 0.0,
					"d" => 1.0,
					_ => 0.4,
				},
				reflectance: 0.0,
				cast_shadow: false,
				shadow_only: false,
				double_sided: false,
				texture: None,
				vertex_color: Vec3::ONE,
				decals,
				surface_appearance: None,
				surfaces: [0; 6],
				skeleton: None,
				body_part: None,
				composite: None,
				in_character: false,
				blends_opaque: false,
				adorned: None,
				seed: 0,
				collision: None,
				referent: None,
			}));
			let main_id = r_draws.len();
			let make_item = |transparent: bool, decal: bool, glass: bool| r_object_draw::render::in_draw::DrawItem {
				mesh: dummy_mesh.clone(),
				material: dummy_mat.clone(),
				indices: 0..3,
				runs: None,
				instance: 0,
				transparent,
				double_sided: false,
				casts_shadow: false,
				casts_light_shadow: false,
				shadow_cutout: false,
				center: thing.place,
				file_mesh: false,
				bound: (thing.place, 1.0),
				drawn_bounds: super::culling::Bounds::new((thing.place - Vec3::splat(0.5), thing.place + Vec3::splat(0.5)), Affine3A::IDENTITY),
				line_handle: false,
				ball_outline: false,
				hollow: (thing.place, 0.0),
				decal,
				forcefield: false,
				write_depth: false,
				cuts_highlight: false,
				glass,
				with_glass: false,
				by_size: false,
				drawn_last: false,
				decal_order: (0, 0, 0),
				highlight_only: false,
				on_top: None,
				finished: false,
				occludes: !transparent,
				simple_opaque: false,
			};
			r_draws.push(make_item(part_trans || is_glass, false, is_glass));
			r_draw_parts.push(p_idx);
			part_main_draw.push(Some(main_id));
			if has_decal {
				let decal_trans = matches!(thing.kind, "d" | "sd");
				r_draws.push(make_item(decal_trans, true, false));
				r_draw_parts.push(p_idx);
			}
		}
		let r_draws_len = r_draws.len();
		let r_geom = super::prepared::PreparedGeometry {
			draws: r_draws,
			instances: storage.clone(),
			no_lights: storage.clone(),
			light_grid: None,
			light_grid_texture: None,
			grid_for: None,
			grid_place: None,
			framing: Default::default(),
			organic_noise: None,
			surface_maps: None,
			detail_maps: None,
			part_draws: Vec::new(),
			parts: Vec::new(),
			draw_parts: r_draw_parts,
			instance_count: 1,
			bytes: 0,
			held: 0,
			missing: Vec::new(),
			families: std::sync::OnceLock::new(),
			local_fillers: Arc::new(std::sync::OnceLock::new()),
			listed: Arc::new(std::sync::OnceLock::new()),
			frame_views: Arc::new(std::sync::OnceLock::new()),
		};
		let mut fast_listed = Listed::new_for(&r_scene, &r_geom, true);

		for picture in &scene.pictures {
			let camera = picture.camera().place(None, SIZE.0, SIZE.1);
			let frustum = Frustum::new(camera.view_projection(SIZE.0 as f32 / SIZE.1 as f32));
			// (an emitter's box as `ParticleEmitter::reach` has it for a still square of Size 0.8)
			let reach = |place: Vec3| box_distance(camera.eye, place - 0.9995, place + 0.9995);
			let emitters: Vec<(usize, f32, f32)> = scene
				.things
				.iter()
				.enumerate()
				.filter(|(_, thing)| thing.kind == "e")
				.map(|(index, thing)| (index, reach(thing.place), camera.depth(thing.place)))
				.collect();
			let places = listed.places(&camera, &frustum, true, draws, emitters.clone()).expect("all of it is recorded");
			let mut turned = Vec::new();
			let max_pair = scene.things.iter().map(|thing| thing.pair).max().unwrap_or(0);
			for pair in 1..=max_pair {
				let two: Vec<usize> = (0..scene.things.len()).filter(|&index| scene.things[index].pair == pair).map(|index| places[index * 2]).collect();
				if !picture.untold.contains(&pair) && two.len() == 2 && two[0] > two[1] {
					turned.push(pair);
				}
			}
			assert_eq!(turned, picture.turned, "{} from {} (places)", scene.name, picture.eye);

			// Verify `reorder_tied` produces the exact same turned pairs on the real renderer path.
			let mut trans: Vec<(f32, usize, usize)> = Vec::new(); // (depth, draw_id, thing_idx)
			for (t_idx, &draw_opt) in part_main_draw.iter().enumerate() {
				if let Some(draw_id) = draw_opt
					&& r_geom.draws[draw_id].transparent
					&& !r_geom.draws[draw_id].glass
				{
					trans.push((camera.depth(r_geom.draws[draw_id].blend_point()) + 0.10, draw_id, t_idx));
				}
			}
			trans.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
			let mut tied_runs: Vec<std::ops::Range<usize>> = Vec::new();
			for idx in 1..trans.len() {
				if trans[idx - 1].0 == trans[idx].0 {
					if let Some(last) = tied_runs.last_mut()
						&& last.end == idx
					{
						last.end = idx + 1;
					} else {
						tied_runs.push(idx - 1..idx + 1);
					}
				}
			}
			fast_listed.reorder_tied(
				&r_scene,
				&r_geom,
				&camera,
				&frustum,
				true,
				r_draws_len,
				emitters.into_iter(),
				&mut trans,
				&tied_runs,
				|&(_, draw_id, _)| Some(draw_id),
			);
			let mut pos_by_thing = vec![usize::MAX; scene.things.len()];
			for (pos, &(_, _, t_idx)) in trans.iter().enumerate() {
				pos_by_thing[t_idx] = pos;
			}
			let mut fast_turned = Vec::new();
			for pair in 1..=max_pair {
				let two: Vec<usize> = (0..scene.things.len())
					.filter(|&index| scene.things[index].pair == pair)
					.map(|index| pos_by_thing[index])
					.collect();
				if !picture.untold.contains(&pair) && two.len() == 2 && two[0] > two[1] {
					fast_turned.push(pair);
				}
			}
			assert_eq!(fast_turned, picture.turned, "{} from {} (reorder_tied)", scene.name, picture.eye);

			(pictures, turned_pairs) = (pictures + 1, turned_pairs + turned.len());
		}
	}
	assert_eq!(pictures, 46);
	assert_eq!(turned_pairs, 217);
}

/// A cell with something see-through in it that no recording has settles nothing where the view meets it, and changes nothing where it doesn't.
#[test]
fn a_cell_with_what_no_recording_has_leaves_the_order_as_it_was() {
	let camera = CameraSpec::LookAt { eye: [400.0, 2.5, -10.0], target: [400.0, 2.5, 0.0], fov: 50.0 }.place(None, SIZE.0, SIZE.1);
	let frustum = Frustum::new(camera.view_projection(SIZE.0 as f32 / SIZE.1 as f32));
	let thing = |part: u32, place: Vec3, listing: Listing| (place, [place - 0.5, place + 0.5], Thing { draw: part, part, decal: false, middle: place, listing });
	let places = |unknown: Vec3| {
		let parts = [thing(0, Vec3::new(400.0, 2.5, 0.0), Listing::In), thing(1, unknown, Listing::Unknown), thing(2, Vec3::new(400.0, 2.5, 0.0), Listing::In)];
		Listed::of(parts.into_iter()).places(&camera, &frustum, true, 3, Vec::new())
	};
	assert_eq!(places(Vec3::new(400.0, 2.5, 5.0)), None);
	assert_eq!(places(Vec3::new(400.0, 2.5, -200.0)), Some(vec![0, usize::MAX, 1]));
}

/// Twelve of the scenes, drawn: the middle of each pair, which nothing else covers in them, shows the colour the recording has on top.
#[test]
fn with_many_see_through_things_in_view_each_pair_draws_as_recorded() {
	let (studio, state) = (Studio::without_an_install("many-ties"), FixtureState::new("many-ties-image"));
	let white = state.path().join("white.png");
	crate::output::write_png(&white, 8, 8, &[255u8; 4].repeat(64), false).unwrap();
	let white = file_uri(&white);
	let drawn = ["forty", "many1-32", "many1-33", "many1-64", "many1-24-glass", "many1-24-decals", "many2-edge", "many2-emitter", "many2-leave", "many3-map", "many3-box-opaque", "many3-emitters"];
	let scenes: Vec<Scene> = recorded().into_iter().filter(|scene| drawn.contains(&scene.name)).collect();
	assert_eq!(scenes.len(), drawn.len());
	for scene in &scenes {
		let mut model = ModelBuilder::new("Many");
		for thing in &scene.things {
			let red = scene.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
			let part = model.part(&PartSpec {
				cframe: thing.frame(),
				size: thing.size,
				color: if red { [255, 13, 13] } else { [13, 26, 255] },
				material: if thing.kind == "g" { GLASS } else { SMOOTH_PLASTIC },
				transparency: match thing.kind {
					"o" | "od" => 0.0,
					"d" | "e" => 1.0,
					_ => 0.4,
				},
				cast_shadow: false,
				..Default::default()
			});
			let on_it = match thing.kind {
				"d" | "sd" | "od" => InstanceBuilder::new("Decal").with_property("Face", Enum::from_u32(5)),
				// ten particles that stay where they were emitted
				"e" => InstanceBuilder::new("ParticleEmitter")
					.with_property("Size", constant(0.8))
					.with_property("Speed", NumberRange::new(0.0, 0.0))
					.with_property("Lifetime", NumberRange::new(5.0, 5.0))
					.with_property("Rate", 2.0f32),
				_ => continue,
			};
			model.child(part, on_it.with_property("Texture", ContentId::from(white.clone())));
		}
		let views: Vec<ViewRequest> = scene.pictures.iter().map(|picture| ViewRequest { width: SIZE.0, height: SIZE.1, camera: picture.camera(), ..view(Vec3::NEG_Z, 0.0) }).collect();
		let (images, _) = studio.renderer.render(&lit(model, daylight), &views).unwrap();
		for (picture, image) in scene.pictures.iter().zip(&images) {
			assert_eq!(first_on_top(scene, picture, image), picture.turned, "{} from {}", scene.name, picture.eye);
		}
	}
}

/// The pairs whose part made first shows in their middle.
fn first_on_top(scene: &Scene, picture: &Picture, image: &ViewImage) -> Vec<usize> {
	let project = picture.camera().place(None, SIZE.0, SIZE.1).view_projection(SIZE.0 as f32 / SIZE.1 as f32);
	let mut turned = Vec::new();
	for (index, first) in scene.things.iter().enumerate().filter(|(_, thing)| thing.pair > 0) {
		let Some(last) = scene.things[index + 1..].iter().find(|other| other.pair == first.pair) else { continue };
		let clip = project * first.place.extend(1.0);
		let (x, y) = ((clip.x / clip.w * 0.5 + 0.5) * SIZE.0 as f32, (0.5 - clip.y / clip.w * 0.5) * SIZE.1 as f32);
		let at = (y as usize * SIZE.0 as usize + x as usize) * 4;
		let (red, blue) = (i32::from(image.rgba[at]), i32::from(image.rgba[at + 2]));
		assert!((red - blue).abs() > 20, "{} pair {}: red {red}, blue {blue}", scene.name, first.pair);
		// (the smaller of the two is the red one)
		if (red > blue) == (first.size.x < last.size.x) {
			turned.push(first.pair);
		}
	}
	turned.sort_unstable();
	turned
}

/// A live scene with many tied pairs matches a fresh render byte-for-byte across camera moves and moving parts,
/// and a scene with no ties leaves the list unbuilt.
#[test]
fn live_many_ties_matches_fresh_render_byte_for_byte_and_skips_when_nothing_ties() {
	let studio = Studio::without_an_install("many-ties-live");
	let forty = recorded().into_iter().find(|scene| scene.name == "forty").expect("forty scene");
	let mut model = ModelBuilder::new("ManyLive");
	for thing in &forty.things {
		let red = forty.things.iter().any(|other| other.pair == thing.pair && other.size.x > thing.size.x);
		model.part(&PartSpec {
			cframe: thing.frame(),
			size: thing.size,
			color: if red { [255, 13, 13] } else { [13, 26, 255] },
			material: SMOOTH_PLASTIC,
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	let mut scene = lit(model, daylight);
	scene.live = true;
	let kept = super::ClipKept::live();
	for (step, picture) in forty.pictures.iter().enumerate() {
		if step > 0 {
			// Move a non-tied or tied part between frames to exercise incremental live updates.
			let last = scene.parts.len() - 1;
			Arc::make_mut(&mut scene.parts[last]).cframe.translation.z += 0.5;
		}
		let views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: picture.camera(), ..view(Vec3::NEG_Z, 0.0) }];
		let (live_imgs, _) = studio.renderer.render_kept(&scene, &views, &kept).unwrap();
		let (fresh_imgs, _) = studio.renderer.render_kept(&scene, &views, &super::ClipKept::new()).unwrap();
		assert_eq!(live_imgs[0].rgba, fresh_imgs[0].rgba, "step {step}: live render diverged from fresh render");
	}

	// Exercise live_gpu full-edit, cell-crossing, spawn, removal, and post-rebuild move paths against fresh renders.
	let check_views = [ViewRequest { width: SIZE.0, height: SIZE.1, camera: forty.pictures[0].camera(), ..view(Vec3::NEG_Z, 0.0) }];
	let check_fresh = |scene: &crate::scene::Scene, label: &str| {
		let (live_imgs, _) = studio.renderer.render_kept(scene, &check_views, &kept).unwrap();
		let (fresh_imgs, _) = studio.renderer.render_kept(scene, &check_views, &super::ClipKept::new()).unwrap();
		assert_eq!(live_imgs[0].rgba, fresh_imgs[0].rgba, "{label}: live render diverged from fresh render");
	};
	// Recolour a tied part (full edit in live_gpu).
	Arc::make_mut(&mut scene.parts[0]).color = Vec3::new(0.1, 0.9, 0.2);
	check_fresh(&scene, "live recolour");
	// Resize a tied part (full edit + cell box update in live_gpu).
	Arc::make_mut(&mut scene.parts[1]).size = Vec3::splat(3.5);
	check_fresh(&scene, "live resize");
	// Move a part across a 128-stud CLUSTER_CELL boundary (cell crossing in live_gpu).
	let cross_idx = scene.parts.len() - 1;
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.x += 140.0;
	check_fresh(&scene, "live cell crossing");
	// Spawn a new see-through part at a tied place (layout resize in live_gpu).
	let mut spawned = (*scene.parts[0]).clone();
	spawned.color = Vec3::new(0.9, 0.8, 0.1);
	scene.parts.push(Arc::new(spawned));
	check_fresh(&scene, "live spawn");
	// Remove the spawned part (despawn in live_gpu).
	scene.parts.pop();
	check_fresh(&scene, "live remove");
	// Move after layout rebuild to confirm incremental path remains synced.
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.x -= 140.0;
	check_fresh(&scene, "live move after remove");
	// Toggle a part to a character's see-through part (`drawn_last` via `in_character`), then back.
	Arc::make_mut(&mut scene.parts[cross_idx]).in_character = true;
	check_fresh(&scene, "live drawn_last on");
	Arc::make_mut(&mut scene.parts[cross_idx]).in_character = false;
	check_fresh(&scene, "live drawn_last off");
	// Toggle a part to an untextured ForceField FileMesh (`blends_opaque` at Transparency 0), move it out of view, then restore.
	{
		let p = Arc::make_mut(&mut scene.parts[cross_idx]);
		p.blends_opaque = true;
		p.own_material = Some(crate::cost::FORCEFIELD);
		p.transparency = 0.0;
	}
	check_fresh(&scene, "live blends_opaque in view");
	Arc::make_mut(&mut scene.parts[cross_idx]).cframe.translation.z -= 400.0;
	check_fresh(&scene, "live blends_opaque out of view");
	{
		let p = Arc::make_mut(&mut scene.parts[cross_idx]);
		p.cframe.translation.z += 400.0;
		p.blends_opaque = false;
		p.own_material = None;
		p.transparency = 0.4;
	}
	check_fresh(&scene, "live blends_opaque restored");

	// Scene with no ties at all: `listed` must stay completely uninitialized.
	let mut untied = ModelBuilder::new("Untied");
	for i in 0..40usize {
		untied.part(&PartSpec {
			cframe: Affine3A::from_translation(Vec3::new(0.0, 0.0, i as f32 * 2.0)),
			size: Vec3::ONE,
			transparency: 0.4,
			cast_shadow: false,
			..Default::default()
		});
	}
	let mut untied_scene = lit(untied, daylight);
	untied_scene.live = true;
	let untied_kept = super::ClipKept::live();
	let untied_view = [ViewRequest { width: 64, height: 64, camera: CameraSpec::LookAt { eye: [0.0, 2.0, -20.0], target: [0.0, 0.0, 40.0], fov: 50.0 }, bloom: false, ..Default::default() }];
	studio.renderer.render_kept(&untied_scene, &untied_view, &untied_kept).unwrap();
	let cache = untied_kept.live_cache.lock();
	assert!(cache.as_ref().expect("live layout").geometry.listed.get().is_none(), "no ties -> list must not be built");
}
