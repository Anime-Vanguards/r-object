	use glam::{Affine3A, Vec3};
	use rbx_dom_weak::InstanceBuilder;
	use rbx_dom_weak::types::Variant;

	use super::extract;

	/// What a part's own SurfaceGui shows of its ViewportFrame goes by whether it is in a PlayerGui. A Folder above the part moved into one
	/// and out again changes nothing in the part, whose stretch is kept: every frame of the clip is the whole extraction's.
	#[test]
	fn a_kept_part_moved_into_a_player_gui_with_its_folder_shows_its_viewport_frame() {
		let camera = InstanceBuilder::new("Camera");
		let block = InstanceBuilder::new("Part").with_property("CFrame", crate::scene::build::cframe(Affine3A::from_translation(Vec3::Z * -12.0)));
		let frame = InstanceBuilder::new("ViewportFrame").with_property("CurrentCamera", Variant::Ref(camera.referent())).with_child(camera).with_child(block);
		let board = InstanceBuilder::new("Part").with_name("Board").with_child(InstanceBuilder::new("SurfaceGui").with_child(frame));
		let mut dom = rbx_dom_weak::WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		dom.insert(root, InstanceBuilder::new("Folder").with_name("World").with_child(InstanceBuilder::new("Folder").with_name("Holder").with_child(board)));
		dom.insert(root, InstanceBuilder::new("PlayerGui").with_name("PlayerGui"));
		let state = std::env::temp_dir().join(format!("r-object-kept-viewport-{}", std::process::id()));
		std::fs::create_dir_all(&state).unwrap();
		let input = state.join("scene.rbxm");
		let mut bytes = Vec::new();
		rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
		std::fs::write(&input, bytes).unwrap();
		let playback = serde_json::json!({"play": true, "actions": [
			{"at": 1.0, "parent": "PlayerGui", "target": "World.Holder"},
			{"at": 2.0, "parent": "World", "target": "World.Holder"},
		]});
		let mut document = super::super::load::Document::new(dom);
		document.play = true;
		let times = [0.0f32, 0.5, 1.25, 1.5, 2.5, 1.75];
		let shown = times.map(|time| {
			let playback: crate::scene::playback::Playback = serde_json::from_value(playback.clone()).unwrap();
			let undo = playback.resolve_at(&document, time).unwrap().apply_state(&mut document).unwrap();
			let shown = extract(&document).guis.iter().map(|gui| gui.viewports.len()).sum::<usize>();
			undo.restore(&mut document);
			shown
		});
		assert_eq!(shown, [0, 0, 1, 1, 0, 1]);
		let view = crate::render::ViewRequest { width: 64, height: 64, ..Default::default() };
		let job: crate::video::VideoJob = serde_json::from_value(serde_json::json!({"input": input, "view": view, "playback": playback, "duration": 3.0, "fps": 4.0})).unwrap();
		// (`R_OBJECT_SCENE_REUSE=check`)
		let checked = crate::video::check_scene_reuse(&job, &Default::default(), &times);
		let _ = std::fs::remove_dir_all(&state);
		let (frames, kept, ..) = checked.expect("every frame is the whole extraction's");
		assert_eq!((frames, kept > 0), (times.len(), true));
	}
