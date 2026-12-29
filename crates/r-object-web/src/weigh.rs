//! What a file takes once it is read or decoded, told before it is: a small download can hold more than a tab has.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Result, anyhow, bail};
use r_object_render::render::name_bytes;
use r_object_render::scene::load::Document;
use r_object_extract::scene::made::{Made, made};
use r_object_render::scene::{Geometry, Scene, terrain};
use r_object_archive::{Limits, SceneFormat};
use r_object_mesh::Kind;

/// The most one asset may take, unpacked and decoded: a 4096 x 4096 texture with its levels is 85 MB.
pub const MOST_ASSET: u64 = 128 << 20;
/// The most all of a model's assets may take together.
pub const MOST_ASSETS: u64 = 1 << 30;
/// The most the model's own file may take, unpacked.
pub const MOST_MODEL: u64 = 512 << 20;
/// The most instances a model may have: the parser has some 4 KB ready for each, whatever its file says of it.
pub const MOST_INSTANCES: u64 = 200_000;
/// The most levels an XML model's instances may be nested: the parser calls itself for each, on a stack of 1 MB.
pub const MOST_DEPTH: u64 = 200;
/// The most parts, lights, effects and GUIs a model's instances may be drawn as: a spring alone can be thousands of parts.
pub const MOST_THINGS: u64 = 200_000;
/// The most the paths of those may take, each written out from the top of the file as a scene has them.
pub const MOST_PATHS: u64 = 64 << 20;
/// The most the names of the images and meshes its parts are drawn with may take, each written out for every part.
pub const MOST_NAMES: u64 = 64 << 20;
/// The most texels a side of an image may have, which is what a browser's GPU has to offer.
pub const MOST_SIDE: u32 = 8192;

/// Refuses a model's file by what it declares: anything but a place or model on its own, and one that unpacks to too many bytes
/// or instances.
pub fn check_file(bytes: &[u8]) -> Result<()> {
	let (takes, instances) = match SceneFormat::sniff(bytes) {
		Some(SceneFormat::Binary) => {
			let (chunks, whole) = chunk_bytes(bytes);
			if !whole {
				bail!("a model file that is cut short");
			}
			let takes = chunks.max(bytes.len() as u64);
			// (its chunks are read below: none past this)
			let most = Limits { max_chunk_bytes: MOST_MODEL as usize, ..Limits::default() };
			let instances = || {
				r_object_archive::declared_instances(bytes, &most).map_err(|error| match error {
					r_object_archive::Error::Scene(why) => anyhow!("the model file is damaged: {why}"),
					other => other.into(),
				})
			};
			(takes, if takes > MOST_MODEL { 0 } else { instances()? })
		}
		Some(SceneFormat::Xml) => (bytes.len() as u64, xml_instances(bytes)?),
		None if r_object_archive::is_archive(bytes) => bail!("a Roblox archive (.rbx), which is not read here: save it as .rbxm, .rbxmx, .rbxl or .rbxlx"),
		None => bail!("not a Roblox model or place (.rbxm, .rbxmx, .rbxl, .rbxlx)"),
	};
	if takes > MOST_MODEL {
		bail!("the model unpacks to {} MB, of {} at most", takes >> 20, MOST_MODEL >> 20);
	}
	if instances > MOST_INSTANCES {
		bail!("the model has {instances} instances, of {MOST_INSTANCES} at most");
	}
	Ok(())
}

/// Refuses a model that is read but would grow past a tab as its scene is made, and takes a recording's terrain out of it: a few
/// bytes of that are any number of voxels. What it takes out is said among the scene's warnings.
pub fn check_document(document: &mut Document) -> Result<()> {
	let Made { things, text } = made(document, Made { things: MOST_THINGS, text: MOST_PATHS });
	if things > MOST_THINGS {
		bail!("the model is drawn as more than {MOST_THINGS} parts, lights and effects");
	}
	if text > MOST_PATHS {
		bail!("the names of the model's instances take more than {} MB written out in full", MOST_PATHS >> 20);
	}
	let recorded: Vec<_> = document.dom.descendants().filter(|instance| instance.properties.contains_key(&terrain::VOXELS.into())).map(|instance| instance.referent()).collect();
	for referent in recorded {
		if let Some(instance) = document.dom.get_by_ref_mut(referent) {
			instance.properties.remove(&terrain::VOXELS.into());
			document.notes.push(format!("{}: recorded terrain is not drawn in a browser", instance.name));
		}
	}
	Ok(())
}

