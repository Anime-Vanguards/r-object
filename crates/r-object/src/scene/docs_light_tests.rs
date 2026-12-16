//! What Roblox's public documentation (Roblox/creator-docs at 922ac3d7) says about the properties of Lighting, its
//! children, light sources and clouds, one test per quoted sentence. How it looks: `render/docs_light_tests.rs`.

use glam::Vec3;
use rbx_dom_weak::types::{Color3, Ref, Variant};
use rbx_dom_weak::{InstanceBuilder, WeakDom};

use super::environment::Environment;
use super::load::Document;

/// A place holding a Workspace with `world` in it and a Lighting with `properties` and `children`.
fn place(world: Vec<InstanceBuilder>, properties: &[(&'static str, Variant)], children: Vec<InstanceBuilder>) -> Document {
	let lighting = InstanceBuilder::new("Lighting").with_properties(properties.iter().cloned()).with_children(children);
	Document::new(WeakDom::new(InstanceBuilder::new("DataModel").with_children([InstanceBuilder::new("Workspace").with_children(world), lighting])))
}

fn environment(document: &Document) -> Environment {
	super::extract::environment(document).expect("a Lighting")
}

fn lit(properties: &[(&'static str, Variant)], children: Vec<InstanceBuilder>) -> Environment {
	environment(&place(Vec::new(), properties, children))
}

fn rgb(level: f32) -> Vec3 {
	Vec3::splat(level / 255.0)
}

#[test]
fn lighting_defaults() {
	// reference/engine/classes/Lighting: "`Ambient` defaults to `[0, 0, 0]` (black)", "`OutdoorAmbient` defaults to
	// `[127, 127, 127]`", EnvironmentDiffuseScale and EnvironmentSpecularScale "with a default of `0`",
	// ExposureCompensation "Defaults to `0`", ShadowSoftness "with a default of `0.2`", ColorShift_Bottom
	// "when `Class.Lighting.GlobalShadows|GlobalShadows` is enabled (default)"
	let lighting = lit(&[], Vec::new());
	assert_eq!(lighting.ambient, Vec3::ZERO);
	assert!((lighting.outdoor_ambient - rgb(127.0)).abs().max_element() < 1e-6, "{}", lighting.outdoor_ambient);
	assert_eq!((lighting.environment_diffuse_scale, lighting.environment_specular_scale), (0.0, 0.0));
	assert_eq!((lighting.exposure_compensation, lighting.shadow_softness, lighting.global_shadows), (0.0, 0.2, true));
}

#[test]
fn time_of_day_is_a_24_hour_string() {
	// reference/engine/classes/Lighting, TimeOfDay: `"11:00"`, `"21:30"`; environment/lighting.md: "6.3 = 06:18:00"
	for (text, hours) in [("11:00", 11.0), ("21:30", 21.5), ("06:18:00", 6.3), ("00:00:00", 0.0)] {
		let read = lit(&[("TimeOfDay", Variant::String(text.into()))], Vec::new()).clock_time;
		assert!((read - hours).abs() < 1e-4, "{text}: {read}");
	}
}

#[test]
fn sky_defaults() {
	// reference/engine/classes/Sky: the textures each property "Defaults to", SunAngularSize "Defaults to `21`",
	// MoonAngularSize "Defaults to `11`", CelestialBodiesShown "Defaults to `true`"
	let sky = lit(&[], vec![InstanceBuilder::new("Sky")]).sky.expect("a Sky");
	let face = |name: &str| format!("rbxasset://textures/sky/sky512_{name}.tex");
	assert_eq!(sky.skybox, ["bk", "dn", "ft", "lf", "rt", "up"].map(face));
	assert_eq!((sky.sun_texture.as_str(), sky.moon_texture.as_str()), ("rbxasset://sky/sun.jpg", "rbxasset://sky/moon.jpg"));
	assert_eq!((sky.sun_angular_size, sky.moon_angular_size, sky.celestial_bodies_shown), (21.0, 11.0, true));
}

#[test]
fn a_clouds_object_turned_off_leaves_another_one_drawn() {
	// reference/engine/classes/Clouds, Enabled: "Useful for toggling on/off different `Class.Clouds` objects that exist in the
	// same place."
	let clouds = |enabled: [bool; 2]| {
		let of = |enabled: bool, cover: f32| InstanceBuilder::new("Clouds").with_property("Enabled", enabled).with_property("Cover", cover);
		let terrain = InstanceBuilder::new("Terrain").with_children([of(enabled[0], 0.25), of(enabled[1], 0.75)]);
		environment(&place(vec![terrain], &[], Vec::new())).clouds.map(|clouds| clouds.cover)
	};
	assert_eq!(clouds([true, false]), Some(0.25));
	assert_eq!(clouds([false, true]), Some(0.75), "the second object alone is on");
	assert_eq!(clouds([false, false]), None);
}

#[test]
fn new_properties_are_read_from_both_file_formats() {
	// reference/engine/classes/Atmosphere, StartDistance, and Lighting, AmbientOcclusionIntensity: properties the bundled
	// property database does not know yet
	let document = place(vec![], &[("AmbientOcclusionIntensity", 0.25f32.into()), ("Ambient", Color3::new(0.0, 0.5, 0.0).into())], vec![InstanceBuilder::new("Atmosphere").with_property("StartDistance", 250.0f32)]);
	let tops: Vec<Ref> = document.dom.root().children().to_vec();
	let (mut binary, mut xml) = (Vec::new(), Vec::new());
	rbx_binary::to_writer(&mut binary, &document.dom, &tops).unwrap();
	rbx_xml::to_writer(&mut xml, &document.dom, &tops, rbx_xml::EncodeOptions::new().property_behavior(rbx_xml::EncodePropertyBehavior::WriteUnknown)).unwrap();
	for (format, bytes) in [("binary", binary), ("XML", xml)] {
		let read = environment(&super::load::read_bytes(&bytes).unwrap());
		assert_eq!(read.ambient, Vec3::new(0.0, 0.5, 0.0), "{format}");
		assert_eq!(read.ambient_occlusion_intensity, 0.25, "{format}");
		assert!(read.atmosphere.is_some());
		assert_eq!(read.atmosphere_start_distance, 250.0, "{format}");
	}
}
