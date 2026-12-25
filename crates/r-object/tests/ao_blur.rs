//! The occlusion's blur along a floor, drawn by the program itself and held against a recording.

use std::fmt::Write as _;
use std::process::Command;

const SIZE: (usize, usize) = (644, 404);

/// A grey block as a place file holds it.
fn block(name: &str, at: [f32; 3], size: [f32; 3]) -> String {
	let vector = |[x, y, z]: [f32; 3]| format!("<X>{x}</X><Y>{y}</Y><Z>{z}</Z>");
	format!(
		"<Item class=\"Part\"><Properties><string name=\"Name\">{name}</string><bool name=\"Anchored\">true</bool><bool name=\"CastShadow\">false</bool>\
		<CoordinateFrame name=\"CFrame\">{}<R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>\
		<Color3uint8 name=\"Color3uint8\">{}</Color3uint8><token name=\"Material\">272</token><Vector3 name=\"size\">{}</Vector3></Properties></Item>",
		vector(at),
		0xff99_9999u32,
		vector(size)
	)
}

/// A grey floor before a grey wall 12 studs away, seen from 4 studs above it at 70 degrees, under flat white light. The floor's rows lie
/// 0.0017 (1 / stud) apart in the half-resolution picture, and Roblox's blur reaches the full two of them: 6 to 8 rows below the foot of
/// the wall the floor is a level darker than with a blur that stops after the first. The green of a recording of 2026-12-25, the mean over
/// 444 columns.
#[test]
fn the_blur_reaches_two_rows_along_a_floor() {
	let root = std::env::temp_dir().join(format!("r-object-ao-blur-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&root);
	std::fs::create_dir_all(&root).unwrap();

	let mut place = String::from("<roblox version=\"4\"><Item class=\"Workspace\"><Properties><string name=\"Name\">Workspace</string></Properties>");
	place += &block("Floor", [0.0, -1.0, 0.0], [400.0, 2.0, 400.0]);
	place += &block("Wall", [0.0, 60.0, -13.0], [400.0, 200.0, 2.0]);
	place += "</Item><Item class=\"Lighting\"><Properties><string name=\"Name\">Lighting</string><bool name=\"GlobalShadows\">false</bool><token name=\"Technology\">4</token>";
	for name in ["Ambient", "OutdoorAmbient"] {
		write!(place, "<Color3 name=\"{name}\"><R>1</R><G>1</G><B>1</B></Color3>").unwrap();
	}
	for name in ["Brightness", "EnvironmentDiffuseScale", "EnvironmentSpecularScale"] {
		write!(place, "<float name=\"{name}\">0</float>").unwrap();
	}
	place += "</Properties></Item></roblox>";
	let file = root.join("floor.rbxlx");
	std::fs::write(&file, place).unwrap();

	let (sin, cos) = 10f32.to_radians().sin_cos();
	let camera = format!(r#"{{"mode":"lookAt","eye":[0,4,0],"target":[0,{},{}],"fov":70}}"#, 4.0 - 10.0 * sin, -10.0 * cos);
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
	let green = |rows: std::ops::RangeInclusive<usize>| {
		let count = rows.clone().count() * 444;
		rows.flat_map(|y| (100..544).map(move |x| (x, y))).map(|(x, y)| f64::from(pixels[y * info.line_size + x * bytes + 1])).sum::<f64>() / count as f64
	};
	for (rows, roblox) in [(320..=379, 159.51), (249..=251, 141.10), (251..=251, 142.92)] {
		let ours = green(rows.clone());
		assert!((ours - roblox).abs() < 0.6, "rows {rows:?}: {ours:.2} of 255, in Roblox {roblox}");
	}
	let _ = std::fs::remove_dir_all(&root);
}