/// Refuses a scene whose parts are drawn with names of more than `most` bytes together ([`name_bytes`]), and one with the mesh of
/// a union in it that is too much for an asset, or with too much of them for all assets.
pub fn check_scene(scene: &Scene, most: u64) -> Result<()> {
	let names = name_bytes(scene);
	if names > most {
		bail!("the names of what the model's parts are drawn with take {} KB written out for each, of {} at most", names >> 10, most >> 10);
	}
	let (mut seen, mut unions) = (HashSet::new(), 0);
	for part in &scene.parts {
		let Geometry::Union { mesh_data: Some(data), .. } = &part.geometry else { continue };
		if !seen.insert(Arc::as_ptr(data)) {
			continue;
		}
		let takes = union_bytes(data);
		if takes > MOST_ASSET {
			bail!("{}: a union whose mesh takes {} MB decoded, of {} at most", part.path, takes >> 20, MOST_ASSET >> 20);
		}
		unions += takes;
		if unions > MOST_ASSETS {
			bail!("the meshes of the model's unions take more than {} MB decoded", MOST_ASSETS >> 20);
		}
	}
	Ok(())
}

/// The bytes an asset decodes to, by what its headers declare: an image's texels as RGBA8 with all its levels, which a GPU
/// without its format is given; a Draco mesh's vertices; a union's, and what the model it comes in unpacks to. Anything else is as
/// large as it is. An image no texture of a model has the shape of is refused.
///
/// A file can be an image and a mesh at once, and what reads it goes by the part that names it: the most any of them takes counts.
pub fn asset_bytes(bytes: &[u8]) -> Result<u64> {
	let mut image_bytes = 0;
	if let Some(image) = r_object_image::declared(bytes) {
		if image.depth > 1 || image.layers > 1 {
			bail!("an image of {} layers and a depth of {}: only plain images are drawn", image.layers, image.depth);
		}
		if image.width.max(image.height) > MOST_SIDE {
			bail!("an image of {} x {} texels, of {MOST_SIDE} a side at most", image.width, image.height);
		}
		image_bytes = image.bytes;
	}
	let mesh_bytes = if matches!(r_object_mesh::sniff(bytes), Kind::Union | Kind::Model) {
		union_bytes(bytes)
	} else {
		r_object_mesh::draco_decoded_bytes(bytes)?.unwrap_or(0)
	};
	Ok(image_bytes.max(mesh_bytes).max(bytes.len() as u64))
}

/// The bytes a union's data takes decoded. That of a model whose chunks alone are more than an asset may take is not looked for.
fn union_bytes(bytes: &[u8]) -> u64 {
	let chunks = if bytes.starts_with(b"<roblox!") { chunk_bytes(bytes).0 } else { 0 };
	let mesh = if chunks > MOST_ASSET { 0 } else { r_object_mesh::union_decoded_bytes(bytes) };
	(chunks + mesh).max(bytes.len() as u64)
}

/// A binary model's chunks unpacked, and whether its last is there: after a header of 32 bytes each has a name, its bytes stored
/// (0: as they are) and unpacked, and 4 bytes of nothing.
fn chunk_bytes(bytes: &[u8]) -> (u64, bool) {
	let mut rest = bytes.get(32..).unwrap_or_default();
	let mut total = 0u64;
	while let Some((header, after)) = rest.split_first_chunk::<16>() {
		let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
		let (stored, unpacked) = (word(4), word(8));
		total += u64::from(unpacked);
		if header.starts_with(b"END\0") {
			return (total, true);
		}
		let Some(next) = after.get(if stored == 0 { unpacked } else { stored } as usize..) else { break };
		rest = next;
	}
	(total, false)
}

