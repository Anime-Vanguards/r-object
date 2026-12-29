//! The scale of a Roblox client's scene target, the most light it holds, what white shines with and the step it counts in, stands in two
//! places: here in render (scene_scale.rs has [`SCENE_CAP`] and [`WHITE_RADIANCE`], mod.rs [`SCENE_STEP`]) and for the shaders in common.wgsl.

use super::*;

/// Every number the shaders write out, with its file and its line of code.
fn numbers() -> impl Iterator<Item = (&'static str, &'static str, f32)> {
	shader_dir::SHADERS
		.iter()
		.flat_map(|&(file, text)| text.lines().map(move |line| (file, line.split("//").next().unwrap_or("").trim())))
		.flat_map(|(file, code)| code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')).filter_map(move |word| Some((file, code, word.parse::<f32>().ok()?))))
}

#[test]
fn the_shaders_have_the_scene_targets_scale() {
	let common = include_str!("../../shaders/common.wgsl");
	for line in [format!("const EXPOSED_CAP: f32 = {SCENE_CAP:?};"), "const WHITE_RADIANCE: f32 = EXPOSED_CAP / 4.0;".to_owned()] {
		assert!(common.lines().any(|other| other == line), "common.wgsl lacks `{line}`");
	}
	// (bloom.wgsl is compiled without common.wgsl)
	let unit = format!("const LIGHT_UNIT: f32 = {WHITE_RADIANCE:?};");
	assert!(include_str!("../../shaders/bloom.wgsl").lines().any(|line| line == unit), "bloom.wgsl lacks `{unit}`");
}

/// Each place had a number of its own once, 1.935, 1.937, 1.9377 and 1.94 for one white and 2.7821 and 2.784 for the top of the steps: a
/// new recording changed one and left the others.
#[test]
fn no_shader_writes_the_scale_down_again() {
	let allowed = [
		("common.wgsl", "const EXPOSED_CAP"),
		("common.wgsl", "const TARGET_STEP"),
		("bloom.wgsl", "const LIGHT_UNIT"),
		// (measured on its own: the red at which a depth of field leaves a corner out)
		("post.wgsl", "const DOF_FAR_RED"),
	];
	let scale = [(SCENE_CAP, 0.02), (WHITE_RADIANCE, 0.004), (SCENE_STEP * 1023.0, 0.003)];
	let copies: Vec<_> = numbers()
		.filter(|(file, code, number)| scale.iter().any(|(own, near)| (number - own).abs() < *near) && !allowed.iter().any(|(other, start)| file == other && code.starts_with(start)))
		.map(|(file, code, _)| format!("{file}: {code}"))
		.collect();
	assert!(copies.is_empty(), "take EXPOSED_CAP, WHITE_RADIANCE or TARGET_STEP of common.wgsl:\n{}", copies.join("\n"));
}
