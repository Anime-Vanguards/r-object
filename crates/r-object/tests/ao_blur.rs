//! The occlusion's blur along a floor and beside an edge, and its last pass, drawn by the program itself and held against recordings.

use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::process::Command;

const SIZE: (usize, usize) = (644, 404);

/// A grey block as a place file holds it, turned `yaw` degrees about its upright axis.
fn block(name: &str, at: [f32; 3], size: [f32; 3], yaw: f32) -> String {
	coloured(name, at, size, yaw, 0xff99_9999)
}

/// The same in another colour (ARGB).
fn coloured(name: &str, at: [f32; 3], size: [f32; 3], yaw: f32, colour: u32) -> String {
	let vector = |[x, y, z]: [f32; 3]| format!("<X>{x}</X><Y>{y}</Y><Z>{z}</Z>");
	let (sin, cos) = yaw.to_radians().sin_cos();
	format!(
		"<Item class=\"Part\"><Properties><string name=\"Name\">{name}</string><bool name=\"Anchored\">true</bool><bool name=\"CastShadow\">false</bool>\
		<CoordinateFrame name=\"CFrame\">{}<R00>{cos}</R00><R01>0</R01><R02>{sin}</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>{}</R20><R21>0</R21><R22>{cos}</R22></CoordinateFrame>\
		<Color3uint8 name=\"Color3uint8\">{}</Color3uint8><token name=\"Material\">272</token><Vector3 name=\"size\">{}</Vector3></Properties></Item>",
		vector(at),
		-sin,
		colour,
		vector(size)
	)
}

/// The green of the program's picture of `blocks` under flat white light, from `height` studs up, looking along -Z and `down` degrees down.
fn drawn(name: &str, blocks: &[String], height: f32, down: f32, fov: f32) -> Vec<f64> {
	drawn_under(255, name, blocks, height, down, fov)
}