/// The `Item` elements of an XML model, by its tags alone. Refuses them nested too deep, and a document type, which can define
/// text that stands for more.
fn xml_instances(xml: &[u8]) -> Result<u64> {
	// what is no tag though it may look like some, and where it ends
	const TEXTS: [(&[u8], &[u8]); 3] = [(b"<![CDATA[", b"]]>"), (b"<!--", b"-->"), (b"<?", b"?>")];
	let (mut instances, mut depth) = (0u64, 0u64);
	let mut rest = xml;
	while let Some(at) = rest.iter().position(|byte| *byte == b'<') {
		rest = &rest[at..];
		if let Some((start, end)) = TEXTS.iter().find(|(start, _)| rest.starts_with(start)) {
			rest = &rest[start.len()..];
			rest = &rest[rest.windows(end.len()).position(|bytes| bytes == *end).map_or(rest.len(), |at| at + end.len())..];
			continue;
		}
		if rest.starts_with(b"<!") {
			bail!("an XML model with a document type, which no Roblox file has");
		}
		// (a > between quotes ends no tag)
		let mut quote = None;
		let end = rest.iter().position(|&byte| {
			match quote {
				Some(open) if byte == open => quote = None,
				None if matches!(byte, b'"' | b'\'') => quote = Some(byte),
				_ => {}
			}
			quote.is_none() && byte == b'>'
		});
		let tag = &rest[1..end.unwrap_or(rest.len())];
		rest = &rest[end.unwrap_or(rest.len())..];
		let name = tag.strip_prefix(b"/").unwrap_or(tag);
		let name = name.split(|byte| byte.is_ascii_whitespace() || *byte == b'/').next().unwrap_or_default();
		// (with a namespace or without)
		if name.rsplit(|byte| *byte == b':').next() != Some(b"Item") {
			continue;
		}
		if tag.starts_with(b"/") {
			depth = depth.saturating_sub(1);
			continue;
		}
		instances += 1;
		if !tag.ends_with(b"/") {
			depth += 1;
		}
		if depth > MOST_DEPTH {
			bail!("the model's instances are nested more than {MOST_DEPTH} deep");
		}
	}
	Ok(instances)
}

#[cfg(test)]
pub mod tests {
	use super::*;
	use r_object_render::scene::build::{ModelBuilder, PartSpec};
	use r_object_render::scene::load;

	fn binary(chunks: &[(&[u8; 4], u32, u32, &[u8])]) -> Vec<u8> {
		let mut bytes = b"<roblox!\x89\xff\x0d\x0a\x1a\x0a\0\0".to_vec();
		bytes.resize(32, 0);
		for (name, stored, unpacked, data) in chunks {
			bytes.extend_from_slice(*name);
			bytes.extend_from_slice(&stored.to_le_bytes());
			bytes.extend_from_slice(&unpacked.to_le_bytes());
			bytes.extend_from_slice(&[0; 4]);
			bytes.extend_from_slice(data);
		}
		bytes
	}

	const END: (&[u8; 4], u32, u32, &[u8]) = (b"END\0", 0, 9, b"</roblox>");

	fn refused(result: Result<impl Sized>) -> String {
		format!("{:#}", result.err().expect("refused"))
	}

	#[test]
	fn a_model_counts_what_its_chunks_unpack_to() {
		assert_eq!(chunk_bytes(&binary(&[(b"INST", 3, 4_000_000_000, b"abc"), (b"PROP", 0, 2, b"ab"), END])), (4_000_000_011, true));
		assert!(refused(check_file(&binary(&[(b"INST", 3, 4_000_000_000, b"abc"), END]))).contains("unpacks to 3814 MB"));
		assert_eq!(chunk_bytes(&binary(&[(b"INST", 300, 4, b"abc")])), (4, false));
		assert!(refused(check_file(&binary(&[(b"INST", 300, 4, b"abc")]))).contains("cut short"));
		assert!(check_file(b"<roblox!").is_err());
		check_file(&ModelBuilder::new("Empty").to_rbxm().unwrap()).unwrap();
	}

	/// An archive is known by its bytes, whatever the file is called, and before anything of it is read.
	#[test]
	fn only_the_four_formats_are_read() {
		for zip in [&b"PK\x03\x04 and what is in it"[..], b"PK\x05\x06"] {
			assert!(refused(check_file(zip)).contains("a Roblox archive (.rbx)"));
		}
		assert!(refused(check_file(b"\x89PNG\r\n\x1a\n")).contains("not a Roblox model"));
		check_file(b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<roblox version=\"4\"><Item class=\"Model\"/></roblox>").unwrap();
	}

