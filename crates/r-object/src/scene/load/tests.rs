	/// An old name is of one type and has the same new names in every class that has it, so that a value can be judged by the
	/// name alone.
	#[test]
	fn an_old_name_is_the_same_property_in_every_class() {
		let database = rbx_reflection_database::get_bundled();
		let mut found = std::collections::BTreeSet::new();
		for (&class, descriptor) in &database.classes {
			for &name in database.superclasses_iter(descriptor).flat_map(|class| class.properties.keys()) {
				if let Some(replaced) = super::replaced(class, name) {
					let named = super::replaced_name(name).unwrap();
					assert_eq!((named.old, named.new_names()), (replaced.old, replaced.new_names()), "{class}.{name}");
					found.insert(name);
				}
			}
		}
		assert!(["BrickColor", "CornerRadius", "Font", "IgnoreGuiInset"].iter().all(|name| found.contains(name)), "{found:?}");
	}

	use super::split_path;

	/// What a place lends another scene, as text: its environment, its materials, and its copied Lighting and Clouds written out.
	fn look(document: &super::Document) -> (String, String, Option<Vec<u8>>) {
		let copy = super::LightingCopy::of(document).map(|copy| {
			let mut bytes = Vec::new();
			rbx_binary::to_writer(&mut bytes, &copy.dom, copy.dom.root().children()).unwrap();
			bytes
		});
		(format!("{:?}", crate::scene::extract::environment(document)), format!("{:?}", crate::scene::extract::materials(document)), copy)
	}

	fn assert_the_same_look(bytes: &[u8], what: &str) {
		let (whole, settings) = (look(&super::read_bytes(bytes).unwrap()), look(&super::read_settings(bytes).unwrap()));
		assert_eq!(settings.0, whole.0, "{what}: environment");
		assert_eq!(settings.1, whole.1, "{what}: materials");
		assert!(settings.2 == whole.2, "{what}: the copied Lighting");
	}

	fn binary(dom: &rbx_dom_weak::WeakDom) -> Vec<u8> {
		let mut bytes = Vec::new();
		rbx_binary::to_writer(&mut bytes, dom, dom.root().children()).unwrap();
		bytes
	}

	/// A place whose look is spread as far as a look can be: post effects on a CurrentCamera inside a model, Clouds beside
	/// disabled ones, variants in folders, and among all of it the classes the rest of the place is made of.
	fn a_place_with_a_look() -> rbx_dom_weak::WeakDom {
		use rbx_dom_weak::{InstanceBuilder as New, WeakDom};
		let effect = |class: &str, name: &str, size: f32| New::new(class).with_name(name).with_property(name, size);
		let camera = New::new("Camera").with_name("Shown").with_child(effect("BlurEffect", "Size", 7.0));
		let shown = camera.referent();
		let part = |name: &str| New::new("Part").with_name(name).with_child(New::new("StringValue").with_property("Value", "x".repeat(50)));
		WeakDom::new(New::new("DataModel").with_children([
			New::new("Workspace").with_property("CurrentCamera", shown).with_children([
				part("Floor"),
				New::new("Camera").with_name("First").with_child(effect("BlurEffect", "Size", 3.0)),
				New::new("Model").with_child(New::new("Folder").with_child(camera).with_child(part("Wall"))),
				New::new("Terrain").with_children([
					New::new("Clouds").with_property("Enabled", false).with_property("Cover", 0.1f32),
					New::new("Clouds").with_property("Enabled", true).with_property("Cover", 0.7f32),
				]),
			]),
			New::new("ReplicatedStorage").with_children([part("Kept"), New::new("Lighting").with_property("ClockTime", 3.0f32), New::new("MaterialVariant").with_name("Elsewhere")]),
			New::new("Lighting").with_property("ClockTime", 9.5f32).with_property("Brightness", 2.5f32).with_children([
				effect("BloomEffect", "Size", 24.0),
				New::new("Atmosphere").with_property("Density", 0.4f32),
				New::new("Folder").with_child(part("Lamp")),
			]),
			New::new("MaterialService").with_child(New::new("Folder").with_child(New::new("MaterialVariant").with_name("Moss").with_property("StudsPerTile", 4.0f32))),
		]))
	}

	/// A place read for its look alone lends what it lends read whole, and holds nothing else.
	#[test]
	fn a_place_read_for_its_look_lends_the_same() {
		let place = a_place_with_a_look();
		let bytes = binary(&place);
		assert_the_same_look(&bytes, "the place");
		let settings = super::read_settings(&bytes).unwrap();
		let names: std::collections::BTreeSet<&str> = settings.dom.descendants().map(|instance| instance.name.as_str()).collect();
		assert!(["Shown", "First", "Lamp", "Moss"].iter().all(|name| names.contains(name)), "{names:?}");
		assert!(["Floor", "Wall", "Kept", "Elsewhere", "ReplicatedStorage"].iter().all(|name| !names.contains(name)), "{names:?}");
		let environment = crate::scene::extract::environment(&settings).unwrap();
		assert_eq!((environment.clock_time, environment.clouds.unwrap().cover), (9.5, 0.7));

		// without a camera it names, a Lighting, a MaterialService or Clouds
		for class in ["Camera", "Lighting", "MaterialService", "Clouds", "Terrain"] {
			let mut place = a_place_with_a_look();
			let gone: Vec<_> = place.descendants().filter(|instance| instance.class == class).map(|instance| instance.referent()).collect();
			gone.into_iter().for_each(|referent| place.destroy(referent));
			assert_the_same_look(&binary(&place), class);
		}
	}

	/// A model lends the variants standing anywhere in it, so it is read whole.
	#[test]
	fn a_model_read_for_its_look_is_read_whole() {
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		let variant = InstanceBuilder::new("MaterialVariant").with_name("Moss");
		let bytes = binary(&WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Model").with_children([variant, InstanceBuilder::new("Part")]))));
		assert_the_same_look(&bytes, "the model");
		assert_eq!(super::read_settings(&bytes).unwrap().dom.descendants().count(), super::read_bytes(&bytes).unwrap().dom.descendants().count());
	}

	/// Every place among the recorded scenes lends the same look read either way.
	#[test]
	fn the_recorded_places_lend_the_same_read_for_their_look() {
		let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/recorded");
		let mut places = 0;
		for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.extension().is_some_and(|extension| extension == "rbxl")) {
			assert_the_same_look(&std::fs::read(&path).unwrap(), &path.display().to_string());
			places += 1;
		}
		assert!(places > 100, "{places}");
	}

	/// A place with any one byte changed is refused or read for its look: never a panic.
	#[test]
	fn a_damaged_place_read_for_its_look_never_panics() {
		let whole = binary(&a_place_with_a_look());
		for at in 0..whole.len() {
			for value in [0, 1, 0x7f, 0xff, whole[at] ^ 0x10] {
				let mut bytes = whole.clone();
				bytes[at] = value;
				let _ = r_object_archive::place_settings(&bytes, &r_object_archive::Limits::default());
			}
			// (what is left of it is the parser's, as in `a_damaged_binary_model_is_refused`: it reserves memory for a count within a
			// chunk, so none is made large here)
			if at >= 16 {
				let mut bytes = whole.clone();
				bytes[at] ^= 1;
				let _ = super::read_settings(&bytes);
			}
			assert!(super::read_settings(&whole[..at]).is_err());
		}
	}

	/// A binary model with any one byte changed after its magic and version is refused or read, and one cut short after
	/// its magic is refused: never a panic, and no memory reserved for a count or a length the file cannot hold.
	#[test]
	fn a_damaged_binary_model_is_refused() {
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model").with_child(InstanceBuilder::new("Part").with_child(InstanceBuilder::new("Decal"))));
		let mut whole = Vec::new();
		rbx_binary::to_writer(&mut whole, &dom, &[model]).unwrap();
		assert!(super::read_bytes(&whole).is_ok());
		for at in 16..whole.len() {
			let mut damaged = whole.clone();
			damaged[at] ^= 1;
			let _ = super::read_bytes(&damaged);
		}
		// (within the last chunk's `</roblox>` too)
		for end in 14..whole.len() {
			let error = format!("{:#}", super::read_bytes(&whole[..end]).err().unwrap());
			assert_eq!(error, "binary model: the file is cut short", "{end} of {} bytes", whole.len());
		}
	}

	/// What a binary model is refused for, by the number changed in its headers: the reader would reserve memory for the
	/// counts and the size, and panic on the reserved field.
	#[test]
	fn a_binary_model_with_impossible_headers_says_what_is_wrong() {
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let model = dom.insert(dom.root_ref(), InstanceBuilder::new("Model"));
		let mut whole = Vec::new();
		rbx_binary::to_writer(&mut whole, &dom, &[model]).unwrap();
		// the first chunk's header follows the file's 32 bytes: name, compressed size, size, reserved
		for (at, value, message) in [
			(14, 1, "file version 1 is not supported"),
			(16, u32::MAX, "the file is damaged"),
			(20, u32::MAX, "the file is damaged"),
			(36, u32::MAX, "the file is cut short"),
			(40, u32::MAX, "the file is damaged"),
			(44, 1, "the file is damaged"),
		] {
			let mut changed = whole.clone();
			// (the version is two bytes, and the count of classes after it is not read then)
			changed[at..at + 4].copy_from_slice(&u32::to_le_bytes(value));
			let error = format!("{:#}", super::read_bytes(&changed).err().unwrap());
			assert_eq!(error, format!("binary model: {message}"), "{value} at {at}");
		}
	}

	/// A count inside a chunk that the chunk cannot hold is refused like any other damage: no memory is reserved for it. Room for
	/// these would be tens of gigabytes, and a reservation that fails ends the program.
	#[test]
	fn a_count_no_chunk_can_hold_reserves_nothing() {
		let file = |chunks: &[(&[u8; 4], Vec<u8>)]| {
			let mut bytes = [&b"<roblox!\x89\xff\x0d\x0a\x1a\x0a"[..], &[0, 0], &1u32.to_le_bytes(), &1u32.to_le_bytes(), &[0; 8]].concat();
			for (name, payload) in chunks {
				// (stored as it is: no compressed size)
				bytes.extend([&name[..], &[0; 4], &(payload.len() as u32).to_le_bytes(), &[0; 4], payload].concat());
			}
			bytes
		};
		let text = |text: &str| [&(text.len() as u32).to_le_bytes()[..], text.as_bytes()].concat();
		let most = u32::MAX.to_le_bytes();
		let class = |count: [u8; 4]| [&[0; 4][..], &text("ParticleEmitter"), &[0], &count, &[0; 4]].concat();
		let property = |name: &str, kind: u8, value: &[u8]| (b"PROP", [&[0; 4][..], &text(name), &[kind], value].concat());
		let attributes = |first: &[u8]| {
			let bytes = [&1u32.to_le_bytes()[..], first].concat();
			property("AttributesSerialize", 0x01, &[&(bytes.len() as u32).to_le_bytes()[..], &bytes].concat())
		};
		let parents = |count: [u8; 4]| [&[0][..], &count, &[0; 4], &[0, 0, 0, 1]].concat();
		let one = 1u32.to_le_bytes();
		let whole = |claims: Vec<(&'static [u8; 4], Vec<u8>)>| {
			file(&[vec![(b"INST", class(one))], claims, vec![(b"PRNT", parents(one)), (b"END\0", b"</roblox>".to_vec())]].concat())
		};
		assert!(super::read_bytes(&whole(vec![])).is_ok());
		for (what, bytes) in [
			("metadata", whole(vec![(b"META", most.to_vec())])),
			("a colour's points", whole(vec![property("Color", 0x16, &most)])),
			("a size's points", whole(vec![property("Size", 0x15, &most)])),
			("addresses", whole(vec![property("TextureContent", 0x22, &[&[0; 4][..], &most].concat())])),
			("instances", file(&[(b"INST", class(most)), (b"PRNT", parents(one)), (b"END\0", b"</roblox>".to_vec())])),
			("parents", file(&[(b"INST", class(one)), (b"PRNT", parents(most)), (b"END\0", b"</roblox>".to_vec())])),
		] {
			assert!(super::read_bytes(&bytes).is_err(), "{what}");
		}
		// Attributes that can't be read stay the bytes they are, and the file opens
		for (what, first) in [
			("an attribute's name", most.to_vec()),
			("an attribute's text", [&text("a")[..], &[0x02], &most].concat()),
			("an attribute's sizes", [&text("a")[..], &[0x17], &most].concat()),
			("an attribute's colours", [&text("a")[..], &[0x19], &most].concat()),
		] {
			assert!(super::read_bytes(&whole(vec![attributes(&first)])).is_ok(), "{what}");
		}
	}

	/// Every binary place this repository keeps loads.
	#[test]
	fn the_repositorys_own_places_load() {
		let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
		let mut loaded = 0;
		for folder in ["fixtures", "fixtures/recorded", "tools/board", "tools/board/places"] {
			let Ok(files) = std::fs::read_dir(root.join(folder)) else { continue };
			for path in files.map(|file| file.unwrap().path()) {
				if path.extension().is_some_and(|extension| extension == "rbxl" || extension == "rbxm") {
					let document = super::read_file(&path).unwrap_or_else(|error| panic!("{error:#}"));
					assert!(!document.dom.root().children().is_empty(), "{} is empty", path.display());
					loaded += 1;
				}
			}
		}
		assert!(loaded > 0, "no places under {}", root.display());
	}

	/// A file whose ParticleEmitters mix the two generations of their texture: a writer that knows only
	/// the old Texture (Lune 0.10.2's) saving a script-made emitter beside ones Studio saved with
	/// TextureContent. The binary format holds a property for every instance of a class, so each emitter
	/// gets the other generation's empty default; every emitter keeps its own texture, and one saved
	/// without any stays without.
	#[test]
	fn mixed_content_generations_keep_each_instances_texture() {
		use rbx_dom_weak::types::{Content, ContentId};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		use rbx_reflection::{PropertyKind, PropertySerialization};

		let mut writer = rbx_reflection_database::get_bundled().clone();
		let emitter = writer.classes.get_mut("ParticleEmitter").unwrap();
		emitter.properties.get_mut("Texture").unwrap().kind = PropertyKind::Canonical { serialization: PropertySerialization::Serializes };
		emitter.default_properties.remove("Texture");
		emitter.default_properties.remove("TextureContent");
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let model = dom.insert(root, InstanceBuilder::new("Model").with_name("Effect"));
		let part = dom.insert(model, InstanceBuilder::new("Part").with_name("Rock"));
		dom.insert(part, InstanceBuilder::new("ParticleEmitter").with_name("Scripted").with_property("Texture", ContentId::from("rbxassetid://1")));
		dom.insert(part, InstanceBuilder::new("ParticleEmitter").with_name("Saved").with_property("TextureContent", Content::from_uri("rbxassetid://2")));
		dom.insert(part, InstanceBuilder::new("ParticleEmitter").with_name("Bare").with_property("TextureContent", Content::none()));
		let mut bytes = Vec::new();
		rbx_binary::Serializer::new().reflection_database(&writer).serialize(&mut bytes, &dom, &[model]).unwrap();

		let document = super::read_bytes(&bytes).unwrap();
		let scene = crate::scene::extract::extract(&document);
		let texture = |name: &str| scene.particles.iter().find(|emitter| emitter.path.ends_with(name)).unwrap().texture.clone();
		assert_eq!(texture("Scripted").as_deref(), Some("rbxassetid://1"));
		assert_eq!(texture("Saved").as_deref(), Some("rbxassetid://2"));
		assert_eq!(texture("Bare"), None);
		// the old property folds into the new one, as the readers' own migration leaves a file
		assert!(document.dom.descendants().all(|instance| !instance.properties.contains_key(&rbx_dom_weak::ustr("Texture"))));
	}

	/// The newest properties r-object reads, which the reflection database of Roblox 741 didn't have, are read from an XML file as from a
	/// binary one.
	#[test]
	fn an_xml_file_keeps_the_newest_properties() {
		use rbx_dom_weak::types::{Content, Enum, NumberRange, NumberSequence, NumberSequenceKeypoint, Variant};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let on = Variant::from(true);
		let item = Variant::from(Enum::from_u32(1));
		let number = Variant::from(2.5f32);
		let content = Variant::from(Content::from_uri("rbxassetid://1"));
		let range = Variant::from(NumberRange::new(10.0, 20.0));
		let sequence = Variant::from(NumberSequence { keypoints: vec![NumberSequenceKeypoint::new(0.0, 0.5, 0.0), NumberSequenceKeypoint::new(1.0, 2.0, 0.0)] });
		let mut newer: Vec<(&str, &str, &Variant)> = vec![
			("Atmosphere", "StartDistance", &number),
			("Camera", "OrthographicMode", &item),
			("Camera", "OrthographicSize", &number),
			("Camera", "ProjectionType", &item),
			("Decal", "ResampleMode", &item),
			("Lighting", "AmbientOcclusionIntensity", &number),
			("Texture", "ResampleMode", &item),
		];
		newer.extend(["Box", "Cone", "Cylinder", "Image", "Pyramid", "Sphere"].map(|shape| (shape, "DoubleSided", &on)));
		newer.extend(["DetailEnabled", "WarpEnabled"].map(|name| ("ParticleEmitter", name, &on)));
		newer.extend(["DetailContent", "WarpContent"].map(|name| ("ParticleEmitter", name, &content)));
		newer.extend(["DetailRotation", "DetailRotSpeed", "WarpRotation", "WarpRotSpeed"].map(|name| ("ParticleEmitter", name, &range)));
		newer.extend(["DetailScrollSpeedX", "DetailScrollSpeedY", "DetailSize", "DetailSquash", "WarpScrollSpeedX", "WarpScrollSpeedY", "WarpSize", "WarpSquash"].map(|name| ("ParticleEmitter", name, &sequence)));
		newer.extend(["AlphaErosion", "BaseWarpStrength", "DetailWarpStrength"].map(|name| ("ParticleEmitter", name, &sequence)));

		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		for &(class, name, value) in &newer {
			let class = if name == "DoubleSided" { format!("{class}HandleAdornment") } else { class.to_string() };
			dom.insert(dom.root_ref(), InstanceBuilder::new(class).with_property(name, value.clone()));
		}
		let (mut xml, mut binary) = (Vec::new(), Vec::new());
		rbx_xml::to_writer(&mut xml, &dom, dom.root().children(), rbx_xml::EncodeOptions::new().property_behavior(rbx_xml::EncodePropertyBehavior::WriteUnknown)).unwrap();
		rbx_binary::to_writer(&mut binary, &dom, dom.root().children()).unwrap();
		for (form, bytes) in [("XML", xml), ("binary", binary)] {
			let dom = super::read_bytes(&bytes).unwrap().dom;
			for (&referent, &(_, name, value)) in dom.root().children().iter().zip(&newer) {
				let instance = dom.get_by_ref(referent).unwrap();
				assert_eq!(instance.properties.get(&rbx_dom_weak::ustr(name)), Some(value), "{}.{name} in {form}", instance.class);
			}
		}
	}

	/// A file's SpecialMesh with a TextureId is a FileMesh whatever MeshType the file keeps for it, and one with a MeshId alone keeps
	/// it, as Studio opens them, in a binary and an XML file; a recording's keeps the MeshType its game had
	#[test]
	fn a_files_special_mesh_with_a_texture_is_a_file_mesh() {
		use crate::scene::Geometry;
		use crate::scene::extract::{extract, mesh_type};
		let part = |name: &str, kind: u32, ids: &[&str]| {
			let ids: String = ids.iter().map(|id| format!(r#"<Content name="{id}"><url>rbxassetid://1</url></Content>"#)).collect();
			format!(
				r#"<Item class="Part" referent="{name}"><Properties><string name="Name">{name}</string></Properties><Item class="SpecialMesh" referent="{name}M"><Properties><token name="MeshType">{kind}</token>{ids}</Properties></Item></Item>"#
			)
		};
		let mut parts = String::new();
		let mut expected = Vec::new();
		for kind in [mesh_type::HEAD, mesh_type::SPHERE] {
			for (ids, read) in [(&["MeshId"][..], kind), (&["TextureId"][..], mesh_type::FILE_MESH), (&["MeshId", "TextureId"][..], mesh_type::FILE_MESH), (&[][..], kind)] {
				let name = format!("{}{kind}", ["None", "One", "Both"][ids.len()]) + ids.first().unwrap_or(&"");
				parts.push_str(&part(&name, kind, ids));
				expected.push((name, kind, read));
			}
		}
		let xml = format!(r#"<roblox version="4"><Item class="Model" referent="Root"><Properties><string name="Name">Meshes</string></Properties>{parts}</Item></roblox>"#);
		let dom = rbx_xml::from_str_default(&xml).unwrap();
		let mut binary = Vec::new();
		rbx_binary::to_writer(&mut binary, &dom, dom.root().children()).unwrap();
		for bytes in [xml.as_bytes(), binary.as_slice()] {
			for recorded in [false, true] {
				let scene = extract(&super::read_bytes_as(bytes, recorded).unwrap());
				for (name, stored, read) in &expected {
					let Geometry::Special { mesh_type, .. } = scene.parts.iter().find(|part| part.path.ends_with(name.as_str())).unwrap().geometry else {
						panic!("{name} has a SpecialMesh");
					};
					assert_eq!(mesh_type, if recorded { *stored } else { *read }, "{name}, recorded: {recorded}");
				}
			}
		}
	}

	/// A SpecialMesh with a MeshId whose file holds no MeshType for it is a FileMesh, and a Head without one or with a blank one; a
	/// recording's stays a Head, which is the type's default (studio-automation parity-inbox-158, two takes that are alike).
	#[test]
	fn a_files_special_mesh_without_a_mesh_type_is_a_file_mesh_with_a_mesh_id() {
		use crate::scene::Geometry;
		use crate::scene::extract::{extract, mesh_type};
		for (uri, file) in [("rbxasset://avatar/heads/head.mesh", mesh_type::FILE_MESH), ("", mesh_type::HEAD), ("   ", mesh_type::HEAD)] {
			let xml = format!(
				r#"<roblox version="4"><Item class="Part" referent="P"><Properties><string name="Name">P</string></Properties><Item class="SpecialMesh" referent="M"><Properties><Content name="MeshId"><url>{uri}</url></Content></Properties></Item></Item></roblox>"#
			);
			for (recorded, expected) in [(false, file), (true, mesh_type::HEAD)] {
				let scene = extract(&super::read_bytes_as(xml.as_bytes(), recorded).unwrap());
				let Geometry::Special { mesh_type, .. } = scene.parts[0].geometry else { panic!("P has a SpecialMesh") };
				assert_eq!(mesh_type, expected, "MeshId {uri:?}, recorded: {recorded}");
			}
		}
	}

	/// A file's SpecialMesh shows its texture whatever MeshType the file keeps, on a character's Head and on a part alone: it is read
	/// as a FileMesh, the one MeshType that shows one. A recording's under another MeshType shows none, as in the running game.
	#[test]
	fn a_files_textured_special_mesh_shows_its_texture() {
		use crate::scene::extract::{extract, mesh_type};
		for kind in 0..=13 {
			for name in ["Head", "Hat"] {
				for id in ["TextureId", "TextureContent"] {
					let id = match id {
						"TextureId" => r#"<Content name="TextureId"><url>rbxasset://textures/face.png</url></Content>"#,
						_ => r#"<Content name="TextureContent"><uri>rbxasset://textures/face.png</uri></Content>"#,
					};
					let xml = format!(
						r#"<roblox version="4"><Item class="Model" referent="Rig"><Properties><string name="Name">Rig</string></Properties><Item class="Humanoid" referent="H"></Item><Item class="Part" referent="P"><Properties><string name="Name">{name}</string></Properties><Item class="SpecialMesh" referent="M"><Properties><token name="MeshType">{kind}</token>{id}</Properties></Item></Item></Item></roblox>"#
					);
					for recorded in [false, true] {
						let scene = extract(&super::read_bytes_as(xml.as_bytes(), recorded).unwrap());
						assert_eq!(scene.parts[0].texture.is_some(), !recorded || kind == mesh_type::FILE_MESH, "MeshType {kind} on a {name}, {id}, recorded: {recorded}");
					}
				}
			}
		}
	}

	/// A character whose limbs were painted after its BodyColors wrote them: a file draws the BodyColors' colours on the parts before it, if
	/// the Humanoid is before it too, and the paint on the others (Studio 0.751, R6 and R15: opened places, imported models and
	/// SerializationService's). A recording whose parts hold what the BodyColors wrote draws the parts' own, whatever the order (a clone
	/// painted before it is placed); one of the format before that draws the BodyColors' on all of them
	#[test]
	fn a_files_body_colors_colour_the_limbs_before_it_and_a_recordings_none() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Color3uint8, Content, Enum};
		let (skin, paint) = (glam::Vec3::new(204.0, 51.0, 0.0) / 255.0, glam::Vec3::new(40.0, 60.0, 110.0) / 255.0);
		for (rig, class, torso, arm) in [(0, "Part", "Torso", "Left Arm"), (1, "MeshPart", "UpperTorso", "LeftHand")] {
			let orders = [
				(["Torso", "Humanoid", "BodyColors", "Arm"], skin, paint),
				(["Humanoid", "Torso", "Arm", "BodyColors"], skin, skin),
				(["BodyColors", "Humanoid", "Torso", "Arm"], paint, paint),
				(["Torso", "Arm", "BodyColors", "Humanoid"], paint, paint),
			];
			for ((order, torso_in_a_file, arm_in_a_file), dressed) in orders.into_iter().flat_map(|order| [(order, true), (order, false)]) {
				let mut model = crate::scene::build::ModelBuilder::new("Rig");
				let root = model.model;
				if dressed {
					model.child(root, InstanceBuilder::new("Shirt").with_property("ShirtTemplateContent", Content::from_uri("rbxassetid://1")));
				}
				for name in order {
					model.child(root, match name {
						"Humanoid" => InstanceBuilder::new(name).with_property("RigType", Enum::from_u32(rig)),
						"BodyColors" => InstanceBuilder::new(name).with_property("TorsoColor3", Color3::new(0.8001, 0.2001, 0.0)).with_property("LeftArmColor3", Color3::new(0.8001, 0.2001, 0.0)),
						_ => InstanceBuilder::new(class).with_name(if name == "Torso" { torso } else { arm }).with_property("Color", Color3uint8::new(40, 60, 110)),
					});
				}
				let bytes = model.to_rbxm().unwrap();
				for (recorded, version) in [(false, None), (true, None), (true, Some(2))] {
					let mut document = super::read_bytes_as(&bytes, recorded).unwrap();
					crate::scene::Playback { play: recorded, playback_version: version, ..Default::default() }.played_on(&mut document);
					assert!(document.notes.is_empty(), "{:?}", document.notes);
					let scene = crate::scene::extract::extract(&document);
					for (limb, region, read) in [(torso, 0, torso_in_a_file), (arm, if rig == 0 { 1 } else { 0 }, arm_in_a_file)] {
						let part = scene.parts.iter().find(|part| part.path.ends_with(limb)).unwrap();
						let expected = match (recorded, version) {
							(false, _) => read,
							(true, None) => skin,
							(true, Some(_)) => paint,
						};
						assert_eq!(part.color, expected, "{limb}, {order:?}, recorded: {recorded} {version:?}");
						assert_eq!(part.composite.as_ref().map(|composite| composite.colors[region]), dressed.then_some(expected.to_array()), "{limb}'s clothing, {order:?}, recorded: {recorded} {version:?}");
					}
				}
			}
		}
	}

	/// Which children of a file's character its BodyColors writes: the first BasePart of a limb's name, past a Folder of that name; by the
	/// RigType of the first of two Humanoids; those of a WorldModel as a Model's, of a Folder none (Studio 0.751.0.7511605, a place's
	/// limbs as its server reads them first, two takes from separate sessions, recorded with our own automation)
	#[test]
	fn a_files_body_colors_colour_the_first_part_of_each_name() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Color3uint8, Enum};
		let cases: [(&str, &str, &[&str], &[&str]); 7] = [
			("a Model", "Model", &["R6", "Head", "Torso", "Left Arm"], &["Head", "Torso", "Left Arm"]),
			("a WorldModel", "WorldModel", &["R6", "Head", "Torso", "Left Arm"], &["Head", "Torso", "Left Arm"]),
			("a Folder", "Folder", &["R6", "Head", "Torso", "Left Arm"], &[]),
			("a Folder named Head before the part", "Model", &["R6", "Folder", "Head", "Torso"], &["Head", "Torso"]),
			("a Folder named Head after the part", "Model", &["R6", "Head", "Folder", "Torso"], &["Head", "Torso"]),
			("an R6 Humanoid before an R15 one", "Model", &["R6", "R15", "Head", "Torso", "UpperTorso"], &["Head", "Torso"]),
			("an R15 Humanoid before an R6 one", "Model", &["R15", "R6", "Head", "Torso", "UpperTorso"], &["Head", "UpperTorso"]),
		];
		let (own, colour) = (Color3uint8::new(40, 60, 110), Color3::new(160.0 / 255.0, 80.0 / 255.0, 200.0 / 255.0));
		for (case, class, children, written) in cases {
			let mut model = crate::scene::build::ModelBuilder::new("Top");
			let top = model.model;
			let character = model.child(top, InstanceBuilder::new(class));
			for &child in children {
				model.child(character, match child {
					"R6" | "R15" => InstanceBuilder::new("Humanoid").with_property("RigType", Enum::from_u32(u32::from(child == "R15"))),
					"Folder" => InstanceBuilder::new("Folder").with_name("Head"),
					limb => InstanceBuilder::new("Part").with_name(limb).with_property("Color", own),
				});
			}
			let names = ["HeadColor3", "TorsoColor3", "LeftArmColor3", "RightArmColor3", "LeftLegColor3", "RightLegColor3"];
			model.child(character, InstanceBuilder::new("BodyColors").with_properties(names.map(|name| (name, colour))));
			let document = super::read_bytes(&model.to_rbxm().unwrap()).unwrap();
			let parts = document.dom.descendants().filter(|instance| instance.class == "Part");
			let changed: Vec<&str> = parts.filter(|part| part.properties.get(&rbx_dom_weak::ustr("Color")) != Some(&own.into())).map(|part| part.name.as_str()).collect();
			assert_eq!(changed, written, "{case}");
		}
	}

	/// A recording in a newer format than this r-object knows says so once among the scene's warnings, whatever the document drew before
	#[test]
	fn a_recording_in_a_newer_format_asks_for_an_update() {
		for (version, warned) in [(None, 0), (Some(1), 0), (Some(super::PLAYBACK_VERSION), 0), (Some(super::PLAYBACK_VERSION + 1), 1)] {
			let mut document = crate::scene::build::ModelBuilder::new("Rig").into_document();
			for version in [Some(99), Some(99), version] {
				crate::scene::Playback { play: true, playback_version: version, ..Default::default() }.played_on(&mut document);
			}
			assert_eq!(document.limbs_written, version.is_some_and(|version| version >= 2), "{version:?}");
			let warnings = crate::scene::extract::extract(&document).warnings;
			assert_eq!(warnings.iter().filter(|warning| warning.contains("update r-object")).count(), warned, "{version:?}: {warnings:?}");
		}
	}

	/// Of two BodyColors in a file's character the last one's colours stay on the limbs before both; one between them has the first's no
	/// longer, and one after them its own
	#[test]
	fn the_last_of_a_files_body_colors_stands() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3, Color3uint8};
		let mut model = crate::scene::build::ModelBuilder::new("Rig");
		let root = model.model;
		let body_colors = |color: Color3| InstanceBuilder::new("BodyColors").with_property("HeadColor3", color).with_property("TorsoColor3", color).with_property("LeftArmColor3", color);
		let part = |name: &str| InstanceBuilder::new("Part").with_name(name).with_property("Color", Color3uint8::new(0, 0, 255));
		model.child(root, InstanceBuilder::new("Humanoid"));
		model.child(root, part("Head"));
		model.child(root, body_colors(Color3::new(1.0, 0.0, 0.0)));
		model.child(root, part("Torso"));
		// (a second Head is no limb)
		model.child(root, part("Head"));
		model.child(root, body_colors(Color3::new(0.0, 1.0, 0.0)));
		model.child(root, part("Left Arm"));
		let scene = crate::scene::extract::extract(&super::read_bytes(&model.to_rbxm().unwrap()).unwrap());
		let colors: Vec<_> = scene.parts.iter().map(|part| (part.path.rsplit('.').next().unwrap(), part.color)).collect();
		assert_eq!(colors, [("Head", glam::Vec3::Y), ("Torso", glam::Vec3::Y), ("Head", glam::Vec3::Z), ("Left Arm", glam::Vec3::Z)]);
	}

	/// A file's document gives the limbs of all its characters back as the file holds them, ones without a Color among them, its own and a map's drawn
	/// around it, and a recording without the format's number those of its map
	#[test]
	fn a_files_limbs_are_put_back_as_read() {
		use rbx_dom_weak::InstanceBuilder;
		use rbx_dom_weak::types::{Color3uint8, Variant};
		// (a file holds each property for all instances of a class or for none)
		let mut model = crate::scene::build::ModelBuilder::new("Rig");
		let top = model.dom.root_ref();
		let other = model.child(top, InstanceBuilder::new("Model").with_name("Other"));
		for (rig, torso) in [(model.model, Color3uint8::new(0, 255, 0)), (other, Color3uint8::new(0, 0, 255))] {
			model.child(rig, InstanceBuilder::new("Humanoid"));
			model.child(rig, InstanceBuilder::new("Part").with_name("Head"));
			model.child(rig, InstanceBuilder::new("WedgePart").with_name("Torso").with_property("Color", torso));
			model.child(rig, InstanceBuilder::new("BodyColors"));
		}
		let mut bytes = Vec::new();
		rbx_binary::to_writer(&mut bytes, &model.dom, model.dom.root().children()).unwrap();
		let colors = |document: &super::Document| -> Vec<Option<Variant>> {
			document.dom.descendants().filter(|instance| ["Head", "Torso"].contains(&instance.name.as_str())).map(|limb| limb.properties.get(&rbx_dom_weak::ustr("Color")).cloned()).collect()
		};
		let unwritten = colors(&super::read_bytes_as(&bytes, true).unwrap());
		assert_eq!(unwritten, [None, Some(Color3uint8::new(0, 255, 0).into()), None, Some(Color3uint8::new(0, 0, 255).into())]);
		for map in [false, true] {
			let mut document = super::read_bytes(&bytes).unwrap();
			if map {
				let mut alone = crate::scene::build::ModelBuilder::new("Effect").into_document();
				alone.add_setting(&document, None);
				document = alone;
			}
			assert!(colors(&document).iter().zip(&unwritten).all(|(written, unwritten)| written.is_some() && written != unwritten), "map: {map}");
			document.limbs_as_read();
			assert_eq!(colors(&document), unwritten, "map: {map}");
			assert!(!document.limbs_written && document.has_body_colors(), "map: {map}");
		}
		for (version, former) in [(None, true), (Some(2), false)] {
			let mut recording = crate::scene::build::ModelBuilder::new("Recorded").into_document();
			recording.add_setting(&super::read_bytes(&bytes).unwrap(), None);
			crate::scene::Playback { play: true, playback_version: version, ..Default::default() }.played_on(&mut recording);
			assert_eq!(colors(&recording) == unwritten, former, "{version:?}");
		}
	}

	/// A content ID's old name and its Content property name one value, either way round, on the class
	/// that has it and the classes inheriting it; other properties are none.
	#[test]
	fn content_ids_and_their_content_properties() {
		use super::{ContentNames, content_names};
		let names = |content, legacy| Some(ContentNames { content, legacy });
		for class in ["ImageLabel", "ImageButton", "ImageHandleAdornment"] {
			assert_eq!(content_names(class, "Image"), names("ImageContent", "Image"), "{class}");
			assert_eq!(content_names(class, "ImageContent"), names("ImageContent", "Image"), "{class}");
		}
		assert_eq!(content_names("ImageButton", "HoverImage"), names("HoverImageContent", "HoverImage"));
		assert_eq!(content_names("ImageButton", "PressedImage"), names("PressedImageContent", "PressedImage"));
		for class in ["Decal", "Texture", "ParticleEmitter", "Beam", "Trail"] {
			assert_eq!(content_names(class, "Texture"), names("TextureContent", "Texture"), "{class}");
			assert_eq!(content_names(class, "TextureContent"), names("TextureContent", "Texture"), "{class}");
		}
		assert_eq!(content_names("MeshPart", "TextureID"), names("TextureContent", "TextureID"));
		assert_eq!(content_names("MeshPart", "MeshId"), names("MeshContent", "MeshId"));
		assert_eq!(content_names("MeshPart", "MeshContent"), names("MeshContent", "MeshId"));
		assert_eq!(content_names("SpecialMesh", "TextureId"), names("TextureContent", "TextureId"));
		assert_eq!(content_names("SpecialMesh", "MeshId"), names("MeshContent", "MeshId"));
		assert_eq!(content_names("ShirtGraphic", "Graphic"), names("TextureContent", "Graphic"));
		assert_eq!(content_names("Sky", "SkyboxBk"), names("SkyboxBackContent", "SkyboxBk"));
		assert_eq!(content_names("SurfaceAppearance", "ColorMap"), names("ColorMapContent", "ColorMap"));
		assert_eq!(content_names("UnionOperation", "AssetId"), names("Content", "AssetId"));
		// a class's own content IDs only, and only content IDs
		assert_eq!(content_names("Part", "Texture"), None);
		assert_eq!(content_names("MeshPart", "Texture"), None);
		assert_eq!(content_names("ParticleEmitter", "Rate"), None);
		assert_eq!(content_names("NotAClass", "Image"), None);
	}

	/// `--map`: another file's world drawn around the model, moved so its origin point lands on the
	/// model's origin, in a Folder named apart from a root `Map` the model has (a recording's mounted
	/// map); what an orbit frames, and the lint's emitters, are the model's alone.
	#[test]
	fn a_map_is_drawn_around_the_model_and_never_framed() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use glam::{Affine3A, Vec3};

		let mut map = ModelBuilder::new("Bridge");
		map.part(&PartSpec { name: "Deck".into(), cframe: Affine3A::from_translation(Vec3::new(100.0, 20.0, 50.0)), size: Vec3::new(60.0, 2.0, 20.0), ..Default::default() });
		let tower = map.part(&PartSpec { name: "Tower".into(), cframe: Affine3A::from_translation(Vec3::new(130.0, 40.0, 50.0)), size: Vec3::new(4.0, 40.0, 4.0), ..Default::default() });
		map.child(tower, rbx_dom_weak::InstanceBuilder::new("ParticleEmitter").with_name("Smoke"));
		let map = map.into_document();

		let mut model = ModelBuilder::new("Map");
		model.part(&PartSpec { name: "Unit".into(), size: Vec3::new(2.0, 5.0, 1.0), ..Default::default() });
		let mut document = model.into_document();
		let name = document.add_setting(&map, Some([100.0, 21.0, 50.0, 90.0]));
		assert_eq!(name, "Map (setting)", "the model's own root is named Map");

		let scene = crate::scene::extract::extract(&document);
		assert_eq!(scene.parts.len(), 3);
		let deck = scene.parts.iter().find(|part| part.path.ends_with("Deck")).unwrap();
		assert!(Vec3::from(deck.cframe.translation).abs_diff_eq(Vec3::new(0.0, -1.0, 0.0), 1e-3), "the deck's middle lands under the origin: {:?}", deck.cframe.translation);
		// turned 90 degrees about the origin point: the tower, 30 studs along +X, is 30 studs along +Z
		let tower = scene.parts.iter().find(|part| part.path.ends_with("Tower")).unwrap();
		assert!(Vec3::from(tower.cframe.translation).abs_diff_eq(Vec3::new(0.0, 19.0, 30.0), 1e-3), "{:?}", tower.cframe.translation);

		let subject = scene.framing_subject().expect("a scene with a map has a subject");
		assert_eq!(subject.parts.iter().map(|part| part.path.as_str()).collect::<Vec<_>>(), ["Map.Unit"]);
		assert!(subject.particles.is_empty(), "the map's emitters are not the model's");
		let (min, max) = subject.bounds().unwrap();
		assert!(min.abs_diff_eq(Vec3::new(-1.0, -2.5, -0.5), 1e-3) && max.abs_diff_eq(Vec3::new(1.0, 2.5, 0.5), 1e-3));
		assert!(crate::scene::extract::extract(&map).framing_subject().is_none(), "no map, no subject");
	}

	#[test]
	fn scene_bounds_skip_damaged_parts_whole() {
		use crate::scene::build::{ModelBuilder, PartSpec};
		use glam::{Affine3A, Vec3};
		use std::sync::Arc;

		let mut model = ModelBuilder::new("Boxes");
		model.part(&PartSpec { size: Vec3::new(4.0, 0.0, 2.0), ..Default::default() });
		let mut scene = crate::scene::extract::extract(&model.into_document());
		let flat = scene.parts.pop().unwrap();
		let expected = Some((Vec3::new(-2.0, 0.0, -1.0), Vec3::new(2.0, 0.0, 1.0)));
		assert_eq!(scene.bounds(), None);
		for (y, z) in [(-1.0, 0.0), (1.0, f32::NAN), (1.0, f32::INFINITY)] {
			let mut bad = flat.clone();
			let part = Arc::make_mut(&mut bad);
			part.size = Vec3::new(2.0, y, 2.0);
			part.cframe = Affine3A::from_translation(Vec3::new(100.0, 0.0, z));
			scene.parts = vec![bad];
			assert_eq!(scene.bounds(), None);
			scene.parts.push(flat.clone());
			assert_eq!(scene.bounds(), expected);
			scene.parts.reverse();
			assert_eq!(scene.bounds(), expected);
		}
	}

	#[test]
	fn paths() {
		assert_eq!(split_path("Workspace.Map.House").unwrap(), ["Workspace", "Map", "House"]);
		assert_eq!(split_path("game.Workspace[\"A.B\"].C").unwrap(), ["Workspace", "A.B", "C"]);
		assert_eq!(split_path("['x.y']").unwrap(), ["x.y"]);
	}

	/// Whatever an instance is called, its path reads back to its name; so do the names r-engine writes bare that end in
	/// white space other than a space.
	#[test]
	fn any_name_reads_back_from_its_path() {
		use super::{path_segment, path_steps, push_segment};
		let names = ["a.\"b'c", "\"]", "']", "\"]']", "\"]']]=]", "\"]']]=", "a.b\"", "a.b'", "tab\t", "line\n", "\u{a0}", " ", "", "[x]", "=[", "game", "plain"];
		for name in names {
			let mut path = String::new();
			for step in ["Fx", name, "Part"] {
				push_segment(&mut path, step);
			}
			assert_eq!(path_steps(&path).unwrap(), ["Fx", name, "Part"], "{path}");
			assert_eq!(path_steps(&path_segment(name)).unwrap(), [name], "{name:?}");
		}
		assert_eq!(path_steps("Fx.Part\t").unwrap(), ["Fx", "Part\t"]);
		assert_eq!(path_steps(" Fx.Part ").unwrap(), ["Fx", "Part"]);
		for broken in ["[x]", "[\"x", "[=x", "[[x]]", "[=[x]]"] {
			assert!(path_steps(broken).is_err(), "{broken}");
		}
	}

	/// A top-level instance called `game` is found by its path, and `game` stays the DataModel before anything else.
	#[test]
	fn an_instance_called_game_is_found_by_its_path() {
		use rbx_dom_weak::{InstanceBuilder, WeakDom};
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
		let root = dom.root_ref();
		let own = dom.insert(root, InstanceBuilder::new("Folder").with_name("game").with_child(InstanceBuilder::new("Part").with_name("Block")));
		let other = dom.insert(root, InstanceBuilder::new("Part").with_name("Other"));
		let mut whole = Vec::new();
		rbx_binary::to_writer(&mut whole, &dom, &[own, other]).unwrap();
		let mut document = super::read_bytes(&whole).unwrap();
		let find = |path: &str| crate::scene::playback::resolve(&document, path).unwrap().iter().map(|&found| document.path_of(found)).collect::<Vec<_>>();
		assert_eq!(find("game.Block"), ["game.Block"]);
		assert_eq!(find("game"), ["game"]);
		assert_eq!(find("game.*"), ["game.Block"]);
		assert_eq!(find("game.Other"), ["Other"]);
		assert_eq!(find("game.game"), ["game"]);
		document.select("game.Block").unwrap();
		assert_eq!(document.path_of(document.roots[0]), "game.Block");
	}

	#[test]
	fn a_model_is_given_the_light_it_is_drawn_in() {
		use crate::scene::Environment;
		use crate::scene::build::{ModelBuilder, PartSpec};
		let mut model = ModelBuilder::new("M");
		model.part(&PartSpec::default());
		let mut document = model.into_document();
		document.give_lighting(None);
		let lit = crate::scene::extract::environment(&document).unwrap();
		let default = Environment::default();
		assert_eq!((lit.ambient, lit.outdoor_ambient, lit.brightness, lit.clock_time, lit.exposure_compensation), (default.ambient, default.outdoor_ambient, default.brightness, default.clock_time, default.exposure_compensation));
		assert_eq!((lit.technology, lit.global_shadows, lit.fog_end, lit.environment_specular_scale), (default.technology, default.global_shadows, default.fog_end, default.environment_specular_scale));
		assert!(lit.sky.is_none() && lit.atmosphere.is_none() && lit.effects.is_empty());
		assert!(!document.roots.contains(&document.lighting.unwrap()), "not drawn");
		// a copy keeps every referent, name, parent and property
		let copy = document.copy();
		assert_eq!((copy.lighting, &copy.roots), (document.lighting, &document.roots));
		for instance in document.dom.descendants() {
			let other = copy.dom.get_by_ref(instance.referent()).unwrap();
			assert_eq!((&other.name, other.parent(), other.children(), other.properties.len()), (&instance.name, instance.parent(), instance.children(), instance.properties.len()));
		}
	}

	/// The copy a program gets whose rbx_dom_weak is the published one is the document again: the same referents, parents, order and
	/// properties, none of them shared, and it plays as a copy that shares them does.
	#[test]
	fn a_rebuilt_copy_is_the_same_document() {
		use super::{Copier, Document, Rebuilds};
		use crate::scene::playback::Playback;
		use rbx_dom_weak::types::{UniqueId, Vector3};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let part = |name: &str, x: f32| {
			let part = InstanceBuilder::new("Part").with_name(name).with_property("Position", Vector3::new(x, 0.0, 0.0)).with_property("UniqueId", UniqueId::now().unwrap());
			part.with_child(InstanceBuilder::new("Decal").with_name("Decal")).with_child(InstanceBuilder::new("PointLight").with_name("Lamp"))
		};
		// (two of one name, and a part in a part)
		let rig = InstanceBuilder::new("Model").with_name("Rig").with_children([part("B", 1.0), part("A", 2.0).with_child(part("A", 3.0)), part("B", 4.0)]);
		let folder = InstanceBuilder::new("Folder").with_name("Empty");
		let document = Document::new(WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_children([rig, folder]))));
		let rebuilt = || {
			let mut copy = document.copy();
			copy.dom = Rebuilds::copied(&Copier(&document.dom));
			copy
		};

		let listed = |dom: &WeakDom| -> Vec<_> {
			dom.descendants().map(|instance| (instance.referent(), instance.parent(), instance.children().to_vec(), instance.class, instance.name.clone(), instance.properties.clone())).collect()
		};
		let copy = rebuilt();
		assert_eq!(listed(&copy.dom), listed(&document.dom));
		assert_eq!(document.dom.descendants().count(), 16);
		assert!(document.dom.descendants().all(|instance| !std::ptr::eq(instance, copy.dom.get_by_ref(instance.referent()).unwrap())));

		let playback: Playback = serde_json::from_value(serde_json::json!({
			"actions": [{"at": 0.5, "target": "Workspace.Rig.A.A", "parent": "Workspace.Empty"}, {"at": 0.8, "target": "Workspace.Rig.B", "set": {"Transparency": 0.5}}],
			"tweens": [{"target": "Workspace.Rig.A", "property": "Transparency", "to": 1.0, "at": 0.2, "duration": 0.6}],
			"motion": [{"target": "Workspace.Rig.A", "keys": [{"at": 0.0, "cframe": [0, 0, 0]}, {"at": 1.0, "cframe": [0, 5, 0]}]}],
		})).unwrap();
		let mut drawn = Vec::new();
		for time in [0.0, 0.4, 0.6, 1.0] {
			let playback = Playback { time, ..playback.clone() };
			let [ours, theirs] = [document.copy(), rebuilt()].map(|mut document| {
				let _ = playback.resolve(&document).unwrap().apply_state(&mut document).unwrap();
				let scene = crate::scene::extract::extract(&document);
				(scene.parts, scene.lights)
			});
			assert!(ours == theirs, "at {time}");
			drawn.push(ours);
		}
		drawn.dedup();
		assert_eq!(drawn.len(), 4, "each moment differs");
	}

	/// Instances with the same value under a name hold it once, only where it is the same bit for bit, and a change to one's is
	/// never the other's; what they have reads in the order of a map that shares nothing.
	#[test]
	fn instances_share_the_values_they_have_in_common() {
		use rbx_dom_weak::types::{Variant, Vector3};
		use rbx_dom_weak::{InstanceBuilder, UstrMap, WeakDom, ustr};

		let part = |y: f32| InstanceBuilder::new("Part").with_property("Anchored", true).with_property("Size", Vector3::new(4.0, y, 1.0)).with_property("Material", "Wood");
		let mut dom = WeakDom::new(InstanceBuilder::new("DataModel").with_children([0.0, 0.0, -0.0, f32::NAN, f32::NAN, 0.0].map(part)));
		let parts = dom.root().children().to_vec();
		let value = |dom: &WeakDom, part: usize, name: &str| -> *const Variant { dom.get_by_ref(parts[part]).unwrap().properties.get(&ustr(name)).unwrap() };
		let height = |dom: &WeakDom, part: usize| match dom.get_by_ref(parts[part]).unwrap().properties.get(&ustr("Size")) {
			Some(Variant::Vector3(size)) => size.y.to_bits(),
			_ => panic!("no Size"),
		};
		assert!((1..6).all(|part| value(&dom, part, "Anchored") == value(&dom, 0, "Anchored") && value(&dom, part, "Material") == value(&dom, 0, "Material")));
		assert!([1, 5].iter().all(|&part| value(&dom, part, "Size") == value(&dom, 0, "Size")));
		assert_eq!(value(&dom, 3, "Size"), value(&dom, 4, "Size"));
		assert_eq!([0, 2, 3].map(|part| height(&dom, part)), [0.0f32, -0.0, f32::NAN].map(f32::to_bits));

		if let Some(Variant::Vector3(size)) = dom.get_by_ref_mut(parts[0]).unwrap().properties.get_mut(&ustr("Size")) {
			size.y = 9.0;
		}
		dom.get_by_ref_mut(parts[1]).unwrap().properties.insert(ustr("Anchored"), Variant::Bool(false));
		assert_eq!([0, 1, 5].map(|part| height(&dom, part)), [9.0f32, 0.0, 0.0].map(f32::to_bits));
		assert_eq!(dom.get_by_ref(parts[0]).unwrap().properties.get(&ustr("Anchored")), Some(&Variant::Bool(true)));

		let database = rbx_reflection_database::get_bundled();
		let defaults = || database.classes["Part"].default_properties.iter().map(|(name, value)| (ustr(name), value.clone()));
		let plain: UstrMap<Variant> = defaults().collect();
		let shared = InstanceBuilder::new("Part").with_properties(defaults());
		let dom = WeakDom::new(shared);
		let shared = &dom.root().properties;
		assert_eq!(shared.len(), plain.len());
		assert!(shared.keys().eq(plain.keys()) && shared.values().zip(plain.values()).all(|(ours, theirs)| format!("{ours:?}") == format!("{theirs:?}")));
	}

	/// A program written for the published crate's map of properties (`UstrMap<Variant>`) builds with ours, and gets the same. (Ours is
	/// reached through an instance and not by its name, which the published crate doesn't have: this builds with either.)
	#[test]
	fn the_property_map_does_what_the_published_one_does() {
		use rbx_dom_weak::types::Variant;
		use rbx_dom_weak::{HashMapExt, InstanceBuilder, UstrMap, WeakDom, ustr};

		fn collected<T: FromIterator<(rbx_dom_weak::Ustr, Variant)>>(_like: &T, values: &[(rbx_dom_weak::Ustr, Variant)]) -> T {
			values.iter().cloned().collect()
		}
		fn same<T: PartialEq>(one: &T, other: &T) -> bool {
			one == other
		}
		fn with_room<T: HashMapExt>(_like: &T, room: Option<usize>) -> T {
			room.map_or_else(T::new, T::with_capacity)
		}
		fn turned<T, U: From<T>>(_like: &U, value: T) -> U {
			U::from(value)
		}
		let [anchored, locked, material, missing] = ["Anchored", "Locked", "Material", "Missing"].map(ustr);
		let values = [(anchored, Variant::Bool(true)), (locked, Variant::Bool(false)), (material, Variant::String("Wood".into()))];
		macro_rules! said {
			($like:expr) => {{
				let like = $like;
				let made = || collected(like, &values);
				let mut said = Vec::new();
				let mut map = made();
				for (name, value) in map.iter_mut() {
					if *name == locked {
						*value = Variant::Bool(true);
					}
				}
				said.push(format!("{map:?}"));
				for (name, value) in &mut map {
					*value = Variant::String(name.to_string());
				}
				said.push(format!("{map:?} {}", map.iter_mut().len()));
				map.values_mut().for_each(|value| *value = Variant::Int32(1));
				said.push(format!("{map:?} {} {}", map.keys().len(), map.values().clone().count()));
				let [first, none] = map.get_disjoint_mut([&anchored, &missing]);
				let none = none.is_none();
				*first.unwrap() = Variant::Int32(2);
				said.push(format!("{none} {map:?} {:?} {:?}", map.get_key_value(&anchored), map[&anchored]));
				said.push(format!("{:?}", map.entry(anchored).key()));
				map.entry(anchored).and_modify(|value| *value = Variant::Int32(3)).or_insert(Variant::Int32(4));
				map.entry(missing).and_modify(|value| *value = Variant::Int32(3)).or_insert_with_key(|name| Variant::String(name.to_string()));
				said.push(format!("{map:?}"));
				let taken = [map.remove_entry(&missing), map.remove_entry(&missing)];
				said.push(format!("{taken:?} {map:?}"));
				map.try_reserve(100).unwrap();
				let room = map.capacity();
				map.shrink_to(10);
				said.push(format!("{room} {}", map.capacity()));
				let drained = map.drain().collect::<Vec<_>>();
				said.push(format!("{drained:?} {}", map.is_empty()));
				said.push(format!("{:?} {:?}", made().into_keys().collect::<Vec<_>>(), made().into_values().collect::<Vec<_>>()));
				let text = serde_json::to_string(&made()).unwrap();
				said.push(format!("{} {:?}", same(&made(), &serde_json::from_str(&text).unwrap()), with_room(like, None)));
				said.push(format!("{text} {}", with_room(like, Some(50)).capacity()));
				said
			}};
		}
		let dom = WeakDom::new(InstanceBuilder::new("Folder"));
		let (ours, published) = (&dom.root().properties, UstrMap::<Variant>::default());
		assert_eq!(said!(ours), said!(&published));
		let plain = collected(&published, &values);
		assert_eq!(turned(&published, turned(ours, plain.clone())), plain);
	}

	/// A value handed out for writing is that instance's own first: a write to it doesn't reach another instance that had the same
	/// value, whichever way it was asked for. The values that were not handed out stay shared.
	#[test]
	fn a_write_through_the_property_map_reaches_one_instance() {
		use rbx_dom_weak::types::Variant;
		use rbx_dom_weak::{Instance, InstanceBuilder, WeakDom, ustr};

		fn by_a_loop(part: &mut Instance) -> &mut Variant {
			for (name, value) in &mut part.properties {
				if *name == "Locked" {
					return value;
				}
			}
			panic!("no Locked")
		}
		type Way = fn(&mut Instance) -> &mut Variant;
		let ways: [(&str, Way); 8] = [
			("iter_mut", |part| part.properties.iter_mut().find(|(name, _)| **name == "Locked").unwrap().1),
			("a loop", by_a_loop),
			("values_mut", |part| part.properties.values_mut().find(|value| matches!(value, Variant::Bool(false))).unwrap()),
			("get_mut", |part| part.properties.get_mut(&ustr("Locked")).unwrap()),
			("get_disjoint_mut", |part| part.properties.get_disjoint_mut([&ustr("Locked")])[0].take().unwrap()),
			("or_insert", |part| part.properties.entry(ustr("Locked")).or_insert(Variant::Int32(0))),
			("or_insert_with", |part| part.properties.entry(ustr("Locked")).or_insert_with(|| Variant::Int32(0))),
			("or_insert_with_key", |part| part.properties.entry(ustr("Locked")).or_insert_with_key(|_| Variant::Int32(0))),
		];
		let made = || {
			let part = || InstanceBuilder::new("Part").with_property("Anchored", true).with_property("Locked", false).with_property("Material", "Wood");
			let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_children([part(), part()]));
			let parts = [dom.root().children()[0], dom.root().children()[1]];
			(dom, parts)
		};
		let shared = |dom: &WeakDom, parts: [_; 2]| {
			let [one, other] = parts.map(|part| &dom.get_by_ref(part).unwrap().properties);
			one.iter().filter(|(name, value)| std::ptr::eq(*value, &other[name])).count()
		};
		let locked = |dom: &WeakDom, part| dom.get_by_ref(part).unwrap().properties[&ustr("Locked")].clone();
		for (way, write) in ways {
			let (mut dom, parts) = made();
			assert_eq!(shared(&dom, parts), 3, "{way}");
			*write(dom.get_by_ref_mut(parts[0]).unwrap()) = Variant::Bool(true);
			assert_eq!(parts.map(|part| locked(&dom, part)), [Variant::Bool(true), Variant::Bool(false)], "{way}");
		}
		let (mut dom, parts) = made();
		dom.get_by_ref_mut(parts[0]).unwrap().properties.entry(ustr("Locked")).and_modify(|value| *value = Variant::Bool(true));
		assert_eq!(parts.map(|part| locked(&dom, part)), [Variant::Bool(true), Variant::Bool(false)]);
		assert_eq!(shared(&dom, parts), 2);
		assert!(dom.get_by_ref_mut(parts[1]).unwrap().properties.iter_mut().next().is_some());
		assert!(shared(&dom, parts) >= 1, "only what iter_mut gave is the instance's own");
	}

	/// A copy shares every instance with the document it was made from until one of the two changes it, and a change to
	/// either is never the other's.
	#[test]
	fn a_copy_shares_what_neither_document_changes() {
		use rbx_dom_weak::types::Variant;
		use rbx_dom_weak::{InstanceBuilder, WeakDom, ustr};

		let part = |name: &str| InstanceBuilder::new("Part").with_name(name).with_property("Transparency", 0.25f32);
		let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(InstanceBuilder::new("Workspace").with_children([part("A"), part("B"), part("C")])));
		let mut document = super::Document::new(dom);
		let [a, b, c] = document.roots[..] else { panic!("three roots: {:?}", document.roots) };
		let mut copy = document.copy();
		let shared = |document: &super::Document, copy: &super::Document, referent| std::ptr::eq(document.dom.get_by_ref(referent).unwrap(), copy.dom.get_by_ref(referent).unwrap());
		assert!([a, b, c].iter().all(|&part| shared(&document, &copy, part)));

		let transparency = |document: &super::Document, referent| match document.dom.get_by_ref(referent).unwrap().properties.get(&ustr("Transparency")) {
			Some(Variant::Float32(value)) => *value,
			other => panic!("{other:?}"),
		};
		copy.dom.get_by_ref_mut(a).unwrap().properties.insert(ustr("Transparency"), Variant::Float32(1.0));
		document.dom.get_by_ref_mut(b).unwrap().properties.insert(ustr("Transparency"), Variant::Float32(0.5));
		assert_eq!((transparency(&document, a), transparency(&copy, a)), (0.25, 1.0));
		assert_eq!((transparency(&document, b), transparency(&copy, b)), (0.5, 0.25));
		assert!(!shared(&document, &copy, a) && !shared(&document, &copy, b) && shared(&document, &copy, c));

		// taken out of the copy, moved and added there: the document has its children as they were
		let workspace = document.dom.get_by_ref(c).unwrap().parent();
		copy.dom.destroy(c);
		copy.dom.transfer_within(b, a);
		let added = copy.dom.insert(workspace, part("D"));
		assert_eq!(document.dom.get_by_ref(workspace).unwrap().children(), [a, b, c]);
		assert_eq!(copy.dom.get_by_ref(workspace).unwrap().children(), [a, added]);
		assert_eq!((document.dom.get_by_ref(b).unwrap().parent(), copy.dom.get_by_ref(b).unwrap().parent()), (workspace, a));
		assert!(document.dom.get_by_ref(c).is_some() && document.dom.get_by_ref(added).is_none() && copy.dom.get_by_ref(c).is_none());
	}

	/// A place and a model as Roblox archives: read as what they hold, the values the archive keeps in
	/// objects of their own back in their properties.
	#[test]
	fn an_archive_reads_as_the_place_or_model_it_holds() {
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let source = "-- long enough to be kept apart\n".repeat(8);
		let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_children([
			InstanceBuilder::new("Workspace").with_children([InstanceBuilder::new("Part").with_name("Rock")]),
			InstanceBuilder::new("ServerScriptService").with_children([InstanceBuilder::new("Script").with_name("Main").with_property("Source", source.as_str())]),
		]));
		let mut place = Vec::new();
		rbx_binary::to_writer(&mut place, &dom, dom.root().children()).unwrap();
		let source_of = |document: &super::Document| {
			let script = document.dom.descendants().find(|instance| instance.name == "Main").unwrap();
			match script.properties.get(&rbx_dom_weak::ustr("Source")) {
				Some(rbx_dom_weak::types::Variant::String(text)) => Some(text.clone()),
				_ => None,
			}
		};

		// the place alone, wrapped, and wrapped with its source moved out
		for bytes in [place.clone(), r_object_archive::Builder::place(place.clone()).build().unwrap(), r_object_archive::Builder::place(place.clone()).externalize(16).build().unwrap()] {
			let document = super::read_bytes(&bytes).unwrap();
			assert!(document.is_place);
			assert_eq!(document.roots.len(), 1, "the Workspace's part");
			assert_eq!(source_of(&document).as_deref(), Some(source.as_str()));
			assert!(document.notes.is_empty(), "{:?}", document.notes);
		}
		// the scene as the archive stores it has no source for a reader that does not know archives:
		// what reading the archive first prevents
		let archived = r_object_archive::Builder::place(place.clone()).externalize(16).build().unwrap();
		let stored = r_object_archive::Archive::open(&archived).unwrap().root().unwrap().bytes.to_vec();
		let misread = rbx_binary::from_reader(stored.as_slice()).unwrap();
		assert!(!misread.descendants().find(|instance| instance.name == "Main").unwrap().properties.contains_key(&rbx_dom_weak::ustr("Source")));

		let model = WeakDom::new(InstanceBuilder::new("DataModel").with_children([InstanceBuilder::new("Model").with_name("Rig").with_children([InstanceBuilder::new("Part").with_name("Torso")])]));
		let mut bytes = Vec::new();
		rbx_binary::to_writer(&mut bytes, &model, model.root().children()).unwrap();
		let document = super::read_bytes(&r_object_archive::Builder::model(bytes).build().unwrap()).unwrap();
		assert!(!document.is_place);
		assert_eq!(document.roots.len(), 1);

		// a ZIP that is no archive, and an archive cut short, say what they are
		let zip = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
		let error = super::read_bytes(zip).err().unwrap().to_string();
		assert!(error.starts_with("Roblox archive: "), "{error}");
		let error = super::read_bytes(&archived[..archived.len() / 2]).err().unwrap().to_string();
		assert!(error.starts_with("Roblox archive: "), "{error}");
		let error = super::read_bytes(b"version 4.00\n").err().unwrap().to_string();
		assert!(error.starts_with("not a Roblox model, place or archive"), "{error}");
	}

	/// A place file's Lighting is drawn in the LightingStyle and PrioritizeLightingQuality that Studio and a client have of it:
	/// what its Technology becomes when it lacks the engine's migration marker, whatever it saves of the two, and the file's
	/// with the marker, which the places Studio saves have. A model file's Lighting (a recording's scene states the one its
	/// client had) keeps its values, marker or not.
	#[test]
	fn a_place_without_the_migration_marker_is_lit_by_its_technology() {
		use rbx_dom_weak::types::{Attributes, Enum, Variant};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let read = |place: bool, technology: Option<u32>, (soft, prioritize): (u32, bool), marker: Option<bool>| -> (u32, bool) {
			let mut lighting = InstanceBuilder::new("Lighting").with_property("LightingStyle", Variant::Enum(Enum::from_u32(soft))).with_property("PrioritizeLightingQuality", prioritize);
			if let Some(technology) = technology {
				lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(technology)));
			}
			if let Some(marker) = marker {
				lighting = lighting.with_property("Attributes", Attributes::new().with("RBX_LightingTechnologyUnifiedMigration", marker));
			}
			let mut root = InstanceBuilder::new("DataModel").with_child(lighting);
			if place {
				root = root.with_child(InstanceBuilder::new("Workspace"));
			}
			let dom = WeakDom::new(root);
			let mut bytes = Vec::new();
			rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
			let document = super::read_bytes(&bytes).unwrap();
			assert_eq!(document.is_place, place);
			let environment = crate::scene::extract::environment(&document).unwrap();
			(environment.lighting_style, environment.prioritize_lighting_quality)
		};
		const REALISTIC: u32 = 0;
		const SOFT: u32 = crate::scene::environment::LIGHTING_STYLE_SOFT;
		for saved in [(SOFT, true), (REALISTIC, false)] {
			for (technology, drawn) in [
				(None, (SOFT, false)),
				(Some(0), (SOFT, false)),
				(Some(1), (SOFT, false)),
				(Some(2), (SOFT, false)),
				(Some(3), (SOFT, true)),
				(Some(4), (REALISTIC, true)),
				(Some(5), (SOFT, false)),
			] {
				assert_eq!(read(true, technology, saved, None), drawn, "Technology {technology:?}, saved {saved:?}");
				assert_eq!(read(true, technology, saved, Some(false)), drawn, "Technology {technology:?}, saved {saved:?}, the marker false");
				assert_eq!(read(true, technology, saved, Some(true)), saved, "Technology {technology:?}, the marker");
				assert_eq!(read(false, technology, saved, None), saved, "Technology {technology:?}, a model file");
			}
		}
	}

	/// A Compatibility place opened without the migration marker gets what Studio does to its Lighting
	/// (environment::migrate_compatibility): a saved ColorGradingEffect enabled and made Retro, else a "ColorGrading" (Retro) added;
	/// a "Bloom" (Intensity 0, Size 24, Threshold 0.95) added unless an enabled BloomEffect is saved; a ColorCorrectionEffect
	/// counting for neither; Brightness 1 at exposure 0 (unsaved too) 1.98125. Not with the marker, not for another Technology,
	/// not in a model file.
	#[test]
	fn a_compatibility_place_gets_studios_color_grading_and_bloom() {
		use crate::scene::environment::PostEffect;
		use rbx_dom_weak::types::{Attributes, Enum, Variant};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let read_with = |place: bool, technology: Option<u32>, marker: bool, saved: Vec<InstanceBuilder>| {
			let mut lighting = InstanceBuilder::new("Lighting").with_property("LightingStyle", Variant::Enum(Enum::from_u32(0))).with_property("PrioritizeLightingQuality", true);
			if let Some(technology) = technology {
				lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(technology)));
			}
			if marker {
				lighting = lighting.with_property("Attributes", Attributes::new().with("RBX_LightingTechnologyUnifiedMigration", true));
			}
			for child in saved {
				lighting = lighting.with_child(child);
			}
			let mut root = InstanceBuilder::new("DataModel").with_child(lighting);
			if place {
				root = root.with_child(InstanceBuilder::new("Workspace"));
			}
			let dom = WeakDom::new(root);
			let mut bytes = Vec::new();
			rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
			let document = super::read_bytes(&bytes).unwrap();
			let lighting = document.dom.get_by_ref(document.lighting.unwrap()).unwrap();
			let mut children: Vec<String> = lighting.children().iter().map(|&child| document.dom.get_by_ref(child).unwrap().name.clone()).collect();
			children.sort();
			let environment = crate::scene::extract::environment(&document).unwrap();
			(children, environment.effects, environment.brightness)
		};
		// a Compatibility place whose Lighting saves `lighting`'s properties beside Technology 2: its Brightness as drawn
		let read_with_lighting = |lighting: InstanceBuilder| -> (f32, f32) {
			let lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(2)));
			let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(lighting).with_child(InstanceBuilder::new("Workspace")));
			let mut bytes = Vec::new();
			rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
			let environment = crate::scene::extract::environment(&super::read_bytes(&bytes).unwrap()).unwrap();
			(environment.brightness, environment.exposure_compensation)
		};
		let disabled_bloom = || InstanceBuilder::new("BloomEffect").with_name("SavedBloom").with_property("Enabled", false).with_property("Intensity", 0.4f32);
		let read = |place: bool, technology: Option<u32>, marker: bool, saved_bloom: bool| {
			let (children, effects, _) = read_with(place, technology, marker, if saved_bloom { vec![disabled_bloom()] } else { Vec::new() });
			(children, effects)
		};
		let added = vec![PostEffect::ColorGrading { tonemapper: 1 }, PostEffect::Bloom { intensity: 0.0, size: 24.0, threshold: 0.95 }];
		let (children, effects) = read(true, Some(2), false, false);
		assert_eq!(children, ["Bloom", "ColorGrading"]);
		assert_eq!(effects, added);
		// a Lighting that saves no Technology, migrated as Compatibility
		assert_eq!(read(true, None, false, false), (vec!["Bloom".to_string(), "ColorGrading".to_string()], added.clone()));
		// a saved BloomEffect kept, disabled (so not drawn), and the pair added beside it
		let (children, effects) = read(true, Some(2), false, true);
		assert_eq!(children, ["Bloom", "ColorGrading", "SavedBloom"]);
		assert_eq!(effects, added);
		assert_eq!(read(true, Some(2), true, false).0, Vec::<String>::new(), "with the marker");
		assert_eq!(read(false, Some(2), false, false).0, Vec::<String>::new(), "a model file");
		for technology in [0, 1, 3, 4, 5] {
			assert_eq!(read(true, Some(technology), false, false).0, Vec::<String>::new(), "Technology {technology}");
		}
		// a saved enabled BloomEffect and ColorGradingEffect: both kept, no pair, the ColorGradingEffect's preset 0 read as Retro
		let saved = vec![
			InstanceBuilder::new("BloomEffect").with_name("SavedBloom").with_property("Intensity", 0.25f32).with_property("Size", 12.0f32).with_property("Threshold", 1.5f32),
			InstanceBuilder::new("ColorGradingEffect").with_name("SavedGrading").with_property("TonemapperPreset", Enum::from_u32(0)),
		];
		let (children, effects, _) = read_with(true, Some(2), false, saved);
		assert_eq!(children, ["SavedBloom", "SavedGrading"]);
		assert_eq!(effects, vec![PostEffect::Bloom { intensity: 0.25, size: 12.0, threshold: 1.5 }, PostEffect::ColorGrading { tonemapper: 1 }]);
		// each of Studio's single-effect places: what is kept, made Retro and added
		let grading = |enabled: bool| InstanceBuilder::new("ColorGradingEffect").with_name("SavedGrading").with_property("Enabled", enabled).with_property("TonemapperPreset", Enum::from_u32(0));
		let enabled_bloom = || InstanceBuilder::new("BloomEffect").with_name("SavedBloom").with_property("Intensity", 0.25f32).with_property("Size", 12.0f32).with_property("Threshold", 1.5f32);
		let correction = || InstanceBuilder::new("ColorCorrectionEffect").with_name("SavedCorrection").with_property("Brightness", 0.1f32);
		let bloom_added = PostEffect::Bloom { intensity: 0.0, size: 24.0, threshold: 0.95 };
		for (label, saved, children, effects) in [
			("an enabled ColorGrading", vec![grading(true)], vec!["Bloom", "SavedGrading"], vec![PostEffect::ColorGrading { tonemapper: 1 }, bloom_added.clone()]),
			("a disabled ColorGrading", vec![grading(false)], vec!["Bloom", "SavedGrading"], vec![PostEffect::ColorGrading { tonemapper: 1 }, bloom_added.clone()]),
			("an enabled Bloom", vec![enabled_bloom()], vec!["ColorGrading", "SavedBloom"], vec![PostEffect::Bloom { intensity: 0.25, size: 12.0, threshold: 1.5 }, PostEffect::ColorGrading { tonemapper: 1 }]),
		] {
			let (got, drawn, _) = read_with(true, Some(2), false, saved);
			assert_eq!(got, children, "{label}");
			assert_eq!(drawn, effects, "{label}");
		}
		let (got, _, _) = read_with(true, Some(2), false, vec![correction()]);
		assert_eq!(got, ["Bloom", "ColorGrading", "SavedCorrection"], "a ColorCorrection counts for neither");
		// Brightness: unsaved (1 in such a file) and 1 saved become 1.98125; another Technology's and the marker's keep theirs
		assert!((read_with(true, Some(2), false, Vec::new()).2 - 1.98125).abs() < 1e-5);
		assert!((read_with(true, None, false, Vec::new()).2 - 1.98125).abs() < 1e-5);
		// the published conversion at every point of Studio's grid, at every exposure, and the exposure made 0
		let at = |brightness: f32, exposure: f32| {
			let lighting = InstanceBuilder::new("Lighting").with_property("Brightness", brightness).with_property("ExposureCompensation", exposure);
			read_with_lighting(lighting)
		};
		for (saved, read) in [(0.5, 0.560_574_3), (1.0, 1.981_249_2), (2.0, 3.133_386_4), (2.5, 3.135_266), (3.0, 3.135_266)] {
			assert!((crate::scene::environment::compatibility_brightness(saved) - read).abs() < 1e-6, "{saved}");
			for exposure in [-1.0, 0.0, 0.5] {
				assert!((at(saved, exposure).0 - read).abs() < 1e-6, "{saved} at {exposure}");
				assert_eq!(at(saved, exposure).1, 0.0, "{saved} at {exposure}");
			}
		}
		// (a place with the marker, and a Voxel place, saving no Brightness read the class's default unconverted)
		let unsaved = match crate::scene::props::default(rbx_dom_weak::ustr("Lighting"), rbx_dom_weak::ustr("Brightness")) {
			Some(Variant::Float32(value)) => *value,
			other => panic!("Lighting's Brightness default: {other:?}"),
		};
		assert_eq!(read_with(true, Some(2), true, Vec::new()).2, unsaved);
		assert_eq!(read_with(true, Some(1), false, Vec::new()).2, unsaved);
	}

	/// The attributes Studio leaves on a Lighting it migrates (environment::migrate_lighting_style, migrate_compatibility): the
	/// marker and the file's Technology on every place (Legacy recorded as 1, none saved as 2), and on a Compatibility place the
	/// Brightness and ExposureCompensation it had and RBX_LightingCompatibilityMigrated. A Voxel place gets no backups; a place
	/// with the marker keeps its attributes as saved.
	#[test]
	fn a_migrated_lighting_gets_studios_attributes() {
		use rbx_dom_weak::types::{Attributes, Enum, Variant};
		use rbx_dom_weak::{InstanceBuilder, WeakDom};

		let attributes = |technology: Option<u32>, saved: &[(&str, f32)], marker: bool| -> Vec<(String, String)> {
			let mut lighting = InstanceBuilder::new("Lighting");
			if let Some(technology) = technology {
				lighting = lighting.with_property("Technology", Variant::Enum(Enum::from_u32(technology)));
			}
			for &(name, value) in saved {
				lighting = lighting.with_property(name, value);
			}
			if marker {
				lighting = lighting.with_property("Attributes", Attributes::new().with("RBX_LightingTechnologyUnifiedMigration", true));
			}
			let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(lighting).with_child(InstanceBuilder::new("Workspace")));
			let mut bytes = Vec::new();
			rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
			let document = super::read_bytes(&bytes).unwrap();
			let lighting = document.dom.get_by_ref(document.lighting.unwrap()).unwrap();
			let mut out: Vec<(String, String)> = match lighting.properties.get(&rbx_dom_weak::ustr("Attributes")) {
				Some(Variant::Attributes(attributes)) => attributes.iter().map(|(name, value)| (name.clone(), format!("{value:?}"))).collect(),
				_ => Vec::new(),
			};
			out.sort();
			out
		};
		let pairs = |items: &[(&str, &str)]| -> Vec<(String, String)> {
			let mut out: Vec<(String, String)> = items.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
			out.sort();
			out
		};
		let compatibility = |brightness: &str, exposure: &str, original: &str| {
			pairs(&[
				("RBX_BackupBrightness", brightness),
				("RBX_BackupExposureCompensation", exposure),
				("RBX_LightingCompatibilityMigrated", "Bool(true)"),
				("RBX_LightingTechnologyUnifiedMigration", "Bool(true)"),
				("RBX_OriginalTechnologyOnFileLoad", original),
			])
		};
		assert_eq!(attributes(Some(2), &[], false), compatibility("Float64(1.0)", "Float64(0.0)", "Float64(2.0)"));
		assert_eq!(attributes(None, &[], false), compatibility("Float64(1.0)", "Float64(0.0)", "Float64(2.0)"));
		assert_eq!(attributes(Some(2), &[("Brightness", 2.5), ("ExposureCompensation", 0.5)], false), compatibility("Float64(2.5)", "Float64(0.5)", "Float64(2.0)"));
		let plain = |original: &str| pairs(&[("RBX_LightingTechnologyUnifiedMigration", "Bool(true)"), ("RBX_OriginalTechnologyOnFileLoad", original)]);
		assert_eq!(attributes(Some(1), &[("Brightness", 3.0), ("ExposureCompensation", 0.5)], false), plain("Float64(1.0)"));
		assert_eq!(attributes(Some(0), &[], false), plain("Float64(1.0)"), "Legacy recorded as Voxel");
		assert_eq!(attributes(Some(3), &[], false), plain("Float64(3.0)"));
		assert_eq!(attributes(Some(4), &[], false), plain("Float64(4.0)"));
		assert_eq!(attributes(Some(5), &[], false), plain("Float64(5.0)"));
		assert_eq!(attributes(Some(2), &[], true), pairs(&[("RBX_LightingTechnologyUnifiedMigration", "Bool(true)")]), "the marker");
	}

	/// What an archive's reader could not give back is a note on the document and the first of its
	/// scene's warnings.
	#[test]
	fn what_an_archive_keeps_apart_is_noted() {
		use crate::scene::build::{ModelBuilder, PartSpec};

		let report = r_object_archive::Report {
			embedded_content: vec![
				r_object_archive::EmbeddedContent { class: "MeshPart".into(), property: "MeshContent".into(), values: 2, bytes: 4096 },
				r_object_archive::EmbeddedContent { class: "Decal".into(), property: "TextureContent".into(), values: 1, bytes: 12 },
			],
			warnings: vec!["objects/00ff is in no content record".into()],
			..Default::default()
		};
		let notes = super::archive_notes(&report);
		assert_eq!(
			notes,
			[
				"MeshPart.MeshContent: 2 values kept in the archive as content objects (4096 bytes) that have no documented layout; read as empty",
				"Decal.TextureContent: 1 value kept in the archive as content objects (12 bytes) that have no documented layout; read as empty",
				"Roblox archive: objects/00ff is in no content record",
			]
		);
		// (a hundred of each, then how many more)
		let many = r_object_archive::Report { embedded_content: vec![report.embedded_content[0].clone(); 103], warnings: vec!["odd".into(); 101], ..Default::default() };
		let counted = super::archive_notes(&many);
		assert_eq!((counted.len(), &*counted[100], &*counted[201]), (202, "Roblox archive: 3 more properties with values kept as content objects; read as empty", "Roblox archive: 1 more warning(s)"));
		assert_eq!(super::archive_notes(&r_object_archive::Report { warnings: vec!["odd".into(); 100], ..Default::default() }).len(), 100);
		let mut model = ModelBuilder::new("M");
		model.part(&PartSpec::default());
		let mut document = model.into_document();
		document.notes = notes.clone();
		assert_eq!(document.copy().notes, notes);
		let scene = crate::scene::extract::extract(&document);
		assert_eq!(scene.warnings[..3], notes[..]);
	}
