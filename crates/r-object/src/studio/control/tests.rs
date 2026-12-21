//! Synthetic control images only. No Studio or renderer is involved.

use super::*;

fn take_at(pixels: &[u8], time: u64) -> Take {
	Take {
		settings: Settings {
			version: "0.1.2.3".into(),
			materials: "2022".into(),
			edit_quality: 21,
			mesh_detail: "Level00".into(),
			dpi: 96,
			viewport: (164, 112),
			graphics_mode: None,
			technology: Some(0),
			mesh_lods: Some(0),
			place_technology: None,
			place_mesh_lods: None,
		},
		scene: "tiles".into(),
		captured_unix_ms: time,
		rgba: digest(pixels),
		build: "1".into(),
	}
}

fn tiles() -> Vec<u8> {
	let mut pixels = vec![0; 164 * 112 * 4];
	let fixture = calibrate::neon_rows();
	let camera = fixture.runs[0].camera.place(None, 164, 112);
	for channel in 0..3 {
		let probe = fixture.probes.iter().find(|p| p.label == format!("neon4_{}", 4 + channel)).unwrap();
		let [x, y] = calibrate::project(&camera, 164, 112, probe.position.into()).unwrap();
		pixels[(y as usize * 164 + x as usize) * 4 + channel] = 255;
	}
	pixels
}

#[test]
fn the_control_model_and_script_are_repeatable() {
	let fixture = || {
		let scene = calibrate::neon_rows();
		let camera = scene.runs[0].camera.place(None, 1644, 1116);
		(digest(&scene.model.to_rbxm().unwrap()), compare::lighting_script(&scene.runs[0].environment), compare::camera_script(&camera))
	};
	assert_eq!(fixture(), fixture());
}

#[test]
fn requires_a_pair_and_measures_drift_against_both() -> Result<()> {
	let dir = std::env::temp_dir().join(format!("r-object-control-{}-{}", std::process::id(), now()?));
	assert!(Reference::load(&dir).is_err());
	assert!(!dir.exists());
	let a = tiles();
	let mut b = a.clone();
	b[0] = 1;
	let save = |b: &[u8], time| -> Result<()> {
		output::write_json_atomic(&dir.join("control.json"), &[take_at(&a, 1), take_at(b, time)], true)?;
		output::write_png(&dir.join("b.png"), 164, 112, b, true)
	};
	save(&b, 2)?;
	assert!(Reference::load(&dir).is_err());
	output::write_png(&dir.join("a.png"), 164, 112, &a, true)?;
	let reference = || Reference::load(&dir);
	let check = reference()?.compare(take_at(&a, 3), &a)?;
	assert_eq!(check.repeat.outside2, 0);
	assert_eq!(check.repeat.absolute_rgb, 1);
	check.verify()?;
	let mut changed = take_at(&a, 3);
	changed.settings.dpi = 144;
	assert!(reference()?.compare(changed, &a).is_err());
	let mut drift = a.clone();
	drift[4] = 1;
	assert!(reference()?.compare(take_at(&drift, 3), &drift)?.verify().is_err());
	save(&a, 1)?;
	assert!(reference().is_err());
	save(&vec![0; a.len()], 2)?;
	assert!(reference().is_err());
	let mut unsettled = a.clone();
	unsettled[..8].fill(42);
	save(&unsettled, 2)?;
	assert!(reference().is_err());
	std::fs::remove_dir_all(dir)?;
	Ok(())
}