	/// The counts a parser makes room by are looked at first: a file of a few bytes can ask for gigabytes.
	#[test]
	fn a_model_of_too_many_instances_is_refused() {
		let class = |count: u32| [&0u32.to_le_bytes()[..], &4u32.to_le_bytes(), b"Part", &[0], &count.to_le_bytes(), &vec![0; count.min(300_000) as usize * 4]].concat();
		let model = |class: &[u8]| binary(&[(b"INST", 0, class.len() as u32, class), END]);
		check_file(&model(&class(200_000))).unwrap();
		assert!(refused(check_file(&model(&class(200_001)))).contains("200001 instances, of 200000"));
		assert!(refused(check_file(&model(&class(4_000_000_000)))).starts_with("the model file is damaged: class Part claims 4000000000 instances"));
		let half = class(100_001);
		assert!(refused(check_file(&binary(&[(b"INST", 0, half.len() as u32, &half), (b"INST", 0, half.len() as u32, &half), END]))).contains("200002 instances"));
		for (at, what) in [(16, "classes"), (20, "instances")] {
			let mut header = binary(&[END]);
			header[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
			assert!(refused(check_file(&header)).contains("4294967295 instances"), "{what}");
		}
		let parents = [&[0][..], &u32::MAX.to_le_bytes()].concat();
		assert!(refused(check_file(&binary(&[(b"PRNT", 0, 5, &parents), END]))).contains("claims 4294967295 instances"));
	}

	#[test]
	fn an_xml_models_instances_are_counted_by_its_tags() {
		let count = |items: &str| xml_instances(format!("<?xml version=\"1.0\"?><roblox version=\"4\">{items}</roblox>").as_bytes());
		assert_eq!(count("<Item class=\"Model\"><Item class='Part'></Item><Item class=\"Part\"/></Item><Items/><x:Item class=\"Part\"></x:Item>").unwrap(), 4);
		// text that looks like tags, and tags after text that looks like the start of more
		assert_eq!(count("<string name=\"a\"><![CDATA[<Item><Item>]]></string><!-- <Item> <![CDATA[ --><Item class=\"Part\"></Item>").unwrap(), 1);
		assert_eq!(count("<?a <![CDATA[ ?><string name=\"<![CDATA[ > <!--\"></string><Item class=\"Part\"></Item>").unwrap(), 1);
		let nested = |depth: usize| count(&("<Item class=\"Part\">".repeat(depth) + &"</Item>".repeat(depth)));
		assert_eq!(nested(MOST_DEPTH as usize).unwrap(), MOST_DEPTH);
		assert!(refused(nested(MOST_DEPTH as usize + 1)).contains("nested more than"));
		assert_eq!(count(&"<Item class=\"Part\"/>".repeat(1000)).unwrap(), 1000, "side by side");
		assert!(refused(check_file(b"<?xml version=\"1.0\"?><roblox/><!DOCTYPE a [<!ENTITY i \"<Item class='Part'/>\">]><roblox>&i;</roblox>")).contains("document type"));
		assert!(refused(check_file(format!("<roblox>{}</roblox>", "<Item class=\"Part\"/>".repeat(200_001)).as_bytes())).contains("200001 instances"));
	}

	/// A name is in the file once and in the path of everything under it.
	#[test]
	fn long_names_over_many_parts_are_refused_before_the_scene_is_made() {
		let model = |name: usize, parts: usize| {
			let mut model = ModelBuilder::new(&"N".repeat(name));
			for _ in 0..parts {
				model.part(&PartSpec::default());
			}
			load::read_bytes(&model.to_rbxm().unwrap()).unwrap()
		};
		check_document(&mut model(100, 1000)).unwrap();
		check_document(&mut model(60_000, 1000)).unwrap();
		assert!(refused(check_document(&mut model(70_000, 1000))).contains("more than 64 MB written out in full"));
	}

	fn nested(class: &str, count: usize, depth: usize) -> Result<()> {
		let folder = "<Item class=\"Folder\"><Properties><string name=\"Name\">".to_string() + &"N".repeat(10_000) + "</string></Properties>";
		let xml = format!("<roblox version=\"4\">{}{}{}</roblox>", folder.repeat(depth), format!("<Item class=\"{class}\"></Item>").repeat(count), "</Item>".repeat(depth));
		check_document(&mut load::read_bytes(xml.as_bytes()).unwrap())
	}

	/// An Explosion is five emitters. A scene has each one's path, and by it the paths of all that holds it, their own last.
	#[test]
	fn an_effect_counts_with_all_its_emitters() {
		nested("PointLight", 200, 20).unwrap();
		assert!(refused(nested("ParticleEmitter", 200, 20)).contains("written out in full"));
		// (a path here is 200 KB: 30 of them are 68 MB with all five, and 56 with four, as these 90 are)
		nested("ParticleEmitter", 90, 20).unwrap();
		assert!(refused(nested("Explosion", 30, 20)).contains("written out in full"));
		nested("Explosion", 40_000, 0).unwrap();
		assert!(refused(nested("Explosion", 40_001, 0)).contains("more than 200000 parts, lights and effects"));
	}

	/// The names a scene has once are written out for every part drawn with them.
	#[test]
	fn names_on_too_many_parts_are_refused_before_they_are_written_out() {
		let mut model = ModelBuilder::new("Names");
		let maps = ["ColorMapContent", "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent"];
		let variant = maps.into_iter().zip(1..).fold(rbx_dom_weak::InstanceBuilder::new("MaterialVariant").with_name("Mine"), |variant, (map, id)| {
			variant.with_property(map, rbx_dom_weak::types::Content::from_uri(format!("rbxassetid://{id}{}", "0".repeat(1000))))
		});
		model.child(model.model, variant.with_property("BaseMaterial", rbx_dom_weak::types::Enum::from_u32(256)));
		for _ in 0..30 {
			let part = model.part(&PartSpec { material: 256, ..Default::default() });
			model.set(part, "MaterialVariantSerialized", "Mine");
		}
		let mut document = load::read_bytes(&model.to_rbxm().unwrap()).unwrap();
		check_document(&mut document).unwrap();
		let scene = r_object_extract::scene::extract::extract(&document);
		let names = name_bytes(&scene);
		assert!((30 * 4 * 1000..30 * 4 * 1100).contains(&names), "{names} bytes");
		check_scene(&scene, names).unwrap();
		assert!(refused(check_scene(&scene, names - 1)).contains("KB written out for each"));
		assert!(check_scene(&scene, 4 * 1100).is_err(), "the variant's own names alone fit");
	}

	/// A union's mesh in a model of its own, as Roblox delivers it: `stored` bytes that say they unpack to `unpacked`.
	pub fn packed_union(stored: usize, unpacked: u32) -> Vec<u8> {
		binary(&[(b"PROP", stored as u32, unpacked, &vec![7; stored]), END])
	}

	/// `file` with the end that alone makes a file a TGA, whose size is where `at` says: 1 texel high, of 8 bits.
	fn as_tga(mut file: Vec<u8>, at: &[(usize, u8)]) -> Vec<u8> {
		for (at, value) in at {
			file[*at] = *value;
		}
		file.extend([0; 8]);
		file.extend(b"TRUEVISION-XFILE.\0");
		let image = r_object_image::declared(&file).expect("a TGA");
		assert!(image.bytes < 100 && r_object_image::decode(&file).is_ok(), "{image:?}");
		file
	}

	/// A [`packed_union`] that is an image of 1 x 1 too: nothing looks at the rest of a model's signature, nor past its end.
	pub fn union_and_image(stored: usize, unpacked: u32) -> Vec<u8> {
		as_tga(packed_union(stored, unpacked), &[(12, 1), (13, 0), (14, 1), (15, 0), (16, 8), (17, 0)])
	}

	/// A Draco mesh of 1 MB that says it has `faces` faces, and is an image of 10 x 1 too, by chunks a mesh's reader skips.
	pub fn draco_and_image(faces: u32) -> Vec<u8> {
		let chunk = |name: &[u8; 8], version: u32, data: &[u8]| [&name[..], &version.to_le_bytes(), &(data.len() as u32).to_le_bytes(), data].concat();
		let varint = |value: u32| [value as u8 | 0x80, (value >> 7) as u8 | 0x80, (value >> 14) as u8 | 0x80, (value >> 21) as u8];
		let stream = [&b"DRACO"[..], &[2, 2, 1, 1, 0, 0, 0], &varint(faces), &varint(faces), &vec![0; 1 << 20]].concat();
		let core = [&(stream.len() as u32).to_le_bytes()[..], &stream].concat();
		// (the last chunk's data is the image's end)
		let last = [&b"LAST\0\0\0\0"[..], &[0; 4], &26u32.to_le_bytes()].concat();
		as_tga([&b"version 7.00\n"[..], &chunk(b"\0\x01\0\x08\0\0\0\0", 0, &[0; 200]), &chunk(b"COREMESH", 2, &core), &last].concat(), &[])
	}

	/// A union's plain mesh of `corners` corners, all of them on one point: two bytes each.
	pub fn solid_union(corners: usize) -> Vec<u8> {
		let count = |values: usize| (values as u64).to_le_bytes();
		let mut body = [&b"SolidMesh"[..], &[0; 4]].concat();
		for values in [1, 1, 0, 0] {
			body.extend(count(values));
			body.extend(vec![0; values * 12]);
		}
		for indices in [corners, corners, 0, 0] {
			body.extend(count(indices));
			body.extend(vec![0; indices]);
		}
		let size = (body.len() as u32).to_le_bytes();
		[&[3, 1][..], &size, &[0; 4], &size, &body].concat()
	}

	/// A model of unions that have their meshes in it, each in the property named.
	pub fn unions(meshes: &[(&str, &[u8])]) -> Vec<u8> {
		let mut model = ModelBuilder::new("Unions");
		for (property, mesh) in meshes {
			let union = model.part(&PartSpec { class: "UnionOperation", ..Default::default() });
			match *property {
				"MeshData" => model.set(union, property, rbx_dom_weak::types::BinaryString::from(mesh.to_vec())),
				"MeshData2" => model.set(union, property, rbx_dom_weak::types::SharedString::new(mesh.to_vec())),
				_ => model.set(union, property, rbx_dom_weak::types::NetAssetRef::new(mesh.to_vec())),
			}
		}
		model.to_rbxm().unwrap()
	}

	/// By the model it comes in, and by its corners.
	#[test]
	fn a_union_counts_what_its_mesh_unpacks_to() {
		let small = solid_union(30_000);
		assert_eq!(r_object_mesh::decode_union(&small).unwrap().indices.len(), 30_000);
		assert_eq!(asset_bytes(&small).unwrap(), 30_000 * 60);
		assert_eq!(asset_bytes(&packed_union(1 << 20, 200 << 20)).unwrap(), (200 << 20) + 9);
		// a property of a class with one instance, whose value is the mesh
		let name = |name: &str| [&(name.len() as u32).to_le_bytes()[..], name.as_bytes()].concat();
		let class = [&[0; 4][..], &name("PartOperationAsset"), &[0], &1u32.to_le_bytes(), &[0; 4]].concat();
		let mesh = [&[0; 4][..], &name("MeshData"), &[1], &(small.len() as u32).to_le_bytes(), &small].concat();
		let model = binary(&[(b"INST", 0, class.len() as u32, &class), (b"PROP", 0, mesh.len() as u32, &mesh), END]);
		assert_eq!(r_object_mesh::decode_union(&model).unwrap().indices.len(), 30_000);
		assert_eq!(asset_bytes(&model).unwrap(), (class.len() + mesh.len() + 9) as u64 + 30_000 * 60);
		// (cut short, its chunks before that are unpacked all the same)
		assert_eq!(asset_bytes(&packed_union(1 << 20, 200 << 20)[..(1 << 20) + 48]).unwrap(), 200 << 20);
	}

	/// What reads an asset goes by the part that names it, whatever else the file could be.
	#[test]
	fn a_mesh_that_is_an_image_too_counts_as_the_larger() {
		assert_eq!(asset_bytes(&union_and_image(1 << 20, 200 << 20)).unwrap(), (200 << 20) + 9);
		let draco = draco_and_image(1_250_000);
		assert_eq!(r_object_mesh::file_chunks(&draco).unwrap().len(), 3);
		assert_eq!(asset_bytes(&draco).unwrap(), 1_250_000 * (12 + 3 * 52));
		// (nor does passing for a small union help an image: this one says it has 4096 x 4096 texels)
		let mut image = union_and_image(16, 100);
		image[12..16].copy_from_slice(&[0, 16, 0, 16]);
		assert_eq!(r_object_mesh::sniff(&image), Kind::Model);
		assert_eq!(asset_bytes(&image).unwrap(), (0..13).map(|level| 4u64 << (2 * level)).sum::<u64>());
	}

	#[test]
	fn a_scenes_unions_count_like_assets() {
		let check = |meshes: &[(&str, &[u8])]| check_scene(&r_object_extract::scene::extract::extract(&load::read_bytes(&unions(meshes)).unwrap()), MOST_NAMES);
		let (small, packed, solid) = (solid_union(30_000), packed_union(1 << 20, 200 << 20), solid_union(3_000_000));
		check(&[("MeshData", &small), ("MeshData2", &small), ("SolidMeshHolder", &small)]).unwrap();
		for property in ["MeshData", "MeshData2", "SolidMeshHolder"] {
			assert!(refused(check(&[(property, &small), (property, &packed)])).contains("a union whose mesh takes 200 MB decoded, of 128 at most"), "{property}");
			assert!(refused(check(&[(property, &solid)])).contains("takes 171 MB decoded"), "{property}");
		}
		// one mesh on many parts counts once, and as many meshes all
		let large = packed_union(1000, 100 << 20);
		check(&[("MeshData2", &large[..]); 20]).unwrap();
		check(&[("MeshData", &large[..]); 10]).unwrap();
		assert!(refused(check(&[("MeshData", &large[..]); 11])).contains("take more than 1024 MB decoded"));
	}

	#[test]
	fn recorded_terrain_is_left_out_and_said() {
		let mut document = load::read_bytes(&recording()).unwrap();
		let recorded = |document: &Document| document.dom.descendants().filter(|instance| instance.properties.contains_key(&terrain::VOXELS.into())).count();
		assert_eq!(recorded(&document), 1);
		check_document(&mut document).unwrap();
		assert_eq!(recorded(&document), 0);
		assert_eq!(document.notes, ["Terrain: recorded terrain is not drawn in a browser"]);
	}

	/// A model with a part and the terrain of a recording.
	pub fn recording() -> Vec<u8> {
		let mut model = ModelBuilder::new("Recording");
		let root = model.model;
		model.part(&PartSpec::default());
		model.child(root, rbx_dom_weak::InstanceBuilder::new("Terrain").with_property(terrain::VOXELS, rbx_dom_weak::types::BinaryString::from(b"voxels".to_vec())));
		model.to_rbxm().unwrap()
	}

	/// A DDS file's header alone.
	fn dds(width: u32, height: u32, levels: u32, format: &[u8; 4], layers: Option<u32>) -> Vec<u8> {
		let mut file = vec![0; 128];
		file[..4].copy_from_slice(b"DDS ");
		for (at, value) in [(4, 124), (8, 0x0002_1007), (12, height), (16, width), (28, levels), (76, 32), (80, 4), (108, 0x0040_1008)] {
			file[at..at + 4].copy_from_slice(&u32::to_le_bytes(value));
		}
		file[84..88].copy_from_slice(format);
		if let Some(layers) = layers {
			file[84..88].copy_from_slice(b"DX10");
			// BC1, a 2D resource
			for value in [71, 3, 0, layers, 0] {
				file.extend_from_slice(&u32::to_le_bytes(value));
			}
		}
		file
	}

	#[test]
	fn an_image_counts_its_texels_and_anything_else_its_length() {
		let png = r_object_render::output::encode_png(1024, 1024, &[200; 4 << 20], true).unwrap();
		assert!(png.len() < 100_000);
		assert!(asset_bytes(&png).unwrap() >= 4 << 20);
		assert_eq!(asset_bytes(b"version 2.00\nshort").unwrap(), 18);
		// blocks of 40 MB, and a side no whole number of blocks: a GPU is given its texels, 256 MB and a third for the levels
		let unaligned = asset_bytes(&dds(8191, 8192, 2, b"DXT1", None)).unwrap() >> 20;
		assert_eq!(unaligned, 341);
	}

	#[test]
	fn an_image_of_a_shape_no_model_draws_is_refused() {
		assert!(asset_bytes(&dds(64, 64, 1, b"DXT1", None)).is_ok());
		assert!(asset_bytes(&dds(64, 64, 1, b"DXT1", Some(1))).is_ok());
		assert!(refused(asset_bytes(&dds(4, 4, 1, b"DXT1", Some(2048)))).contains("2048 layers"));
		assert!(refused(asset_bytes(&dds(16384, 1, 1, b"DXT1", None))).contains("16384 x 1 texels, of 8192"));
		// (the first past a download's limit: refused by its size, not taken for no image)
		assert!(refused(asset_bytes(&dds(8193, 8192, 1, b"DXT1", None))).contains("8193 x 8192 texels, of 8192"));
	}
}