/// The same under a flat grey light of `level` of 255.
fn drawn_under(level: u8, name: &str, blocks: &[String], height: f32, down: f32, fov: f32) -> Vec<f64> {
	let light = f32::from(level) / 255.0;
	let root = std::env::temp_dir().join(format!("r-object-ao-blur-{name}-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&root);
	std::fs::create_dir_all(&root).unwrap();

	let mut place = String::from("<roblox version=\"4\"><Item class=\"Workspace\"><Properties><string name=\"Name\">Workspace</string></Properties>");
	place += &blocks.concat();
	place += "</Item><Item class=\"Lighting\"><Properties><string name=\"Name\">Lighting</string><bool name=\"GlobalShadows\">false</bool><token name=\"Technology\">4</token>";
	for name in ["Ambient", "OutdoorAmbient"] {
		write!(place, "<Color3 name=\"{name}\"><R>{light}</R><G>{light}</G><B>{light}</B></Color3>").unwrap();
	}
	for name in ["Brightness", "EnvironmentDiffuseScale", "EnvironmentSpecularScale"] {
		write!(place, "<float name=\"{name}\">0</float>").unwrap();
	}
	place += "</Properties></Item></roblox>";
	let file = root.join("blocks.rbxlx");
	std::fs::write(&file, place).unwrap();

	let (sin, cos) = down.to_radians().sin_cos();
	let camera = format!(r#"{{"mode":"lookAt","eye":[0,{height},0],"target":[0,{},{}],"fov":{fov}}}"#, height - 10.0 * sin, -10.0 * cos);
	let out = root.join("out");
	let output = Command::new(env!("CARGO_BIN_EXE_r-object"))
		.env("R_OBJECT_STATE_DIR", root.join("state"))
		.env("R_OBJECT_STORE", "0")
		.arg("render")
		.arg(&file)
		.args(["--camera", &camera, "--size", &format!("{}x{}", SIZE.0, SIZE.1), "--no-bloom", "--no-service", "--offline", "--out"])
		.arg(&out)
		.output()
		.unwrap();
	assert!(output.status.success(), "{}: {}", output.status, String::from_utf8_lossy(&output.stderr));

	let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(out.join("render.png")).unwrap()));
	let mut reader = decoder.read_info().unwrap();
	let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
	let info = reader.next_frame(&mut pixels).unwrap();
	assert_eq!((info.width as usize, info.height as usize), SIZE);
	let bytes = info.line_size / SIZE.0;
	let _ = std::fs::remove_dir_all(&root);
	(0..SIZE.0 * SIZE.1).map(|index| f64::from(pixels[index / SIZE.0 * info.line_size + index % SIZE.0 * bytes + 1])).collect()
}

/// A floor before a wall 12 studs from the camera, both grey.
fn floor_and_wall() -> [String; 2] {
	[block("Floor", [0.0, -1.0, 0.0], [400.0, 2.0, 400.0], 0.0), block("Wall", [0.0, 60.0, -13.0], [400.0, 200.0, 2.0], 0.0)]
}

/// The mean of a picture's rows and columns.
fn mean(green: &[f64], rows: RangeInclusive<usize>, columns: RangeInclusive<usize>) -> f64 {
	let count = rows.clone().count() * columns.clone().count();
	rows.flat_map(|y| columns.clone().map(move |x| y * SIZE.0 + x)).map(|index| green[index]).sum::<f64>() / count as f64
}

/// A grey floor before a grey wall 12 studs away, seen from 4 studs above it at 70 degrees. The floor's rows lie 0.0017 (1 / stud) apart
/// in the half-resolution picture, and Roblox's blur reaches the full two of them: 6 to 8 rows below the foot of the wall the floor is a
/// level darker than with a blur that stops after the first. The four rows over the wall's foot show how deep the shade is: with the
/// samples' places and weight of before 2026-12-25 they are 1.6 of 255 too light. A recording of 2026-12-25.
#[test]
fn the_blur_reaches_two_rows_along_a_floor() {
	let green = drawn("floor", &floor_and_wall(), 4.0, 10.0, 70.0);
	for (rows, roblox) in [(320..=379, 159.51), (249..=251, 141.10), (249..=249, 135.27), (240..=243, 118.03)] {
		let ours = mean(&green, rows.clone(), 100..=543);
		assert!((ours - roblox).abs() < 0.6, "rows {rows:?}: {ours:.2} of 255, in Roblox {roblox}");
	}
}

/// The same floor and wall at 40 degrees, on the wall over its foot: each row mixes two rows of half-resolution results by its depth's
/// distance from theirs, all three as linear depths in units of 1000 studs cut to 16-bit floats. With whole linear depths row 278 is
/// 2.2 of 255 too dark; with the pixel's own cut as the reversed depth is, rows 266 and 272 are 1.1 and 1.8 too light. A recording of
/// 2026-12-24.
#[test]
fn the_blur_s_last_pass_compares_the_depths_it_stores() {
	let green = drawn("foot", &floor_and_wall(), 4.0, 10.0, 40.0);
	for (row, roblox) in [(266, 146.80), (272, 134.27), (278, 117.81)] {
		let ours = mean(&green, row..=row, 100..=543);
		assert!((ours - roblox).abs() < 0.6, "row {row}: {ours:.2} of 255, in Roblox {roblox}");
	}
}

/// The open wall under three strengths of flat light, each of which shows one even level in Roblox. The first lies just above the level's
/// lower end: with a light 0.2 % weaker one pixel in five falls below it. A recording of 2026-12-24.
#[test]
fn an_open_wall_without_contact_shade_takes_all_of_the_flat_light() {
	for (level, roblox) in [(249, 156.0), (237, 148.0), (225, 140.0)] {
		let green = drawn_under(level, &format!("open-{level}"), &floor_and_wall(), 4.0, 10.0, 40.0);
		let ours = mean(&green, 150..=190, 100..=543);
		assert!((ours - roblox).abs() < 0.1, "light {level}: {ours:.2} of 255, in Roblox {roblox}");
	}
}

/// The rows of the picture below in the faint outer edge of the shade, on the wall over its foot and on the floor before it, and their mean in Roblox
const FAINT_EDGE: [(RangeInclusive<usize>, f64); 2] = [(253..=256, 157.33), (296..=301, 155.68)];

/// How far off Roblox's the means of [`FAINT_EDGE`] are, the wall's and the floor's.
fn faint_edge_off(name: &str) -> [f64; 2] {
	let green = drawn(name, &floor_and_wall(), 4.0, 10.0, 40.0);
	FAINT_EDGE.map(|(rows, roblox)| mean(&green, rows, 100..=543) - roblox)
}

/// The faint outer edge of the shade on the same wall and floor, 3 to 9 of 255 deep. Roblox sees each place of the samples' spiral two opposite
/// ways in a frame and settles over 24 of them. A recording of 2026-12-24.
///
/// On this floor the edge is about a quarter of a level too dark, 0.24 under the light 255. Before a sample's share went by its slice of the normal, those rows were
/// 0.30, 0.43, 0.20, 0.28, 0.22, 0.25, 0.27 and 0.26 darker than Roblox's under the eight lights recorded, from 255 down to the weakest (notes/render.md).
#[test]
fn the_faint_edge_of_the_shade_settles_on_two_samples_a_place() {
	for (off, (rows, roblox)) in faint_edge_off("edge").into_iter().zip(FAINT_EDGE) {
		assert!(off.abs() < 0.3, "rows {rows:?}: {:.2} of 255, in Roblox {roblox}", roblox + off);
	}
}

/// A bar 1.5 studs before a wall leaves the same shade beside it 12 and 400 studs away, where a pixel shows as much of the wall. The
/// half-resolution depths are cut in steps of 0.38 studs there (which leaves these 1.5 apart), and compared with whole ones that takes a
/// fifth of the shade. In Roblox a face 400 studs away has it whole (the scene board's coplanar/fov-1-d400). 400 is one of the distances
/// where the wall's two stored depths agree; at 401 they are a step apart, and by calculation a third of the shade goes (not recorded).
#[test]
fn the_blur_leaves_a_far_wall_its_shade() {
	let beside = |far: f32| {
		let blocks = [block("Wall", [0.0, 2.0, -far - 1.0], [400.0, 200.0, 2.0], 0.0), block("Bar", [0.0, 2.0, -far + 0.75], [2.0, 60.0, 1.5], 0.0)];
		let fov = 2.0 * (12.0 * 20f32.to_radians().tan() / far).atan().to_degrees();
		let green = drawn(&format!("wall-{far}"), &blocks, 2.0, 0.0, fov);
		// (the wall from 4 to 11 pixels past the bar's right edge, against the open wall)
		let edge = 322 + (202.0 / 20f32.to_radians().tan() / 12.0 * far / (far - 1.5)).round() as usize;
		mean(&green, 100..=300, 540..=599) - mean(&green, 100..=300, edge + 4..=edge + 11)
	};
	let (near, far) = (beside(12.0), beside(400.0));
	assert!(near > 5.0, "{near:.2} of 255 darker beside the bar");
	assert!((far / near - 1.0).abs() < 0.15, "400 studs away {far:.2} of 255 darker beside the bar, 12 away {near:.2}");
}

/// Six blocks one behind the other, each a stud higher, turned 25 degrees. Past an edge the blur repeats the last pixel before it: in seven
/// patches beside the steps' upper edges Roblox has 114.5 of 255, a blur that leaves the pixels past the edge out 110.3, this one 113.5. A
/// recording of 2026-12-24.
#[test]
fn the_blur_repeats_the_last_pixel_before_an_edge() {
	let mut blocks = vec![block("Floor", [0.0, -1.0, 0.0], [400.0, 2.0, 400.0], 0.0)];
	for step in 1..=6u8 {
		let height = f32::from(step);
		blocks.push(block("Step", [0.0, height / 2.0, -11.0 - height], [40.0, height, 1.0], 25.0));
	}
	let green = drawn("steps", &blocks, 6.0, 15.0, 40.0);
	let open = mean(&green, 300..=379, 100..=543);
	assert!((open - 150.19).abs() < 0.6, "the open floor: {open:.2} of 255, in Roblox 150.19");
	let patches = [(94..=97, 40..=53), (93..=95, 105..=117), (89..=91, 245..=254), (85..=87, 384..=397), (91..=93, 175..=183), (83..=85, 454..=462), (87..=89, 314..=322)];
	let ours = patches.into_iter().map(|(rows, columns)| mean(&green, rows, columns)).sum::<f64>() / 7.0;
	assert!((ours - 114.52).abs() < 2.0, "the corners: {ours:.2} of 255, in Roblox 114.52");
}

/// A wall 9, 5 and 3.5 studs behind a small plate, 12 studs from the camera. At 9 and 5 studs only one sample in many meets the plate, and
/// Roblox's shade settles over its frames on one flat step: a white wall reads 222.17 and 222.00 of 255 beside the plate and 224 in the open.
/// A client's flat gray tiles under the same light (studio-automation tone-bloom, 2026-12-19) tell which shade that is: 250 of 255 shows 222 and
/// 251 shows 223. So it is 250 in every pixel at 5 studs, and in five of six at 9, where the others have 251. That lies near the border of two levels of a white wall here, so
/// these two walls are grey under a light of 253: 250 is 155.4 there, 251 and 252 are 156.0 and 156.6. At 3.5 studs, near the end of the shade's
/// reach, the three pixels beside the plate read 210.82 of a white wall. Recordings of 2026-12-24.
#[test]
fn a_wall_far_behind_a_plate_settles_on_the_darker_frames() {
	const WHITE: (u32, u8, f64) = (0xffff_ffff, 255, 224.0);
	const GREY: (u32, u8, f64) = (0xff99_9999, 253, 158.4);
	let fov = 2.0 * (20f32.to_radians().tan() * 404.0 / 360.0).atan().to_degrees();
	for (gap, (colour, light, whole), columns, roblox) in [(9.0, GREY, 4..=11, 155.5), (5.0, GREY, 12..=19, 155.4), (3.5, WHITE, 1..=3, 210.82)] {
		let away: f32 = 12.0 - gap;
		// (the plate covers the same 202 columns at either distance)
		let side = 1.213_233_3 * away / 3.0;
		let blocks = [coloured("Wall", [0.0, 2.0, -12.5], [48.0, 36.0, 1.0], 0.0, colour), coloured("Plate", [0.0, 2.0, -away], [side, side, 0.05], 0.0, colour)];
		let green = drawn_under(light, &format!("far-plate-{gap}"), &blocks, 2.0, 0.0, fov);
		let open = mean(&green, 150..=254, 480..=600);
		assert!((open - whole).abs() < 0.6, "the open wall: {open:.2} of 255, in Roblox {whole}");
		let edge = 322 + (202.0 / (fov.to_radians() / 2.0).tan() * (side / 2.0) / (away - 0.025) - 0.5).ceil() as usize;
		let ours = mean(&green, 150..=254, edge + columns.start()..=edge + columns.end());
		assert!((ours - roblox).abs() < 0.6, "{gap} studs behind the plate, {columns:?} columns beside it: {ours:.2} of 255, in Roblox {roblox}");
	}
}

/// A grey block 4 studs wide hanging 0.5 or 1.5 studs over a grey floor, turned 25 degrees and seen from 35 degrees above: the picture's rows 202 to 215
/// at its near lower edge, and two further down. What shades the floor there lies up the picture from it. With every sample's slice counting alike, however
/// little of the floor's normal lies in it, the rows are 1.1 and 1.0 of 255 off (rms), up to 1.9 and 1.7 too dark. A recording of 2026-12-27.
#[test]
fn a_block_hanging_over_a_floor_shades_it_less_from_across_its_slice() {
	let near = [158.1, 154.6, 149.4, 136.0, 132.7, 117.7, 114.8, 101.1, 100.8, 100.6, 110.5, 109.7, 117.0, 115.9, 133.3, 148.8];
	let high = [159.4, 158.4, 155.0, 147.1, 144.6, 136.5, 133.5, 125.9, 124.5, 124.3, 130.7, 129.9, 134.1, 133.2, 142.4, 151.4];
	for (gap, eye, roblox) in [(0.5, 4.515, near), (1.5, 5.515, high)] {
		let blocks = [block("Floor", [0.0, -1.0, 0.0], [400.0, 2.0, 400.0], 0.0), block("Block", [0.0, gap + 1.0, -7.2341], [4.0, 2.0, 3.0], 25.0)];
		let green = drawn(&format!("hanging-{gap}"), &blocks, eye, 35.0, 50.0);
		let off: Vec<f64> = (202..=215).chain([222, 232]).zip(roblox).map(|(row, roblox)| mean(&green, row..=row, 310..=333) - roblox).collect();
		let rms = (off.iter().map(|off| off * off).sum::<f64>() / off.len() as f64).sqrt();
		assert!(rms < 0.8, "{gap} studs over the floor its rows are {rms:.2} of 255 off Roblox's: {off:.1?}");
	}
}
