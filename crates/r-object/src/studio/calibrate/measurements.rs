//! How the capture and the offline render of an experiment are sampled.
use super::{Environment, ModelBuilder, particles};
use serde::Serialize;

#[derive(Serialize)]
#[doc(hidden)]
pub struct Sample {
	#[doc(hidden)]
	pub probe: String,
	#[doc(hidden)]
	pub pixel: [f32; 2],
	#[doc(hidden)]
	pub studio: [f32; 3],
	#[doc(hidden)]
	pub r_object: [f32; 3],
	#[doc(hidden)]
	pub inputs: serde_json::Value,
}

#[doc(hidden)]
pub fn environment_json(environment: &Environment) -> serde_json::Value {
	serde_json::json!({
		"brightness": environment.brightness,
		"ambient": environment.ambient.to_array(),
		"outdoorAmbient": environment.outdoor_ambient.to_array(),
		"clockTime": environment.clock_time,
		"latitude": environment.geographic_latitude,
		"environmentDiffuseScale": environment.environment_diffuse_scale,
		"environmentSpecularScale": environment.environment_specular_scale,
		"exposureCompensation": environment.exposure_compensation,
		"globalShadows": environment.global_shadows,
		"colorShiftTop": environment.color_shift_top.to_array(),
		"colorShiftBottom": environment.color_shift_bottom.to_array(),
		"lightingStyle": environment.lighting_style,
		"fog": [environment.fog_start, environment.fog_end],
		"fogColor": environment.fog_color.to_array(),
		"atmosphere": environment.atmosphere.map(|atmosphere| serde_json::json!({
			"density": atmosphere.density,
			"offset": atmosphere.offset,
			"color": atmosphere.color.to_array(),
			"decay": atmosphere.decay.to_array(),
			"glare": atmosphere.glare,
			"haze": atmosphere.haze,
		})),
		"sky": environment.sky.as_ref().map(|sky| serde_json::json!({
			"skybox": sky.skybox,
			"orientation": sky.skybox_orientation.to_array(),
			"celestialBodiesShown": sky.celestial_bodies_shown,
			"sunAngularSize": sky.sun_angular_size,
			"moonAngularSize": sky.moon_angular_size,
			"starCount": sky.star_count,
		})),
		"effects": environment.effects.iter().map(|effect| format!("{effect:?}")).collect::<Vec<_>>(),
		"clouds": environment.clouds.map(|clouds| serde_json::json!({
			"cover": clouds.cover,
			"density": clouds.density,
			"color": clouds.color.to_array(),
		})),
	})
}

/// Mean RGB over a (2r+1)² window around a pixel.
#[doc(hidden)]
pub fn sample(rgba: &[u8], width: u32, height: u32, x: f32, y: f32, radius: i32) -> [f32; 3] {
	let (cx, cy) = (x.floor() as i32, y.floor() as i32);
	let mut sum = [0f32; 3];
	let mut count = 0f32;
	for dy in -radius..=radius {
		for dx in -radius..=radius {
			let (px, py) = (cx + dx, cy + dy);
			if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
				continue;
			}
			let index = ((py as u32 * width + px as u32) * 4) as usize;
			for channel in 0..3 {
				sum[channel] += rgba[index + channel] as f32;
			}
			count += 1.0;
		}
	}
	sum.map(|value| value / count.max(1.0))
}

/// Luau an experiment runs in the capture Studio once its model is loaded (e.g. moving its
/// MaterialVariants into MaterialService): a StringValue of this name in the model, so the capture
/// cache keys on it.
#[doc(hidden)]
pub const SETUP_SCRIPT: &str = "RObjectSetup";

