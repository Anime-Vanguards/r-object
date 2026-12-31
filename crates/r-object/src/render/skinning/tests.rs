	use crate::render::fixture_state::{FixtureState, file_uri};
	use glam::{Affine3A, Quat, Vec3, Vec3A};

	use super::{MeshScale, SkinBone, SkinSource, Vertex, bone_matrices, face_matrices, facs, is_identity, skin};
	use crate::scene::Skeleton;
	use crate::scene::bones::FACE_CONTROLS;

	fn vertex(position: [f32; 3], normal: [f32; 3]) -> Vertex {
		Vertex { position, normal, uv: [0.0; 2], tangent: [1.0, 0.0, 0.0, 1.0], color: [255; 4] }
	}

	/// A two-bone chain up +Y in mesh space (a root at the origin, a tip at y = 1) and vertices on
	/// the root, on the tip, half on each, and on none.
	fn chain(vertices: Vec<Vertex>, joints: Vec<[u16; 4]>, weights: Vec<[f32; 4]>) -> SkinSource {
		let used = (0..vertices.len() as u32).collect();
		SkinSource {
			vertices,
			joints,
			weights,
			bones: vec![
				SkinBone { name: "Root".into(), bind: Affine3A::IDENTITY, bind_rot_inv: glam::Mat3A::IDENTITY, parent: None },
				SkinBone { name: "Tip".into(), bind: Affine3A::from_translation(Vec3::Y), bind_rot_inv: glam::Mat3A::IDENTITY, parent: Some(0) },
			],
			used,
			used_bits: Vec::new(),
			unweighted: false,
			facs: None,
			bytes: 0,
			proof: super::StampProof::Remote,
		}
	}

	fn skeleton(bones: &[(&str, Affine3A)]) -> Skeleton {
		Skeleton { bones: bones.iter().map(|(name, world)| (std::sync::Arc::from(*name), *world)).collect(), face: None }
	}

	fn close(a: [f32; 3], b: [f32; 3]) -> bool {
		(Vec3::from(a) - Vec3::from(b)).length() < 1e-5
	}

	const UNSCALED: MeshScale = MeshScale { scale: Vec3A::ONE, centre: Vec3A::ZERO };

	/// [`chain`] whose Tip is a face bone: JawDrop moves it 0.5 down, Pucker turns it a quarter about Z.
	fn face_chain(vertices: Vec<Vertex>) -> SkinSource {
		let count = vertices.len();
		let mut source = chain(vertices, vec![[1, 0, 0, 0]; count], vec![[1.0, 0.0, 0.0, 0.0]; count]);
		let values = [[0.0, -0.5, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 0.0, 90.0]];
		source.facs = facs::Facs::parse(&facs::blob(&["Tip"], &["c_JD", "c_PK"], &[], &[], &values, true), ["Root", "Tip"].into_iter());
		source
	}

	fn face(name: &str) -> [f32; FACE_CONTROLS.len()] {
		let mut face = [0.0; FACE_CONTROLS.len()];
		face[FACE_CONTROLS.iter().position(|(known, _)| *known == name).unwrap()] = 1.0;
		face
	}

	/// A FaceControls poses its mesh's face bones in the part's space, the move scaled with the mesh (a
	/// client: a head 3 times its size opens its mouth 3 times as far), and a face bone takes that pose
	/// alone: its Bone, moved, no longer moves it (a client: a jaw Bone moved and turned changes nothing
	/// under JawDrop 1); a bone the face does not name keeps its Bone's pose.
	#[test]
	fn a_face_poses_its_face_bones_and_not_their_bones() {
		let part = Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0));
		let scale = MeshScale { scale: Vec3A::splat(2.0), centre: Vec3A::ZERO };
		let mut source = face_chain(vec![vertex([0.0, 2.0, 0.0], [1.0, 0.0, 0.0]), vertex([0.0, 0.5, 0.0], [1.0, 0.0, 0.0])]);
		source.joints[1] = [0, 0, 0, 0];
		// the Root's Bone raised 1 stud, the Tip's moved 3 studs along X
		let bones = skeleton(&[("Root", part * Affine3A::from_translation(Vec3::Y)), ("Tip", part * Affine3A::from_translation(Vec3::new(3.0, 2.0, 0.0)))]);
		let mut matrices = bone_matrices(&source.bones, &bones, &part, scale);
		face_matrices(&mut matrices, source.facs.as_ref().unwrap(), &face("JawDrop"), &source.bones, scale);
		let skinned = skin(&source, &matrices, scale, Vec3A::ZERO);
		// the tip's vertex: 4 studs up in the part, 1 down (0.5 scaled by 2); stored back in mesh space
		assert!(close(skinned[0].position, [0.0, 1.5, 0.0]), "{:?}", skinned[0].position);
		// the root's vertex goes with the root's Bone: 1 stud up in the part
		assert!(close(skinned[1].position, [0.0, 1.0, 0.0]), "{:?}", skinned[1].position);
	}

	/// On a mesh stretched to its part the face's turns stay turns, as its Bones' do (a client: a head
	/// stretched 1.6, 1, 1.3 keeps a lip corner's curl).
	#[test]
	fn a_stretched_face_keeps_its_turns() {
		let part = Affine3A::IDENTITY;
		let scale = MeshScale { scale: Vec3A::new(2.0, 1.0, 1.0), centre: Vec3A::ZERO };
		let source = face_chain(vec![vertex([1.0, 1.0, 0.0], [1.0, 0.0, 0.0])]);
		let mut matrices = bone_matrices(&source.bones, &skeleton(&[]), &part, scale);
		face_matrices(&mut matrices, source.facs.as_ref().unwrap(), &face("Pucker"), &source.bones, scale);
		let skinned = skin(&source, &matrices, scale, Vec3A::ZERO);
		// 2 studs right of the tip in the part, turned a quarter: 2 studs above it (stretched with the
		// mesh it would be 1)
		assert!(close(skinned[0].position, [0.0, 3.0, 0.0]), "{:?}", skinned[0].position);
	}

	#[test]
	fn bind_pose_is_identity() {
		let part = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.7), Vec3::new(10.0, 2.0, -3.0));
		let source = chain(Vec::new(), Vec::new(), Vec::new());
		let bones = skeleton(&[("Root", part), ("Tip", part * Affine3A::from_translation(Vec3::Y))]);
		assert!(bone_matrices(&source.bones, &bones, &part, UNSCALED).iter().all(is_identity));
	}

	/// A pair of skinned links. The shared joint sits three studs above Root's centre and
	/// one below Tip's. Compare with a rig that poses the same joint by an explicit Bone.
	#[test]
	fn joined_mesh_parts_bend_at_their_joint() {
		use crate::scene::build::{ModelBuilder, cframe};
		use crate::scene::extract::{self, kept::KeptWalk};
		use crate::scene::playback::Changes;
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{ContentId, Variant, Vector3};

		let mut model = ModelBuilder::new("Links");
		let root = model.model;
		let base = Affine3A::from_translation(Vec3::new(8.0, 4.0, -2.0));
		let offset = |y| Affine3A::from_translation(Vec3::Y * y);
		let mut link = |name, frame| model.child(root, InstanceBuilder::new("MeshPart")
			.with_name(name)
			.with_property("CFrame", cframe(frame))
			.with_property("Size", Vector3::new(4.0, 6.0, 2.0))
			.with_property("InitialSize", Vector3::new(2.0, 4.0, 2.0))
			.with_property("MeshId", ContentId::from("rbxasset://links.mesh"))
			.with_property("HasSkinnedMesh", true));
		let upper = link("Root", base);
		let lower = link("Tip", base * offset(4.0));
		let axis = Affine3A::from_rotation_x(0.5);
		let motor = model.child(root, InstanceBuilder::new("Motor6D")
			.with_property("Part0", Variant::Ref(upper))
			.with_property("Part1", Variant::Ref(lower))
			.with_property("C0", cframe(offset(3.0) * axis))
			.with_property("C1", cframe(offset(-1.0) * axis)));
		let mut document = model.into_document();
		let mut walk = KeptWalk::new(&document, false);
		let source = chain(
			vec![vertex([0.0, 2.0, 0.0], [1.0, 0.0, 0.0]); 3],
			vec![[0; 4], [1, 0, 0, 0], [0, 1, 0, 0]],
			vec![[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
		);
		let local = Affine3A::from_scale(Vec3::new(2.0, 1.5, 1.0)) * offset(1.0);
		let scale = MeshScale::of(&local).unwrap();
		// The same seam in the other mesh uses coordinates relative to Tip's centre.
		let mut seam = chain(vec![vertex([0.0, 0.5, 0.0], [1.0, 0.0, 0.0])], vec![[0, 1, 0, 0]], vec![[0.5, 0.5, 0.0, 0.0]]);
		seam.bones[0].bind = offset(-2.5);
		seam.bones[1].bind = offset(-1.0);
		let mut previous = None;
		let mut vertices = source.vertices.clone();
		for turn in [1.0, -1.0, 0.0] {
			let pivot = base * offset(3.0) * Affine3A::from_rotation_z(turn * std::f32::consts::FRAC_PI_2);
			let frame = pivot * offset(1.0);
			let key = rbx_dom_weak::ustr("CFrame");
			document.dom.get_by_ref_mut(lower).unwrap().properties.insert(key, cframe(frame).into());
			walk.update_seen(&document, &Changes { props: vec![(lower, key)], ..Default::default() }, None);
			let scene = extract::extract(&document);
			let part = |id| scene.parts.iter().find(|p| p.referent == Some(id)).unwrap();
			let retained = walk.scene().parts.iter().find(|p| p.referent == Some(upper)).unwrap();
			assert_eq!(retained.skeleton, part(upper).skeleton);
			let bones = retained.skeleton.as_ref().expect("the connected links drive the mesh");
			let explicit = skeleton(&[("Root", base * offset(1.5)), ("Tip", pivot)]);
			let expected = bone_matrices(&source.bones, &explicit, &base, scale);
			let actual = bone_matrices(&source.bones, bones, &base, scale);
			let posed = skin(&source, &actual, scale, Vec3A::ZERO);
			let reference = skin(&source, &expected, scale, Vec3A::ZERO);
			match super::skin_live_pose_into(&source, bones, &base, &local, previous, false, &mut vertices) {
				super::SkinLiveOutcome::Updated { pose, .. } if turn != 0.0 => previous = Some(pose),
				super::SkinLiveOutcome::BindPose if turn == 0.0 => vertices.clone_from(&source.vertices),
				_ => panic!("stale pose at turn {turn}"),
			}
			for (i, weight) in [0.0, 1.0, 0.5].into_iter().enumerate() {
				let world = (base * local).transform_point3(posed[i].position.into());
				assert!(close(world.into(), [8.0 - 1.5 * turn * weight, 8.5 - 1.5 * turn.abs() * weight, -2.0]), "{world:?}");
				assert!(close(posed[i].position, reference[i].position));
				assert!(close(vertices[i].position, reference[i].position));
			}
			// From the other side Root moves, but Tip must not inherit that motion.
			let reverse = bone_matrices(&seam.bones, part(lower).skeleton.as_ref().unwrap(), &frame, UNSCALED);
			assert!(is_identity(&reverse[1]));
			let other = skin(&seam, &reverse, UNSCALED, Vec3A::ZERO);
			let upper_edge = (base * local).transform_point3(posed[2].position.into());
			let lower_edge = frame.transform_point3(other[0].position.into());
			assert!(close(upper_edge.into(), lower_edge.into()), "{upper_edge:?} vs {lower_edge:?}");
		}
		// Editing the rest offset must also reach the retained reader.
		let key = rbx_dom_weak::ustr("C1");
		document.dom.get_by_ref_mut(motor).unwrap().properties.insert(key, cframe(axis).into());
		walk.update_seen(&document, &Changes { props: vec![(motor, key)], ..Default::default() }, None);
		let retained = walk.scene().parts.iter().find(|p| p.referent == Some(upper)).unwrap();
		let matrices = bone_matrices(&source.bones, retained.skeleton.as_ref().unwrap(), &base, scale);
		assert!(close(matrices[1].translation.into(), [0.0, 1.0, 0.0]));
	}

	#[test]
	fn joined_mesh_parts_obey_scope_and_bone_precedence() {
		use crate::scene::build::{ModelBuilder, cframe};
		use crate::scene::extract;
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{ContentId, Variant, Vector3};

		let mut model = ModelBuilder::new("Rig");
		let root = model.model;
		let nested = model.child(root, InstanceBuilder::new("Model"));
		let mut link = |parent, name, x, skinned| model.child(parent, InstanceBuilder::new("MeshPart")
			.with_name(name)
			.with_property("CFrame", cframe(Affine3A::from_translation(Vec3::X * x)))
			.with_property("Size", Vector3::new(1.0, 1.0, 1.0))
			.with_property("MeshId", ContentId::from("rbxasset://links.mesh"))
			.with_property("HasSkinnedMesh", skinned));
		let body = link(root, "Root", 0.0, true);
		let tip = link(root, "Tip", 1.0, true);
		let sibling = link(root, "Tip", 2.0, true);
		let other = link(nested, "Tip", 3.0, true);
		let rigid = link(root, "Tip", 4.0, false);
		let mut join = |a, b| model.child(root, InstanceBuilder::new("Motor6D").with_property("Part0", Variant::Ref(a)).with_property("Part1", Variant::Ref(b)));
		join(body, tip);
		join(tip, sibling);
		join(body, other);
		join(body, rigid);
		let source = chain(Vec::new(), Vec::new(), Vec::new());
		let check = |document: &crate::scene::load::Document, x: f32| {
			let scene = extract::extract(document);
			let part = |id| scene.parts.iter().find(|p| p.referent == Some(id)).unwrap();
			assert!(part(rigid).skeleton.is_none());
			let bones = part(body).skeleton.as_ref().unwrap();
			let matrices = bone_matrices(&source.bones, bones, &Affine3A::IDENTITY, UNSCALED);
			assert!(close(matrices[1].translation.into(), [x, 0.0, 0.0]));
		};
		let mut document = model.into_document();
		check(&document, 1.0);
		let bone = |x| InstanceBuilder::new("Bone").with_name("Tip").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(x, 1.0, 0.0))));
		document.dom.insert(body, bone(5.0));
		check(&document, 5.0);
		document.dom.insert(tip, bone(6.0));
		document.dom.insert(tip, bone(7.0));
		check(&document, 7.0);
	}

	// The stationary part has no references of its own. Its only connection is stored on Tip.
	fn workspace_links(class: &str, holder: Option<&str>, explicit: bool) -> (crate::scene::load::Document, rbx_dom_weak::types::Ref) {
		use crate::scene::build::cframe;
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		use rbx_dom_weak::types::{ContentId, Variant, Vector3};

		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let workspace = dom.insert(dom.root_ref(), InstanceBuilder::new("Workspace").with_name("Workspace"));
		let mut parent = workspace;
		if let Some(class) = holder {
			parent = dom.insert(parent, InstanceBuilder::new(class).with_name("Holder"));
			parent = dom.insert(parent, InstanceBuilder::new("Folder").with_name("Inner"));
		}
		let link = |name, position| InstanceBuilder::new("MeshPart")
			.with_name(name)
			.with_property("CFrame", cframe(Affine3A::from_translation(position)))
			.with_property("Size", Vector3::new(2.0, 2.0, 2.0))
			.with_property("MeshId", ContentId::from("rbxasset://links.mesh"))
			.with_property("HasSkinnedMesh", true);
		let root = dom.insert(parent, link("Root", Vec3::ZERO));
		let tip = dom.insert(workspace, link("Tip", 2.0 * Vec3::Y));
		let joint = dom.insert(tip, InstanceBuilder::new(class)
			.with_property("Part0", Variant::Ref(root))
			.with_property("Part1", Variant::Ref(tip))
			.with_property("C0", cframe(Affine3A::from_translation(Vec3::Y)))
			.with_property("C1", cframe(Affine3A::from_translation(-Vec3::Y))));
		if explicit {
			dom.insert(root, InstanceBuilder::new("Bone").with_name("Tip").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(4.0, 1.0, 0.0)))));
		}
		// In the Folder case the unrelated model shares a root with the stationary link.
		let still = dom.insert(if holder == Some("Folder") { parent } else { workspace }, InstanceBuilder::new("Model").with_name("Separate"));
		dom.insert(still, link("Still", Vec3::X));
		(crate::scene::load::Document::new(dom), joint)
	}

	fn named_link<'a>(scene: &'a crate::scene::Scene, name: &str) -> &'a std::sync::Arc<crate::scene::Part> {
		scene.parts.iter().find(|part| part.path.ends_with(name)).unwrap()
	}

	fn link_vertex(scene: &crate::scene::Scene) -> Vec3 {
		tip_vertex(named_link(scene, "Root"))
	}

	fn tip_vertex(part: &crate::scene::Part) -> Vec3 {
		let point = 2.0 * Vec3::Y;
		let Some(skeleton) = &part.skeleton else { return point };
		let source = chain(Vec::new(), Vec::new(), Vec::new());
		bone_matrices(&source.bones, skeleton, &part.cframe, UNSCALED)[1].transform_point3(point)
	}

	#[test]
	fn joined_mesh_parts_follow_motion_across_workspace_roots() {
		use crate::scene::{extract, playback::Playback};
		let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
			{"at": 1, "target": "Workspace.Tip", "set": {"CFrame": [-1, 1, 0, 0, -1, 0, 1, 0, 0, 0, 0, 1]}},
			{"at": 2, "target": "Workspace.Tip", "set": {"CFrame": [1, 1, 0, 0, 1, 0, -1, 0, 0, 0, 0, 1]}}
		]})).unwrap();
		for (holder, explicit) in [(None, false), (Some("Folder"), false), (Some("Model"), false), (None, true)] {
			let (mut document, _) = workspace_links("Motor6D", holder, explicit);
			let mut reuse = None;
			let mut still = None;
			for time in [0.0, 1.5, 2.5, 0.5, 2.25, 1.25] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let reuse = reuse.get_or_insert_with(|| extract::RootReuse::new(&document, &resolved.touched()));
				let undo = resolved.apply_state(&mut document).unwrap();
				let scene = extract::extract_reusing(&document, reuse, &undo);
				let fresh = extract::extract(&document);
				let expected = if explicit {
					Vec3::new(4.0, 2.0, 0.0)
				} else if holder == Some("Model") || time < 1.0 {
					2.0 * Vec3::Y
				} else {
					Vec3::new(if time < 2.0 { -1.0 } else { 1.0 }, 1.0, 0.0)
				};
				assert_eq!(link_vertex(&fresh), expected);
				assert_eq!(link_vertex(&scene), expected, "{holder:?} at {time}");
				assert!(scene == fresh, "{holder:?} at {time}, explicit {explicit}");
				let current = named_link(&scene, "Still");
				assert!(std::sync::Arc::ptr_eq(still.get_or_insert_with(|| current.clone()), current));
				undo.restore(&mut document);
			}
		}
	}

	#[test]
	fn joined_mesh_parts_follow_retargeted_endpoints_on_seeks() {
		use crate::scene::{build::cframe, extract, playback::Playback};
		use rbx_dom_weak::{InstanceBuilder, types::{ContentId, Variant, Vector3}};

		for (endpoint, explicit) in [("Part0", false), ("Part0", true), ("Part1", false)] {
			let (mut document, joint) = workspace_links("Motor6D", Some("Folder"), false);
			let tip = document.dom.get_by_ref(joint).unwrap().parent();
			let root = named_link(&extract::extract(&document), "Root").referent.unwrap();
			let folder = document.dom.get_by_ref(root).unwrap().parent();
			if endpoint == "Part1" {
				// Reverse the joint and leave one end unset until the first action.
				let properties = &mut document.dom.get_by_ref_mut(joint).unwrap().properties;
				properties.insert("Part0".into(), Variant::Ref(tip));
				properties.remove(&rbx_dom_weak::ustr("Part1"));
				properties.insert("C0".into(), cframe(Affine3A::from_translation(-Vec3::Y)).into());
				properties.insert("C1".into(), cframe(Affine3A::from_translation(Vec3::Y)).into());
			}
			document.dom.insert(folder, InstanceBuilder::new("ObjectValue").with_property("Value", Variant::Ref(tip)));
			let other = document.dom.insert(folder, InstanceBuilder::new("MeshPart")
				.with_name("Other")
				.with_property("CFrame", cframe(Affine3A::IDENTITY))
				.with_property("Size", Vector3::new(2.0, 2.0, 2.0))
				.with_property("MeshId", ContentId::from("rbxasset://links.mesh"))
				.with_property("HasSkinnedMesh", true));
			if explicit {
				document.dom.insert(other, InstanceBuilder::new("Bone").with_name("Tip").with_property("CFrame", cframe(Affine3A::from_translation(Vec3::new(4.0, 1.0, 0.0)))));
			}
			let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
				{"at": 1, "target": document.path_of(joint), "set": {(endpoint): document.path_of(other)}},
				{"at": 1, "target": document.path_of(tip), "set": {"CFrame": [-1, 1, 0, 0, -1, 0, 1, 0, 0, 0, 0, 1]}},
				{"at": 2, "target": document.path_of(tip), "set": {"CFrame": [1, 1, 0, 0, 1, 0, -1, 0, 0, 0, 0, 1]}},
				{"at": 3, "target": document.path_of(joint), "set": {(endpoint): document.path_of(root)}}
			]})).unwrap();
			let mut reuse = None;
			let mut still = None;
			for time in [0.0, 1.5, 2.5, 3.5, 2.25, 1.25, 0.5, 3.25] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let reuse = reuse.get_or_insert_with(|| {
					let touched = resolved.touched();
					assert!(touched.contains(&other) && touched.contains(&root));
					extract::RootReuse::new(&document, &touched)
				});
				let undo = resolved.apply_state(&mut document).unwrap();
				let scene = extract::extract_reusing(&document, reuse, &undo);
				let fresh = extract::extract(&document);
				let rest = Vec3::Y * 2.0;
				let bent = Vec3::new(if time < 2.0 { -1.0 } else { 1.0 }, 1.0, 0.0);
				let expected = if explicit { Vec3::new(4.0, 2.0, 0.0) } else if (1.0..3.0).contains(&time) { bent } else { rest };
				assert_eq!(tip_vertex(named_link(&fresh, "Other")), expected);
				assert_eq!(tip_vertex(named_link(&scene, "Other")), expected, "at {time}, explicit {explicit}");
				assert_eq!(link_vertex(&scene), if time >= 3.0 { bent } else { rest });
				assert!(scene == fresh, "at {time}, explicit {explicit}");
				let current = named_link(&scene, "Still");
				assert!(std::sync::Arc::ptr_eq(still.get_or_insert_with(|| current.clone()), current));
				undo.restore(&mut document);
			}
		}
	}

	#[test]
	fn joined_mesh_parts_keep_sibling_models_when_connecting_a_folder() {
		use crate::scene::{build::cframe, extract, playback::Playback};
		use rbx_dom_weak::{InstanceBuilder, types::Variant};

		for (endpoint, nested, connected) in [
			("Part0", false, false), ("Part0", true, false), ("Part0", false, true), ("Part0", true, true),
			("Part1", false, false), ("Part1", true, false), ("Part1", false, true), ("Part1", true, true),
		] {
			let (mut document, joint) = workspace_links("Motor6D", Some("Folder"), false);
			let tip = document.dom.get_by_ref(joint).unwrap().parent();
			let initial = extract::extract(&document);
			let root = named_link(&initial, "Root").referent.unwrap();
			let still = named_link(&initial, "Still").referent.unwrap();
			let model = document.dom.get_by_ref(still).unwrap().parent();
			let inner = document.dom.get_by_ref(root).unwrap().parent();
			let outer = document.dom.get_by_ref(inner).unwrap().parent();
			if nested {
				let deep = document.dom.insert(inner, InstanceBuilder::new("Folder").with_name("Deep"));
				document.dom.transfer_within(root, deep);
			} else {
				document.dom.transfer_within(root, outer);
				document.dom.transfer_within(model, outer);
			}
			document.dom.get_by_ref_mut(tip).unwrap().properties.insert("Transparency".into(), Variant::Float32(1.0));
			let properties = &mut document.dom.get_by_ref_mut(joint).unwrap().properties;
			if endpoint == "Part1" {
				properties.insert("Part0".into(), Variant::Ref(tip));
				properties.insert("Part1".into(), Variant::Ref(root));
				properties.insert("C0".into(), cframe(Affine3A::from_translation(-Vec3::Y)).into());
				properties.insert("C1".into(), cframe(Affine3A::from_translation(Vec3::Y)).into());
			}
			if !connected {
				properties.remove(&rbx_dom_weak::ustr(endpoint));
			}
			let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
				{"at": 1, "target": document.path_of(joint), "set": {(endpoint): document.path_of(root)}},
				{"at": 1.75, "target": document.path_of(joint), "set": {(endpoint): document.path_of(root)}},
				{"at": 1, "target": document.path_of(tip), "set": {"CFrame": [-1, 1, 0, 0, -1, 0, 1, 0, 0, 0, 0, 1]}},
				{"at": 2, "target": document.path_of(tip), "set": {"CFrame": [1, 1, 0, 0, 1, 0, -1, 0, 0, 0, 0, 1]}},
				{"at": 3, "target": document.path_of(joint), "set": {(endpoint): null}}
			]})).unwrap();
			let mut reuse = None;
			let mut sibling = None;
			for time in [0.0, 1.5, 2.5, 3.5, 2.25, 1.25, 0.5, 3.25] {
				let resolved = playback.resolve_at(&document, time).unwrap();
				let reuse = reuse.get_or_insert_with(|| {
					let touched = resolved.touched();
					assert_eq!(touched.iter().filter(|&&id| id == root).count(), 1);
					assert!(!touched.contains(&still) && !touched.contains(&model));
					assert!(touched.iter().all(|id| id.is_some()));
					extract::RootReuse::new(&document, &touched)
				});
				let undo = resolved.apply_state(&mut document).unwrap();
				let scene = extract::extract_reusing(&document, reuse, &undo);
				let expected = if (1.0..3.0).contains(&time) { Vec3::new(if time < 2.0 { -1.0 } else { 1.0 }, 1.0, 0.0) } else { Vec3::Y * 2.0 };
				assert_eq!(link_vertex(&scene), expected, "{endpoint} at {time}");
				assert!(scene == extract::extract(&document), "{endpoint} at {time}");
				let current = named_link(&scene, "Still");
				assert!(std::sync::Arc::ptr_eq(sibling.get_or_insert_with(|| current.clone()), current), "{endpoint} at {time}, nested {nested}, connected {connected}");
				undo.restore(&mut document);
			}
		}
	}

	#[test]
	fn joined_mesh_parts_follow_a_joint_under_an_undrawn_camera() {
		use crate::scene::{build::cframe, extract, load::Document, playback::Playback};
		use rbx_dom_weak::InstanceBuilder;

		let (document, joint) = workspace_links("Motor6D", None, false);
		let mut dom = document.dom;
		let tip = dom.get_by_ref(joint).unwrap().parent();
		let camera = dom.insert(dom.get_by_ref(tip).unwrap().parent(), InstanceBuilder::new("Camera").with_name("View"));
		dom.transfer_within(joint, camera);
		dom.get_by_ref_mut(tip).unwrap().properties.insert("CFrame".into(), cframe(Affine3A::from_translation(Vec3::new(2.0, 2.0, 0.0))).into());
		let mut document = Document::new(dom);
		assert!(!document.roots.contains(&camera));
		let playback: Playback = serde_json::from_value(serde_json::json!({"actions": [
			{"at": 1, "target": document.path_of(joint), "set": {"Enabled": false}},
			{"at": 2, "target": document.path_of(joint), "set": {"Enabled": true}}
		]})).unwrap();
		let mut reuse = None;
		for time in [0.0, 1.5, 2.5, 1.25, 0.5] {
			let resolved = playback.resolve_at(&document, time).unwrap();
			assert_eq!(resolved.touched(), [joint]);
			let reuse = reuse.get_or_insert_with(|| extract::RootReuse::new(&document, &resolved.touched()));
			let undo = resolved.apply_state(&mut document).unwrap();
			let scene = extract::extract_reusing(&document, reuse, &undo);
			let fresh = extract::extract(&document);
			let x = if (1.0..2.0).contains(&time) { 0.0 } else { 2.0 };
			assert_eq!(link_vertex(&fresh), Vec3::new(x, 2.0, 0.0));
			assert_eq!(link_vertex(&scene), link_vertex(&fresh), "at {time}");
			assert!(scene == fresh, "at {time}");
			undo.restore(&mut document);
		}
	}

	#[test]
	fn joined_mesh_parts_follow_enabled_changes_at_both_ends() {
		use crate::scene::{build::cframe, extract, playback::Changes};
		for class in ["Motor6D", "Weld", "ManualWeld"] {
			for explicit in [false, true] {
				let (mut document, joint) = workspace_links(class, None, explicit);
				let tip = document.dom.get_by_ref(joint).unwrap().parent();
				document.dom.get_by_ref_mut(tip).unwrap().properties.insert("CFrame".into(), cframe(Affine3A::from_translation(Vec3::new(2.0, 2.0, 0.0))).into());
				let mut walk = extract::kept::KeptWalk::new(&document, false);
				for enabled in [false, true, false, true] {
					document.dom.get_by_ref_mut(joint).unwrap().properties.insert("Enabled".into(), enabled.into());
					walk.update_seen(&document, &Changes { props: vec![(joint, "Enabled".into())], ..Default::default() }, None);
					let fresh = extract::extract(&document);
					let x = if explicit { 4.0 } else if enabled { 2.0 } else { 0.0 };
					assert_eq!(link_vertex(&fresh), Vec3::new(x, 2.0, 0.0), "{class} enabled {enabled}");
					for name in ["Root", "Tip"] {
						assert_eq!(named_link(walk.scene(), name).skeleton, named_link(&fresh, name).skeleton, "{class} {name} enabled {enabled}");
					}
				}
			}
		}
	}

	#[test]
	fn rotated_tip_bends_its_vertices_about_the_joint() {
		let part = Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0));
		let source = chain(
			vec![vertex([0.0, 0.5, 0.0], [1.0, 0.0, 0.0]), vertex([0.0, 2.0, 0.0], [1.0, 0.0, 0.0]), vertex([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), vertex([1.0, 1.0, 0.0], [0.0, 0.0, 1.0])],
			vec![[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0; 4]],
			vec![[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0], [0.0; 4]],
		);
		let tip = part * Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2);
		let matrices = bone_matrices(&source.bones, &skeleton(&[("Root", part), ("Tip", tip)]), &part, UNSCALED);
		let skinned = skin(&source, &matrices, UNSCALED, Vec3A::new(-5.0, 0.0, 0.0));
		assert!(close(skinned[0].position, [0.0, 0.5, 0.0]));
		// one stud above the joint, turned a quarter about Z
		assert!(close(skinned[1].position, [-1.0, 1.0, 0.0]));
		assert!(close(skinned[1].normal, [0.0, 1.0, 0.0]));
		// the joint itself stays put whatever the blend
		assert!(close(skinned[2].position, [0.0, 1.0, 0.0]));
		// unweighted: on the world origin (doctor-unw), five studs left of the part
		assert!(close(skinned[3].position, [-5.0, 0.0, 0.0]));
	}

	#[test]
	fn missing_bone_follows_its_parent() {
		let part = Affine3A::IDENTITY;
		let source = chain(vec![vertex([0.0, 2.0, 0.0], [1.0, 0.0, 0.0])], vec![[1, 0, 0, 0]], vec![[1.0, 0.0, 0.0, 0.0]]);
		let root = Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2);
		let matrices = bone_matrices(&source.bones, &skeleton(&[("Root", root)]), &part, UNSCALED);
		assert!(close(skin(&source, &matrices, UNSCALED, Vec3A::ZERO)[0].position, [-2.0, 0.0, 0.0]));
		// nothing found: the bind pose
		assert!(bone_matrices(&source.bones, &skeleton(&[]), &part, UNSCALED).iter().all(is_identity));
	}

	#[test]
	fn skins_after_a_non_uniform_scale() {
		// Size / InitialSize (2, 1, 1): the tip's bind sits at (0, 1, 0) in the part, and a vertex one
		// mesh unit to its right two studs to its right; a quarter turn puts it two studs above
		let scale = MeshScale { scale: Vec3A::new(2.0, 1.0, 1.0), centre: Vec3A::ZERO };
		let part = Affine3A::IDENTITY;
		let source = chain(vec![vertex([1.0, 1.0, 0.0], [1.0, 0.0, 0.0])], vec![[1, 0, 0, 0]], vec![[1.0, 0.0, 0.0, 0.0]]);
		let tip = Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2);
		let matrices = bone_matrices(&source.bones, &skeleton(&[("Root", part), ("Tip", tip)]), &part, scale);
		let skinned = skin(&source, &matrices, scale, Vec3A::ZERO);
		// part space (0, 3, 0), stored in mesh space
		assert!(close(skinned[0].position, [0.0, 3.0, 0.0]));
		// the part's normal (1, 0, 0) turned to +Y; in mesh space a normal scales by S (still +Y)
		assert!(close(skinned[0].normal, [0.0, 1.0, 0.0]));
	}

	/// Bones that could not be had are asked for again once the renderer forgets what failed, and those it had are let go of with
	/// the other assets.
	#[test]
	fn a_skin_source_is_forgotten_with_the_other_assets() {
		let state = FixtureState::new("skin-source-forgotten");
		let assets = r_object_assets::Assets::with_provided(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = super::Renderer::new(crate::render::test_gpu(), assets).expect("renderer");
		let uri = "rbxassetid://42";
		assert!(renderer.load_skin_source(uri).is_err());
		renderer.assets.provide(uri, crate::render::vertex_colour_tests::quad_mesh([255; 4])).unwrap();
		assert!(renderer.load_skin_source(uri).is_err(), "that it failed is remembered");
		renderer.forget_failures();
		renderer.load_skin_source(uri).unwrap();
		renderer.assets.forget_provided();
		renderer.load_skin_source(uri).unwrap();
		renderer.release_assets();
		assert!(renderer.load_skin_source(uri).is_err(), "the last model's");
	}

	/// Guards stamping the local mesh URI in `Renderer::posed_mesh` (`self.skins.sources`): rewriting a
	/// local skinned `.mesh` file under the same path must reload its `SkinSource` instead of reusing
	/// the cached bind vertices / bone weights from the earlier version.
	#[test]
	fn rewriting_local_skinned_mesh_reloads_skin_source() {
		use std::sync::Arc;
		use super::Renderer;
		use crate::render::docs_meshes_tests::{WHITE, mesh_file, square};
		use crate::scene::Geometry;

		// a square `stretch` times as wide, its upper corners on the bone Tip
		let skinned = |stretch: f32| {
			let mut face = square(WHITE);
			for corner in &mut face.corners {
				corner.x *= stretch;
			}
			mesh_file(&[vec![face]], true)
		};

		let state = FixtureState::new("skin-source-stamp");
		let mesh_path = state.path().join("rig.mesh");
		let uri = file_uri(&mesh_path);

		let gpu = crate::render::test_gpu();
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = Renderer::new(gpu, assets).expect("renderer");

		let mut model = crate::scene::build::ModelBuilder::new("Rig");
		model.part(&crate::scene::build::PartSpec { name: "Body".into(), class: "MeshPart", size: Vec3::splat(2.0), ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let part = Arc::make_mut(&mut scene.parts[0]);
		part.geometry = Geometry::MeshPart { mesh: uri.clone(), initial_size: Vec3::splat(2.0), fidelity: 0 };
		// Rotate the Tip bone 90 degrees about Z (moves vertex (x, 2, 0) to (-2, 1 + x, 0)).
		part.skeleton = Some(Arc::new(skeleton(&[
			("Root", Affine3A::IDENTITY),
			("Tip", Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2)),
		])));

		std::fs::write(&mesh_path, skinned(1.0)).unwrap();
		let bind_a = renderer.load_mesh(&uri).unwrap();
		let (posed_a, _, _) = renderer.skinned(part, (bind_a, Affine3A::IDENTITY, false), None);

		std::fs::write(&mesh_path, skinned(5.0)).unwrap();
		let bind_b = renderer.load_mesh(&uri).unwrap();
		let (posed_b, _, _) = renderer.skinned(part, (bind_b, Affine3A::IDENTITY, false), None);

		assert!(
			(posed_b.drawn.1.y - posed_a.drawn.1.y).abs() > 2.0,
			"rewriting local skinned mesh must reload SkinSource (drawn_a={:?}, drawn_b={:?})",
			posed_a.drawn,
			posed_b.drawn
		);
	}

	/// A bind mesh of `count` vertices for `renderer`'s part of a rig, and the part itself with its Tip bone lifted by so many studs.
	fn liftable_part(renderer: &crate::render::Renderer, count: usize) -> (std::sync::Arc<crate::render::resources::GpuMesh>, impl Fn(usize) -> crate::scene::Part) {
		let uri = "rbxassetid://1";
		let vertices = (0..count).map(|index| vertex([index as f32 / count as f32, 1.0, 0.0], [0.0, 1.0, 0.0])).collect();
		renderer.skins.sources.insert_cached(crate::render::content_key(uri), chain(vertices, vec![[1, 0, 0, 0]; count], vec![[1.0, 0.0, 0.0, 0.0]; count]));
		let bind = std::sync::Arc::new(crate::render::resources::GpuMesh::upload(&renderer.gpu, "bind", &crate::render::geometry::block()));
		let mut model = crate::scene::build::ModelBuilder::new("Rig");
		model.part(&crate::scene::build::PartSpec { name: "Body".into(), class: "MeshPart", size: Vec3::ONE, ..Default::default() });
		let body = crate::scene::extract::extract(&model.into_document()).parts[0].clone();
		let lifted = move |lift: usize| {
			let mut part = (*body).clone();
			part.geometry = crate::scene::Geometry::MeshPart { mesh: uri.into(), initial_size: Vec3::ONE, fidelity: 0 };
			part.skeleton = Some(std::sync::Arc::new(skeleton(&[("Root", part.cframe), ("Tip", part.cframe * Affine3A::from_translation(Vec3::Y * (1.0 + lift as f32)))])));
			part
		};
		(bind, lifted)
	}

	/// A posed copy's vertices count towards the writes that are submitted as they pile up (`Gpu::uploaded`): of a pose met
	/// for the first time, of a kept one (its second time) and of a live view's part. Uncounted they all went with the next
	/// picture, and hundreds of large ones took a software adapter longer than the 60 s a picture waits for.
	#[test]
	fn a_posed_copy_counts_towards_the_uploads_submitted_early() {
		use crate::render::gpu::{Gpu, UPLOAD_FLUSH_BYTES};
		// (a device of its own, so that nobody else's submissions are counted)
		let gpu = std::sync::Arc::new(Gpu::new().expect("a GPU (or the software adapter)"));
		let state = FixtureState::new("posed-copy-uploads");
		let assets = r_object_assets::Assets::new(r_object_assets::AssetConfig { offline: true, ..r_object_assets::AssetConfig::new(state.path()) });
		let renderer = crate::render::Renderer::new(gpu.clone(), assets).expect("a renderer");
		let (bind, lifted) = liftable_part(&renderer, 8);
		for (what, live) in [("a new pose", None), ("a kept pose", None), ("a live part", Some(0))] {
			let before = gpu.submit([]);
			gpu.uploaded(UPLOAD_FLUSH_BYTES - 1);
			let made = renderer.skins.totals()[0];
			drop(renderer.skinned(&lifted(1), (bind.clone(), Affine3A::IDENTITY, false), live));
			assert_eq!(renderer.skins.totals()[0], made + 1, "{what}: one copy made");
			assert_eq!(gpu.submit([]).0 - before.0, 2, "{what}: its vertices fill the batch, which is submitted at once");
		}
	}

	/// Clips' frames ask for their characters' posed meshes on rayon's threads (each clip's producer; a
	/// service draws several clips at once). A pose met before is kept, made once: the thread making it
	/// must not take on another clip's part that waits for it (skinned on the pool, the first rounds hung).
	/// On a pool of the test's own, so a hang leaves the other tests theirs.
	#[test]
	fn clips_posing_one_large_mesh_share_its_kept_copies() {
		use rayon::prelude::*;

		let state = FixtureState::new("posed-mesh-clips");
		let renderer = state.renderer();
		// a mesh just large enough to be skinned on the pool (skin_with_bounds): every round uploads its four copies
		let (bind, lifted) = liftable_part(&renderer, 1 << 12);
		// one part in four poses, each met once before
		let poses: Vec<_> = (1..=4).map(lifted).collect();
		let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
		let (sender, receiver) = std::sync::mpsc::channel();
		// (the hang came in the first 32 rounds, 40 times of 40; these upload 52 MB, less than a batch of Gpu::uploaded,
		// so no round waits for a software adapter's copying, which can take a minute on a busy PC)
		let rounds = 60;
		std::thread::spawn(move || {
			let lift = |part: &crate::scene::Part| (renderer.skinned(part, (bind.clone(), Affine3A::IDENTITY, false), None).0.drawn.0.y - 1.0).round() as usize;
			// how far the poses lifted the mesh in all, and the copies made so far
			let mut lifts: usize = poses.iter().map(lift).sum();
			for _ in 0..rounds {
				let _ = sender.send((lifts, renderer.skins.totals()[0]));
				// the kept copies made again each round, asked for by several clips' producers at once
				renderer.skins.posed.shrink_to(0);
				lifts = std::thread::scope(|scope| {
					let clips: Vec<_> = (0..8).map(|_| scope.spawn(|| pool.install(|| poses.par_iter().map(lift).sum::<usize>()))).collect();
					clips.into_iter().map(|clip| clip.join().unwrap_or(0)).sum()
				});
			}
			let _ = sender.send((lifts, renderer.skins.totals()[0]));
		});
		for round in 0..=rounds {
			let drawn = receiver.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|error| panic!("round {round}: {error}, the clips waited on each other for a posed mesh"));
			assert_eq!(drawn, (if round == 0 { 10 } else { 80 }, 4 * (round + 1)), "round {round}: every clip's poses, each made once");
		}
	}

	#[test]
	fn skin_live_pose_into_matches_skin_with_bounds_and_skips_unchanged() {
		let part = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.45), Vec3::new(3.0, -2.0, 5.0));
		let local = Affine3A::from_scale_rotation_translation(Vec3::new(2.0, 1.5, 0.75), Quat::IDENTITY, Vec3::new(0.2, -0.3, 0.1));
		let mesh_scale = MeshScale::of(&local).expect("diagonal local");
		let source = chain(
			vec![
				vertex([0.0, 0.5, 0.0], [1.0, 0.0, 0.0]),
				vertex([0.5, 2.0, 0.25], [0.0, 1.0, 0.0]),
				vertex([0.25, 1.0, -0.5], [0.0, 0.0, 1.0]),
				vertex([1.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
			],
			vec![[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0; 4]],
			vec![[1.0, 0.0, 0.0, 0.0], [0.25, 0.75, 0.0, 0.0], [0.6, 0.4, 0.0, 0.0], [0.0; 4]],
		);
		let tip = part * Affine3A::from_translation(Vec3::Y) * Affine3A::from_rotation_z(0.6);
		let skel = skeleton(&[("Root", part), ("Tip", tip)]);
		let matrices = bone_matrices(&source.bones, &skel, &part, mesh_scale);
		let origin = part.inverse().translation;
		let (expected_verts, expected_drawn) = super::skin_with_bounds(&source, &matrices, mesh_scale, origin, true);

		let mut out = vec![bytemuck::Zeroable::zeroed(); source.vertices.len()];
		let first = super::skin_live_pose_into(&source, &skel, &part, &local, None, false, &mut out);
		let pose = match first {
			super::SkinLiveOutcome::Updated { pose, drawn, .. } => {
				assert_eq!(drawn, expected_drawn);
				assert_eq!(bytemuck::cast_slice::<_, u8>(&out), bytemuck::cast_slice::<_, u8>(&expected_verts));
				pose
			}
			_ => panic!("expected Updated"),
		};
		// Same pose hash -> must return Unchanged without touching `out`.
		let second = super::skin_live_pose_into(&source, &skel, &part, &local, Some(pose), false, &mut out);
		assert!(matches!(second, super::SkinLiveOutcome::Unchanged));

		// Empty skeleton (bind pose) -> must return BindPose.
		let empty_skel = skeleton(&[]);
		let third = super::skin_live_pose_into(&source, &empty_skel, &part, &local, Some(pose), false, &mut out);
		assert!(matches!(third, super::SkinLiveOutcome::BindPose));
	}

	#[test]
	fn skin_cache_keys_distinguish_sub_quantization_poses() {
		let mut h_a = 0xcbf29ce484222325u64;
		let mut h_b = 0xcbf29ce484222325u64;
		let mut h_neg0 = 0xcbf29ce484222325u64;
		let mut h_pos0 = 0xcbf29ce484222325u64;
		super::hash_values_exact(&mut h_a, [1.0f32, 0.0, 0.5]);
		super::hash_values_exact(&mut h_b, [1.0f32, 1e-6, 0.5]);
		super::hash_values_exact(&mut h_neg0, [-0.0f32, 1.0]);
		super::hash_values_exact(&mut h_pos0, [0.0f32, 1.0]);
		assert_ne!(h_a, h_b, "exact keys must not collide across poses differing by < 1/65536");
		assert_eq!(h_neg0, h_pos0, "-0.0 and +0.0 must canonicalize to the same key");

		let mut q_a = 0xcbf29ce484222325u64;
		let mut q_b = 0xcbf29ce484222325u64;
		super::hash_values(&mut q_a, [1.0f32, 0.0, 0.5]);
		super::hash_values(&mut q_b, [1.0f32, 1e-6, 0.5]);
		assert_eq!(q_a, q_b, "legacy quantized keys collide on 1e-6 delta");
	}
