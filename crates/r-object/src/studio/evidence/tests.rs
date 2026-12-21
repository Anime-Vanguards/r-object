//! Offline checks of the same records the live capture path writes.

use super::*;
use crate::render::camera::CameraSpec;
use crate::scene::Environment;

fn check() -> Check {
	serde_json::from_value(serde_json::json!({
		"settings": {
			"version": "0.1.2.3",
			"materials": "pre2022",
			"editQuality": 21,
			"meshDetail": "Level00",
			"dpi": 120,
			"viewport": [1644, 1116],
			"technology": 0,
			"meshLods": 0
		},
		"reference": digest(b"pair"),
		"referenceVersion": "0.1.2.2",
		"checkedUnixMs": 1,
		"rgba": digest(b"control"),
		"repeat": {"outside2": 0, "absoluteRgb": 0},
		"observed": [{"outside2": 0, "absoluteRgb": 0}, {"outside2": 0, "absoluteRgb": 0}],
		"verdict": "stable"
	})).unwrap()
}

fn setup() -> Result<(CaptureSession<'static>, Camera, Original)> {
	let mut session = CaptureSession::offline(b"sample model", "");
	session.key_quality(None);
	session.set_environment(&Environment::default())?;
	let camera = CameraSpec::LookAt { eye: [0.0, 5.0, 10.0], target: [0.0; 3], fov: 70.0 }.place(None, session.width, session.height);
	let control = check();
	let record = Original {
		captured_unix_ms: 2,
		build: "1".into(),
		config: configuration(&control)?,
		control,
		request: session.request(&camera)?,
		rgba: digest(b"rgba"),
		companion: Some(digest(b"times")),
	};
	Ok((session, camera, record))
}

#[test]
fn offline_preserves_original_and_does_not_invent_a_current_check() -> Result<()> {
	let (mut session, camera, record) = setup()?;
	let replay = session.reuse_origin(Source::Rerender, Some(record), &camera, b"rgba", Some(b"times"))?;
	assert!(replay.current.is_none());
	assert!(matches!(replay.source, Source::Rerender));
	assert_eq!(replay.original.unwrap().captured_unix_ms, 2);
	assert_eq!(session.gui_scale, Some(1.25));
	assert!(!session.materials_2022);
	assert!(session.reuse_origin(Source::OfflineCache, None, &camera, b"rgba", None).is_err());
	let (mut session, _, record) = setup()?;
	let legacy = session.reuse_origin(Source::OfflineCache, None, &camera, b"rgba", None)?;
	assert!(legacy.original.is_none() && legacy.current.is_none());
	assert!(session.gui_scale.is_none());
	assert!(session.reuse_origin(Source::OfflineCache, Some(record), &camera, b"rgba", Some(b"times")).is_err());
	Ok(())
}

#[test]
fn rejects_mismatched_images_timing_settings_and_requests() -> Result<()> {
	let (mut session, camera, record) = setup()?;
	let replay = |session: &mut CaptureSession, original| session.reuse_origin(Source::OfflineCache, Some(original), &camera, b"rgba", Some(b"times"));
	assert!(session.reuse_origin(Source::Rerender, Some(record.clone()), &camera, b"oops", Some(b"times")).is_err());
	assert!(session.reuse_origin(Source::Rerender, Some(record.clone()), &camera, b"rgba", None).is_err());
	let mut changed = record.clone();
	changed.control.settings.dpi = 96;
	assert_ne!(configuration(&changed.control)?, record.config);
	assert!(replay(&mut session, changed).is_err());
	for (name, value) in [
		("editQuality", serde_json::json!(4)),
		("meshDetail", serde_json::json!("DistanceBased")),
		("viewport", serde_json::json!([1116, 1644])),
		("graphicsMode", serde_json::json!("Vulkan")),
		("technology", serde_json::json!(2)),
		("meshLods", serde_json::json!(1)),
		("materials", serde_json::json!("2022")),
	] {
		let mut other = serde_json::to_value(&record)?;
		other["control"]["settings"][name] = value;
		let changed: Original = serde_json::from_value(other)?;
		assert_ne!(configuration(&changed.control)?, record.config, "{name}");
		assert!(replay(&mut session, changed).is_err(), "{name}");
	}
	let mut changed = record.clone();
	changed.control.reference = digest(b"other pair");
	assert_ne!(configuration(&changed.control)?, record.config);
	assert!(replay(&mut session, changed).is_err());
	let mut drift = serde_json::to_value(&record)?;
	drift["control"]["observed"][0]["absoluteRgb"] = 1.into();
	assert!(replay(&mut session, serde_json::from_value(drift)?).is_err());
	session.identity = "0.1.2.4|pre2022".into();
	assert!(replay(&mut session, record.clone()).is_err());
	session.identity.clear();
	session.key_quality(Some(crate::lod::Lod::default()));
	assert!(replay(&mut session, record.clone()).is_err());
	session.key_quality(None);
	let mut moved = camera;
	moved.fov += 1.0;
	assert!(session.reuse_origin(Source::Rerender, Some(record.clone()), &moved, b"rgba", Some(b"times")).is_err());
	session.key_setup("other setup");
	assert!(replay(&mut session, record).is_err());
	Ok(())
}

#[test]
fn malformed_rerender_evidence_never_falls_back_to_legacy() -> Result<()> {
	let (mut session, camera, record) = setup()?;
	let dir = std::env::temp_dir().join(format!("r-object-rerender-{}-{}", std::process::id(), now()?));
	let path = dir.join("capture.json");
	output::write_json_atomic(&path, &record, true)?;
	let before = fs::read(&path)?;
	let origin = session.rerender_origin(&dir, &camera, b"rgba", Some(b"times"))?;
	origin.save(&dir)?;
	assert_eq!(before, fs::read(&path)?);
	output::write_atomic(&path, b"{")?;
	assert!(session.rerender_origin(&dir, &camera, b"rgba", Some(b"times")).is_err());
	fs::remove_dir_all(dir)?;
	Ok(())
}

#[test]
fn cache_refresh_keeps_old_pixels_and_rejects_ambiguous_offline_hits() -> Result<()> {
	let (_, _, mut record) = setup()?;
	let dir = std::env::temp_dir().join(format!("r-object-evidence-{}-{}", std::process::id(), now()?));
	let cache = Cache::new(dir.join("legacy.png"), &record.request);
	output::write_atomic(&cache.legacy, b"legacy")?;
	record.control.settings.viewport = (1, 1);
	record.config = configuration(&record.control)?;
	cache.save(&record, b"rgba", Some(b"times"))?;
	let (_, first) = cache.find(None)?.unwrap();
	record.captured_unix_ms += 1;
	record.rgba = digest(b"next");
	cache.save(&record, b"next", Some(b"times"))?;
	let (_, second) = cache.find(Some(&record.config))?.unwrap();
	assert_ne!(first, second);
	assert_eq!(output::decode_png(&first)?.2, b"rgba");
	assert_eq!(fs::read(first.with_extension("json"))?, b"times");
	assert_eq!(fs::read(&cache.legacy)?, b"legacy");
	record.control.settings.dpi = 96;
	record.config = configuration(&record.control)?;
	assert!(cache.find(Some(&record.config))?.is_none());
	cache.save(&record, b"next", Some(b"times"))?;
	assert!(cache.find(None).is_err());
	assert!(cache.find(Some(&record.config))?.is_some());
	fs::remove_dir_all(dir)?;
	Ok(())
}