#[doc(hidden)]
pub fn setup_script(model: &ModelBuilder) -> Option<String> {
	let root = model.dom.get_by_ref(model.model)?;
	root.children().iter().filter_map(|child| model.dom.get_by_ref(*child)).find(|child| child.class == "StringValue" && child.name == SETUP_SCRIPT).and_then(|child| {
		match child.properties.get(&rbx_dom_weak::ustr("Value")) {
			Some(rbx_dom_weak::types::Variant::String(code)) => Some(code.clone()),
			_ => None,
		}
	})
}

/// Whether `R_OBJECT_BASELINE` names `part` (`playback`: timeline runs draw the model as authored, each
/// emitter's steady state, no trails or motion, as r-object did before playbacks; `scroll`: beams at rest).
#[doc(hidden)]
pub fn baseline_has(part: &str) -> bool {
	std::env::var("R_OBJECT_BASELINE").is_ok_and(|list| list.split(',').any(|item| item.trim() == part))
}

/// `R_OBJECT_BASELINE=atmosphere,effects`: r-object's side of a run leaves those parts of the environment out
/// (what r-object drew before it rendered them), for before / after numbers with `R_OBJECT_RERENDER=1`.
#[doc(hidden)]
pub fn baseline(environment: &mut Environment) {
	let Ok(list) = std::env::var("R_OBJECT_BASELINE") else {
		return;
	};
	for item in list.split(',').map(str::trim) {
		match item {
			"atmosphere" => environment.atmosphere = None,
			"effects" => environment.effects.clear(),
			"playback" | "scroll" => {}
			_ => eprintln!("r-object: R_OBJECT_BASELINE: unknown part {item:?} (atmosphere, effects, playback, scroll)"),
		}
	}
}

/// Experiments whose subject may animate: every run also captures `count` frames `interval` ms
/// apart (`<run>/frame<k>.png`), the time course the settled capture cannot show.
#[doc(hidden)]
pub fn burst(name: &str) -> Option<(u32, u64)> {
	match name {
		"forcefield-textures" | "forcefield-pattern" | "forcefield-specialmesh" => Some((12, 300)),
		"forcefield-time" => Some((260, 20)),
		name if name.starts_with("legacy-") => legacy_burst(name),
		_ => particles::burst(name),
	}
}

/// Experiments of live effects: a burst of Studio frames (count, ms apart) for their mean.
pub fn legacy_burst(name: &str) -> Option<(u32, u64)> {
	match name {
		"legacy-survey" => Some((16, 150)),
		"legacy-forcefield-look" => Some((8, 250)),
		"legacy-forcefield-where" => Some((6, 250)),
		"legacy-fire-mean" | "legacy-fire-life" | "legacy-fire-hide" | "legacy-sparkles-mean" | "legacy-sparkles-panel" | "legacy-forcefield-mean" | "legacy-forcefield-panel" => Some((24, 150)),
		"legacy-smoke-mean" => Some((24, 300)),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::{burst, sample};

	#[test]
	fn sample_uses_the_pixel_containing_the_probe() {
		let rgba = [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255];
		assert_eq!(sample(&rgba, 2, 2, 1.25, 0.75, 0), [4.0, 5.0, 6.0]);
	}

	#[test]
	fn sample_averages_only_the_pixels_inside_the_image() {
		let rgba = [
			10, 20, 30, 255, 20, 30, 40, 255, 200, 200, 200, 255,
			30, 40, 50, 255, 40, 50, 60, 255, 200, 200, 200, 255,
		];
		assert_eq!(sample(&rgba, 3, 2, 0.0, 0.0, 1), [25.0, 35.0, 45.0]);
		assert_eq!(sample(&rgba, 3, 2, -2.0, 0.0, 1), [0.0; 3]);
	}

	#[test]
	fn burst_selects_the_capture_schedule_for_each_effect_family() {
		assert_eq!(burst("forcefield-time"), Some((260, 20)));
		assert_eq!(burst("legacy-smoke-mean"), Some((24, 300)));
		assert_eq!(burst("particle-spread"), Some((24, 250)));
		assert_eq!(burst("legacy-unknown"), None);
	}
}
