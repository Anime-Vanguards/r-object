//! The occlusion's blur along a floor and beside an edge, and its last pass, drawn by the program itself and held against recordings.

use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::process::Command;

const SIZE: (usize, usize) = (644, 404);

/// A grey block as a place file holds it, turned `yaw` degrees about its upright axis.
fn block(name: &str, at: [f32; 3], size: [f32; 3], yaw: f32) -> String {
	let vector = |[x, y, z]: [f32; 3]| format!("<X>{x}</X><Y>{y}</Y><Z>{z}</Z>");
	let (sin, cos) = yaw.to_radians().sin_cos();
	format!(
		"<Item class=\"Part\"><Properties><string name=\"Name\">{name}</string><bool name=\"Anchored\">true</bool><bool name=\"CastShadow\">false</bool>\
		<CoordinateFrame name=\"CFrame\">{}<R00>{cos}</R00><R01>0</R01><R02>{sin}</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>{}</R20><R21>0</R21><R22>{cos}</R22></CoordinateFrame>\
		<Color3uint8 name=\"Color3uint8\">{}</Color3uint8><token name=\"Material\">272</token><Vector3 name=\"size\">{}</Vector3></Properties></Item>",
		vector(at),
		-sin,
		0xff99_9999u32,
		vector(size)
	)
}

/// The green of the program's picture of `blocks` under flat white light, from `height` studs up, looking along -Z and `down` degrees down.
fn drawn(name: &str, blocks: &[String], height: f32, down: f32, fov: f32) -> Vec<f64> {
	let root = std::env::temp_dir().join(format!("r-object-ao-blur-{name}-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&root);
	std::fs::create_dir_all(&root).unwrap();

	let mut place = String::from("<roblox version=\"4\"><Item class=\"Workspace\"><Properties><string name=\"Name\">Workspace</string></Properties>");
	place += &blocks.concat();
	place += "</Item><Item class=\"Lighting\"><Properties><string name=\"Name\">Lighting</string><bool name=\"GlobalShadows\">false</bool><token name=\"Technology\">4</token>";
	for name in ["Ambient", "OutdoorAmbient"] {
		write!(place, "<Color3 name=\"{name}\"><R>1</R><G>1</G><B>1</B></Color3>").unwrap();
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
