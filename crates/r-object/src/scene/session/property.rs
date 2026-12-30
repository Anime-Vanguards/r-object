//! The editable subset of the document. Use playback's JSON values in both
//! directions, with strict shapes and ranges at the protocol boundary.

use anyhow::{Context, Result, bail, ensure};
use rbx_dom_weak::Instance;
use rbx_dom_weak::types::Variant;
use serde_json::{Value, json};

use crate::scene::{load, playback, props};

pub(super) fn check_name(name: &str) -> Result<()> {
	ensure!(name.len() <= 256 && !name.chars().any(char::is_control), "expected a name of at most 256 bytes without control characters");
	Ok(())
}

fn supported(instance: &Instance, property: &str) -> Result<()> {
	let part = props::is_a(instance, "BasePart");
	let light = props::is_a(instance, "Light");
	let allowed = match property {
		"CFrame" | "Position" | "Size" | "Material" | "Transparency" | "Reflectance" | "Anchored" | "CastShadow" => part,
		"Shape" => props::is_a(instance, "Part"),
		"Color" => part || light,
		"Brightness" | "Enabled" | "Shadows" | "Range" => light,
		_ => false,
	};
	ensure!(allowed, "unsupported property for {}", instance.class);
	Ok(())
}

pub(super) fn get(instance: &Instance, property: &str) -> Result<Value> {
	supported(instance, property)?;
	if property == "Position" {
		return Ok(json!(props::cframe(instance, "CFrame").context("missing CFrame")?.translation.to_array()));
	}
	playback::authored(instance, property).context("no property value or class default")
}

fn numbers(value: &Value, length: usize, range: std::ops::RangeInclusive<f64>) -> Result<()> {
	let items = value.as_array().context("expected an array")?;
	ensure!(items.len() == length && items.iter().all(|v| v.as_f64().is_some_and(|n| range.contains(&n))), "expected {length} numbers in {range:?}");
	Ok(())
}

pub(super) fn set(instance: &mut Instance, property: &str, value: Value) -> Result<()> {
	if property == "Name" {
		let name = value.as_str().context("expected a name")?;
		check_name(name)?;
		instance.name = name.to_owned();
		return Ok(());
	}
	supported(instance, property)?;
	let (property, value) = if property == "Position" {
		numbers(&value, 3, -1_000_000.0..=1_000_000.0)?;
		let mut frame = props::cframe(instance, "CFrame").context("missing CFrame")?;
		frame.translation = glam::Vec3A::from_array(serde_json::from_value(value)?);
		("CFrame", json!(playback::transform_cframe(&frame)))
	} else {
		(property, value)
	};
	let existing = props::get(instance, property).context("no property value or class default")?;
	match existing {
		Variant::Bool(_) => ensure!(value.is_boolean(), "expected a boolean"),
		Variant::Float32(_) | Variant::Float64(_) => {
			let max = match property {
				"Brightness" => 1000.0,
				"Range" => 120.0,
				_ => 1.0,
			};
			ensure!(value.as_f64().is_some_and(|n| (0.0..=max).contains(&n)), "expected a number in 0..{max}");
		}
		Variant::Enum(_) => {
			let kind = if property == "Material" { "Material" } else { "PartType" };
			ensure!(value.as_u64().and_then(|n| u32::try_from(n).ok()).and_then(|n| props::enum_name(kind, n)).is_some(), "unknown {kind} number");
		}
		Variant::Color3(_) | Variant::Color3uint8(_) => numbers(&value, 3, 0.0..=1.0)?,
		Variant::Vector3(_) => numbers(&value, 3, 0.001..=2048.0)?,
		Variant::CFrame(_) => numbers(&value, 12, -1_000_000.0..=1_000_000.0)?,
		_ => bail!("unsupported property type"),
	}
	let converted = playback::variant(&value, Some(existing))?;
	if let Variant::CFrame(frame) = &converted {
		let frame = props::to_affine(frame);
		ensure!(!playback::in_scene::skewed(&frame) && frame.matrix3.determinant() > 0.0, "expected a rotation");
	}
	instance.properties.insert(rbx_dom_weak::ustr(property), converted);
	load::normalize_typed_instance(instance);
	Ok(())
}
